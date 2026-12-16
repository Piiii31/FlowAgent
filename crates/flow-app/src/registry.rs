//! Finding a connector for a tool by name, in the official MCP registry.
//!
//! The registry lists servers that anyone may publish, so nothing found here is
//! trusted: each result says who publishes it, and the person adds it and gives
//! its key themselves. Only the words they typed are sent, to
//! `registry.modelcontextprotocol.io`, and nothing else.

use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::connectors::needed_keys;

const REGISTRY: &str = "https://registry.modelcontextprotocol.io/v0/servers";
/// The most characters of a search that are sent.
const MOST_QUERY: usize = 60;
const MOST_RESULTS: usize = 20;

/// A server from the registry, as settings the app can use.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// The registry's name for it, such as `com.stripe/mcp`.
    pub id: String,
    /// A name to give it in a flow.
    pub title: String,
    pub about: String,
    /// Who published it, as a web address. The registry checked that they hold it.
    pub publisher: String,
    /// The publisher's own name is what was searched for, so it is likely the
    /// company's own server and not a relay or a stranger's.
    pub own: bool,
    pub repository: Option<String>,
    /// A service reached over the web, not a program started on this computer.
    pub hosted: bool,
    pub config: Value,
    /// The keys the person has to give, from `${NAME}` in the settings.
    pub keys: Vec<String>,
    /// What the publisher says about the first of them.
    pub key_help: Option<String>,
}

/// What was typed, cleaned and cut short, or nothing when there is nothing to look for.
pub fn query_ok(text: &str) -> Option<String> {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then(|| text.chars().take(MOST_QUERY).collect())
}

