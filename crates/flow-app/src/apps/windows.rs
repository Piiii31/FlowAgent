//! The windows of the apps that are open. Each one is a program of its own (see
//! `app/src-tauri/src/apps.rs`), which is told what to do over its input and
//! asks for things over its output.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a window is given to close by itself.
const PATIENCE: Duration = Duration::from_secs(3);

/// The command that shows an app, run by the same program as FlowAgent.
pub fn box_command(program: &Path, data: &Path, id: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args([OsStr::new("app"), id.as_ref(), "--data".as_ref()])
        .arg(data);
    // The web view reads these. Set for FlowAgent, they would give every app the
    // same browser storage, and could open the box.
    command.env_remove("WEBVIEW2_USER_DATA_FOLDER");
    command.env_remove("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER");
    if !cfg!(debug_assertions) {
        command.env_remove("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS");
    }
    command
}

#[derive(Default)]
pub struct AppWindows {
    open: Mutex<HashMap<String, Child>>,
}

fn tell(child: &mut Child, words: &str) -> bool {
    child.stdin.as_mut().is_some_and(|input| {
        writeln!(input, "{words}")
            .and_then(|_| input.flush())
            .is_ok()
    })
}

fn alive(child: &mut Child) -> bool {
    matches!(child.try_wait(), Ok(None))
}

impl AppWindows {
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<String, Child>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Shows the app. One that is already open is brought forward instead.
    /// True when a window was started; `heard` is given each line it says, and
    /// `left` is called when that window says no more because it has gone.
    pub fn open(
        &self,
        id: &str,
        start: impl FnOnce() -> Command,
        heard: impl Fn(String) + Send + 'static,
        left: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<bool> {
        let mut open = self.all();
        if let Some(child) = open.get_mut(id) {
            if alive(child) && tell(child, "front") {
                return Ok(false);
            }
        }
        let mut child = start()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        if let Some(output) = child.stdout.take() {
            // Read to the end, or a window with something to say would wait.
            std::thread::spawn(move || {
                let lines = BufReader::new(output).lines();
                lines.map_while(Result::ok).for_each(heard);
                left();
            });
        }
        open.insert(id.to_string(), child);
        Ok(true)
    }

    /// Tells the app's window something. False when it is not open.
    pub fn answer(&self, id: &str, line: &str) -> bool {
        self.all()
            .get_mut(id)
            .is_some_and(|child| alive(child) && tell(child, line))
    }

    pub fn running(&self, id: &str) -> bool {
        self.all().get_mut(id).is_some_and(alive)
    }

    /// Closes the app's window and waits until it has gone.
    pub fn close(&self, id: &str) {
        let Some(mut child) = self.all().remove(id) else {
            return;
        };
        tell(&mut child, "close");
        // Its input ends too, which a window that missed the words also notices.
        drop(child.stdin.take());
        let end = Instant::now() + PATIENCE;
        while alive(&mut child) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        if alive(&mut child) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
