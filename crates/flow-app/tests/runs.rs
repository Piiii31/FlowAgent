use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use flow_app::{History, RunStatus, Runs, Sink, StartRun, Update};
use flow_core::parse;
use flow_runner::{ClaudeEvent, ClaudeRequest, Engine, EngineError, Hooked, NodeResult, RunEvent};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

struct Echo;

impl Engine for Echo {
    async fn run(
        &self,
        req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        Ok(NodeResult {
            subtype: "success".into(),
            text: format!("out:{}", req.prompt),
            cost_usd: 0.25,
            ..Default::default()
        })
    }
}

/// Never answers, like a call that is taking its time.
struct Hang;

impl Engine for Hang {
    async fn run(
        &self,
        _req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        std::future::pending().await
    }
}

fn start_run(graph: &str) -> StartRun {
    let flow = parse(&format!(
        "---\nflowagent: 1\nname: Live\n---\n```flow\n{graph}\n```\n"
    ))
    .unwrap();
    StartRun {
        flow,
        workdir: std::env::temp_dir(),
        inputs: BTreeMap::new(),
        auto_approve: false,
        user_settings: false,
        source: None,
        hooked: None,
        resume: None,
        app_program: None,
    }
}

const CHECKED: &str = "nodes: [{id: a, type: agent, prompt: draft},{id: ok, type: checkpoint},{id: b, type: agent, prompt: 'send {{ok.output}}'}]\nedges: [a -> ok, ok -> b]";

fn listen() -> (Sink, UnboundedReceiver<Update>) {
    let (sender, receiver) = unbounded_channel();
    let sink: Sink = Arc::new(move |update| {
        let _ = sender.send(update);
    });
    (sink, receiver)
}

async fn next(updates: &mut UnboundedReceiver<Update>) -> Update {
    tokio::time::timeout(Duration::from_secs(5), updates.recv())
        .await
        .expect("an update in time")
        .expect("an update")
}

/// Everything up to and including the end of the run.
async fn to_the_end(updates: &mut UnboundedReceiver<Update>) -> Vec<Update> {
    let mut all = Vec::new();
    loop {
        let update = next(updates).await;
        let done = matches!(update, Update::Done { .. });
        all.push(update);
        if done {
            return all;
        }
    }
}

fn status(updates: &[Update]) -> RunStatus {
    match updates.last() {
        Some(Update::Done { status, .. }) => *status,
        other => panic!("not done: {other:?}"),
    }
}

#[tokio::test]
async fn a_run_reports_what_happens_and_ends_up_in_history() {
    let data = tempfile::tempdir().unwrap();
    let (sink, mut updates) = listen();
    let runs = Runs::default();
    let id = runs
        .start(
            start_run("nodes: [{id: a, type: agent, prompt: hi}]"),
            Arc::new(Echo),
            data.path(),
            sink,
        )
        .unwrap();

    let all = to_the_end(&mut updates).await;
    assert!(all.iter().any(|u| matches!(
        u,
        Update::Event { run, event: RunEvent::Finished { output, .. } } if *run == id && output == "out:hi"
    )));
    assert_eq!(status(&all), RunStatus::Succeeded);
    let record = History::new(data.path()).load(&id).unwrap();
    assert_eq!(record.status, RunStatus::Succeeded);
    // It can be opened again, though it was never saved to a file.
    let kept = flow_core::parse(&record.text.expect("the flow is kept")).unwrap();
    assert_eq!(kept.graph.nodes.len(), 1);
    assert!(!runs.stop(&id), "a finished run cannot be stopped");
}

#[tokio::test]
async fn a_checkpoint_waits_for_an_answer_and_passes_the_edit_on() {
    let data = tempfile::tempdir().unwrap();
    let (sink, mut updates) = listen();
    let runs = Runs::default();
    let id = runs
        .start(start_run(CHECKED), Arc::new(Echo), data.path(), sink)
        .unwrap();

    loop {
        if let Update::Checkpoint {
            run, node, input, ..
        } = next(&mut updates).await
        {
            assert_eq!((run.as_str(), node.as_str()), (id.as_str(), "ok"));
            assert!(input.contains("out:draft"), "{input}");
            break;
        }
    }
    assert!(!runs.answer(&id, "a", None), "that node is not waiting");
    assert!(runs.answer(&id, "ok", Some("my words".into())));

    let all = to_the_end(&mut updates).await;
    assert_eq!(status(&all), RunStatus::Succeeded);
    let record = History::new(data.path()).load(&id).unwrap();
    assert_eq!(record.nodes.last().unwrap().output, "out:send my words");
}

#[tokio::test]
async fn rejecting_a_checkpoint_fails_the_run() {
    let data = tempfile::tempdir().unwrap();
    let (sink, mut updates) = listen();
    let runs = Runs::default();
    let id = runs
        .start(start_run(CHECKED), Arc::new(Echo), data.path(), sink)
        .unwrap();
    while !matches!(next(&mut updates).await, Update::Checkpoint { .. }) {}
    assert!(runs.answer(&id, "ok", None));
    assert_eq!(status(&to_the_end(&mut updates).await), RunStatus::Failed);
}

