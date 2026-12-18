//! Questions put to a server before a flow depends on it: which models it has,
//! and whether the one chosen can really call a tool.

use std::time::{Duration, Instant};

use flow_runner::Provider;
use serde::Serialize;
use serde_json::{json, Value};

use crate::repair::{repair_json, written_calls};
use crate::wire::{self, Ask, WireError};

/// How well a model handled being given a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolSkill {
    /// It asked for the tool the way the server's own protocol says to.
    Native,
    /// It wrote the call out as text. Noon can read that, but it fails more.
    Written,
    /// It answered in words and never asked for the tool.
    None,
    /// The server turned the tool away, so the model can only answer in words
    /// through it. Free models on OpenRouter are often like this.
    Refused,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tested {
    pub tools: ToolSkill,
    /// The first words it said, cut short.
    pub said: String,
    pub millis: u64,
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .user_agent("flowagent")
        .build()
        .into()
}

/// What a server said in its own words: the `message` of an error object, or
/// else the text as it came. Cut short.
pub fn message_of(body: &str) -> String {
    let text = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            let error = &value["error"];
            let message = error["message"]
                .as_str()
                .or_else(|| error.as_str())
                .or_else(|| value["message"].as_str())?;
            let raw = error["metadata"]["raw"].as_str().unwrap_or("");
            Some(if raw.is_empty() || message.contains(raw) {
                message.to_string()
            } else {
                format!("{message} ({raw})")
            })
        })
        .unwrap_or_else(|| body.trim().to_string());
    text.chars().take(300).collect()
}

/// Whether a server said that the model cannot be given tools. The words differ:
/// OpenRouter says no endpoint supports tool use, Ollama that the model does not
/// support tools.
pub fn tools_refused(body: &str) -> bool {
    let said = format!("{} {body}", message_of(body)).to_lowercase();
    let no = ["not support", "unsupported", "no endpoints found"]
        .iter()
        .any(|word| said.contains(word));
    said.contains("support tool")
        || (no && (said.contains("tool use") || said.contains("tools")))
        || (no && said.contains("function calling"))
}

/// What a server said when it was not a success, in words for a person.
pub fn explain(provider: Provider, address: &str, error: &WireError) -> String {
    explain_model(provider, address, None, error)
}

/// [`explain`] when it is known which model was asked.
pub fn explain_model(
    provider: Provider,
    address: &str,
    model: Option<&str>,
    error: &WireError,
) -> String {
    let name = provider.id();
    let with = |text: String, message: &str| {
        if message.is_empty() {
            text
        } else {
            format!("{text} ({message})")
        }
    };
    match error {
        WireError::Reach(why) if provider.is_local() => {
            format!("Could not reach {name} at {address}. Is it running? ({why})")
        }
        WireError::Reach(why) => format!("Could not reach {name}: {why}"),
        WireError::Status {
            code: 401 | 403, ..
        } => format!("{name} refused the key. Check it in Settings, under Other models."),
        WireError::Status { code: 402, body, .. } => with(
            format!(
                "{name} says there are no credits left on this key. Add credits there, or choose a free model."
            ),
            &message_of(body),
        ),
        WireError::Status { body, .. } if tools_refused(body) => with(
            format!(
                "{name} says {} cannot use tools, and a step needs tools to work on this computer. Choose a model marked “Tools” when you search models, or use this one only for steps that answer in words.",
                model.unwrap_or("this model")
            ),
            &message_of(body),
        ),
        WireError::Status { body, .. } if body.to_lowercase().contains("data policy") => with(
            format!(
                "{name} will not use this model with your privacy settings. Change them at the provider, for example https://openrouter.ai/settings/privacy to allow free models, or choose another model."
            ),
            &message_of(body),
        ),
        WireError::Status { code: 404, body, .. } => {
            let said = message_of(body);
            match model {
                Some(model) => with(format!("{name} has no model called {model}."), &said),
                None => with(
                    format!("{name} does not know that model, or that address is wrong."),
                    &said,
                ),
            }
        }
        WireError::Status { code: 429, body, .. } => {
            let free = model.is_some_and(|model| model.ends_with(":free"));
            with(
                format!(
                    "{name} rate limit reached (429).{} Try again later.",
                    if free {
                        " Free models have small limits for each minute and day, shared by everyone."
                    } else {
                        ""
                    }
                ),
                &message_of(body),
            )
        }
        WireError::Status {
            code: 503 | 529,
            body,
            ..
        } => with(format!("{name} is overloaded."), &message_of(body)),
        WireError::Status { code, body, .. } => {
            format!("{name} answered {code}: {}", message_of(body))
        }
        other => other.to_string(),
    }
}

fn get(agent: &ureq::Agent, url: &str, key: Option<&str>) -> Result<Value, WireError> {
    let mut request = agent.get(url);
    if let Some(key) = key {
        request = request.header("Authorization", format!("Bearer {key}"));
    }
    let mut response = request
        .call()
        .map_err(|e| WireError::Reach(e.to_string()))?;
    let code = response.status().as_u16();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| WireError::Read(e.to_string()))?;
    if !(200..300).contains(&code) {
        return Err(WireError::Status {
            code,
            body: text.chars().take(300).collect(),
            retry_after: None,
        });
    }
    serde_json::from_str(&text).map_err(|e| WireError::Read(e.to_string()))
}

/// One model a server offers, with what its list says about it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    /// What is written after `provider:` in a flow.
    pub id: String,
    /// What a person calls it. The id when the server has no other name.
    pub name: String,
    /// It costs nothing: on this computer, or given away for free.
    pub free: bool,
    /// `Some(false)` when the list says it takes no tools, `None` when it does not say.
    pub tools: Option<bool>,
    /// Tokens it can read at once.
    pub context: Option<u64>,
    /// Dollars for a million tokens read, when the list gives a price.
    pub input_price: Option<f64>,
    pub output_price: Option<f64>,
}

