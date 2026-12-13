//! "Create with Claude": Claude plans a flow from a description. It chooses each
//! step's model, thinking and mode, and says which skills would help. The plan
//! passes the same checks as any flow before anyone sees it, and nothing runs or
//! is installed until the person approves it. A flow Claude changes in the chat
//! passes the same checks.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use flow_core::{parse, to_markdown, Flow, Graph, McpServer, Node, NodeKind};
use flow_runner::{
    check, describe, Browser, ClaudeEvent, ClaudeRequest, Engine, NodeResult, Session,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::mpsc::unbounded_channel;

/// Keeps a long list of skills from filling the prompt.
const MOST_SKILLS: usize = 150;
const MOST_ABOUT: usize = 200;

/// What the person chose for Claude while it plans.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateOptions {
    pub model: String,
    pub effort: String,
    /// Open and read pages in the person's Chrome.
    pub chrome: bool,
    /// Read files in the working folder.
    pub folder: bool,
    pub web: bool,
    /// Load the person's own Claude Code settings.
    pub user_settings: bool,
}

impl Default for CreateOptions {
    fn default() -> Self {
        CreateOptions {
            model: "opus".into(),
            effort: "high".into(),
            chrome: false,
            folder: false,
            web: false,
            user_settings: false,
        }
    }
}

/// An earlier turn that this one continues.
#[derive(Debug, Clone)]
pub struct Conversation {
    pub id: String,
    /// What it has cost so far, which a resumed call reports again.
    pub spent: f64,
}

pub struct ProposeRequest {
    /// The description, or the change the person asks for.
    pub message: String,
    pub conversation: Option<Conversation>,
    pub options: CreateOptions,
    /// Name and description of each installed skill.
    pub skills: Vec<(String, String)>,
    /// The connectors the person chose. Claude is told their names only; the app
    /// writes their settings into the flow.
    pub connectors: Vec<McpServer>,
    /// What some of those are, by name: the person's apps and what they offer.
    pub about_connectors: BTreeMap<String, String>,
    pub workdir: PathBuf,
}

/// A step that would do better with a skill, and where to look for one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Need {
    pub step: String,
    /// A few words to search GitHub with.
    pub search: String,
    /// Repositories Claude found itself, as `owner/name`.
    #[serde(default)]
    pub repos: Vec<String>,
}

#[derive(Debug)]
pub struct Proposal {
    pub conversation: Conversation,
    /// What the flow does, in plain words.
    pub summary: String,
    pub markdown: String,
    pub flow: Flow,
    pub needs: Vec<Need>,
    /// What this turn cost.
    pub cost_usd: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error("describe what the flow should do")]
    Empty,
    #[error("stopped")]
    Stopped,
    #[error("Claude could not plan the flow: {0}")]
    Claude(String),
    #[error("Claude's flow was not usable, even after a second try: {0}")]
    Invalid(String),
}

/// One turn: a new plan, or a change to the one before. `progress` is told what
/// Claude is doing, in words for the screen.
pub async fn propose<E: Engine>(
    request: &ProposeRequest,
    engine: &E,
    progress: &(dyn Fn(String) + Send + Sync),
) -> Result<Proposal, CreateError> {
    let message = request.message.trim();
    if message.is_empty() {
        return Err(CreateError::Empty);
    }
    let (mut conversation, mut session, prompt) = match &request.conversation {
        Some(before) => (
            before.clone(),
            Session::Resume(before.id.clone()),
            format!(
                "{}\n\nThe person asks for this change:\n{message}\n\nReply in the same format, \
                 with the whole updated flow and its needs.",
                allowances(request)
            ),
        ),
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let conversation = Conversation {
                id: id.clone(),
                spent: 0.0,
            };
            let prompt = instructions(request);
            (conversation, Session::New(id), prompt)
        }
    };

    let before = conversation.spent;
    let mut prompt = prompt;
    let mut second_try = false;
    loop {
        progress(match second_try {
            false => "Claude is planning the steps".into(),
            true => "Claude is correcting the plan".into(),
        });
        let result = ask(request, engine, prompt, session, progress).await?;
        // A resumed conversation reports its total, not this call's cost.
        conversation.spent = conversation.spent.max(result.cost_usd);
        match read(&result, request) {
            Ok((summary, markdown, flow, needs)) => {
                return Ok(Proposal {
                    cost_usd: conversation.spent - before,
                    conversation,
                    summary,
                    markdown,
                    flow,
                    needs,
                })
            }
            Err(problem) if second_try => return Err(CreateError::Invalid(problem)),
            Err(problem) => {
                second_try = true;
                session = Session::Resume(conversation.id.clone());
                prompt = format!(
                    "Your flow was not usable.\nThe problem: {problem}\nReply again in the same \
                     format, corrected."
                );
            }
        }
    }
}

