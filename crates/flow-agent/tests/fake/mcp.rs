//! A stand-in connector: speaks the protocol over its pipes, with two tools.

use std::io::{BufRead, Write};

use serde_json::{json, Value};

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(said) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = said.get("id").cloned() else {
            continue;
        };
        let result = match said["method"].as_str().unwrap_or_default() {
            "initialize" => json!({
                "protocolVersion": "2025-06-18",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "fake-mcp", "version": "1" },
            }),
            "tools/list" => json!({ "tools": [
                { "name": "echo", "description": "Says it back", "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } } } },
                { "name": "fail", "description": "Always fails", "inputSchema": { "type": "object" } },
            ]}),
            "tools/call" => {
                let args = &said["params"]["arguments"];
                match said["params"]["name"].as_str() {
                    Some("echo") => {
                        json!({ "content": [{ "type": "text", "text": format!("echo: {}", args["text"].as_str().unwrap_or("")) }] })
                    }
                    _ => {
                        json!({ "isError": true, "content": [{ "type": "text", "text": "it failed" }] })
                    }
                }
            }
            _ => json!({}),
        };
        let _ = writeln!(
            out,
            "{}",
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
        );
        let _ = out.flush();
    }
}
