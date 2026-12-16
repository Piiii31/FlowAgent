//! The agent loop: ask the model, run the tools it asks for, tell it what came
//! of them, and go on until it answers in words. The rules of a Claude step
//! hold here too: only the tools the flow allows, files kept in the folder,
//! tool results taken as information and never as orders.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use flow_core::StepMode;
use flow_runner::{
    split_model, ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult, Provider, RateLimit,
    Reach, Session, NODE_ROLE,
};
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedSender;

use crate::mcp::Pool;
use crate::memory::Memory;
use crate::permit::{Rules, Verdict};
use crate::price::Prices;
use crate::repair::{repair_json, written_calls};
use crate::tools::{self, BUILT_IN};
use crate::wire::{self, Ask, Call, Turn, Usage, WireError};

/// The most turns a step takes when nothing says fewer.
const MOST_TURNS: u32 = 100;
/// Characters a token is counted as, when the server does not say.
const CHARS_PER_TOKEN: usize = 4;
/// What is left of an old tool result.
const REMOVED: &str = "[an earlier result was removed to save space]";
/// How many of the latest messages keep their tool results whole.
const KEEP_WHOLE: usize = 8;

/// Looks up the key a provider needs. The key is never kept here.
pub type Keys = Arc<dyn Fn(Provider) -> Option<String> + Send + Sync>;

/// The agent for every provider that is a server: Ollama, LM Studio, OpenAI and
/// the rest.
#[derive(Clone)]
pub struct AgentEngine {
    pub keys: Keys,
    /// Where a provider is, when it is not where it usually is.
    pub addresses: HashMap<Provider, String>,
    pub prices: Prices,
    /// Where conversations are kept, so that a step can go on after a stop.
    pub memory: Option<Memory>,
    /// How much a model can read at once, in tokens. Old tool results are
    /// shrunk to stay under it.
    pub context_tokens: usize,
}

impl AgentEngine {
    pub fn new(keys: Keys) -> Self {
        Self {
            keys,
            addresses: HashMap::new(),
            prices: Prices::default(),
            memory: None,
            context_tokens: 32_000,
        }
    }

    fn address(&self, provider: Provider) -> Option<String> {
        self.addresses
            .get(&provider)
            .cloned()
            .or_else(|| provider.address().map(str::to_string))
    }
}

