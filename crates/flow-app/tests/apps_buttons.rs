//! A button in an app that runs one of your flows: the app may only ask, the
//! flow is picked on this computer, and what is shown before the yes is what
//! runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use flow_app::apps::{
    ask_line, check_files, choose_flow, page_ask, parse_ask, prepare_press, read_reply, reply_line,
    run_press, AppDb, Apps, ButtonAsk, Limits, Pending, PressSetup, Reply, Step,
};
use flow_app::{History, Runs};
use flow_runner::{ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult};
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

const BUTTON: &str = "Write follow-up";
const PROGRAM: &str = "C:/FlowAgent/flowagent-desktop.exe";

/// An app with one button, and something kept.
fn app(data: &Path) -> PathBuf {
    let dir = data.join("apps/crm");
    fs::create_dir_all(dir.join("files")).unwrap();
    fs::create_dir_all(dir.join("data")).unwrap();
    fs::write(dir.join("files/index.html"), "<!doctype html>").unwrap();
    fs::write(dir.join("files/tests.js"), "test(\"x\", () => {});").unwrap();
    let said = json!({
        "name": "Customers",
        "buttons": [{"name": BUTTON, "about": "Drafts a message"}],
    });
    fs::write(dir.join("app.json"), said.to_string()).unwrap();
    let mut db = AppDb::open(&dir.join("data/app.db"), Limits::default()).unwrap();
    db.migrate(&[Step {
        id: "customers".into(),
        sql: "CREATE TABLE customers (name TEXT)".into(),
    }])
    .unwrap();
    dir
}

/// Writes a flow file. `front` is added to the front matter.
fn flow_file(data: &Path, name: &str, front: &str, graph: &str) -> PathBuf {
    let path = data.join(name);
    let text = format!("---\nflowagent: 1\nname: Follow up\n{front}---\n```flow\n{graph}\n```\n");
    fs::write(&path, text).unwrap();
    path
}

const ONE_INPUT: &str = "inputs:\n  notes: {type: text, required: true}\n";
const ONE_STEP: &str = "nodes: [{id: write, type: agent, prompt: 'Write to {{inputs.notes}}'}]";

/// A flow a button can run, picked for the button.
fn picked(data: &Path) -> PathBuf {
    let front = format!("{ONE_INPUT}permissions: [WebSearch]\n");
    let file = flow_file(data, "follow.md", &front, ONE_STEP);
    choose_flow(data, "crm", BUTTON, Some(&file)).unwrap();
    file
}

/// Answers each step with what it was asked.
#[derive(Default)]
struct Echo(Mutex<Vec<ClaudeRequest>>);

impl Engine for Echo {
    async fn run(
        &self,
        req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        let text = format!("Re: {}", req.prompt);
        self.0.lock().unwrap().push(req);
        Ok(NodeResult {
            subtype: "success".into(),
            text,
            ..Default::default()
        })
    }
}

/// Never answers.
struct Never;

impl Engine for Never {
    async fn run(
        &self,
        _: ClaudeRequest,
        _: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        std::future::pending().await
    }
}

fn setup(app_program: Option<PathBuf>) -> PressSetup {
    PressSetup {
        folder: std::env::temp_dir(),
        hooked: None,
        app_program,
    }
}

/// Presses the button and waits for what goes back to the app.
async fn pressed<E: Engine>(data: &Path, engine: Arc<E>, text: &str) -> Result<String, String> {
    let prepared = prepare_press(data, "crm", BUTTON, text).unwrap();
    let (sender, receiver) = oneshot::channel();
    run_press(
        &Runs::default(),
        prepared,
        engine,
        data,
        setup(Some(PathBuf::from(PROGRAM))),
        move |answer| {
            let _ = sender.send(answer);
        },
    )
    .unwrap();
    receiver.await.unwrap()
}

