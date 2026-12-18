//! Talking to a server that speaks the OpenAI chat way: Ollama, LM Studio,
//! llama.cpp, OpenRouter, OpenAI, DeepSeek, Groq, Mistral and more. The answer
//! streams in, so the person sees words as they come and a stop is quick.

use std::io::BufRead;
use std::time::Duration;

use serde_json::{json, Value};

/// A tool the model asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    /// The model's own text. It may not be valid JSON.
    pub arguments: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    pub prompt: u64,
    pub completion: u64,
}

/// One answer from the model.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    pub text: String,
    pub calls: Vec<Call>,
    pub finish: Option<String>,
    /// `None` when the server did not say.
    pub usage: Option<Usage>,
}

#[derive(Debug, thiserror::Error)]
pub enum WireError {
    #[error("could not reach the server: {0}")]
    Reach(String),
    /// The server answered with a status that is not a success.
    #[error("the server answered {code}: {body}")]
    Status {
        code: u16,
        body: String,
        /// Seconds, from `Retry-After`.
        retry_after: Option<u64>,
    },
    #[error("the server reported an error: {0}")]
    Api(String),
    #[error("the answer could not be read: {0}")]
    Read(String),
    /// The caller stopped the stream.
    #[error("stopped")]
    Stopped,
}

/// What an error object holds, in words. A server that stands in front of other
/// providers, such as OpenRouter, keeps what the one behind it said in
/// `metadata.raw`; that is where the real reason is.
fn api_error(error: &Value) -> String {
    let message = error["message"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| error.to_string());
    let raw = match &error["metadata"]["raw"] {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let raw: String = raw.chars().take(300).collect();
    if raw.is_empty() || message.contains(&raw) {
        message
    } else {
        format!("{message} ({raw})")
    }
}

/// Reads a server-sent stream of chat chunks. `on_text` gets each piece of
/// words and says whether to go on.
pub fn read_stream(
    reader: impl BufRead,
    mut on_text: impl FnMut(&str) -> bool,
) -> Result<Turn, WireError> {
    let mut turn = Turn::default();
    // Whether anything that could be read arrived at all.
    let mut heard = false;
    for line in reader.lines() {
        let line = line.map_err(|e| WireError::Read(e.to_string()))?;
        let Some(data) = line.strip_prefix("data:") else {
            // A server that fails may send its error as plain JSON, not as a stream.
            if line.trim_start().starts_with('{') {
                if let Ok(chunk) = serde_json::from_str::<Value>(line.trim()) {
                    if !chunk["error"].is_null() {
                        return Err(WireError::Api(api_error(&chunk["error"])));
                    }
                }
            }
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" {
            break;
        }
        let Ok(chunk) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        heard = true;
        if !chunk["error"].is_null() {
            return Err(WireError::Api(api_error(&chunk["error"])));
        }
        if let Some(usage) = chunk["usage"].as_object() {
            let number = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
            turn.usage = Some(Usage {
                prompt: number("prompt_tokens"),
                completion: number("completion_tokens"),
            });
        }
        let Some(choice) = chunk["choices"].get(0) else {
            continue;
        };
        if let Some(finish) = choice["finish_reason"].as_str() {
            turn.finish = Some(finish.to_string());
        }
        let delta = &choice["delta"];
        if let Some(words) = delta["content"].as_str().filter(|words| !words.is_empty()) {
            turn.text.push_str(words);
            if !on_text(words) {
                return Err(WireError::Stopped);
            }
        }
        for piece in delta["tool_calls"].as_array().into_iter().flatten() {
            add_piece(&mut turn.calls, piece);
        }
    }
    if !heard {
        return Err(WireError::Read(
            "the server sent no answer. The model may be busy or switched off".into(),
        ));
    }
    Ok(turn)
}

/// Joins what arrives in pieces into whole calls. Servers differ: most number
/// the calls, some leave the number out, and some give every call the number 0.
fn add_piece(calls: &mut Vec<Call>, piece: &Value) {
    let id = piece["id"].as_str().filter(|id| !id.is_empty());
    let numbered = piece["index"].as_u64().map(|at| at as usize);
    let at = match (numbered, id) {
        (Some(at), Some(id))
            if calls
                .get(at)
                .is_some_and(|call| call.id != id && !call.id.is_empty()) =>
        {
            calls.len()
        }
        (Some(at), _) => at,
        (None, Some(_)) => calls.len(),
        (None, None) => calls.len().saturating_sub(1),
    };
    while calls.len() <= at {
        calls.push(Call {
            id: String::new(),
            name: String::new(),
            arguments: String::new(),
        });
    }
    let call = &mut calls[at];
    if let Some(id) = id {
        call.id = id.to_string();
    }
    let function = &piece["function"];
    if let Some(name) = function["name"].as_str() {
        call.name.push_str(name);
    }
    match &function["arguments"] {
        Value::String(text) => call.arguments.push_str(text),
        Value::Null => {}
        other => call.arguments.push_str(&other.to_string()),
    }
}

/// Where to ask, and what to ask for.
pub struct Ask<'a> {
    /// Up to and including `/v1`.
    pub address: &'a str,
    pub key: Option<&'a str>,
    pub model: &'a str,
    pub messages: &'a [Value],
    pub tools: &'a [Value],
}

/// The body of a request for the next answer.
pub fn request_body(ask: &Ask<'_>) -> Value {
    let mut body = json!({
        "model": ask.model,
        "messages": ask.messages,
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    if !ask.tools.is_empty() {
        body["tools"] = Value::Array(ask.tools.to_vec());
    }
    body
}

/// Sends the request and reads the answer as it arrives.
pub fn chat(ask: &Ask<'_>, on_text: impl FnMut(&str) -> bool) -> Result<Turn, WireError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        // A model that has to be loaded first can take minutes to start.
        .timeout_recv_response(Some(Duration::from_secs(15 * 60)))
        .user_agent("flowagent")
        .build()
        .into();
    let url = format!("{}/chat/completions", ask.address.trim_end_matches('/'));
    let mut request = agent.post(&url).header("Content-Type", "application/json");
    if let Some(key) = ask.key {
        request = request.header("Authorization", format!("Bearer {key}"));
    }
    let body = request_body(ask).to_string();
    let mut response = request
        .send(body.as_str())
        .map_err(|e| WireError::Reach(e.to_string()))?;
    let code = response.status().as_u16();
    if !(200..300).contains(&code) {
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse().ok());
        let body = response
            .body_mut()
            .read_to_string()
            .unwrap_or_default()
            .chars()
            .take(600)
            .collect();
        return Err(WireError::Status {
            code,
            body,
            retry_after,
        });
    }
    let reader = std::io::BufReader::new(response.into_body().into_reader());
    read_stream(reader, on_text)
}
