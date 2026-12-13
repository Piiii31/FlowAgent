//! The token saver: Microsoft's TokenEconomizer (MIT), third-party Python that
//! runs as hooks. It is off until the person turns it on, and is fetched then,
//! at one version.
//!
//! The app does not use the plugin it ships with. It writes its own, whose
//! hooks start Python in the saver's folder (see `saver/fa_hook.py`).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};

use flow_runner::Hooked;
use serde::{Deserialize, Serialize};
use serde_json::json;
use skill_hub::{Fetch, Hub, HubError};

/// The version the app fetches, of 2026-12-01.
pub const SAVER_PIN: &str = "7993da53b42288263e2837c96707a2fc30f90066";
const REPO: &str = "microsoft/TokenEconomizer";
const LAUNCHER: &str = include_str!("../saver/fa_hook.py");
/// Exits with an error below 3.10, else says where this Python is.
const PROBE: &str =
    "import sys; sys.exit(1) if sys.version_info < (3, 10) else print(sys.executable)";
/// Its events, and the seconds each may take. No `SessionEnd`: a chat is a new
/// process each turn, so a conversation would count as over after its first
/// message. Without it, a session is learned from once it has gone quiet.
const EVENTS: [(&str, u32); 5] = [
    ("SessionStart", 15),
    ("UserPromptSubmit", 20),
    ("PostToolUse", 60),
    ("PostToolUseFailure", 60),
    ("Stop", 10),
];

