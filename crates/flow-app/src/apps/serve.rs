//! Gives an app its own files, and nothing else.

use std::path::{Path, PathBuf};

use super::is_device_name;

const LARGEST_FILE: u64 = 16 * 1024 * 1024;

/// What the box answers for one address.
pub struct Served {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

/// The file at `url_path` under `root`. Anything else is "not found": the app
/// learns nothing about what is outside its folder.
pub fn serve(root: &Path, url_path: &str) -> Served {
    match read(root, url_path) {
        Some((content_type, body)) => Served {
            status: 200,
            content_type,
            body,
        },
        None => Served {
            status: 404,
            content_type: "text/plain; charset=utf-8",
            body: Vec::new(),
        },
    }
}

/// What every app is given. It lives in FlowAgent, not in the app, so an app
/// gets the current one and cannot swap it for its own.
fn kit(name: &str) -> Option<(&'static str, &'static [u8])> {
    const SCRIPT: &str = "text/javascript; charset=utf-8";
    Some(match name {
        "flow.js" => (SCRIPT, include_bytes!("../../kit/flow.js")),
        "preact.js" => (SCRIPT, include_bytes!("../../kit/preact.js")),
        "icons.js" => (SCRIPT, include_bytes!("../../kit/icons.js")),
        "flow.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../../kit/flow.css"),
        ),
        "inter.woff2" => ("font/woff2", include_bytes!("../../kit/inter.woff2")),
        _ => return None,
    })
}

fn read(root: &Path, url_path: &str) -> Option<(&'static str, Vec<u8>)> {
    let path = decode(url_path)?;
    if let Some(name) = path.strip_prefix("/kit/") {
        return kit(name).map(|(content_type, body)| (content_type, body.to_vec()));
    }
    let rest = path.strip_prefix('/')?;
    let rest = if rest.is_empty() { "index.html" } else { rest };
    if rest.contains(['\\', ':', '\0']) {
        return None;
    }
    let mut file = PathBuf::from(root);
    for part in rest.split('/') {
        // Windows drops trailing dots and spaces, which would let one name
        // stand for another.
        if part.is_empty() || part.ends_with(['.', ' ']) || is_device_name(part) {
            return None;
        }
        file.push(part);
    }
    let content_type = content_type(file.extension()?.to_str()?)?;
    // A link inside the folder may point anywhere, so compare where both
    // really are.
    let file = file.canonicalize().ok()?;
    if !file.starts_with(root.canonicalize().ok()?) {
        return None;
    }
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > LARGEST_FILE {
        return None;
    }
    Some((content_type, std::fs::read(file).ok()?))
}

/// What kind of file an app may have, or `None` for one it may not.
pub(super) fn content_type(extension: &str) -> Option<&'static str> {
    Some(match extension.to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "txt" | "md" | "csv" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => return None,
    })
}

/// Undoes `%xx` once. `None` for a broken escape or text that is not UTF-8.
fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let high = char::from(rest.next()?).to_digit(16)?;
        let low = char::from(rest.next()?).to_digit(16)?;
        bytes.push((high * 16 + low) as u8);
    }
    String::from_utf8(bytes).ok()
}
