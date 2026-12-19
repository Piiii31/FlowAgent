//! Noon's own instructions, written as skills. The Agent panel loads them
//! as a plugin of their own, so Claude reads one only when it needs it. They are
//! kept nowhere the person's skills are, so no list shows them and no step is
//! offered them.

use std::fs;
use std::io;

const PLUGIN: &str = "flowagent";

const BUILTIN: [(&str, &str); 9] = [
    ("conduct", include_str!("../builtin/conduct/SKILL.md")),
    ("connect", include_str!("../builtin/connect/SKILL.md")),
    ("handbook", include_str!("../builtin/handbook/SKILL.md")),
    ("keys", include_str!("../builtin/keys/SKILL.md")),
    ("outputs", include_str!("../builtin/outputs/SKILL.md")),
    (
        "find-skills",
        include_str!("../builtin/find-skills/SKILL.md"),
    ),
    (
        "flows",
        concat!(
            include_str!("../builtin/flows/SKILL.md"),
            "\n",
            include_str!("../builtin/flows/file-format.md"),
        ),
    ),
    (
        "judge-skill",
        include_str!("../builtin/judge-skill/SKILL.md"),
    ),
    (
        "save-tokens",
        include_str!("../builtin/save-tokens/SKILL.md"),
    ),
];

/// The flow file alone, for a model that writes flows and does not load skills by itself.
pub(crate) const FLOW_FORMAT: &str = include_str!("../builtin/flows/file-format.md");

/// The plugin lasts as long as the returned folder handle.
pub fn builtin_plugin() -> io::Result<tempfile::TempDir> {
    let plugin = tempfile::Builder::new().prefix("flowagent-").tempdir()?;
    let manifest = plugin.path().join(".claude-plugin");
    fs::create_dir_all(&manifest)?;
    fs::write(
        manifest.join("plugin.json"),
        format!(r#"{{"name":"{PLUGIN}","version":"0.0.1","description":"How Noon works"}}"#),
    )?;
    for (name, text) in BUILTIN {
        let dir = plugin.path().join("skills").join(name);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("SKILL.md"), text)?;
    }
    Ok(plugin)
}

/// What one of these says, without its header.
pub(crate) fn guidance(name: &str) -> &'static str {
    let text = BUILTIN.iter().find(|(ours, _)| *ours == name);
    let text = text.map_or("", |(_, text)| text);
    let body = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"));
    body.map_or(text, |(_, body)| body).trim()
}

/// What every model is told about Noon at the start of a conversation.
pub fn handbook() -> &'static str {
    guidance("handbook")
}

/// Whether the name, as Claude calls it, is one of these.
pub fn is_builtin_skill(skill: &str) -> bool {
    skill.split_once(':').is_some_and(|(plugin, name)| {
        plugin == PLUGIN && BUILTIN.iter().any(|(ours, _)| *ours == name)
    })
}
