//! Starting a tool's programs: no shell, in the tool's own folder, with a time
//! limit, a cap on what is kept of the output, and without the person's secrets.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The most letters of output a step is given.
pub const MOST_TEXT: usize = 80_000;
/// How much is kept while a program runs, before the middle is cut out.
const KEPT: usize = 400_000;
/// Where `python -m venv` makes its folder, by the usual names.
const VENVS: [&str; 3] = [".venv", "venv", "env"];

#[derive(Debug, Clone, Default)]
pub struct Output {
    /// What it printed, both ways, in the order it came.
    pub text: String,
    /// Whether it ended on its own with a success.
    pub ok: bool,
    pub timed_out: bool,
}

/// Whether an environment variable looks like a secret.
pub fn is_secret_name(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    [
        "KEY",
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
        "COOKIE",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// Where a program is: in a virtual environment of the tool's folder first,
/// then on the computer's PATH.
pub fn program_path(folder: &Path, name: &str) -> Option<PathBuf> {
    let (bin, endings): (&str, &[&str]) = match cfg!(windows) {
        true => ("Scripts", &[".exe", ".cmd", ".bat"]),
        false => ("bin", &[""]),
    };
    for venv in VENVS {
        for ending in endings {
            let found = folder.join(venv).join(bin).join(format!("{name}{ending}"));
            if found.is_file() {
                return Some(found);
            }
        }
    }
    let path = std::env::var_os("PATH")?;
    let windows_endings: Vec<String> = match cfg!(windows) {
        true => std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .map(str::to_ascii_lowercase)
            .collect(),
        false => vec![String::new()],
    };
    for dir in std::env::split_paths(&path) {
        for ending in &windows_endings {
            let found = dir.join(format!("{name}{ending}"));
            if found.is_file() {
                return Some(found);
            }
        }
    }
    None
}

/// A file named in a tool's own words, if it is really inside its folder.
pub fn inside(folder: &Path, relative: &str) -> Option<PathBuf> {
    let root = folder.canonicalize().ok()?;
    let file = folder.join(relative).canonicalize().ok()?;
    (file.starts_with(&root) && file.is_file()).then_some(file)
}

/// Keeps the start and the end of too long a text.
pub fn cap(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    if letters.len() <= MOST_TEXT {
        return text.to_string();
    }
    let (head, tail) = (MOST_TEXT * 5 / 8, MOST_TEXT * 3 / 8);
    format!(
        "{}\n\n[... {} letters left out ...]\n\n{}",
        letters[..head].iter().collect::<String>(),
        letters.len() - head - tail,
        letters[letters.len() - tail..].iter().collect::<String>()
    )
}

/// Runs `words` (then `extra`) in `folder` and waits for it. `on_line` is told
/// each line as it comes. `keep` names the variables the tool may read even if
/// they look like secrets, because the person gave them to it.
pub fn start(
    folder: &Path,
    words: &[String],
    extra: &[String],
    timeout: Duration,
    keep: &[String],
    on_line: Option<&dyn Fn(&str)>,
) -> Result<Output, String> {
    let first = words.first().ok_or("there is nothing to run")?;
    let program = match first.contains(['/', '\\']) {
        true => inside(
            folder,
            first.trim_start_matches("./").trim_start_matches(".\\"),
        )
        .ok_or_else(|| format!("`{first}` is not in the tool's folder"))?,
        false => program_path(folder, first)
            .ok_or_else(|| format!("`{first}` is not installed on this computer"))?,
    };
    let mut command = Command::new(&program);
    command
        .args(&words[1..])
        .args(extra)
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy();
        if is_secret_name(&name) && !keep.iter().any(|kept| *kept == *name) {
            command.env_remove(name.as_ref());
        }
    }
    hide_window(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| format!("could not start `{first}`: {e}"))?;

    let (send, receive) = mpsc::channel::<String>();
    let mut readers = Vec::new();
    let pipes: [Option<Box<dyn std::io::Read + Send>>; 2] = [
        child.stdout.take().map(|p| Box::new(p) as _),
        child.stderr.take().map(|p| Box::new(p) as _),
    ];
    for pipe in pipes.into_iter().flatten() {
        let send = send.clone();
        readers.push(std::thread::spawn(move || {
            let mut reader = BufReader::new(pipe);
            let mut line = Vec::new();
            while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                let text = String::from_utf8_lossy(&line).trim_end().to_string();
                line.clear();
                if send.send(text).is_err() {
                    break;
                }
            }
        }));
    }
    drop(send);

    let began = Instant::now();
    let mut text = String::new();
    let take = |line: String, text: &mut String| {
        if let Some(on_line) = on_line {
            on_line(&line);
        }
        if text.len() < KEPT {
            text.push_str(&line);
            text.push('\n');
        }
    };
    let (mut status, mut timed_out) = (None, false);
    while status.is_none() {
        match receive.recv_timeout(Duration::from_millis(50)) {
            Ok(line) => take(line, &mut text),
            Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => {}
        }
        status = child.try_wait().map_err(|e| e.to_string())?;
        if status.is_none() && began.elapsed() > timeout {
            let _ = child.kill();
            status = child.wait().ok();
            timed_out = true;
        }
    }
    // What was said just before it ended. A helper it started may keep the pipes
    // open, so waiting is bounded.
    while let Ok(line) = receive.recv_timeout(Duration::from_millis(200)) {
        take(line, &mut text);
    }
    Ok(Output {
        text: text.trim_end().to_string(),
        ok: !timed_out && status.is_some_and(|s| s.success()),
        timed_out,
    })
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_window(_command: &mut Command) {}
