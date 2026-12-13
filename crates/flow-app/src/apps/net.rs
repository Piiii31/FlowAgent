//! The one way an app reaches the internet. Its page stays offline: FlowAgent
//! fetches for it, only over https, only from a site the person allowed on this
//! computer, never from an address inside their own network.

use std::collections::BTreeMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ureq::config::Config;
use ureq::http::{HeaderName, HeaderValue, Method, Request, Uri};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::Agent;

use super::app_dir;

/// What the person said yes to. It lies beside the app, outside `files/`, so
/// neither the app nor Claude can write it, and no package carries it.
const ALLOWED: &str = "allowed-sites.json";
pub(super) const MOST_SITES: usize = 10;
const LARGEST_SENT: usize = 1024 * 1024;
const LARGEST_ANSWER: u64 = 5 * 1024 * 1024;
const LONGEST: Duration = Duration::from_secs(20);
const MOST_HEADERS: usize = 30;
const MOST_MOVES: usize = 3;
const LARGEST_HEADERS: usize = 8 * 1024;

/// A site an app may list: the name of a host on the internet and nothing more.
pub fn is_site(name: &str) -> bool {
    let label = |label: &str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let last = name.rsplit('.').next().unwrap_or("");
    name.len() <= 253
        && name.contains('.')
        && name.split('.').all(label)
        // A name, not a number: `10.0.0.1` ends in digits.
        && last.bytes().any(|b| b.is_ascii_lowercase())
        && !matches!(last, "local" | "localhost" | "internal")
}

