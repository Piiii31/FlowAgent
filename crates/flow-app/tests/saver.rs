//! The token saver: third-party Python, fetched at one version and started by
//! a launcher of the app's own.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use flow_app::{find_python, python_candidates, Saver, SAVER_PIN};
use flow_runner::{ChatRequest, ClaudeCli, ClaudeRequest, Converse, Engine, Session};
use skill_hub::{Fetch, Hub, HubError, Web};

struct Pages(HashMap<String, Vec<u8>>);

impl Fetch for Pages {
    async fn get(&self, url: &str, _max_age: Duration) -> Result<Vec<u8>, HubError> {
        self.0
            .get(url)
            .cloned()
            .ok_or_else(|| HubError::NotFound(url.to_string()))
    }
}

const REPO: &str = "microsoft/TokenEconomizer";

/// GitHub with a stand-in for the saver at the pinned version.
fn github(files: &[(&str, &str)]) -> Hub<Pages> {
    let tree: Vec<String> = files
        .iter()
        .map(|(path, text)| {
            format!(
                r#"{{"path":"{path}","mode":"100644","type":"blob","size":{}}}"#,
                text.len()
            )
        })
        .collect();
    let mut pages = HashMap::new();
    pages.insert(
        format!("https://api.github.com/repos/{REPO}/git/trees/{SAVER_PIN}?recursive=1"),
        format!(r#"{{"tree":[{}],"truncated":false}}"#, tree.join(",")).into_bytes(),
    );
    for (path, text) in files {
        let url = format!("https://raw.githubusercontent.com/{REPO}/{SAVER_PIN}/{path}");
        pages.insert(url, text.as_bytes().to_vec());
    }
    Hub::new(Pages(pages))
}

/// A hook that writes down where it runs and where it would start more work.
const HOOK: &str = r#"
import os, sys
from . import winspawn

def main(argv):
    said = sys.stdin.buffer.read().decode()
    with open("ran.txt", "w", encoding="utf-8") as out:
        out.write(os.getcwd() + "\n")
        out.write(winspawn.spawn(["te"], "the-project", {}, "log") + "\n")
        out.write(said)
    print("{}")
    return 0
"#;
const SPAWN: &str = "def spawn(cmd, cwd, env, log):\n    return cwd\n";

fn package() -> Vec<(&'static str, &'static str)> {
    vec![
        ("LICENSE", "MIT"),
        ("tokeneconomizer/__init__.py", ""),
        ("tokeneconomizer/plugin/__init__.py", ""),
        ("tokeneconomizer/plugin/hook.py", HOOK),
        ("tokeneconomizer/plugin/winspawn.py", SPAWN),
        ("plugin/scripts/te-hook", "#!/bin/sh"),
        ("experiments/run.py", "no"),
    ]
}

async fn installed(data: &Path, python: &Path) -> Saver {
    let saver = Saver::new(data);
    saver.install(&github(&package()), python).await.unwrap();
    saver
}

/// Any file that is there does, for tests that do not run Python.
fn some_file(folder: &Path) -> PathBuf {
    let python = folder.join("python.exe");
    std::fs::write(&python, "").unwrap();
    python
}

#[tokio::test]
async fn turning_it_on_fetches_the_package_and_writes_its_own_plugin() {
    let folder = tempfile::tempdir().unwrap();
    let python = some_file(folder.path());
    assert!(!Saver::new(folder.path()).ready());
    assert!(Saver::new(folder.path()).hooked("haiku").is_none());

    let saver = installed(folder.path(), &python).await;
    assert!(saver.ready());
    let hooked = saver.hooked("claude-haiku-9").unwrap();
    let env: HashMap<&str, &str> = hooked
        .env
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let code = Path::new(env["TE_CORE_PATH"]);
    assert!(code.join("tokeneconomizer/plugin/hook.py").is_file());
    assert!(code.join("LICENSE").is_file());
    // Only the package and its licence: not the repository's scripts or tests.
    assert!(!code.join("plugin").exists() && !code.join("experiments").exists());
    assert!(env["TOKENECONOMIZER_HOME"].starts_with(folder.path().to_str().unwrap()));
    // It must never write rules into the person's folder.
    assert_eq!(env["TE_TOOLPRUNE"], "off");
    assert_eq!(env["TE_MICROSKILLS"], "on");
    assert_eq!(env["TE_HISTORY_IMPORT"], "off");
    assert_eq!(env["TE_CLAUDE_PAID_MODEL"], "claude-haiku-9");

    let hooks = std::fs::read_to_string(hooked.plugin.join("hooks/hooks.json")).unwrap();
    let hooks: serde_json::Value = serde_json::from_str(&hooks).unwrap();
    let mut events: Vec<&String> = hooks["hooks"].as_object().unwrap().keys().collect();
    events.sort();
    // No SessionEnd: a chat is a new process each turn, so it would end each time.
    assert_eq!(
        events,
        [
            "PostToolUse",
            "PostToolUseFailure",
            "SessionStart",
            "Stop",
            "UserPromptSubmit"
        ]
    );
    let command = hooks["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let python = python.to_string_lossy().replace('\\', "/");
    assert_eq!(
        command,
        format!("\"{python}\" -I -X utf8 \"${{CLAUDE_PLUGIN_ROOT}}/fa_hook.py\"")
    );
    assert!(hooked.plugin.join(".claude-plugin/plugin.json").is_file());
    assert!(hooked.plugin.join("fa_hook.py").is_file());
}

#[tokio::test]
async fn removing_it_deletes_the_code_and_what_it_learned() {
    let folder = tempfile::tempdir().unwrap();
    let saver = installed(folder.path(), &some_file(folder.path())).await;
    let state = folder.path().join("token-saver/state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("facts.json"), "{}").unwrap();
    saver.remove().unwrap();
    assert!(!folder.path().join("token-saver").exists());
    assert!(!saver.ready() && saver.hooked("haiku").is_none());
    // Removing what is not there is fine.
    saver.remove().unwrap();
}

#[tokio::test]
async fn a_download_that_stops_half_way_is_not_ready() {
    let folder = tempfile::tempdir().unwrap();
    let python = some_file(folder.path());
    let mut hub_files = package();
    hub_files.push(("tokeneconomizer/missing.py", "x"));
    let mut hub = github(&hub_files);
    let url =
        format!("https://raw.githubusercontent.com/{REPO}/{SAVER_PIN}/tokeneconomizer/missing.py");
    hub = Hub::new(Pages({
        let mut pages = hub.fetch().0.clone();
        pages.remove(&url);
        pages
    }));
    let saver = Saver::new(folder.path());
    assert!(saver.install(&hub, &python).await.is_err());
    assert!(!saver.ready() && saver.hooked("haiku").is_none());
}

#[tokio::test]
async fn a_python_path_a_shell_would_change_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let odd = folder.path().join("$HOME");
    std::fs::create_dir(&odd).unwrap();
    let refused = Saver::new(folder.path())
        .install(&github(&package()), &some_file(&odd))
        .await;
    assert!(refused.unwrap_err().to_string().contains("$HOME"));
}

#[test]
fn python_is_looked_for_only_in_real_folders() {
    let folder = tempfile::tempdir().unwrap();
    let real = folder.path().join("Python");
    let store = folder.path().join("WindowsApps");
    let name = if cfg!(windows) {
        "python.exe"
    } else {
        "python3"
    };
    for dir in [&real, &store] {
        std::fs::create_dir(dir).unwrap();
        std::fs::write(dir.join(name), "").unwrap();
    }
    let path: OsString = std::env::join_paths([
        PathBuf::from("."),
        store,
        folder.path().join("none"),
        real.clone(),
    ])
    .unwrap();
    let found = python_candidates(&path);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, real.join(name));
}

/// Runs the launcher as Claude Code would: inside the project folder.
#[tokio::test]
async fn the_launcher_leaves_the_project_folder_before_it_does_anything() {
    let Some(python) = find_python() else {
        eprintln!("no Python 3.10 or newer here, so the launcher is not tried");
        return;
    };
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    // Python would import this one from the folder it is started in.
    std::fs::write(project.path().join("json.py"), "raise SystemExit(9)").unwrap();
    let saver = installed(data.path(), &python).await;
    let hooked = saver.hooked("haiku").unwrap();
    let mut child = Command::new(&python)
        .args(["-I", "-X", "utf8"])
        .arg(hooked.plugin.join("fa_hook.py"))
        .envs(hooked.env.iter().map(|(name, value)| (name, value)))
        .current_dir(project.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"the event").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let state = data.path().join("token-saver/state");
    let ran = std::fs::read_to_string(state.join("ran.txt")).unwrap();
    let lines: Vec<&str> = ran.lines().collect();
    let same =
        |a: &str, b: &Path| Path::new(a).canonicalize().unwrap() == b.canonicalize().unwrap();
    // It runs in its own folder, and so would what it starts later.
    assert!(same(lines[0], &state), "{ran}");
    assert!(same(lines[1], &state), "{ran}");
    assert_eq!(lines[2], "the event");
}

fn files_under(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// The sessions the saver has been told about.
fn sessions(state: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    files_under(state, &mut found);
    found.retain(|path| {
        path.parent().is_some_and(|dir| dir.ends_with("sessions"))
            && path.extension().is_some_and(|ext| ext == "json")
    });
    found
}

/// The real thing: the saver as GitHub has it, and Claude Code as it is here.
/// The folder's own settings hold a hook that would write `marker.txt`. It needs
/// Python, the network and a signed-in Claude Code, and costs a little:
/// `cargo test -p flow-app --test saver -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn real_claude_runs_the_savers_hooks_and_no_others() {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let settings = folder.path().join(".claude");
    std::fs::create_dir(&settings).unwrap();
    let hook = r#"[{"hooks":[{"type":"command","command":"echo ran >> marker.txt"}]}]"#;
    let hooks =
        format!(r#"{{"hooks":{{"SessionStart":{hook},"UserPromptSubmit":{hook},"Stop":{hook}}}}}"#);
    for name in ["settings.json", "settings.local.json"] {
        std::fs::write(settings.join(name), &hooks).unwrap();
    }
    let marker = folder.path().join("marker.txt");
    let claude = ClaudeCli::discover().unwrap();

    // The planted hook does work when the folder's settings are read. A model
    // that does not exist costs nothing.
    let mut control = Command::new(&claude.program)
        .args([
            "-p",
            "--setting-sources",
            "project",
            "--model",
            "flowagent-check",
        ])
        .current_dir(folder.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    control.stdin.take().unwrap().write_all(b"hello").unwrap();
    control.wait().unwrap();
    assert!(
        marker.is_file(),
        "the planted hook never ran, so this proves nothing"
    );
    std::fs::remove_file(&marker).unwrap();

    let python = find_python().expect("Python 3.10 or newer");
    let saver = Saver::new(data.path());
    let hub = Hub::new(Web::new(None));
    saver.install(&hub, &python).await.unwrap();
    let state = data.path().join("token-saver/state");

    // A step, with no skills and no session kept.
    let (events, _said) = tokio::sync::mpsc::unbounded_channel();
    let step = ClaudeRequest {
        prompt: "Reply with the word OK.".into(),
        model: Some("haiku".into()),
        cwd: folder.path().into(),
        hooked: saver.hooked("haiku"),
        ..Default::default()
    };
    let answer = claude.run(step, events).await.unwrap();
    println!("step: {:?}, ${:.4}", answer.text, answer.cost_usd);
    assert!(!answer.is_error);
    assert!(!marker.exists(), "the folder's own hook ran");
    let after_step = sessions(&state);
    assert_eq!(after_step.len(), 1, "the saver heard nothing of the step");

    // A chat turn.
    let (events, _said) = tokio::sync::mpsc::unbounded_channel();
    let id = uuid::Uuid::new_v4().to_string();
    let chat = ChatRequest {
        message: "Reply with the word OK.".into(),
        model: Some("haiku".into()),
        session: Session::New(id.clone()),
        cwd: folder.path().into(),
        hooked: saver.hooked("haiku"),
        ..Default::default()
    };
    let answer = claude.converse(chat, events).await.unwrap();
    println!("chat: {:?}, ${:.4}", answer.text, answer.cost_usd);
    assert!(!answer.is_error);
    assert!(!marker.exists(), "the folder's own hook ran");
    assert_eq!(
        sessions(&state).len(),
        2,
        "the saver heard nothing of the chat"
    );

    // The chat has been quiet for long enough, so the next session start learns
    // from it, in a process of its own that outlives the hook.
    let home = std::env::home_dir().unwrap();
    let mut logs = Vec::new();
    files_under(&home.join(".claude").join("projects"), &mut logs);
    let transcript = logs
        .into_iter()
        .find(|path| path.ends_with(format!("{id}.jsonl")))
        .expect("the chat's transcript");
    let long_ago = std::time::SystemTime::now() - Duration::from_secs(900);
    std::fs::File::options()
        .write(true)
        .open(&transcript)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    let (events, _said) = tokio::sync::mpsc::unbounded_channel();
    let next = ClaudeRequest {
        prompt: "hello".into(),
        // Costs nothing, and the session still starts.
        model: Some("flowagent-check".into()),
        cwd: folder.path().into(),
        hooked: saver.hooked("haiku"),
        ..Default::default()
    };
    let _ = claude.run(next, events).await;
    let learned = |found: &[PathBuf]| found.iter().any(|f| f.ends_with("folded.json"));
    let mut kept = Vec::new();
    for _ in 0..60 {
        kept.clear();
        files_under(&state, &mut kept);
        if learned(&kept) {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    for file in kept
        .iter()
        .filter(|f| f.extension().is_some_and(|ext| ext == "log") || f.ends_with("folded.json"))
    {
        println!(
            "--- {}\n{}",
            file.display(),
            std::fs::read_to_string(file).unwrap()
        );
    }
    assert!(learned(&kept), "nothing was learned in the background");
    for file in &kept {
        println!("kept: {}", file.strip_prefix(&state).unwrap().display());
        if file.file_name().is_some_and(|name| name == "errors.log") {
            panic!("{}", std::fs::read_to_string(file).unwrap());
        }
    }
    // Nothing was written into the folder but what was there.
    let mut in_folder = Vec::new();
    files_under(folder.path(), &mut in_folder);
    assert_eq!(in_folder.len(), 2, "{in_folder:?}");
    saver.remove().unwrap();
}
