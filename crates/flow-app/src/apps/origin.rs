//! Where an app came from and what it has been. This lies beside the app,
//! outside `files/`, so neither the app nor Claude can write it. It is how
//! FlowAgent tells an update from two people having each changed one app.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::store;

const ORIGIN: &str = "origin.json";
const LONGEST_LINEAGE: usize = 200;
/// Copies of versions that went to or came from someone else.
const MOST_EXCHANGED: usize = 10;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(super) struct Origin {
    /// The same for every copy of one app, wherever it is.
    pub family: String,
    /// A hash of each thing the app has been, oldest first. The last is what
    /// it is now.
    pub lineage: Vec<String>,
    /// Whether any of its code was made on another computer.
    #[serde(default)]
    pub received: bool,
}

impl Origin {
    /// What is written down for the app in `dir`, if anything is.
    pub fn read(dir: &Path) -> Option<Self> {
        serde_json::from_str(&fs::read_to_string(dir.join(ORIGIN)).ok()?).ok()
    }

    /// Of the app in `dir` as it is now. An app that has nothing written down
    /// gets a family of its own.
    pub fn of(dir: &Path) -> io::Result<Self> {
        let mut origin = Self::read(dir).unwrap_or_else(|| Origin {
            family: uuid::Uuid::new_v4().to_string(),
            lineage: Vec::new(),
            received: false,
        });
        origin.add(revision(dir)?);
        Ok(origin)
    }

    /// Notes what the app is now.
    pub fn add(&mut self, revision: String) {
        if self.lineage.last() != Some(&revision) {
            self.lineage.push(revision);
        }
        let over = self.lineage.len().saturating_sub(LONGEST_LINEAGE);
        self.lineage.drain(..over);
    }

    /// Takes in what another copy has been.
    pub fn join(&mut self, theirs: &[String]) {
        for revision in theirs {
            if !self.lineage.contains(revision) {
                self.lineage.push(revision.clone());
            }
        }
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::write(dir.join(ORIGIN), serde_json::to_string(self)?)
    }
}

/// Notes that the app in `dir` now holds what came in `from`, which has been
/// `theirs`: a later version of either is then told apart rightly.
pub(super) fn take_in(dir: &Path, theirs: &[String], from: &Path) -> io::Result<()> {
    let mut origin = Origin::of(dir)?;
    let now = revision(dir)?;
    origin.join(theirs);
    origin.add(now);
    origin.received = true;
    origin.save(dir)?;
    exchange(dir, from)
}

/// Tells one version of the app in `folder` from another by what is in it.
pub(super) fn revision(folder: &Path) -> io::Result<String> {
    let mut said: BTreeMap<String, Value> =
        serde_json::from_slice(&fs::read(folder.join("app.json"))?)?;
    // The number is each person's own count.
    said.remove("version");
    let mut hash = Sha256::new();
    let mut add = |name: &str, content: &[u8]| {
        for part in [name.as_bytes(), content] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    };
    add("app.json", &serde_json::to_vec(&said)?);
    for (name, path) in files_of(folder)? {
        add(&name, &fs::read(path)?);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The files under `folder`/files by their names there, with `/` between
/// folders. Links are left out: they could lead anywhere.
pub(super) fn files_of(folder: &Path) -> io::Result<BTreeMap<String, PathBuf>> {
    fn walk(dir: &Path, under: &str, found: &mut BTreeMap<String, PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let name = format!("{under}{}", entry.file_name().to_string_lossy());
            if kind.is_dir() {
                walk(&entry.path(), &format!("{name}/"), found)?;
            } else if kind.is_file() {
                found.insert(name, entry.path());
            }
        }
        Ok(())
    }
    let mut found = BTreeMap::new();
    walk(&folder.join("files"), "", &mut found)?;
    Ok(found)
}

/// Keeps a copy of the app in `from` with the app in `dir`, as the version two
/// people may later both have started from.
pub(super) fn exchange(dir: &Path, from: &Path) -> io::Result<()> {
    let kept = dir.join("exchanged");
    let slot = kept.join(revision(from)?);
    let _ = fs::remove_dir_all(&slot);
    store::copy_app(from, &slot)?;
    let mut all: Vec<_> = fs::read_dir(&kept)?
        .filter_map(Result::ok)
        .filter(|entry| entry.path() != slot)
        .map(|entry| {
            (
                entry.metadata().and_then(|m| m.modified()).ok(),
                entry.path(),
            )
        })
        .collect();
    all.sort();
    let over = (all.len() + 1).saturating_sub(MOST_EXCHANGED);
    for (_, old) in all.into_iter().take(over) {
        let _ = fs::remove_dir_all(old);
    }
    Ok(())
}

/// The latest version in `theirs` that this app has been too and still has a
/// copy of.
pub(super) fn common_base(dir: &Path, mine: &Origin, theirs: &[String]) -> Option<PathBuf> {
    let versions: Vec<(String, PathBuf)> = store::versions(dir)
        .into_iter()
        .map(|version| dir.join("versions").join(version.to_string()))
        .filter_map(|slot| Some((revision(&slot).ok()?, slot)))
        .collect();
    theirs
        .iter()
        .rev()
        .filter(|revision| mine.lineage.contains(revision))
        .find_map(|wanted| {
            let slot = dir.join("exchanged").join(wanted);
            if slot.join("app.json").is_file() {
                return Some(slot);
            }
            let found = versions.iter().find(|(revision, _)| revision == wanted);
            found.map(|(_, slot)| slot.clone())
        })
}
