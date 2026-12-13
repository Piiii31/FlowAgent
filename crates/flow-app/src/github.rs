//! Publishing a flow to GitHub as a Gist, and the two small things around it:
//! whose token this is, and which web addresses the app may open.
//!
//! Nothing here runs unless the person pressed a button. The token is read from
//! the keychain by the caller and goes to `api.github.com` and nowhere else.

use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};

use crate::links::https_host;

const API: &str = "https://api.github.com";

/// Where GitHub makes a token. It asks for the "gist" permission, which lets the
/// token create Gists and nothing else, and fills in what the token is for.
pub const TOKEN_PAGE: &str =
    "https://github.com/settings/tokens/new?description=FlowAgent&scopes=gist";

/// Whether the app may open this address for the person. Only pages on
/// github.com and gist.github.com, over HTTPS, with no user name or port.
pub fn is_github_link(url: &str) -> bool {
    matches!(https_host(url), Some("github.com" | "gist.github.com"))
}

/// A name GitHub accepts for the file: letters, digits, dots, dashes and
/// underscores, ending in `.md`.
pub fn gist_file_name(name: &str) -> String {
    let mut clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    // Runs of dashes and dots at the edges say nothing, and "../" must not survive.
    clean = clean.replace("..", "-");
    let clean = clean.trim_matches(['-', '.']).to_string();
    let mut clean: String = clean
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if clean.is_empty() {
        clean = "flow".into();
    }
    if clean.len() > 90 {
        clean.truncate(90);
    }
    if !clean.to_ascii_lowercase().ends_with(".md") {
        clean.push_str(".md");
    }
    clean
}

/// What GitHub said back.
#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub body: Value,
    /// The permissions a classic token has, when GitHub lists them.
    pub scopes: Option<String>,
}

/// The few things asked of GitHub, so that they can be tested without it.
pub trait GitHub {
    fn post(&self, path: &str, token: &str, body: &Value) -> Result<Reply, String>;
    fn get(&self, path: &str, token: &str) -> Result<Reply, String>;
}

/// GitHub over HTTPS.
pub struct Api {
    agent: ureq::Agent,
}

impl Default for Api {
    fn default() -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent("flowagent")
            .build();
        Api {
            agent: config.into(),
        }
    }
}

fn reply(mut response: ureq::http::Response<ureq::Body>) -> Result<Reply, String> {
    let status = response.status().as_u16();
    let scopes = response
        .headers()
        .get("x-oauth-scopes")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let bytes = response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_vec()
        .map_err(|e| format!("GitHub could not be reached: {e}"))?;
    Ok(Reply {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        scopes,
    })
}

impl GitHub for Api {
    fn post(&self, path: &str, token: &str, body: &Value) -> Result<Reply, String> {
        let text = serde_json::to_string(body).map_err(|e| e.to_string())?;
        let response = self
            .agent
            .post(format!("{API}{path}"))
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Content-Type", "application/json")
            .send(text)
            .map_err(|e| format!("GitHub could not be reached: {e}"))?;
        reply(response)
    }

    fn get(&self, path: &str, token: &str) -> Result<Reply, String> {
        let response = self
            .agent
            .get(format!("{API}{path}"))
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|e| format!("GitHub could not be reached: {e}"))?;
        reply(response)
    }
}

/// A Gist that was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Published {
    pub url: String,
    pub id: String,
    pub public: bool,
}

