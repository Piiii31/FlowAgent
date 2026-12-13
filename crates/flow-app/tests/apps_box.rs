//! The rules of the box an app runs in.

use std::fs;
use std::path::{Path, PathBuf};

use flow_app::apps::{app_dir, may_navigate, safe_file_name, serve};

/// `<root>/secret.txt` beside `<root>/files`, the folder the app is served from.
fn app_with_secret() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("secret.txt"), "the secret").unwrap();
    let files = root.path().join("files");
    fs::create_dir_all(files.join("js")).unwrap();
    fs::write(files.join("index.html"), "<h1>hi</h1>").unwrap();
    fs::write(files.join("js/app.js"), "let a = 1;").unwrap();
    fs::write(files.join("run.exe"), "MZ").unwrap();
    (root, files)
}

#[test]
fn an_app_id_cannot_leave_the_apps_folder() {
    let data = Path::new("data");

    assert_eq!(
        app_dir(data, "my-crm-2"),
        Some(data.join("apps").join("my-crm-2"))
    );
    for bad in [
        "", "..", ".", "a/b", "a\\b", "C:", "-x", "Crm", "con", "nul",
    ] {
        assert_eq!(app_dir(data, bad), None, "{bad:?}");
    }
    assert_eq!(app_dir(data, &"a".repeat(65)), None);
}

#[test]
fn the_apps_own_files_are_served_with_their_kind() {
    let (_root, files) = app_with_secret();

    let page = serve(&files, "/");
    assert_eq!(page.status, 200);
    assert_eq!(page.content_type, "text/html; charset=utf-8");
    assert_eq!(page.body, b"<h1>hi</h1>");

    let script = serve(&files, "/js/app.js");
    assert_eq!(script.status, 200);
    assert_eq!(script.content_type, "text/javascript; charset=utf-8");
    assert_eq!(serve(&files, "/js/app%2Ejs").status, 200);
}

#[test]
fn nothing_outside_the_app_is_served() {
    let (_root, files) = app_with_secret();

    for path in [
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/..%2Fsecret.txt",
        "/js/..%5C..%5Csecret.txt",
        "/js/%2e%2e/%2e%2e/secret.txt",
        "//secret.txt",
        "/C:/Windows/win.ini",
        "/index.html::$DATA",
        "/index.html%00.js",
        "/CON",
        "/nul.html",
        "/js",
        "/missing.js",
        "/%zz",
    ] {
        let served = serve(&files, path);
        assert_eq!(served.status, 404, "{path}");
        assert!(served.body.is_empty(), "{path}");
    }
}

#[cfg(windows)]
#[test]
fn a_link_to_a_folder_outside_the_app_is_not_followed() {
    let (root, files) = app_with_secret();
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(files.join("out"))
        .arg(root.path())
        .output()
        .unwrap();
    assert!(made.status.success(), "the link could not be made");
    assert!(files.join("out/secret.txt").is_file());

    assert_eq!(serve(&files, "/out/secret.txt").status, 404);
}

#[test]
fn only_the_kinds_of_file_an_app_needs_are_served() {
    let (_root, files) = app_with_secret();

    assert_eq!(serve(&files, "/run.exe").status, 404);
}

#[test]
fn the_box_only_shows_its_own_pages() {
    assert!(may_navigate("http://flowapp.localhost/"));
    assert!(may_navigate(
        "http://flowapp.localhost/customers.html?id=2#top"
    ));
    for url in [
        "https://example.com/",
        "http://flowapp.localhost.example.com/",
        "http://flowapp.localhost@example.com/",
        "http://flowapp.localhost:81/",
        "https://flowapp.localhost/",
        "file:///C:/Windows/win.ini",
        "data:text/html,hi",
        "about:blank",
        "ms-settings:display",
        "javascript:alert(1)",
    ] {
        assert!(!may_navigate(url), "{url}");
    }
}

#[test]
fn every_app_gets_the_kit_and_cannot_replace_it() {
    let (_root, files) = app_with_secret();
    fs::create_dir_all(files.join("kit")).unwrap();
    fs::write(files.join("kit/flow.js"), "// mine").unwrap();

    for (path, kind) in [
        ("/kit/flow.js", "text/javascript; charset=utf-8"),
        ("/kit/flow.css", "text/css; charset=utf-8"),
        ("/kit/preact.js", "text/javascript; charset=utf-8"),
        ("/kit/icons.js", "text/javascript; charset=utf-8"),
        ("/kit/inter.woff2", "font/woff2"),
    ] {
        let served = serve(&files, path);
        assert_eq!(served.status, 200, "{path}");
        assert_eq!(served.content_type, kind, "{path}");
        assert!(
            !served.body.is_empty() && served.body != b"// mine",
            "{path}"
        );
    }
    assert_eq!(serve(&files, "/kit/nothing.js").status, 404);
    assert_eq!(serve(&files, "/kit/../../secret.txt").status, 404);
}

#[test]
fn a_file_name_an_app_suggests_is_only_a_name() {
    assert_eq!(safe_file_name("customers 2026.csv"), "customers 2026.csv");
    assert_eq!(safe_file_name("..\\..\\Startup/run.bat"), "run.bat");
    assert_eq!(safe_file_name("a:b*c?.txt"), "abc.txt");
    assert_eq!(safe_file_name("  \u{202e}exe.txt. "), "exe.txt");
    for empty in ["", "..", "/", "con", "NUL.txt"] {
        assert_eq!(safe_file_name(empty), "export.txt", "{empty:?}");
    }
    assert_eq!(safe_file_name(&"a".repeat(500)).chars().count(), 100);
}
