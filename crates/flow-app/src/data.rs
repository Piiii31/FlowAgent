//! Where FlowAgent keeps what it remembers between runs.

use std::path::PathBuf;

/// `FLOWAGENT_DATA`, or the usual folder for this system.
pub fn data_dir() -> PathBuf {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = var("FLOWAGENT_DATA") {
        return dir;
    }
    let home = std::env::home_dir();
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home.as_ref()
            .map(|home| home.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| home.as_ref().map(|home| home.join(".local/share")))
    };
    base.or(home).unwrap_or_default().join("flowagent")
}
