use std::path::{Path, PathBuf};

use flow_app::{claude_status_as, ClaudeStatus, Profile, ProfileError, Profiles, OWN_ACCOUNT};

#[test]
fn a_new_account_gets_a_folder_of_its_own() {
    let data = tempfile::tempdir().unwrap();
    let profiles = Profiles::new(data.path());
    assert!(profiles.list().is_empty());

    let work = profiles.add("Work Pro").unwrap();
    assert_eq!(
        work,
        Profile {
            id: "work-pro".into(),
            name: "Work Pro".into()
        }
    );
    let folder = profiles.config_dir("work-pro").unwrap();
    assert!(folder.is_dir());
    assert!(folder.starts_with(data.path().join("accounts")));
    // The person's own Claude Code has no folder of ours.
    assert_eq!(profiles.config_dir(OWN_ACCOUNT), None);
    assert_eq!(profiles.config_dir("nobody"), None);
}

#[test]
fn accounts_are_remembered_between_runs_of_the_app() {
    let data = tempfile::tempdir().unwrap();
    Profiles::new(data.path()).add("Home").unwrap();
    Profiles::new(data.path()).add("Work").unwrap();
    let names: Vec<String> = Profiles::new(data.path())
        .list()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, ["Home", "Work"]);
}

#[test]
fn names_are_made_into_safe_unique_folder_names() {
    let data = tempfile::tempdir().unwrap();
    let profiles = Profiles::new(data.path());
    assert_eq!(profiles.add("My Pro #2!").unwrap().id, "my-pro-2");
    // The same name twice is two accounts.
    assert_eq!(profiles.add("My Pro #2!").unwrap().id, "my-pro-2-2");
    assert_eq!(profiles.add("../../etc").unwrap().id, "etc");
    // A name of nothing a folder can use still works.
    let odd = profiles.add("日本語").unwrap();
    assert!(
        !odd.id.is_empty()
            && odd
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
    );
    assert_eq!(profiles.add("   "), Err(ProfileError::NoName));
    assert_eq!(
        profiles.add(&"x".repeat(100)).unwrap().name.chars().count(),
        40
    );
    for profile in profiles.list() {
        assert!(profiles
            .config_dir(&profile.id)
            .unwrap()
            .starts_with(data.path()));
    }
}

#[test]
fn an_account_can_be_removed_with_its_folder_and_nothing_else() {
    let data = tempfile::tempdir().unwrap();
    let profiles = Profiles::new(data.path());
    let keep = profiles.add("Keep").unwrap();
    let gone = profiles.add("Gone").unwrap();
    let folder = profiles.config_dir(&gone.id).unwrap();
    std::fs::write(folder.join("credentials"), "x").unwrap();

    profiles.remove(&gone.id).unwrap();
    assert!(!folder.exists());
    assert_eq!(profiles.list(), [keep]);
    assert_eq!(profiles.remove(&gone.id), Err(ProfileError::NoSuchAccount));
    assert_eq!(
        profiles.remove(OWN_ACCOUNT),
        Err(ProfileError::NoSuchAccount)
    );
    assert_eq!(profiles.remove("../.."), Err(ProfileError::NoSuchAccount));
    assert!(data.path().join("accounts").is_dir());
}

/// A stand-in that reads who is signed in from the folder it was told to use.
fn stand_in(dir: &Path) -> PathBuf {
    std::fs::write(dir.join("own.txt"), r#"{"loggedIn":true}"#).unwrap();
    if cfg!(windows) {
        let program = dir.join("claude.cmd");
        let script =
            "@echo off\r\nif \"%1\"==\"--version\" (echo 2.1.300 (Claude Code) & exit /b 0)\r\n\
                      if \"%CLAUDE_CONFIG_DIR%\"==\"\" (type \"%~dp0own.txt\") else \
                      (type \"%CLAUDE_CONFIG_DIR%\\auth.txt\")\r\n";
        std::fs::write(&program, script).unwrap();
        program
    } else {
        let program = dir.join("claude");
        let script = "#!/bin/sh\nhere=$(dirname \"$0\")\nif [ \"$1\" = --version ]; then \
                      echo '2.1.300 (Claude Code)'; exit 0; fi\nif [ -z \"$CLAUDE_CONFIG_DIR\" ]; \
                      then cat \"$here/own.txt\"; else cat \"$CLAUDE_CONFIG_DIR/auth.txt\"; fi\n";
        std::fs::write(&program, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        program
    }
}

#[test]
fn each_account_is_asked_whether_it_is_signed_in_by_its_own_folder() {
    let data = tempfile::tempdir().unwrap();
    let program = stand_in(data.path());
    let profiles = Profiles::new(data.path());
    let second = profiles.add("Second").unwrap();
    let folder = profiles.config_dir(&second.id).unwrap();

    // Nobody has signed in to the new one yet.
    std::fs::write(folder.join("auth.txt"), r#"{"loggedIn":false}"#).unwrap();
    assert!(matches!(
        claude_status_as(Some(&program), Some(&folder)),
        ClaudeStatus::SignedOut { .. }
    ));
    // The person's own account is a different answer.
    assert!(matches!(
        claude_status_as(Some(&program), None),
        ClaudeStatus::Ready { .. }
    ));
    std::fs::write(folder.join("auth.txt"), r#"{"loggedIn":true}"#).unwrap();
    assert!(matches!(
        claude_status_as(Some(&program), Some(&folder)),
        ClaudeStatus::Ready { .. }
    ));
}

#[test]
fn signing_in_starts_claudes_own_login_as_that_account() {
    let data = tempfile::tempdir().unwrap();
    let marker = data.path().join("login.txt");
    let program = if cfg!(windows) {
        let program = data.path().join("claude.cmd");
        let script =
            "@echo off\r\n(echo %1 %2 & echo %CLAUDE_CONFIG_DIR%) > \"%~dp0login.txt\"\r\n";
        std::fs::write(&program, script).unwrap();
        program
    } else {
        let program = data.path().join("claude");
        let script = "#!/bin/sh\nhere=$(dirname \"$0\")\necho \"$1 $2\" > \"$here/login.txt\"\n\
                      echo \"$CLAUDE_CONFIG_DIR\" >> \"$here/login.txt\"\n";
        std::fs::write(&program, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        program
    };
    let folder = data.path().join("accounts").join("second");
    flow_app::sign_in(&program, Some(&folder)).unwrap();
    for _ in 0..100 {
        if let Ok(said) = std::fs::read_to_string(&marker) {
            if said.lines().count() >= 2 {
                let mut lines = said.lines();
                assert_eq!(lines.next().unwrap().trim(), "auth login");
                assert_eq!(lines.next().unwrap().trim(), folder.to_string_lossy());
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the login was never started");
}