#[tokio::test]
async fn stopping_a_run_cancels_it() {
    let data = tempfile::tempdir().unwrap();
    let (sink, mut updates) = listen();
    let runs = Runs::default();
    let id = runs
        .start(
            start_run("nodes: [{id: a, type: agent, prompt: slow}]"),
            Arc::new(Hang),
            data.path(),
            sink,
        )
        .unwrap();
    next(&mut updates).await;
    assert!(runs.stop(&id));
    assert_eq!(
        status(&to_the_end(&mut updates).await),
        RunStatus::Cancelled
    );

    let history = History::new(data.path());
    for _ in 0..100 {
        if history.load(&id).unwrap().status == RunStatus::Cancelled {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the history never said cancelled");
}

#[tokio::test]
async fn a_flow_that_cannot_run_is_refused_at_once() {
    let data = tempfile::tempdir().unwrap();
    let (sink, _updates) = listen();
    let runs = Runs::default();
    let mut run = start_run("nodes: [{id: a, type: agent, prompt: x}]");
    run.workdir = data.path().join("not-here");
    let error = runs
        .start(run, Arc::new(Echo), data.path(), sink.clone())
        .unwrap_err();
    assert!(error.contains("not a folder"), "{error}");

    let mut run = start_run("nodes: [{id: a, type: agent, prompt: x}]");
    run.inputs.insert("nope".into(), "1".into());
    let error = runs
        .start(run, Arc::new(Echo), data.path(), sink)
        .unwrap_err();
    assert!(error.contains("nope"), "{error}");
    assert!(History::new(data.path()).list().is_empty());
}

/// Remembers what hooked plugin each call was given.
#[derive(Default)]
struct Hooks(std::sync::Mutex<Vec<Option<Hooked>>>);

impl Engine for Hooks {
    async fn run(
        &self,
        req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        self.0.lock().unwrap().push(req.hooked);
        Ok(NodeResult {
            subtype: "success".into(),
            ..Default::default()
        })
    }
}

#[tokio::test]
async fn a_run_hands_its_hooked_plugin_to_the_steps() {
    let data = tempfile::tempdir().unwrap();
    let hooked = Hooked {
        plugin: "saver".into(),
        env: Vec::new(),
    };
    let run = StartRun {
        hooked: Some(hooked.clone()),
        ..start_run("nodes: [{id: a, type: agent, prompt: draft}]")
    };
    let (engine, (sink, mut updates)) = (Arc::new(Hooks::default()), listen());
    Runs::default()
        .start(run, engine.clone(), data.path(), sink)
        .unwrap();
    while !matches!(next(&mut updates).await, Update::Done { .. }) {}
    assert_eq!(*engine.0.lock().unwrap(), [Some(hooked)]);
}

/// Echoes, and fails whatever it is asked to `fail`. Counts what it was asked.
#[derive(Default)]
struct Counting(std::sync::Mutex<Vec<String>>);

impl Engine for Counting {
    async fn run(
        &self,
        req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        self.0.lock().unwrap().push(req.prompt.clone());
        let failed = req.prompt.starts_with("fail");
        Ok(NodeResult {
            subtype: if failed {
                "error_during_execution"
            } else {
                "success"
            }
            .into(),
            is_error: failed,
            text: format!("out:{}", req.prompt),
            cost_usd: 0.25,
            ..Default::default()
        })
    }
}

#[tokio::test]
async fn a_run_can_pick_up_where_an_earlier_one_stopped() {
    let data = tempfile::tempdir().unwrap();
    let graph = |second: &str| {
        format!("nodes: [{{id: a, type: agent, prompt: draft}},{{id: b, type: agent, prompt: '{second}'}}]\nedges: [a -> b]")
    };
    let runs = Runs::default();
    let engine = Arc::new(Counting::default());

    let (sink, mut updates) = listen();
    let first = runs
        .start(start_run(&graph("fail")), engine.clone(), data.path(), sink)
        .unwrap();
    assert_eq!(status(&to_the_end(&mut updates).await), RunStatus::Failed);

    let (sink, mut updates) = listen();
    let again = StartRun {
        resume: Some(first),
        ..start_run(&graph("send"))
    };
    let id = runs
        .start(again, engine.clone(), data.path(), sink)
        .unwrap();
    let all = to_the_end(&mut updates).await;
    assert_eq!(status(&all), RunStatus::Succeeded);
    let asked = engine.0.lock().unwrap().clone();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(asked[2], "send");
    assert!(all
        .iter()
        .any(|u| matches!(u, Update::Event { event: RunEvent::Kept(node), .. } if node == "a")));
    // Only the window has no use for what a step looked like.
    assert!(!all.iter().any(|u| matches!(
        u,
        Update::Event {
            event: RunEvent::Fingerprint { .. },
            ..
        }
    )));
    let record = History::new(data.path()).load(&id).unwrap();
    assert!(record.nodes[0].kept);
    assert_eq!(record.cost_usd, 0.25);
}

#[tokio::test]
async fn picking_up_a_run_that_is_gone_says_so() {
    let data = tempfile::tempdir().unwrap();
    let (sink, _updates) = listen();
    let gone = StartRun {
        resume: Some("1760000000000-1a2b3c4d".into()),
        ..start_run("nodes: [{id: a, type: agent, prompt: hi}]")
    };
    let error = Runs::default()
        .start(gone, Arc::new(Echo), data.path(), sink)
        .unwrap_err();
    assert!(error.contains("earlier run"), "{error}");
}
