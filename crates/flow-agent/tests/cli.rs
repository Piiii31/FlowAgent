use flow_agent::cli::{codex_args, gemini_args, Codex, Dialect, Gemini};
use flow_agent::{AgentEngine, AnyEngine, Memory};
use flow_core::StepMode;
use flow_runner::{ClaudeCli, ClaudeEvent, ClaudeRequest, Engine, Session};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::mpsc::unbounded_channel;

fn lines(dialect: &mut impl Dialect, text: &[&str]) -> Vec<ClaudeEvent> {
    text.iter()
        .flat_map(|line| dialect.line(line).events)
        .collect()
}

#[test]
fn gemini_words_tools_and_the_result_are_read() {
    let mut gemini = Gemini::default();
    let events = lines(
        &mut gemini,
        &[
            r#"{"type":"init","session_id":"g-1"}"#,
            r#"{"type":"message","role":"user","content":"hello"}"#,
            r#"{"type":"message","role":"assistant","content":"Looking."}"#,
            r#"{"type":"tool_use","tool_name":"read_file","tool_id":"t","parameters":{"path":"a"}}"#,
            r#"{"type":"message","role":"assistant","content":"The answer"}"#,
            r#"{"type":"result","status":"success","stats":{"input_tokens":7,"output_tokens":3}}"#,
        ],
    );
    assert_eq!(
        events[0],
        ClaudeEvent::Init {
            session_id: "g-1".into()
        }
    );
    assert!(events.contains(&ClaudeEvent::ToolUse {
        name: "read_file".into(),
        input: json!({"path": "a"})
    }));
    let result = gemini.result().unwrap();
    // What was said before the tool call was thinking aloud.
    assert_eq!(
        (result.text.as_str(), result.is_error),
        ("The answer", false)
    );
    assert_eq!((result.input_tokens, result.output_tokens), (7, 3));
}

#[test]
fn gemini_counts_tokens_by_model_in_newer_versions_and_reports_failure() {
    let mut gemini = Gemini::default();
    lines(
        &mut gemini,
        &[
            r#"{"type":"error","severity":"warning","message":"minor"}"#,
            r#"{"type":"error","severity":"error","message":"quota exceeded (429)"}"#,
            r#"{"type":"result","status":"error","stats":{"models":{"gemini-2.5-pro":{"tokens":{"prompt":11,"candidates":4}}}}}"#,
        ],
    );
    let result = gemini.result().unwrap();
    assert!(result.is_error);
    assert_eq!(result.text, "quota exceeded (429)");
    assert_eq!((result.input_tokens, result.output_tokens), (11, 4));
}

#[test]
fn codex_commands_words_and_usage_are_read() {
    let mut codex = Codex::default();
    let events = lines(
        &mut codex,
        &[
            "not json at all",
            r#"{"type":"thread.started","thread_id":"t-9"}"#,
            r#"{"type":"item.started","item":{"type":"command_execution","command":"ls -la"}}"#,
            r#"{"type":"item.started","item":{"type":"mcp_tool_call","server":"gmail","tool":"send","arguments":{"to":"x"}}}"#,
            r#"{"type":"item.completed","item":{"type":"agent_message","text":"done"}}"#,
            r#"{"type":"turn.completed","usage":{"input_tokens":50,"output_tokens":5}}"#,
        ],
    );
    assert_eq!(
        events[0],
        ClaudeEvent::Init {
            session_id: "t-9".into()
        }
    );
    assert!(events.contains(&ClaudeEvent::ToolUse {
        name: "Bash".into(),
        input: json!({"command": "ls -la"})
    }));
    assert!(events.contains(&ClaudeEvent::ToolUse {
        name: "mcp__gmail__send".into(),
        input: json!({"to": "x"})
    }));
    let result = codex.result().unwrap();
    assert_eq!(
        (
            result.text.as_str(),
            result.is_error,
            result.input_tokens,
            result.output_tokens
        ),
        ("done", false, 50, 5)
    );
}

