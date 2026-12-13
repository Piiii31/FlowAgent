//! Hooks run commands with no permission asked, so they are off in every run,
//! except for one plugin the app brings itself.

use std::path::{Path, PathBuf};

use tokio::process::Command;

/// A plugin whose hooks may run, and what they need in their environment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hooked {
    pub plugin: PathBuf,
    pub env: Vec<(String, String)>,
}

/// The hooked plugin a run may load. The person's own settings would bring
/// their hooks along, so with those there is none.
pub(crate) fn allowed(hooked: &Option<Hooked>, user_settings: bool) -> Option<&Hooked> {
    hooked.as_ref().filter(|_| !user_settings)
}

/// Gives Claude, and so its hooks, what they need. The folder of this `claude`
/// goes first in `PATH`, so a hook that starts Claude starts the same one.
pub(crate) fn environment(command: &mut Command, hooked: &Hooked, claude: &Path) {
    command.envs(hooked.env.iter().map(|(name, value)| (name, value)));
    let Some(own) = claude.parent().filter(|dir| !dir.as_os_str().is_empty()) else {
        return;
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::iter::once(own.to_path_buf()).chain(std::env::split_paths(&path));
    if let Ok(path) = std::env::join_paths(dirs) {
        command.env("PATH", path);
    }
}
