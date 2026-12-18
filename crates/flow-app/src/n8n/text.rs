//! Small helpers for words that come from an n8n file. Nothing here trusts it:
//! the text is shortened, made safe for a flow file, and never read as a command.

use serde_json::Value;

/// Text from an n8n file as plain words for a flow file. n8n writes an
/// expression as `={{ ... }}`; the double braces would be read as a reference
/// to a step's result, so they become `[[ ]]`. Fences are made harmless so that
/// text cannot close the flow block or open another.
pub fn plain(text: &str) -> String {
    let text = text.strip_prefix('=').unwrap_or(text);
    text.replace('\r', "")
        .replace("{{", "[[")
        .replace("}}", "]]")
        .replace('`', "'")
        .replace("~~~", "~~")
}

/// At most `most` characters, with an ellipsis where it was cut.
pub fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut short: String = text.chars().take(most).collect();
    short.push('…');
    short
}

/// A name as the id of a step: letters, digits and `_`.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        "step".into()
    } else {
        out
    }
}

/// The text or number at `key`, in a node's settings. n8n sometimes wraps a
/// choice as `{ "value": ... }`.
pub fn param_str(params: &Value, key: &str) -> String {
    match dig(params, key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Object(map)) => map
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    }
}

/// A value inside the settings, by a path such as `options.systemMessage`.
pub fn dig<'a>(params: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.')
        .try_fold(params, |value, key| value.get(key))
}

/// Keys that say how to sign in, which say nothing about the job.
fn is_noise(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("authentication") || key == "nodecredentialtype" || key == "genericauthtype"
}

/// The settings of a node as short lines, `- path: value`, at most about
/// `most` characters in all.
pub fn facts(params: &Value, skip: &[&str], most: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut used = 0;
    collect(params, "", skip, &mut out, &mut used, most, 0);
    out
}

fn collect(
    value: &Value,
    path: &str,
    skip: &[&str],
    out: &mut Vec<String>,
    used: &mut usize,
    most: usize,
    depth: usize,
) {
    if *used >= most || depth > 8 {
        return;
    }
    let mut push = |text: String| {
        *used += text.chars().count();
        out.push(text);
    };
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if (depth == 0 && skip.contains(&key.as_str())) || is_noise(key) {
                    continue;
                }
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                collect(inner, &path, skip, out, used, most, depth + 1);
            }
        }
        Value::Array(list) => {
            for (i, inner) in list.iter().enumerate().take(10) {
                collect(
                    inner,
                    &format!("{path}[{i}]"),
                    skip,
                    out,
                    used,
                    most,
                    depth + 1,
                );
            }
        }
        Value::String(text) if !text.trim().is_empty() => {
            push(format!("- {path}: {}", cut(&plain(text), 160)));
        }
        Value::Number(number) => push(format!("- {path}: {number}")),
        Value::Bool(true) => push(format!("- {path}: yes")),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn braces_fences_and_equals_are_made_safe() {
        assert_eq!(plain("={{ $json.a }} and ``` x"), "[[ $json.a ]] and ''' x");
        assert!(!plain("{{{{x}}}}").contains("{{"));
    }

    #[test]
    fn slugs_are_ids() {
        assert_eq!(slug("Email the boss"), "email_the_boss");
        assert_eq!(slug("Is urgent?"), "is_urgent");
        assert_eq!(slug("!!!"), "step");
    }

    #[test]
    fn facts_name_the_path_and_skip_what_asked() {
        let params = json!({"operation": "post", "channel": "#a", "options": {}, "n": 3,
                            "authentication": "oauth2", "on": true, "off": false});
        let lines = facts(&params, &["operation"], 500);
        assert!(lines.contains(&"- channel: #a".to_string()), "{lines:?}");
        assert!(lines.contains(&"- n: 3".to_string()) && lines.contains(&"- on: yes".to_string()));
        assert!(!lines
            .iter()
            .any(|l| l.contains("operation") || l.contains("oauth2") || l.contains("off")));
    }

    #[test]
    fn wrapped_choices_are_read() {
        let params = json!({"workflowId": {"__rl": true, "value": "abc"}, "a": {"b": "c"}});
        assert_eq!(param_str(&params, "workflowId"), "abc");
        assert_eq!(param_str(&params, "a.b"), "c");
        assert_eq!(param_str(&params, "missing"), "");
    }
}