fn said(reply: &Reply) -> String {
    reply.body["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// What a refusal means for the person who pressed the button.
fn refusal(reply: &Reply) -> String {
    let message = said(reply);
    match reply.status {
        401 => "GitHub did not accept the token. Make a new one in Settings.".into(),
        403 if message.to_lowercase().contains("rate limit") => {
            "GitHub asks you to wait a little before trying again.".into()
        }
        // GitHub answers "not found" when the token may not create Gists.
        403 | 404 => "That token is not allowed to create Gists. In Settings, make a new one with the “gist” permission.".into(),
        422 => format!("GitHub refused it: {message}"),
        status => format!("GitHub answered with status {status}."),
    }
}

/// Puts `text` in a Gist of one file. `public: false` makes a secret Gist: not
/// listed anywhere, but read by anyone who has the link.
pub fn publish_gist(
    github: &impl GitHub,
    token: &str,
    name: &str,
    text: &str,
    description: &str,
    public: bool,
) -> Result<Published, String> {
    if text.trim().is_empty() {
        return Err("There is nothing to publish.".into());
    }
    let body = json!({
        "description": description,
        "public": public,
        "files": { gist_file_name(name): { "content": text } },
    });
    let reply = github.post("/gists", token, &body)?;
    if reply.status != 201 {
        return Err(refusal(&reply));
    }
    let url = reply.body["html_url"].as_str().unwrap_or_default();
    let id = reply.body["id"].as_str().unwrap_or_default();
    if !is_github_link(url) || id.is_empty() {
        return Err("GitHub made the Gist, but did not say where it is.".into());
    }
    Ok(Published {
        url: url.into(),
        id: id.into(),
        public,
    })
}

/// Whose token this is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub login: String,
    /// Whether the token may create Gists. `None` when GitHub does not say, as
    /// with a fine-grained token.
    pub can_publish: Option<bool>,
}

pub fn account(github: &impl GitHub, token: &str) -> Result<Account, String> {
    let reply = github.get("/user", token)?;
    if reply.status != 200 {
        return Err(refusal(&reply));
    }
    let login = reply.body["login"].as_str().unwrap_or_default();
    if login.is_empty() {
        return Err("GitHub did not say whose token this is.".into());
    }
    let can_publish = reply
        .scopes
        .as_deref()
        .map(|scopes| scopes.split(',').any(|scope| scope.trim() == "gist"));
    Ok(Account {
        login: login.into(),
        can_publish,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Method, path, token and body of one request.
    type Asked = (String, String, String, Option<Value>);

    /// A GitHub that answers as told and remembers what it was asked.
    struct Fake {
        reply: Reply,
        asked: RefCell<Vec<Asked>>,
    }

    impl Fake {
        fn answering(status: u16, body: Value) -> Fake {
            Fake {
                reply: Reply {
                    status,
                    body,
                    scopes: None,
                },
                asked: RefCell::new(Vec::new()),
            }
        }
    }

    impl GitHub for Fake {
        fn post(&self, path: &str, token: &str, body: &Value) -> Result<Reply, String> {
            self.asked.borrow_mut().push((
                "POST".into(),
                path.into(),
                token.into(),
                Some(body.clone()),
            ));
            Ok(self.reply.clone())
        }
        fn get(&self, path: &str, token: &str) -> Result<Reply, String> {
            self.asked
                .borrow_mut()
                .push(("GET".into(), path.into(), token.into(), None));
            Ok(self.reply.clone())
        }
    }

    #[test]
    fn only_github_pages_may_be_opened() {
        assert!(is_github_link(TOKEN_PAGE));
        assert!(is_github_link("https://gist.github.com/someone/abc123"));
        assert!(is_github_link("https://github.com"));
        for bad in [
            "http://github.com/settings",
            "https://github.com.evil.example/x",
            "https://github.com@evil.example/x",
            "https://evil.example/https://github.com/x",
            "https://evilgithub.com/x",
            "https://github.com:8443/x",
            "https://github.com\\@evil.example/",
            "https://github.com/a b",
            "javascript:alert(1)",
            "file:///C:/Windows/System32/calc.exe",
            "",
        ] {
            assert!(!is_github_link(bad), "{bad}");
        }
    }

    #[test]
    fn the_token_page_asks_for_the_gist_permission_and_nothing_else() {
        assert!(TOKEN_PAGE.contains("scopes=gist"));
        assert!(!TOKEN_PAGE.contains("repo"));
        assert!(TOKEN_PAGE.starts_with("https://github.com/settings/tokens/new"));
    }

    #[test]
    fn a_gist_file_name_is_safe_and_ends_in_md() {
        assert_eq!(gist_file_name("Weekly update"), "Weekly-update.md");
        assert_eq!(gist_file_name("a/b\\c:d"), "a-b-c-d.md");
        assert_eq!(gist_file_name("notes.md"), "notes.md");
        assert_eq!(gist_file_name("   "), "flow.md");
        assert_eq!(gist_file_name("../../etc"), "etc.md");
        assert!(gist_file_name(&"x".repeat(500)).len() <= 100);
    }

    #[test]
    fn publishing_sends_the_text_as_one_secret_file_by_default_choice() {
        let github = Fake::answering(
            201,
            json!({ "html_url": "https://gist.github.com/me/abc123", "id": "abc123" }),
        );
        let done =
            publish_gist(&github, "tok", "Weekly update", "# hi\n", "A flow", false).unwrap();
        assert_eq!(
            done,
            Published {
                url: "https://gist.github.com/me/abc123".into(),
                id: "abc123".into(),
                public: false
            }
        );
        let asked = github.asked.borrow();
        let (method, path, token, body) = &asked[0];
        assert_eq!(
            (method.as_str(), path.as_str(), token.as_str()),
            ("POST", "/gists", "tok")
        );
        let body = body.as_ref().unwrap();
        assert_eq!(body["public"], json!(false));
        assert_eq!(body["description"], json!("A flow"));
        assert_eq!(
            body["files"]["Weekly-update.md"]["content"],
            json!("# hi\n")
        );
    }

    #[test]
    fn nothing_is_sent_for_an_empty_flow() {
        let github = Fake::answering(201, json!({}));
        let error = publish_gist(&github, "tok", "x", "  \n", "d", false).unwrap_err();
        assert!(error.contains("nothing to publish"), "{error}");
        assert!(github.asked.borrow().is_empty());
    }

    #[test]
    fn an_address_that_is_not_github_is_not_passed_on() {
        let github = Fake::answering(
            201,
            json!({ "html_url": "https://evil.example/x", "id": "1" }),
        );
        assert!(publish_gist(&github, "tok", "x", "text", "d", false).is_err());
        let github = Fake::answering(201, json!({ "id": "1" }));
        assert!(publish_gist(&github, "tok", "x", "text", "d", false).is_err());
    }

    #[test]
    fn refusals_say_what_to_do() {
        let said = |status, body| {
            publish_gist(
                &Fake::answering(status, body),
                "tok",
                "x",
                "text",
                "d",
                true,
            )
            .unwrap_err()
        };
        assert!(said(401, json!({})).contains("did not accept the token"));
        assert!(said(404, json!({})).contains("gist"));
        assert!(said(
            403,
            json!({ "message": "Resource not accessible by personal access token" })
        )
        .contains("gist"));
        assert!(said(
            403,
            json!({ "message": "API rate limit exceeded for user" })
        )
        .contains("wait"));
        assert!(said(422, json!({ "message": "Validation Failed" })).contains("Validation Failed"));
        assert!(said(500, json!({})).contains("500"));
    }

    #[test]
    fn the_account_is_named_and_the_gist_permission_is_checked() {
        let mut github = Fake::answering(200, json!({ "login": "octo" }));
        github.reply.scopes = Some("gist, read:org".into());
        let got = super::account(&github, "tok").unwrap();
        assert_eq!(
            got,
            Account {
                login: "octo".into(),
                can_publish: Some(true)
            }
        );

        github.reply.scopes = Some("read:org".into());
        assert_eq!(
            super::account(&github, "tok").unwrap().can_publish,
            Some(false)
        );

        // A fine-grained token does not list scopes, so nothing can be said.
        github.reply.scopes = None;
        assert_eq!(super::account(&github, "tok").unwrap().can_publish, None);

        let github = Fake::answering(401, json!({}));
        assert!(super::account(&github, "tok")
            .unwrap_err()
            .contains("did not accept"));
    }
}
