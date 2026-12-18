use std::collections::HashSet;

use crate::command::tool_problem;
use crate::model::{Flow, Graph, Node, NodeKind, SplitMode, MAX_OUTPUT_NAME};
use crate::order::{layers, Cycle};
use crate::style::{style_problem, MAX_STYLES};
use crate::template::{is_id, parts, reference, Part, Ref};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ValidationError {
    #[error("{0}: a budget must be a number above zero")]
    BadBudget(String),
    #[error("node `{node}`: `{field}` must be a whole number above zero")]
    BadLimit { node: String, field: &'static str },
    #[error("the flow has no nodes")]
    EmptyFlow,
    #[error("node `{0}` has no instructions")]
    EmptyPrompt(String),
    #[error("loop `{0}` does not say when to stop")]
    EmptyGoal(String),
    #[error("two nodes are called `{0}`")]
    DuplicateId(String),
    #[error(
        "`{0}` is not a valid node id (use letters, digits, `_` and `-`; `inputs` is reserved)"
    )]
    BadId(String),
    #[error("an edge points to `{0}`, which is not a node here")]
    UnknownEdgeEnd(String),
    #[error("these nodes form a cycle: {0}")]
    Cycle(String),
    #[error("node `{node}` uses `{{{{inputs.{input}}}}}`, but the flow has no input `{input}`")]
    UnknownInput { node: String, input: String },
    #[error("node `{node}` uses the output of `{target}`, which does not exist")]
    UnknownNodeRef { node: String, target: String },
    #[error("node `{node}` uses the output of `{target}`, which is not upstream of it")]
    NotUpstream { node: String, target: String },
    #[error("node `{node}` has `{text}`; write `{{{{inputs.name}}}}` or `{{{{node.output}}}}`")]
    BadTemplate { node: String, text: String },
    #[error(
        "debate `{0}` needs 2 to 8 participants, 1 to 20 rounds, and a prompt or an incoming edge"
    )]
    BadDebate(String),
    #[error("flow step `{0}` has no steps inside")]
    BadFlowStep(String),
    #[error("loop `{0}` needs 1 to 50 iterations and at least one node in its body")]
    BadLoop(String),
    #[error("split `{0}` divides work, so it needs at least two nodes after it")]
    BadSplit(String),
    #[error("merge `{0}` has nothing to merge; connect nodes to it")]
    BadMerge(String),
    #[error(
        "output `{0}` has nothing to show; connect a step to it, or write what to show in `from`"
    )]
    EmptyOutput(String),
    #[error(
        "output `{0}` needs a plain file name in `name`, such as report.pdf, with no folder in it"
    )]
    BadOutputName(String),
    #[error("the flow carries more than {MAX_STYLES} step cards")]
    TooManyStyles,
    #[error("step card `{id}`: {why}")]
    BadStyle { id: String, why: String },
    #[error("node `{node}` is made from the step card `{style}`, which the flow does not carry")]
    UnknownStyle { node: String, style: String },
    #[error("`{0}` is not a usable MCP server name, or it is declared twice")]
    BadMcp(String),
    #[error("node `{node}` uses the MCP server `{server}`, which the flow does not declare")]
    UnknownMcp { node: String, server: String },
    #[error("tool `{name}`: {why}")]
    BadTool { name: String, why: String },
    #[error("node `{node}` uses the tool `{tool}`, which the flow does not declare")]
    UnknownTool { node: String, tool: String },
}

const MAX_PARTICIPANTS: usize = 8;
const MAX_ROUNDS: u32 = 20;
const MAX_ITERATIONS: u32 = 50;

/// Returns every problem found, not only the first.
pub fn validate(flow: &Flow) -> Result<(), Vec<ValidationError>> {
    let mut check = Check {
        flow,
        all_ids: HashSet::new(),
        errors: Vec::new(),
    };
    if flow.graph.nodes.is_empty() {
        check.errors.push(ValidationError::EmptyFlow);
    }
    check.budget("the flow", flow.meta.budget_usd);
    check.mcp_servers();
    check.tools();
    check.styles();
    check.collect_ids(&flow.graph);
    check.graph(&flow.graph, &Seen::default());

    if check.errors.is_empty() {
        Ok(())
    } else {
        Err(check.errors)
    }
}

/// What a graph can rely on when it starts.
#[derive(Default, Clone)]
struct Seen<'a> {
    /// Nodes whose output exists.
    outputs: HashSet<&'a str>,
    /// Loops we are inside, whose notes exist.
    loops: HashSet<&'a str>,
}

struct Check<'a> {
    flow: &'a Flow,
    all_ids: HashSet<&'a str>,
    errors: Vec<ValidationError>,
}

impl<'a> Check<'a> {
    fn mcp_servers(&mut self) {
        let mut names = HashSet::new();
        for server in &self.flow.meta.requires.mcp {
            if !is_id(&server.name) || !names.insert(&server.name) {
                self.errors
                    .push(ValidationError::BadMcp(server.name.clone()));
            }
        }
    }

