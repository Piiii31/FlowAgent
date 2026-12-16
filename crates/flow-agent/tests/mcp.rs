mod common;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use common::{calls, says, serve};
use flow_agent::mcp::{expand, text_of, Pool};
use flow_agent::permit::Rules;
use flow_agent::AgentEngine;
use flow_core::StepMode;
use flow_runner::{ClaudeRequest, Engine, Provider};
use serde_json::{json, Value};
use tokio::sync::mpsc::unbounded_channel;

fn config() -> String {
    json!({"mcpServers": {"fake": {"command": env!("CARGO_BIN_EXE_fake-mcp")}}}).to_string()
}

fn rules(dir: &std::path::Path) -> Rules {
    Rules::new(&[], StepMode::Safe, false, dir, &["fake".into()])
}

#[test]
fn settings_read_the_environment_the_way_claude_code_does() {
    std::env::set_var("FLOWAGENT_TEST_KEY", "abc");
    assert_eq!(expand("Bearer ${FLOWAGENT_TEST_KEY}"), "Bearer abc");
    assert_eq!(expand("${FLOWAGENT_NOT_SET:-fallback}!"), "fallback!");
    assert_eq!(expand("${FLOWAGENT_NOT_SET}x"), "x");
    assert_eq!(expand("no placeholders"), "no placeholders");
    assert_eq!(expand("open ${ never closed"), "open ${ never closed");
}

#[test]
fn a_tool_answer_becomes_text() {
    let said = json!({"content": [{"type": "text", "text": "one"}, {"type": "image", "data": "x"}, {"type": "text", "text": "two"}]});
    assert_eq!(text_of(&said), "one\n[image not shown]\ntwo");
    assert_eq!(
        text_of(&json!({"isError": true, "content": [{"type": "text", "text": "bad"}]})),
        "Error: bad"
    );
    assert_eq!(
        text_of(&json!({"structuredContent": {"a": 1}})),
        r#"{"a":1}"#
    );
}

#[tokio::test]
async fn a_connector_program_is_started_asked_for_its_tools_and_called() {
    let dir = tempfile::tempdir().unwrap();
    let (pool, problems) = Pool::start(Some(&config()), dir.path()).await;
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = pool
        .definitions(&rules(dir.path()))
        .iter()
        .map(|d| d["function"]["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["mcp__fake__echo", "mcp__fake__fail"]);
    assert_eq!(pool.find("mcp__fake__echo"), Some(("fake", "echo")));
    assert_eq!(
        pool.call("fake", "echo", json!({"text": "hi"})).await,
        "echo: hi"
    );
    assert_eq!(
        pool.call("fake", "fail", json!({})).await,
        "Error: it failed"
    );
    assert!(pool
        .call("nobody", "echo", json!({}))
        .await
        .starts_with("Error: there is no connector"));
}

#[tokio::test]
async fn a_connector_that_does_not_start_is_left_out_with_a_reason() {
    let dir = tempfile::tempdir().unwrap();
    let config = json!({"mcpServers": {
        "good": {"command": env!("CARGO_BIN_EXE_fake-mcp")},
        "bad": {"command": "flowagent-no-such-program"},
        "old": {"type": "sse", "url": "https://example.com/sse"},
    }})
    .to_string();
    let (pool, problems) = Pool::start(Some(&config), dir.path()).await;
    assert_eq!(
        pool.definitions(&Rules::new(&[], StepMode::Auto, false, dir.path(), &[]))
            .len(),
        2
    );
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems
        .iter()
        .any(|p| p.contains("bad") && p.contains("could not be started")));
    assert!(problems
        .iter()
        .any(|p| p.contains("old") && p.contains("not supported")));
}

#[tokio::test]
async fn only_the_tools_the_rules_allow_are_offered() {
    let dir = tempfile::tempdir().unwrap();
    let (pool, _) = Pool::start(Some(&config()), dir.path()).await;
    let one = Rules::new(
        &["mcp__fake__echo".into()],
        StepMode::Safe,
        false,
        dir.path(),
        &[],
    );
    assert_eq!(pool.definitions(&one).len(), 1);
    let none = Rules::new(&[], StepMode::Safe, false, dir.path(), &[]);
    assert!(pool.definitions(&none).is_empty());
}

#[tokio::test]
async fn a_step_uses_a_connector_through_the_model() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("mcp__fake__echo", json!({"text": "ping"})),
        says("the connector said echo: ping"),
    ]);
    let mut engine = AgentEngine::new(Arc::new(|_| None));
    engine.addresses = HashMap::from([(Provider::Ollama, fake.address.clone())]);
    let req = ClaudeRequest {
        prompt: "use it".into(),
        model: Some("ollama:m".into()),
        cwd: dir.path().to_path_buf(),
        mcp_config: Some(config()),
        mcp_allow: vec!["fake".into()],
        ..Default::default()
    };
    let (tx, _rx) = unbounded_channel();
    let result = engine.run(req, tx).await.unwrap();
    assert_eq!(result.text, "the connector said echo: ping");
    let asked = fake.requests();
    let offered: Vec<&str> = asked[0]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["function"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["mcp__fake__echo", "mcp__fake__fail"]);
    assert_eq!(asked[1]["messages"][3]["content"], "echo: ping");
}