/// The sites in the app's `app.json`.
fn listed(dir: &Path) -> Vec<String> {
    let said: Value = fs::read_to_string(dir.join("app.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    let sites = said["sites"].as_array().map_or(&[][..], Vec::as_slice);
    sites
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| is_site(name))
        .take(MOST_SITES)
        .map(str::to_string)
        .collect()
}

/// The sites the app lists that the person has allowed.
pub(super) fn allowed_in(dir: &Path) -> Vec<String> {
    let said: Vec<String> = fs::read_to_string(dir.join(ALLOWED))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    listed(dir)
        .into_iter()
        .filter(|site| said.contains(site))
        .collect()
}

/// Says yes to the sites the app lists now, or takes the yes back.
pub fn allow_sites(data: &Path, id: &str, on: bool) -> Result<(), String> {
    let dir = app_dir(data, id)
        .filter(|dir| dir.join("app.json").is_file())
        .ok_or("That is not one of your apps.")?;
    if !on {
        forget_sites(&dir);
        return Ok(());
    }
    serde_json::to_string(&listed(&dir))
        .map_err(std::io::Error::from)
        .and_then(|said| fs::write(dir.join(ALLOWED), said))
        .map_err(|e| format!("Your answer could not be saved: {e}"))
}

/// Code that came from someone else has to ask again.
pub(super) fn forget_sites(dir: &Path) {
    let _ = fs::remove_file(dir.join(ALLOWED));
}

/// What the page asks for.
#[derive(Deserialize)]
struct Asked {
    url: String,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    body: Option<String>,
}

#[derive(Serialize)]
struct Got {
    ok: bool,
    status: u16,
    #[serde(rename = "type")]
    content_type: String,
    body: String,
}

/// Answers one request of the page of the app `id`.
pub fn answer_fetch(data: &Path, id: &str, request: &[u8]) -> Vec<u8> {
    let allowed = app_dir(data, id)
        .map(|dir| allowed_in(&dir))
        .unwrap_or_default();
    serde_json::from_slice::<Asked>(request)
        .map_err(|e| format!("that is not a request: {e}"))
        .and_then(|asked| checked(&allowed, asked))
        .and_then(|request| {
            let agent = agent(config().build(), allowed.clone());
            send(&agent, request, |from, to| onward(&allowed, from, to))
        })
        .and_then(|got| serde_json::to_vec(&got).map_err(|e| e.to_string()))
        .unwrap_or_else(|e| json!({"ok": false, "error": e}).to_string().into_bytes())
}

fn not_allowed(site: &str) -> String {
    format!(
        "This app has not been allowed to reach {site}. In FlowAgent, under Apps, you can allow \
         the sites it lists."
    )
}

/// The address, if it is one the app may reach.
fn address(allowed: &[String], url: url::Url) -> Result<Uri, String> {
    if url.scheme() != "https" {
        return Err("only https addresses can be reached".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("an address may not carry a name or password".into());
    }
    if url.port().is_some() {
        return Err("only the usual port of https can be reached".into());
    }
    let host = url.host_str().unwrap_or("");
    if !allowed.iter().any(|site| site == host) {
        return Err(not_allowed(host));
    }
    url.as_str()
        .parse()
        .map_err(|_| "that web address cannot be used".to_string())
}

/// Where a redirect from `from` may go on to: the same checks as the first
/// address, so it never leaves the sites the person allowed.
fn onward(allowed: &[String], from: &Uri, location: &str) -> Result<Uri, String> {
    url::Url::parse(&from.to_string())
        .and_then(|from| from.join(location))
        .map_err(|_| "the site sent this on to an address that cannot be read".to_string())
        .and_then(|to| address(allowed, to))
        .map_err(|why| format!("the site sent this on: {why}"))
}

/// The request, if every part of it may go out.
fn checked(allowed: &[String], asked: Asked) -> Result<Request<Option<String>>, String> {
    let url = url::Url::parse(&asked.url)
        .map_err(|_| "give a whole web address, starting with https://".to_string())?;
    let url = address(allowed, url)?;
    let method = match asked.method.as_deref().unwrap_or("GET") {
        "GET" => Method::GET,
        "HEAD" => Method::HEAD,
        "POST" => Method::POST,
        "PUT" => Method::PUT,
        "PATCH" => Method::PATCH,
        "DELETE" => Method::DELETE,
        other => return Err(format!("the method {other} cannot be used")),
    };
    if let Some(body) = &asked.body {
        if method == Method::GET || method == Method::HEAD {
            return Err("a request that only reads has no body".into());
        }
        if body.len() > LARGEST_SENT {
            return Err("what is sent is too large: at most 1 MB".into());
        }
    }
    let size: usize = asked
        .headers
        .iter()
        .map(|(name, value)| name.len() + value.len())
        .sum();
    if asked.headers.len() > MOST_HEADERS || size > LARGEST_HEADERS {
        return Err("there are too many headers".into());
    }
    let mut request = Request::builder().method(method).uri(url);
    for (name, value) in &asked.headers {
        let refused = || format!("the header {name} cannot be set");
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| refused())?;
        // These say where a request goes and how it is carried.
        let ours = [
            "host",
            "connection",
            "content-length",
            "transfer-encoding",
            "upgrade",
            "te",
            "trailer",
            "expect",
            "keep-alive",
        ];
        if ours.contains(&name.as_str()) || name.as_str().starts_with("proxy-") {
            return Err(refused());
        }
        let value = HeaderValue::from_str(value).map_err(|_| refused())?;
        request = request.header(name, value);
    }
    request.body(asked.body).map_err(|e| e.to_string())
}

/// How every request is made: redirects are left to `send` to judge, no proxy
/// stands between, and each exchange has a time limit.
fn config() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .proxy(None)
        .timeout_global(Some(LONGEST))
        .user_agent("FlowAgent")
}

fn agent(config: Config, allowed: Vec<String>) -> Agent {
    let gate = Gate {
        allowed,
        inner: DefaultResolver::default(),
    };
    Agent::with_parts(config, DefaultConnector::default(), gate)
}

/// Looks a name up for the connection about to be made, so that what is checked
/// is where it really goes: a name can be made to point inside the network.
#[derive(Debug)]
struct Gate {
    allowed: Vec<String>,
    inner: DefaultResolver,
}

impl Resolver for Gate {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let host = uri.host().unwrap_or("");
        let refused = |why: String| {
            ureq::Error::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                why,
            ))
        };
        if !self.allowed.iter().any(|site| site == host) {
            return Err(refused(not_allowed(host)));
        }
        let found = self.inner.resolve(uri, config, timeout)?;
        if found.iter().any(|address| !public(address.ip())) {
            return Err(refused(format!(
                "{host} points to an address inside this computer's network"
            )));
        }
        Ok(found)
    }
}

/// An address out on the internet, not this computer or its network.
fn public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => public_v6(v6),
    }
}

fn public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !(address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_documentation()
        || address.is_multicast()
        // "This network", and the reserved top with the broadcast address.
        || a == 0
        || a >= 240
        // Shared by a provider's customers, and used for testing.
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (18..20).contains(&b)))
}

