//! Files a flow made, read so the window can show them. A step says in its answer where it saved
//! a picture, a sound or a table; the window asks for that file here. What the answer names comes
//! from a model, so nothing it names is trusted: a file is read only when it is inside the folder
//! the flow worked in, and only up to a size the window can hold.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// The most a picture, a sound, a video and a text may be, in bytes, to be sent to the window.
pub const MOST_IMAGE: u64 = 10 * 1024 * 1024;
pub const MOST_AUDIO: u64 = 20 * 1024 * 1024;
pub const MOST_VIDEO: u64 = 30 * 1024 * 1024;
pub const MOST_TEXT: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Image,
    Video,
    Audio,
    Pdf,
    /// A table in text: comma or tab separated.
    Table,
    Text,
    Other,
}

/// A file as the window is given it. `data` is the file's bytes, encoded, for the kinds a page can
/// play or draw itself; `text` is the start of a table or a text. A file that is too big, or is
/// shown by another program, comes with a `note` and neither.
#[derive(Debug, Clone, Serialize)]
pub struct Artifact {
    pub name: String,
    /// The file's full path, for the buttons that open it.
    pub path: String,
    pub kind: Kind,
    pub mime: &'static str,
    pub bytes: u64,
    /** Whether the system may open it with the program set for it; see `may_open`. */
    pub openable: bool,
    pub data: Option<String>,
    pub text: Option<String>,
    pub note: Option<String>,
}

fn ending(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|ending| ending.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// What a file is, by its ending, and the name of its type.
pub fn kind_of(name: &str) -> (Kind, &'static str) {
    match ending(name).as_str() {
        "png" => (Kind::Image, "image/png"),
        "jpg" | "jpeg" => (Kind::Image, "image/jpeg"),
        "gif" => (Kind::Image, "image/gif"),
        "webp" => (Kind::Image, "image/webp"),
        "svg" => (Kind::Image, "image/svg+xml"),
        "mp4" | "m4v" => (Kind::Video, "video/mp4"),
        "webm" => (Kind::Video, "video/webm"),
        "mov" => (Kind::Video, "video/quicktime"),
        "mp3" => (Kind::Audio, "audio/mpeg"),
        "wav" => (Kind::Audio, "audio/wav"),
        "ogg" => (Kind::Audio, "audio/ogg"),
        "m4a" => (Kind::Audio, "audio/mp4"),
        "flac" => (Kind::Audio, "audio/flac"),
        "pdf" => (Kind::Pdf, "application/pdf"),
        "csv" => (Kind::Table, "text/csv"),
        "tsv" => (Kind::Table, "text/tab-separated-values"),
        "md" | "txt" | "json" | "log" => (Kind::Text, "text/plain"),
        _ => (Kind::Other, "application/octet-stream"),
    }
}

/// Whether the system may open the file with the program that is set for it. Pictures, sound,
/// video, PDFs, tables, text and office documents may; anything that could run, and anything not
/// known, may only be shown in its folder.
pub fn may_open(name: &str) -> bool {
    match kind_of(name).0 {
        Kind::Other => matches!(
            ending(name).as_str(),
            "docx" | "doc" | "xlsx" | "xls" | "pptx" | "ppt" | "odt" | "ods" | "odp" | "rtf"
        ),
        _ => true,
    }
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64, with the `=` padding.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let (a, b, c) = (chunk[0], chunk.get(1).copied(), chunk.get(2).copied());
        let group =
            (u32::from(a) << 16) | (u32::from(b.unwrap_or(0)) << 8) | u32::from(c.unwrap_or(0));
        out.push(ALPHABET[(group >> 18) as usize & 63] as char);
        out.push(ALPHABET[(group >> 12) as usize & 63] as char);
        out.push(if b.is_some() {
            ALPHABET[(group >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.is_some() {
            ALPHABET[group as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// The file named, resolved to where it really is. Links and `..` are followed first, so what is
/// checked is the file that would be read.
pub fn resolve(folder: &Path, path: &str) -> Result<PathBuf, String> {
    if folder.as_os_str().is_empty() {
        return Err("This run has no folder, so its files cannot be found.".into());
    }
    let base = fs::canonicalize(folder)
        .map_err(|_| "The folder this ran in is not there any more.".to_string())?;
    let wanted = Path::new(path.trim());
    let joined = if wanted.is_absolute() {
        wanted.to_path_buf()
    } else {
        base.join(wanted)
    };
    let real = fs::canonicalize(&joined)
        .map_err(|_| format!("That file is not there: {}", path.trim()))?;
    if !real.starts_with(&base) {
        return Err(
            "That file is outside the folder the flow worked in, so Noon does not open it.".into(),
        );
    }
    if !real.is_file() {
        return Err("That is not a file.".into());
    }
    Ok(real)
}

/// Copies a file a flow made to where the person chose, which they picked in the system's own
/// save window. Only a file inside the folder the flow worked in is copied, and nothing is
/// ever moved or deleted. Gives back the file's name for a message.
pub fn save_copy(folder: &Path, path: &str, to: &Path) -> Result<String, String> {
    let real = resolve(folder, path)?;
    if to.as_os_str().is_empty() || to.is_dir() {
        return Err("Choose a file name to save the copy under.".into());
    }
    if fs::canonicalize(to).is_ok_and(|there| there == real) {
        return Err("That is the same file, so nothing was copied.".into());
    }
    fs::copy(&real, to).map_err(|e| format!("Could not save the copy: {e}"))?;
    Ok(real
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default())
}

fn limit_of(kind: Kind) -> Option<u64> {
    match kind {
        Kind::Image => Some(MOST_IMAGE),
        Kind::Audio => Some(MOST_AUDIO),
        Kind::Video => Some(MOST_VIDEO),
        _ => None,
    }
}

/// Reads a file the flow made, for the window.
pub fn read(folder: &Path, path: &str) -> Result<Artifact, String> {
    let real = resolve(folder, path)?;
    let name = real
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file")
        .to_string();
    let (kind, mime) = kind_of(&name);
    let openable = may_open(&name);
    let bytes = fs::metadata(&real)
        .map_err(|error| error.to_string())?
        .len();
    let mut file = Artifact {
        name,
        path: real.display().to_string(),
        kind,
        mime,
        bytes,
        openable,
        data: None,
        text: None,
        note: None,
    };
    match kind {
        Kind::Image | Kind::Audio | Kind::Video => {
            if bytes > limit_of(kind).unwrap_or(0) {
                file.note = Some("This file is too big to show here. Open it instead.".into());
            } else {
                let content = fs::read(&real).map_err(|error| error.to_string())?;
                file.data = Some(encode(&content));
            }
        }
        Kind::Table | Kind::Text => {
            let mut head = Vec::new();
            File::open(&real)
                .and_then(|opened| opened.take(MOST_TEXT as u64).read_to_end(&mut head))
                .map_err(|error| error.to_string())?;
            file.text = Some(String::from_utf8_lossy(&head).into_owned());
            if bytes > MOST_TEXT as u64 {
                file.note =
                    Some("Only the first part is shown. Open the file to read all of it.".into());
            }
        }
        Kind::Pdf | Kind::Other => {}
    }
    Ok(file)
}
