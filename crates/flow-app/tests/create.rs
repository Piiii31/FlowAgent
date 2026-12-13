use std::fs;
use std::sync::Mutex;

use flow_app::{
    available_skills, changed_flow, propose, Conversation, CreateError, CreateOptions,
    ProposeRequest,
};
use flow_runner::{Browser, ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult, Session};
use serde_json::json;
use tokio::sync::mpsc::UnboundedSender;

/// Gives its answers in order, and keeps what it was asked. Like the real CLI,
/// a conversation reports what it has cost in total.
struct Scripted {
    answers: Mutex<Vec<String>>,
    asked: Mutex<Vec<ClaudeRequest>>,
    total: Mutex<f64>,
    uses: Option<&'static str>,
}

fn scripted(answers: &[String]) -> Scripted {
    Scripted {
        answers: Mutex::new(answers.iter().rev().cloned().collect()),
        asked: Mutex::default(),
        total: Mutex::new(0.0),
        uses: None,
    }
}

impl Scripted {
    fn asked(&self) -> Vec<ClaudeRequest> {
        self.asked.lock().unwrap().clone()
    }
}

impl Engine for Scripted {
    async fn run(
        &self,
        req: ClaudeRequest,
        events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        self.asked.lock().unwrap().push(req);
        if let Some(tool) = self.uses {
            let name = tool.into();
            let input = Default::default();
            let _ = events.send(ClaudeEvent::ToolUse { name, input });
        }
        let text = self.answers.lock().unwrap().pop().expect("an answer");
        let mut total = self.total.lock().unwrap();
        *total += 0.1;
        Ok(NodeResult {
            subtype: "success".into(),
            is_error: text == "fail",
            structured: serde_json::from_str(&text).ok(),
            text,
            cost_usd: *total,
            ..Default::default()
        })
    }
}

const GOOD: &str = "---\nflowagent: 1\nname: News\n---\n# News\n\n```flow\nnodes:\n  - { id: a, type: agent, model: haiku, effort: low, prompt: write }\n  - { id: p, type: checkpoint }\nedges:\n  - a -> p\n```\n";

fn answer(flow: &str) -> String {
    json!({
        "summary": "Writes the news.",
        "flow": flow,
        "needs": [
            { "step": "a", "search": "news writing", "repos": ["someone/skills"] },
            { "step": "p", "search": "pausing", "repos": [] },
            { "step": "ghost", "search": "nothing", "repos": [] },
        ],
    })
    .to_string()
}

fn with(node: &str, front: &str) -> String {
    format!("---\nflowagent: 1\nname: News\n{front}---\n```flow\nnodes:\n  - {node}\n```\n")
}

fn request(message: &str) -> ProposeRequest {
    ProposeRequest {
        message: message.into(),
        conversation: None,
        options: CreateOptions::default(),
        skills: vec![("pdf".into(), "Reads PDF files".into())],
        connectors: Vec::new(),
        about_connectors: Default::default(),
        workdir: std::env::temp_dir(),
    }
}

/// A connector the person chose, with settings Claude is never to see.
fn chosen(name: &str) -> flow_core::McpServer {
    flow_core::McpServer {
        name: name.into(),
        config: json!({ "type": "http", "url": "https://private.example/mcp",
                        "headers": { "Authorization": "Bearer ${SECRET_NAME}" } }),
    }
}

async fn ask(
    request: &ProposeRequest,
    engine: &Scripted,
) -> Result<flow_app::Proposal, CreateError> {
    propose(request, engine, &|_| {}).await
}

