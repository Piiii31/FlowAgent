//! What a mission's runs taught: what failed, what fixed it, which model did each piece and
//! what it cost, written into the mission's own file. Also the files its pieces wrote, kept on
//! this computer so that they can be offered when the mission is shared.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::mission::Progress;

pub(crate) const HEADING: &str = "## What was learned";
/// The most of an error that is kept.
const MOST_ERROR: usize = 160;

/// One run of a piece that has ended.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Attempt {
    pub ok: bool,
    pub cost_usd: f64,
    pub models: Vec<String>,
    pub error: Option<String>,
    /// The flow that ran and what it was given, to tell whether a later try was changed.
    pub recipe: String,
}

/// The section for a mission whose pieces, in order, are `(id, title)`, where `reused` holds
/// those whose result was taken from an earlier mission, with what that spared. `None`
/// before anything has run.
pub(crate) fn section(
    pieces: &[(&str, &str)],
    tries: &BTreeMap<String, Vec<Attempt>>,
    reused: &BTreeMap<&str, f64>,
    spent: f64,
    budget: f64,
) -> Option<String> {
    if tries.values().all(Vec::is_empty) {
        return None;
    }
    let done = pieces
        .iter()
        .filter(|(id, _)| {
            let ran_well = tries.get(*id).and_then(|t| t.last()).is_some_and(|t| t.ok);
            ran_well || reused.contains_key(id)
        })
        .count();
    let mut text = format!(
        "{HEADING}\n\nWritten by Noon from the runs: {done} of {} pieces done, ${spent:.2} of ${budget:.2} spent.\n",
        pieces.len()
    );
    for (id, title) in pieces {
        let name = match title.trim() {
            "" => id,
            title => title,
        };
        if let Some(spared) = reused.get(id) {
            text.push_str(&format!(
                "\n- **{name}** (`{id}`): taken from before, sparing ${spared:.2}."
            ));
            continue;
        }
        let Some(tried) = tries.get(*id).filter(|t| !t.is_empty()) else {
            continue;
        };
        let Some(last) = tried.last() else { continue };
        let cost: f64 = tried.iter().map(|t| t.cost_usd).sum();
        let how = match (last.ok, tried.len()) {
            (true, 1) => "done at the first try".to_string(),
            (true, n) => format!("done after {n} tries"),
            (false, 1) => "failed once".to_string(),
            (false, n) => format!("failed {n} times"),
        };
        let models = match last.models.as_slice() {
            [] => "the model set in the app".to_string(),
            named => named.join(", "),
        };
        text.push_str(&format!(
            "\n- **{name}** (`{id}`): {how}, ${cost:.2}, on {models}."
        ));
        let failed = tried.iter().find(|t| !t.ok);
        match (last.ok, failed) {
            (true, Some(first)) => {
                if let Some(error) = &first.error {
                    text.push_str(&format!(" First try failed: `{}`.", short(error)));
                }
                text.push_str(match first.recipe == last.recipe {
                    true => " It worked on another try, unchanged.",
                    false => " It worked after its flow was changed.",
                });
            }
            (false, _) => {
                if let Some(error) = &last.error {
                    text.push_str(&format!(" Last error: `{}`.", short(error)));
                }
            }
            (true, None) => {}
        }
    }
    text.push('\n');
    Some(text)
}

/// The first line of an error, short, and unable to open or close a code block.
fn short(error: &str) -> String {
    let line = error.lines().next().unwrap_or_default().trim();
    let mut kept: String = line.chars().take(MOST_ERROR).collect();
    if line.chars().count() > MOST_ERROR {
        kept.push('…');
    }
    kept.replace('`', "'")
}

/// The words with the section put in place of the one there, or after them.
pub(crate) fn with_section(body: &str, section: &str) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let from = lines.iter().position(|l| l.trim_end() == HEADING);
    let (before, after) = match from {
        Some(from) => {
            let until = lines[from + 1..]
                .iter()
                .position(|l| l.starts_with("## "))
                .map_or(lines.len(), |at| from + 1 + at);
            (lines[..from].join("\n"), lines[until..].join("\n"))
        }
        None => (body.to_string(), String::new()),
    };
    [before.trim_end(), section.trim_end(), after.trim_end()]
        .iter()
        .filter(|part| !part.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    #[serde(default)]
    written: Vec<String>,
    /// How far the mission got, so that it can go on after the app is closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    progress: Option<Progress>,
}

fn record(data: &Path, mission: &Path) -> Record {
    fs::read_to_string(record_of(data, mission))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// A record that cannot be written only means that the mission's files are not offered for
/// sharing, and that it cannot go on once the app is closed.
fn save(data: &Path, mission: &Path, record: &Record) {
    let at = record_of(data, mission);
    let kept = at
        .parent()
        .map(fs::create_dir_all)
        .and_then(Result::ok)
        .and_then(|()| serde_json::to_string(record).ok());
    if let Some(kept) = kept {
        let _ = fs::write(at, kept);
    }
}

pub(crate) fn keep_progress(data: &Path, mission: &Path, progress: Progress) {
    let mut kept = record(data, mission);
    kept.progress = Some(progress);
    save(data, mission, &kept);
}

pub(crate) fn progress_of(data: &Path, mission: &Path) -> Option<Progress> {
    record(data, mission).progress
}

/// How far every mission begun on this computer got.
pub(crate) fn all_progress(data: &Path) -> Vec<Progress> {
    let Ok(records) = fs::read_dir(data.join("missions")) else {
        return Vec::new();
    };
    records
        .filter_map(|file| fs::read_to_string(file.ok()?.path()).ok())
        .filter_map(|text| serde_json::from_str::<Record>(&text).ok()?.progress)
        .collect()
}

/// A short sum of a text that stays the same from one version of the app to the next.
pub(crate) fn sum(text: &str) -> String {
    let sum = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{sum:016x}")
}

/// Where the record of a mission file is kept. The name comes from the file's path by a sum
/// that stays the same from one version of the app to the next.
fn record_of(data: &Path, mission: &Path) -> PathBuf {
    let mut path = mission.display().to_string().replace('\\', "/");
    if cfg!(windows) {
        path = path.to_lowercase();
    }
    data.join("missions").join(format!("{}.json", sum(&path)))
}

/// The path from `folder`, when it names something inside it. Only the words are looked at,
/// as the file may not be there yet.
fn inside(folder: &Path, path: &str) -> Option<String> {
    let flat = |text: &str| text.replace('\\', "/");
    let (path, folder) = (flat(path), flat(&folder.display().to_string()));
    let folder = format!("{}/", folder.trim_end_matches('/'));
    let same = match cfg!(windows) {
        true => path.to_lowercase().starts_with(&folder.to_lowercase()),
        false => path.starts_with(&folder),
    };
    let from = match same {
        true => path.get(folder.len()..)?,
        false if Path::new(&path).has_root() || path.contains(':') => return None,
        false => path.as_str(),
    };
    let from = from.strip_prefix("./").unwrap_or(from);
    let leaves = from.is_empty() || from.split('/').any(|part| part == "..");
    (!leaves).then(|| from.to_string())
}

/// Adds a file the mission wrote to its record.
pub fn record_written(data: &Path, mission: &Path, folder: &Path, path: &str) {
    let Some(path) = inside(folder, path) else {
        return;
    };
    let mut kept = record(data, mission);
    if kept.written.contains(&path) {
        return;
    }
    kept.written.push(path);
    save(data, mission, &kept);
}

/// The files a mission's pieces wrote, from its folder, in the order first written.
pub fn written_by_mission(data: &Path, mission: &Path) -> Vec<String> {
    record(data, mission).written
}
