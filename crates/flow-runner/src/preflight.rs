//! Everything that can be checked before the first token is spent.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use flow_core::{validate, Flow, Graph, NodeKind, StepMode, ValidationError, EFFORTS};

use crate::hooked::Hooked;

use crate::skills::{build_plugin, find_skill, skill_search_dirs, SkillError};

/// What a checkpoint asks a person.
#[derive(Debug, Clone)]
pub struct Checkpoint {
    pub node: String,
    pub message: String,
    /// What the nodes before it produced.
    pub input: String,
    /// `input` is Claude's plan for this node, which it then carries out.
    pub plan: bool,
}

type Answer = Pin<Box<dyn Future<Output = Option<String>> + Send>>;

/// Answers checkpoints: `Some` passes that text on, `None` rejects.
#[derive(Clone)]
pub struct Approver(Arc<dyn Fn(Checkpoint) -> Answer + Send + Sync>);

impl Approver {
    pub fn new<F, Fut>(ask: F) -> Self
    where
        F: Fn(Checkpoint) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<String>> + Send + 'static,
    {
        Approver(Arc::new(move |point| Box::pin(ask(point))))
    }

    /// Approves everything unchanged.
    pub fn auto() -> Self {
        Self::new(|point| async move { Some(point.input) })
    }

    pub(crate) fn ask(&self, point: Checkpoint) -> Answer {
        (self.0)(point)
    }
}

impl std::fmt::Debug for Approver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Approver")
    }
}

#[derive(Debug, Default, Clone)]
pub struct RunOptions {
    pub inputs: BTreeMap<String, String>,
    pub workdir: PathBuf,
    pub user_settings: bool,
    /// The longest one call to Claude may take.
    pub timeout: Option<Duration>,
    /// Without one, a flow that has a checkpoint is refused.
    pub approve: Option<Approver>,
    /// Settings to use for an MCP server in place of the flow's own, by name:
    /// the same settings with the person's saved keys filled in. An app of
    /// FlowAgent's is only used when it has settings here.
    pub connectors: BTreeMap<String, serde_json::Value>,
    /// The settings for a step that may change an app's data, by name.
    pub writers: BTreeMap<String, serde_json::Value>,
    /// The one plugin whose hooks steps may run. Ignored with `user_settings`.
    pub hooked: Option<Hooked>,
    /// Steps that finished in an earlier run, by id, offered in place of
    /// running them again.
    pub ready: BTreeMap<String, Ready>,
}

/// A step's result from an earlier run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ready {
    /// What the step looked like when it ran. It is used only if it still does.
    pub fingerprint: String,
    pub output: String,
    /// What each branch of a dividing split was told.
    pub parts: BTreeMap<String, String>,
}

#[derive(Debug, thiserror::Error)]
pub enum PreflightError {
    #[error("the flow is not valid:\n{}", list(.0))]
    Invalid(Vec<ValidationError>),
    #[error("the input `{0}` is required")]
    MissingInput(String),
    #[error("this flow has no input called `{0}`")]
    UnknownInput(String),
    #[error("node `{node}` uses your app `{app}`, and this run is not allowed to. Open the flow in FlowAgent and allow it there.")]
    App { node: String, app: String },
    #[error("node `{node}` may change data in your app `{app}`, and this run is not allowed to. Open the flow in FlowAgent and allow it there.")]
    AppChange { node: String, app: String },
    #[error("node `{0}` is a checkpoint or a plan step, so a person has to approve it (--auto-approve approves everything)")]
    NeedsApproval(String),
    #[error("node `{node}`: {error}")]
    Skill { node: String, error: SkillError },
    #[error("{place} has a {field} that is not allowed: {value:?}")]
    BadValue {
        place: String,
        field: &'static str,
        value: String,
    },
}

