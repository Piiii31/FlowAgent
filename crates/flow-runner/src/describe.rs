//! What a flow will use, spelled out for a person to read before it runs. The
//! command line prints it and the app shows it on its import screen.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use flow_core::{Flow, Graph, InputKind, NodeKind, SkillRef, StepMode};
use serde::Serialize;

use crate::skills::{find_skill, skill_search_dirs};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Description {
    pub name: String,
    pub description: String,
    pub nodes: Vec<NodeInfo>,
    pub skills: Vec<SkillInfo>,
    pub mcp: Vec<McpInfo>,
    /// The person's own apps the steps use.
    pub apps: Vec<AppUse>,
    /// Environment variables the MCP settings read.
    pub env_vars: Vec<String>,
    pub permissions: Vec<String>,
    pub budget_usd: Option<f64>,
    pub inputs: Vec<InputInfo>,
    /// Nodes where the run waits for a person.
    pub checkpoints: Vec<String>,
    /// Nodes where Claude picks its own tools, whatever the permissions say.
    pub auto: Vec<String>,
    /// Nodes that work in the person's own browser, signed in as them.
    pub browser: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeInfo {
    pub id: String,
    /// How many loops the node sits inside.
    pub depth: usize,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkillInfo {
    pub name: String,
    pub installed: bool,
    /// Where the flow says to get it from.
    pub source: Option<SkillRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct McpInfo {
    pub name: String,
    /// The whole configuration: a server can be any program or any address.
    pub config: String,
}

/// One app of FlowAgent's that steps of the flow use.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppUse {
    /// The name the steps call it by.
    pub connector: String,
    /// The app's id.
    pub app: String,
    pub steps: Vec<String>,
    /// Those of them that may change its data.
    pub changing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InputInfo {
    pub name: String,
    pub label: String,
    pub kind: InputKind,
    pub required: bool,
    pub default: Option<String>,
}

pub fn describe(flow: &Flow, workdir: &Path) -> Description {
    let meta = &flow.meta;
    let mut walk = Walk::default();
    walk.graph(&flow.graph, 0);

    let dirs = skill_search_dirs(workdir);
    let skills = walk
        .skills
        .into_iter()
        .map(|name| SkillInfo {
            installed: find_skill(&name, &dirs).is_ok(),
            source: meta
                .requires
                .skills
                .iter()
                .find(|source| folder_name(source) == name)
                .cloned(),
            name,
        })
        .collect();
    let mcp: Vec<McpInfo> = meta
        .requires
        .mcp
        .iter()
        .filter(|server| server.app().is_none())
        .map(|server| McpInfo {
            name: server.name.clone(),
            config: server.config.to_string(),
        })
        .collect();

    Description {
        name: meta.name.clone(),
        description: meta.description.clone(),
        nodes: walk.nodes,
        skills,
        env_vars: variables(&mcp),
        mcp,
        apps: meta
            .requires
            .mcp
            .iter()
            .filter_map(|server| {
                let used = walk
                    .servers
                    .iter()
                    .filter(|(_, name, _)| *name == server.name);
                let steps: Vec<String> = used.clone().map(|(node, ..)| node.clone()).collect();
                Some(AppUse {
                    app: server.app()?.to_string(),
                    connector: server.name.clone(),
                    changing: used
                        .filter(|(.., changes)| *changes)
                        .map(|(node, ..)| node.clone())
                        .collect(),
                    steps,
                })
            })
            .filter(|used| !used.steps.is_empty())
            .collect(),
        permissions: meta.permissions.clone(),
        budget_usd: meta.budget_usd,
        inputs: inputs(&meta.inputs),
        checkpoints: walk.checkpoints,
        auto: walk.auto,
        browser: walk.browser,
    }
}

#[derive(Default)]
struct Walk {
    nodes: Vec<NodeInfo>,
    skills: BTreeSet<String>,
    checkpoints: Vec<String>,
    auto: Vec<String>,
    browser: Vec<String>,
    /// Node id, a server it uses, and whether it may change its data.
    servers: Vec<(String, String, bool)>,
}

impl Walk {
    fn graph(&mut self, graph: &Graph, depth: usize) {
        for node in &graph.nodes {
            let mut body = None;
            let detail = match &node.kind {
                NodeKind::Agent(a) => {
                    self.skills.extend(a.skills.iter().cloned());
                    let mut detail = format!("agent, {}", model(&a.model));
                    match a.mode {
                        StepMode::Safe => {}
                        StepMode::Plan => {
                            detail.push_str(", plans first");
                            self.checkpoints.push(node.id.clone());
                        }
                        StepMode::Auto => {
                            detail.push_str(", auto mode");
                            self.auto.push(node.id.clone());
                        }
                    }
                    if a.browser {
                        detail.push_str(", uses your browser");
                        self.browser.push(node.id.clone());
                    }
                    if a.helpers {
                        detail.push_str(", may use helper agents");
                    }
                    if !a.may_change.is_empty() {
                        let names = a.may_change.join(", ");
                        detail.push_str(&format!(", may change data in {names}"));
                    }
                    for server in &a.mcp {
                        let changes = a.may_change.contains(server);
                        self.servers
                            .push((node.id.clone(), server.clone(), changes));
                    }
                    detail
                }
                NodeKind::Split(_) => "split".into(),
                NodeKind::Debate(d) => {
                    self.skills
                        .extend(d.participants.iter().flat_map(|p| p.skills.clone()));
                    let used: BTreeSet<&String> =
                        d.participants.iter().flat_map(|p| &p.mcp).collect();
                    for server in used {
                        self.servers.push((node.id.clone(), server.clone(), false));
                    }
                    let models: Vec<&str> =
                        d.participants.iter().map(|p| model(&p.model)).collect();
                    format!("debate: {}", models.join(", "))
                }
                NodeKind::Merge(_) => "merge".into(),
                NodeKind::Flow(step) => {
                    body = Some(&step.body);
                    match step.body.nodes.len() {
                        1 => "a flow of 1 step".into(),
                        n => format!("a flow of {n} steps"),
                    }
                }
                NodeKind::Loop(l) => {
                    body = Some(&l.body);
                    format!("loop, up to {} times", l.max_iterations)
                }
                NodeKind::Checkpoint(_) => {
                    self.checkpoints.push(node.id.clone());
                    "checkpoint".into()
                }
            };
            self.nodes.push(NodeInfo {
                id: node.id.clone(),
                depth,
                detail,
            });
            if let Some(body) = body {
                self.graph(body, depth + 1);
            }
        }
    }
}

fn model(name: &Option<String>) -> &str {
    name.as_deref().unwrap_or("default model")
}

/// The folder a skill reference installs as: the last part of its path, or the
/// repository's name when the skill is the repository itself.
fn folder_name(source: &SkillRef) -> &str {
    let path = source.path.trim_matches('/');
    let path = if path == "." { "" } else { path };
    let from = if path.is_empty() { &source.repo } else { path };
    from.rsplit('/').next().unwrap_or(from)
}

/// Claude Code fills `${NAME}` and `${NAME:-default}` from the environment.
fn variables(servers: &[McpInfo]) -> Vec<String> {
    let names: BTreeSet<String> = servers
        .iter()
        .flat_map(|server| server.config.split("${").skip(1))
        .filter_map(|rest| rest.split_once('}'))
        .map(|(inside, _)| inside.split(":-").next().unwrap_or(inside).to_string())
        .collect();
    names.into_iter().collect()
}

fn inputs(inputs: &BTreeMap<String, flow_core::InputSpec>) -> Vec<InputInfo> {
    inputs
        .iter()
        .map(|(name, spec)| InputInfo {
            name: name.clone(),
            label: spec.label.clone().unwrap_or_else(|| name.clone()),
            kind: spec.kind,
            required: spec.required,
            default: spec.default.clone(),
        })
        .collect()
}
