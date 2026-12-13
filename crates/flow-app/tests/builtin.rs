use flow_app::{builtin_plugin, is_builtin_skill};

const NAMES: [&str; 5] = ["apps", "find-skills", "flows", "judge-skill", "save-tokens"];

fn skill(plugin: &std::path::Path, name: &str) -> String {
    let path = plugin.join("skills").join(name).join("SKILL.md");
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_plugin_holds_each_of_the_apps_skills_under_its_own_name() {
    let plugin = builtin_plugin().unwrap();

    let manifest = plugin.path().join(".claude-plugin/plugin.json");
    let manifest = std::fs::read_to_string(manifest).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(manifest["name"], "flowagent");

    let mut found: Vec<String> = std::fs::read_dir(plugin.path().join("skills"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    found.sort();
    assert_eq!(found, NAMES);
    for name in NAMES {
        let text = skill(plugin.path(), name);
        let header = format!("---\nname: {name}\ndescription: ");
        assert!(text.starts_with(&header), "{name}: {text}");
    }
}

#[test]
fn the_flows_skill_says_how_a_change_is_given_and_what_a_flow_file_is() {
    let plugin = builtin_plugin().unwrap();

    let text = skill(plugin.path(), "flows");

    assert!(text.contains("<flow-file>"), "{text}");
    assert!(text.contains("flowagent: 1"), "{text}");
    assert!(text.contains("Step types:"), "{text}");
}

#[test]
fn only_these_count_as_the_apps_own() {
    assert!(is_builtin_skill("flowagent:flows"));
    assert!(!is_builtin_skill("flows"));
    assert!(!is_builtin_skill("fa-node:flows"));
    assert!(!is_builtin_skill("flowagent:flows-and-more"));
}

#[test]
fn the_apps_skill_names_the_kit_and_only_icons_that_are_there() {
    let plugin = builtin_plugin().unwrap();

    let text = skill(plugin.path(), "apps");

    for part in [
        "files/index.html",
        "files/tests.js",
        "db.migrate",
        "/kit/flow.css",
        ".dialog-actions",
        "\"buttons\"",
        "runFlow",
        "answerRun",
    ] {
        assert!(text.contains(part), "{part}");
    }
    let kit = include_str!("../kit/flow.js");
    for part in ["export async function runFlow", "export function answerRun"] {
        assert!(kit.contains(part), "{part}");
    }
    let icons = include_str!("../kit/icons.js");
    let listed = text
        .lines()
        .find_map(|line| line.strip_prefix("Icon names: "))
        .expect("a line of icon names");
    assert!(listed.split(' ').count() > 40);
    for name in listed.split(' ') {
        assert!(icons.contains(&format!("\"{name}\":")), "no icon {name}");
    }
}
