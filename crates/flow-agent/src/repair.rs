//! Small models often get tool calls a little wrong: arguments with a missing
//! bracket, a trailing comma, or a call written in the answer's own words
//! instead of through the tool interface. This reads what was meant.

use serde_json::Value;

/// The JSON a model meant, when it is close enough to read.
pub fn repair_json(text: &str) -> Option<Value> {
    let text = text.trim();
    if text.is_empty() {
        return Some(Value::Object(Default::default()));
    }
    let text = strip_fence(text);
    if let Ok(value) = serde_json::from_str(text) {
        return Some(value);
    }
    let start = text.find(['{', '['])?;
    let fixed = close(&without_trailing_commas(&text[start..]));
    serde_json::from_str(&fixed).ok()
}

fn strip_fence(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("```") else {
        return text;
    };
    let rest = rest.split_once('\n').map_or(rest, |(_, body)| body);
    rest.rsplit_once("```")
        .map_or(rest, |(body, _)| body)
        .trim()
}

/// Removes a comma that comes right before a closing bracket, outside strings.
fn without_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let (mut in_string, mut escaped) = (false, false);
    for (at, &c) in chars.iter().enumerate() {
        if in_string {
            out.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        if c == '"' {
            in_string = true;
        }
        if c == ',' {
            let next = chars[at + 1..].iter().find(|c| !c.is_whitespace());
            if matches!(next, Some('}') | Some(']') | None) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Ends an unfinished string and closes the brackets that are still open. Text
/// after the first complete value is dropped.
fn close(text: &str) -> String {
    let mut stack = Vec::new();
    let (mut in_string, mut escaped) = (false, false);
    let mut end = text.len();
    for (at, c) in text.char_indices() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => stack.push('}'),
            '[' => stack.push(']'),
            '}' | ']' => {
                stack.pop();
                if stack.is_empty() {
                    end = at + c.len_utf8();
                    break;
                }
            }
            _ => {}
        }
    }
    let mut fixed = text[..end].to_string();
    if in_string {
        fixed.push('"');
    }
    while let Some(closer) = stack.pop() {
        fixed.push(closer);
    }
    fixed
}

/// A call a model wrote in its answer instead of making it.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub name: String,
    pub arguments: Value,
}

/// Finds calls written out as `<tool_call>{...}</tool_call>`, which Hermes-style
/// models do, or as `[TOOL_CALLS][{...}]`, which Mistral's do. Only tools in
/// `known` count. The second part is the answer without those calls.
pub fn written_calls(text: &str, known: &[&str]) -> (Vec<Written>, String) {
    let mut calls = Vec::new();
    let mut rest = String::new();
    let mut left = text;
    while let Some(start) = left.find("<tool_call>") {
        rest.push_str(&left[..start]);
        let body = &left[start + "<tool_call>".len()..];
        let (inside, after) = match body.find("</tool_call>") {
            Some(end) => (&body[..end], &body[end + "</tool_call>".len()..]),
            None => (body, ""),
        };
        calls.extend(call_from(inside, known));
        left = after;
    }
    rest.push_str(left);
    if let Some(at) = rest.find("[TOOL_CALLS]") {
        let list = rest[at + "[TOOL_CALLS]".len()..].to_string();
        if let Some(Value::Array(items)) = repair_json(&list) {
            for item in items {
                calls.extend(call_of(&item, known));
            }
            rest.truncate(at);
        }
    }
    (calls, rest.trim().to_string())
}

fn call_from(text: &str, known: &[&str]) -> Option<Written> {
    call_of(&repair_json(text)?, known)
}

fn call_of(value: &Value, known: &[&str]) -> Option<Written> {
    let name = value["name"].as_str()?;
    if !known.contains(&name) {
        return None;
    }
    let arguments = match (&value["arguments"], &value["parameters"]) {
        (Value::String(text), _) => repair_json(text)?,
        (Value::Null, Value::Null) => Value::Object(Default::default()),
        (Value::Null, other) | (other, _) => other.clone(),
    };
    Some(Written {
        name: name.into(),
        arguments,
    })
}