async fn ask<E: Engine>(
    request: &ProposeRequest,
    engine: &E,
    prompt: String,
    session: Session,
    progress: &(dyn Fn(String) + Send + Sync),
) -> Result<NodeResult, CreateError> {
    let options = &request.options;
    let mut permissions = Vec::new();
    if options.folder {
        permissions.extend(["Read", "Glob", "Grep"].map(String::from));
    }
    if options.web {
        permissions.extend(["WebSearch", "WebFetch"].map(String::from));
    }
    // No money or time limit: planning a large flow well takes what it takes,
    // and the person has a Stop button.
    let call = ClaudeRequest {
        prompt,
        model: Some(options.model.clone()),
        effort: Some(options.effort.clone()),
        permissions,
        browser: match options.chrome {
            true => Browser::Look,
            false => Browser::Off,
        },
        user_settings: options.user_settings,
        cwd: request.workdir.clone(),
        session,
        json_schema: Some(shape().to_string()),
        ..Default::default()
    };
    let (events, mut seen) = unbounded_channel();
    let watch = async {
        while let Some(event) = seen.recv().await {
            if let ClaudeEvent::ToolUse { name, .. } = event {
                if let Some(doing) = doing(&name) {
                    progress(doing.into());
                }
            }
        }
    };
    let (result, ()) = tokio::join!(engine.run(call, events), watch);
    let result = result.map_err(|e| CreateError::Claude(e.to_string()))?;
    if result.is_error {
        let said = match result.text.is_empty() {
            true => result.subtype,
            false => result.text,
        };
        return Err(CreateError::Claude(said));
    }
    Ok(result)
}

/// What a tool Claude uses means to the person watching.
fn doing(tool: &str) -> Option<&'static str> {
    Some(match tool {
        "Read" | "Glob" | "Grep" => "Claude is looking in your folder",
        "WebSearch" | "WebFetch" => "Claude is searching the web",
        chrome if chrome.starts_with("mcp__claude-in-chrome__") => {
            "Claude is reading pages in your Chrome"
        }
        _ => return None,
    })
}

fn shape() -> Value {
    let text = json!({ "type": "string" });
    json!({
        "type": "object",
        "properties": {
            "summary": text,
            "flow": text,
            "needs": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "step": text,
                        "search": text,
                        "repos": { "type": "array", "items": text },
                    },
                    "required": ["step", "search", "repos"],
                },
            },
        },
        "required": ["summary", "flow", "needs"],
    })
}

type Read = (String, String, Flow, Vec<Need>);

/// The answer, if its flow may be shown to the person.
fn read(result: &NodeResult, request: &ProposeRequest) -> Result<Read, String> {
    #[derive(Deserialize)]
    struct Answer {
        summary: String,
        flow: String,
        #[serde(default)]
        needs: Vec<Need>,
    }
    let value = result
        .structured
        .clone()
        .or_else(|| serde_json::from_str(&result.text).ok())
        .ok_or("the answer was not in the asked format")?;
    let answer: Answer = serde_json::from_value(value).map_err(|e| e.to_string())?;
    let markdown = file_in(&answer.flow);
    let flow = usable(&markdown, &Allowed::new_flow(request))?;
    let needs = answer
        .needs
        .into_iter()
        .filter(|need| takes_skills(&flow.graph, &need.step))
        .collect();
    Ok((answer.summary.trim().to_string(), markdown, flow, needs))
}

/// The flow file inside an answer that may have talk or a code fence around it.
fn file_in(answer: &str) -> String {
    let text = answer.replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.lines().collect();
    if let Some(start) = lines.iter().position(|line| line.trim_end() == "---") {
        lines.drain(..start);
    }
    // A fence that wraps the whole file leaves one closing line without a pair.
    let fences: Vec<usize> = (0..lines.len())
        .filter(|&at| lines[at].starts_with("```"))
        .collect();
    if let (1, Some(&last)) = (fences.len() % 2, fences.last()) {
        lines.truncate(last);
    }
    let mut file = lines.join("\n").trim_end().to_string();
    file.push('\n');
    file
}

/// What a flow Claude wrote may hold. A change keeps what the open flow already
/// had, and may not add to it.
struct Allowed<'a> {
    base: Option<&'a Flow>,
    workdir: &'a Path,
    skills: &'a [(String, String)],
    /// Those chosen for a new flow.
    connectors: &'a [McpServer],
    chrome: bool,
}

