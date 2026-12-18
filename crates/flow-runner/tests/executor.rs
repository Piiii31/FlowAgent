use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use flow_core::{parse, Flow, StepMode};
use flow_runner::*;
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

/// Stands in for Claude. Plain calls echo the prompt, session calls answer
/// `answer N`, and calls with a schema answer like a judge or a splitter.
/// Prompts starting with `fail` or `deny` misbehave.
#[derive(Default)]
struct FakeEngine {
    requests: Mutex<Vec<ClaudeRequest>>,
    skill_files_seen: Mutex<Vec<PathBuf>>,
    /// Which judge call says yes; zero never does.
    yes_on: usize,
    judged: Mutex<usize>,
    /// Like the real CLI, a resumed session reports its running total.
    sessions: Mutex<HashMap<String, f64>>,
}

impl FakeEngine {
    fn requests(&self) -> Vec<ClaudeRequest> {
        self.requests.lock().unwrap().clone()
    }

    fn request(&self, prompt: &str) -> ClaudeRequest {
        self.requests()
            .into_iter()
            .find(|r| r.prompt == prompt)
            .expect(prompt)
    }

    fn judge(&self, schema: &str) -> Value {
        let schema: Value = serde_json::from_str(schema).unwrap();
        let fields = schema["properties"].as_object().unwrap();
        if fields.contains_key("agreed") || fields.contains_key("done") {
            let mut judged = self.judged.lock().unwrap();
            *judged += 1;
            let yes = *judged == self.yes_on;
            json!({ "agreed": yes, "done": yes,
                    "conclusion": format!("conclusion {judged}"), "reason": format!("reason {judged}") })
        } else {
            fields
                .keys()
                .map(|k| (k.clone(), Value::from(format!("part for {k}"))))
                .collect()
        }
    }
}

impl Engine for FakeEngine {
    async fn run(
        &self,
        req: ClaudeRequest,
        events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        let number = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(req.clone());
            requests.len()
        };
        if let Some(dir) = &req.plugin_dir {
            let file = dir.join("skills/x/SKILL.md");
            if file.is_file() {
                self.skill_files_seen.lock().unwrap().push(file);
            }
        }
        let _ = events.send(ClaudeEvent::TextDelta("delta".into()));
        if req.helpers {
            let id = || "h1".to_string();
            for event in [
                ClaudeEvent::HelperStarted {
                    id: id(),
                    name: "Look".into(),
                    task: "look around".into(),
                },
                ClaudeEvent::HelperDoing {
                    id: id(),
                    doing: "Reading a file".into(),
                },
                ClaudeEvent::HelperEnded {
                    id: id(),
                    ok: true,
                    answer: "found it".into(),
                },
            ] {
                let _ = events.send(event);
            }
        }
        if req.prompt == "use a tool" {
            for (name, input) in [
                ("Read", json!({ "file_path": "work/report.docx" })),
                ("TodoWrite", json!({})),
            ] {
                let name = name.to_string();
                let _ = events.send(ClaudeEvent::ToolUse { name, input });
            }
        }
        let fail = req.prompt.starts_with("fail");
        let (text, cost_usd) = match &req.session {
            Session::None => (format!("out:{}", req.prompt), 0.1),
            Session::New(id) | Session::Resume(id) => {
                let mut sessions = self.sessions.lock().unwrap();
                let total = sessions.entry(id.clone()).or_default();
                *total += 0.1;
                (format!("answer {number}"), *total)
            }
        };
        Ok(NodeResult {
            subtype: if fail {
                "error_during_execution"
            } else {
                "success"
            }
            .into(),
            is_error: fail,
            text,
            structured: req.json_schema.as_deref().map(|s| self.judge(s)),
            cost_usd,
            denials: if req.prompt.starts_with("deny") {
                vec!["Write".into(), "Write".into()]
            } else {
                vec![]
            },
            ..Default::default()
        })
    }
}

fn flow(front: &str, graph: &str) -> Flow {
    parse(&format!(
        "---\nflowagent: 1\nname: t\n{front}\n---\n```flow\n{graph}\n```\n"
    ))
    .unwrap()
}

struct Ran {
    report: Result<RunReport, PreflightError>,
    engine: Arc<FakeEngine>,
    events: Vec<RunEvent>,
}

impl Ran {
    fn report(&self) -> &RunReport {
        self.report.as_ref().unwrap()
    }

    fn output(&self, node: &str) -> &str {
        &self.report().outputs[node]
    }

    fn warned(&self, text: &str) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(e, RunEvent::Warning { message, .. } if message.contains(text)))
            .count()
    }
}

async fn run_with(
    engine: FakeEngine,
    flow: Flow,
    inputs: &[(&str, &str)],
    adjust: impl FnOnce(&mut RunOptions),
) -> Ran {
    let engine = Arc::new(engine);
    let (tx, mut rx) = unbounded_channel();
    let mut opts = RunOptions {
        inputs: inputs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..Default::default()
    };
    adjust(&mut opts);
    let report = run_flow(&flow, engine.clone(), opts, tx).await;
    let mut events = Vec::new();
    while let Some(event) = rx.recv().await {
        events.push(event);
    }
    Ran {
        report,
        engine,
        events,
    }
}

async fn run(flow: Flow, inputs: &[(&str, &str)]) -> Ran {
    run_with(FakeEngine::default(), flow, inputs, |_| {}).await
}

fn yes_on(call: usize) -> FakeEngine {
    FakeEngine {
        yes_on: call,
        ..Default::default()
    }
}

const ONE: &str = "nodes: [{id: a, type: agent, prompt: hi}]";

#[tokio::test]
async fn passes_outputs_downstream() {
    let f = flow(
        "inputs: {topic: {type: text, required: true}}",
        "nodes: [{id: a, type: agent, prompt: 'hi {{inputs.topic}}'},{id: b, type: agent, prompt: 'then {{a.output}}'}]\nedges: [a -> b]",
    );
    let ran = run(f, &[("topic", "x")]).await;
    assert_eq!(ran.output("b"), "out:then out:hi x");
    assert!((ran.report().cost_usd - 0.2).abs() < 1e-9);
    assert!(ran.events.contains(&RunEvent::Text {
        node: "a".into(),
        delta: "delta".into()
    }));
}

