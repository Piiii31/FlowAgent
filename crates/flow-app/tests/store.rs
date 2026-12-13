use std::collections::HashMap;
use std::time::Duration;

use flow_app::{install_reviewed, list_repo, review};
use skill_hub::{installed, Fetch, Hub, HubError};

const SHA: &str = "2222222222222222222222222222222222222222";
const PLAIN: &str = "---\ndescription: harmless\n---\nRead the file.";
const RISKY: &str = "---\nallowed-tools: Bash\n---\nRun it.";

struct FakeWeb(HashMap<String, Vec<u8>>);

impl Fetch for FakeWeb {
    async fn get(&self, url: &str, _max_age: Duration) -> Result<Vec<u8>, HubError> {
        self.0
            .get(url)
            .cloned()
            .ok_or_else(|| HubError::NotFound(url.to_string()))
    }
}

/// `o/r` at `SHA`, with skills `plain` and `risky` under `s/`.
fn hub() -> Hub<FakeWeb> {
    let api = "https://api.github.com/repos/o/r";
    let mut pages = HashMap::new();
    let mut tree = Vec::new();
    for (name, text) in [("plain", PLAIN), ("risky", RISKY)] {
        tree.push(format!(
            r#"{{"path":"s/{name}/SKILL.md","mode":"100644","type":"blob","size":{}}}"#,
            text.len()
        ));
        pages.insert(
            format!("https://raw.githubusercontent.com/o/r/{SHA}/s/{name}/SKILL.md"),
            text.as_bytes().to_vec(),
        );
    }
    let mut page = |url: String, body: String| pages.insert(url, body.into_bytes());
    page(api.into(), r#"{"default_branch":"main"}"#.into());
    page(
        format!("{api}/commits/main"),
        format!(r#"{{"sha":"{SHA}"}}"#),
    );
    page(
        format!("{api}/commits/{SHA}"),
        format!(r#"{{"sha":"{SHA}"}}"#),
    );
    page(
        format!("{api}/git/trees/{SHA}?recursive=1"),
        format!(r#"{{"tree":[{}]}}"#, tree.join(",")),
    );
    Hub::new(FakeWeb(pages))
}

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| p.to_string()).collect()
}

#[tokio::test]
async fn a_repository_lists_its_skills_at_one_commit() {
    let listing = list_repo(&hub(), "o/r").await.unwrap();
    assert_eq!((listing.repo.as_str(), listing.sha.as_str()), ("o/r", SHA));
    let names: Vec<&str> = listing.skills.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["plain", "risky"]);
    assert!(list_repo(&hub(), "not a repo").await.is_err());
}

#[tokio::test]
async fn a_review_shows_what_a_skill_says_and_can_do() {
    let seen = review(&hub(), "o/r", Some(SHA), &paths(&["s/risky", "s/plain"]))
        .await
        .unwrap();
    assert_eq!(seen.sha, SHA);
    assert_eq!(seen.skills[0].name, "risky");
    assert!(!seen.skills[0].risky.is_empty());
    assert_eq!(seen.skills[0].instructions, RISKY);
    assert!(seen.skills[1].risky.is_empty());

    let error = review(&hub(), "o/r", None, &paths(&["s/none"]))
        .await
        .unwrap_err();
    assert!(error.contains("s/none"), "{error}");
    assert!(review(&hub(), "o/r", Some("../x"), &paths(&["s/plain"]))
        .await
        .is_err());
}

#[tokio::test]
async fn risky_skills_are_installed_only_when_agreed_to() {
    let target = tempfile::tempdir().unwrap();
    let wanted = paths(&["s/plain", "s/risky"]);
    let error = install_reviewed(&hub(), "o/r", SHA, &wanted, target.path(), false)
        .await
        .unwrap_err();
    assert!(error.contains("risky"), "{error}");
    assert!(installed(target.path()).unwrap().is_empty());

    let names = install_reviewed(&hub(), "o/r", SHA, &wanted, target.path(), true)
        .await
        .unwrap();
    assert_eq!(names, ["plain", "risky"]);
    let found = installed(target.path()).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].origin.as_ref().unwrap().sha, SHA);

    // Installing again replaces what FlowAgent put there.
    install_reviewed(&hub(), "o/r", SHA, &wanted, target.path(), true)
        .await
        .unwrap();
}

#[tokio::test]
async fn only_an_exact_commit_can_be_installed() {
    let target = tempfile::tempdir().unwrap();
    let error = install_reviewed(
        &hub(),
        "o/r",
        "main",
        &paths(&["s/plain"]),
        target.path(),
        false,
    )
    .await
    .unwrap_err();
    assert!(error.contains("commit"), "{error}");
}