fn public_v6(address: Ipv6Addr) -> bool {
    if let Some(v4) = address.to_ipv4_mapped() {
        return public_v4(v4);
    }
    let [first, second, ..] = address.segments();
    // Only the part of the addresses in use on the internet, without the ways
    // of carrying another address inside one.
    (first & 0xe000) == 0x2000
        && first != 0x2002
        && !(first == 0x2001 && (second == 0 || second == 0x0db8))
}

/// Sends the request, and follows a redirect only where `onward` lets it.
fn send(
    agent: &Agent,
    request: Request<Option<String>>,
    onward: impl Fn(&Uri, &str) -> Result<Uri, String>,
) -> Result<Got, String> {
    let failed = |e: ureq::Error| match e {
        ureq::Error::Timeout(_) => "the site took too long to answer".to_string(),
        ureq::Error::Io(io) => io.to_string(),
        other => format!("the site could not be reached: {other}"),
    };
    let (parts, mut body) = request.into_parts();
    let (mut method, mut uri, mut headers) = (parts.method, parts.uri, parts.headers);
    let mut moves = 0;
    let mut response = loop {
        let mut request = Request::builder().method(method.clone()).uri(uri.clone());
        if let Some(all) = request.headers_mut() {
            *all = headers.clone();
        }
        let response = match &body {
            Some(body) => agent.run(request.body(body.as_str()).map_err(|e| e.to_string())?),
            None => agent.run(request.body(()).map_err(|e| e.to_string())?),
        }
        .map_err(failed)?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok());
        let Some(location) = location.filter(|_| matches!(status, 301 | 302 | 303 | 307 | 308))
        else {
            break response;
        };
        moves += 1;
        if moves > MOST_MOVES {
            return Err("the site sends this on too many times".into());
        }
        let next = onward(&uri, location)?;
        // As a browser does: only 307 and 308 ask for the same thing again.
        if status == 303 || (status < 303 && method == Method::POST) {
            method = Method::GET;
            body = None;
            headers.remove("content-type");
        }
        // What was meant for one site is not handed to another.
        if next.host() != uri.host() {
            headers.remove("authorization");
            headers.remove("cookie");
        }
        uri = next;
    };
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let body = response
        .body_mut()
        .with_config()
        .limit(LARGEST_ANSWER)
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) => "the answer is larger than 5 MB".to_string(),
            other => failed(other),
        })?;
    Ok(Got {
        ok: true,
        status,
        content_type,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn addresses_inside_the_network_are_not_out_on_the_internet() {
        for inside in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fe80::1",
            "fc00::1",
            "fd12:3456::1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "2001:db8::1",
            "ff02::1",
        ] {
            assert!(!public(inside.parse().unwrap()), "{inside}");
        }
        for outside in [
            "93.184.216.34",
            "8.8.8.8",
            "2606:4700::1111",
            "::ffff:8.8.8.8",
        ] {
            assert!(public(outside.parse().unwrap()), "{outside}");
        }
    }

    #[test]
    fn a_name_that_points_inside_is_not_connected_to() {
        // As if a site the person allowed had been pointed at this computer.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let agent = agent(config().https_only(false).build(), vec!["127.0.0.1".into()]);
        let request = Request::get(format!("http://127.0.0.1:{port}/"))
            .body(None)
            .unwrap();

        let why = send(&agent, request, anywhere).err().unwrap();

        assert!(why.contains("inside this computer's network"), "{why}");
        assert!(listener.accept().is_err(), "a connection was made");
    }

    /// Reads the headers and all of the body. Closing with some of it unread
    /// would cut the line under the one who asked.
    fn whole_request(stream: &mut std::net::TcpStream) -> String {
        let mut all = Vec::new();
        let mut piece = [0; 4096];
        loop {
            let text = String::from_utf8_lossy(&all).to_lowercase();
            if let Some(head) = text.find("\r\n\r\n") {
                let body = text[..head]
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|length| length.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if all.len() >= head + 4 + body {
                    break;
                }
            }
            match stream.read(&mut piece) {
                Ok(0) | Err(_) => break,
                Ok(read) => all.extend_from_slice(&piece[..read]),
            }
        }
        String::from_utf8_lossy(&all).into_owned()
    }

    /// A small server on this computer that says `answer` once.
    fn server(answer: Vec<u8>) -> (u16, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (seen, request) = mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let asked = whole_request(&mut stream);
            let _ = seen.send(asked);
            let _ = stream.write_all(&answer);
        });
        (port, request)
    }

    /// As requests are really made, but allowed to stay on this computer.
    fn here() -> Agent {
        config().https_only(false).build().into()
    }

    fn get(port: u16) -> Request<Option<String>> {
        Request::get(format!("http://127.0.0.1:{port}/"))
            .body(None)
            .unwrap()
    }

    /// Lets a test's redirect go anywhere: what may is tried on its own.
    fn anywhere(_: &Uri, location: &str) -> Result<Uri, String> {
        location.parse().map_err(|_| "no address".to_string())
    }

    fn moved(status: &str, to: u16) -> Vec<u8> {
        format!(
            "HTTP/1.1 {status}\r\nLocation: http://127.0.0.1:{to}/new\r\nContent-Length: 0\r\n\r\n"
        )
        .into_bytes()
    }

    #[test]
    fn a_redirect_that_may_be_followed_is() {
        let (other, followed) =
            server(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nhere".to_vec());
        let (port, _) = server(moved("302 Found", other));

        let got = send(&here(), get(port), anywhere).unwrap();

        assert_eq!((got.status, got.body.as_str()), (200, "here"));
        assert!(followed.recv().unwrap().starts_with("GET /new "));
    }

    #[test]
    fn what_was_sent_goes_along_only_where_the_answer_asks_for_it() {
        for (status, line, body) in [
            ("303 See Other", "GET /new ", false),
            ("307 Moved", "POST /new ", true),
        ] {
            let (other, followed) =
                server(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec());
            let (port, _) = server(moved(status, other));
            let request = Request::post(format!("http://127.0.0.1:{port}/"))
                .header("Content-Type", "text/plain")
                .body(Some("secret words".to_string()))
                .unwrap();

            send(&here(), request, anywhere).unwrap();

            let asked = followed.recv().unwrap();
            assert!(asked.starts_with(line), "{asked}");
            assert_eq!(asked.contains("secret words"), body, "{asked}");
        }
    }

    #[test]
    fn a_redirect_that_may_not_be_followed_is_not() {
        let (other, followed) = server(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec());
        let (port, _) = server(moved("301 Moved Permanently", other));

        let why = send(&here(), get(port), |_, _| Err("not there".into()))
            .err()
            .unwrap();

        assert_eq!(why, "not there");
        assert!(followed.recv_timeout(Duration::from_millis(500)).is_err());
    }

    #[test]
    fn a_redirect_may_only_go_on_to_an_allowed_site_over_https() {
        let allowed = vec!["api.example.com".to_string(), "new.example.com".to_string()];
        let from: Uri = "https://api.example.com/latest".parse().unwrap();
        let go = |location: &str| onward(&allowed, &from, location).map(|to| to.to_string());

        assert_eq!(
            go("/v1/latest").unwrap(),
            "https://api.example.com/v1/latest"
        );
        assert_eq!(
            go("https://new.example.com/a?b=1").unwrap(),
            "https://new.example.com/a?b=1"
        );
        for (location, why) in [
            ("https://other.example.net/x", "other.example.net"),
            ("//other.example.net/x", "other.example.net"),
            ("http://api.example.com/x", "https"),
            ("https://api.example.com:8443/x", "port"),
            ("https://a:b@api.example.com/x", "name or password"),
        ] {
            let said = go(location).err().unwrap();
            assert!(said.contains(why), "{location}: {said}");
        }
    }

    #[test]
    fn an_answer_and_an_error_status_come_back() {
        let (port, asked) = server(
            b"HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 4\r\n\r\ngone"
                .to_vec(),
        );
        let request = Request::post(format!("http://127.0.0.1:{port}/here"))
            .header("X-Key", "k1")
            .body(Some("hello".to_string()))
            .unwrap();

        let got = send(&here(), request, anywhere).unwrap();

        assert_eq!((got.status, got.body.as_str()), (404, "gone"));
        assert_eq!(got.content_type, "text/plain");
        let asked = asked.recv().unwrap();
        assert!(asked.starts_with("POST /here "), "{asked}");
        assert!(asked.to_lowercase().contains("x-key: k1"), "{asked}");
    }

    #[test]
    fn an_answer_that_is_too_large_is_refused() {
        let mut answer = b"HTTP/1.1 200 OK\r\nContent-Length: 6000000\r\n\r\n".to_vec();
        answer.resize(answer.len() + 6_000_000, b'a');
        let (port, _) = server(answer);

        let why = send(&here(), get(port), anywhere).err().unwrap();

        assert!(why.contains("5 MB"), "{why}");
    }
}
