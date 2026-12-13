//! `{{inputs.name}}`, `{{node.output}}` and, inside a loop, `{{loop.feedback}}`.
//! Any other braces are ordinary text, because prompts that write code often
//! contain them.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Ref {
    Input(String),
    Output(String),
    /// The judge's notes on a loop's previous round.
    Feedback(String),
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum TemplateError {
    #[error("no value for input `{0}`")]
    NoInput(String),
    #[error("no output from node `{0}`")]
    NoOutput(String),
}

pub(crate) fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub(crate) enum Part<'a> {
    Text(&'a str),
    /// The whole `{{...}}` and what is between the braces.
    Braces {
        whole: &'a str,
        inner: &'a str,
    },
}

pub(crate) fn parts(template: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let mut rest = template;
    while let Some(close) = rest.find("}}") {
        let end = close + 2;
        match rest[..close].rfind("{{") {
            Some(open) => {
                parts.push(Part::Text(&rest[..open]));
                parts.push(Part::Braces {
                    whole: &rest[open..end],
                    inner: rest[open + 2..close].trim(),
                });
            }
            None => parts.push(Part::Text(&rest[..end])),
        }
        rest = &rest[end..];
    }
    parts.push(Part::Text(rest));
    parts
}

pub(crate) fn reference(inner: &str) -> Option<Ref> {
    match inner.split_once('.')? {
        ("inputs", name) if is_id(name) => Some(Ref::Input(name.into())),
        (node, "output") if node != "inputs" && is_id(node) => Some(Ref::Output(node.into())),
        (node, "feedback") if node != "inputs" && is_id(node) => Some(Ref::Feedback(node.into())),
        _ => None,
    }
}

pub fn refs(template: &str) -> Vec<Ref> {
    parts(template)
        .into_iter()
        .filter_map(|part| match part {
            Part::Braces { inner, .. } => reference(inner),
            Part::Text(_) => None,
        })
        .collect()
}

/// Fills the placeholders in one pass, so inserted values are never expanded.
pub fn render(
    template: &str,
    inputs: &BTreeMap<String, String>,
    outputs: &BTreeMap<String, String>,
    feedback: &BTreeMap<String, String>,
) -> Result<String, TemplateError> {
    let mut result = String::new();
    for part in parts(template) {
        match part {
            Part::Text(text) => result.push_str(text),
            Part::Braces { whole, inner } => match reference(inner) {
                Some(Ref::Input(name)) => result.push_str(
                    inputs
                        .get(&name)
                        .ok_or(TemplateError::NoInput(name.clone()))?,
                ),
                Some(Ref::Output(node)) => result.push_str(
                    outputs
                        .get(&node)
                        .ok_or(TemplateError::NoOutput(node.clone()))?,
                ),
                Some(Ref::Feedback(node)) => result.push_str(
                    feedback
                        .get(&node)
                        .ok_or(TemplateError::NoOutput(node.clone()))?,
                ),
                None => result.push_str(whole),
            },
        }
    }
    Ok(result)
}
