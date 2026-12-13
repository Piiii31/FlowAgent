//! The apps a person has: one folder each under `apps/`, holding `app.json`,
//! the pages under `files/`, the data the app keeps, and under `versions/` what
//! it was before each change.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::app_dir;
use super::buttons::{self, Button};
use super::net;
use super::origin::{self, Origin};

/// How many earlier versions of an app are kept.
const KEPT: usize = 5;
const LONGEST_SLUG: usize = 40;

/// What an app says about itself in `app.json`.
#[derive(Deserialize)]
struct Manifest {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default = "first")]
    version: u32,
    /// The web sites it wants to reach.
    #[serde(default)]
    sites: Vec<String>,
    /// Buttons that ask to run one of your flows.
    #[serde(default)]
    buttons: serde_json::Value,
}

fn first() -> u32 {
    1
}

/// One app, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: u32,
    pub sites: Vec<String>,
    /// Those of them the person let it reach.
    pub allowed_sites: Vec<String>,
    pub buttons: Vec<Button>,
    /// Whether it has kept anything yet.
    pub has_data: bool,
    /// When it was last built or changed, in seconds since 1970.
    pub changed: u64,
    /// The version "Go back" would return to.
    pub previous: Option<u32>,
    /// Whether it, or a change to it, came from someone else.
    pub received: bool,
}

pub struct Apps {
    pub(super) data: PathBuf,
}

impl Apps {
    pub fn new(data_dir: &Path) -> Self {
        Apps {
            data: data_dir.to_path_buf(),
        }
    }

    /// The app with this id, if there is one.
    pub fn find(&self, id: &str) -> Option<AppInfo> {
        let dir = app_dir(&self.data, id)?;
        let file = dir.join("app.json");
        let manifest: Manifest = serde_json::from_str(&fs::read_to_string(&file).ok()?).ok()?;
        let name = manifest.name.trim();
        if name.is_empty() || !dir.join("files/index.html").is_file() {
            return None;
        }
        let changed = fs::metadata(&file)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs());
        Some(AppInfo {
            id: id.to_string(),
            name: name.to_string(),
            description: manifest.description,
            version: manifest.version,
            sites: manifest.sites,
            allowed_sites: net::allowed_in(&dir),
            buttons: buttons::listed(&dir, &manifest.buttons),
            has_data: dir.join("data/app.db").is_file(),
            changed,
            previous: versions(&dir)
                .into_iter()
                .filter(|&kept| kept < manifest.version)
                .max(),
            received: Origin::read(&dir).is_some_and(|origin| origin.received),
        })
    }

    /// Most recently changed first. A folder that is not an app is left out.
    pub fn list(&self) -> Vec<AppInfo> {
        let Ok(entries) = fs::read_dir(self.data.join("apps")) else {
            return Vec::new();
        };
        let mut found: Vec<AppInfo> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| self.find(entry.file_name().to_str()?))
            .collect();
        found.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| a.name.cmp(&b.name)));
        found
    }

    /// Removes the app with everything it kept.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let not_yours = || "That is not one of your apps.".to_string();
        let dir = app_dir(&self.data, id).ok_or_else(not_yours)?;
        if !dir.is_dir() {
            return Err(not_yours());
        }
        // Renamed first, which fails whole while any file in it is in use, so
        // that an app is never left half deleted.
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let doomed = self.data.join("apps").join(format!(".deleted-{stamp}"));
        rename_patiently(&dir, &doomed)
            .map_err(|_| "The app is still open. Close its window, then delete it.")?;
        fs::remove_dir_all(&doomed).map_err(|e| format!("could not delete all of the app: {e}"))
    }

    /// Puts the app back as it was before the last change, and says which
    /// version that is. What the app has kept stays as it is now.
    pub fn go_back(&self, id: &str) -> Result<u32, String> {
        let app = self.find(id).ok_or("That is not one of your apps.")?;
        let previous = app
            .previous
            .ok_or("There is no earlier version to go back to.")?;
        let dir = app_dir(&self.data, id).ok_or("That is not one of your apps.")?;
        let next = dir.join(".next");
        let back = || -> io::Result<()> {
            let _ = fs::remove_dir_all(&next);
            copy_app(&dir.join("versions").join(previous.to_string()), &next)?;
            // Writes app.json anew, so it says when it changed.
            set_version(&next, previous)?;
            keep(&dir, app.version)?;
            replace(&dir, &next)
        };
        back().map_err(|e| format!("could not go back: {e}"))?;
        Ok(previous)
    }
}