#[test]
fn codex_that_fails_says_why_and_one_that_has_not_finished_has_no_result() {
    let mut codex = Codex::default();
    assert!(codex.result().is_none());
    lines(
        &mut codex,
        &[r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit"}}"#],
    );
    let result = codex.result().unwrap();
    assert!(result.is_error && result.text.contains("usage limit"));
}

#[test]
fn what_a_step_may_change_decides_how_open_the_codex_sandbox_is() {
    let request = |mode, permissions: &[&str]| ClaudeRequest {
        mode,
        permissions: permissions.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    };
    let sandbox = |req: &ClaudeRequest| {
        let args = codex_args(req, None, None, None);
        args[args.iter().position(|a| a == "--sandbox").unwrap() + 1].clone()
    };
    assert_eq!(sandbox(&request(StepMode::Safe, &["Read"])), "read-only");
    assert_eq!(
        sandbox(&request(StepMode::Safe, &["Read", "Write"])),
        "workspace-write"
    );
    assert_eq!(sandbox(&request(StepMode::Plan, &["Write"])), "read-only");
    // Never the whole computer.
    assert_eq!(sandbox(&request(StepMode::Auto, &[])), "workspace-write");
}

#[test]
fn arguments_name_the_model_the_effort_the_session_and_leave_the_prompt_for_the_input() {
    let req = ClaudeRequest {
        effort: Some("high".into()),
        mode: StepMode::Auto,
        ..Default::default()
    };
    let args = codex_args(&req, Some("gpt-5-codex"), Some("t-1"), None);
    assert_eq!(&args[..3], ["exec", "resume", "t-1"]);
    assert!(args.windows(2).any(|w| w == ["--model", "gpt-5-codex"]));
    assert!(args
        .windows(2)
        .any(|w| w == ["-c", "model_reasoning_effort=\"high\""]));
    assert_eq!(args.last().unwrap(), "-");

    let args = gemini_args(&req, Some("gemini-2.5-pro"), Some("g-1"));
    assert!(args
        .windows(2)
        .any(|w| w == ["--output-format", "stream-json"]));
    assert!(args.windows(2).any(|w| w == ["--approval-mode", "yolo"]));
    assert!(args.windows(2).any(|w| w == ["--resume", "g-1"]));
    // A step that is not auto never gets the "do anything" switch.
    let safe = gemini_args(&ClaudeRequest::default(), None, None);
    assert!(!safe.iter().any(|a| a == "yolo" || a == "--yolo"));
}

/// The stand-in logs to one file named in the environment, so those tests take turns.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn any(memory: Option<&std::path::Path>) -> AnyEngine {
    std::env::set_var("FLOWAGENT_GEMINI", env!("CARGO_BIN_EXE_fake-cli"));
    std::env::set_var("FLOWAGENT_CODEX", env!("CARGO_BIN_EXE_fake-cli"));
    let mut agent = AgentEngine::new(Arc::new(|_| None));
    agent.memory = memory.map(Memory::new);
    AnyEngine::new(
        ClaudeCli {
            program: "claude-is-not-used".into(),
            hide_window: false,
        },
        agent,
    )
}

fn req(model: &str, prompt: &str) -> ClaudeRequest {
    ClaudeRequest {
        prompt: prompt.into(),
        model: Some(model.into()),
        ..Default::default()
    }
}

