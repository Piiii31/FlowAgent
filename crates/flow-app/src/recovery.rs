//! A copy of work that is not saved yet, so that a crash or a power cut does not
//! take it along.

use std::fs;
use std::io;
use std::path::Path;

use flow_core::Flow;
use serde::{Deserialize, Serialize};

const FILE: &str = "recovery.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recovery {
    pub flow: Flow,
    /// The file it was opened from, when there is one.
    pub path: Option<String>,
    /// Seconds since 1970.
    pub saved_at: u64,
}

/// Written whole, then renamed, so that half a file is never read back.
pub fn save(dir: &Path, work: &Recovery) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let part = dir.join(format!("{FILE}.new"));
    fs::write(&part, serde_json::to_vec(work)?)?;
    fs::rename(part, dir.join(FILE))
}

pub fn load(dir: &Path) -> Option<Recovery> {
    serde_json::from_slice(&fs::read(dir.join(FILE)).ok()?).ok()
}

pub fn clear(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
