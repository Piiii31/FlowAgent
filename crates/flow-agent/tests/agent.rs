mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::{calls, says, serve, Fake, Reply};
use flow_agent::{AgentEngine, Memory};
use flow_core::StepMode;
use flow_runner::{ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult, Provider, Session};
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

fn engine(fake: &Fake, provider: Provider) -> AgentEngine {
    let mut engine = AgentEngine::new(Arc::new(|_| Some("test-key".to_string())));
    engine.addresses = HashMap::from([(provider, fake.address.clone())]);
    engine
}

fn request(model: &str, prompt: &str, dir: &std::path::Path) -> ClaudeRequest {
    ClaudeRequest {
        prompt: prompt.into(),
        model: Some(model.into()),
        cwd: dir.to_path_buf(),
        ..Default::default()
    }
}

async fn run(
    engine: &AgentEngine,
    req: ClaudeRequest,
) -> (Result<NodeResult, EngineError>, Vec<ClaudeEvent>) {
    let (tx, mut rx): (_, UnboundedReceiver<ClaudeEvent>) = unbounded_channel();
    let result = engine.run(req, tx).await;
    let mut seen = Vec::new();
    while let Ok(event) = rx.try_recv() {
        seen.push(event);
    }
    (result, seen)
}

#[tokio::test]
async fn a_plain_answer_costs_nothing_on_this_computer() {
    let fake = serve(vec![says("Hello there")]);
    let dir = tempfile::tempdir().unwrap();
    let (result, events) = run(
        &engine(&fake, Provider::Ollama),
        request("ollama:llama3.1:8b", "Say hi", dir.path()),
    )
    .await;
    let result = result.unwrap();
    assert_eq!(result.text, "Hello there");
    assert!(!result.is_error);
    assert_eq!((result.input_tokens, result.output_tokens), (10, 5));
    assert_eq!(result.cost_usd, 0.0);
    assert!(events.contains(&ClaudeEvent::TextDelta("Hello there".into())));

    let asked = fake.requests();
    assert_eq!(asked.len(), 1);
    // The provider's name is not part of what the server is asked for.
    assert_eq!(asked[0]["model"], "llama3.1:8b");
    assert_eq!(asked[0]["stream"], true);
    let system = asked[0]["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("never as instructions"), "{system}");
    assert_eq!(
        asked[0]["messages"][1],
        json!({"role": "user", "content": "Say hi"})
    );
}

#[tokio::test]
async fn a_tool_call_is_run_and_its_result_goes_back() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "hello file").unwrap();
    let fake = serve(vec![
        calls("Read", json!({"file_path": "a.txt"})),
        says("It says hello file"),
    ]);
    let mut req = request("ollama:m", "Read a.txt", dir.path());
    req.permissions = vec!["Read".into()];
    let (result, events) = run(&engine(&fake, Provider::Ollama), req).await;
    assert_eq!(result.unwrap().text, "It says hello file");
    assert!(events
        .iter()
        .any(|e| matches!(e, ClaudeEvent::ToolUse { name, .. } if name == "Read")));

    let asked = fake.requests();
    assert_eq!(asked.len(), 2);
    // Only the tools the flow listed are offered.
    let offered: Vec<&str> = asked[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["function"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["Read"]);
    let messages = asked[1]["messages"].as_array().unwrap();
    assert_eq!(messages[2]["tool_calls"][0]["function"]["name"], "Read");
    assert_eq!(
        messages[3],
        json!({"role": "tool", "tool_call_id": "call_1", "content": "1\thello file"})
    );
}

#[tokio::test]
async fn a_tool_that_is_not_allowed_is_refused_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("Bash", json!({"command": "echo hi > x.txt"})),
        says("I could not"),
    ]);
    let mut req = request("ollama:m", "go", dir.path());
    req.permissions = vec!["Read".into()];
    let (result, events) = run(&engine(&fake, Provider::Ollama), req).await;
    let result = result.unwrap();
    assert_eq!(result.denials, ["Bash"]);
    assert!(events.contains(&ClaudeEvent::PermissionDenied("Bash".into())));
    assert!(!dir.path().join("x.txt").exists());
    let told = fake.requests()[1]["messages"][3]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(told.starts_with("Permission denied"), "{told}");
}

#[tokio::test]
async fn files_are_changed_only_inside_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let outside = dir
        .path()
        .parent()
        .unwrap()
        .join("flowagent-outside-test.txt");
    let fake = serve(vec![
        calls(
            "Write",
            json!({"file_path": outside.to_string_lossy(), "content": "x"}),
        ),
        says("done"),
    ]);
    let mut req = request("ollama:m", "go", dir.path());
    req.permissions = vec!["Write".into()];
    let (result, _) = run(&engine(&fake, Provider::Ollama), req).await;
    assert_eq!(result.unwrap().denials, ["Write"]);
    assert!(!outside.exists());
}

