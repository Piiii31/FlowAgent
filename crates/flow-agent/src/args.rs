//! What a model writes for a tool is often close but not right: a number in
//! quotes, a list written as text, a name the tool does not have. Models that are
//! good at tools rarely do it; small and free ones do it all the time, and a step
//! should not fail for it. Each tool says what it takes, as a JSON schema, and the
//! call is put right by that when it is unmistakable. When it is not, the model is
//! told in words what the tool takes, so that its next call is right.
//!
//! The idea is Hermes Agent's argument coercion and validation, written again here.

use serde_json::{json, Number, Value};

/// Keywords under which `properties` no longer lists everything a tool takes.
const OPEN: [&str; 5] = ["anyOf", "oneOf", "allOf", "$ref", "patternProperties"];

/// What was found wrong with a call.
#[derive(Debug, Default, PartialEq)]
pub struct Finding {
    /// Why the call was not run, in words for the model.
    pub refusal: Option<String>,
    /// Names the tool does not have. The call was still run.
    pub unknown: Vec<String>,
    /// The names it does have.
    pub valid: String,
}

fn kinds(schema: &Value) -> Vec<&str> {
    match &schema["type"] {
        Value::String(kind) => vec![kind.as_str()],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// Reads text as one kind of value, when it is plainly that kind.
fn from_text(text: &str, kind: &str) -> Option<Value> {
    let text = text.trim();
    match kind {
        "integer" => {
            if let Ok(whole) = text.parse::<i64>() {
                return Some(json!(whole));
            }
            if let Ok(whole) = text.parse::<u64>() {
                return Some(json!(whole));
            }
            // "2.0" and "1e3" are whole numbers too, but "2.5" is not.
            let number: f64 = text.parse().ok()?;
            (number.is_finite() && number.fract() == 0.0 && number.abs() < 9.0e15)
                .then(|| json!(number as i64))
        }
        "number" => {
            if let Ok(whole) = text.parse::<i64>() {
                return Some(json!(whole));
            }
            let number: f64 = text.parse().ok()?;
            Number::from_f64(number).map(Value::Number)
        }
        "boolean" => match text.to_lowercase().as_str() {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => None,
        },
        "array" if text.starts_with('[') => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_array),
        "object" if text.starts_with('{') => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object),
        _ => None,
    }
}

fn fix(value: &mut Value, schema: &Value) {
    let wants = kinds(schema);
    match value {
        Value::String(text) => {
            // Text where text is allowed is never read as anything else.
            if wants.is_empty() || wants.contains(&"string") {
                return;
            }
            let parsed = wants.iter().find_map(|kind| from_text(text, kind));
            match parsed {
                Some(mut parsed) => {
                    fix(&mut parsed, schema);
                    *value = parsed;
                }
                // One value where a list is wanted is a list of one.
                None if wants.contains(&"array") => *value = json!([text.clone()]),
                None => {}
            }
        }
        Value::Number(_) | Value::Bool(_) => {
            let own: &[&str] = if value.is_boolean() {
                &["boolean"]
            } else {
                &["integer", "number"]
            };
            if wants.contains(&"array") && !own.iter().any(|kind| wants.contains(kind)) {
                *value = json!([value.clone()]);
            }
        }
        Value::Array(items) => {
            if let Some(item) = schema.get("items").filter(|item| item.is_object()) {
                for one in items {
                    fix(one, item);
                }
            }
        }
        Value::Object(map) => {
            if let Some(properties) = schema["properties"].as_object() {
                for (key, one) in map.iter_mut() {
                    if let Some(property) = properties.get(key) {
                        fix(one, property);
                    }
                }
            }
        }
        Value::Null => {}
    }
}

/// Puts right the values of a call that the tool's schema (its `parameters`)
/// says are another kind. A value that is not plainly of that kind is left as it
/// was, so nothing is made up.
pub fn coerce(args: &mut Value, schema: &Value) {
    let (Some(given), Some(properties)) = (args.as_object_mut(), schema["properties"].as_object())
    else {
        return;
    };
    for (key, value) in given.iter_mut() {
        if let Some(property) = properties.get(key) {
            fix(value, property);
        }
    }
}

fn not_parameters(unknown: &[String], tool: &str) -> String {
    match unknown {
        [one] => format!("{one} is not a parameter of {tool}"),
        many => format!("{} are not parameters of {tool}", many.join(", ")),
    }
}

/// Looks at a call against the tool's schema. A call that leaves out what is
/// needed is refused, naming it and the names that would work. A name the tool
/// does not have is reported, and the call goes on, unless the schema says it takes
/// nothing else, as a connector's may: then it is refused too, since the connector
/// would have ignored the name and answered as if it had not been given.
/// A schema that is open is not judged: what it lists is not all it takes.
pub fn check(tool: &str, args: &Value, schema: &Value) -> Finding {
    let (Some(given), Some(properties)) = (args.as_object(), schema["properties"].as_object())
    else {
        return Finding::default();
    };
    let extra = &schema["additionalProperties"];
    let open = properties.is_empty()
        || OPEN.iter().any(|key| schema.get(key).is_some())
        || extra.as_bool() == Some(true)
        || extra.is_object();
    if open {
        return Finding::default();
    }
    let valid = properties.keys().cloned().collect::<Vec<_>>().join(", ");
    let unknown: Vec<String> = given
        .keys()
        .filter(|key| !properties.contains_key(*key))
        .cloned()
        .collect();
    let missing: Vec<String> = schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|key| !given.contains_key(*key))
        .map(|key| {
            let choices: Vec<String> = properties[key]["enum"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|choice| {
                    choice
                        .as_str()
                        .map_or_else(|| choice.to_string(), str::to_string)
                })
                .collect();
            if choices.is_empty() {
                key.to_string()
            } else {
                format!("{key} (one of: {})", choices.join(", "))
            }
        })
        .collect();
    let wrapped = if unknown.iter().any(|name| name == "arguments") {
        " Do not wrap the arguments in an \"arguments\" field: give each one on its own."
    } else {
        ""
    };
    if !missing.is_empty() {
        let also = if unknown.is_empty() {
            String::new()
        } else {
            format!(" {}.", not_parameters(&unknown, tool))
        };
        let refusal = format!(
            "{tool} is missing required argument(s): {}.{also} The tool was NOT invoked. Valid parameters: {valid}.{wrapped}",
            missing.join(", ")
        );
        return Finding {
            refusal: Some(refusal),
            unknown: Vec::new(),
            valid,
        };
    }
    if extra.as_bool() == Some(false) && !unknown.is_empty() {
        let refusal = format!(
            "{}. The tool was NOT invoked. Valid parameters: {valid}.{wrapped}",
            not_parameters(&unknown, tool)
        );
        return Finding {
            refusal: Some(refusal),
            unknown: Vec::new(),
            valid,
        };
    }
    Finding {
        refusal: None,
        unknown,
        valid,
    }
}

/// Adds to what a tool answered that some names were not its parameters.
pub fn note_unknown(result: String, tool: &str, unknown: &[String], valid: &str) -> String {
    if unknown.is_empty() {
        return result;
    }
    format!(
        "{result}\n\n[Note: {} and was probably ignored. Valid parameters: {valid}.]",
        not_parameters(unknown, tool)
    )
}
