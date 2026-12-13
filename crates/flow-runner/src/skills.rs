//! Puts only the skills a node asks for into a throwaway plugin, so a run does
//! not carry every installed skill in its context.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_yaml_ng::{Mapping, Value};

pub const PLUGIN_NAME: &str = "fa-node";

/// SKILL.md header fields that only describe a skill. Anything else, such as
/// `allowed-tools`, `hooks` or `model`, would let it overrule the flow.
const KEPT: [&str; 5] = [
    "description",
    "when_to_use",
    "argument-hint",
    "arguments",
    "disallowed-tools",
];

#[derive(Debug, thiserror::Error)]
pub enum SkillError {
    #[error("`{0}` is not a valid skill name")]
    BadName(String),
    #[error("skill `{0}` is not installed (looked for a folder with SKILL.md)")]
    NotFound(String),
    #[error("could not prepare skills: {0}")]
    Io(#[from] io::Error),
}

/// Project skills first, then the user's own.
pub fn skill_search_dirs(workdir: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![workdir.join(".claude").join("skills")];
    let config = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".claude")));
    dirs.extend(config.map(|dir| dir.join("skills")));
    dirs
}

pub fn find_skill(name: &str, dirs: &[PathBuf]) -> Result<PathBuf, SkillError> {
    // The name comes from a shared flow file, so it must not be able to
    // point anywhere outside a skills folder.
    if !flow_core::is_skill_name(name) {
        return Err(SkillError::BadName(name.into()));
    }
    dirs.iter()
        .map(|dir| dir.join(name))
        .find(|skill| skill.join("SKILL.md").is_file())
        .ok_or_else(|| SkillError::NotFound(name.into()))
}

/// The plugin lasts as long as the returned folder handle.
pub fn build_plugin(names: &[String], dirs: &[PathBuf]) -> Result<tempfile::TempDir, SkillError> {
    let plugin = tempfile::Builder::new().prefix("flowagent-").tempdir()?;
    let manifest = plugin.path().join(".claude-plugin");
    fs::create_dir_all(&manifest)?;
    fs::write(
        manifest.join("plugin.json"),
        format!(
            r#"{{"name":"{PLUGIN_NAME}","version":"0.0.1","description":"FlowAgent node skills"}}"#
        ),
    )?;
    for name in names {
        copy_dir(
            &find_skill(name, dirs)?,
            &plugin.path().join("skills").join(name),
            name,
        )?;
    }
    Ok(plugin)
}

/// Always writes a header of our own in front, so whatever the original file
/// said, only the fields we put there are read as settings.
fn sanitize(skill: &str, name: &str) -> String {
    let text = skill.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (header, body) = match text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
    {
        Some((header, rest)) => (header, rest.split_once('\n').map_or("", |(_, body)| body)),
        None => ("", text.as_str()),
    };

    let mut kept = Mapping::new();
    kept.insert("name".into(), name.into());
    match serde_yaml_ng::from_str::<Value>(header) {
        Ok(Value::Mapping(fields)) => {
            for key in KEPT {
                if let Some(value) = fields.get(key) {
                    kept.insert(key.into(), value.clone());
                }
            }
        }
        // Many published skills have headers that are not strict YAML.
        _ => {
            if let Some(line) = header.lines().find_map(|l| l.strip_prefix("description:")) {
                kept.insert("description".into(), line.trim().into());
            }
        }
    }
    // Text keys and plain values, so writing them back cannot fail.
    let header = serde_yaml_ng::to_string(&kept).unwrap_or_default();
    format!("---\n{header}---\n{body}")
}

/// Symlinks are skipped so that a skill cannot pull in files from elsewhere.
fn copy_dir(from: &Path, to: &Path, skill: &str) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir(&entry.path(), &target, skill)?;
        } else if kind.is_file() && entry.file_name().eq_ignore_ascii_case("SKILL.md") {
            let text = fs::read(entry.path())?;
            fs::write(target, sanitize(&String::from_utf8_lossy(&text), skill))?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