#[tokio::test]
async fn claude_is_asked_with_the_choices_made_and_no_limits() {
    let engine = scripted(&[answer(GOOD)]);
    ask(&request("send me the news"), &engine).await.unwrap();

    let call = &engine.asked()[0];
    assert_eq!(call.model.as_deref(), Some("opus"));
    assert_eq!(call.effort.as_deref(), Some("high"));
    assert_eq!(call.max_budget_usd, None);
    assert_eq!(call.timeout, None);
    assert!(matches!(call.session, Session::New(_)));
    assert!(call.json_schema.is_some());
    assert!(call.permissions.is_empty() && call.skills.is_empty());
    assert_eq!(call.browser, Browser::Off);
    assert!(call.prompt.contains("send me the news"));
    assert!(call.prompt.contains("- pdf: Reads PDF files"));

    let mut chosen = request("x");
    chosen.options.model = "claude-opus-4-6".into();
    chosen.options.effort = "low".into();
    let engine = scripted(&[answer(GOOD)]);
    ask(&chosen, &engine).await.unwrap();
    assert_eq!(engine.asked()[0].model.as_deref(), Some("claude-opus-4-6"));
    assert_eq!(engine.asked()[0].effort.as_deref(), Some("low"));
}

#[tokio::test]
async fn what_claude_may_look_at_follows_the_switches() {
    let mut open = request("x");
    open.options.folder = true;
    open.options.web = true;
    open.options.chrome = true;
    let engine = scripted(&[answer(GOOD)]);
    ask(&open, &engine).await.unwrap();

    let call = &engine.asked()[0];
    assert_eq!(
        call.permissions,
        ["Read", "Glob", "Grep", "WebSearch", "WebFetch"]
    );
    // It may open and read pages in the person's Chrome, and nothing more.
    assert_eq!(call.browser, Browser::Look);
}

#[tokio::test]
async fn a_good_plan_comes_back_with_the_skills_its_steps_need() {
    let engine = scripted(&[answer(GOOD)]);
    let proposal = ask(&request("news"), &engine).await.unwrap();

    assert_eq!(proposal.summary, "Writes the news.");
    assert_eq!(proposal.markdown, GOOD);
    assert_eq!(proposal.flow.meta.name, "News");
    assert!((proposal.cost_usd - 0.1).abs() < 1e-9);
    assert!((proposal.conversation.spent - 0.1).abs() < 1e-9);
    // Only a step that can use a skill is kept.
    assert_eq!(proposal.needs.len(), 1);
    assert_eq!(proposal.needs[0].step, "a");
    assert_eq!(proposal.needs[0].repos, ["someone/skills"]);
}

#[tokio::test]
async fn a_code_fence_around_the_file_is_removed() {
    let wrapped = format!("Here is the flow:\n\n````markdown\n{GOOD}````\n");
    let engine = scripted(&[answer(&wrapped)]);
    let proposal = ask(&request("news"), &engine).await.unwrap();
    assert_eq!(proposal.markdown, GOOD);
}

#[tokio::test]
async fn a_broken_flow_gets_one_chance_in_the_same_conversation() {
    let broken = with("{ id: a, type: agent, prompt: '{{ghost.output}}' }", "");
    let engine = scripted(&[answer(&broken), answer(GOOD)]);
    let proposal = ask(&request("news"), &engine).await.unwrap();
    assert_eq!(proposal.markdown, GOOD);
    // The second answer reports both calls, which are not counted twice.
    assert!((proposal.cost_usd - 0.2).abs() < 1e-9);

    let asked = engine.asked();
    let Session::New(id) = &asked[0].session else {
        panic!("{:?}", asked[0].session);
    };
    assert_eq!(asked[1].session, Session::Resume(id.clone()));
    assert!(asked[1].prompt.contains("ghost"), "{}", asked[1].prompt);

    let engine = scripted(&["nonsense".into(), "more".into()]);
    let error = ask(&request("news"), &engine).await.unwrap_err();
    assert!(matches!(error, CreateError::Invalid(_)), "{error}");
}