#[test]
fn an_app_may_list_a_few_buttons_and_nothing_else() {
    let data = tempfile::tempdir().unwrap();
    let dir = app(data.path());
    let says = |buttons: Value| {
        let said = json!({"name": "Customers", "buttons": buttons});
        fs::write(dir.join("app.json"), said.to_string()).unwrap();
        check_files(&dir)
    };

    let good = json!([{"name": BUTTON, "about": "Drafts a message"}, {"name": "Summarise"}]);
    assert_eq!(says(good), Vec::<String>::new());

    let six: Vec<Value> = (0..6).map(|n| json!({"name": format!("B{n}")})).collect();
    for bad in [
        json!("Write follow-up"),
        json!([{"name": ""}]),
        json!([{"about": "no name"}]),
        json!([{"name": "a".repeat(41)}]),
        json!([{"name": "Same"}, {"name": "same"}]),
        json!([{"name": "Long", "about": "x".repeat(201)}]),
        json!([{"name": "Two\nlines"}]),
        Value::from(six),
    ] {
        let problems = says(bad.clone());
        assert!(
            problems.iter().any(|p| p.contains("\"buttons\"")),
            "{bad}: {problems:?}"
        );
    }
}

#[test]
fn a_flow_is_picked_on_this_computer_and_only_one_a_button_can_run() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let button = || Apps::new(data.path()).find("crm").unwrap().buttons[0].clone();
    assert_eq!(button().name, BUTTON);
    assert_eq!(button().about, "Drafts a message");
    assert_eq!(button().flow, None);

    let good = picked(data.path());
    assert_eq!(button().flow.as_deref(), good.to_str());
    assert_eq!(button().flow_name.as_deref(), Some("Follow up"));

    let save = |name: &str, front: &str, graph: &str| flow_file(data.path(), name, front, graph);
    let unfit = [
        (
            save(
                "checkpoint.md",
                ONE_INPUT,
                "nodes: [{id: a, type: agent, prompt: 'A'}, {id: ok, type: checkpoint}]\n\
                 edges: ['a -> ok']",
            ),
            "stops",
        ),
        (
            save(
                "plan.md",
                "",
                "nodes: [{id: a, type: agent, prompt: 'A', mode: plan}]",
            ),
            "stops",
        ),
        (
            save(
                "two.md",
                "inputs:\n  who: {type: text}\n  what: {type: text}\n",
                "nodes: [{id: a, type: agent, prompt: '{{inputs.who}} {{inputs.what}}'}]",
            ),
            "several",
        ),
        (
            save(
                "path.md",
                "inputs:\n  file: {type: path, required: true}\n",
                "nodes: [{id: a, type: agent, prompt: 'Read {{inputs.file}}'}]",
            ),
            "plain words",
        ),
    ];
    for (bad, why) in unfit {
        let error = choose_flow(data.path(), "crm", BUTTON, Some(&bad)).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
    // A refused pick leaves the earlier one.
    assert_eq!(button().flow.as_deref(), good.to_str());

    assert!(choose_flow(data.path(), "crm", "Nothing", Some(&good)).is_err());
    let nowhere = data.path().join("nowhere.md");
    assert!(choose_flow(data.path(), "crm", BUTTON, Some(&nowhere)).is_err());

    choose_flow(data.path(), "crm", BUTTON, None).unwrap();
    assert_eq!(button().flow, None);
}

