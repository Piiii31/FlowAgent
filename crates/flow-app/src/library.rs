//! The flows the person has saved, as a list to open them from. Only where a flow is kept
//! is written down; the flow stays in its own file, and what the list shows is read from
//! that file each time, so it is never out of date.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use flow_core::{Flow, Graph, NodeKind};
use serde::Serialize;

use crate::document::read_flow;

/// How many flows are remembered. The oldest are forgotten first.
const MOST: usize = 200;

/// One saved flow, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavedFlow {
    pub path: String,
    pub name: String,
    pub description: String,
    /// Every step, those inside a loop too.
    pub steps: usize,
    /// When the file was last written, in seconds since 1970.
    pub saved: u64,
    /// The file is gone, or is no longer a flow.
    pub missing: bool,
}

fn count(graph: &Graph) -> usize {
    graph
        .nodes
        .iter()
        .map(|node| {
            1 + match &node.kind {
                NodeKind::Loop(looped) => count(&looped.body),
                NodeKind::Flow(step) => count(&step.body),
                _ => 0,
            }
        })
        .sum()
}

/// What tells two spellings of one path apart from two files.
fn key(path: &str) -> String {
    let same = path.replace('\\', "/");
    if cfg!(any(windows, target_os = "macos")) {
        same.to_lowercase()
    } else {
        same
    }
}

fn modified(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs())
}

pub struct Library {
    data: PathBuf,
    file: PathBuf,
}

impl Library {
    pub fn new(data_dir: &Path) -> Self {
        Library {
            data: data_dir.to_path_buf(),
            file: data_dir.join("library.json"),
        }
    }

    /// The paths in the order they were saved, newest first. A damaged file is an empty list.
    fn paths(&self) -> Vec<String> {
        fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Written whole or not at all.
    fn keep(&self, paths: &[String]) -> Result<(), String> {
        let cannot = |e: std::io::Error| format!("cannot keep the list of your flows: {e}");
        fs::create_dir_all(&self.data).map_err(cannot)?;
        let draft = self.file.with_extension("json.new");
        let text = serde_json::to_string_pretty(paths).map_err(|e| e.to_string())?;
        fs::write(&draft, text).map_err(cannot)?;
        fs::rename(&draft, &self.file).map_err(cannot)
    }

    /// Puts a flow that was just saved, or opened, at the top of the list. A file that
    /// is not a flow is refused. The app's own folder has its own places for flows.
    pub fn record(&self, path: &Path) -> Result<(), String> {
        read_flow(path)?;
        if path.starts_with(&self.data) {
            return Ok(());
        }
        let here = path.to_string_lossy().to_string();
        let mut paths = self.paths();
        paths.retain(|known| key(known) != key(&here));
        paths.insert(0, here);
        paths.truncate(MOST);
        self.keep(&paths)
    }

    /// Takes a flow off the list. Its file is not touched.
    pub fn forget(&self, path: &str) -> Result<(), String> {
        let mut paths = self.paths();
        let before = paths.len();
        paths.retain(|known| key(known) != key(path));
        if paths.len() == before {
            return Ok(());
        }
        self.keep(&paths)
    }

    /// The most recently written file first. Files that are gone come last.
    pub fn list(&self) -> Vec<SavedFlow> {
        let mut found: Vec<SavedFlow> = self
            .paths()
            .into_iter()
            .map(|path| {
                let file = PathBuf::from(&path);
                match read_flow(&file) {
                    Ok(flow) => view(path, &file, &flow),
                    Err(_) => SavedFlow {
                        name: file
                            .file_stem()
                            .map_or_else(String::new, |stem| stem.to_string_lossy().to_string()),
                        description: String::new(),
                        steps: 0,
                        saved: 0,
                        missing: true,
                        path,
                    },
                }
            })
            .collect();
        found.sort_by(|a, b| a.missing.cmp(&b.missing).then(b.saved.cmp(&a.saved)));
        found
    }
}

fn view(path: String, file: &Path, flow: &Flow) -> SavedFlow {
    SavedFlow {
        path,
        name: flow.meta.name.clone(),
        description: flow.meta.description.clone(),
        steps: count(&flow.graph),
        saved: modified(file),
        missing: false,
    }
}