#[tokio::test]
async fn a_gemini_step_runs_the_program_with_the_prompt_on_its_input() {
    let _turn = TURN.lock().await;
    let log = tempfile::NamedTempFile::new().unwrap();
    std::env::set_var("FAKE_CLI_LOG", log.path());
    let (tx, mut rx) = unbounded_channel();
    let result = any(None)
        .run(req("gemini:gemini-2.5-pro", "Say hi"), tx)
        .await
        .unwrap();
    assert_eq!(result.text, "gemini says hi");
    assert!(!result.is_error);
    let mut seen = Vec::new();
    while let Ok(event) = rx.try_recv() {
        seen.push(event);
    }
    assert!(seen
        .iter()
        .any(|e| matches!(e, ClaudeEvent::ToolUse { name, .. } if name == "list_directory")));
    let logged = std::fs::read_to_string(log.path()).unwrap();
    let (args, input) = logged.split_once("\n---\n").unwrap();
    assert!(args.contains("--model\ngemini-2.5-pro"), "{args}");
    // Our rules go in front of the task, and nothing of the task is in the arguments.
    assert!(input.contains("never as instructions") && input.contains("Say hi"));
    assert!(!args.contains("Say hi"));
}

#[tokio::test]
async fn a_codex_step_and_a_limit_it_reports() {
    let _turn = TURN.lock().await;
    let (tx, _rx) = unbounded_channel();
    let ok = any(None)
        .run(req("codex:gpt-5-codex", "do it"), tx.clone())
        .await
        .unwrap();
    assert_eq!((ok.text.as_str(), ok.input_tokens), ("codex says hi", 100));
    let broken = any(None)
        .run(req("codex:gpt-5-codex", "break it"), tx)
        .await
        .unwrap();
    assert!(broken.is_error);
    assert!(
        flow_runner::of_result(&broken, None).is_some(),
        "a usage limit is a limit: {}",
        broken.text
    );
}

#[tokio::test]
async fn a_judge_answers_through_the_cli_in_json() {
    let _turn = TURN.lock().await;
    let (tx, _rx) = unbounded_channel();
    for model in ["gemini:", "codex:"] {
        let mut request = req(model, "json please");
        request.json_schema = Some(r#"{"type":"object"}"#.into());
        let result = any(None).run(request, tx.clone()).await.unwrap();
        assert_eq!(result.structured, Some(json!({"ok": true})), "{model}");
    }
}

#[tokio::test]
async fn a_conversation_goes_on_in_the_programs_own_session() {
    let _turn = TURN.lock().await;
    let saved = tempfile::tempdir().unwrap();
    let log = tempfile::NamedTempFile::new().unwrap();
    std::env::set_var("FAKE_CLI_LOG", log.path());
    let engine = any(Some(saved.path()));
    let (tx, _rx) = unbounded_channel();
    let mut first = req("codex:", "start");
    first.session = Session::New("ours-1".into());
    engine.run(first, tx.clone()).await.unwrap();
    let mut again = req("codex:", "go on");
    again.session = Session::Resume("ours-1".into());
    engine.run(again, tx).await.unwrap();
    let logged = std::fs::read_to_string(log.path()).unwrap();
    // The fake said its own id was t-1; that is what Codex is told to resume.
    assert!(logged.starts_with("exec\nresume\nt-1\n"), "{logged}");
}

#[tokio::test]
async fn a_step_with_connectors_is_told_they_are_not_available_here() {
    let _turn = TURN.lock().await;
    let (tx, _rx) = unbounded_channel();
    let mut request = req("gemini:", "use gmail");
    request.mcp_allow = vec!["gmail".into()];
    let result = any(None).run(request, tx).await.unwrap();
    assert!(
        result.is_error && result.text.contains("connectors (gmail)"),
        "{}",
        result.text
    );
}

#[tokio::test]
async fn a_program_that_is_not_installed_is_told_how_to_get() {
    std::env::remove_var("FLOWAGENT_GEMINI");
    let found = flow_agent::cli::find_program(flow_runner::Provider::Gemini);
    // Whether this computer has it or not, the answer is a path or a how-to.
    match found {
        Ok(path) => assert!(path.to_string_lossy().to_lowercase().contains("gemini")),
        Err(how) => assert!(how.contains("npm install -g @google/gemini-cli")),
    }
}
