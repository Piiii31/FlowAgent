//! What a step may not go past: its turns, its time, its tool calls, and doing the
//! same thing over and over. A step that reaches one ends with words that say which.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flow_core::parse;
use flow_runner::*;
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

enum End {
    Says(&'static str),
    /// Never ends by itself: only a guard can stop it.
    Hangs,
    /// Claude's own turn limit was reached.
    OutOfTurns {
        called_an_error: bool,
    },
    TimedOut(Duration),
    OverBudget,
}

struct Turn {
    tools: Vec<(&'static str, Value)>,
    end: End,
}

fn turn(tools: Vec<(&'static str, Value)>, end: End) -> Turn {
    Turn { tools, end }
}

fn calls(count: usize) -> Vec<(&'static str, Value)> {
    (0..count)
        .map(|n| ("Read", json!({ "file_path": format!("file{n}.txt") })))
        .collect()
}

/// Stands in for Claude, following a script. After the script it answers `done`.
struct Scripted {
    turns: Mutex<VecDeque<Turn>>,
    seen: Mutex<Vec<ClaudeRequest>>,
}

impl Engine for Scripted {
    async fn run(
        &self,
        req: ClaudeRequest,
        events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        self.seen.lock().unwrap().push(req);
        let turn = self.turns.lock().unwrap().pop_front();
        let Some(turn) = turn else {
            return Ok(says("done"));
        };
        for (name, input) in turn.tools {
            let _ = events.send(ClaudeEvent::ToolUse {
                name: name.into(),
                input,
            });
            // Lets the run hear about it while this is still going on.
            tokio::task::yield_now().await;
        }
        match turn.end {
            End::Says(text) => Ok(says(text)),
            End::Hangs => {
                tokio::time::sleep(Duration::from_secs(20)).await;
                Ok(says("it was never stopped"))
            }
            End::OutOfTurns { called_an_error } => Ok(NodeResult {
                subtype: "error_max_turns".into(),
                is_error: called_an_error,
                cost_usd: 0.1,
                ..Default::default()
            }),
            End::TimedOut(after) => Err(EngineError::Timeout(after)),
            End::OverBudget => Ok(NodeResult {
                subtype: "error_max_budget_usd".into(),
                is_error: true,
                cost_usd: 0.5,
                ..Default::default()
            }),
        }
    }
}

fn says(text: &str) -> NodeResult {
    NodeResult {
        subtype: "success".into(),
        text: text.into(),
        cost_usd: 0.1,
        ..Default::default()
    }
}

struct Ran {
    report: RunReport,
    engine: Arc<Scripted>,
    took: Duration,
}

fn flow(step: &str) -> flow_core::Flow {
    parse(&format!(
        "---\nflowagent: 1\nname: t\n---\n```flow\nnodes: [{{id: a, type: agent, prompt: work, {step}}}]\nedges: []\n```\n"
    ))
    .unwrap()
}

async fn run(step: &str, turns: Vec<Turn>, gate: Option<LimitChoice>) -> Ran {
    let engine = Arc::new(Scripted {
        turns: Mutex::new(turns.into()),
        seen: Mutex::default(),
    });
    let asked = gate.is_some();
    let answer = Arc::new(Mutex::new(gate));
    let on_limit = asked.then(|| {
        LimitGate::new(move |_| {
            let next = answer.lock().unwrap().take();
            async move { next.unwrap_or(LimitChoice::Stop) }
        })
    });
    let opts = RunOptions {
        on_limit,
        keep_sessions: true,
        timeout: Some(Duration::from_secs(1800)),
        ..Default::default()
    };
    let (tx, mut rx) = unbounded_channel();
    let started = Instant::now();
    let report = run_flow(&flow(step), engine.clone(), opts, tx)
        .await
        .unwrap();
    let took = started.elapsed();
    while rx.recv().await.is_some() {}
    Ran {
        report,
        engine,
        took,
    }
}

fn why(ran: &Ran) -> String {
    assert_eq!(ran.report.failed.len(), 1, "{:?}", ran.report);
    ran.report.failed[0].1.clone()
}

#[tokio::test]
async fn a_step_passes_its_turn_and_time_limits_to_claude() {
    let ran = run(
        "max_turns: 12, timeout_minutes: 10",
        vec![turn(vec![], End::Says("ok"))],
        None,
    )
    .await;
    assert!(ran.report.failed.is_empty(), "{:?}", ran.report.failed);
    let request = ran.engine.seen.lock().unwrap()[0].clone();
    assert_eq!(request.max_turns, Some(12));
    assert_eq!(request.timeout, Some(Duration::from_secs(600)));
}

#[tokio::test]
async fn a_step_without_limits_asks_for_none_of_its_own() {
    let ran = run("model: haiku", vec![turn(vec![], End::Says("ok"))], None).await;
    let request = ran.engine.seen.lock().unwrap()[0].clone();
    assert_eq!(request.max_turns, None);
    // The run's own time limit still applies.
    assert_eq!(request.timeout, Some(Duration::from_secs(1800)));
}

#[tokio::test]
async fn a_step_that_ran_out_of_time_says_how_long_it_was_given() {
    let ran = run(
        "timeout_minutes: 10",
        vec![turn(vec![], End::TimedOut(Duration::from_secs(600)))],
        None,
    )
    .await;
    let why = why(&ran);
    assert!(why.contains("time limit of 10 minutes"), "{why}");
}

#[tokio::test]
async fn a_time_out_without_a_step_limit_keeps_its_own_words() {
    let ran = run(
        "model: haiku",
        vec![turn(vec![], End::TimedOut(Duration::from_secs(1800)))],
        None,
    )
    .await;
    let why = why(&ran);
    assert!(why.contains("took longer than"), "{why}");
    assert!(!why.contains("time limit of"), "{why}");
}

#[tokio::test]
async fn a_step_that_ran_out_of_turns_says_how_many_it_had() {
    // Claude may or may not call this an error; either way the step did not finish.
    for called_an_error in [true, false] {
        let ran = run(
            "max_turns: 12",
            vec![turn(vec![], End::OutOfTurns { called_an_error })],
            None,
        )
        .await;
        let why = why(&ran);
        assert!(why.contains("all 12 turns"), "{called_an_error}: {why}");
    }
}

#[tokio::test]
async fn a_step_stops_when_it_makes_more_tool_calls_than_it_may() {
    let ran = run("max_tool_calls: 3", vec![turn(calls(4), End::Hangs)], None).await;
    let why = why(&ran);
    assert!(why.contains("more than 3 tool calls"), "{why}");
    // It was stopped while it was still going, not left to finish.
    assert!(ran.took < Duration::from_secs(10), "{:?}", ran.took);
}

#[tokio::test]
async fn a_step_may_make_exactly_as_many_tool_calls_as_its_limit() {
    let ran = run(
        "max_tool_calls: 3",
        vec![turn(calls(3), End::Says("fine"))],
        None,
    )
    .await;
    assert!(ran.report.failed.is_empty(), "{:?}", ran.report.failed);
    assert_eq!(ran.report.outputs["a"], "fine");
}

#[tokio::test]
async fn the_same_call_again_and_again_stops_the_step() {
    let same = (0..8)
        .map(|_| ("Bash", json!({ "command": "npm test" })))
        .collect();
    let ran = run("model: haiku", vec![turn(same, End::Hangs)], None).await;
    let why = why(&ran);
    assert!(why.contains("same `Bash` call 8 times in a row"), "{why}");
    assert!(ran.took < Duration::from_secs(10), "{:?}", ran.took);
}

#[tokio::test]
async fn calls_that_differ_are_not_a_repeat() {
    let seven = |n: usize| -> Vec<(&'static str, Value)> {
        (0..7)
            .map(|_| ("Bash", json!({ "command": format!("step {n}") })))
            .collect()
    };
    // Seven and seven again, with something else between, and the same two
    // calls taking turns for a long while: nothing is stuck.
    let mut tools = seven(1);
    tools.push(("Read", json!({ "file_path": "a.txt" })));
    tools.extend(seven(2));
    for _ in 0..10 {
        tools.push(("Bash", json!({ "command": "date" })));
        tools.push(("Read", json!({ "file_path": "b.txt" })));
    }
    let ran = run("model: haiku", vec![turn(tools, End::Says("fine"))], None).await;
    assert!(ran.report.failed.is_empty(), "{:?}", ran.report.failed);
}

#[tokio::test]
async fn tool_calls_are_counted_across_the_goes_a_pause_splits_a_step_into() {
    // Two calls, then the step's money runs out and a person allows more; two
    // more calls make four, and the limit is three.
    let ran = run(
        "max_tool_calls: 3, budget_usd: 0.5",
        vec![turn(calls(2), End::OverBudget), turn(calls(2), End::Hangs)],
        Some(LimitChoice::Raise {
            usd: 1.0,
            model: None,
        }),
    )
    .await;
    let why = why(&ran);
    assert!(why.contains("more than 3 tool calls"), "{why}");
    assert_eq!(ran.engine.seen.lock().unwrap().len(), 2);
}

/// With the real engine and a stand-in program that calls the same tool over and
/// over and then waits a minute, the step ends at once and the program is let go.
#[tokio::test]
async fn a_stuck_program_is_stopped_and_not_waited_for() {
    let engine = Arc::new(ClaudeCli {
        program: env!("CARGO_BIN_EXE_fake-claude").into(),
        hide_window: false,
    });
    let stuck = parse(
        "---\nflowagent: 1\nname: t\n---\n```flow\nnodes: [{id: a, type: agent, prompt: stuck}]\nedges: []\n```\n",
    )
    .unwrap();
    let (tx, mut rx) = unbounded_channel();
    let started = Instant::now();
    let report = run_flow(&stuck, engine, RunOptions::default(), tx)
        .await
        .unwrap();
    while rx.recv().await.is_some() {}
    assert_eq!(report.failed.len(), 1, "{report:?}");
    assert!(
        report.failed[0]
            .1
            .contains("same `Bash` call 8 times in a row"),
        "{:?}",
        report.failed
    );
    assert!(
        started.elapsed() < Duration::from_secs(30),
        "{:?}",
        started.elapsed()
    );
}