    fn tools(&mut self) {
        let mut names = HashSet::new();
        for tool in &self.flow.meta.requires.tools {
            let why = match (names.insert(&tool.name), tool_problem(tool)) {
                (false, _) => Some("two tools have this name".to_string()),
                (true, why) => why,
            };
            if let Some(why) = why {
                self.errors.push(ValidationError::BadTool {
                    name: tool.name.clone(),
                    why,
                });
            }
        }
    }

    fn styles(&mut self) {
        let styles = &self.flow.meta.styles;
        if styles.len() > MAX_STYLES {
            self.errors.push(ValidationError::TooManyStyles);
        }
        for (id, style) in styles {
            let why = match is_id(id) {
                false => Some("the id may only use letters, digits, `_` and `-`".to_string()),
                true => style_problem(style),
            };
            if let Some(why) = why {
                self.errors.push(ValidationError::BadStyle {
                    id: id.clone(),
                    why,
                });
            }
        }
    }

    fn uses_tools(&mut self, node: &str, tools: &[String]) {
        let declared = &self.flow.meta.requires.tools;
        for tool in tools {
            if !declared.iter().any(|t| t.name == *tool) {
                self.errors.push(ValidationError::UnknownTool {
                    node: node.into(),
                    tool: tool.clone(),
                });
            }
        }
    }

    fn uses(&mut self, node: &str, servers: &[String]) {
        let declared = &self.flow.meta.requires.mcp;
        for server in servers {
            if !declared.iter().any(|s| s.name == *server) {
                self.errors.push(ValidationError::UnknownMcp {
                    node: node.into(),
                    server: server.clone(),
                });
            }
        }
    }

    fn budget(&mut self, place: &str, budget: Option<f64>) {
        if budget.is_some_and(|b| !b.is_finite() || b <= 0.0) {
            self.errors.push(ValidationError::BadBudget(place.into()));
        }
    }

    /// Ids are unique across loop bodies too, because outputs are keyed by id.
    fn collect_ids(&mut self, graph: &'a Graph) {
        for node in &graph.nodes {
            if !is_id(&node.id) || node.id == "inputs" {
                self.errors.push(ValidationError::BadId(node.id.clone()));
            }
            if !self.all_ids.insert(&node.id) {
                self.errors
                    .push(ValidationError::DuplicateId(node.id.clone()));
            }
            match &node.kind {
                NodeKind::Loop(l) => self.collect_ids(&l.body),
                NodeKind::Flow(step) => self.collect_ids(&step.body),
                _ => {}
            }
        }
    }

    /// `outer` holds what already exists when this graph starts.
    fn graph(&mut self, graph: &'a Graph, outer: &Seen<'a>) {
        let here: HashSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
        for edge in &graph.edges {
            for end in [&edge.from, &edge.to] {
                if !here.contains(end.as_str()) {
                    self.errors
                        .push(ValidationError::UnknownEdgeEnd(end.clone()));
                }
            }
        }
        if let Err(Cycle(ids)) = layers(graph) {
            self.errors.push(ValidationError::Cycle(ids.join(", ")));
        }
        for node in &graph.nodes {
            let mut seen = outer.clone();
            seen.outputs.extend(ancestors(graph, &node.id));
            self.shape(graph, node);
            self.node(node, &seen);
        }
    }

    /// Rules about how a node is connected.
    fn shape(&mut self, graph: &Graph, node: &Node) {
        let id = &node.id;
        let has_input = graph.edges.iter().any(|e| e.to == *id);
        match &node.kind {
            NodeKind::Split(s) if s.mode == SplitMode::Divide => {
                let after: HashSet<&str> = graph
                    .edges
                    .iter()
                    .filter(|e| e.from == *id)
                    .map(|e| e.to.as_str())
                    .collect();
                if after.len() < 2 {
                    self.errors.push(ValidationError::BadSplit(id.clone()));
                }
            }
            NodeKind::Merge(_) if !has_input => {
                self.errors.push(ValidationError::BadMerge(id.clone()));
            }
            NodeKind::Output(o) => {
                let says = o
                    .from
                    .as_deref()
                    .is_some_and(|text| !text.trim().is_empty());
                if !says && !has_input {
                    self.errors.push(ValidationError::EmptyOutput(id.clone()));
                }
                let plain = |name: &str| {
                    !name.trim().is_empty()
                        && name.chars().count() <= MAX_OUTPUT_NAME
                        && !name.contains(['/', '\\', ':'])
                        && !name.starts_with('.')
                        && !name.chars().any(char::is_control)
                };
                if o.name.as_deref().is_some_and(|name| !plain(name)) {
                    self.errors.push(ValidationError::BadOutputName(id.clone()));
                }
            }
            NodeKind::Debate(d) => {
                let people = (2..=MAX_PARTICIPANTS).contains(&d.participants.len());
                let rounds = (1..=MAX_ROUNDS).contains(&d.max_rounds);
                if !people || !rounds || (d.prompt.is_none() && !has_input) {
                    self.errors.push(ValidationError::BadDebate(id.clone()));
                }
            }
            _ => {}
        }
    }

