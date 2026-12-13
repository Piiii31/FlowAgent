//! What a person chose for the app, kept as one small file.

use std::path::{Path, PathBuf};

use flow_runner::ClaudeCli;
use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Spacing {
    #[default]
    Comfortable,
    Compact,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub theme: Theme,
    pub text_size: TextSize,
    pub spacing: Spacing,
    pub reduce_motion: bool,
    pub canvas_grid: bool,
    /// Shows the technical settings. It hides nothing about safety when off.
    pub developer_mode: bool,
    pub welcome_done: bool,
    pub notify_when_done: bool,
    /// The folder being worked in: by the chat, flow runs and skill installs.
    pub default_folder: Option<String>,
    /// Folders worked in before, newest first.
    pub recent_folders: Vec<String>,
    pub default_model: Option<String>,
    /// The limit a new flow starts with. `None`, the default, is "no limit".
    pub new_flow_budget_usd: Option<f64>,
    /// Where `claude` is, when it should not be looked for.
    pub claude_path: Option<String>,
    /// Which model reads skills. `None` is the cheapest Claude Code offers.
    pub reading_model: Option<String>,
    /// Runs Microsoft's TokenEconomizer with chats and runs; see `saver.rs`.
    pub token_saver: bool,
    /// The apps shown in the side bar, by id.
    pub pinned_apps: Vec<String>,
    /// The person's own rules for the apps Claude builds.
    pub app_instructions: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: Theme::default(),
            text_size: TextSize::default(),
            spacing: Spacing::default(),
            reduce_motion: false,
            canvas_grid: true,
            developer_mode: false,
            welcome_done: false,
            notify_when_done: true,
            default_folder: None,
            recent_folders: Vec::new(),
            default_model: Some("sonnet".into()),
            new_flow_budget_usd: None,
            claude_path: None,
            reading_model: None,
            token_saver: false,
            pinned_apps: Vec::new(),
            app_instructions: String::new(),
        }
    }
}

impl Settings {
    /// What was saved in `dir`, or the defaults. A file that cannot be read is
    /// moved aside, so that saving does not quietly write over it.
    pub fn load(dir: &Path) -> Settings {
        let file = dir.join(FILE);
        let Ok(text) = std::fs::read_to_string(&file) else {
            return Settings::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = std::fs::rename(&file, dir.join(format!("{FILE}.bad")));
            Settings::default()
        })
    }

    /// The `claude` to run: the one chosen in Settings, else the one found.
    pub fn claude_program(&self) -> Result<PathBuf, String> {
        let Some(chosen) = self.claude_path.as_deref().filter(|path| !path.is_empty()) else {
            return ClaudeCli::discover()
                .map(|claude| claude.program)
                .map_err(|e| e.to_string());
        };
        let chosen = PathBuf::from(chosen);
        match chosen.is_file() {
            true => Ok(chosen),
            false => Err(format!(
                "could not find Claude Code at {}. Choose it again in Settings.",
                chosen.display()
            )),
        }
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let text = serde_json::to_string_pretty(self)?;
        // Written whole or not at all.
        let draft = dir.join(format!("{FILE}.new"));
        std::fs::write(&draft, text)?;
        std::fs::rename(draft, dir.join(FILE))
    }
}