impl<'a> Allowed<'a> {
    fn new_flow(request: &'a ProposeRequest) -> Self {
        Allowed {
            base: None,
            workdir: &request.workdir,
            skills: &request.skills,
            connectors: &request.connectors,
            chrome: request.options.chrome,
        }
    }
}

/// The flow file Claude wrote in a conversation, if it may replace the open one.
pub fn changed_flow(
    file: &str,
    base: &Flow,
    workdir: &Path,
    skills: &[(String, String)],
    browser: bool,
) -> Result<Flow, String> {
    let allowed = Allowed {
        base: Some(base),
        workdir,
        skills,
        connectors: &[],
        chrome: browser,
    };
    usable(&file_in(file), &allowed)
}

/// The open flow as Claude is shown it: what only the person decides is left out.
pub(crate) fn shown_file(flow: &Flow) -> Option<String> {
    let mut shown = flow.clone();
    shown.meta.requires = Default::default();
    shown.meta.budget_usd = None;
    to_markdown(&shown).ok()
}

/// The answer as a flow that may be shown to the person.
fn usable(markdown: &str, allowed: &Allowed) -> Result<Flow, String> {
    let mut flow = parse(markdown).map_err(|e| e.to_string())?;
    let base = allowed.base;
    let had = base.map(|base| describe(base, allowed.workdir));
    match base {
        // Servers, where skills come from and the spending limit are the person's.
        Some(base) => {
            flow.meta.requires = base.meta.requires.clone();
            flow.meta.budget_usd = base.meta.budget_usd;
        }
        None => {
            if !flow.meta.requires.mcp.is_empty() || !flow.meta.requires.skills.is_empty() {
                return Err(
                    "do not add `requires`: MCP servers and skill sources are for the person to add"
                        .into(),
                );
            }
            // By name in the steps; their settings only the app writes.
            flow.meta.requires.mcp = allowed.connectors.to_vec();
        }
    }
    // Only the person lets a step change the data of an app.
    let mut switched = BTreeMap::new();
    if let Some(base) = base {
        switched_on(&base.graph, &mut switched);
    }
    keep_switches(&mut flow.graph, &switched);
    let bash = |flow: &Flow| flow.meta.permissions.iter().any(|p| p == "Bash");
    if bash(&flow) && !base.is_some_and(bash) {
        return Err(
            "plain `Bash` would let the flow run any command; name the command, such as \
             `Bash(git log *)`, or use `mode: auto` on the one step that needs it"
                .into(),
        );
    }
    let found = describe(&flow, allowed.workdir);
    let installed = |name: &str| allowed.skills.iter().any(|(known, _)| known == name);
    let used_before = |name: &str| {
        had.as_ref()
            .is_some_and(|had| had.skills.iter().any(|skill| skill.name == name))
    };
    if let Some(unknown) = found
        .skills
        .iter()
        .find(|used| !installed(&used.name) && !used_before(&used.name))
    {
        return Err(format!("the skill `{}` is not installed", unknown.name));
    }
    let browsed_before = |id: &String| had.as_ref().is_some_and(|had| had.browser.contains(id));
    if !allowed.chrome && found.browser.iter().any(|id| !browsed_before(id)) {
        return Err("the person did not allow the browser, so do not use `browser`".into());
    }
    // A skill the open flow names and this computer lacks is the person's to get.
    let missing: Vec<String> = had
        .iter()
        .flat_map(|had| had.skills.iter())
        .filter(|skill| !installed(&skill.name))
        .map(|skill| skill.name.clone())
        .collect();
    check(&without_skills(&flow, &missing), allowed.workdir).map_err(|e| e.to_string())?;
    Ok(flow)
}

/// Which apps each step may change the data of.
fn switched_on(graph: &Graph, into: &mut BTreeMap<String, Vec<String>>) {
    for node in &graph.nodes {
        match &node.kind {
            NodeKind::Agent(agent) => {
                into.insert(node.id.clone(), agent.may_change.clone());
            }
            NodeKind::Loop(looped) => switched_on(&looped.body, into),
            NodeKind::Flow(step) => switched_on(&step.body, into),
            _ => {}
        }
    }
}

/// Puts the person's switches back as they were, on the steps that still use
/// the app, and takes off any that Claude wrote.
fn keep_switches(graph: &mut Graph, had: &BTreeMap<String, Vec<String>>) {
    for node in &mut graph.nodes {
        match &mut node.kind {
            NodeKind::Agent(agent) => {
                let mut kept = had.get(&node.id).cloned().unwrap_or_default();
                kept.retain(|app| agent.mcp.contains(app));
                agent.may_change = kept;
            }
            NodeKind::Loop(looped) => keep_switches(&mut looped.body, had),
            NodeKind::Flow(step) => keep_switches(&mut step.body, had),
            _ => {}
        }
    }
}

