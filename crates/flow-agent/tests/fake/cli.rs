//! A stand-in for Gemini CLI and Codex CLI. `exec` as the first argument means
//! Codex. It writes what it was given to the file named by FAKE_CLI_LOG, and
//! answers with the lines those programs print.

use std::io::{Read, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut prompt = String::new();
    let _ = std::io::stdin().read_to_string(&mut prompt);
    if let Ok(path) = std::env::var("FAKE_CLI_LOG") {
        let _ = std::fs::write(path, format!("{}\n---\n{prompt}", args.join("\n")));
    }
    let codex = args.first().is_some_and(|a| a == "exec");
    let lines: Vec<&str> = if prompt.contains("break it") {
        if codex {
            vec![
                r#"{"type":"thread.started","thread_id":"t-1"}"#,
                r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit. Try again later."}}"#,
            ]
        } else {
            vec![
                r#"{"type":"init","session_id":"g-1","model":"gemini-2.5-pro"}"#,
                r#"{"type":"error","severity":"error","message":"429 rate limit: quota exceeded"}"#,
                r#"{"type":"result","status":"error","error":{"message":"quota"}}"#,
            ]
        }
    } else if prompt.contains("json please") {
        if codex {
            vec![
                r#"{"type":"thread.started","thread_id":"t-1"}"#,
                r#"{"type":"item.completed","item":{"id":"i","type":"agent_message","text":"{\"ok\": true}"}}"#,
                r#"{"type":"turn.completed","usage":{"input_tokens":3,"cached_input_tokens":0,"output_tokens":2}}"#,
            ]
        } else {
            vec![
                r#"{"type":"init","session_id":"g-1"}"#,
                r#"{"type":"message","role":"assistant","content":"{\"ok\": true}"}"#,
                r#"{"type":"result","status":"success","stats":{"input_tokens":3,"output_tokens":2}}"#,
            ]
        }
    } else if codex {
        vec![
            "Reading prompt from stdin...",
            r#"{"type":"thread.started","thread_id":"t-1"}"#,
            r#"{"type":"turn.started"}"#,
            r#"{"type":"item.started","item":{"id":"c","type":"command_execution","command":"ls","status":"in_progress"}}"#,
            r#"{"type":"item.completed","item":{"id":"c","type":"command_execution","command":"ls","aggregated_output":"a\n","exit_code":0,"status":"completed"}}"#,
            r#"{"type":"item.completed","item":{"id":"m","type":"agent_message","text":"codex says hi"}}"#,
            r#"{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":40,"output_tokens":20}}"#,
        ]
    } else {
        vec![
            r#"{"type":"init","session_id":"g-1","model":"gemini-2.5-pro"}"#,
            r#"{"type":"message","role":"user","content":"hello"}"#,
            r#"{"type":"message","role":"assistant","content":"Let me look.","delta":true}"#,
            r#"{"type":"tool_use","tool_name":"list_directory","tool_id":"t1","parameters":{"path":"."}}"#,
            r#"{"type":"tool_result","tool_id":"t1","status":"success","output":"a"}"#,
            r#"{"type":"message","role":"assistant","content":"gemini says ","delta":true}"#,
            r#"{"type":"message","role":"assistant","content":"hi","delta":true}"#,
            r#"{"type":"result","status":"success","stats":{"total_tokens":30,"input_tokens":20,"output_tokens":10}}"#,
        ]
    };
    let mut out = std::io::stdout();
    for line in lines {
        let _ = writeln!(out, "{line}");
    }
}
