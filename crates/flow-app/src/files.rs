//! The files of the working folder, for the screen that shows them. Nothing
//! here reaches outside that folder.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

/// How much of a file is shown.
const PREVIEW_BYTES: usize = 200 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("that is not inside the working folder")]
    Outside,
    #[error("`{0}` cannot be used as a folder name")]
    BadName(String),
    #[error("there is already something called `{0}` there")]
    Exists(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preview {
    /// `None` when the file is not text.
    pub text: Option<String>,
    pub truncated: bool,
    pub size: u64,
}

/// What `relative` names inside `root`, if that is really inside it: neither
/// `..` nor a link may lead out.
pub fn inside(root: &Path, relative: &str) -> Result<PathBuf, FileError> {
    let relative = Path::new(relative);
    let plain = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    if !plain {
        return Err(FileError::Outside);
    }
    let root = root.canonicalize()?;
    let path = root.join(relative).canonicalize()?;
    match path.starts_with(&root) {
        true => Ok(path),
        false => Err(FileError::Outside),
    }
}

/// Folders first, then files, by name. Git's own folder is left out.
pub fn list_folder(root: &Path, relative: &str) -> Result<Vec<Entry>, FileError> {
    let mut entries: Vec<Entry> = fs::read_dir(inside(root, relative)?)?
        .flatten()
        .filter(|entry| entry.file_name() != ".git")
        .map(|entry| {
            let found = fs::metadata(entry.path()).ok();
            Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                dir: found.as_ref().is_some_and(|m| m.is_dir()),
                size: found.filter(|m| m.is_file()).map_or(0, |m| m.len()),
            }
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
    Ok(entries)
}

/// The start of a text file.
pub fn read_file(root: &Path, relative: &str) -> Result<Preview, FileError> {
    use std::io::Read;

    let path = inside(root, relative)?;
    let size = fs::metadata(&path)?.len();
    let mut bytes = Vec::new();
    fs::File::open(&path)?
        .take(PREVIEW_BYTES as u64)
        .read_to_end(&mut bytes)?;
    let truncated = size > bytes.len() as u64;

    let text = match bytes.contains(&0) {
        true => None,
        false => Some(match std::str::from_utf8(&bytes) {
            Ok(text) => text.to_string(),
            // The cut fell inside a letter.
            Err(e) if truncated && e.error_len().is_none() => {
                String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned()
            }
            Err(_) => String::from_utf8_lossy(&bytes).into_owned(),
        }),
    };
    Ok(Preview {
        text,
        truncated,
        size,
    })
}

/// Makes the folder `name` in `parent`, and says where it is.
pub fn make_folder(parent: &Path, name: &str) -> Result<PathBuf, FileError> {
    let usable = !name.trim().is_empty()
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
        && !flow_core::is_device_name(name);
    if !usable {
        return Err(FileError::BadName(name.into()));
    }
    let path = parent.join(name);
    match fs::create_dir(&path) {
        Ok(()) => Ok(path),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(FileError::Exists(name.into()))
        }
        Err(e) => Err(e.into()),
    }
}

/// Whether an edit of `path` stays in the folder and away from the settings
/// that decide what may run there. Anything unclear is a no, which only means
/// the person is asked.
pub fn editable(root: &Path, path: &Path) -> bool {
    let path = root.join(path);
    if path.components().any(|part| part == Component::ParentDir) {
        return false;
    }
    let Ok(root) = root.canonicalize() else {
        return false;
    };
    // The part that exists is resolved, so that links and short names show
    // where they really lead. The rest does not exist yet.
    let mut existing = path.as_path();
    let mut new = Vec::new();
    let real = loop {
        if let Ok(real) = existing.canonicalize() {
            break real;
        }
        let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
            return false;
        };
        new.push(name.to_os_string());
        existing = parent;
    };
    let Ok(inner) = real.strip_prefix(&root) else {
        return false;
    };

    inner
        .components()
        .map(|part| part.as_os_str().to_os_string())
        .chain(new.into_iter().rev())
        .all(|name| {
            let name = name.to_string_lossy().to_lowercase();
            // Windows drops a final dot or space, and `:` names a stream.
            !name.ends_with(['.', ' '])
                && !name.contains(':')
                && name != ".claude"
                && name != ".git"
        })
}
