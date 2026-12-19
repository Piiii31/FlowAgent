//! A server that answers like an OpenAI-style one, with the answers a test
//! scripted, and keeps what it was asked.

#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

pub enum Reply {
    /// Lines of `data:` for the stream, without the `data: ` start.
    Stream(Vec<String>),
    /// Lines as Ollama's own API streams them: one JSON object each.
    Lines(Vec<String>),
    Status(u16, String, Option<u64>),
    /// Never finishes.
    Hang,
}

pub struct Fake {
    pub address: String,
    pub asked: Arc<Mutex<Vec<Value>>>,
}

impl Fake {
    pub fn requests(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }
}

/// Words, then the end, as a stream.
pub fn says(text: &str) -> Reply {
    Reply::Stream(vec![
        json!({"choices":[{"delta":{"content":text}}]}).to_string(),
        json!({"choices":[{"delta":{},"finish_reason":"stop"}]}).to_string(),
        json!({"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":5}}).to_string(),
    ])
}

/// A call to one tool.
pub fn calls(name: &str, arguments: Value) -> Reply {
    Reply::Stream(vec![
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","type":"function","function":{"name":name,"arguments":arguments.to_string()}}]}}]}).to_string(),
        json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}]}).to_string(),
        json!({"choices":[],"usage":{"prompt_tokens":20,"completion_tokens":8}}).to_string(),
    ])
}

fn handle(
    mut stream: TcpStream,
    ollama: bool,
    asked: &Mutex<Vec<Value>>,
    replies: &Mutex<Vec<Reply>>,
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut length = 0;
    let mut first = String::new();
    if reader.read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if line == "\r\n" {
            break;
        }
        if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    // A server that only speaks the common way has no API of Ollama's, and that
    // question is not one of those the test counts.
    if !ollama && path.ends_with("/api/chat") {
        let body = "404 page not found";
        let _ = write!(
            stream,
            "HTTP/1.1 404 Status\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        return;
    }
    let mut request: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if ollama {
        request["path"] = Value::String(path);
    }
    asked.lock().unwrap().push(request);
    let reply = {
        let mut replies = replies.lock().unwrap();
        if replies.is_empty() {
            Reply::Status(500, "nothing was scripted".into(), None)
        } else {
            replies.remove(0)
        }
    };
    match reply {
        Reply::Stream(lines) => {
            let mut text = String::new();
            for line in lines {
                text.push_str(&format!("data: {line}\n\n"));
            }
            text.push_str("data: [DONE]\n\n");
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{text}",
                text.len()
            );
        }
        Reply::Lines(lines) => {
            let text = lines.join("\n") + "\n";
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{text}",
                text.len()
            );
        }
        Reply::Status(code, body, retry) => {
            let retry = retry.map_or(String::new(), |s| format!("Retry-After: {s}\r\n"));
            let _ = write!(
                stream,
                "HTTP/1.1 {code} Status\r\n{retry}Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
        Reply::Hang => std::thread::sleep(Duration::from_secs(3)),
    }
}

/// A server that answers as an OpenAI-style one does.
pub fn serve(replies: Vec<Reply>) -> Fake {
    answer_with(replies, false)
}

/// A server that answers as Ollama does, and keeps the path it was asked at.
pub fn serve_ollama(replies: Vec<Reply>) -> Fake {
    answer_with(replies, true)
}

fn answer_with(replies: Vec<Reply>, ollama: bool) -> Fake {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(replies));
    let seen = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (asked, replies) = (seen.clone(), replies.clone());
            std::thread::spawn(move || handle(stream, ollama, &asked, &replies));
        }
    });
    Fake { address, asked }
}
