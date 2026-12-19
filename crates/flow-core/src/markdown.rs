use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

use crate::call::plain_calls;
use crate::model::{Edge, Flow, FlowMeta, Graph, Node, Note, Worker, Zone};

const VERSION: u64 = 1;

/// The line after which a shared file holds the files it brings. Nothing below it is part of
/// the flow, so those files are never read by a model or shown as words of the flow.
pub const FILES_MARK: &str = "<!-- noon:built-files -->";

/// What the ```flow block holds.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Block {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    flows: BTreeMap<String, Worker>,
    nodes: Vec<Node>,
    #[serde(default)]
    edges: Vec<Edge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    notes: Vec<Note>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    zones: Vec<Zone>,
}

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("the file must start with a front matter block between two `---` lines")]
    MissingFrontMatter,
    #[error("no closed ```flow block found")]
    MissingFlowBlock,
    #[error("the file has more than one ```flow block")]
    MultipleFlowBlocks,
    #[error("invalid {section}: {message}")]
    Yaml {
        section: &'static str,
        message: String,
    },
    #[error("flow format version {0} is not supported by this Noon (it reads version 1)")]
    UnsupportedVersion(u32),
    #[error("{0}")]
    BadEdge(String),
}

fn yaml_error(section: &'static str) -> impl Fn(serde_yaml_ng::Error) -> ParseError {
    move |e| ParseError::Yaml {
        section,
        message: e.to_string(),
    }
}

/// Models and people write `description: Builds a site: three pages`, which YAML alone takes
/// for a key inside a value. What follows `name:` and `description:` is then read as words.
fn quoted_words(front: &str) -> String {
    let lines: Vec<String> = front
        .lines()
        .map(|line| {
            let words = ["name: ", "description: "]
                .iter()
                .find_map(|key| Some((key, line.strip_prefix(*key)?.trim())))
                .filter(|(_, value)| {
                    (value.contains(": ") || value.ends_with(':'))
                        && !value.starts_with(['"', '\'', '|', '>'])
                });
            match words {
                Some((key, value)) => {
                    let value = value.replace('\\', "\\\\").replace('"', "\\\"");
                    format!("{key}\"{value}\"")
                }
                None => line.to_string(),
            }
        })
        .collect();
    lines.join("\n")
}

pub fn parse(md: &str) -> Result<Flow, ParseError> {
    // Files saved on Windows or pasted from chat arrive with a BOM or CRLF.
    let text = md.trim_start_matches('\u{feff}').replace("\r\n", "\n");

    let rest = text
        .strip_prefix("---\n")
        .ok_or(ParseError::MissingFrontMatter)?;
    let (front, rest) = rest
        .split_once("\n---\n")
        .ok_or(ParseError::MissingFrontMatter)?;

    let front: Value = serde_yaml_ng::from_str(front)
        .or_else(|first| serde_yaml_ng::from_str(&quoted_words(front)).map_err(|_| first))
        .map_err(yaml_error("front matter"))?;
    if let Some(version) = front.get("flowagent").and_then(Value::as_u64) {
        if version != VERSION {
            return Err(ParseError::UnsupportedVersion(
                u32::try_from(version).unwrap_or(u32::MAX),
            ));
        }
    }
    let meta: FlowMeta = serde_yaml_ng::from_value(front).map_err(yaml_error("front matter"))?;

    let (body, block) = split_flow_block(rest)?;
    let value: Value = serde_yaml_ng::from_str(&block).map_err(yaml_error("flow block"))?;
    check_edges(&value)?;
    let block: Block = serde_yaml_ng::from_str(&block).map_err(yaml_error("flow block"))?;

    Ok(Flow {
        meta,
        body,
        graph: Graph {
            nodes: block.nodes,
            edges: block.edges,
        },
        flows: block.flows,
        notes: block.notes,
        zones: block.zones,
    })
}

pub fn to_markdown(flow: &Flow) -> Result<String, ParseError> {
    let front = serde_yaml_ng::to_string(&flow.meta).map_err(yaml_error("front matter"))?;
    let block = Block {
        flows: flow.flows.clone(),
        nodes: flow.graph.nodes.clone(),
        edges: flow.graph.edges.clone(),
        notes: flow.notes.clone(),
        zones: flow.zones.clone(),
    };
    let mut block = serde_yaml_ng::to_value(&block).map_err(yaml_error("flow block"))?;
    leave_calls(&mut block, &flow.flows, &plain_calls(flow));
    let graph = serde_yaml_ng::to_string(&block).map_err(yaml_error("flow block"))?;
    let body = if flow.body.is_empty() {
        String::new()
    } else {
        format!("{}\n\n", flow.body)
    };
    Ok(format!("---\n{front}---\n{body}```flow\n{graph}```\n"))
}