#[tokio::test]
async fn optional_inputs_use_their_default_or_nothing() {
    let f = flow(
        "inputs: {a: {type: text, default: A}, b: {type: text}}",
        "nodes: [{id: n, type: agent, prompt: '[{{inputs.a}}{{inputs.b}}]'}]",
    );
    assert_eq!(run(f, &[]).await.output("n"), "out:[A]");
}

#[tokio::test]
async fn failure_skips_dependents_only() {
    let f = flow(
        "",
        "nodes: [{id: a, type: agent, prompt: fail},{id: b, type: agent, prompt: b},{id: c, type: agent, prompt: c},{id: d, type: agent, prompt: d}]\nedges: [a -> b, b -> d]",
    );
    let ran = run(f, &[]).await;
    let report = ran.report();
    assert_eq!(report.failed[0].0, "a");
    assert_eq!(report.skipped, ["b", "d"]);
    assert!(report.outputs.contains_key("c"));
    assert!(!report.outputs.contains_key("a"));
    assert!(ran.events.contains(&RunEvent::Skipped("b".into())));
}

#[tokio::test]
async fn budget_is_split_and_exhausted() {
    let f = flow(
        "budget_usd: 0.2",
        "nodes: [{id: a, type: agent, prompt: a},{id: b, type: agent, prompt: b},{id: c, type: agent, prompt: c, budget_usd: 0.01},{id: d, type: agent, prompt: d}]\nedges: [a -> b, a -> c, b -> d, c -> d]",
    );
    let ran = run(f, &[]).await;
    let cap = |p: &str| ran.engine.request(p).max_budget_usd.unwrap();
    assert!((cap("a") - 0.2).abs() < 1e-9);
    assert!((cap("b") - 0.05).abs() < 1e-9);
    assert!((cap("c") - 0.01).abs() < 1e-9);
    assert_eq!(ran.engine.requests().len(), 3);
    assert_eq!(ran.report().failed[0].0, "d");
    assert!(
        ran.report().failed[0].1.contains("budget"),
        "{}",
        ran.report().failed[0].1
    );
}

#[tokio::test]
async fn blocked_tools_are_warned_about_once() {
    let ran = run(flow("", "nodes: [{id: a, type: agent, prompt: deny}]"), &[]).await;
    assert_eq!(ran.warned("Write"), 1);
}

