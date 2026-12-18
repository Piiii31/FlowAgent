//! A workflow as plain text, for Claude to read when it is asked to mix or
//! improve it. The settings were cleaned of keys when the file was read, and
//! sample data is never read at all.

use super::parse::Workflow;
use super::text::{cut, facts, plain};

/// The most characters of one workflow's text.
pub const MOST_CHARS: usize = 20_000;

pub fn digest(wf: &Workflow) -> String {
    let mut out = format!(
        "Workflow \"{}\" ({} nodes)\nNodes:\n",
        plain(&wf.name),
        wf.nodes.len()
    );
    for node in &wf.nodes {
        let tail = node.kind.rsplit('.').next().unwrap_or(&node.kind);
        let off = if node.disabled { ", switched off" } else { "" };
        let lines = facts(&node.params, &[], 400);
        out.push_str(&format!("- \"{}\" ({tail}{off})", plain(&node.name)));
        if !lines.is_empty() {
            let joined: Vec<String> = lines
                .iter()
                .map(|l| l.trim_start_matches("- ").to_string())
                .collect();
            out.push_str(&format!(": {}", joined.join("; ")));
        }
        out.push('\n');
    }
    out.push_str("Links:\n");
    for link in &wf.links {
        let channel = if link.channel == "main" {
            format!("output {}", link.output)
        } else {
            link.channel.clone()
        };
        out.push_str(&format!(
            "- \"{}\" -> \"{}\" ({channel})\n",
            plain(&wf.nodes[link.from].name),
            plain(&wf.nodes[link.to].name)
        ));
    }
    if out.chars().count() > MOST_CHARS {
        let mut short = cut(&out, MOST_CHARS);
        short.push_str("\n(The rest was left out because the workflow is long.)\n");
        return short;
    }
    out
}