    fn node(&mut self, node: &'a Node, seen: &Seen<'a>) {
        let id = &node.id;
        match &node.kind {
            NodeKind::Agent(a) => {
                if a.prompt.trim().is_empty() {
                    self.errors.push(ValidationError::EmptyPrompt(id.into()));
                }
                self.budget(&format!("node `{id}`"), a.budget_usd);
                for (field, value) in [
                    ("max_turns", a.max_turns),
                    ("timeout_minutes", a.timeout_minutes),
                    ("max_tool_calls", a.max_tool_calls),
                ] {
                    if value == Some(0) {
                        self.errors.push(ValidationError::BadLimit {
                            node: id.to_string(),
                            field,
                        });
                    }
                }
                self.uses(id, &a.mcp);
                self.uses_tools(id, &a.tools);
                if let Some(style) = a
                    .style
                    .as_ref()
                    .filter(|s| !self.flow.meta.styles.contains_key(*s))
                {
                    self.errors.push(ValidationError::UnknownStyle {
                        node: id.to_string(),
                        style: style.clone(),
                    });
                }
                self.template(id, &a.prompt, seen);
            }
            NodeKind::Split(s) => self.optional(id, &s.prompt, seen),
            NodeKind::Merge(m) => self.optional(id, &m.prompt, seen),
            NodeKind::Checkpoint(c) => self.optional(id, &c.message, seen),
            NodeKind::Output(o) => self.optional(id, &o.from, seen),
            NodeKind::Debate(d) => {
                for participant in &d.participants {
                    self.uses(id, &participant.mcp);
                }
                self.optional(id, &d.prompt, seen);
            }
            NodeKind::Flow(step) => {
                if step.body.nodes.is_empty() {
                    self.errors.push(ValidationError::BadFlowStep(id.clone()));
                }
                // The steps inside see what ran before this one, and nothing of it.
                self.graph(&step.body, seen);
            }
            NodeKind::Loop(l) => {
                if !(1..=MAX_ITERATIONS).contains(&l.max_iterations) || l.body.nodes.is_empty() {
                    self.errors.push(ValidationError::BadLoop(id.clone()));
                }
                if l.until.trim().is_empty() {
                    self.errors.push(ValidationError::EmptyGoal(id.clone()));
                }
                // The body can read the previous round and the judge's notes.
                let mut inside = seen.clone();
                inside.outputs.insert(id);
                inside.loops.insert(id);
                self.graph(&l.body, &inside);
                // The stop condition is judged after the body, so it may use it.
                inside
                    .outputs
                    .extend(l.body.nodes.iter().map(|n| n.id.as_str()));
                self.template(id, &l.until, &inside);
            }
        }
    }

    fn optional(&mut self, node: &str, text: &Option<String>, seen: &Seen) {
        if let Some(text) = text {
            self.template(node, text, seen);
        }
    }

    fn template(&mut self, node: &str, text: &str, seen: &Seen) {
        for part in parts(text) {
            let Part::Braces { whole, inner } = part else {
                continue;
            };
            let node = node.to_string();
            let error = match reference(inner) {
                Some(Ref::Input(input)) if !self.flow.meta.inputs.contains_key(&input) => {
                    ValidationError::UnknownInput { node, input }
                }
                Some(Ref::Output(target) | Ref::Feedback(target))
                    if !self.all_ids.contains(target.as_str()) =>
                {
                    ValidationError::UnknownNodeRef { node, target }
                }
                Some(Ref::Output(target)) if !seen.outputs.contains(target.as_str()) => {
                    ValidationError::NotUpstream { node, target }
                }
                Some(Ref::Feedback(target)) if !seen.loops.contains(target.as_str()) => {
                    ValidationError::NotUpstream { node, target }
                }
                None if self.looks_like_a_typo(inner) => ValidationError::BadTemplate {
                    node,
                    text: whole.into(),
                },
                _ => continue,
            };
            self.errors.push(error);
        }
    }

    fn looks_like_a_typo(&self, inner: &str) -> bool {
        let first = inner.split('.').next().unwrap_or(inner).trim();
        first == "inputs"
            || self.all_ids.contains(first)
            || self.flow.meta.inputs.contains_key(first)
    }
}

/// Every step that runs before `id` in its own graph.
pub fn ancestors<'a>(graph: &'a Graph, id: &str) -> HashSet<&'a str> {
    let mut found = HashSet::new();
    let mut todo = vec![id];
    while let Some(current) = todo.pop() {
        for edge in graph.edges.iter().filter(|e| e.to == current) {
            if found.insert(edge.from.as_str()) {
                todo.push(&edge.from);
            }
        }
    }
    found
}