#[derive(Debug, thiserror::Error)]
pub enum SaverError {
    #[error("could not fetch the token saver: {0}")]
    Fetch(#[from] HubError),
    #[error("could not set up the token saver: {0}")]
    Io(#[from] io::Error),
    #[error("Python is in a folder whose name the token saver cannot use: {0}")]
    OddPython(String),
}

#[derive(Serialize, Deserialize)]
struct Installed {
    pin: String,
    python: PathBuf,
}

/// The saver's folder in the app's data: its code, the plugin that starts it,
/// and what it has learned.
pub struct Saver {
    home: PathBuf,
}

impl Saver {
    pub fn new(data: &Path) -> Self {
        Saver {
            home: data.join("token-saver"),
        }
    }

    fn code(&self) -> PathBuf {
        self.home.join("code").join(SAVER_PIN)
    }

    fn installed(&self) -> Option<Installed> {
        let text = fs::read(self.home.join("installed.json")).ok()?;
        let installed: Installed = serde_json::from_slice(&text).ok()?;
        let whole = installed.pin == SAVER_PIN
            && installed.python.is_file()
            && self.code().join("tokeneconomizer/plugin/hook.py").is_file();
        whole.then_some(installed)
    }

    /// Whether it has been fetched and can run.
    pub fn ready(&self) -> bool {
        self.installed().is_some()
    }

    /// Fetches the saver and writes the plugin that starts it with `python`.
    pub async fn install<F: Fetch>(&self, hub: &Hub<F>, python: &Path) -> Result<(), SaverError> {
        let command = command(python)?;
        // Until the last file is written, it is not installed.
        remove_file(&self.home.join("installed.json"))?;
        if !self.code().join("tokeneconomizer/plugin/hook.py").is_file() {
            let keep = |path: &str| path == "LICENSE" || path.starts_with("tokeneconomizer/");
            let files = hub.files(REPO, SAVER_PIN, keep).await?;
            let part = self.home.join("code").join("part");
            remove_folder(&part)?;
            for file in files {
                write(&part.join(&file.path), &file.bytes)?;
            }
            remove_folder(&self.code())?;
            fs::rename(&part, self.code())?;
        }

        let plugin = self.home.join("plugin");
        let hooks: serde_json::Map<_, _> = EVENTS
            .iter()
            .map(|(event, timeout)| {
                let hook = json!({ "type": "command", "command": command, "timeout": timeout });
                ((*event).to_string(), json!([{ "hooks": [hook] }]))
            })
            .collect();
        write(
            &plugin.join(".claude-plugin/plugin.json"),
            json!({
                "name": "flowagent-saver",
                "version": "0.0.1",
                "description": "Starts the token saver",
            })
            .to_string()
            .as_bytes(),
        )?;
        write(
            &plugin.join("hooks/hooks.json"),
            json!({ "hooks": hooks }).to_string().as_bytes(),
        )?;
        write(&plugin.join("fa_hook.py"), LAUNCHER.as_bytes())?;
        let installed = Installed {
            pin: SAVER_PIN.into(),
            python: python.into(),
        };
        let installed = serde_json::to_vec(&installed).map_err(io::Error::other)?;
        write(&self.home.join("installed.json"), &installed)?;
        Ok(())
    }

    /// Deletes the code and everything it has learned.
    pub fn remove(&self) -> Result<(), SaverError> {
        // Its background work may still hold a file open for a moment.
        remove_file(&self.home.join("installed.json"))?;
        remove_folder(&self.home)?;
        Ok(())
    }

    /// What a run is given to have the saver, when it is ready. `model` makes
    /// the saver's own calls.
    pub fn hooked(&self, model: &str) -> Option<Hooked> {
        self.installed()?;
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let env = [
            ("TOKENECONOMIZER_HOME", text(self.home.join("state"))),
            ("TE_CORE_PATH", text(self.code())),
            ("TE_MICROSKILLS", "on".into()),
            // Pruning would write block rules into the person's folder.
            ("TE_TOOLPRUNE", "off".into()),
            ("TE_LOOPGUARD", "nudge".into()),
            ("TE_REPOMAP", "off".into()),
            ("TE_HISTORY_IMPORT", "off".into()),
            ("TE_SHADOW", "off".into()),
            ("TE_PAID_MODEL", model.into()),
            ("TE_CLAUDE_PAID_MODEL", model.into()),
        ];
        Some(Hooked {
            plugin: self.home.join("plugin"),
            env: env.map(|(name, value)| (name.to_string(), value)).into(),
        })
    }
}

/// The hook command. It is read by a shell, so a path that the shell would
/// change is refused rather than quoted.
fn command(python: &Path) -> Result<String, SaverError> {
    let text = python.to_string_lossy();
    let text = match cfg!(windows) {
        true => text.replace('\\', "/"),
        false => text.into_owned(),
    };
    if text.contains(['"', '$', '`', '%', '\n']) || (!cfg!(windows) && text.contains('\\')) {
        return Err(SaverError::OddPython(text));
    }
    Ok(format!(
        "\"{text}\" -I -X utf8 \"${{CLAUDE_PLUGIN_ROOT}}/fa_hook.py\""
    ))
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, bytes)
}

fn gone(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn remove_file(path: &Path) -> io::Result<()> {
    gone(fs::remove_file(path))
}

fn remove_folder(path: &Path) -> io::Result<()> {
    gone(fs::remove_dir_all(path))
}

/// The Pythons in `PATH`, each with what goes before its other arguments. The
/// Microsoft Store's stand-ins run nothing, and a relative folder would be read
/// from wherever the app happens to be.
pub fn python_candidates(path: &OsStr) -> Vec<(PathBuf, Vec<&'static str>)> {
    let names: &[(&str, &[&str])] = match cfg!(windows) {
        true => &[
            ("python.exe", &[]),
            ("python3.exe", &[]),
            ("py.exe", &["-3"]),
        ],
        false => &[("python3", &[]), ("python", &[])],
    };
    let dirs: Vec<PathBuf> = std::env::split_paths(path)
        .filter(|dir| dir.is_absolute() && !dir.to_string_lossy().contains("WindowsApps"))
        .collect();
    names
        .iter()
        .flat_map(|(name, before)| {
            dirs.iter()
                .map(move |dir| (dir.join(name), before.to_vec()))
        })
        .filter(|(python, _)| python.is_file())
        .collect()
}

/// The first Python 3.10 or newer on this computer.
pub fn find_python() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    python_candidates(&path)
        .into_iter()
        .find_map(|(python, before)| {
            let mut command = Command::new(python);
            command
                .args(before)
                .args(["-I", "-c", PROBE])
                .stdin(Stdio::null())
                .stderr(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                command.creation_flags(CREATE_NO_WINDOW);
            }
            let out = command.output().ok().filter(|out| out.status.success())?;
            let found = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
            (found.is_absolute() && found.is_file()).then_some(found)
        })
}