/// Stops the blocking part of a call when the step is stopped or runs out of time.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn failed(subtype: &str, text: impl Into<String>) -> NodeResult {
    NodeResult {
        subtype: subtype.into(),
        is_error: true,
        text: text.into(),
        ..Default::default()
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

impl Engine for AgentEngine {
    async fn run(
        &self,
        req: ClaudeRequest,
        events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        let limit = req.timeout;
        let work = self.work(req, events);
        match limit {
            Some(limit) => tokio::time::timeout(limit, work)
                .await
                .map_err(|_| EngineError::Timeout(limit))?,
            None => work.await,
        }
    }
}

/// What the loop needs once a call is understood.
struct Setup {
    provider: Provider,
    model: String,
    address: String,
    key: Option<String>,
}

impl AgentEngine {
    fn setup(&self, req: &ClaudeRequest) -> Result<Setup, String> {
        let target = split_model(req.model.as_deref());
        let provider = target.provider;
        if provider.reach() != Reach::Server {
            return Err(format!(
                "{} is not a server FlowAgent can talk to by itself",
                provider.id()
            ));
        }
        let model = target.model.ok_or_else(|| {
            format!(
                "Choose a model for {}, such as {}:model-name.",
                provider.id(),
                provider.id()
            )
        })?;
        let key = (self.keys)(provider).filter(|key| !key.trim().is_empty());
        if provider.needs_key() && key.is_none() {
            return Err(format!(
                "There is no API key for {}. Add one in Settings, under Other models.",
                provider.id()
            ));
        }
        let address = self
            .address(provider)
            .ok_or_else(|| "there is no address for this provider".to_string())?;
        Ok(Setup {
            provider,
            model,
            address,
            key,
        })
    }

    async fn work(
        &self,
        req: ClaudeRequest,
        events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        let setup = match self.setup(&req) {
            Ok(setup) => setup,
            Err(text) => return Ok(failed("error_during_execution", text)),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let _guard = StopOnDrop(stop.clone());

        let allowed: Vec<String> = servers_of(req.mcp_config.as_deref())
            .into_iter()
            .filter(|name| req.mcp_allow.contains(name))
            .collect();
        let rules = Rules::new(
            &req.permissions,
            req.mode,
            req.restricted,
            &req.cwd,
            &allowed,
        );
        let (pool, problems) = if req.json_schema.is_some() {
            (Pool::default(), Vec::new())
        } else {
            Pool::start(req.mcp_config.as_deref(), &req.cwd).await
        };
        let mut definitions = if req.json_schema.is_some() {
            Vec::new()
        } else {
            tools::definitions(&rules)
        };
        definitions.extend(pool.definitions(&rules));
        let known: Vec<String> = definitions
            .iter()
            .filter_map(|tool| tool["function"]["name"].as_str().map(str::to_string))
            .collect();

        let session = match &req.session {
            Session::New(id) | Session::Resume(id) => Some(id.clone()),
            Session::None => None,
        };
        let mut messages = match (&req.session, &self.memory, &session) {
            (Session::Resume(_), Some(memory), Some(id)) => memory.load(id),
            _ => None,
        }
        .unwrap_or_else(|| vec![json!({ "role": "system", "content": self.system(&req, &setup, &known, &problems) })]);
        messages.push(json!({ "role": "user", "content": req.prompt }));
        if let Some(id) = &session {
            let _ = events.send(ClaudeEvent::Init {
                session_id: id.clone(),
            });
        }

        let max_turns = req.max_turns.unwrap_or(MOST_TURNS);
        let mut total = Usage::default();
        let mut cost = 0.0;
        let mut denials = Vec::new();
        let mut mended = false;
        for _ in 0..max_turns {
            shrink(&mut messages, self.context_tokens * CHARS_PER_TOKEN);
            let sent: usize = messages.iter().map(|m| m.to_string().len()).sum();
            let answer = ask_model(&setup, &messages, &definitions, &events, &stop).await;
            let turn = match answer {
                Ok(turn) => turn,
                Err(done) => return Ok(with_costs(*done, total, cost, denials)),
            };
            let usage = turn.usage.unwrap_or(Usage {
                prompt: (sent / CHARS_PER_TOKEN) as u64,
                completion: (turn.text.len() / CHARS_PER_TOKEN) as u64,
            });
            total.prompt += usage.prompt;
            total.completion += usage.completion;
            cost += self
                .prices
                .cost(setup.provider, &setup.model, usage.prompt, usage.completion);
            if let Some(cap) = req.max_budget_usd.filter(|cap| cost > *cap) {
                let text = format!("stopped: the step reached its spending limit of ${cap:.2}");
                return Ok(with_costs(
                    failed("error_max_budget_usd", text),
                    total,
                    cost,
                    denials,
                ));
            }

            let (calls, words) = calls_of(turn, &known);
            if calls.is_empty() {
                // A step that must answer in a shape gets one chance to fix it.
                if let Some(schema) = &req.json_schema {
                    match repair_json(&words) {
                        Some(value) if value.is_object() || value.is_array() => {
                            let mut done = finished(words, total, cost, denials);
                            done.structured = Some(value);
                            return Ok(done);
                        }
                        _ if !mended => {
                            mended = true;
                            messages.push(json!({ "role": "assistant", "content": words }));
                            messages.push(json!({
                                "role": "user",
                                "content": format!("That was not a JSON object. Reply again with only a JSON object that fits this schema, and nothing else: {schema}")
                            }));
                            continue;
                        }
                        _ => {
                            let text = "the model did not answer in the shape that was asked for";
                            return Ok(with_costs(
                                failed("error_during_execution", text),
                                total,
                                cost,
                                denials,
                            ));
                        }
                    }
                }
                self.keep(&session, &messages, &words);
                return Ok(finished(words, total, cost, denials));
            }

            messages.push(assistant_message(&words, &calls));
            for call in &calls {
                if stop.load(Ordering::Relaxed) {
                    return Err(EngineError::Guard("stopped".into()));
                }
                let input = repair_json(&call.arguments).unwrap_or(Value::Null);
                let _ = events.send(ClaudeEvent::ToolUse {
                    name: call.name.clone(),
                    input: input.clone(),
                });
                let result = self
                    .use_tool(&rules, &pool, call, &input, &events, &mut denials)
                    .await;
                messages
                    .push(json!({ "role": "tool", "tool_call_id": call.id, "content": result }));
            }
            if let Some(id) = &session {
                if let Some(memory) = &self.memory {
                    memory.save(id, &messages);
                }
            }
        }
        let text = format!("stopped: the step took {max_turns} turns and was not finished");
        Ok(with_costs(
            failed("error_max_turns", text),
            total,
            cost,
            denials,
        ))
    }

    fn keep(&self, session: &Option<String>, messages: &[Value], words: &str) {
        if let (Some(id), Some(memory)) = (session, &self.memory) {
            let mut all = messages.to_vec();
            all.push(json!({ "role": "assistant", "content": words }));
            memory.save(id, &all);
        }
    }

    async fn use_tool(
        &self,
        rules: &Rules,
        pool: &Pool,
        call: &Call,
        input: &Value,
        events: &UnboundedSender<ClaudeEvent>,
        denials: &mut Vec<String>,
    ) -> String {
        if input.is_null() {
            return format!(
                "Error: the arguments of {} were not valid JSON. Call it again with a JSON object.",
                call.name
            );
        }
        if let Some((server, tool)) = pool.find(&call.name) {
            if !rules.mcp_allowed(server, tool) {
                return self.denied(
                    &call.name,
                    "this connector is not allowed in this step".into(),
                    events,
                    denials,
                );
            }
            return pool.call(server, tool, input.clone()).await;
        }
        if !BUILT_IN.contains(&call.name.as_str()) {
            return format!("Error: there is no tool called {}.", call.name);
        }
        match rules.check(&call.name, input) {
            Verdict::Allow => tools::run(rules, &call.name, input).await,
            Verdict::Deny(why) => self.denied(&call.name, why, events, denials),
        }
    }

    fn denied(
        &self,
        name: &str,
        why: String,
        events: &UnboundedSender<ClaudeEvent>,
        denials: &mut Vec<String>,
    ) -> String {
        let _ = events.send(ClaudeEvent::PermissionDenied(name.into()));
        denials.push(name.into());
        format!("Permission denied: {why}. Do not try this again; do the task another way or say what you could not do.")
    }

    fn system(
        &self,
        req: &ClaudeRequest,
        setup: &Setup,
        known: &[String],
        problems: &[String],
    ) -> String {
        let mut text = String::from(NODE_ROLE);
        text.push_str(&format!(
            "\n\nThe working folder is {}. The operating system is {}. Commands run in {}.",
            req.cwd.display(),
            std::env::consts::OS,
            tools::shell_name()
        ));
        if req.mode == StepMode::Plan {
            text.push_str("\nYou are only planning: look at what you need, change nothing, and answer with the plan.");
        }
        if !known.is_empty() && setup.provider.is_local() {
            // Small models need telling how to call a tool when the server cannot.
            text.push_str("\nCall tools through the tool interface. If you cannot, write one call as <tool_call>{\"name\": \"Read\", \"arguments\": {\"file_path\": \"a.txt\"}}</tool_call> and wait for the result.");
        }
        if let Some(schema) = &req.json_schema {
            text.push_str(&format!(
                "\nReply with only a JSON object that fits this JSON schema, and nothing else: {schema}"
            ));
        }
        for problem in problems {
            text.push_str(&format!("\n{problem} Its tools are not available."));
        }
        text.push_str(&skills_text(req));
        text
    }
}

/// The names of the connectors in a settings text.
fn servers_of(config: Option<&str>) -> Vec<String> {
    config
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .and_then(|value| {
            value["mcpServers"]
                .as_object()
                .map(|o| o.keys().cloned().collect())
        })
        .unwrap_or_default()
}

/// The skills a step names, written out in full: a model of this kind has no
/// tool that loads them on demand.
pub(crate) fn skills_text(req: &ClaudeRequest) -> String {
    let Some(dir) = &req.plugin_dir else {
        return String::new();
    };
    let mut text = String::new();
    for full in &req.skills {
        let name = full.split_once(':').map_or(full.as_str(), |(_, name)| name);
        let path: PathBuf = dir.join("skills").join(name).join("SKILL.md");
        if let Ok(body) = std::fs::read_to_string(path) {
            text.push_str(&format!("\n\n## Skill: {name}\nFollow it.\n{body}"));
        }
    }
    text
}

fn assistant_message(words: &str, calls: &[Call]) -> Value {
    json!({
        "role": "assistant",
        "content": if words.is_empty() { Value::Null } else { Value::String(words.into()) },
        "tool_calls": calls.iter().map(|call| json!({
            "id": call.id,
            "type": "function",
            "function": { "name": call.name, "arguments": call.arguments },
        })).collect::<Vec<_>>(),
    })
}

/// The calls of an answer: the ones made properly, else the ones written in the
/// words. Every call gets an id.
fn calls_of(turn: Turn, known: &[String]) -> (Vec<Call>, String) {
    let mut calls: Vec<Call> = turn
        .calls
        .into_iter()
        .filter(|call| !call.name.is_empty())
        .collect();
    let mut words = turn.text;
    if calls.is_empty() && !known.is_empty() {
        let names: Vec<&str> = known.iter().map(String::as_str).collect();
        let (written, rest) = written_calls(&words, &names);
        if !written.is_empty() {
            calls = written
                .into_iter()
                .map(|one| Call {
                    id: String::new(),
                    name: one.name,
                    arguments: one.arguments.to_string(),
                })
                .collect();
            words = rest;
        }
    }
    for (at, call) in calls.iter_mut().enumerate() {
        if call.id.is_empty() {
            call.id = format!("call_{}_{at}", now());
        }
    }
    (calls, words)
}

fn finished(text: String, usage: Usage, cost: f64, denials: Vec<String>) -> NodeResult {
    with_costs(
        NodeResult {
            subtype: "success".into(),
            is_error: false,
            text,
            ..Default::default()
        },
        usage,
        cost,
        denials,
    )
}

fn with_costs(mut result: NodeResult, usage: Usage, cost: f64, denials: Vec<String>) -> NodeResult {
    result.cost_usd = cost;
    result.input_tokens = usage.prompt;
    result.output_tokens = usage.completion;
    result.denials = denials;
    result
}

/// One question to the model, on a thread of its own so that waiting for words
/// holds nothing up. An `Err` is a finished step: the server could not be used.
async fn ask_model(
    setup: &Setup,
    messages: &[Value],
    tools: &[Value],
    events: &UnboundedSender<ClaudeEvent>,
    stop: &Arc<AtomicBool>,
) -> Result<Turn, Box<NodeResult>> {
    let (address, key, model) = (
        setup.address.clone(),
        setup.key.clone(),
        setup.model.clone(),
    );
    let (messages, tools) = (messages.to_vec(), tools.to_vec());
    let (blocking_events, stop) = (events.clone(), stop.clone());
    let answer = tokio::task::spawn_blocking(move || {
        wire::chat(
            &Ask {
                address: &address,
                key: key.as_deref(),
                model: &model,
                messages: &messages,
                tools: &tools,
            },
            |piece| {
                let _ = blocking_events.send(ClaudeEvent::TextDelta(piece.into()));
                !stop.load(Ordering::Relaxed)
            },
        )
    })
    .await
    .map_err(|e| Box::new(failed("error_during_execution", e.to_string())))?;
    answer.map_err(|error| {
        // A limit is told to the run as one, with when it lifts if the server said.
        if let WireError::Status {
            code: 429 | 503 | 529,
            retry_after,
            ..
        } = &error
        {
            let _ = events.send(ClaudeEvent::RateLimit(RateLimit {
                rejected: true,
                resets_at: retry_after.map(|seconds| now() + seconds),
            }));
        }
        Box::new(explain(setup, error))
    })
}

fn explain(setup: &Setup, error: WireError) -> NodeResult {
    let name = setup.provider.id();
    let said = |text: String| failed("error_during_execution", text);
    match error {
        WireError::Reach(why) if setup.provider.is_local() => said(format!(
            "Could not reach {name} at {}. Is it running? ({why})",
            setup.address
        )),
        WireError::Reach(why) => said(format!("Could not reach {name}: {why}")),
        WireError::Status {
            code: 401 | 403, ..
        } => said(format!(
            "{name} refused the key. Check it in Settings, under Other models."
        )),
        WireError::Status {
            code: 404, body, ..
        } => said(format!(
            "{name} has no model called {}. ({body})",
            setup.model
        )),
        WireError::Status {
            code: 429, body, ..
        } => said(format!("{name} rate limit reached (429): {body}")),
        WireError::Status {
            code: 503 | 529,
            body,
            ..
        } => said(format!("{name} is overloaded: {body}")),
        WireError::Status { code, body, .. } => said(format!("{name} answered {code}: {body}")),
        other => said(other.to_string()),
    }
}

/// Shrinks the oldest tool results until the conversation fits. The newest
/// messages stay whole, since the model is working on them.
fn shrink(messages: &mut [Value], budget_chars: usize) {
    let size = |messages: &[Value]| -> usize { messages.iter().map(|m| m.to_string().len()).sum() };
    let mut total = size(messages);
    let cut = messages.len().saturating_sub(KEEP_WHOLE);
    for message in messages.iter_mut().take(cut) {
        if total <= budget_chars {
            return;
        }
        if message["role"] == "tool" {
            let before = message["content"].as_str().map_or(0, str::len);
            if before > REMOVED.len() {
                message["content"] = Value::String(REMOVED.into());
                total = total.saturating_sub(before - REMOVED.len());
            }
        }
    }
}