/// A price per token, as text or a number, in dollars for a million tokens.
fn per_million(value: &Value) -> Option<f64> {
    let per_token = match value {
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        Value::Number(number) => number.as_f64()?,
        _ => return None,
    };
    // Rounded, so that 0.0000003 reads as 0.3 and not 0.30000000000000004.
    (per_token >= 0.0).then(|| (per_token * 1e12).round() / 1e6)
}

fn model_in(provider: Provider, one: &Value) -> Option<ModelInfo> {
    let id = one["id"]
        .as_str()
        .or_else(|| one["name"].as_str())
        .or_else(|| one.as_str())?
        .to_string();
    let name = one["name"]
        .as_str()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(&id)
        .to_string();
    let input_price = per_million(&one["pricing"]["prompt"]);
    let output_price = per_million(&one["pricing"]["completion"]);
    let priced_free = input_price == Some(0.0) && output_price == Some(0.0);
    let tools = one["supported_parameters"]
        .as_array()
        .map(|list| list.iter().any(|name| name == "tools"));
    let context = one["context_length"]
        .as_u64()
        .or_else(|| one["context_window"].as_u64())
        .or_else(|| one["top_provider"]["context_length"].as_u64());
    Some(ModelInfo {
        free: provider.is_local() || id.ends_with(":free") || priced_free,
        id,
        name,
        tools,
        context,
        input_price,
        output_price,
    })
}

/// The models in a list: `data[]` the OpenAI way, `models[]` the way Ollama and
/// some others do. Each once, in the order the server gave.
fn models_in(provider: Provider, value: &Value) -> Vec<ModelInfo> {
    let list = value["data"]
        .as_array()
        .or_else(|| value["models"].as_array())
        .or_else(|| value.as_array());
    let mut seen = std::collections::HashSet::new();
    list.into_iter()
        .flatten()
        .filter_map(|one| model_in(provider, one))
        .filter(|model| seen.insert(model.id.clone()))
        .collect()
}

/// The models a server offers, with what is known of each. Ollama is asked its
/// own way too when the common one comes back empty.
pub fn catalog(
    provider: Provider,
    address: &str,
    key: Option<&str>,
) -> Result<Vec<ModelInfo>, String> {
    let address = address.trim_end_matches('/');
    let agent = agent(15);
    let common = get(&agent, &format!("{address}/models"), key);
    let models = match &common {
        Ok(value) => models_in(provider, value),
        Err(_) => Vec::new(),
    };
    if !models.is_empty() {
        return Ok(models);
    }
    if provider == Provider::Ollama {
        let root = address.strip_suffix("/v1").unwrap_or(address);
        if let Ok(value) = get(&agent, &format!("{root}/api/tags"), key) {
            let models = models_in(provider, &value);
            if !models.is_empty() {
                return Ok(models);
            }
        }
    }
    match common {
        Ok(_) => Ok(Vec::new()),
        Err(error) => Err(explain(provider, address, &error)),
    }
}

/// The names of the models a server offers, sorted.
pub fn list_models(
    provider: Provider,
    address: &str,
    key: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = catalog(provider, address, key)?
        .into_iter()
        .map(|model| model.id)
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

const TEST_TOOL: &str = "add_numbers";

/// Asks the model to use one small tool, and says how it went about it.
pub fn test_model(
    provider: Provider,
    address: &str,
    key: Option<&str>,
    model: &str,
) -> Result<Tested, String> {
    let tools = [json!({
        "type": "function",
        "function": {
            "name": TEST_TOOL,
            "description": "Adds two whole numbers and gives the sum.",
            "parameters": {
                "type": "object",
                "properties": {
                    "a": { "type": "integer" },
                    "b": { "type": "integer" }
                },
                "required": ["a", "b"]
            }
        }
    })];
    let messages = [
        json!({"role": "system", "content": "You can use tools. When a tool does the job, call it instead of working it out yourself."}),
        json!({"role": "user", "content": "What is 17 plus 25? Use the add_numbers tool."}),
    ];
    let started = Instant::now();
    let ask = |tools: &[Value]| {
        wire::chat(
            &Ask {
                address,
                key,
                model,
                messages: &messages,
                tools,
            },
            |_| true,
        )
    };
    let mut refused = false;
    let turn = match ask(&tools) {
        Ok(turn) => turn,
        // The server answered, but would not take a tool: ask again without one,
        // to learn whether the model is there at all.
        Err(WireError::Status {
            code: 400 | 404 | 422,
            body,
            ..
        }) if tools_refused(&body) => {
            refused = true;
            ask(&[]).map_err(|e| explain_model(provider, address, Some(model), &e))?
        }
        Err(error) => return Err(explain_model(provider, address, Some(model), &error)),
    };
    let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    let right = |arguments: &str| {
        repair_json(arguments).is_some_and(|value| value["a"].is_number() && value["b"].is_number())
    };
    let tools = if refused {
        ToolSkill::Refused
    } else if turn
        .calls
        .iter()
        .any(|call| call.name == TEST_TOOL && right(&call.arguments))
    {
        ToolSkill::Native
    } else if !written_calls(&turn.text, &[TEST_TOOL]).0.is_empty() {
        ToolSkill::Written
    } else {
        ToolSkill::None
    };
    Ok(Tested {
        tools,
        said: turn.text.trim().chars().take(200).collect(),
        millis,
    })
}