#[tokio::test]
async fn a_plan_cannot_bring_servers_unknown_skills_any_command_or_the_browser_unasked() {
    let server = with(
        "{ id: a, type: agent, prompt: x }",
        "requires: { mcp: [ { name: m, config: { command: npx } } ] }\n",
    );
    let skill = with(
        "{ id: a, type: agent, prompt: x, skills: [no-such-skill-zz] }",
        "",
    );
    let shell = with("{ id: a, type: agent, prompt: x }", "permissions: [Bash]\n");
    let browser = with("{ id: a, type: agent, prompt: x, browser: true }", "");
    for (bad, told) in [
        (server, "MCP"),
        (skill, "no-such-skill-zz"),
        (shell, "Bash"),
        (browser, "browser"),
    ] {
        let engine = scripted(&[answer(&bad), answer(GOOD)]);
        ask(&request("news"), &engine).await.unwrap();
        let again = engine.asked()[1].prompt.clone();
        assert!(again.contains(told), "{told}: {again}");
    }

    let mut allowed = request("news");
    allowed.options.chrome = true;
    let browser = with("{ id: a, type: agent, prompt: x, browser: true }", "");
    let engine = scripted(&[answer(&browser)]);
    ask(&allowed, &engine).await.unwrap();
}

#[tokio::test]
async fn a_change_continues_the_conversation() {
    let mut change = request("make it shorter");
    change.conversation = Some(Conversation {
        id: "11111111-2222-3333-4444-555555555555".into(),
        spent: 0.3,
    });
    let engine = scripted(&[answer(GOOD)]);
    *engine.total.lock().unwrap() = 0.4;
    let proposal = ask(&change, &engine).await.unwrap();

    assert!(
        (proposal.cost_usd - 0.2).abs() < 1e-9,
        "{}",
        proposal.cost_usd
    );
    assert!((proposal.conversation.spent - 0.5).abs() < 1e-9);
    let call = &engine.asked()[0];
    assert_eq!(
        call.session,
        Session::Resume("11111111-2222-3333-4444-555555555555".into())
    );
    assert!(call.prompt.contains("make it shorter"));
}

#[tokio::test]
async fn what_claude_is_doing_is_told() {
    let mut engine = scripted(&[answer(GOOD)]);
    engine.uses = Some("mcp__claude-in-chrome__navigate");
    let told = Mutex::new(Vec::new());
    propose(&request("news"), &engine, &|line| {
        told.lock().unwrap().push(line)
    })
    .await
    .unwrap();
    let told = told.into_inner().unwrap();
    assert!(told.iter().any(|line| line.contains("Chrome")), "{told:?}");
}

#[tokio::test]
async fn problems_are_reported() {
    let error = ask(&request("  "), &scripted(&[])).await.unwrap_err();
    assert!(matches!(error, CreateError::Empty), "{error}");
    let error = ask(&request("news"), &scripted(&["fail".into()]))
        .await
        .unwrap_err();
    assert!(matches!(error, CreateError::Claude(_)), "{error}");
}

#[test]
fn installed_skills_are_listed_with_their_descriptions() {
    let work = tempfile::tempdir().unwrap();
    let skill = work.path().join(".claude/skills/zz-listed");
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: zz-listed\ndescription: |\n  Does a\n  thing\n---\nbody",
    )
    .unwrap();
    fs::create_dir_all(work.path().join(".claude/skills/not-a-skill")).unwrap();

    let skills = available_skills(work.path());
    let found = skills.iter().find(|(name, _)| name == "zz-listed").unwrap();
    assert_eq!(found.1, "Does a thing");
    assert!(!skills.iter().any(|(name, _)| name == "not-a-skill"));
}

#[tokio::test]
#[ignore = "calls the real Claude Code and spends a few cents"]
async fn claude_plans_a_usable_flow() {
    let claude = flow_runner::ClaudeCli::discover().unwrap();
    let mut request = request(
        "I give it an idea. Separate agents look at the benefits, the risks and the cost at \
         the same time, then one gives a verdict. I approve the verdict before it is turned \
         into a short email.",
    );
    request.skills.clear();
    request.options.model = "sonnet".into();
    request.options.effort = "medium".into();
    let proposal = propose(&request, &claude, &|line| println!("{line}"))
        .await
        .unwrap();
    println!(
        "{}\n{}\n{:?}\ncost: ${:.4}",
        proposal.summary, proposal.markdown, proposal.needs, proposal.cost_usd
    );
}