/// A call to a flow kept in this file is written as the call alone, with no copy of its
/// steps: the flow is written once, and filled in again when the file is read. A copy that
/// is no longer what the flow gives, because it was changed by hand, is written out.
fn leave_calls(value: &mut Value, own: &BTreeMap<String, Worker>, plain: &BTreeSet<String>) {
    match value {
        Value::Mapping(map) => {
            let ours = map
                .get("calls")
                .and_then(Value::as_str)
                .is_some_and(|name| own.contains_key(name));
            let same = map
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| plain.contains(id));
            let empty = map
                .get("body")
                .and_then(|body| body.get("nodes"))
                .and_then(Value::as_sequence)
                .is_some_and(Vec::is_empty);
            if ours && (same || empty) {
                map.remove("body");
            }
            for (_, inner) in map.iter_mut() {
                leave_calls(inner, own, plain);
            }
        }
        Value::Sequence(list) => {
            for inner in list.iter_mut() {
                leave_calls(inner, own, plain);
            }
        }
        _ => {}
    }
}

/// The run of backticks or tildes, and the info string, of a fence line.
fn fence(line: &str) -> Option<(&str, &str)> {
    let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let run = line.len() - line.trim_start_matches(mark).len();
    (run >= 3).then(|| (&line[..run], line[run..].trim()))
}

/// Separates the ```flow block from the readable text around it. Other fences
/// are tracked so that an example flow inside them is left alone.
fn split_flow_block(markdown: &str) -> Result<(String, String), ParseError> {
    let mut body = Vec::new();
    let mut block = None;
    let mut lines = markdown.lines();

    while let Some(line) = lines.next() {
        // A mark inside a fence is taken by the loop below, so only a real one ends the flow.
        if line.trim_end() == FILES_MARK {
            break;
        }
        let Some((ticks, info)) = fence(line) else {
            body.push(line);
            continue;
        };
        let is_flow = info == "flow";
        let mut inner = Vec::new();
        let mut closed = false;
        for next in lines.by_ref() {
            if matches!(fence(next), Some((end, "")) if end.starts_with(ticks)) {
                closed = true;
                break;
            }
            inner.push(next);
        }
        if is_flow {
            if !closed {
                return Err(ParseError::MissingFlowBlock);
            }
            if block.replace(inner.join("\n")).is_some() {
                return Err(ParseError::MultipleFlowBlocks);
            }
        } else {
            body.push(line);
            body.extend(inner);
            // Closing an unclosed fence keeps the text safe to write back.
            body.push(ticks);
        }
    }

    let block = block.ok_or(ParseError::MissingFlowBlock)?;
    Ok((body.join("\n").trim_matches('\n').to_string(), block))
}

/// A shared file as the flow's own text and, when it brings files, what follows the mark.
pub fn split_brought(md: &str) -> (String, Option<String>) {
    let text = md.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut open: Option<&str> = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches('\n');
        match open {
            Some(ticks) => {
                if matches!(fence(bare), Some((end, "")) if end.starts_with(ticks)) {
                    open = None;
                }
            }
            None if bare.trim_end() == FILES_MARK => {
                let rest = text[at + line.len()..].to_string();
                return (text[..at].to_string(), Some(rest));
            }
            None => open = fence(bare).map(|(ticks, _)| ticks),
        }
        at += line.len();
    }
    (text, None)
}

/// Reports a malformed edge by name before serde turns it into a generic error.
fn check_edges(graph: &Value) -> Result<(), ParseError> {
    if let Some(edges) = graph.get("edges").and_then(Value::as_sequence) {
        for edge in edges.iter().filter_map(Value::as_str) {
            Edge::try_from(edge.to_string()).map_err(ParseError::BadEdge)?;
        }
    }
    if let Some(nodes) = graph.get("nodes").and_then(Value::as_sequence) {
        for body in nodes.iter().filter_map(|node| node.get("body")) {
            check_edges(body)?;
        }
    }
    if let Some(flows) = graph.get("flows").and_then(Value::as_mapping) {
        for (_, worker) in flows {
            check_edges(worker)?;
        }
    }
    Ok(())
}
