//! What an import says about itself.

use flow_core::Flow;
use serde::Serialize;

/// One node of the n8n file and what became of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// The node's name in n8n.
    pub node: String,
    pub note: String,
}

/// Every node of the file is in exactly one of the three lists.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Kept as a step, or as something the flow keeps.
    pub carried: Vec<Line>,
    /// Kept in intent, but said in words: the settings are described, the code
    /// is not run, a condition is answered by a model.
    pub rewritten: Vec<Line>,
    /// Not carried over, and why.
    pub left_out: Vec<Line>,
    /// Things that are not about one node: a link that was cut, a merge that
    /// was added, keys that were left out.
    pub notes: Vec<String>,
    /// When n8n started the workflow by itself, in words. Noon does not
    /// start anything by itself; the person makes a schedule if they want one.
    pub schedule: Option<String>,
    /// How many keys, passwords and tokens were found in the settings and left out.
    pub keys_removed: usize,
    /// How many nodes the file had.
    pub nodes: usize,
}

/// A service that steps need a connector for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Need {
    /// Its name, such as `Gmail`.
    pub service: String,
    /// What to look for in a list of connectors.
    pub search: String,
    /// The steps that use it.
    pub steps: Vec<String>,
}

/// A workflow read from n8n.
#[derive(Debug, Clone, Serialize)]
pub struct Imported {
    pub flow: Flow,
    pub report: Report,
    pub needs: Vec<Need>,
    /// The workflow as plain text for Claude to read when it is asked to mix or
    /// improve it. Keys and sample data are already left out.
    pub digest: String,
}