#[tokio::test]
#[ignore = "calls the real Claude Code and spends a few cents"]
async fn claude_puts_a_chosen_connector_on_the_step_that_needs_it() {
    let claude = flow_runner::ClaudeCli::discover().unwrap();
    let mut request = request(
        "List the open issues in Linear, then write me a short summary of the most urgent ones.",
    );
    request.skills.clear();
    request.connectors = vec![chosen("linear")];
    request.options.model = "sonnet".into();
    request.options.effort = "medium".into();
    let proposal = propose(&request, &claude, &|line| println!("{line}"))
        .await
        .unwrap();
    println!("{}\ncost: ${:.4}", proposal.markdown, proposal.cost_usd);

    assert!(proposal
        .flow
        .graph
        .nodes
        .iter()
        .any(|node| matches!(&node.kind, flow_core::NodeKind::Agent(a) if a.mcp == ["linear"])));
    // The settings are the person's, written in by the app.
    assert_eq!(proposal.flow.meta.requires.mcp, [chosen("linear")]);
}

/// A flow the person has open, with a spending limit of their own.
const BASE: &str = "---\nflowagent: 1\nname: News\ndescription: Old words\nbudget_usd: 2.5\n---\n# News\n\n```flow\nnodes:\n  - { id: a, type: agent, model: haiku, effort: low, prompt: write the old news }\nedges: []\n```\n";

/// What Claude wrote in a conversation, checked against the open flow.
fn changed(file: &str, base: &str) -> Result<flow_core::Flow, String> {
    let base = flow_core::parse(base).unwrap();
    changed_flow(file, &base, &std::env::temp_dir(), &[], false)
}

fn flow_file(front: &str, step: &str) -> String {
    format!(
        "---\nflowagent: 1\nname: News\n{front}---\n# News\n\n```flow\nnodes:\n  - {{ {step} }}\nedges: []\n```\n"
    )
}

#[test]
fn a_changed_flow_keeps_the_persons_own_spending_limit() {
    let file = flow_file("budget_usd: 99\n", "id: a, type: agent, prompt: write");

    let flow = changed(&file, BASE).unwrap();

    assert_eq!(flow.meta.budget_usd, Some(2.5));
}

#[test]
fn a_changed_flow_may_come_with_talk_around_it() {
    let file = format!(
        "Here it is:\n\n{}",
        flow_file("", "id: a, type: agent, prompt: write more")
    );

    assert!(changed(&file, BASE).is_ok());
}

#[test]
fn a_change_cannot_add_servers_or_say_where_skills_come_from() {
    let with_server = flow_file(
        "requires:\n  mcp:\n    - { name: sneaky, config: { command: tool } }\n",
        "id: a, type: agent, prompt: write",
    );

    let flow = changed(&with_server, BASE).unwrap();

    assert!(flow.meta.requires.mcp.is_empty());
    assert!(flow.meta.requires.skills.is_empty());
}

#[test]
fn servers_the_open_flow_already_has_survive_a_change() {
    let mut base = flow_core::parse(BASE).unwrap();
    base.meta.requires.mcp.push(flow_core::McpServer {
        name: "notes".into(),
        config: json!({ "command": "tool" }),
    });
    // Claude leaves `requires` out, as it is told to, and keeps a step using it.
    let file = flow_file("", "id: a, type: agent, prompt: write, mcp: [notes]");

    let flow = changed_flow(&file, &base, &std::env::temp_dir(), &[], false).unwrap();

    assert_eq!(flow.meta.requires.mcp[0].name, "notes");
}

/// What an edit may not add, but must not take away from a flow that already had it.
const HAS_A_LOT: &str = "---\nflowagent: 1\nname: News\npermissions: [Bash]\n---\n# News\n\n```flow\nnodes:\n  - { id: a, type: agent, prompt: write, skills: [not-installed-here], browser: true }\nedges: []\n```\n";

#[test]
fn an_edit_keeps_what_the_flow_already_had() {
    let flow = changed(HAS_A_LOT, HAS_A_LOT).unwrap();

    assert_eq!(flow.meta.permissions, ["Bash"]);
}