#[tokio::test]
async fn node_gets_its_skills_permissions_and_folder() {
    let work = tempfile::tempdir().unwrap();
    let skill = work.path().join(".claude/skills/x");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "S").unwrap();
    let f = flow(
        "permissions: [Read]",
        "nodes: [{id: a, type: agent, prompt: hi, model: haiku, effort: low, skills: [x]}]",
    );
    let folder = work.path().to_path_buf();
    let ran = run_with(FakeEngine::default(), f, &[], |o| o.workdir = folder).await;
    ran.report();
    let req = ran.engine.request("hi");
    assert_eq!(req.skills, ["fa-node:x"]);
    assert_eq!(req.permissions, ["Read"]);
    assert_eq!(req.model.as_deref(), Some("haiku"));
    assert_eq!(req.effort.as_deref(), Some("low"));
    assert_eq!(req.cwd, work.path());
    assert_eq!(ran.engine.skill_files_seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn only_nodes_that_list_an_mcp_server_get_it() {
    let f = flow(
        "requires: {mcp: [{name: probe, config: {command: node, args: [s.js]}}, {name: other, config: {}}]}",
        "nodes: [{id: a, type: agent, prompt: with, mcp: [probe]},{id: b, type: agent, prompt: without}]",
    );
    let ran = run(f, &[]).await;
    ran.report();
    let config: Value =
        serde_json::from_str(&ran.engine.request("with").mcp_config.unwrap()).unwrap();
    assert_eq!(
        config,
        json!({"mcpServers": {"probe": {"command": "node", "args": ["s.js"]}}})
    );
    assert_eq!(ran.engine.request("without").mcp_config, None);
}

#[tokio::test]
async fn saved_keys_stand_in_for_the_settings_in_the_file() {
    let f = flow(
        "requires: {mcp: [{name: probe, config: {command: node, env: {K: '${K}'}}}]}",
        "nodes: [{id: a, type: agent, mcp: [probe], prompt: x}]",
    );
    let ran = run_with(FakeEngine::default(), f, &[], |o| {
        let filled = json!({"command": "node", "env": {"K": "v"}});
        o.connectors.insert("probe".into(), filled);
    })
    .await;
    ran.report();
    let config: Value = serde_json::from_str(&ran.engine.request("x").mcp_config.unwrap()).unwrap();
    assert_eq!(config["mcpServers"]["probe"]["env"]["K"], "v");
}

#[tokio::test]
async fn split_same_hands_the_task_to_every_branch() {
    let f = flow(
        "inputs: {t: {type: text}}",
        "nodes: [{id: s, type: split, prompt: 'task {{inputs.t}}'},{id: a, type: agent, prompt: 'A {{s.output}}'},{id: b, type: agent, prompt: 'B {{s.output}}'}]\nedges: [s -> a, s -> b]",
    );
    let ran = run(f, &[("t", "x")]).await;
    assert_eq!(ran.output("a"), "out:A task x");
    assert_eq!(ran.output("b"), "out:B task x");
    assert_eq!(ran.engine.requests().len(), 2);
}

#[tokio::test]
async fn split_divide_gives_each_branch_its_own_part() {
    let f = flow(
        "",
        "nodes: [{id: s, type: split, mode: divide, prompt: build},{id: a, type: agent, prompt: 'A {{s.output}}'},{id: b, type: agent, prompt: 'B {{s.output}}'}]\nedges: [s -> a, s -> b]",
    );
    let ran = run(f, &[]).await;
    assert_eq!(ran.output("a"), "out:A part for a");
    assert_eq!(ran.output("b"), "out:B part for b");
    let splitter = &ran.engine.requests()[0];
    let asked = &splitter.prompt;
    // Each worker is described by its own prompt, to be answered with instructions.
    for expected in [
        "build",
        "- a: A [its assignment]",
        "Do not do the task yourself",
    ] {
        assert!(asked.contains(expected), "{expected} missing: {asked}");
    }
    assert!(splitter
        .json_schema
        .as_deref()
        .unwrap()
        .contains("\"required\""));
    assert!(ran.output("s").contains("part for a") && ran.output("s").contains("part for b"));
}

#[tokio::test]
async fn merge_is_given_every_result_and_its_strategy() {
    for (strategy, word) in [
        ("combine", "Combine"),
        ("pick_best", "best"),
        ("vote", "most"),
    ] {
        let f = flow(
            "",
            &format!("nodes: [{{id: a, type: agent, prompt: one}},{{id: b, type: agent, prompt: two}},{{id: m, type: merge, strategy: {strategy}, prompt: 'be brief'}}]\nedges: [a -> m, b -> m]"),
        );
        let ran = run(f, &[]).await;
        let asked = ran.engine.requests()[2].prompt.clone();
        for expected in [word, "be brief", "## a\nout:one", "## b\nout:two"] {
            assert!(asked.contains(expected), "{expected} missing: {asked}");
        }
        assert!(ran.output("m").starts_with("out:"));
    }
}

const DEBATE: &str = "nodes: [{id: d, type: debate, prompt: 'tabs or spaces', max_rounds: 3, participants: [{model: sonnet, role: Purist}, {model: opus}]}]";

#[tokio::test]
async fn debate_takes_turns_in_separate_sessions_until_they_agree() {
    let ran = run_with(yes_on(2), flow("", DEBATE), &[], |_| {}).await;
    let turns: Vec<_> = ran
        .engine
        .requests()
        .into_iter()
        .filter(|r| r.session != Session::None)
        .collect();
    assert_eq!(turns.len(), 4);
    let (Session::New(first), Session::New(second)) = (&turns[0].session, &turns[1].session) else {
        panic!("round one starts the sessions");
    };
    assert_ne!(first, second);
    assert_eq!(turns[2].session, Session::Resume(first.clone()));
    assert_eq!(turns[3].session, Session::Resume(second.clone()));
    assert!(turns[0].prompt.contains("tabs or spaces") && turns[0].prompt.contains("Purist"));
    assert!(turns[1].prompt.contains("answer 1"), "{}", turns[1].prompt);
    // Second round: each hears what the other said since it last spoke.
    assert!(turns[2].prompt.contains("answer 2"), "{}", turns[2].prompt);
    assert_eq!(turns[0].model.as_deref(), Some("sonnet"));
    assert_eq!(turns[1].model.as_deref(), Some("opus"));
    let judge = ran
        .engine
        .requests()
        .into_iter()
        .find(|r| r.json_schema.is_some())
        .unwrap();
    assert_eq!(judge.model.as_deref(), Some("haiku"));
    assert_eq!(ran.output("d"), "conclusion 2");
    // Four turns and two verdicts; running totals are not counted twice.
    assert!(
        (ran.report().cost_usd - 0.6).abs() < 1e-9,
        "{}",
        ran.report().cost_usd
    );
    assert_eq!(ran.warned("agreement"), 0);
}

#[tokio::test]
async fn debate_without_agreement_stops_at_the_limit_and_says_so() {
    let ran = run(flow("", DEBATE), &[]).await;
    assert_eq!(ran.engine.requests().len(), 3 * 2 + 3);
    assert_eq!(ran.output("d"), "conclusion 3");
    assert_eq!(ran.warned("agreement"), 1);
}

#[tokio::test]
async fn debate_by_rounds_is_judged_once_at_the_end() {
    let graph = DEBATE.replace("max_rounds: 3", "max_rounds: 2, stop: rounds");
    let ran = run(flow("", &graph), &[]).await;
    assert_eq!(ran.engine.requests().len(), 2 * 2 + 1);
    assert_eq!(ran.warned("agreement"), 0);
}

const LOOP: &str = "nodes:\n  - id: l\n    type: loop\n    max_iterations: 3\n    until: it is good\n    body:\n      nodes: [{id: y, type: agent, prompt: '[{{l.output}}][{{l.feedback}}]'}]\n  - {id: after, type: agent, prompt: 'got {{l.output}}'}\nedges: [l -> after]";

#[tokio::test]
async fn loop_repeats_with_the_last_result_and_notes_until_done() {
    let ran = run_with(yes_on(2), flow("", LOOP), &[], |_| {}).await;
    let prompts: Vec<_> = ran
        .engine
        .requests()
        .into_iter()
        .map(|r| r.prompt)
        .collect();
    assert_eq!(prompts[0], "[][]");
    assert!(prompts[1].contains("it is good") && prompts[1].contains("out:[][]"));
    assert_eq!(prompts[2], "[out:[][]][reason 1]");
    assert_eq!(ran.output("l"), "out:[out:[][]][reason 1]");
    assert_eq!(ran.output("after"), format!("out:got {}", ran.output("l")));
    assert_eq!(ran.warned("without"), 0);
    assert!(ran.events.iter().any(|e| matches!(e, RunEvent::Progress { node, message } if node == "l" && message.contains('2'))));
}

#[tokio::test]
async fn loop_stops_at_its_limit_and_keeps_the_last_result() {
    let ran = run(flow("", LOOP), &[]).await;
    assert_eq!(ran.engine.requests().len(), 3 * 2 + 1);
    assert!(ran.report().outputs.contains_key("after"));
    assert_eq!(ran.warned("without"), 1);
}

#[tokio::test]
async fn a_failure_inside_a_loop_fails_the_loop() {
    let graph = LOOP.replace("'[{{l.output}}][{{l.feedback}}]'", "fail");
    let ran = run(flow("", &graph), &[]).await;
    assert!(ran
        .report()
        .failed
        .iter()
        .any(|(node, why)| node == "l" && why.contains('y')));
    assert_eq!(ran.report().skipped, ["after"]);
    assert_eq!(ran.engine.requests().len(), 1);
}

#[tokio::test]
async fn a_loop_cannot_spend_past_the_budget() {
    let ran = run(flow("budget_usd: 0.3", LOOP), &[]).await;
    assert!(
        ran.engine.requests().len() <= 3,
        "{}",
        ran.engine.requests().len()
    );
    assert!(ran
        .report()
        .failed
        .iter()
        .any(|(_, why)| why.contains("budget")));
}

const GATE: &str = "nodes: [{id: a, type: agent, prompt: plan},{id: g, type: checkpoint, message: 'ok?'},{id: b, type: agent, prompt: 'do {{g.output}}'}]\nedges: [a -> g, g -> b]";

#[tokio::test]
async fn checkpoint_passes_on_what_was_approved() {
    let ran = run_with(FakeEngine::default(), flow("", GATE), &[], |o| {
        o.approve = Some(Approver::new(|point| async move {
            assert_eq!((point.node.as_str(), point.message.as_str()), ("g", "ok?"));
            assert!(!point.plan);
            Some(format!("edited {}", point.input))
        }));
    })
    .await;
    assert_eq!(ran.output("b"), "out:do edited out:plan");
}

#[tokio::test]
async fn a_rejected_checkpoint_stops_what_follows() {
    let ran = run_with(FakeEngine::default(), flow("", GATE), &[], |o| {
        o.approve = Some(Approver::new(|_| async { None }));
    })
    .await;
    assert_eq!(ran.report().failed[0].0, "g");
    assert_eq!(ran.report().skipped, ["b"]);
}

#[tokio::test]
async fn preflight_blocks_before_spending() {
    let needs = "inputs: {topic: {type: text, required: true}}";
    type Case = (
        Flow,
        &'static [(&'static str, &'static str)],
        fn(&PreflightError) -> bool,
    );
    let looped = "nodes: [{id: l, type: loop, max_iterations: 1, until: u, body: {nodes: [{id: y, type: agent, prompt: x, skills: [no-such-skill-zz]}]}}]";
    let cases: Vec<Case> = vec![
        (flow(needs, ONE), &[], |e| {
            matches!(e, PreflightError::MissingInput(_))
        }),
        (flow("", ONE), &[("zzz", "1")], |e| {
            matches!(e, PreflightError::UnknownInput(_))
        }),
        (
            flow("", "nodes: [{id: a, type: agent, prompt: '{{b.output}}'}]"),
            &[],
            |e| matches!(e, PreflightError::Invalid(_)),
        ),
        (flow("", GATE), &[], |e| {
            matches!(e, PreflightError::NeedsApproval(_))
        }),
        (flow("", looped), &[], |e| {
            matches!(e, PreflightError::Skill { .. })
        }),
    ];
    for (f, inputs, expected) in cases {
        let ran = run(f, inputs).await;
        let error = ran.report.unwrap_err();
        assert!(expected(&error), "{error}");
        assert!(ran.engine.requests.lock().unwrap().is_empty(), "{error}");
    }
}

#[tokio::test]
async fn flow_values_cannot_smuggle_command_line_flags() {
    const FLAG: &str = "'--dangerously-skip-permissions'";
    let bad = [
        (format!("permissions: [{FLAG}]"), ONE.to_string()),
        ("permissions: ['Bash(a),Write(b)']".into(), ONE.into()),
        ("permissions: ['Read,Bash']".into(), ONE.into()),
        (String::new(), format!("nodes: [{{id: a, type: agent, prompt: hi, model: {FLAG}}}]")),
        (String::new(), "nodes: [{id: a, type: agent, prompt: hi, effort: '-x'}]".into()),
        (String::new(), format!("nodes: [{{id: d, type: debate, prompt: t, participants: [{{}}, {{model: {FLAG}}}]}}]")),
        (String::new(), format!("nodes: [{{id: d, type: debate, prompt: t, judge_model: {FLAG}, participants: [{{}}, {{}}]}}]")),
        (String::new(), format!("nodes: [{{id: l, type: loop, max_iterations: 1, until: u, judge_model: {FLAG}, body: {{nodes: [{{id: y, type: agent, prompt: x}}]}}}}]")),
        (String::new(), format!("nodes: [{{id: a, type: agent, prompt: x}},{{id: m, type: merge, model: {FLAG}}}]\nedges: [a -> m]")),
    ];
    for (front, graph) in bad {
        let ran = run(flow(&front, &graph), &[]).await;
        let error = ran.report.unwrap_err();
        assert!(
            matches!(error, PreflightError::BadValue { .. }),
            "{front}{graph}: {error}"
        );
    }
    let fine = flow(
        "permissions: [Read, 'Bash(git log *)', mcp__github__get_issue]",
        "nodes: [{id: a, type: agent, prompt: hi, model: 'claude-opus-5[1m]'}]",
    );
    assert!(run(fine, &[]).await.report.is_ok());
}

#[tokio::test]
async fn judges_and_splitters_get_no_tools() {
    let f = flow(
        "permissions: [Read, Bash]",
        "nodes: [{id: s, type: split, mode: divide, prompt: build},{id: a, type: agent, prompt: x},{id: d, type: debate, prompt: t, max_rounds: 1, participants: [{}, {}]}]\nedges: [s -> a, s -> d]",
    );
    let ran = run(f, &[]).await;
    ran.report();
    for request in ran.engine.requests() {
        let expected: &[&str] = if request.json_schema.is_some() {
            &[]
        } else {
            &["Read", "Bash"]
        };
        assert_eq!(request.permissions, expected, "{}", request.prompt);
    }
}

#[tokio::test]
async fn steps_get_the_hooked_plugin_and_judges_do_not() {
    let hooked = Hooked {
        plugin: "saver".into(),
        env: Vec::new(),
    };
    let f = flow(
        "",
        "nodes: [{id: d, type: debate, prompt: t, max_rounds: 1, participants: [{}, {}]}]",
    );
    let ran = run_with(FakeEngine::default(), f, &[], |opts| {
        opts.hooked = Some(hooked.clone())
    })
    .await;
    ran.report();
    let requests = ran.engine.requests();
    assert!(requests.iter().any(|r| r.json_schema.is_some()));
    for request in requests {
        let expected = request.json_schema.is_none().then(|| hooked.clone());
        assert_eq!(request.hooked, expected, "{}", request.prompt);
    }
}

const PLANNED: &str =
    "nodes: [{id: a, type: agent, mode: plan, browser: true, mcp: [probe], prompt: tidy}]";
const PLANNED_FRONT: &str = "permissions: [Read, Write, 'Bash(git *)', WebSearch]\nrequires: {mcp: [{name: probe, config: {command: node}}]}";

#[tokio::test]
async fn a_plan_step_works_only_after_its_plan_is_approved() {
    let ran = run_with(
        FakeEngine::default(),
        flow(PLANNED_FRONT, PLANNED),
        &[],
        |o| {
            o.approve = Some(Approver::new(|point| async move {
                assert_eq!(point.node, "a");
                assert!(point.plan);
                assert!(point.message.contains("plan"), "{}", point.message);
                assert_eq!(point.input, "answer 1");
                Some("my own plan".into())
            }));
        },
    )
    .await;
    assert_eq!(ran.output("a"), "answer 2");
    // A resumed session reports its running total, which is not paid twice.
    assert!((ran.report().cost_usd - 0.2).abs() < 1e-9);

    let requests = ran.engine.requests();
    let (look, work) = (&requests[0], &requests[1]);
    assert_eq!(look.mode, StepMode::Plan);
    assert_eq!(look.permissions, ["Read", "WebSearch"]);
    assert_eq!(look.mcp_config, None);
    assert_eq!(look.browser, Browser::Look);
    assert!(look.prompt.contains("tidy") && look.prompt.contains("plan"));
    let Session::New(id) = &look.session else {
        panic!("{:?}", look.session);
    };

    assert_eq!(work.mode, StepMode::Safe);
    assert_eq!(work.session, Session::Resume(id.clone()));
    assert_eq!(
        work.permissions,
        ["Read", "Write", "Bash(git *)", "WebSearch"]
    );
    assert!(work.mcp_config.is_some());
    assert_eq!(work.mcp_allow, ["probe"]);
    assert_eq!(work.browser, Browser::Full);
    assert!(work.prompt.contains("my own plan"), "{}", work.prompt);
}

#[tokio::test]
async fn a_rejected_plan_does_no_work() {
    let ran = run_with(
        FakeEngine::default(),
        flow(PLANNED_FRONT, PLANNED),
        &[],
        |o| {
            o.approve = Some(Approver::new(|_| async { None }));
        },
    )
    .await;
    assert_eq!(ran.report().failed[0].0, "a");
    assert!(ran.report().failed[0].1.contains("rejected"));
    assert_eq!(ran.engine.requests().len(), 1);
}

#[tokio::test]
async fn a_plan_step_with_nobody_to_approve_it_costs_nothing() {
    let ran = run(flow(PLANNED_FRONT, PLANNED), &[]).await;
    let error = ran.report.unwrap_err();
    assert!(matches!(error, PreflightError::NeedsApproval(_)), "{error}");
    assert!(ran.engine.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn mode_browser_and_servers_reach_the_call() {
    let f = flow(
        "requires: {mcp: [{name: probe, config: {command: node}}]}",
        "nodes: [{id: a, type: agent, mode: auto, browser: true, mcp: [probe], prompt: go},{id: b, type: agent, prompt: plain}]",
    );
    let ran = run(f, &[]).await;
    ran.report();
    let go = ran.engine.request("go");
    assert_eq!((go.mode, go.browser), (StepMode::Auto, Browser::Full));
    assert_eq!(go.mcp_allow, ["probe"]);
    let plain = ran.engine.request("plain");
    assert_eq!((plain.mode, plain.browser), (StepMode::Safe, Browser::Off));
    assert!(plain.mcp_allow.is_empty());
}

#[tokio::test]
async fn effort_reaches_every_kind_of_step() {
    let f = flow(
        "",
        "nodes: [{id: s, type: split, mode: divide, effort: low, prompt: build},{id: a, type: agent, prompt: x},{id: b, type: agent, prompt: y},{id: m, type: merge, effort: high},{id: d, type: debate, prompt: t, max_rounds: 1, participants: [{effort: max}, {effort: medium}]}]\nedges: [s -> a, s -> b, a -> m, b -> m, m -> d]",
    );
    let ran = run(f, &[]).await;
    ran.report();
    let efforts: Vec<Option<String>> = ran
        .engine
        .requests()
        .into_iter()
        .filter(|r| r.effort.is_some())
        .map(|r| r.effort)
        .collect();
    let expected = ["low", "high", "max", "medium"].map(|e| Some(e.to_string()));
    assert_eq!(efforts, expected);
}

#[tokio::test]
async fn an_unknown_effort_is_refused_everywhere() {
    for graph in [
        "nodes: [{id: a, type: agent, prompt: x, effort: turbo}]",
        "nodes: [{id: a, type: agent, prompt: x},{id: m, type: merge, effort: turbo}]\nedges: [a -> m]",
        "nodes: [{id: d, type: debate, prompt: t, participants: [{}, {effort: turbo}]}]",
    ] {
        let error = run(flow("", graph), &[]).await.report.unwrap_err();
        assert!(matches!(error, PreflightError::BadValue { .. }), "{graph}: {error}");
    }
}

const GROUP: &str = "nodes:\n  - {id: a, type: agent, prompt: first}\n  - id: g\n    type: flow\n    body:\n      nodes:\n        - {id: y, type: agent, prompt: 'in {{a.output}}'}\n        - {id: z, type: agent, prompt: 'then {{y.output}}'}\n      edges: [y -> z]\n  - {id: after, type: agent, prompt: 'got {{g.output}}'}\nedges: [a -> g, g -> after]";

#[tokio::test]
async fn a_flow_step_runs_its_steps_once_and_hands_on_the_result() {
    let ran = run(flow("", GROUP), &[]).await;
    let prompts: Vec<_> = ran
        .engine
        .requests()
        .into_iter()
        .map(|r| r.prompt)
        .collect();
    assert_eq!(
        prompts,
        [
            "first",
            "in out:first",
            "then out:in out:first",
            "got out:then out:in out:first"
        ]
    );
    assert_eq!(ran.output("g"), "out:then out:in out:first");
    assert!(ran.report().failed.is_empty());
    // Its card shows it is working, without claiming a call of its own.
    assert!(ran
        .events
        .iter()
        .any(|e| matches!(e, RunEvent::Progress { node, .. } if node == "g")));
    assert!(!ran
        .events
        .iter()
        .any(|e| matches!(e, RunEvent::Started(id) if id == "g")));
    // Each call's cost is counted once.
    assert!(
        (ran.report().cost_usd - 0.4).abs() < 1e-9,
        "{}",
        ran.report().cost_usd
    );
}

#[tokio::test]
async fn a_failure_inside_a_flow_step_fails_it_and_skips_what_follows() {
    let graph = GROUP.replace("'in {{a.output}}'", "fail");
    let ran = run(flow("", &graph), &[]).await;
    assert!(ran
        .report()
        .failed
        .iter()
        .any(|(node, why)| node == "g" && why.contains('y')));
    assert!(ran.report().skipped.contains(&"after".to_string()));
}

#[test]
fn a_checkpoint_inside_a_flow_step_still_needs_a_person() {
    let graph = "nodes: [{id: g, type: flow, body: {nodes: [{id: c, type: checkpoint}]}}]";
    let refused = preflight(&flow("", graph), &RunOptions::default()).unwrap_err();
    assert!(
        matches!(refused, PreflightError::NeedsApproval(ref node) if node == "c"),
        "{refused}"
    );
}

#[test]
fn a_missing_skill_inside_a_flow_step_is_found_before_anything_runs() {
    let graph = "nodes: [{id: g, type: flow, body: {nodes: [{id: y, type: agent, prompt: x, skills: [no-such-skill-zz]}]}}]";
    let refused = check(&flow("", graph), &std::env::temp_dir()).unwrap_err();
    assert!(
        refused.to_string().contains("no-such-skill-zz"),
        "{refused}"
    );
}

fn helper_news(ran: &Ran) -> Vec<(&str, &str, &HelperNews)> {
    ran.events
        .iter()
        .filter_map(|event| match event {
            RunEvent::Helper { node, id, news } => Some((node.as_str(), id.as_str(), news)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_step_with_helpers_on_passes_on_their_news() {
    let f = flow(
        "",
        "nodes: [{id: a, type: agent, helpers: true, prompt: go},{id: b, type: agent, prompt: plain}]",
    );
    let ran = run(f, &[]).await;
    ran.report();
    assert!(ran.engine.request("go").helpers);
    assert!(!ran.engine.request("plain").helpers);
    assert_eq!(
        helper_news(&ran),
        [
            (
                "a",
                "h1",
                &HelperNews::Started {
                    name: "Look".into(),
                    task: "look around".into()
                }
            ),
            (
                "a",
                "h1",
                &HelperNews::Doing {
                    doing: "Reading a file".into()
                }
            ),
            (
                "a",
                "h1",
                &HelperNews::Ended {
                    ok: true,
                    answer: "found it".into()
                }
            ),
        ]
    );
    // What a helper found stays out of the step's own answer.
    assert_eq!(ran.output("a"), "out:go");
}

#[tokio::test]
async fn a_plan_step_has_helpers_only_for_the_approved_work() {
    let ran = run_with(
        FakeEngine::default(),
        flow(
            "permissions: [Read]",
            "nodes: [{id: a, type: agent, mode: plan, helpers: true, prompt: tidy}]",
        ),
        &[],
        |o| {
            o.approve = Some(Approver::new(|_| async { Some("go on".into()) }));
        },
    )
    .await;
    ran.report();
    let requests = ran.engine.requests();
    assert_eq!((requests[0].helpers, requests[1].helpers), (false, true));
}

#[test]
fn helper_news_has_the_shape_the_window_reads() {
    let event = RunEvent::Helper {
        node: "a".into(),
        id: "h1".into(),
        news: HelperNews::Doing { doing: "x".into() },
    };
    assert_eq!(
        serde_json::to_value(&event).unwrap(),
        json!({"kind": "helper", "data": {"node": "a", "id": "h1", "news": {"state": "doing", "doing": "x"}}})
    );
}

#[tokio::test]
async fn what_a_step_is_doing_is_passed_on() {
    let ran = run(
        flow("", "nodes: [{id: a, type: agent, prompt: use a tool}]"),
        &[],
    )
    .await;
    let doing: Vec<(&str, &str)> = ran
        .events
        .iter()
        .filter_map(|event| match event {
            RunEvent::Doing { node, doing } => Some((node.as_str(), doing.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(doing, [("a", "Reading report.docx")]);
    let sent = RunEvent::Doing {
        node: "a".into(),
        doing: "Reading a file".into(),
    };
    assert_eq!(
        serde_json::to_value(sent).unwrap(),
        json!({ "kind": "doing", "data": { "node": "a", "doing": "Reading a file" } })
    );
}

fn given(ran: &Ran) -> Vec<(String, String)> {
    ran.events
        .iter()
        .filter_map(|event| match event {
            RunEvent::Given { node, text } => Some((node.clone(), text.clone())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn each_step_says_what_it_was_given() {
    let f = flow(
        "",
        "nodes: [{id: a, type: agent, prompt: hi},{id: b, type: agent, prompt: 'then {{a.output}}'}]\nedges: [a -> b]",
    );
    let ran = run(f, &[]).await;
    assert_eq!(
        given(&ran),
        [
            ("a".into(), "hi".into()),
            ("b".into(), "then out:hi".into())
        ]
    );
}

#[tokio::test]
async fn a_judge_is_not_what_a_step_was_given() {
    let f = flow(
        "",
        "nodes: [{id: s, type: split, mode: divide, prompt: build},{id: a, type: agent, prompt: x},{id: b, type: agent, prompt: y}]\nedges: [s -> a, s -> b]",
    );
    let ran = run(f, &[]).await;
    ran.report();
    let steps: Vec<String> = given(&ran).into_iter().map(|(node, _)| node).collect();
    assert_eq!(steps.iter().filter(|node| *node == "s").count(), 1);
    let ran = run_with(
        yes_on(1),
        flow(
            "",
            "nodes: [{id: again, type: loop, max_iterations: 2, until: good, body: {nodes: [{id: in, type: agent, prompt: go}], edges: []}}]",
        ),
        &[],
        |_| {},
    )
    .await;
    ran.report();
    let steps: Vec<String> = given(&ran).into_iter().map(|(node, _)| node).collect();
    assert_eq!(steps, ["in"]);
}

/// What a run leaves for the next one: each finished step's result.
fn ready(ran: &Ran) -> BTreeMap<String, Ready> {
    let mut ready = BTreeMap::new();
    for event in &ran.events {
        match event {
            RunEvent::Fingerprint {
                node,
                fingerprint,
                parts,
            } => {
                let step = ready.entry(node.clone()).or_insert_with(Ready::default);
                step.fingerprint = fingerprint.clone();
                step.parts = parts.clone();
            }
            RunEvent::Finished { node, output, .. } => {
                if let Some(step) = ready.get_mut(node) {
                    step.output = output.clone();
                }
            }
            _ => {}
        }
    }
    ready
}

async fn again(flow: Flow, earlier: &Ran) -> Ran {
    let ready = ready(earlier);
    run_with(FakeEngine::default(), flow, &[], |o| o.ready = ready).await
}

fn prompts(ran: &Ran) -> Vec<String> {
    ran.engine
        .requests()
        .into_iter()
        .map(|r| r.prompt)
        .collect()
}

fn kept(ran: &Ran) -> Vec<String> {
    ran.events
        .iter()
        .filter_map(|e| match e {
            RunEvent::Kept(node) => Some(node.clone()),
            _ => None,
        })
        .collect()
}

const CHAIN: &str = "nodes: [{id: a, type: agent, prompt: one},{id: b, type: agent, prompt: 'two {{a.output}}'},{id: c, type: agent, prompt: 'three {{b.output}}'}]\nedges: [a -> b, b -> c]";

#[tokio::test]
async fn finished_steps_that_have_not_changed_are_not_run_again() {
    let broken = CHAIN.replace("three", "fail");
    let first = run(flow("", &broken), &[]).await;
    assert_eq!(first.report().failed[0].0, "c");

    let ran = again(flow("", CHAIN), &first).await;
    assert_eq!(prompts(&ran), ["three out:two out:one"]);
    assert_eq!(kept(&ran), ["a", "b"]);
    assert_eq!(ran.output("b"), "out:two out:one");
    assert!((ran.report().cost_usd - 0.1).abs() < 1e-9);
    // A kept step ends like any other, at no cost, and can be kept next time.
    assert!(ran.events.contains(&RunEvent::Finished {
        node: "a".into(),
        cost_usd: 0.0,
        input_tokens: 0,
        output_tokens: 0,
        output: "out:one".into(),
    }));
    assert!(!ran.events.contains(&RunEvent::Started("a".into())));
    assert_eq!(ready(&ran).len(), 3);
}

#[tokio::test]
async fn a_step_runs_again_when_it_or_something_before_it_changed() {
    let first = run(flow("", CHAIN), &[]).await;
    let last = CHAIN.replace("three", "third");
    assert_eq!(
        prompts(&again(flow("", &last), &first).await),
        ["third out:two out:one"]
    );
    // What the first step says changed, so the ones after it were handed
    // something else.
    let start = CHAIN.replace("prompt: one", "prompt: uno");
    let ran = again(flow("", &start), &first).await;
    assert_eq!(prompts(&ran).len(), 3);
    assert!(kept(&ran).is_empty());
}

#[tokio::test]
async fn a_step_runs_again_when_the_run_is_set_up_differently() {
    let step = |front: &str| flow(front, "nodes: [{id: a, type: agent, prompt: hi}]");
    let asks = "inputs: {topic: {type: text}}";
    let first = run(step(asks), &[("topic", "x")]).await;

    let earlier = ready(&first);
    let same = run_with(FakeEngine::default(), step(asks), &[("topic", "x")], |o| {
        o.ready = earlier.clone()
    })
    .await;
    assert_eq!(kept(&same), ["a"]);

    let another_answer = run_with(FakeEngine::default(), step(asks), &[("topic", "y")], |o| {
        o.ready = earlier.clone()
    })
    .await;
    assert!(kept(&another_answer).is_empty());

    let allowed_more = format!("{asks}\npermissions: [Write]");
    let ran = run_with(
        FakeEngine::default(),
        step(&allowed_more),
        &[("topic", "x")],
        |o| o.ready = earlier.clone(),
    )
    .await;
    assert!(kept(&ran).is_empty());

    let elsewhere = tempfile::tempdir().unwrap();
    let folder = elsewhere.path().to_path_buf();
    let ran = run_with(FakeEngine::default(), step(asks), &[("topic", "x")], |o| {
        o.ready = earlier.clone();
        o.workdir = folder;
    })
    .await;
    assert!(kept(&ran).is_empty());
}

#[tokio::test]
async fn a_pause_asks_again_and_a_repeat_is_kept_whole() {
    let graph = "nodes: [{id: ask, type: checkpoint, message: ok?},{id: again, type: loop, max_iterations: 1, until: good, body: {nodes: [{id: in, type: agent, prompt: go}], edges: []}}]\nedges: [ask -> again]";
    let first = run_with(yes_on(1), flow("", graph), &[], |o| {
        o.approve = Some(Approver::auto())
    })
    .await;
    first.report();
    assert_eq!(ready(&first).keys().collect::<Vec<_>>(), ["again"]);
    let earlier = ready(&first);
    let ran = run_with(FakeEngine::default(), flow("", graph), &[], |o| {
        o.approve = Some(Approver::auto());
        o.ready = earlier;
    })
    .await;
    assert_eq!(kept(&ran), ["again"]);
    assert!(ran.engine.requests().is_empty());
}

#[tokio::test]
async fn a_step_that_names_a_removed_app_is_refused_before_anything_is_paid() {
    let front = "requires: {mcp: [{name: crm, config: {app: crm}}]}";
    let ran = run(
        flow(
            front,
            "nodes: [{id: a, type: agent, prompt: look, mcp: [crm]}]",
        ),
        &[],
    )
    .await;
    assert!(
        matches!(&ran.report, Err(PreflightError::AppRemoved { node, server }) if node == "a" && server == "crm")
    );
    assert!(ran.engine.requests().is_empty());

    // One that no step uses is no reason to refuse.
    let ran = run(
        flow(front, "nodes: [{id: a, type: agent, prompt: look}]"),
        &[],
    )
    .await;
    ran.report();
}

#[tokio::test]
async fn a_kept_split_hands_each_branch_the_same_part_as_before() {
    let graph = "nodes: [{id: s, type: split, mode: divide, prompt: build},{id: a, type: agent, prompt: 'do {{s.output}}'},{id: b, type: agent, prompt: 'make {{s.output}}'},{id: c, type: agent, prompt: 'join {{a.output}}'}]\nedges: [s -> a, s -> b, a -> c, b -> c]";
    let first = run(flow("", graph), &[]).await;
    first.report();
    let changed = graph.replace("make", "remake");
    let ran = again(flow("", &changed), &first).await;
    assert_eq!(kept(&ran), ["s", "a"]);
    assert_eq!(prompts(&ran)[0], "remake part for b");
    assert_eq!(prompts(&ran).len(), 2);
}

const TOOL_FRONT: &str = "requires: {tools: [{name: leads, repo: someone/lead-finder, ref: 0123456789abcdef0123456789abcdef01234567, run: python main.py, env: [LEADS_KEY]}]}";
const TOOL_STEPS: &str = "nodes: [{id: a, type: agent, prompt: find, tools: [leads]},{id: b, type: agent, prompt: plain}]";

fn tool_host(dir: &std::path::Path) -> ToolHost {
    ToolHost {
        program: "C:/flow/flowagent.exe".into(),
        dir: dir.into(),
        env: BTreeMap::from([(
            "leads".to_string(),
            BTreeMap::from([("LEADS_KEY".to_string(), "k".to_string())]),
        )]),
    }
}

fn installed_tool(dir: &std::path::Path) -> PathBuf {
    let folder = dir.join("leads-0123456");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(flow_core::TOOL_READY), "").unwrap();
    folder
}

#[tokio::test]
async fn a_step_reaches_its_tool_through_a_connector_flowagent_serves() {
    let tools = tempfile::tempdir().unwrap();
    let folder = installed_tool(tools.path());
    let ran = run_with(
        FakeEngine::default(),
        flow(TOOL_FRONT, TOOL_STEPS),
        &[],
        |o| o.tools = Some(tool_host(tools.path())),
    )
    .await;
    ran.report();
    let request = ran.engine.request("find");
    let config: Value = serde_json::from_str(&request.mcp_config.unwrap()).unwrap();
    let server = &config["mcpServers"]["tool-leads"];
    assert_eq!(server["command"], "C:/flow/flowagent.exe");
    assert_eq!(
        server["args"],
        json!([
            "tool-mcp",
            "--dir",
            folder.to_string_lossy(),
            "--run",
            "python main.py",
            "--name",
            "leads",
            "--keep",
            "LEADS_KEY"
        ])
    );
    assert_eq!(server["env"]["LEADS_KEY"], "k");
    assert_eq!(request.mcp_allow, ["tool-leads"]);
    assert_eq!(ran.engine.request("plain").mcp_config, None);
}

#[tokio::test]
async fn a_tool_that_is_not_installed_stops_the_run_before_it_starts() {
    let tools = tempfile::tempdir().unwrap();
    let ran = run_with(
        FakeEngine::default(),
        flow(TOOL_FRONT, TOOL_STEPS),
        &[],
        |o| o.tools = Some(tool_host(tools.path())),
    )
    .await;
    assert!(
        matches!(&ran.report, Err(PreflightError::ToolMissing { tool, .. }) if tool == "leads"),
        "{:?}",
        ran.report.as_ref().err()
    );
    assert!(ran.engine.requests().is_empty());
}

#[tokio::test]
async fn a_program_that_cannot_serve_tools_refuses_a_flow_that_uses_them() {
    let ran = run(flow(TOOL_FRONT, TOOL_STEPS), &[]).await;
    assert!(
        matches!(&ran.report, Err(PreflightError::NoToolHost(node)) if node == "a"),
        "{:?}",
        ran.report.as_ref().err()
    );
}

#[tokio::test]
async fn a_changed_run_line_is_a_changed_step() {
    let tools = tempfile::tempdir().unwrap();
    installed_tool(tools.path());
    let print = |front: String| {
        let f = flow(&front, TOOL_STEPS);
        let tools = tools.path().to_path_buf();
        async move {
            let ran = run_with(FakeEngine::default(), f, &[], |o| {
                o.tools = Some(tool_host(&tools))
            })
            .await;
            ready(&ran)["a"].fingerprint.clone()
        }
    };
    let before = print(TOOL_FRONT.to_string()).await;
    let other = TOOL_FRONT.replace("run: python main.py", "run: python other.py");
    assert_ne!(before, print(other).await);
}

#[tokio::test]
async fn an_output_step_hands_on_what_feeds_it_without_asking_a_model() {
    let graph = "nodes: [{id: a, type: agent, prompt: draw},{id: shown, type: output, show: image}]\nedges: [a -> shown]";
    let engine = FakeEngine::default();
    let ran = run_with(engine, flow("", graph), &[], |_| {}).await;
    assert_eq!(ran.output("shown"), "out:draw");
    assert!(ran.report().failed.is_empty());
}

#[tokio::test]
async fn an_output_step_can_say_what_to_show() {
    let graph = "nodes: [{id: a, type: agent, prompt: draw},{id: shown, type: output, from: 'Here it is: {{a.output}}'}]\nedges: [a -> shown]";
    let ran = run_with(FakeEngine::default(), flow("", graph), &[], |_| {}).await;
    assert_eq!(ran.output("shown"), "Here it is: out:draw");
}
