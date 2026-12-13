//! Small apps that run inside FlowAgent, each in a box of its own.

mod allowed;
mod build;
mod buttons;
mod check;
mod db;
mod net;
mod origin;
mod package;
mod sandbox;
mod serve;
mod store;
mod tools;
mod windows;

pub use allowed::{allow_apps, connect_apps, flow_apps, FlowApp};
pub use build::{build, BoxTrial, BuildError, BuildRequest, Builder, Built, Trial};
pub use buttons::{
    ask_line, choose_flow, page_ask, parse_ask, prepare_press, read_reply, reply_line, run_press,
    Button, ButtonAsk, Pending, Prepared, Press, PressSetup, Reply,
};
pub use check::{check_files, trial_problems};
pub use db::{answer_db, failed_change, AppDb, Changed, DbError, Limits, Step};
pub use net::{allow_sites, answer_fetch, is_site};
pub use package::{Choice, Offer, Relation, Yours};
pub use sandbox::{
    may_navigate, APP_URL, BROWSER_ARGS, HEADERS, PAGE_GUARD, REFRESH, SCHEME, TRIAL_HARNESS,
};
pub use serve::{serve, Served};
pub use store::{AppInfo, Apps};
pub use tools::{
    about_apps, answer_tools, changed_apps, check_actions, serve_tools, tidy_copies, undo_changes,
    ToolServer,
};
pub use windows::{box_command, AppWindows};

use std::path::{Path, PathBuf};

const LONGEST_ID: usize = 64;
const LONGEST_NAME: usize = 100;

/// The folder of the app with this id, or `None` for an id that is not one.
/// The id names a folder, so it may only be small letters, digits and `-`.
pub fn app_dir(data: &Path, id: &str) -> Option<PathBuf> {
    let plain = !id.is_empty()
        && id.len() <= LONGEST_ID
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    (plain && !is_device_name(id)).then(|| data.join("apps").join(id))
}

/// The name an app suggests for a file it saves, cut down to a name only: no
/// folders, nothing Windows cannot write and nothing that hides its real kind.
pub fn safe_file_name(suggested: &str) -> String {
    let last = suggested.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = last
        .chars()
        // Marks that turn text around can dress `.exe` up as `.txt`.
        .filter(|c| {
            !c.is_control()
                && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')
                && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(LONGEST_NAME)
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() || is_device_name(name) {
        "export.txt".to_string()
    } else {
        name.to_string()
    }
}

/// Windows opens a device, not a file, for these names in any folder.
fn is_device_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || (stem.len() == 4
            && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.ends_with(|c: char| c.is_ascii_digit()))
}