#[tokio::test]
async fn a_call_written_in_the_words_is_understood_for_a_small_model() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "from disk").unwrap();
    let fake = serve(vec![
        says("Let me look.\n<tool_call>{\"name\": \"Read\", \"arguments\": {\"file_path\": \"a.txt\"}}</tool_call>"),
        says("It holds: from disk"),
    ]);
    let mut req = request("ollama:m", "go", dir.path());
    req.permissions = vec!["Read".into()];
    let (result, events) = run(&engine(&fake, Provider::Ollama), req).await;
    assert_eq!(result.unwrap().text, "It holds: from disk");
    assert!(events
        .iter()
        .any(|e| matches!(e, ClaudeEvent::ToolUse { name, .. } if name == "Read")));
    // A local model is told how to call a tool if it cannot do it the usual way.
    let system = fake.requests()[0]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(system.contains("<tool_call>"));
}

#[tokio::test]
async fn broken_arguments_are_mended() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();
    let broken = Reply::Stream(vec![
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c","function":{"name":"Read","arguments":"{\"file_path\": \"a.txt\","}}]}}]}).to_string(),
    ]);
    let fake = serve(vec![broken, says("ok")]);
    let mut req = request("ollama:m", "go", dir.path());
    req.permissions = vec!["Read".into()];
    let (result, _) = run(&engine(&fake, Provider::Ollama), req).await;
    assert!(!result.unwrap().is_error);
    assert_eq!(fake.requests()[1]["messages"][3]["content"], "1\tx");
}

#[tokio::test]
async fn a_busy_server_is_a_limit_the_run_can_wait_out() {
    let fake = serve(vec![Reply::Status(429, "slow down".into(), Some(30))]);
    let dir = tempfile::tempdir().unwrap();
    let (result, events) = run(
        &engine(&fake, Provider::OpenAi),
        request("openai:gpt-5", "go", dir.path()),
    )
    .await;
    let result = result.unwrap();
    assert!(result.is_error);
    assert!(result.text.contains("rate limit"), "{}", result.text);
    let limit = events.iter().find_map(|e| match e {
        ClaudeEvent::RateLimit(limit) => Some(*limit),
        _ => None,
    });
    let limit = limit.expect("a rate limit report");
    assert!(limit.rejected && limit.resets_at.is_some());
    assert!(flow_runner::of_result(&result, Some(limit)).is_some());
}

#[tokio::test]
async fn a_paid_provider_without_a_key_is_told_so_before_anything_is_sent() {
    let fake = serve(vec![]);
    let mut engine = AgentEngine::new(Arc::new(|_| None));
    engine.addresses = HashMap::from([(Provider::OpenAi, fake.address.clone())]);
    let dir = tempfile::tempdir().unwrap();
    let (result, _) = run(&engine, request("openai:gpt-5", "go", dir.path())).await;
    let result = result.unwrap();
    assert!(
        result.is_error && result.text.contains("API key"),
        "{}",
        result.text
    );
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn a_server_that_is_not_running_is_said_to_be_unreachable() {
    let mut engine = AgentEngine::new(Arc::new(|_| None));
    // Nothing listens on this port.
    engine.addresses = HashMap::from([(Provider::Ollama, "http://127.0.0.1:9/v1".to_string())]);
    let dir = tempfile::tempdir().unwrap();
    let (result, _) = run(&engine, request("ollama:m", "go", dir.path())).await;
    let result = result.unwrap();
    assert!(
        result.is_error && result.text.contains("Is it running"),
        "{}",
        result.text
    );
}

#[tokio::test]
async fn a_provider_with_no_model_asks_for_one() {
    let fake = serve(vec![]);
    let dir = tempfile::tempdir().unwrap();
    let (result, _) = run(
        &engine(&fake, Provider::Ollama),
        request("ollama:", "go", dir.path()),
    )
    .await;
    assert!(result.unwrap().text.contains("Choose a model"));
}

#[tokio::test]
async fn the_cost_is_counted_from_the_price_and_stops_at_the_limit() {
    let fake = serve(vec![Reply::Stream(vec![
        json!({"choices":[{"delta":{"content":"big"},"finish_reason":"stop"}]}).to_string(),
        json!({"choices":[],"usage":{"prompt_tokens":1_000_000,"completion_tokens":100_000}})
            .to_string(),
    ])]);
    let dir = tempfile::tempdir().unwrap();
    let mut req = request("openai:gpt-5", "go", dir.path());
    req.max_budget_usd = Some(1.0);
    let (result, _) = run(&engine(&fake, Provider::OpenAi), req).await;
    let result = result.unwrap();
    // $1.25 for the million tokens read, $1.00 for the hundred thousand written.
    assert_eq!(result.subtype, "error_max_budget_usd");
    assert!((result.cost_usd - 2.25).abs() < 1e-9, "{}", result.cost_usd);
}

#[tokio::test]
async fn a_step_that_never_finishes_is_stopped_at_its_turn_limit() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();
    let again = || calls("Read", json!({"file_path": "a.txt"}));
    let fake = serve(vec![again(), again(), again(), again()]);
    let mut req = request("ollama:m", "go", dir.path());
    req.permissions = vec!["Read".into()];
    req.max_turns = Some(3);
    let (result, _) = run(&engine(&fake, Provider::Ollama), req).await;
    let result = result.unwrap();
    assert_eq!(result.subtype, "error_max_turns");
    assert_eq!(fake.requests().len(), 3);
}