/// A web connector: answers each message as JSON, remembers the headers it saw.
/// What the web connector was asked: the path and the body of each request.
type Asked = Arc<Mutex<Vec<(String, Value)>>>;

fn web_connector() -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut length, mut headers) = (0, String::new());
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                if line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_lowercase().strip_prefix("content-length:") {
                    length = v.trim().parse().unwrap_or(0)
                }
                headers.push_str(&line.to_lowercase());
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let said: Value = serde_json::from_slice(&body).unwrap();
            log.lock().unwrap().push((headers, said.clone()));
            let Some(id) = said.get("id").cloned() else {
                let _ = write!(
                    stream,
                    "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                continue;
            };
            let result = match said["method"].as_str().unwrap() {
                "tools/list" => {
                    json!({"tools": [{"name": "ping", "description": "p", "inputSchema": {"type": "object"}}]})
                }
                "tools/call" => json!({"content": [{"type": "text", "text": "pong"}]}),
                _ => json!({"protocolVersion": "2025-06-18"}),
            };
            let reply = json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string();
            // The first answer arrives as a stream of events, the rest as plain JSON.
            let streamed = said["method"] == "initialize";
            let (kind, text) = if streamed {
                (
                    "text/event-stream",
                    format!("event: message\ndata: {reply}\n\n"),
                )
            } else {
                ("application/json", reply)
            };
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nMcp-Session-Id: s-1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
        }
    });
    (url, seen)
}

#[tokio::test]
async fn a_web_connector_gets_its_key_and_keeps_its_session() {
    std::env::set_var("FLOWAGENT_MCP_KEY", "secret-1");
    let (url, seen) = web_connector();
    let config = json!({"mcpServers": {"web": {"type": "http", "url": url, "headers": {"Authorization": "Bearer ${FLOWAGENT_MCP_KEY}"}}}}).to_string();
    let dir = tempfile::tempdir().unwrap();
    let (pool, problems) = Pool::start(Some(&config), dir.path()).await;
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(pool.call("web", "ping", json!({})).await, "pong");
    let seen = seen.lock().unwrap();
    assert!(seen
        .iter()
        .all(|(headers, _)| headers.contains("authorization: bearer secret-1")));
    // After the first answer, the session the server named is sent back.
    assert!(seen.last().unwrap().0.contains("mcp-session-id: s-1"));
}

#[tokio::test]
async fn a_web_connector_over_plain_http_to_another_computer_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let config = json!({"mcpServers": {"web": {"type": "http", "url": "http://example.com/mcp"}}})
        .to_string();
    let (pool, problems) = Pool::start(Some(&config), dir.path()).await;
    assert!(pool.is_empty());
    assert!(problems[0].contains("only https"), "{problems:?}");
}