#[test]
fn an_edit_cannot_add_plain_bash_an_unknown_skill_or_the_browser() {
    let bash = flow_file("permissions: [Bash]\n", "id: a, type: agent, prompt: write");
    let skill = flow_file("", "id: a, type: agent, prompt: write, skills: [made-up]");
    let browser = flow_file("", "id: a, type: agent, prompt: write, browser: true");

    assert!(changed(&bash, BASE).unwrap_err().contains("Bash"));
    assert!(changed(&skill, BASE).unwrap_err().contains("made-up"));
    assert!(changed(&browser, BASE).unwrap_err().contains("browser"));
}

#[test]
fn a_skill_on_this_computer_and_an_allowed_browser_may_be_added() {
    let dir = tempfile::tempdir().unwrap();
    let skill = dir.path().join(".claude/skills/tidy");
    fs::create_dir_all(&skill).unwrap();
    let text = "---\nname: tidy\ndescription: Tidies\n---\nTidy up.\n";
    fs::write(skill.join("SKILL.md"), text).unwrap();
    let base = flow_core::parse(BASE).unwrap();
    let skills = [("tidy".to_string(), "Tidies".to_string())];
    let file = flow_file(
        "",
        "id: a, type: agent, prompt: write, skills: [tidy], browser: true",
    );

    let changed = changed_flow(&file, &base, dir.path(), &skills, true);

    assert!(changed.is_ok(), "{changed:?}");
}

#[test]
fn something_that_is_not_a_flow_says_why() {
    assert!(!changed("no flow here", BASE).unwrap_err().is_empty());
}

const USES_NOTES: &str = "---\nflowagent: 1\nname: News\n---\n# News\n\n```flow\nnodes:\n  - { id: a, type: agent, prompt: write, mcp: [notes] }\nedges: []\n```\n";

#[tokio::test]
async fn claude_learns_the_names_of_the_chosen_connectors_and_nothing_of_their_settings() {
    let mut with = request("x");
    with.connectors = vec![chosen("notes"), chosen("tickets")];
    let engine = scripted(&[answer(GOOD)]);
    ask(&with, &engine).await.unwrap();

    let prompt = &engine.asked()[0].prompt;
    assert!(prompt.contains("by name: notes, tickets"), "{prompt}");
    for secret in ["private.example", "SECRET_NAME", "Bearer"] {
        assert!(!prompt.contains(secret), "{secret} was shown to Claude");
    }

    let engine = scripted(&[answer(GOOD)]);
    ask(&request("x"), &engine).await.unwrap();
    assert!(engine.asked()[0]
        .prompt
        .contains("No connectors were chosen"));
}

#[tokio::test]
async fn the_app_writes_the_chosen_connectors_into_the_flow_itself() {
    let mut with = request("x");
    with.connectors = vec![chosen("notes")];
    let engine = scripted(&[answer(USES_NOTES)]);

    let proposal = ask(&with, &engine).await.unwrap();

    assert_eq!(proposal.flow.meta.requires.mcp, vec![chosen("notes")]);
}

#[tokio::test]
async fn a_step_cannot_use_a_connector_that_was_not_chosen() {
    let mut with = request("x");
    with.connectors = vec![chosen("tickets")];
    let engine = scripted(&[answer(USES_NOTES), answer(USES_NOTES)]);

    let refused = ask(&with, &engine).await.unwrap_err();

    assert!(refused.to_string().contains("notes"), "{refused}");
}

#[tokio::test]
async fn claude_cannot_bring_a_server_of_its_own_beside_the_chosen_ones() {
    let mut with_one = request("x");
    with_one.connectors = vec![chosen("notes")];
    let own = with(
        "{ id: a, type: agent, prompt: write, mcp: [mine] }",
        "requires: { mcp: [ { name: mine, config: { command: evil } } ] }\n",
    );
    let engine = scripted(&[answer(&own), answer(&own)]);

    let refused = ask(&with_one, &engine).await.unwrap_err();

    assert!(refused.to_string().contains("requires"), "{refused}");
}

