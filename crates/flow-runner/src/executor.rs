//! Runs a flow's graph. Nodes in the same step run together, and a loop runs its
//! body as a graph of its own.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use flow_core::{
    ancestors, layers, refs, render, AgentNode, CheckpointNode, DebateNode, Flow, FlowStep, Graph,
    LoopNode, MergeNode, MergeStrategy, Node, NodeKind, Ref, SplitMode, SplitNode, StepMode,
    StopRule,
};
use futures_util::future::join_all;
use serde_json::{json, Map, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::claude::{Browser, ClaudeRequest, Session};
use crate::doing::doing_now;
use crate::engine::Engine;
use crate::events::{ClaudeEvent, NodeResult};
use crate::preflight::{plan, Checkpoint, Plan, PreflightError, RunOptions};
use crate::skills::PLUGIN_NAME;

/// Less than this is no budget at all.
const NO_BUDGET: f64 = 1e-6;
/// Judges only compare answers, so the cheapest model does.
const JUDGE_MODEL: &str = "haiku";
/// How much of a node's prompt a dividing split is shown.
const WORKER_BRIEF: usize = 500;
/// The tools a step may use while it only plans.
const LOOKING: [&str; 5] = ["Read", "Glob", "Grep", "WebSearch", "WebFetch"];

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum RunEvent {
    Started(String),
    /// A loop starting a round.
    Progress {
        node: String,
        message: String,
    },
    Text {
        node: String,
        delta: String,
    },
    /// What a step asks Claude to do, with the answers it was handed filled in.
    /// A step that asks more than once says so each time.
    Given {
        node: String,
        text: String,
    },
    /// What a running step is doing: "Reading report.docx".
    Doing {
        node: String,
        doing: String,
    },
    Warning {
        node: String,
        message: String,
    },
    Finished {
        node: String,
        /// This node's own calls; nodes inside a loop report their own.
        cost_usd: f64,
        input_tokens: u64,
        output_tokens: u64,
        output: String,
    },
    Failed {
        node: String,
        error: String,
    },
    Skipped(String),
    /// A step whose result was taken from an earlier run. `Finished` follows.
    Kept(String),
    /// What a finished step looked like, so a later run can tell whether it
    /// still does. Sent just before its `Finished`.
    Fingerprint {
        node: String,
        fingerprint: String,
        parts: BTreeMap<String, String>,
    },
    /// News of a helper a step started. `id` names the helper within the step.
    Helper {
        node: String,
        id: String,
        news: HelperNews,
    },
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum HelperNews {
    Started {
        name: String,
        task: String,
    },
    Doing {
        doing: String,
    },
    /// A later one for the same helper has a fuller answer.
    Ended {
        ok: bool,
        answer: String,
    },
}

#[derive(Debug, Default)]
pub struct RunReport {
    pub outputs: BTreeMap<String, String>,
    pub cost_usd: f64,
    pub failed: Vec<(String, String)>,
    pub skipped: Vec<String>,
}

/// Runs the flow step by step. A failed node skips what depends on it, and the
/// other branches continue.
pub async fn run_flow<E: Engine>(
    flow: &Flow,
    engine: Arc<E>,
    opts: RunOptions,
    events: UnboundedSender<RunEvent>,
) -> Result<RunReport, PreflightError> {
    let plan = plan(flow, &opts)?;
    let runner = Runner {
        flow,
        plan,
        engine,
        opts,
        events,
    };
    Ok(runner
        .graph(&flow.graph, Scope::default(), flow.meta.budget_usd)
        .await)
}

/// FNV-1a: small, and the same from one build to the next, which the standard
/// library's hasher does not promise.
fn fnv(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// What the nodes that already ran have left behind.
#[derive(Debug, Default, Clone)]
struct Scope {
    outputs: BTreeMap<String, String>,
    /// Split node, then worker node, then what that worker was assigned.
    parts: BTreeMap<String, BTreeMap<String, String>>,
    /// Loop node, then the judge's notes on its last round.
    feedback: BTreeMap<String, String>,
}

impl Scope {
    /// The outputs as one node sees them: only its own part of a divided task.
    fn seen_by(&self, node: &str) -> Scope {
        let mut scope = self.clone();
        for (split, parts) in &self.parts {
            if let Some(part) = parts.get(node) {
                scope.outputs.insert(split.clone(), part.clone());
            }
        }
        scope
    }
}

/// What one node may still spend, and what it has used.
struct Meter {
    limit: Option<f64>,
    spent: f64,
    /// Spent by this node's own calls, not by nodes inside it.
    own_cost: f64,
    input_tokens: u64,
    output_tokens: u64,
}

impl Meter {
    fn left(&self) -> Option<f64> {
        self.limit.map(|limit| limit - self.spent)
    }
}

struct Done {
    text: String,
    parts: Option<BTreeMap<String, String>>,
}

impl From<String> for Done {
    fn from(text: String) -> Self {
        Done { text, parts: None }
    }
}

/// One call to Claude, as a node describes it.
#[derive(Default)]
struct Call<'a> {
    prompt: String,
    model: Option<String>,
    effort: Option<String>,
    skills: &'a [String],
    mcp: &'a [String],
    /// Of those, the apps whose data it may change.
    may_change: &'a [String],
    /// A call with a schema is a judge or a splitter, and gets no tools.
    schema: Option<Value>,
    session: Session,
    /// What the session had cost before this call.
    spent_before: f64,
    /// Whether the answer is shown as it arrives.
    stream: bool,
    budget_usd: Option<f64>,
    mode: StepMode,
    browser: Browser,
    helpers: bool,
}

struct Runner<'f, E> {
    flow: &'f Flow,
    plan: Plan,
    engine: Arc<E>,
    opts: RunOptions,
    events: UnboundedSender<RunEvent>,
}

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

impl<E: Engine> Runner<'_, E> {
    fn send(&self, event: RunEvent) {
        // Nobody listening is not a reason to stop the run.
        let _ = self.events.send(event);
    }

    fn given(&self, node: &str, text: &str) {
        self.send(RunEvent::Given {
            node: node.into(),
            text: text.into(),
        });
    }

    fn text(&self, node: &str, delta: impl Into<String>) {
        self.send(RunEvent::Text {
            node: node.into(),
            delta: delta.into(),
        });
    }

    fn warn(&self, node: &str, message: impl Into<String>) {
        self.send(RunEvent::Warning {
            node: node.into(),
            message: message.into(),
        });
    }

    /// Boxed because a loop node runs a graph from inside a graph.
    fn graph<'a>(
        &'a self,
        graph: &'a Graph,
        mut scope: Scope,
        budget: Option<f64>,
    ) -> Boxed<'a, RunReport> {
        Box::pin(async move {
            let mut report = RunReport::default();
            let mut dead: HashSet<String> = HashSet::new();

            // Validation has passed, so there is no cycle left to report.
            for step in layers(graph).unwrap_or_default() {
                let (skipped, ready): (Vec<_>, Vec<_>) = step.into_iter().partition(|id| {
                    graph
                        .edges
                        .iter()
                        .any(|e| e.to == *id && dead.contains(&e.from))
                });
                for id in skipped {
                    self.send(RunEvent::Skipped(id.clone()));
                    dead.insert(id.clone());
                    report.skipped.push(id);
                }

                // What is left of the budget is shared by the nodes about to start.
                let share =
                    budget.map(|total| (total - report.cost_usd) / ready.len().max(1) as f64);
                let nodes: Vec<&Node> = ready
                    .iter()
                    .filter_map(|id| graph.nodes.iter().find(|n| n.id == *id))
                    .collect();
                let running: Vec<_> = nodes
                    .iter()
                    .map(|node| self.node(graph, node, &scope, share))
                    .collect();
                let outcomes = join_all(running).await;

                for (node, (result, spent)) in nodes.into_iter().zip(outcomes) {
                    let id = node.id.clone();
                    report.cost_usd += spent;
                    match result {
                        Ok(done) => {
                            if let Some(parts) = done.parts {
                                scope.parts.insert(id.clone(), parts);
                            }
                            scope.outputs.insert(id.clone(), done.text.clone());
                            report.outputs.insert(id, done.text);
                        }
                        Err(error) => {
                            dead.insert(id.clone());
                            report.failed.push((id, error));
                        }
                    }
                }
            }
            report
        })
    }

    /// Runs one node and reports it. Returns its result and what it spent.
    async fn node(
        &self,
        graph: &Graph,
        node: &Node,
        scope: &Scope,
        budget: Option<f64>,
    ) -> (Result<Done, String>, f64) {
        let id = node.id.as_str();
        let mut meter = Meter {
            limit: budget,
            spent: 0.0,
            own_cost: 0.0,
            input_tokens: 0,
            output_tokens: 0,
        };
        let scope = scope.seen_by(id);

        // Only the flow's own steps are kept between runs, a Repeat or a flow
        // step as a whole. A pause asks a person, so it asks again.
        let kept_between_runs =
            std::ptr::eq(graph, &self.flow.graph) && !matches!(node.kind, NodeKind::Checkpoint(_));
        let fingerprint = kept_between_runs.then(|| self.fingerprint(graph, node, &scope));
        if let Some(ready) = fingerprint
            .as_ref()
            .and_then(|now| self.opts.ready.get(id).filter(|r| r.fingerprint == *now))
        {
            self.send(RunEvent::Kept(id.into()));
            let done = Done {
                text: ready.output.clone(),
                parts: (!ready.parts.is_empty()).then(|| ready.parts.clone()),
            };
            self.finished(id, &done, fingerprint, &meter);
            return (Ok(done), 0.0);
        }

        // A loop announces its rounds instead, so its body can speak for itself.
        if !matches!(node.kind, NodeKind::Loop(_) | NodeKind::Flow(_)) {
            self.send(RunEvent::Started(id.into()));
        }

        let result = match &node.kind {
            NodeKind::Agent(agent) => self.agent(id, agent, &scope, &mut meter).await,
            NodeKind::Split(split) => self.split(graph, id, split, &scope, &mut meter).await,
            NodeKind::Merge(merge) => self.merge(graph, id, merge, &scope, &mut meter).await,
            NodeKind::Debate(debate) => self.debate(graph, id, debate, &scope, &mut meter).await,
            NodeKind::Loop(looped) => self.looped(id, looped, &scope, &mut meter).await,
            NodeKind::Flow(step) => self.flow_step(id, step, &scope, &mut meter).await,
            NodeKind::Checkpoint(point) => self.checkpoint(graph, id, point, &scope).await,
        };

        match &result {
            Ok(done) => self.finished(id, done, fingerprint, &meter),
            Err(error) => self.send(RunEvent::Failed {
                node: id.into(),
                error: error.clone(),
            }),
        }
        (result, meter.spent)
    }

    fn finished(&self, node: &str, done: &Done, fingerprint: Option<String>, meter: &Meter) {
        if let Some(fingerprint) = fingerprint {
            self.send(RunEvent::Fingerprint {
                node: node.into(),
                fingerprint,
                parts: done.parts.clone().unwrap_or_default(),
            });
        }
        self.send(RunEvent::Finished {
            node: node.into(),
            cost_usd: meter.own_cost,
            input_tokens: meter.input_tokens,
            output_tokens: meter.output_tokens,
            output: done.text.clone(),
        });
    }

    /// Everything that decides what a step answers, in a few letters: the step
    /// as written, the answers before it, and how the run is set up. Files in
    /// the folder are not looked at.
    fn fingerprint(&self, graph: &Graph, node: &Node, scope: &Scope) -> String {
        let before = ancestors(graph, &node.id);
        let answers: BTreeMap<&str, &String> = scope
            .outputs
            .iter()
            .filter(|(id, _)| before.contains(id.as_str()))
            .map(|(id, text)| (id.as_str(), text))
            .collect();
        let into: BTreeSet<&str> = graph
            .edges
            .iter()
            .filter(|edge| edge.to == node.id)
            .map(|edge| edge.from.as_str())
            .collect();
        let meta = &self.flow.meta;
        let seen = json!({
            "step": serde_yaml_ng::to_string(node).ok(),
            "after": into,
            "answers": answers,
            "inputs": self.plan.inputs,
            "permissions": meta.permissions,
            "connectors": meta
                .requires
                .mcp
                .iter()
                .map(|server| (&server.name, &server.config))
                .collect::<Vec<_>>(),
            "folder": self.opts.workdir,
            "user_settings": self.opts.user_settings,
        });
        fnv(&seen.to_string())
    }

    /// The one place that talks to Claude.
    async fn call(
        &self,
        node: &str,
        meter: &mut Meter,
        call: Call<'_>,
    ) -> Result<NodeResult, String> {
        if meter.left().is_some_and(|left| left < NO_BUDGET) {
            return Err("the budget is used up".into());
        }
        // A judge is asked about the step, which is not what the step was asked.
        if call.schema.is_none() {
            self.given(node, &call.prompt);
        }
        let skills = call.skills.to_vec();
        let servers: Map<String, Value> = self
            .flow
            .meta
            .requires
            .mcp
            .iter()
            .filter(|server| call.mcp.contains(&server.name))
            .map(|server| {
                let writer = call
                    .may_change
                    .contains(&server.name)
                    .then(|| self.opts.writers.get(&server.name))
                    .flatten();
                let config = writer.or_else(|| self.opts.connectors.get(&server.name));
                (
                    server.name.clone(),
                    config.unwrap_or(&server.config).clone(),
                )
            })
            .collect();
        let permissions = &self.flow.meta.permissions;
        let request = ClaudeRequest {
            prompt: call.prompt,
            model: call.model,
            effort: call.effort,
            plugin_dir: self
                .plan
                .plugins
                .get(&skills)
                .map(|plugin| plugin.path().to_path_buf()),
            skills: skills
                .iter()
                .map(|skill| format!("{PLUGIN_NAME}:{skill}"))
                .collect(),
            permissions: match call.schema {
                Some(_) => Vec::new(),
                // Planning must not change anything.
                None if call.mode == StepMode::Plan => permissions
                    .iter()
                    .filter(|p| LOOKING.contains(&p.split('(').next().unwrap_or(p)))
                    .cloned()
                    .collect(),
                None => permissions.clone(),
            },
            mcp_allow: servers.keys().cloned().collect(),
            mode: call.mode,
            browser: call.browser,
            helpers: call.helpers,
            max_budget_usd: match (call.budget_usd, meter.left()) {
                (Some(own), Some(left)) => Some(own.min(left)),
                (own, left) => own.or(left),
            },
            user_settings: self.opts.user_settings,
            // A judge or a split has nothing to learn and nothing to be told.
            hooked: self.opts.hooked.clone().filter(|_| call.schema.is_none()),
            restricted: false,
            cwd: self.opts.workdir.clone(),
            timeout: self.opts.timeout,
            session: call.session,
            json_schema: call.schema.map(|schema| schema.to_string()),
            mcp_config: (!servers.is_empty()).then(|| json!({ "mcpServers": servers }).to_string()),
        };

        let (sender, mut receiver) = unbounded_channel();
        let stream = call.stream;
        let forward = async {
            while let Some(event) = receiver.recv().await {
                let (id, news) = match event {
                    ClaudeEvent::TextDelta(delta) if stream => {
                        self.text(node, delta);
                        continue;
                    }
                    ClaudeEvent::ToolUse { name, input } => {
                        if let Some(doing) = doing_now(&name, &input) {
                            let node = node.into();
                            self.send(RunEvent::Doing { node, doing });
                        }
                        continue;
                    }
                    ClaudeEvent::HelperStarted { id, name, task } => {
                        (id, HelperNews::Started { name, task })
                    }
                    ClaudeEvent::HelperDoing { id, doing } => (id, HelperNews::Doing { doing }),
                    ClaudeEvent::HelperEnded { id, ok, answer } => {
                        (id, HelperNews::Ended { ok, answer })
                    }
                    _ => continue,
                };
                self.send(RunEvent::Helper {
                    node: node.into(),
                    id,
                    news,
                });
            }
        };
        let (result, ()) = tokio::join!(self.engine.run(request, sender), forward);
        let result = result.map_err(|e| e.to_string())?;

        // A resumed session reports its running total, not this call's cost.
        let cost = if result.cost_usd >= call.spent_before {
            result.cost_usd - call.spent_before
        } else {
            result.cost_usd
        };
        meter.spent += cost;
        meter.own_cost += cost;
        meter.input_tokens += result.input_tokens;
        meter.output_tokens += result.output_tokens;

        // Claude reports success even when a tool it wanted was blocked.
        for tool in result.denials.iter().collect::<BTreeSet<_>>() {
            self.warn(
                node,
                format!("{tool} was blocked; add it to the flow's permissions if needed"),
            );
        }
        if result.is_error {
            return Err(match result.subtype.as_str() {
                "error_max_budget_usd" => "went over its budget".into(),
                _ if !result.text.is_empty() => result.text,
                subtype => subtype.into(),
            });
        }
        Ok(result)
    }

    fn render(&self, template: &str, scope: &Scope) -> Result<String, String> {
        render(template, &self.plan.inputs, &scope.outputs, &scope.feedback)
            .map_err(|e| e.to_string())
    }

    /// What a dividing split is told about one of its workers.
    fn brief(&self, node: &Node, preview: &Scope) -> String {
        let about = match &node.kind {
            NodeKind::Agent(a) => self
                .render(&a.prompt, preview)
                .unwrap_or_else(|_| a.prompt.clone()),
            NodeKind::Debate(_) => "a debate".into(),
            NodeKind::Loop(_) => "a repeated step".into(),
            NodeKind::Flow(step) => match step.description.is_empty() {
                true => "a flow of steps".into(),
                false => step.description.clone(),
            },
            _ => "a step".into(),
        };
        let about: String = about.chars().take(WORKER_BRIEF).collect();
        format!("- {}: {about}", node.id)
    }

    /// The outputs of the nodes pointing at `id`, in the order of the file.
    fn results(&self, graph: &Graph, id: &str, scope: &Scope) -> Vec<(String, String)> {
        graph
            .nodes
            .iter()
            .filter(|n| graph.edges.iter().any(|e| e.from == n.id && e.to == id))
            .filter_map(|n| Some((n.id.clone(), scope.outputs.get(&n.id)?.clone())))
            .collect()
    }

    /// A node's own prompt, followed by its input unless the prompt already
    /// says where outputs go.
    fn task(
        &self,
        prompt: &Option<String>,
        graph: &Graph,
        id: &str,
        scope: &Scope,
    ) -> Result<String, String> {
        let input = joined(&self.results(graph, id, scope));
        let Some(prompt) = prompt else {
            return Ok(input);
        };
        let text = self.render(prompt, scope)?;
        Ok(if places_outputs(prompt) || input.is_empty() {
            text
        } else {
            format!("{text}\n\n{input}")
        })
    }

    async fn agent(
        &self,
        id: &str,
        agent: &AgentNode,
        scope: &Scope,
        meter: &mut Meter,
    ) -> Result<Done, String> {
        if agent.mode == StepMode::Plan {
            return self.planned(id, agent, scope, meter).await;
        }
        let call = Call {
            prompt: self.render(&agent.prompt, scope)?,
            model: agent.model.clone(),
            effort: agent.effort.clone(),
            skills: &agent.skills,
            mcp: &agent.mcp,
            may_change: &agent.may_change,
            stream: true,
            budget_usd: agent.budget_usd,
            mode: agent.mode,
            browser: browser(agent.browser, Browser::Full),
            helpers: agent.helpers,
            ..Default::default()
        };
        Ok(self.call(id, meter, call).await?.text.into())
    }

    /// A step in plan mode: it looks and says what it will do, a person
    /// approves or changes that, and the same conversation then does it.
    async fn planned(
        &self,
        id: &str,
        agent: &AgentNode,
        scope: &Scope,
        meter: &mut Meter,
    ) -> Result<Done, String> {
        let task = self.render(&agent.prompt, scope)?;
        let session = uuid::Uuid::new_v4().to_string();
        let call = Call {
            prompt: format!(
                "Do not carry out the task below yet. Look at whatever you need to, then reply \
                 with a short numbered plan of what you will do. A person will check it first.\n\n\
                 Task:\n{task}"
            ),
            model: agent.model.clone(),
            effort: agent.effort.clone(),
            skills: &agent.skills,
            session: Session::New(session.clone()),
            stream: true,
            budget_usd: agent.budget_usd,
            mode: StepMode::Plan,
            browser: browser(agent.browser, Browser::Look),
            ..Default::default()
        };
        let drafted = self.call(id, meter, call).await?;

        // Preflight has already refused a plan nobody can approve.
        let approver = self
            .opts
            .approve
            .as_ref()
            .ok_or("nobody can approve this")?;
        let plan = approver
            .ask(Checkpoint {
                node: id.into(),
                message: format!(
                    "Check Claude's plan for `{id}`. Change it if you like, then approve it."
                ),
                input: drafted.text,
                plan: true,
            })
            .await
            .ok_or("the plan was rejected")?;
        self.text(id, "\n[plan approved]\n");

        let call = Call {
            prompt: format!(
                "The plan was approved. Carry it out now and reply with the result of the task \
                 only.\n\nApproved plan:\n{plan}"
            ),
            model: agent.model.clone(),
            effort: agent.effort.clone(),
            skills: &agent.skills,
            mcp: &agent.mcp,
            may_change: &agent.may_change,
            session: Session::Resume(session),
            spent_before: drafted.cost_usd,
            stream: true,
            budget_usd: agent.budget_usd,
            browser: browser(agent.browser, Browser::Full),
            helpers: agent.helpers,
            ..Default::default()
        };
        Ok(self.call(id, meter, call).await?.text.into())
    }

    async fn split(
        &self,
        graph: &Graph,
        id: &str,
        split: &SplitNode,
        scope: &Scope,
        meter: &mut Meter,
    ) -> Result<Done, String> {
        let task = self.task(&split.prompt, graph, id, scope)?;
        if split.mode == SplitMode::Same {
            return Ok(task.into());
        }

        let workers: Vec<&Node> = graph
            .nodes
            .iter()
            .filter(|n| graph.edges.iter().any(|e| e.from == id && e.to == n.id))
            .collect();
        let mut preview = scope.clone();
        preview.outputs.insert(id.into(), "[its assignment]".into());
        let briefs: Vec<String> = workers.iter().map(|n| self.brief(n, &preview)).collect();
        let names: Vec<&str> = workers.iter().map(|n| n.id.as_str()).collect();
        // What it was given is the task, not the words that ask for it to be shared.
        self.given(id, &task);
        let call = Call {
            prompt: format!(
                "Divide the task below between these workers, so that together they complete it \
                 without overlapping. Do not do the task yourself: write each worker's \
                 assignment as instructions that make sense on their own.\n\nWorkers:\n{}\n\n\
                 Task:\n{task}",
                briefs.join("\n")
            ),
            model: split.model.clone(),
            effort: split.effort.clone(),
            schema: Some(object_of_texts(&names)),
            ..Default::default()
        };
        let answer = structured(&self.call(id, meter, call).await?)?;

        let mut parts = BTreeMap::new();
        for name in &names {
            let part = answer[*name]
                .as_str()
                .ok_or_else(|| format!("the split gave `{name}` nothing to do"))?;
            parts.insert(name.to_string(), part.to_string());
        }
        let listed: Vec<(String, String)> = parts.clone().into_iter().collect();
        let text = headed(&listed);
        self.text(id, text.clone());
        Ok(Done {
            text,
            parts: Some(parts),
        })
    }

    async fn merge(
        &self,
        graph: &Graph,
        id: &str,
        merge: &MergeNode,
        scope: &Scope,
        meter: &mut Meter,
    ) -> Result<Done, String> {
        let mut prompt = match merge.strategy {
            MergeStrategy::Combine => {
                "Combine the results below into one answer. Keep everything useful, remove \
                 repetition and resolve contradictions."
            }
            MergeStrategy::PickBest => {
                "Pick the best of the results below. Reply with that result in full, unchanged, \
                 and nothing else."
            }
            MergeStrategy::Vote => {
                "The results below answer the same question. Reply with the answer that most of \
                 them agree on. If there is no majority, reply with the best supported one."
            }
        }
        .to_string();
        if let Some(extra) = &merge.prompt {
            prompt = format!("{prompt}\n\n{}", self.render(extra, scope)?);
        }
        if !merge.prompt.as_deref().is_some_and(places_outputs) {
            let results = headed(&self.results(graph, id, scope));
            prompt = format!("{prompt}\n\n{results}");
        }
        let call = Call {
            prompt,
            model: merge.model.clone(),
            effort: merge.effort.clone(),
            stream: true,
            ..Default::default()
        };
        Ok(self.call(id, meter, call).await?.text.into())
    }

    /// Participants take turns, each in a conversation of its own, until a judge
    /// finds they agree or the rounds run out.
    async fn debate(
        &self,
        graph: &Graph,
        id: &str,
        debate: &DebateNode,
        scope: &Scope,
        meter: &mut Meter,
    ) -> Result<Done, String> {
        let topic = self.task(&debate.prompt, graph, id, scope)?;
        let people = &debate.participants;
        let names: Vec<String> = people
            .iter()
            .enumerate()
            .map(|(i, p)| {
                p.role
                    .clone()
                    .unwrap_or_else(|| format!("Participant {}", i + 1))
            })
            .collect();
        let sessions: Vec<String> = people
            .iter()
            .map(|_| uuid::Uuid::new_v4().to_string())
            .collect();
        let mut totals = vec![0.0; people.len()];
        let mut latest: Vec<Option<String>> = vec![None; people.len()];
        let by_rounds = debate.stop == StopRule::Rounds;
        let mut conclusion = String::new();
        let mut agreed = false;

        for round in 1..=debate.max_rounds {
            for (i, person) in people.iter().enumerate() {
                let others: Vec<(String, String)> = (0..people.len())
                    .filter(|j| *j != i)
                    .filter_map(|j| Some((names[j].clone(), latest[j].clone()?)))
                    .collect();
                let others = headed(&others);
                let prompt = if round == 1 {
                    let mut prompt = format!(
                        "You are {} in a debate. Give your own view on the topic. Be concrete \
                         and brief.\n\nTopic:\n{topic}",
                        names[i]
                    );
                    if !others.is_empty() {
                        prompt = format!("{prompt}\n\nSaid so far:\n{others}");
                    }
                    prompt
                } else {
                    format!(
                        "The others answered:\n{others}\n\nSay where you agree, where you still \
                         disagree and why, then give your current best answer."
                    )
                };
                let model = person.model.as_deref().unwrap_or("default model");
                self.text(id, format!("\n[round {round}: {} ({model})]\n", names[i]));
                let call = Call {
                    prompt,
                    model: person.model.clone(),
                    effort: person.effort.clone(),
                    skills: &person.skills,
                    mcp: &person.mcp,
                    session: match round {
                        1 => Session::New(sessions[i].clone()),
                        _ => Session::Resume(sessions[i].clone()),
                    },
                    spent_before: totals[i],
                    stream: true,
                    ..Default::default()
                };
                let result = self.call(id, meter, call).await?;
                totals[i] = result.cost_usd;
                latest[i] = Some(result.text);
            }

            if by_rounds && round < debate.max_rounds {
                continue;
            }
            let answers: Vec<(String, String)> = names
                .iter()
                .cloned()
                .zip(latest.iter().flatten().cloned())
                .collect();
            let call = Call {
                prompt: format!(
                    "Topic:\n{topic}\n\nThe latest answer from each participant:\n{}\n\nDo they \
                     agree on the substance? Give the conclusion: what they agree on, or else the \
                     best supported answer with the open disagreement noted.",
                    headed(&answers)
                ),
                model: Some(judge(&debate.judge_model)),
                schema: Some(json!({
                    "type": "object",
                    "properties": {
                        "agreed": { "type": "boolean" },
                        "conclusion": { "type": "string" },
                    },
                    "required": ["agreed", "conclusion"],
                })),
                ..Default::default()
            };
            let verdict = structured(&self.call(id, meter, call).await?)?;
            agreed = verdict["agreed"].as_bool().unwrap_or(false);
            conclusion = verdict["conclusion"]
                .as_str()
                .ok_or("the judge gave no conclusion")?
                .to_string();
            if agreed && !by_rounds {
                break;
            }
        }

        if !agreed && !by_rounds {
            self.warn(
                id,
                format!("no agreement after {} rounds", debate.max_rounds),
            );
        }
        self.text(id, format!("\n[conclusion]\n{conclusion}"));
        Ok(conclusion.into())
    }

    /// Runs the steps inside once. It announces progress rather than starting, as
    /// a loop does, so its own steps speak for it.
    async fn flow_step(
        &self,
        id: &str,
        step: &FlowStep,
        scope: &Scope,
        meter: &mut Meter,
    ) -> Result<Done, String> {
        self.send(RunEvent::Progress {
            node: id.into(),
            message: "working through the steps inside".into(),
        });
        let report = self.graph(&step.body, scope.clone(), meter.left()).await;
        meter.spent += report.cost_usd;
        if let Some((node, why)) = report.failed.first() {
            return Err(format!("`{node}` failed inside the flow: {why}"));
        }
        Ok(answer_of(&step.body, &report.outputs).into())
    }

    /// Runs the body again and again, handing each round the last result and the
    /// judge's notes, until the condition is met.
    async fn looped(
        &self,
        id: &str,
        looped: &LoopNode,
        scope: &Scope,
        meter: &mut Meter,
    ) -> Result<Done, String> {
        let mut previous = String::new();
        let mut notes = String::new();

        for round in 1..=looped.max_iterations {
            self.send(RunEvent::Progress {
                node: id.into(),
                message: format!("round {round} of up to {}", looped.max_iterations),
            });
            let mut inside = scope.clone();
            inside.outputs.insert(id.into(), previous.clone());
            inside.feedback.insert(id.into(), notes.clone());

            let report = self.graph(&looped.body, inside.clone(), meter.left()).await;
            meter.spent += report.cost_usd;
            if let Some((node, why)) = report.failed.first() {
                return Err(format!("`{node}` failed inside the loop: {why}"));
            }

            // The round's result is whatever nothing else in the body consumes.
            let result = answer_of(&looped.body, &report.outputs);

            inside.outputs.extend(report.outputs);
            let condition = self.render(&looped.until, &inside)?;
            let call = Call {
                prompt: format!(
                    "Condition: {condition}\n\nResult:\n{result}\n\nDoes the result meet the \
                     condition? Give a short reason that says what to improve if it does not."
                ),
                model: Some(judge(&looped.judge_model)),
                schema: Some(json!({
                    "type": "object",
                    "properties": {
                        "done": { "type": "boolean" },
                        "reason": { "type": "string" },
                    },
                    "required": ["done", "reason"],
                })),
                ..Default::default()
            };
            let verdict = structured(&self.call(id, meter, call).await?)?;
            previous = result;
            notes = verdict["reason"].as_str().unwrap_or_default().to_string();
            if verdict["done"].as_bool().unwrap_or(false) {
                return Ok(previous.into());
            }
        }

        self.warn(
            id,
            format!(
                "stopped after {} rounds without meeting the condition",
                looped.max_iterations
            ),
        );
        Ok(previous.into())
    }

    async fn checkpoint(
        &self,
        graph: &Graph,
        id: &str,
        point: &CheckpointNode,
        scope: &Scope,
    ) -> Result<Done, String> {
        let message = match &point.message {
            Some(message) => self.render(message, scope)?,
            None => "Continue?".into(),
        };
        // Preflight has already refused a checkpoint nobody can answer.
        let approver = self
            .opts
            .approve
            .as_ref()
            .ok_or("nobody can approve this")?;
        let answer = approver.ask(Checkpoint {
            node: id.into(),
            message,
            input: joined(&self.results(graph, id, scope)),
            plan: false,
        });
        match answer.await {
            Some(text) => Ok(text.into()),
            None => Err("rejected at the checkpoint".into()),
        }
    }
}

