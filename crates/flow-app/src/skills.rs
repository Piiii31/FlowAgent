//! The skills a flow run from this folder could use.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use flow_runner::skill_search_dirs;

/// Name and description of each, by name. A project skill hides the user's own
/// of the same name, as in a run.
pub fn available_skills(workdir: &Path) -> Vec<(String, String)> {
    let mut found = BTreeMap::new();
    for dir in skill_search_dirs(workdir) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !flow_core::is_skill_name(&name) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(entry.path().join("SKILL.md")) {
                found.entry(name).or_insert_with(|| about(&text));
            }
        }
    }
    found.into_iter().collect()
}

/// The `description` in the header, on one line.
pub(crate) fn about(skill: &str) -> String {
    let text = skill.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    text.strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
        .and_then(|(header, _)| serde_yaml_ng::from_str::<serde_yaml_ng::Value>(header).ok())
        .and_then(|header| {
            header
                .get("description")
                .and_then(|d| d.as_str())
                .map(str::to_string)
        })
        .map(|about| about.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default()
}
