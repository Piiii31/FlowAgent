//! Where a program is when the system's search path does not say. An app opened
//! from a menu or a launcher is not given the search path of a terminal, and an
//! installer that has just run may not have changed it for this app yet.

use std::path::PathBuf;

/// The folders programs are put in for a person, as the environment names them.
#[derive(Debug, Clone, Default)]
pub struct Places {
    pub home: Option<PathBuf>,
    /// `%APPDATA%`: where npm puts the programs it installs for a person.
    pub app_data: Option<PathBuf>,
    /// `%LOCALAPPDATA%`.
    pub local_app_data: Option<PathBuf>,
    /// `%ProgramFiles%`: where Node.js goes.
    pub program_files: Option<PathBuf>,
    /// Folders for every user, such as `/usr/local/bin`.
    pub system: Vec<PathBuf>,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        Self {
            home: var("USERPROFILE").or_else(|| var("HOME")),
            app_data: var("APPDATA"),
            local_app_data: var("LOCALAPPDATA"),
            program_files: var("ProgramFiles"),
            system: if cfg!(windows) {
                Vec::new()
            } else {
                ["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"]
                    .into_iter()
                    .map(PathBuf::from)
                    .collect()
            },
        }
    }

    /// Where a program is likely to be, most likely first.
    fn folders(&self) -> Vec<PathBuf> {
        let mut folders = Vec::new();
        if let Some(home) = &self.home {
            folders.push(home.join(".local").join("bin"));
            folders.push(home.join(".claude").join("local"));
            folders.push(home.join(".npm-global").join("bin"));
        }
        if let Some(app_data) = &self.app_data {
            folders.push(app_data.join("npm"));
        }
        if let Some(local) = &self.local_app_data {
            folders.push(local.join("Programs").join("Ollama"));
        }
        if let Some(programs) = &self.program_files {
            folders.push(programs.join("nodejs"));
        }
        folders.extend(self.system.iter().cloned());
        folders
    }
}

/// The file `name` is, in the first of the usual folders that holds it.
pub fn locate_in(name: &str, places: &Places, windows: bool) -> Option<PathBuf> {
    let files: Vec<String> = if windows {
        ["exe", "cmd", "bat"]
            .iter()
            .map(|extension| format!("{name}.{extension}"))
            .collect()
    } else {
        vec![name.to_string()]
    };
    places.folders().into_iter().find_map(|folder| {
        files
            .iter()
            .map(|file| folder.join(file))
            .find(|path| path.is_file())
    })
}

/// The program called `name`: the one the search path finds, else the one in a
/// usual folder.
pub fn locate(name: &str) -> Option<PathBuf> {
    which::which(name)
        .ok()
        .or_else(|| locate_in(name, &Places::from_env(), cfg!(windows)))
}
