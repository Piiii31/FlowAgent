//! Reading the JSON of an n8n workflow into nodes and links, with keys left out.

use std::collections::HashMap;

use serde_json::Value;

use super::secrets::clean;

/// The most bytes of a file that are read.
pub const MOST_BYTES: usize = 5 * 1024 * 1024;
/// The most nodes in one workflow.
pub const MOST_NODES: usize = 300;
/// The most workflows in one drop.
pub const MOST_WORKFLOWS: usize = 30;

#[derive(Debug, thiserror::Error)]
pub enum N8nError {
    #[error("This is not an n8n workflow: {0}")]
    NotN8n(String),
    #[error("This n8n file is {0} MB. Noon reads files up to 5 MB.")]
    TooBig(usize),
    #[error("This n8n workflow has {found} nodes. Noon reads up to {limit} in one workflow.")]
    TooMany { found: usize, limit: usize },
    #[error("There are {found} n8n workflows here. Noon reads up to {limit} at a time.")]
    TooManyWorkflows { found: usize, limit: usize },
    #[error("cannot read {path}: {why}")]
    Cannot { path: String, why: String },
}

fn not_n8n(why: &str) -> N8nError {
    N8nError::NotN8n(why.into())
}

/// One node of a workflow, with its settings cleaned of keys.
#[derive(Debug, Clone)]
pub struct RawNode {
    pub name: String,
    /// n8n's type, such as `n8n-nodes-base.gmail`.
    pub kind: String,
    pub version: f64,
    pub params: Value,
    pub disabled: bool,
    /// Where it sat on n8n's board.
    pub at: Option<[f64; 2]>,
}

/// A line from one node to another. `channel` is `main` for the flow of data,
/// and `ai_tool`, `ai_languageModel` and so on for what an AI node is given.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub output: usize,
    pub channel: String,
}

#[derive(Debug, Clone)]
pub struct Workflow {
    pub name: String,
    pub nodes: Vec<RawNode>,
    pub links: Vec<Link>,
    /// Keys, passwords and tokens that were found in the settings and left out.
    pub keys_removed: usize,
}

/// Every workflow in this text: one, a list, or one wrapped as `{ "workflow": ... }`.
pub fn parse_all(text: &str) -> Result<Vec<Workflow>, N8nError> {
    if text.len() > MOST_BYTES {
        return Err(N8nError::TooBig(text.len() / (1024 * 1024)));
    }
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err(not_n8n("the file is empty."));
    }
    let value: Value =
        serde_json::from_str(text).map_err(|_| not_n8n("it is not JSON, which n8n files are."))?;
    let list: Vec<&Value> = match &value {
        Value::Array(list) => list.iter().collect(),
        other => vec![other],
    };
    if list.is_empty() {
        return Err(not_n8n("the list is empty."));
    }
    if list.len() > MOST_WORKFLOWS {
        return Err(N8nError::TooManyWorkflows {
            found: list.len(),
            limit: MOST_WORKFLOWS,
        });
    }
    list.into_iter().map(workflow).collect()
}

/// Whether text is JSON that has the shape of an n8n workflow, for a paste.
pub fn looks_like_n8n(text: &str) -> bool {
    let text = text.trim_start_matches('\u{feff}').trim();
    if !(text.starts_with('{') || text.starts_with('[')) {
        return false;
    }
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    let shaped = |v: &Value| {
        let inner = v.get("workflow").unwrap_or(v);
        inner.get("nodes").is_some_and(Value::is_array) && inner.get("connections").is_some()
    };
    match &value {
        Value::Array(list) => !list.is_empty() && list.iter().all(shaped),
        other => shaped(other),
    }
}

fn workflow(value: &Value) -> Result<Workflow, N8nError> {
    let value = match value.get("workflow") {
        Some(inner) if value.get("nodes").is_none() => inner,
        _ => value,
    };
    let object = value
        .as_object()
        .ok_or_else(|| not_n8n("a workflow must be an object."))?;
    let listed = object
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or_else(|| not_n8n("it has no list of nodes."))?;
    if listed.is_empty() {
        return Err(not_n8n("it has no nodes."));
    }
    if listed.len() > MOST_NODES {
        return Err(N8nError::TooMany {
            found: listed.len(),
            limit: MOST_NODES,
        });
    }

    let mut removed = 0;
    let mut nodes: Vec<RawNode> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for node in listed {
        let name = node
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .ok_or_else(|| not_n8n("a node has no name."))?;
        let kind = node
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| not_n8n("a node has no type."))?;
        // n8n keeps names apart; a file edited by hand may not.
        let count = seen.entry(name.to_string()).or_insert(0);
        *count += 1;
        let name = match *count {
            1 => name.to_string(),
            n => format!("{name} ({n})"),
        };
        let params = node
            .get("parameters")
            .filter(|p| p.is_object())
            .map(|p| clean(p, &mut removed))
            .unwrap_or(Value::Null);
        let at = node
            .get("position")
            .and_then(Value::as_array)
            .and_then(|p| Some([p.first()?.as_f64()?, p.get(1)?.as_f64()?]));
        nodes.push(RawNode {
            at,
            name,
            kind: kind.to_string(),
            version: node
                .get("typeVersion")
                .and_then(Value::as_f64)
                .unwrap_or(1.0),
            params,
            disabled: node
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }

    let by_name: HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.name.as_str(), i))
        .collect();
    let mut links = Vec::new();
    if let Some(connections) = object.get("connections").and_then(Value::as_object) {
        for (source, channels) in connections {
            let (Some(&from), Some(channels)) =
                (by_name.get(source.as_str()), channels.as_object())
            else {
                continue;
            };
            for (channel, outputs) in channels {
                let Some(outputs) = outputs.as_array() else {
                    continue;
                };
                for (output, targets) in outputs.iter().enumerate() {
                    for target in targets.as_array().into_iter().flatten() {
                        let to = target
                            .get("node")
                            .and_then(Value::as_str)
                            .and_then(|name| by_name.get(name));
                        if let Some(&to) = to {
                            links.push(Link {
                                from,
                                to,
                                output,
                                channel: channel.clone(),
                            });
                        }
                    }
                }
            }
        }
    }
    // The file's own order of nodes, never the order keys happen to be stored in.
    links.sort_by_key(|l| (l.from, l.output, l.to, l.channel.clone()));
    links.dedup();

    let name = object
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("Imported workflow")
        .to_string();
    Ok(Workflow {
        name,
        nodes,
        links,
        keys_removed: removed,
    })
}