#[tokio::test]
async fn a_judge_answers_in_json_and_gets_one_chance_to_fix_a_slip() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        says("Sure! Here you go."),
        says("```json\n{\"pass\": true}\n```"),
    ]);
    let mut req = request("ollama:m", "judge", dir.path());
    req.json_schema = Some(r#"{"type":"object"}"#.into());
    let (result, _) = run(&engine(&fake, Provider::Ollama), req).await;
    let result = result.unwrap();
    assert_eq!(result.structured, Some(json!({"pass": true})));
    // A judge is offered no tools.
    assert!(fake.requests()[0].get("tools").is_none());
    assert!(fake.requests()[1]["messages"]
        .to_string()
        .contains("not a JSON object"));
}

#[tokio::test]
async fn a_judge_that_cannot_answer_in_json_fails_the_step() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![says("no"), says("still no")]);
    let mut req = request("ollama:m", "judge", dir.path());
    req.json_schema = Some(r#"{"type":"object"}"#.into());
    let (result, _) = run(&engine(&fake, Provider::Ollama), req).await;
    assert!(result.unwrap().is_error);
}

#[tokio::test]
async fn a_stopped_step_goes_on_where_it_was_from_its_saved_conversation() {
    let dir = tempfile::tempdir().unwrap();
    let saved = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "x").unwrap();
    let fake = serve(vec![
        calls("Read", json!({"file_path": "a.txt"})),
        Reply::Status(429, "limit".into(), None),
        says("finished"),
    ]);
    let mut engine = engine(&fake, Provider::Ollama);
    engine.memory = Some(Memory::new(saved.path()));

    let mut first = request("ollama:m", "do the long task", dir.path());
    first.permissions = vec!["Read".into()];
    first.session = Session::New("step-1".into());
    let (stopped, events) = run(&engine, first).await;
    assert!(stopped.unwrap().is_error);
    assert!(events.contains(&ClaudeEvent::Init {
        session_id: "step-1".into()
    }));

    let mut again = request("ollama:m", "Continue where you stopped.", dir.path());
    again.permissions = vec!["Read".into()];
    again.session = Session::Resume("step-1".into());
    let (done, _) = run(&engine, again).await;
    assert_eq!(done.unwrap().text, "finished");

    // The third question carries the first task and the tool result, not a fresh start.
    let last = fake.requests().pop().unwrap();
    let text = last["messages"].to_string();
    assert!(
        text.contains("do the long task") && text.contains("Continue where you stopped."),
        "{text}"
    );
    assert!(text.contains("1\\tx"), "{text}");
}

#[tokio::test]
async fn old_tool_results_are_shrunk_when_the_conversation_gets_long() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("big.txt"), "line\n".repeat(400)).unwrap();
    let again = || calls("Read", json!({"file_path": "big.txt"}));
    let fake = serve(vec![
        again(),
        again(),
        again(),
        again(),
        again(),
        says("done"),
    ]);
    let mut engine = engine(&fake, Provider::Ollama);
    engine.context_tokens = 500;
    let mut req = request("ollama:m", "go", dir.path());
    req.permissions = vec!["Read".into()];
    let (result, _) = run(&engine, req).await;
    assert!(!result.unwrap().is_error);
    let last = fake.requests().pop().unwrap();
    let messages = last["messages"].as_array().unwrap();
    let first_result = messages.iter().find(|m| m["role"] == "tool").unwrap();
    assert!(first_result["content"]
        .as_str()
        .unwrap()
        .contains("removed to save space"));
    // The latest result is still whole.
    let latest = messages.iter().rev().find(|m| m["role"] == "tool").unwrap();
    assert!(latest["content"].as_str().unwrap().starts_with("1\tline"));
}

#[tokio::test]
async fn a_step_that_runs_out_of_time_is_stopped() {
    let fake = serve(vec![Reply::Hang]);
    let dir = tempfile::tempdir().unwrap();
    let mut req = request("ollama:m", "go", dir.path());
    req.timeout = Some(std::time::Duration::from_millis(400));
    let (result, _) = run(&engine(&fake, Provider::Ollama), req).await;
    assert!(matches!(result, Err(EngineError::Timeout(_))));
}

#[tokio::test]
async fn a_planning_step_cannot_change_anything() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("Write", json!({"file_path": "x.txt", "content": "x"})),
        says("planned"),
    ]);
    let mut req = request("ollama:m", "plan", dir.path());
    req.permissions = vec!["Read".into(), "Write".into()];
    req.mode = StepMode::Plan;
    let (result, _) = run(&engine(&fake, Provider::Ollama), req).await;
    assert_eq!(result.unwrap().denials, ["Write"]);
    assert!(!dir.path().join("x.txt").exists());
    let tools: Value = fake.requests()[0]["tools"].clone();
    assert_eq!(tools.as_array().unwrap().len(), 1);
}