#[test]
fn a_press_says_what_it_would_do_before_anything_runs() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let refused = |button: &str, text: &str| {
        prepare_press(data.path(), "crm", button, text)
            .err()
            .unwrap()
    };
    assert!(refused(BUTTON, "hi").contains("Apps"));

    let file = picked(data.path());
    let press = prepare_press(data.path(), "crm", BUTTON, "hi")
        .unwrap()
        .press;
    assert_eq!(press.flow_name, "Follow up");
    assert_eq!((press.budget_usd, press.given_limit), (1.0, true));
    assert_eq!(press.sends.as_deref(), Some("hi"));
    assert_eq!(press.reaches, ["the web"]);
    assert!(press.apps.is_empty());

    assert!(refused("Other", "hi").contains("button"));
    assert!(refused(BUTTON, &"x".repeat(20_001)).contains("too long"));

    // The flow's own limit is the one that counts.
    let front = format!("{ONE_INPUT}budget_usd: 0.25\n");
    flow_file(data.path(), "follow.md", &front, ONE_STEP);
    let press = prepare_press(data.path(), "crm", BUTTON, "hi")
        .unwrap()
        .press;
    assert_eq!((press.budget_usd, press.given_limit), (0.25, false));

    // A flow that takes nothing is sent nothing.
    flow_file(
        data.path(),
        "follow.md",
        "",
        "nodes: [{id: a, type: agent, prompt: 'Weekly report'}]",
    );
    let press = prepare_press(data.path(), "crm", BUTTON, "hi")
        .unwrap()
        .press;
    assert_eq!(press.sends, None);

    // A flow that changed since it was picked is looked at again.
    flow_file(
        data.path(),
        "follow.md",
        "",
        "nodes: [{id: a, type: agent, prompt: 'A', mode: plan}]",
    );
    assert!(refused(BUTTON, "hi").contains("stops"));
    fs::remove_file(file).unwrap();
    assert!(refused(BUTTON, "hi").contains("read"));
}

#[tokio::test]
async fn the_flow_runs_on_the_apps_words_and_the_answer_comes_back() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    picked(data.path());
    let engine = Arc::new(Echo::default());

    let answer = pressed(data.path(), engine.clone(), "Ada {{inputs.notes}}")
        .await
        .unwrap();

    // The app's words go in as they are: nothing in them is filled in.
    assert!(answer.contains("Write to Ada {{inputs.notes}}"), "{answer}");
    {
        let calls = engine.0.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert!(!calls[0].user_settings);
        assert!(calls[0].max_budget_usd.is_some_and(|limit| limit <= 1.0));
    }
    let kept = History::new(data.path()).list();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].flow, "Follow up");
}

#[tokio::test]
async fn the_answer_is_what_the_last_steps_said() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let file = flow_file(
        data.path(),
        "three.md",
        "",
        "nodes:\n  - {id: first, type: agent, prompt: 'One'}\n  - {id: left, type: agent, \
         prompt: 'Two'}\n  - {id: right, type: agent, prompt: 'Three'}\nedges: ['first -> left', \
         'first -> right']",
    );
    choose_flow(data.path(), "crm", BUTTON, Some(&file)).unwrap();

    let answer = pressed(data.path(), Arc::new(Echo::default()), "")
        .await
        .unwrap();

    let two = answer.find("Re: Two").expect("left's answer");
    let three = answer.find("Re: Three").expect("right's answer");
    assert!(two < three, "{answer}");
    assert!(!answer.starts_with("Re: One"), "{answer}");
}

#[tokio::test]
async fn the_yes_to_a_press_covers_the_apps_the_flow_uses() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let front = format!(
        "{ONE_INPUT}requires:\n  mcp:\n    - name: customers\n      config: {{app: crm}}\n"
    );
    let file = flow_file(
        data.path(),
        "uses.md",
        &front,
        "nodes: [{id: look, type: agent, prompt: 'Look {{inputs.notes}}', mcp: [customers]}]",
    );
    choose_flow(data.path(), "crm", BUTTON, Some(&file)).unwrap();

    let press = prepare_press(data.path(), "crm", BUTTON, "x")
        .unwrap()
        .press;
    assert_eq!(press.apps.len(), 1);
    assert_eq!(press.apps[0].name.as_deref(), Some("Customers"));

    pressed(data.path(), Arc::new(Echo::default()), "x")
        .await
        .unwrap();
}

#[tokio::test]
async fn a_press_that_is_stopped_says_so() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    picked(data.path());
    let prepared = prepare_press(data.path(), "crm", BUTTON, "x").unwrap();
    let runs = Runs::default();
    let (sender, receiver) = oneshot::channel();
    let run = run_press(
        &runs,
        prepared,
        Arc::new(Never),
        data.path(),
        setup(None),
        move |answer| {
            let _ = sender.send(answer);
        },
    )
    .unwrap();

    assert!(runs.stop(&run));

    assert_eq!(receiver.await.unwrap(), Err("You stopped the flow.".into()));
}

