//! What a skill would be able to do, told before it is installed.
//!
//! An installed skill is also used by the person's everyday Claude Code, where
//! none of FlowAgent's limits apply.

use serde_yaml_ng::Value;

use crate::SkillFiles;

#[derive(Debug, Default)]
pub struct Report {
    /// Things that run commands or grant tools without asking.
    pub risky: Vec<String>,
    /// Things worth reading first.
    pub notes: Vec<String>,
}

const SCRIPTS: [&str; 12] = [
    "sh", "bash", "zsh", "ps1", "bat", "cmd", "py", "js", "mjs", "cjs", "ts", "rb",
];

pub fn scan(skill: &SkillFiles) -> Report {
    let mut report = Report::default();
    let mut scripts = Vec::new();
    for file in &skill.files {
        let name = file.path.rsplit('/').next().unwrap_or(&file.path);
        if name.eq_ignore_ascii_case("SKILL.md") {
            let text = String::from_utf8_lossy(&file.bytes);
            scan_instructions(&file.path, &text, &mut report);
        }
        let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        let is_script = extension.is_some_and(|e| SCRIPTS.contains(&e.as_str()));
        if is_script || file.executable || file.bytes.starts_with(b"#!") {
            scripts.push(file.path.as_str());
        }
    }
    if !scripts.is_empty() {
        report
            .notes
            .push(format!("contains scripts: {}", scripts.join(", ")));
    }
    if !skill.skipped.is_empty() {
        report.notes.push(format!(
            "links that are not installed: {}",
            skill.skipped.join(", ")
        ));
    }
    report
}

fn scan_instructions(path: &str, text: &str, report: &mut Report) {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (header, body) = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
        .unwrap_or(("", &text));

    if let Some(tools) = field(header, "allowed-tools") {
        report
            .risky
            .push(format!("{path} gives itself tools without asking: {tools}"));
    }
    if field(header, "hooks").is_some() {
        report
            .risky
            .push(format!("{path} runs its own commands through hooks"));
    }
    // Claude Code runs !`command` and ```! blocks as the skill loads.
    let runs = body.contains("!`")
        || body
            .lines()
            .any(|line| line.trim_start().starts_with("```!"));
    if runs {
        report
            .risky
            .push(format!("{path} runs shell commands when it is loaded"));
    }
    if body.contains("Bash") {
        report.notes.push(format!("{path} asks Claude to use Bash"));
    }
}

/// A header field as text. Many published headers are not strict YAML, so the
/// lines are read too.
fn field(header: &str, name: &str) -> Option<String> {
    let parsed = serde_yaml_ng::from_str::<Value>(header).ok();
    if let Some(value) = parsed.as_ref().and_then(|v| v.get(name)) {
        return Some(match value {
            Value::String(text) => text.clone(),
            Value::Sequence(items) => items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            _ => "see the file".into(),
        });
    }
    header.lines().find_map(|line| {
        let rest = line.strip_prefix(name)?.trim_start().strip_prefix(':')?;
        Some(rest.trim().to_string())
    })
}
