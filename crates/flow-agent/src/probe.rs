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
    /// It wrote the call out as text. FlowAgent can read that, but it fails more.
    Written,
    /// It answered in words and never asked for the tool.
    None,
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

/// What a server said when it was not a success, in words for a person.
pub fn explain(provider: Provider, address: &str, error: &WireError) -> String {
    let name = provider.id();
    match error {
        WireError::Reach(why) if provider.is_local() => {
            format!("Could not reach {name} at {address}. Is it running? ({why})")
        }
        WireError::Reach(why) => format!("Could not reach {name}: {why}"),
        WireError::Status {
            code: 401 | 403, ..
        } => format!("{name} refused the key. Check it in Settings, under Other models."),
        WireError::Status { code: 404, .. } => {
            format!("{name} does not know that model, or that address is wrong.")
        }
        WireError::Status { code: 429, .. } => {
            format!("{name} says the limit is reached. Try again later.")
        }
        WireError::Status { code, body, .. } => format!("{name} answered {code}: {body}"),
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

/// The names in a model list: `data[].id` the OpenAI way, `models[].name` or
/// `models[].id` the way Ollama and some others do.
fn names_in(value: &Value) -> Vec<String> {
    let list = value["data"]
        .as_array()
        .or_else(|| value["models"].as_array())
        .or_else(|| value.as_array());
    let mut names: Vec<String> = list
        .into_iter()
        .flatten()
        .filter_map(|one| {
            one["id"]
                .as_str()
                .or_else(|| one["name"].as_str())
                .or_else(|| one.as_str())
        })
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The models a server offers. Ollama is asked its own way too when the
/// common one comes back empty.
pub fn list_models(
    provider: Provider,
    address: &str,
    key: Option<&str>,
) -> Result<Vec<String>, String> {
    let address = address.trim_end_matches('/');
    let agent = agent(15);
    let common = get(&agent, &format!("{address}/models"), key);
    let names = match &common {
        Ok(value) => names_in(value),
        Err(_) => Vec::new(),
    };
    if !names.is_empty() {
        return Ok(names);
    }
    if provider == Provider::Ollama {
        let root = address.strip_suffix("/v1").unwrap_or(address);
        if let Ok(value) = get(&agent, &format!("{root}/api/tags"), key) {
            let names = names_in(&value);
            if !names.is_empty() {
                return Ok(names);
            }
        }
    }
    match common {
        Ok(_) => Ok(Vec::new()),
        Err(error) => Err(explain(provider, address, &error)),
    }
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
    let turn = wire::chat(
        &Ask {
            address,
            key,
            model,
            messages: &messages,
            tools: &tools,
        },
        |_| true,
    )
    .map_err(|e| explain(provider, address, &e))?;
    let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    let right = |arguments: &str| {
        repair_json(arguments).is_some_and(|value| value["a"].is_number() && value["b"].is_number())
    };
    let tools = if turn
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
