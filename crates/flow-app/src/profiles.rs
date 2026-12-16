//! More than one Claude account on this computer: a person with a personal and
//! a work subscription can carry on with the other when one runs out.
//!
//! Claude Code keeps who is signed in under a configuration folder, which it
//! takes from `CLAUDE_CONFIG_DIR`. Each account made here has a folder of its
//! own in the app's data folder, so signing in to one never signs out another.
//! The person's own Claude Code is the account called `own` and has no folder
//! of ours.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The account Claude Code uses without being told which.
pub const OWN_ACCOUNT: &str = "own";

const LONGEST_NAME: usize = 40;
const FILE: &str = "accounts.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Letters, digits and dashes: the name of its folder.
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    #[error("give the account a name")]
    NoName,
    #[error("there is no such account")]
    NoSuchAccount,
    #[error("the account could not be saved: {0}")]
    Io(String),
}

impl From<io::Error> for ProfileError {
    fn from(e: io::Error) -> Self {
        ProfileError::Io(e.to_string())
    }
}

pub struct Profiles {
    dir: PathBuf,
}

impl Profiles {
    pub fn new(data_dir: &Path) -> Self {
        Profiles {
            dir: data_dir.join("accounts"),
        }
    }

    /// The accounts made here, in the order they were added. The person's own
    /// is not listed.
    pub fn list(&self) -> Vec<Profile> {
        std::fs::read_to_string(self.dir.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn add(&self, name: &str) -> Result<Profile, ProfileError> {
        let name: String = name.trim().chars().take(LONGEST_NAME).collect();
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err(ProfileError::NoName);
        }
        let mut all = self.list();
        let base = match slug(&name) {
            slug if slug.is_empty() => "account".to_string(),
            slug => slug,
        };
        let taken = |id: &str| id == OWN_ACCOUNT || all.iter().any(|p| p.id == id);
        let mut id = base.clone();
        let mut number = 1;
        while taken(&id) {
            number += 1;
            id = format!("{base}-{number}");
        }
        std::fs::create_dir_all(self.dir.join(&id))?;
        let profile = Profile { id, name };
        all.push(profile.clone());
        self.save(&all)?;
        Ok(profile)
    }

    /// Forgets the account and deletes its folder, which holds its sign-in.
    pub fn remove(&self, id: &str) -> Result<(), ProfileError> {
        let mut all = self.list();
        let at = all
            .iter()
            .position(|p| p.id == id)
            .ok_or(ProfileError::NoSuchAccount)?;
        all.remove(at);
        self.save(&all)?;
        match std::fs::remove_dir_all(self.dir.join(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// The folder to give Claude Code for this account. `None` for the person's
    /// own, and for an id that is not an account here.
    pub fn config_dir(&self, id: &str) -> Option<PathBuf> {
        self.list()
            .iter()
            .any(|p| p.id == id)
            .then(|| self.dir.join(id))
    }

    fn save(&self, all: &[Profile]) -> Result<(), ProfileError> {
        std::fs::create_dir_all(&self.dir)?;
        let file = self.dir.join(FILE);
        let part = file.with_extension("part");
        std::fs::write(
            &part,
            serde_json::to_vec_pretty(all).map_err(io::Error::other)?,
        )?;
        std::fs::rename(part, file)?;
        Ok(())
    }
}

/// Lowercase letters and digits, with single dashes between.
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        match c.is_ascii_alphanumeric() {
            true => slug.push(c.to_ascii_lowercase()),
            false if !slug.ends_with('-') => slug.push('-'),
            false => {}
        }
    }
    slug.trim_matches('-').to_string()
}
