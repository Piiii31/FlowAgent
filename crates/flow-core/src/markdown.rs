use serde_yaml_ng::Value;

use crate::model::{Edge, Flow, FlowMeta, Graph};

const VERSION: u64 = 1;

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
    #[error("flow format version {0} is not supported by this FlowAgent (it reads version 1)")]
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

pub fn parse(md: &str) -> Result<Flow, ParseError> {
    // Files saved on Windows or pasted from chat arrive with a BOM or CRLF.
    let text = md.trim_start_matches('\u{feff}').replace("\r\n", "\n");

    let rest = text
        .strip_prefix("---\n")
        .ok_or(ParseError::MissingFrontMatter)?;
    let (front, rest) = rest
        .split_once("\n---\n")
        .ok_or(ParseError::MissingFrontMatter)?;

    let front: Value = serde_yaml_ng::from_str(front).map_err(yaml_error("front matter"))?;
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
    let graph: Graph = serde_yaml_ng::from_str(&block).map_err(yaml_error("flow block"))?;

    Ok(Flow { meta, body, graph })
}

pub fn to_markdown(flow: &Flow) -> Result<String, ParseError> {
    let front = serde_yaml_ng::to_string(&flow.meta).map_err(yaml_error("front matter"))?;
    let graph = serde_yaml_ng::to_string(&flow.graph).map_err(yaml_error("flow block"))?;
    let body = if flow.body.is_empty() {
        String::new()
    } else {
        format!("{}\n\n", flow.body)
    };
    Ok(format!("---\n{front}---\n{body}```flow\n{graph}```\n"))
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
    Ok(())
}