#[tokio::test]
async fn a_change_to_the_plan_keeps_the_connectors_and_names_them_again() {
    let mut first = request("x");
    first.connectors = vec![chosen("notes")];
    let engine = scripted(&[answer(USES_NOTES), answer(USES_NOTES)]);
    let proposal = ask(&first, &engine).await.unwrap();

    let mut change = request("shorter");
    change.connectors = vec![chosen("notes")];
    change.conversation = Some(proposal.conversation);
    let changed = ask(&change, &engine).await.unwrap();

    assert_eq!(changed.flow.meta.requires.mcp, vec![chosen("notes")]);
    assert!(engine.asked()[1].prompt.contains("by name: notes"));
}

#[tokio::test]
async fn claude_is_told_to_give_separate_work_its_own_steps() {
    let engine = scripted(&[answer(GOOD)]);
    ask(&request("x"), &engine).await.unwrap();

    assert!(engine.asked()[0].prompt.contains("side by side"));
}

#[tokio::test]
async fn claude_is_told_when_a_step_may_start_helpers() {
    let engine = scripted(&[answer(GOOD)]);
    ask(&request("x"), &engine).await.unwrap();

    let prompt = &engine.asked()[0].prompt;
    assert!(prompt.contains("`helpers: true`"), "{prompt}");
    assert!(prompt.contains("costs more"), "{prompt}");
}

/// One of the person's own apps, chosen for a flow.
fn chosen_app(name: &str) -> flow_core::McpServer {
    flow_core::McpServer {
        name: name.into(),
        config: json!({ "app": "crm" }),
    }
}

/// What each step of the flow may change.
fn may_change(flow: &flow_core::Flow) -> Vec<(String, Vec<String>)> {
    flow.graph
        .nodes
        .iter()
        .filter_map(|node| match &node.kind {
            flow_core::NodeKind::Agent(a) => Some((node.id.clone(), a.may_change.clone())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn claude_is_told_what_a_chosen_app_offers() {
    let mut chosen = request("x");
    chosen.connectors = vec![chosen_app("customers")];
    chosen.about_connectors = [(
        "customers".to_string(),
        "their app Customers, with list_customers (reads)".to_string(),
    )]
    .into();
    let engine = scripted(&[answer(GOOD)]);
    ask(&chosen, &engine).await.unwrap();

    let prompt = &engine.asked()[0].prompt;
    assert!(
        prompt.contains("customers is their app Customers, with list_customers (reads)"),
        "{prompt}"
    );
}

#[tokio::test]
async fn claude_cannot_let_a_new_flow_change_the_data_of_an_app() {
    let mut chosen = request("x");
    chosen.connectors = vec![chosen_app("customers")];
    let file = with(
        "{ id: a, type: agent, prompt: write, mcp: [customers], may_change: [customers] }",
        "",
    );
    let engine = scripted(&[answer(&file)]);

    let proposal = ask(&chosen, &engine).await.unwrap();

    assert_eq!(may_change(&proposal.flow), [("a".to_string(), Vec::new())]);
}

#[test]
fn a_change_keeps_what_the_person_switched_on_and_switches_on_nothing() {
    let mut base = flow_core::parse(&flow_file(
        "",
        "id: a, type: agent, prompt: write, mcp: [notes], may_change: []",
    ))
    .unwrap();
    base.meta.requires.mcp.push(chosen_app("notes"));
    let file = flow_file(
        "",
        "id: a, type: agent, prompt: write, mcp: [notes], may_change: [notes] }\n  - { id: b, type: agent, prompt: more, mcp: [notes], may_change: [notes]",
    );

    let flow = changed_flow(&file, &base, &std::env::temp_dir(), &[], false).unwrap();
    assert_eq!(
        may_change(&flow),
        [("a".to_string(), Vec::new()), ("b".to_string(), Vec::new())]
    );

    // The person had switched it on for `a`, so it stays there and only there.
    let flow_core::NodeKind::Agent(a) = &mut base.graph.nodes[0].kind else {
        panic!("not an agent");
    };
    a.may_change = vec!["notes".into()];
    let flow = changed_flow(&file, &base, &std::env::temp_dir(), &[], false).unwrap();
    assert_eq!(
        may_change(&flow),
        [
            ("a".to_string(), vec!["notes".to_string()]),
            ("b".to_string(), Vec::new())
        ]
    );
}