/// A copy of the flow whose steps do not ask for these skills.
fn without_skills(flow: &Flow, names: &[String]) -> Flow {
    fn strip(graph: &mut Graph, names: &[String]) {
        let keep = |skills: &mut Vec<String>| skills.retain(|skill| !names.contains(skill));
        for node in &mut graph.nodes {
            match &mut node.kind {
                NodeKind::Agent(agent) => keep(&mut agent.skills),
                NodeKind::Debate(debate) => {
                    for participant in &mut debate.participants {
                        keep(&mut participant.skills);
                    }
                }
                NodeKind::Loop(looped) => strip(&mut looped.body, names),
                NodeKind::Flow(step) => strip(&mut step.body, names),
                _ => {}
            }
        }
    }
    let mut copy = flow.clone();
    strip(&mut copy.graph, names);
    copy
}

/// Whether the step with this id is one that can be given a skill.
pub(crate) fn takes_skills(graph: &Graph, id: &str) -> bool {
    graph
        .nodes
        .iter()
        .any(|Node { id: found, kind }| match kind {
            NodeKind::Agent(_) | NodeKind::Debate(_) => found == id,
            NodeKind::Loop(looped) => takes_skills(&looped.body, id),
            NodeKind::Flow(step) => takes_skills(&step.body, id),
            _ => false,
        })
}

/// What Claude may look at this turn, and what steps may use.
fn allowances(request: &ProposeRequest) -> String {
    let options = &request.options;
    let mut lines = Vec::new();
    if options.chrome {
        lines.push(
            "You may open and read pages in the person's Chrome, for example to learn how a site \
             is laid out or to find skill repositories on GitHub. Steps may use `browser: true`.",
        );
    } else {
        lines.push("The person did not allow the browser: do not use `browser`.");
    }
    if options.folder {
        lines.push("You may read files in the working folder to fit the flow to them.");
    }
    if options.web {
        lines.push("You may search the web.");
    }
    let mut said = lines.join("\n");
    let names: Vec<&str> = request.connectors.iter().map(|c| c.name.as_str()).collect();
    said.push('\n');
    said.push_str(&match names.is_empty() {
        true => "No connectors were chosen: do not use `mcp`.".into(),
        false => format!(
            "The person added these connectors (MCP servers), by name: {}. Where a step needs \
             one, list it in that step's `mcp`. The app fills in their settings: do not write \
             `requires`.",
            names.join(", ")
        ),
    });
    for name in &names {
        if let Some(about) = request.about_connectors.get(*name) {
            said.push_str(&format!("\n{name} is {about}."));
        }
    }
    said
}

/// What Claude is told about the skills there are.
fn skill_lines(request: &ProposeRequest) -> String {
    let skills: String = request
        .skills
        .iter()
        .take(MOST_SKILLS)
        .map(|(name, about)| {
            let about: String = about.chars().take(MOST_ABOUT).collect();
            format!("- {name}: {about}\n")
        })
        .collect();
    match skills.is_empty() {
        true => "No skills are installed, so do not use `skills`; ask for them in `needs`.".into(),
        false => format!(
            "Skills already installed, which a step may list in `skills` where one clearly helps \
             (name: what it does):\n{skills}"
        ),
    }
}

fn instructions(request: &ProposeRequest) -> String {
    format!(
        "{ROLE}\n\n{FILE_FORMAT}\n\n{}\n\n{}\n\nPlan a flow that does this:\n{}",
        allowances(request),
        skill_lines(request),
        request.message.trim()
    )
}

const ROLE: &str = r#"You plan FlowAgent flows. A flow is a graph of steps, and each step is a separate
Claude run. A person reads your plan and approves it before anything runs.

Give separate pieces of work their own agent steps, side by side, so that they run at the same
time and each can be seen and read on its own. Put a step that brings their results together
after them.

Reply with:
- summary: 2 to 4 plain sentences on what the flow does and how, for a person who does not program.
- flow: the whole flow file, as below.
- needs: the skills to look for. A skill is instructions someone wrote for Claude Code. Ask for
  one for every agent or debate step that makes or reads a particular kind of file (Word, PDF,
  spreadsheet, slides), works with a particular tool or service, or follows a craft with rules of
  its own (research, design, code review, testing, security, marketing). Each is {step: its id,
  search: 2 to 5 words to find such a skill on GitHub, repos: repositories you found yourself as
  owner/name, else []}. Leave needs empty only when every step is plain thinking and writing."#;

/// What a flow file is made of, the same words the `flows` skill carries.
pub(crate) const FILE_FORMAT: &str = include_str!("../builtin/flows/file-format.md");
