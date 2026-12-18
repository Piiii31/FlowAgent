use flow_app::{builtin_plugin, handbook, is_builtin_skill};

const NAMES: [&str; 8] = [
    "connect",
    "find-skills",
    "flows",
    "handbook",
    "judge-skill",
    "keys",
    "outputs",
    "save-tokens",
];

fn skill(plugin: &std::path::Path, name: &str) -> String {
    let path = plugin.join("skills").join(name).join("SKILL.md");
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_plugin_holds_each_of_flowagents_skills_under_its_own_name() {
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
fn the_handbook_tells_any_model_what_flowagent_is_and_to_look_before_giving_up() {
    let text = handbook();

    for word in ["flow", "skill", "connector", "program from GitHub", "token"] {
        assert!(text.contains(word), "{word}: {text}");
    }
    assert!(
        text.contains("Never say \"I cannot do that\" before you have looked"),
        "{text}"
    );
    assert!(text.contains("flowagent:connect"), "{text}");
    // It is for every provider, so it does not tie the person to one company.
    assert!(!text.contains("Claude Code"), "{text}");
    // Short enough to be sent at the start of every conversation.
    assert!(
        text.split_whitespace().count() < 600,
        "{} words",
        text.split_whitespace().count()
    );
}

#[test]
fn the_guides_it_points_to_exist_and_give_the_blocks_the_app_reads() {
    let plugin = builtin_plugin().unwrap();

    let connect = skill(plugin.path(), "connect");
    assert!(connect.contains("<connectors-needed>"), "{connect}");
    assert!(connect.contains("<key-needed>"), "{connect}");
    // The window does not read a request for programs, so the guide must not offer one.
    assert!(!connect.contains("<tools-needed>"), "{connect}");
    let keys = skill(plugin.path(), "keys");
    assert!(keys.contains("OpenRouter"), "{keys}");
    assert!(
        keys.contains("Never ask them to paste a key into this chat"),
        "{keys}"
    );
    let outputs = skill(plugin.path(), "outputs");
    assert!(outputs.contains(".png"), "{outputs}");
    assert!(outputs.contains("path"), "{outputs}");
}
