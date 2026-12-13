//! Writing a skill into a skills folder, with a note of where it came from.
//! FlowAgent only ever replaces or removes folders that carry that note.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flow_core::is_skill_name;
use serde::{Deserialize, Serialize};

use crate::{HubError, SkillFiles};

const NOTE: &str = ".flowagent.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    pub repo: String,
    pub path: String,
    pub sha: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Installed {
    pub name: String,
    pub path: PathBuf,
    /// Missing for skills FlowAgent did not install.
    pub origin: Option<Origin>,
}

fn skill_folder(skills: &Path, name: &str) -> Result<PathBuf, HubError> {
    match is_skill_name(name) {
        true => Ok(skills.join(name)),
        false => Err(HubError::BadName(name.into())),
    }
}

fn origin_of(folder: &Path) -> Option<Origin> {
    serde_json::from_slice(&fs::read(folder.join(NOTE)).ok()?).ok()
}

/// Puts the skill in `skills/name` all at once: a failure leaves no half of it.
pub fn install(
    skill: &SkillFiles,
    name: &str,
    origin: &Origin,
    skills: &Path,
    replace: bool,
) -> Result<PathBuf, HubError> {
    let folder = skill_folder(skills, name)?;
    if folder.exists() {
        if origin_of(&folder).is_none() {
            return Err(HubError::NotOurs(name.into()));
        }
        if !replace {
            return Err(HubError::Exists(name.into()));
        }
    }
    fs::create_dir_all(skills)?;
    let building = tempfile::Builder::new()
        .prefix(".flowagent-new-")
        .tempdir_in(skills)?;
    for file in &skill.files {
        let target = building.path().join(&file.path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, &file.bytes)?;
        if file.executable {
            make_executable(&target)?;
        }
    }
    let note = serde_json::to_vec_pretty(origin).map_err(io::Error::from)?;
    fs::write(building.path().join(NOTE), note)?;

    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    fs::rename(building.path(), &folder)?;
    // The folder now lives under its real name, so there is nothing to delete.
    let _ = building.keep();
    Ok(folder)
}

/// Every skill in a skills folder, by name.
pub fn installed(skills: &Path) -> Result<Vec<Installed>, HubError> {
    let entries = match fs::read_dir(skills) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') && path.join("SKILL.md").is_file() {
            let origin = origin_of(&path);
            found.push(Installed { name, path, origin });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

pub fn remove(skills: &Path, name: &str) -> Result<(), HubError> {
    let folder = skill_folder(skills, name)?;
    if !folder.exists() {
        return Err(HubError::NotFound(format!("skill `{name}`")));
    }
    if origin_of(&folder).is_none() {
        return Err(HubError::NotOurs(name.into()));
    }
    fs::remove_dir_all(folder)?;
    Ok(())
}

#[cfg(unix)]
fn make_executable(file: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(file, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_file: &Path) -> io::Result<()> {
    Ok(())
}
