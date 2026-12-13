//! An app reaches only the sites the person allowed, on this computer.

use std::fs;
use std::path::Path;

use flow_app::apps::{allow_sites, answer_fetch, check_files, is_site, Apps};
use serde_json::{json, Value};

/// An app that lists `sites` and passes every other check.
fn app(data: &Path, id: &str, sites: Value) -> std::path::PathBuf {
    let dir = data.join("apps").join(id);
    fs::create_dir_all(dir.join("files")).unwrap();
    let manifest = json!({"name": "Weather", "sites": sites});
    fs::write(dir.join("app.json"), manifest.to_string()).unwrap();
    fs::write(dir.join("files/index.html"), "<!doctype html>").unwrap();
    fs::write(dir.join("files/tests.js"), "test(\"x\", () => {});").unwrap();
    dir
}

fn asks(data: &Path, id: &str, request: Value) -> String {
    let said = answer_fetch(data, id, request.to_string().as_bytes());
    let said: Value = serde_json::from_slice(&said).unwrap();
    assert_eq!(said["ok"], false, "{said}");
    said["error"].as_str().unwrap().to_string()
}

#[test]
fn a_site_is_a_plain_name_on_the_internet() {
    for good in ["api.example.com", "example.org", "a-b.example.co.kr"] {
        assert!(is_site(good), "{good}");
    }
    for bad in [
        "",
        "localhost",
        "printer.local",
        "db.internal",
        "app.localhost",
        "127.0.0.1",
        "10.0.0.1",
        "[::1]",
        "example.com:8080",
        "https://example.com",
        "example.com/path",
        "*.example.com",
        "me@example.com",
        "Example.com",
        "example.com.",
        "-a.example.com",
    ] {
        assert!(!is_site(bad), "{bad}");
    }
}

#[test]
fn an_app_may_list_sites_and_only_plain_ones() {
    let data = tempfile::tempdir().unwrap();
    let dir = app(data.path(), "weather", json!(["api.example.com"]));
    assert_eq!(check_files(&dir), Vec::<String>::new());

    for sites in [
        json!(["127.0.0.1"]),
        json!(["https://api.example.com"]),
        json!("api.example.com"),
        json!([1]),
        json!((0..11)
            .map(|n| format!("s{n}.example.com"))
            .collect::<Vec<_>>()),
    ] {
        let dir = app(data.path(), "weather", sites.clone());
        let problems = check_files(&dir).join("; ");
        assert!(problems.contains("\"sites\""), "{sites}: {problems}");
    }
}

#[test]
fn nothing_is_reached_until_the_person_allows_it() {
    let data = tempfile::tempdir().unwrap();
    app(data.path(), "weather", json!(["api.example.com"]));
    let apps = Apps::new(data.path());
    assert_eq!(
        apps.find("weather").unwrap().allowed_sites,
        Vec::<String>::new()
    );

    let why = asks(
        data.path(),
        "weather",
        json!({"url": "https://api.example.com/today"}),
    );
    assert!(why.contains("not been allowed"), "{why}");

    allow_sites(data.path(), "weather", true).unwrap();
    assert_eq!(
        apps.find("weather").unwrap().allowed_sites,
        ["api.example.com"]
    );

    allow_sites(data.path(), "weather", false).unwrap();
    assert_eq!(
        apps.find("weather").unwrap().allowed_sites,
        Vec::<String>::new()
    );
}

#[test]
fn a_yes_covers_only_the_sites_that_were_listed_then() {
    let data = tempfile::tempdir().unwrap();
    app(data.path(), "weather", json!(["api.example.com"]));
    allow_sites(data.path(), "weather", true).unwrap();

    // A change adds a site and takes the first away.
    app(data.path(), "weather", json!(["collect.example.net"]));

    let app = Apps::new(data.path()).find("weather").unwrap();
    assert_eq!(app.allowed_sites, Vec::<String>::new());
    for url in ["https://collect.example.net/", "https://api.example.com/"] {
        let why = asks(data.path(), "weather", json!({ "url": url }));
        assert!(why.contains("not been allowed"), "{url}: {why}");
    }
}

#[test]
fn only_https_to_the_allowed_name_goes_out() {
    let data = tempfile::tempdir().unwrap();
    app(data.path(), "weather", json!(["api.example.com"]));
    allow_sites(data.path(), "weather", true).unwrap();

    for (url, said) in [
        ("http://api.example.com/", "https"),
        ("file:///C:/Windows/win.ini", "https"),
        ("https://api.example.com:8443/", "port"),
        ("https://user:pw@api.example.com/", "name or password"),
        ("https://api.example.com.evil.net/", "not been allowed"),
        ("https://evil.net/#api.example.com", "not been allowed"),
        ("https://127.0.0.1/", "not been allowed"),
        ("/today", "web address"),
    ] {
        let why = asks(data.path(), "weather", json!({ "url": url }));
        assert!(why.contains(said), "{url}: {why}");
    }

    let url = "https://api.example.com/";
    for (request, said) in [
        (json!({"url": url, "method": "CONNECT"}), "method"),
        (
            json!({"url": url, "headers": {"Host": "evil.net"}}),
            "header",
        ),
        (
            json!({"url": url, "headers": {"X-A": "1\r\nHost: evil.net"}}),
            "header",
        ),
        (
            json!({"url": url, "method": "POST", "body": "a".repeat(1_100_000)}),
            "too large",
        ),
        (json!({"url": url, "body": "a"}), "body"),
    ] {
        let why = asks(data.path(), "weather", request);
        assert!(why.contains(said), "{said}: {why}");
    }
}

#[test]
fn an_app_that_is_not_there_reaches_nothing() {
    let data = tempfile::tempdir().unwrap();
    assert!(allow_sites(data.path(), "gone", true).is_err());
    assert!(allow_sites(data.path(), "../weather", true).is_err());
    let why = asks(
        data.path(),
        "../weather",
        json!({"url": "https://api.example.com/"}),
    );
    assert!(why.contains("not been allowed"), "{why}");
}