#[test]
fn what_the_box_and_flowagent_say_to_each_other_fits_on_a_line() {
    let ask = ButtonAsk {
        ask: 3,
        button: BUTTON.into(),
        text: "two\nlines".into(),
    };
    let line = ask_line(&ask);
    assert!(!line.contains('\n'));
    assert_eq!(parse_ask(&line), Some(ask));
    assert_eq!(parse_ask("front"), None);
    assert_eq!(parse_ask("ask {nonsense"), None);

    for (reply, said) in [
        (
            Reply::Ran("a\nb".into()),
            json!({"ok": true, "ran": true, "text": "a\nb"}),
        ),
        (Reply::Declined, json!({"ok": true, "ran": false})),
        (
            Reply::Failed("no".into()),
            json!({"ok": false, "error": "no"}),
        ),
    ] {
        let line = reply_line(3, &reply);
        assert!(!line.contains('\n'));
        let (ask, body) = read_reply(&line).unwrap();
        assert_eq!(ask, 3);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), said);
    }
    assert!(read_reply("close").is_none());
}

#[test]
fn a_page_can_only_ask_with_a_button_and_a_text_of_a_fair_size() {
    let asks = |said: Value| page_ask(7, said.to_string().as_bytes());
    assert_eq!(
        asks(json!({"button": BUTTON, "text": "hi"})).unwrap(),
        ButtonAsk {
            ask: 7,
            button: BUTTON.into(),
            text: "hi".into(),
        }
    );
    assert_eq!(asks(json!({"button": BUTTON})).unwrap().text, "");
    assert!(page_ask(7, b"nonsense").is_err());
    assert!(asks(json!({"text": "hi"})).is_err());
    assert!(asks(json!({"button": "x".repeat(41)})).is_err());
    let long = asks(json!({"button": BUTTON, "text": "x".repeat(20_001)}));
    assert!(long.unwrap_err().contains("too long"));
}

#[test]
fn a_press_from_a_window_that_has_gone_is_dropped() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    picked(data.path());
    let prepared = || prepare_press(data.path(), "crm", BUTTON, "Ada").unwrap();
    let mut pending = Pending::default();

    // Asked, looked at, run, answered.
    pending.asked("crm", 1);
    assert!(pending.ready("crm", 1, prepared()));
    assert!(pending.take("crm", 1).is_some());
    assert!(pending.take("crm", 1).is_none(), "one yes, one run");
    assert!(pending.forget("crm", 1), "its window is still there");
    assert!(!pending.forget("crm", 1));

    // The window goes while the question is on screen: nothing is left to run,
    // and nothing is told to the window that may be open by then.
    pending.asked("crm", 2);
    assert!(pending.ready("crm", 2, prepared()));
    assert!(pending.forget("crm", 2));
    assert!(pending.take("crm", 2).is_none());

    // It goes before the press was looked at.
    pending.asked("crm", 3);
    pending.forget("crm", 3);
    assert!(!pending.ready("crm", 3, prepared()));
    assert!(pending.take("crm", 3).is_none());
}

#[test]
fn the_question_holds_all_the_flow_may_do() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let front = format!("{ONE_INPUT}permissions: [Read, Write]\n");
    let graph = "nodes: [{id: free, type: agent, prompt: a, mode: auto}, \
                 {id: web, type: agent, prompt: '{{inputs.notes}}', browser: true}]";
    let file = flow_file(data.path(), "follow.md", &front, graph);
    choose_flow(data.path(), "crm", BUTTON, Some(&file)).unwrap();

    let press = prepare_press(data.path(), "crm", BUTTON, "hi")
        .unwrap()
        .press;

    assert_eq!(press.permissions, ["Read", "Write"]);
    assert_eq!(press.auto, ["free"]);
    assert_eq!(press.browser, ["web"]);
}