/// A window that has just closed, or a virus scanner, can hold files a moment.
fn rename_patiently(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        let moved = fs::rename(from, to);
        tries += 1;
        if moved.is_ok() || tries == 20 {
            return moved;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The app itself: `app.json` and `files/`, not what it has kept.
pub(super) fn copy_app(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    fs::copy(from.join("app.json"), to.join("app.json"))?;
    copy_files(&from.join("files"), &to.join("files"))
}

/// Links are left behind: they could lead anywhere.
fn copy_files(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_files(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// A whole copy of a database, whatever is writing to it.
pub(super) fn snapshot(database: &Path, to: &Path) -> io::Result<()> {
    let conn = rusqlite::Connection::open(database).map_err(io::Error::other)?;
    conn.busy_timeout(Duration::from_secs(3))
        .map_err(io::Error::other)?;
    conn.execute("VACUUM INTO ?1", [to.to_string_lossy()])
        .map_err(io::Error::other)?;
    Ok(())
}

/// The name in the `app.json` of this folder.
pub(super) fn name_in(folder: &Path) -> Option<String> {
    let text = fs::read_to_string(folder.join("app.json")).ok()?;
    let manifest: Manifest = serde_json::from_str(&text).ok()?;
    Some(manifest.name.trim().to_string())
}

/// An id for a new app of this name, which no other app has.
pub(super) fn free_id(data: &Path, name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= LONGEST_SLUG {
            break;
        }
    }
    let slug = match slug.trim_matches('-') {
        "" => "app".to_string(),
        // A name Windows keeps for a device.
        device if app_dir(data, device).is_none() => format!("app-{device}"),
        plain => plain.to_string(),
    };
    let mut id = slug.clone();
    let mut number = 1;
    while app_dir(data, &id).is_some_and(|dir| dir.exists()) {
        number += 1;
        id = format!("{slug}-{number}");
    }
    id
}

pub(super) fn set_version(folder: &Path, version: u32) -> io::Result<()> {
    let file = folder.join("app.json");
    let mut said: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&fs::read_to_string(&file)?)?;
    said.insert("version".into(), version.into());
    fs::write(file, serde_json::to_string_pretty(&said)?)
}

/// The earlier versions there are, oldest first.
pub(super) fn versions(dir: &Path) -> Vec<u32> {
    let mut found: Vec<u32> = fs::read_dir(dir.join("versions"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .collect();
    found.sort_unstable();
    found
}

/// Copies the app as it is, and its data as it is, under `versions/<version>`.
fn keep(dir: &Path, version: u32) -> io::Result<()> {
    let slot = dir.join("versions").join(version.to_string());
    let _ = fs::remove_dir_all(&slot);
    copy_app(dir, &slot)?;
    let database = dir.join("data/app.db");
    if database.is_file() {
        snapshot(&database, &slot.join("data.db"))?;
    }
    Ok(())
}

/// Puts `app.json` and `files/` from `next` in place of the app's own.
fn replace(dir: &Path, next: &Path) -> io::Result<()> {
    let mut origin = Origin::of(dir)?;
    let old = dir.join(".old");
    let _ = fs::remove_dir_all(&old);
    rename_patiently(&dir.join("files"), &old)?;
    if let Err(e) = rename_patiently(&next.join("files"), &dir.join("files")) {
        let _ = fs::rename(&old, dir.join("files"));
        return Err(e);
    }
    rename_patiently(&next.join("app.json"), &dir.join("app.json"))?;
    let _ = fs::remove_dir_all(old);
    let _ = fs::remove_dir_all(next);
    origin.add(origin::revision(dir)?);
    origin.save(dir)
}

/// Makes the app in `draft` the next version of `app`, and says its number,
/// which is `at_least` that.
pub(super) fn add_version(
    data: &Path,
    app: &AppInfo,
    draft: &Path,
    at_least: u32,
) -> io::Result<u32> {
    let dir = app_dir(data, &app.id).ok_or(io::ErrorKind::NotFound)?;
    // Past every version there ever was, also ones gone back from.
    let next_one = versions(&dir).last().copied().unwrap_or(0).max(app.version) + 1;
    let version = next_one.max(at_least);
    let next = dir.join(".next");
    let _ = fs::remove_dir_all(&next);
    copy_app(draft, &next)?;
    set_version(&next, version)?;
    keep(&dir, app.version)?;
    replace(&dir, &next)?;
    let kept = versions(&dir);
    for old in &kept[..kept.len().saturating_sub(KEPT)] {
        let _ = fs::remove_dir_all(dir.join("versions").join(old.to_string()));
    }
    Ok(version)
}
