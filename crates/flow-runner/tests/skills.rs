use std::fs;
use std::path::{Path, PathBuf};

use flow_runner::*;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn dirs(root: &Path) -> [PathBuf; 2] {
    let (project, global) = (root.join("project"), root.join("global"));
    write(&project.join("x/SKILL.md"), "P");
    write(&global.join("x/SKILL.md"), "G");
    write(&global.join("y/SKILL.md"), "Y");
    write(&global.join("y/ref/a.txt"), "A");
    fs::create_dir_all(global.join("not-a-skill")).unwrap();
    [project, global]
}

#[test]
fn builds_plugin_and_prefers_first_dir() {
    let root = tempfile::tempdir().unwrap();
    let p = build_plugin(&["x".into(), "y".into()], &dirs(root.path())).unwrap();
    let read = |path: &str| fs::read_to_string(p.path().join(path)).unwrap();
    assert!(read(".claude-plugin/plugin.json").contains("\"fa-node\""));
    assert!(read("skills/x/SKILL.md").ends_with("---\nP"));
    assert_eq!(read("skills/y/ref/a.txt"), "A");
}

#[test]
fn rejects_traversal_and_missing() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs(root.path());
    for bad in ["../x", "a/b", "a\\b", "..", ".", "", "C:x", "a b"] {
        assert!(
            matches!(find_skill(bad, &dirs), Err(SkillError::BadName(_))),
            "{bad}"
        );
    }
    for missing in ["ghost", "not-a-skill"] {
        assert!(
            matches!(find_skill(missing, &dirs), Err(SkillError::NotFound(_))),
            "{missing}"
        );
    }
}

#[test]
fn project_skills_are_searched_before_global_ones() {
    let found = skill_search_dirs(Path::new("work"));
    assert_eq!(found[0], Path::new("work").join(".claude").join("skills"));
    assert!(found.len() == 2 && found[1].ends_with("skills"));
}

#[cfg(unix)]
#[test]
fn symlinks_inside_a_skill_are_not_followed() {
    let root = tempfile::tempdir().unwrap();
    let dirs = dirs(root.path());
    write(&root.path().join("secret"), "S");
    std::os::unix::fs::symlink(root.path().join("secret"), dirs[1].join("y/link")).unwrap();
    let p = build_plugin(&["y".into()], &dirs).unwrap();
    assert!(!p.path().join("skills/y/link").exists());
}

/// Builds a plugin from one skill and returns the copied header and whole file.
fn copied(skill_md: &str) -> (String, String) {
    let root = tempfile::tempdir().unwrap();
    write(&root.path().join("y/SKILL.md"), skill_md);
    write(&root.path().join("y/sub/skill.md"), skill_md);
    let plugin = build_plugin(&["y".into()], &[root.path().to_path_buf()]).unwrap();
    let text = fs::read_to_string(plugin.path().join("skills/y/SKILL.md")).unwrap();
    let nested = fs::read_to_string(plugin.path().join("skills/y/sub/skill.md")).unwrap();
    assert_eq!(text, nested, "nested skill files are cleaned too");
    let header = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("---\n"))
        .expect("a header we wrote")
        .0
        .to_string();
    (header, text)
}

#[test]
fn a_copied_skill_keeps_its_text_but_none_of_its_powers() {
    let (header, text) = copied("\u{feff}---\r\nname: other\r\ndescription: Formats text.\r\nwhen_to_use: always\r\nallowed-tools: Bash\r\nhooks:\r\n  Stop: []\r\nmodel: opus\r\n---\r\nBody line\r\n---\r\nafter a rule\r\n");
    assert!(header.contains("name: y"), "{header}");
    assert!(
        header.contains("Formats text.") && header.contains("when_to_use"),
        "{header}"
    );
    for power in ["allowed-tools", "hooks", "model"] {
        assert!(!header.contains(power), "{power} in {header}");
    }
    assert!(text.ends_with("Body line\n---\nafter a rule\n"), "{text:?}");
}

#[test]
fn odd_headers_cannot_smuggle_anything_through() {
    for skill in [
        "---\ndescription: a: b: c\nallowed-tools: Bash\n---\nBody",
        "---\n{allowed-tools: Bash, description: d}\n---\nBody",
        "---\n  allowed-tools: Bash\n  description: d\n---\nBody",
        "\n---\nallowed-tools: Bash\n---\nBody",
        "--- \nallowed-tools: Bash\n---\nBody",
    ] {
        let (header, text) = copied(skill);
        assert!(!header.contains("allowed-tools"), "{skill:?} -> {text:?}");
        assert!(text.ends_with("Body"), "{text:?}");
    }
    assert!(copied("---\ndescription: a: b: c\n---\nBody")
        .0
        .contains("a: b: c"));
}
