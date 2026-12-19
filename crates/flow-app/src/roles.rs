//! A step may ask for a `strong` or a `cheap` model instead of naming one, so that a flow made
//! on one computer runs with the models another person has.

use flow_core::{Flow, Node, NodeKind};
use flow_runner::{split_model, Provider};

use crate::settings::Settings;

/// Claude Code's smallest, for a person who has chosen nothing else.
const SMALLEST: &str = "haiku";

/// What each role means on this computer.
struct Roles {
    /// The usual model. `None` is whatever Claude Code picks.
    strong: Option<String>,
    cheap: String,
}

/// Puts the person's own models where the flow asks for a role. Done just before a run: what
/// is saved and shared keeps the roles.
pub fn fill_roles(flow: &mut Flow, settings: &Settings) {
    let given = |model: &Option<String>| model.clone().filter(|name| !name.trim().is_empty());
    let strong = given(&settings.default_model);
    // Without a model chosen for small jobs, someone who does not use Claude is not sent to it.
    let cheap = given(&settings.reading_model)
        .or_else(|| {
            strong
                .clone()
                .filter(|name| split_model(Some(name)).provider != Provider::Claude)
        })
        .unwrap_or_else(|| SMALLEST.into());
    let roles = Roles { strong, cheap };
    fill(&mut flow.graph.nodes, &roles);
    // A step that starts flows runs them as the file keeps them.
    for worker in flow.flows.values_mut() {
        fill(&mut worker.nodes, &roles);
    }
}

fn set(model: &mut Option<String>, roles: &Roles) {
    let Some(name) = model.as_deref().map(str::trim) else {
        return;
    };
    if name.eq_ignore_ascii_case("strong") {
        *model = roles.strong.clone();
    } else if name.eq_ignore_ascii_case("cheap") {
        *model = Some(roles.cheap.clone());
    }
}

fn fill(nodes: &mut [Node], roles: &Roles) {
    for node in nodes {
        match &mut node.kind {
            NodeKind::Agent(agent) => {
                set(&mut agent.model, roles);
                if let Some(on_fail) = &mut agent.on_fail {
                    set(&mut on_fail.model, roles);
                }
            }
            NodeKind::Split(split) => set(&mut split.model, roles),
            NodeKind::Merge(merge) => set(&mut merge.model, roles),
            NodeKind::Debate(debate) => {
                set(&mut debate.judge_model, roles);
                for who in &mut debate.participants {
                    set(&mut who.model, roles);
                }
            }
            NodeKind::Loop(looped) => {
                set(&mut looped.judge_model, roles);
                fill(&mut looped.body.nodes, roles);
            }
            NodeKind::Flow(step) => fill(&mut step.body.nodes, roles),
            NodeKind::Checkpoint(_) | NodeKind::Output(_) => {}
        }
    }
}
