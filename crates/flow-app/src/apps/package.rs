//! Sharing an app: one `.flowapp` file, a zip of `flowapp.json`, `app.json`,
//! `files/` and, when asked for, the data. What comes in is unpacked aside and
//! looked at. It joins the person's apps only when they say so, and nothing of
//! it runs before they open it.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::config::DbConfig;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use super::buttons::forget_buttons;
use super::check::check_files;
use super::net;
use super::origin::{self, Origin};
use super::serve::content_type;
use super::store::{self, AppInfo, Apps};
use super::{app_dir, is_device_name};

const FORMAT: u32 = 1;
const ABOUT: &str = "flowapp.json";
const DATA: &str = "data.db";
const MOST_ENTRIES: usize = 200;
const LARGEST_PACKAGE: u64 = 120 * 1024 * 1024;
const LARGEST_DATA: u64 = 100 * 1024 * 1024;
const LARGEST_FILE: u64 = 2 * 1024 * 1024;
const LARGEST_APP: u64 = 8 * 1024 * 1024;
/// Folders inside folders under `files/`.
const DEEPEST: usize = 6;
const LONGEST_PART: usize = 100;

/// `flowapp.json`: which app this is a copy of, and what it has been.
#[derive(Serialize, Deserialize)]
struct About {
    format: u32,
    family: String,
    lineage: Vec<String>,
}

/// How an app that comes in stands to the person's own copy of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    /// They do not have it.
    New,
    Same,
    /// Theirs is what the person has, changed further.
    Update,
    /// The person has this one already, or one made from it.
    Older,
    /// Both changed it.
    Diverged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    /// As a new app.
    Add,
    /// In place of the person's own copy, whose data stays.
    Replace,
}

/// The person's own copy of an app that comes in.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Yours {
    pub id: String,
    pub name: String,
    pub version: u32,
}

/// What a file holds, shown before anything is done with it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    /// Names this offer when it is accepted or turned down.
    pub token: String,
    pub name: String,
    pub description: String,
    pub version: u32,
    pub files: Vec<String>,
    pub sites: Vec<String>,
    pub has_data: bool,
    /// How large the file is.
    pub bytes: u64,
    pub relation: Relation,
    /// Whether Claude can put both sets of changes together.
    pub can_combine: bool,
    pub yours: Option<Yours>,
    /// Files theirs has and yours does not, and so on.
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

#[derive(Deserialize)]
struct Manifest {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    version: Option<u32>,
    #[serde(default)]
    sites: Vec<String>,
}

/// An app that has been unpacked and is waiting for a yes or a no.
pub(super) struct Waiting {
    pub folder: PathBuf,
    family: String,
    pub lineage: Vec<String>,
}

impl Apps {
    /// Writes the app `id` to the file `to`, for someone else.
    pub fn share(&self, id: &str, include_data: bool, to: &Path) -> Result<(), String> {
        self.find(id).ok_or("That is not one of your apps.")?;
        let dir = app_dir(&self.data, id).ok_or("That is not one of your apps.")?;
        let problems = check_files(&dir);
        if !problems.is_empty() {
            return Err(format!(
                "This app cannot be shared as it is: {}",
                problems.join("; ")
            ));
        }
        let failed = |e: io::Error| format!("could not write the file: {e}");
        let origin = Origin::of(&dir).map_err(failed)?;
        origin.save(&dir).map_err(failed)?;
        origin::exchange(&dir, &dir).map_err(failed)?;

        // A whole copy, taken even while the app is open and writing.
        let room = tempfile::tempdir().map_err(failed)?;
        let database = dir.join("data/app.db");
        let data = match include_data && database.is_file() {
            false => None,
            true => {
                let copy = room.path().join(DATA);
                store::snapshot(&database, &copy).map_err(failed)?;
                if fs::metadata(&copy).map_err(failed)?.len() > LARGEST_DATA {
                    return Err("The data is too large to share: more than 100 MB.".into());
                }
                Some(copy)
            }
        };
        let about = About {
            format: FORMAT,
            family: origin.family,
            lineage: origin.lineage,
        };
        // Beside the file first, so a failure leaves no half a package.
        let mut part = to.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let written = pack(&dir, &about, data.as_deref(), &part)
            .and_then(|()| fs::rename(&part, to).map_err(failed));
        if written.is_err() {
            let _ = fs::remove_file(&part);
        }
        written
    }

