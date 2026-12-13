use std::fs;
use std::path::Path;
use std::process::Command;

use flow_app::apps::{box_command, AppWindows, Apps};

fn put(data: &Path, id: &str, manifest: &str) {
    let dir = data.join("apps").join(id);
    fs::create_dir_all(dir.join("files")).unwrap();
    fs::write(dir.join("app.json"), manifest).unwrap();
    fs::write(dir.join("files/index.html"), "<p>hi</p>").unwrap();
}

fn names(data: &Path) -> Vec<String> {
    Apps::new(data).list().into_iter().map(|a| a.id).collect()
}

#[test]
fn apps_are_listed_with_what_their_manifest_says() {
    let data = tempfile::tempdir().unwrap();
    put(
        data.path(),
        "crm",
        r#"{"name":"Customers","description":"Who to call.","version":2,"sites":["api.example.com"]}"#,
    );
    put(data.path(), "calculator", r#"{"name":"Calculator"}"#);

    let listed = Apps::new(data.path()).list();
    let crm = listed.iter().find(|a| a.id == "crm").unwrap();
    assert_eq!(crm.name, "Customers");
    assert_eq!(crm.description, "Who to call.");
    assert_eq!(crm.version, 2);
    assert_eq!(crm.sites, ["api.example.com"]);
    assert!(!crm.has_data);
    assert!(crm.changed > 0);
    let plain = listed.iter().find(|a| a.id == "calculator").unwrap();
    assert_eq!((plain.version, plain.description.as_str()), (1, ""));

    fs::create_dir_all(data.path().join("apps/crm/data")).unwrap();
    fs::write(data.path().join("apps/crm/data/app.db"), "x").unwrap();
    let listed = Apps::new(data.path()).list();
    assert!(listed.iter().find(|a| a.id == "crm").unwrap().has_data);
}

#[test]
fn folders_that_are_not_apps_are_left_out() {
    let data = tempfile::tempdir().unwrap();
    let apps = data.path().join("apps");
    put(data.path(), "good", r#"{"name":"Good"}"#);
    put(data.path(), "nameless", r#"{"name":"  "}"#);
    put(data.path(), "broken", "not json");
    put(data.path(), "Bad Id", r#"{"name":"Bad"}"#);
    put(data.path(), ".deleted-x", r#"{"name":"Gone"}"#);
    fs::create_dir_all(apps.join("empty")).unwrap();
    fs::create_dir_all(apps.join("no-page/files")).unwrap();
    fs::write(apps.join("no-page/app.json"), r#"{"name":"No page"}"#).unwrap();
    fs::write(apps.join("notes.txt"), "x").unwrap();

    assert_eq!(names(data.path()), ["good"]);
    assert!(Apps::new(&data.path().join("nowhere")).list().is_empty());
}

#[test]
fn an_app_is_deleted_with_everything_it_holds() {
    let data = tempfile::tempdir().unwrap();
    put(data.path(), "crm", r#"{"name":"Customers"}"#);
    put(data.path(), "other", r#"{"name":"Other"}"#);
    fs::create_dir_all(data.path().join("apps/crm/data")).unwrap();
    fs::write(data.path().join("apps/crm/data/app.db"), "x").unwrap();

    Apps::new(data.path()).delete("crm").unwrap();

    assert!(!data.path().join("apps/crm").exists());
    assert_eq!(fs::read_dir(data.path().join("apps")).unwrap().count(), 1);
    assert_eq!(names(data.path()), ["other"]);
}

#[test]
fn only_an_app_can_be_deleted() {
    let data = tempfile::tempdir().unwrap();
    put(data.path(), "crm", r#"{"name":"Customers"}"#);
    fs::create_dir_all(data.path().join("favorites")).unwrap();
    let apps = Apps::new(data.path());
    for bad in ["", "..", "../favorites", "crm/files", "missing", "con"] {
        assert!(apps.delete(bad).is_err(), "{bad}");
    }
    assert!(data.path().join("favorites").is_dir());
    assert_eq!(names(data.path()), ["crm"]);
}

#[cfg(windows)]
#[test]
fn an_app_with_a_file_in_use_is_not_half_deleted() {
    use std::os::windows::fs::OpenOptionsExt;

    let data = tempfile::tempdir().unwrap();
    put(data.path(), "crm", r#"{"name":"Customers"}"#);
    let held = data.path().join("apps/crm/files/index.html");
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&held)
        .unwrap();

    let refused = Apps::new(data.path()).delete("crm").unwrap_err();
    assert!(refused.contains("Close its window"), "{refused}");
    drop(handle);
    assert_eq!(names(data.path()), ["crm"]);
    assert!(data.path().join("apps/crm/app.json").is_file());
}

/// A stand-in for an app's window: it keeps what it is told, and ends when
/// nothing more can be said to it.
fn listener(out: &Path) -> Command {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "more", ">"]);
        command
    } else {
        let mut command = Command::new("sh");
        command.args(["-c", "cat > \"$0\""]);
        command
    };
    command.arg(out);
    command
}

#[test]
fn an_open_app_is_brought_forward_and_not_opened_twice() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("told.txt");
    let windows = AppWindows::default();

    assert!(windows
        .open("crm", || listener(&out), |_| {}, || {})
        .unwrap());
    assert!(!windows
        .open("crm", || panic!("opened twice"), |_| {}, || {})
        .unwrap());
    windows.close("crm");

    assert!(!windows.running("crm"));
    let told = fs::read_to_string(&out).unwrap();
    assert!(told.contains("front") && told.contains("close"), "{told}");
    // A window that was closed is opened again.
    assert!(windows
        .open("crm", || listener(&out), |_| {}, || {})
        .unwrap());
    windows.close("crm");
}

#[test]
fn what_a_window_says_is_heard_and_it_can_be_answered() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("told.txt");
    let windows = AppWindows::default();
    let (sender, heard) = std::sync::mpsc::channel();
    let talker = || {
        let (shell, flag) = if cfg!(windows) {
            ("cmd", "/C")
        } else {
            ("sh", "-c")
        };
        let mut command = Command::new(shell);
        command.args([flag, "echo ask me"]);
        command
    };

    let (gone, left) = std::sync::mpsc::channel();
    windows
        .open(
            "talker",
            talker,
            move |line| {
                let _ = sender.send(line);
            },
            move || {
                let _ = gone.send(());
            },
        )
        .unwrap();
    let said = heard.recv_timeout(std::time::Duration::from_secs(10));
    assert_eq!(said.unwrap().trim(), "ask me");
    // A window that ends by itself is noticed, after all it said was heard.
    assert!(left
        .recv_timeout(std::time::Duration::from_secs(10))
        .is_ok());

    windows
        .open("crm", || listener(&out), |_| {}, || {})
        .unwrap();
    assert!(windows.answer("crm", "answer 1 {}"));
    windows.close("crm");
    assert!(fs::read_to_string(&out).unwrap().contains("answer 1 {}"));
    assert!(!windows.answer("crm", "answer 2 {}"));
}

#[test]
fn closing_an_app_that_is_not_open_does_nothing() {
    AppWindows::default().close("crm");
}

#[test]
fn a_box_is_started_for_that_app_with_none_of_the_web_view_settings_of_this_one() {
    let command = box_command(Path::new("flowagent.exe"), Path::new("D:/data"), "crm");
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args, ["app", "crm", "--data", "D:/data"]);
    // Shared browser storage would let one app read another's, and the window
    // could not open beside FlowAgent's own.
    let removed: Vec<_> = command
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name)
        .collect();
    assert!(removed.contains(&std::ffi::OsStr::new("WEBVIEW2_USER_DATA_FOLDER")));
}
