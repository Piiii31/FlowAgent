use std::path::Path;

use flow_app::{editable, list_folder, make_folder, FileError};

fn write(root: &Path, relative: &str, content: &[u8]) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn names(root: &Path, relative: &str) -> Vec<String> {
    list_folder(root, relative)
        .unwrap()
        .into_iter()
        .map(|e| if e.dir { e.name + "/" } else { e.name })
        .collect()
}

#[test]
fn folders_come_first_and_git_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "zeta.txt", b"z");
    write(dir.path(), "Alpha.txt", b"a");
    write(dir.path(), "src/main.rs", b"fn main() {}");
    write(dir.path(), ".git/HEAD", b"ref");
    write(dir.path(), ".env", b"x");

    assert_eq!(
        names(dir.path(), ""),
        ["src/", ".env", "Alpha.txt", "zeta.txt"]
    );
    assert_eq!(names(dir.path(), "src"), ["main.rs"]);
    let size = list_folder(dir.path(), "src").unwrap()[0].size;
    assert_eq!(size, 12);
}

#[test]
fn nothing_outside_the_folder_can_be_listed() {
    let outer = tempfile::tempdir().unwrap();
    write(outer.path(), "secret.txt", b"secret");
    let root = outer.path().join("work");
    std::fs::create_dir(&root).unwrap();
    let absolute = outer.path().join("secret.txt");

    for asked in [
        "..",
        "../secret.txt",
        "a/../../secret.txt",
        absolute.to_str().unwrap(),
    ] {
        assert!(
            matches!(list_folder(&root, asked), Err(FileError::Outside)),
            "{asked}"
        );
    }
}

#[test]
fn a_new_folder_is_made_where_it_was_asked() {
    let dir = tempfile::tempdir().unwrap();

    let made = make_folder(dir.path(), "My project").unwrap();

    assert!(made.is_dir());
    assert_eq!(made, dir.path().join("My project"));
    assert!(matches!(
        make_folder(dir.path(), "My project"),
        Err(FileError::Exists(_))
    ));
}

#[test]
fn a_folder_name_that_would_go_elsewhere_or_not_work_is_refused() {
    let dir = tempfile::tempdir().unwrap();

    for name in [
        "", " ", ".", "..", "a/b", "a\\b", "c:", "what?", "con", "NUL.txt", "end.", "end ",
    ] {
        assert!(
            matches!(make_folder(dir.path(), name), Err(FileError::BadName(_))),
            "{name:?} should be refused"
        );
    }
}

#[test]
fn only_ordinary_files_in_the_folder_may_be_edited_without_asking() {
    let outer = tempfile::tempdir().unwrap();
    let root = outer.path().join("work");
    write(&root, "src/main.rs", b"x");

    for path in ["src/main.rs", "new/deeper/file.txt"] {
        assert!(editable(&root, Path::new(path)), "{path}");
        assert!(editable(&root, &root.join(path)), "{path} in full");
    }
    for path in [
        "../beside.txt",
        "src/../../beside.txt",
        ".claude/settings.json",
        ".Claude/settings.json",
        "src/.claude/skills/x/SKILL.md",
        ".git/hooks/pre-commit",
        // Windows would drop the dot or the space and open `.claude`.
        ".claude./settings.json",
        ".claude /settings.json",
        ".claude::$INDEX_ALLOCATION/settings.json",
    ] {
        assert!(!editable(&root, Path::new(path)), "{path}");
    }
    assert!(!editable(&root, &outer.path().join("beside.txt")));
}