/// Asks the registry. Only `query` leaves the computer.
pub fn search(query: &str) -> Result<Vec<Found>, String> {
    let query = query_ok(query).ok_or("Type the name of a tool to look for.")?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("flowagent")
        .build()
        .into();
    let mut response = agent
        .get(REGISTRY)
        .query("search", &query)
        .query("limit", MOST_RESULTS.to_string())
        .call()
        .map_err(|e| format!("The registry could not be reached: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("The registry answered {}.", response.status()));
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| format!("The registry could not be read: {e}"))?;
    let listing: Value = serde_json::from_slice(&bytes)
        .map_err(|_| "The registry sent something that is not a list.")?;
    Ok(parse(&listing, &query))
}

/// The servers of a registry answer that can be set up without guessing, the
/// company's own first, then the ones that need no key.
pub fn parse(listing: &Value, query: &str) -> Vec<Found> {
    let query = query.to_lowercase();
    let mut seen = Vec::new();
    let mut found: Vec<Found> = listing["servers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| one(entry, &query))
        .filter(|one| {
            let new = !seen.contains(&one.id);
            seen.push(one.id.clone());
            new
        })
        .collect();
    // A stable sort keeps the registry's own order inside each group.
    found.sort_by_key(|one| (!one.own, !one.keys.is_empty()));
    found
}

fn one(entry: &Value, query: &str) -> Option<Found> {
    let server = &entry["server"];
    let status = entry["_meta"]["io.modelcontextprotocol.registry/official"]["status"].as_str();
    if status.is_some_and(|status| status != "active") {
        return None;
    }
    let id = server["name"].as_str()?.to_string();
    let (namespace, title) = id.split_once('/')?;
    let (config, hosted, key_help) = remote(server)
        .map(|(config, help)| (config, true, help))
        .or_else(|| package(server).map(|(config, help)| (config, false, help)))?;
    let (publisher, own) = publisher(namespace, query);
    Some(Found {
        title: title.to_string(),
        about: server["description"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        publisher,
        own,
        repository: server["repository"]["url"].as_str().map(str::to_string),
        hosted,
        keys: needed_keys(&config),
        key_help,
        config,
        id,
    })
}

/// `com.stripe` is stripe.com, and `io.github.name` is a person's GitHub page.
fn publisher(namespace: &str, query: &str) -> (String, bool) {
    if let Some(person) = namespace.strip_prefix("io.github.") {
        return (format!("github.com/{person}"), false);
    }
    let parts: Vec<&str> = namespace.split('.').collect();
    let own = parts
        .get(1)
        .is_some_and(|name| name.len() >= 3 && query.contains(&name.to_lowercase()));
    (
        parts.iter().rev().copied().collect::<Vec<_>>().join("."),
        own,
    )
}

/// `{some_key}` as `${SOME_KEY}`, which is how a flow asks for a key.
fn placeholders(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}') else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&format!("${{{}}}", key_name(&rest[start + 1..start + end])));
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    out
}

fn key_name(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// A server reached over the web, with the headers it asks for.
fn remote(server: &Value) -> Option<(Value, Option<String>)> {
    server["remotes"].as_array()?.iter().find_map(|remote| {
        let kind = match remote["type"].as_str()? {
            "streamable-http" | "http" => "http",
            "sse" => "sse",
            _ => return None,
        };
        let url = remote["url"].as_str()?;
        // A hole in the address needs an answer that the registry does not give.
        if url.contains('{') || !url.starts_with("https://") {
            return None;
        }
        let mut headers = Map::new();
        let mut help = None;
        for header in remote["headers"].as_array().into_iter().flatten() {
            let name = header["name"].as_str()?;
            let value = header["value"].as_str().unwrap_or_default();
            let secret = header["isSecret"].as_bool().unwrap_or(false);
            let value = match (value.is_empty(), secret) {
                (false, _) => placeholders(value),
                (true, true) => format!("${{{}}}", key_name(name)),
                (true, false) => continue,
            };
            if value.contains("${") && help.is_none() {
                help = header["description"].as_str().map(str::to_string);
            }
            headers.insert(name.to_string(), Value::String(value));
        }
        let mut config = json!({ "type": kind, "url": url });
        if !headers.is_empty() {
            config["headers"] = Value::Object(headers);
        }
        Some((config, help))
    })
}

/// A program from npm or PyPI, started with `npx` or `uvx`.
fn package(server: &Value) -> Option<(Value, Option<String>)> {
    server["packages"].as_array()?.iter().find_map(|package| {
        if package["transport"]["type"]
            .as_str()
            .is_some_and(|kind| kind != "stdio")
        {
            return None;
        }
        let id = package["identifier"].as_str()?;
        let version = package["version"].as_str().filter(|v| !v.is_empty());
        let (command, mut args) = match package["registryType"].as_str()? {
            "npm" => (
                "npx",
                vec![
                    "-y".to_string(),
                    version.map_or(id.to_string(), |v| format!("{id}@{v}")),
                ],
            ),
            "pypi" => (
                "uvx",
                vec![version.map_or(id.to_string(), |v| format!("{id}=={v}"))],
            ),
            _ => return None,
        };
        for arg in package["packageArguments"].as_array().into_iter().flatten() {
            let value = arg["value"].as_str().filter(|v| !v.is_empty());
            match (value, arg["isRequired"].as_bool().unwrap_or(false)) {
                (None, true) => return None,
                (None, false) => continue,
                (Some(value), _) => {
                    if arg["type"].as_str() == Some("named") {
                        args.push(arg["name"].as_str()?.to_string());
                    }
                    args.push(value.to_string());
                }
            }
        }
        let mut env = Map::new();
        let mut help = None;
        for var in package["environmentVariables"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let name = var["name"].as_str()?;
            let secret = var["isSecret"].as_bool().unwrap_or(false);
            let required = var["isRequired"].as_bool().unwrap_or(false);
            let fixed = var["value"].as_str().filter(|v| !v.is_empty());
            let default = var["default"].as_str().filter(|v| !v.is_empty());
            let value = match (fixed, secret || required, default) {
                (Some(fixed), false, _) => fixed.to_string(),
                (_, true, Some(default)) if !secret => format!("${{{name}:-{default}}}"),
                (_, true, _) => format!("${{{name}}}"),
                _ => continue,
            };
            if value.contains("${") && help.is_none() {
                help = var["description"].as_str().map(str::to_string);
            }
            env.insert(name.to_string(), Value::String(value));
        }
        let mut config = json!({ "command": command, "args": args });
        if !env.is_empty() {
            config["env"] = Value::Object(env);
        }
        Some((config, help))
    })
}