fn list(errors: &[ValidationError]) -> String {
    errors
        .iter()
        .map(|e| format!("  - {e}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) struct Plan {
    pub inputs: BTreeMap<String, String>,
    /// One plugin per distinct list of skills, kept until the run ends.
    pub plugins: HashMap<Vec<String>, tempfile::TempDir>,
}

/// What the nodes of a flow need before they can run.
#[derive(Default)]
struct Needs {
    /// Node id and the skills it lists.
    skills: Vec<(String, Vec<String>)>,
    checkpoint: Option<String>,
    /// Node id, the server it names, and whether it may change its data.
    servers: Vec<(String, String, bool)>,
}

/// Everything that does not depend on the inputs, so that `check` refuses
/// exactly what a run would.
pub fn check(flow: &Flow, workdir: &Path) -> Result<(), PreflightError> {
    let needs = inspect(flow)?;
    let dirs = skill_search_dirs(workdir);
    for (node, skills) in needs.skills {
        for skill in skills {
            find_skill(&skill, &dirs).map_err(|error| PreflightError::Skill {
                node: node.clone(),
                error,
            })?;
        }
    }
    Ok(())
}

/// Checks the flow and inputs, and returns every input's final value.
pub fn preflight(
    flow: &Flow,
    opts: &RunOptions,
) -> Result<BTreeMap<String, String>, PreflightError> {
    plan(flow, opts).map(|plan| plan.inputs)
}

pub(crate) fn plan(flow: &Flow, opts: &RunOptions) -> Result<Plan, PreflightError> {
    let needs = inspect(flow)?;
    if let (Some(node), None) = (needs.checkpoint, &opts.approve) {
        return Err(PreflightError::NeedsApproval(node));
    }
    for (node, server, changes) in needs.servers {
        let declared = flow.meta.requires.mcp.iter();
        let Some(app) = declared
            .filter(|found| found.name == server)
            .find_map(|found| found.app())
        else {
            continue;
        };
        let app = app.to_string();
        if !opts.connectors.contains_key(&server) {
            return Err(PreflightError::App { node, app });
        }
        if changes && !opts.writers.contains_key(&server) {
            return Err(PreflightError::AppChange { node, app });
        }
    }
    let inputs = resolve_inputs(flow, opts)?;

    let dirs = skill_search_dirs(&opts.workdir);
    let mut plugins = HashMap::new();
    for (node, skills) in needs.skills {
        if let Entry::Vacant(slot) = plugins.entry(skills) {
            let plugin = build_plugin(slot.key(), &dirs)
                .map_err(|error| PreflightError::Skill { node, error })?;
            slot.insert(plugin);
        }
    }
    Ok(Plan { inputs, plugins })
}

fn inspect(flow: &Flow) -> Result<Needs, PreflightError> {
    validate(flow).map_err(PreflightError::Invalid)?;
    for permission in &flow.meta.permissions {
        if !is_permission(permission) {
            return Err(bad_value("the flow", "permission", permission));
        }
    }
    let mut needs = Needs::default();
    inspect_graph(&flow.graph, &mut needs)?;
    Ok(needs)
}

fn inspect_graph(graph: &Graph, needs: &mut Needs) -> Result<(), PreflightError> {
    for node in &graph.nodes {
        let place = format!("node `{}`", node.id);
        let model = |model: &Option<String>| match model {
            Some(m) if !is_name(m, "._-[]:/") => Err(bad_value(&place, "model", m)),
            _ => Ok(()),
        };
        let effort = |effort: &Option<String>| match effort {
            Some(e) if !EFFORTS.contains(&e.as_str()) => Err(bad_value(&place, "effort", e)),
            _ => Ok(()),
        };
        let mut skills = |list: &[String]| {
            if !list.is_empty() {
                needs.skills.push((node.id.clone(), list.to_vec()));
            }
        };
        match &node.kind {
            NodeKind::Agent(a) => {
                model(&a.model)?;
                effort(&a.effort)?;
                skills(&a.skills);
                if a.mode == StepMode::Plan {
                    needs.checkpoint.get_or_insert_with(|| node.id.clone());
                }
                for server in &a.mcp {
                    let changes = a.may_change.contains(server);
                    needs
                        .servers
                        .push((node.id.clone(), server.clone(), changes));
                }
            }
            NodeKind::Split(s) => {
                model(&s.model)?;
                effort(&s.effort)?;
            }
            NodeKind::Merge(m) => {
                model(&m.model)?;
                effort(&m.effort)?;
            }
            NodeKind::Debate(d) => {
                model(&d.judge_model)?;
                for participant in &d.participants {
                    model(&participant.model)?;
                    effort(&participant.effort)?;
                    skills(&participant.skills);
                    for server in &participant.mcp {
                        needs.servers.push((node.id.clone(), server.clone(), false));
                    }
                }
            }
            NodeKind::Loop(l) => {
                model(&l.judge_model)?;
                inspect_graph(&l.body, needs)?;
            }
            NodeKind::Flow(step) => inspect_graph(&step.body, needs)?,
            NodeKind::Checkpoint(_) => {
                needs.checkpoint.get_or_insert_with(|| node.id.clone());
            }
        }
    }
    Ok(())
}

fn resolve_inputs(
    flow: &Flow,
    opts: &RunOptions,
) -> Result<BTreeMap<String, String>, PreflightError> {
    if let Some(unknown) = opts
        .inputs
        .keys()
        .find(|name| !flow.meta.inputs.contains_key(*name))
    {
        return Err(PreflightError::UnknownInput(unknown.clone()));
    }
    flow.meta
        .inputs
        .iter()
        .map(|(name, spec)| {
            let value = opts.inputs.get(name).or(spec.default.as_ref()).cloned();
            match value {
                Some(value) => Ok((name.clone(), value)),
                None if spec.required => Err(PreflightError::MissingInput(name.clone())),
                None => Ok((name.clone(), String::new())),
            }
        })
        .collect()
}

fn bad_value(place: &str, field: &'static str, value: &str) -> PreflightError {
    PreflightError::BadValue {
        place: place.into(),
        field,
        value: value.into(),
    }
}

/// These strings end up on the claude command line, so they must never be
/// able to pass for a flag: they have to start with a letter or digit.
fn is_name(value: &str, extra: &str) -> bool {
    value.starts_with(|c: char| c.is_ascii_alphanumeric())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

/// `Read`, `mcp__server__tool` or `Bash(git *)`, and exactly one per entry.
fn is_permission(value: &str) -> bool {
    let (name, pattern) = match value.split_once('(') {
        Some((name, rest)) => match rest.strip_suffix(')') {
            Some(pattern) => (name, Some(pattern)),
            None => return false,
        },
        None => (value, None),
    };
    is_name(name, "_-")
        && pattern.is_none_or(|p| !p.chars().any(|c| c.is_control() || "()".contains(c)))
}