fn browser(wanted: bool, how: Browser) -> Browser {
    match wanted {
        true => how,
        false => Browser::Off,
    }
}

fn judge(model: &Option<String>) -> String {
    model.clone().unwrap_or_else(|| JUDGE_MODEL.into())
}

fn places_outputs(template: &str) -> bool {
    refs(template).iter().any(|r| matches!(r, Ref::Output(_)))
}

fn headed(results: &[(String, String)]) -> String {
    results
        .iter()
        .map(|(name, text)| format!("## {name}\n{text}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// One result is passed on as it is; several are told apart by a heading.
/// What a graph inside a step answered: whatever nothing else in it reads.
fn answer_of(body: &Graph, outputs: &BTreeMap<String, String>) -> String {
    let ends: Vec<(String, String)> = body
        .nodes
        .iter()
        .filter(|n| !body.edges.iter().any(|e| e.from == n.id))
        .filter_map(|n| Some((n.id.clone(), outputs.get(&n.id)?.clone())))
        .collect();
    joined(&ends)
}

fn joined(results: &[(String, String)]) -> String {
    match results {
        [(_, only)] => only.clone(),
        many => headed(many),
    }
}

/// The schema of an object that must have a text for every one of these names.
fn object_of_texts(names: &[&str]) -> Value {
    let properties: Map<String, Value> = names
        .iter()
        .map(|name| (name.to_string(), json!({ "type": "string" })))
        .collect();
    json!({ "type": "object", "properties": properties, "required": names })
}

fn structured(result: &NodeResult) -> Result<Value, String> {
    result
        .structured
        .clone()
        .or_else(|| serde_json::from_str(&result.text).ok())
        .ok_or_else(|| "claude did not answer in the expected format".into())
}