    /// Unpacks a file aside and says what it holds. Only the last one looked at
    /// waits for an answer.
    pub fn review(&self, file: &Path) -> Result<Offer, String> {
        let inbox = self.data.join("inbox");
        let _ = fs::remove_dir_all(&inbox);
        let token = uuid::Uuid::new_v4().simple().to_string();
        let folder = inbox.join(&token);
        fs::create_dir_all(&folder).map_err(|e| format!("could not open the file: {e}"))?;
        let offer = self.look(file, &folder, token);
        if offer.is_err() {
            let _ = fs::remove_dir_all(&folder);
        }
        offer
    }

    fn look(&self, file: &Path, folder: &Path, token: String) -> Result<Offer, String> {
        let broken = || "That is not a FlowAgent app file, or it is damaged.".to_string();
        unpack(file, folder)?;
        let about: About = fs::read_to_string(folder.join(ABOUT))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .ok_or_else(broken)?;
        if about.format != FORMAT {
            return Err("This app was shared by a newer FlowAgent. Update yours first.".into());
        }
        if !is_family(&about.family) || !about.lineage.iter().all(|r| is_revision(r)) {
            return Err(broken());
        }
        let problems = check_files(folder);
        if !problems.is_empty() {
            return Err(format!(
                "This app does not pass FlowAgent's checks: {}",
                problems.join("; ")
            ));
        }
        let has_data = folder.join(DATA).is_file();
        if has_data && !sound(&folder.join(DATA)) {
            return Err("The data in this file is damaged.".into());
        }
        let manifest: Manifest = fs::read_to_string(folder.join("app.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .ok_or_else(broken)?;

        // What it is now comes last, whatever the file said.
        let mut lineage = Origin {
            family: about.family.clone(),
            lineage: about.lineage,
            received: true,
        };
        lineage.add(origin::revision(folder).map_err(|_| broken())?);
        let about = About {
            format: FORMAT,
            family: about.family,
            lineage: lineage.lineage,
        };
        let noted = serde_json::to_string(&about).map_err(|_| broken())?;
        fs::write(folder.join(ABOUT), noted).map_err(|_| broken())?;

        let theirs = origin::files_of(folder).map_err(|_| broken())?;
        let mut offer = Offer {
            token,
            name: manifest.name.trim().to_string(),
            description: manifest.description,
            version: manifest.version.unwrap_or(1),
            files: theirs.keys().cloned().collect(),
            sites: manifest.sites,
            has_data,
            bytes: fs::metadata(file).map_or(0, |meta| meta.len()),
            relation: Relation::New,
            can_combine: false,
            yours: None,
            added: Vec::new(),
            removed: Vec::new(),
            changed: Vec::new(),
        };
        if let Some((app, dir, mine)) = self.copy_of(&about.family, &about.lineage) {
            let now = mine.lineage.last();
            let new = about.lineage.last();
            offer.relation = if now == new {
                Relation::Same
            } else if now.is_some_and(|now| about.lineage.contains(now)) {
                Relation::Update
            } else if new.is_some_and(|new| mine.lineage.contains(new)) {
                Relation::Older
            } else {
                Relation::Diverged
            };
            offer.can_combine = offer.relation == Relation::Diverged
                && origin::common_base(&dir, &mine, &about.lineage).is_some();
            differences(&dir, &theirs, &mut offer);
            offer.yours = Some(Yours {
                id: app.id,
                name: app.name,
                version: app.version,
            });
        }
        Ok(offer)
    }

    /// The person's copy of the app of this family, with what it has been.
    fn copy_of(&self, family: &str, theirs: &[String]) -> Option<(AppInfo, PathBuf, Origin)> {
        let mut found: Vec<(AppInfo, PathBuf, Origin)> = self
            .list()
            .into_iter()
            .filter_map(|app| {
                let dir = app_dir(&self.data, &app.id)?;
                (Origin::read(&dir)?.family == family).then_some(())?;
                let origin = Origin::of(&dir).ok()?;
                Some((app, dir, origin))
            })
            .collect();
        let follows = |origin: &Origin| origin.lineage.last().is_some_and(|r| theirs.contains(r));
        let at = found.iter().position(|(.., origin)| follows(origin));
        (!found.is_empty()).then(|| found.swap_remove(at.unwrap_or(0)))
    }

    /// Takes in the app of an offer, and says its id.
    pub fn accept(&self, token: &str, choice: Choice) -> Result<String, String> {
        let waiting = waiting(&self.data, token)?;
        let folder = &waiting.folder;
        let failed = |e: io::Error| format!("could not add the app: {e}");
        let manifest: Manifest =
            serde_json::from_str(&fs::read_to_string(folder.join("app.json")).map_err(failed)?)
                .map_err(|e| failed(e.into()))?;
        let version = manifest.version.unwrap_or(1).max(1);
        let yours = self.copy_of(&waiting.family, &waiting.lineage);
        let id = match (choice, yours) {
            (Choice::Add, Some(_)) => return Err("You already have this app.".into()),
            (Choice::Replace, None) => return Err("You do not have this app.".into()),
            (Choice::Add, None) => {
                let id = store::free_id(&self.data, &manifest.name);
                let stage = folder.join(".stage");
                let dir = self.data.join("apps").join(&id);
                let add = || -> io::Result<()> {
                    store::copy_app(folder, &stage)?;
                    store::set_version(&stage, version)?;
                    fs::create_dir_all(self.data.join("apps"))?;
                    fs::rename(&stage, &dir)?;
                    if folder.join(DATA).is_file() {
                        fs::create_dir_all(dir.join("data"))?;
                        fs::rename(folder.join(DATA), dir.join("data/app.db"))?;
                    }
                    Origin {
                        family: waiting.family.clone(),
                        lineage: waiting.lineage.clone(),
                        received: true,
                    }
                    .save(&dir)?;
                    origin::exchange(&dir, &dir)
                };
                add().map_err(failed)?;
                id
            }
            (Choice::Replace, Some((app, dir, mine))) => {
                if mine.lineage.last() == waiting.lineage.last() {
                    return Err("You already have this version.".into());
                }
                let replace = || -> io::Result<()> {
                    store::add_version(&self.data, &app, folder, version)?;
                    // Someone else's code: your yes to the sites was for yours,
                    // and so were the flows you gave its buttons.
                    net::forget_sites(&dir);
                    forget_buttons(&dir);
                    origin::take_in(&dir, &waiting.lineage, folder)
                };
                replace().map_err(failed)?;
                app.id
            }
        };
        let _ = fs::remove_dir_all(folder);
        Ok(id)
    }

    /// Throws away an offer that was turned down.
    pub fn discard(&self, token: &str) {
        if let Ok(waiting) = waiting(&self.data, token) {
            let _ = fs::remove_dir_all(waiting.folder);
        }
    }
}

/// The offer named `token`, if it still waits.
pub(super) fn waiting(data: &Path, token: &str) -> Result<Waiting, String> {
    let gone = || "That file is no longer waiting. Add it again.".to_string();
    // It names a folder, so it may only be what we made it from.
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(gone());
    }
    let folder = data.join("inbox").join(token);
    let about: About = fs::read_to_string(folder.join(ABOUT))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(gone)?;
    Ok(Waiting {
        folder,
        family: about.family,
        lineage: about.lineage,
    })
}

fn differences(dir: &Path, theirs: &BTreeMap<String, PathBuf>, offer: &mut Offer) {
    let Ok(mine) = origin::files_of(dir) else {
        return;
    };
    for (name, path) in theirs {
        match mine.get(name) {
            None => offer.added.push(name.clone()),
            Some(own) if fs::read(own).ok() != fs::read(path).ok() => {
                offer.changed.push(name.clone());
            }
            Some(_) => {}
        }
    }
    let gone = mine.keys().filter(|name| !theirs.contains_key(*name));
    offer.removed = gone.cloned().collect();
}

fn is_family(family: &str) -> bool {
    !family.is_empty()
        && family.len() <= 64
        && family
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_revision(revision: &str) -> bool {
    revision.len() == 64
        && revision
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn pack(dir: &Path, about: &About, data: Option<&Path>, to: &Path) -> Result<(), String> {
    let failed = |e: String| format!("could not write the file: {e}");
    let io = |e: io::Error| failed(e.to_string());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(File::create(to).map_err(io)?);
    let mut put = |name: &str, content: &mut dyn Read| -> Result<(), String> {
        zip.start_file(name, options)
            .map_err(|e| failed(e.to_string()))?;
        io::copy(content, &mut zip).map_err(io)?;
        Ok(())
    };
    let about = serde_json::to_vec(about).map_err(|e| failed(e.to_string()))?;
    put(ABOUT, &mut about.as_slice())?;
    put(
        "app.json",
        &mut File::open(dir.join("app.json")).map_err(io)?,
    )?;
    for (name, path) in origin::files_of(dir).map_err(io)? {
        let inside = format!("files/{name}");
        if !belongs(&inside, false) {
            return Err(format!(
                "This app cannot be shared: the name of files/{name} is not one an app can have."
            ));
        }
        put(&inside, &mut File::open(path).map_err(io)?)?;
    }
    if let Some(database) = data {
        put(DATA, &mut File::open(database).map_err(io)?)?;
    }
    zip.finish()
        .map_err(|e| failed(e.to_string()))?
        .flush()
        .map_err(io)
}

/// Writes what a package holds into `into`, and refuses the whole package for
/// anything an app cannot have.
fn unpack(file: &Path, into: &Path) -> Result<(), String> {
    let broken = || "That is not a FlowAgent app file, or it is damaged.".to_string();
    let large = || "That file is too large for an app.".to_string();
    if fs::metadata(file).map_err(|_| broken())?.len() > LARGEST_PACKAGE {
        return Err(large());
    }
    let mut zip = ZipArchive::new(File::open(file).map_err(|_| broken())?).map_err(|_| broken())?;
    if zip.len() > MOST_ENTRIES {
        return Err("That file holds too many files to be an app.".into());
    }
    let mut seen = HashSet::new();
    let mut total = 0;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|_| broken())?;
        let name = entry.name().map_err(|_| broken())?.into_owned();
        // Shown to the person, so without the marks that turn text around.
        let shown = super::safe_file_name(&name);
        if entry.is_symlink() {
            return Err(format!(
                "That file holds a link ({shown}); an app holds only files."
            ));
        }
        if !belongs(&name, entry.is_dir()) {
            return Err(format!(
                "That file holds something an app cannot have: {shown}"
            ));
        }
        if entry.is_dir() {
            continue;
        }
        // Windows does not tell capitals apart.
        if !seen.insert(name.to_lowercase()) {
            return Err(format!("That file holds {shown} twice."));
        }
        let most = if name == DATA {
            LARGEST_DATA
        } else {
            LARGEST_FILE
        };
        let target = name
            .split('/')
            .fold(into.to_path_buf(), |at, part| at.join(part));
        let write = |entry: &mut dyn Read| -> io::Result<u64> {
            fs::create_dir_all(target.parent().unwrap_or(into))?;
            let mut out = File::create_new(&target)?;
            // What a file says about its own size is not believed.
            io::copy(&mut entry.take(most + 1), &mut out)
        };
        let size = write(&mut entry).map_err(|_| broken())?;
        if size > most {
            return Err(large());
        }
        if name != DATA {
            total += size;
            if total > LARGEST_APP {
                return Err(large());
            }
        }
    }
    Ok(())
}

/// Whether a package may hold an entry of this name.
fn belongs(name: &str, folder: bool) -> bool {
    if !folder && matches!(name, ABOUT | "app.json" | DATA) {
        return true;
    }
    let Some(rest) = name.strip_prefix("files/") else {
        return false;
    };
    let rest = match folder {
        true => rest.strip_suffix('/').unwrap_or(rest),
        false => rest,
    };
    if folder && rest.is_empty() {
        return true;
    }
    let parts: Vec<&str> = rest.split('/').collect();
    let deepest = if folder { DEEPEST } else { DEEPEST + 1 };
    let kind = |name: &str| {
        let extension = Path::new(name).extension().and_then(|e| e.to_str());
        extension.and_then(content_type).is_some()
    };
    parts.len() <= deepest
        && parts.iter().all(|part| is_plain(part))
        && (folder || parts.last().is_some_and(|last| kind(last)))
}

/// A name Windows writes as it is read, that goes nowhere else.
fn is_plain(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= LONGEST_PART
        && !part.starts_with([' ', '.'])
        && !part.ends_with([' ', '.'])
        && !is_device_name(part)
        && !part.chars().any(|c| {
            c.is_control()
                || matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
                || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

/// Whether the file is a database that can be read.
fn sound(database: &Path) -> bool {
    let Ok(conn) = rusqlite::Connection::open(database) else {
        return false;
    };
    let guarded = conn
        .set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)
        .and_then(|_| conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false));
    guarded.is_ok()
        && conn
            .query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0))
            .is_ok_and(|said| said == "ok")
}
