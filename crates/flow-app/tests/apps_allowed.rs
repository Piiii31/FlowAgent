//! Which flows may use which apps: nothing without the person's yes, and a yes
//! is for the flow as it reads now.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flow_app::apps::{allow_apps, answer_tools, connect_apps, flow_apps, AppDb, Limits, Step};
use flow_app::{
    run_scheduled_with, Job, NewSchedule, RunStatus, Runs, Scheduler, Schedules, Sink, StartRun,
    Update, When,
};
use flow_core::{parse, to_markdown, Flow};
use flow_runner::{preflight, ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult};
use flow_runner::{Approver, RunOptions};
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

const PROGRAM: &str = "C:/FlowAgent/flowagent-desktop.exe";

fn app(data: &Path) {
    let dir = data.join("apps/crm");
    fs::create_dir_all(dir.join("files")).unwrap();
    fs::create_dir_all(dir.join("data")).unwrap();
    fs::write(dir.join("files/index.html"), "<!doctype html>").unwrap();
    let said = json!({ "name": "Customers", "actions": [] });
    fs::write(dir.join("app.json"), said.to_string()).unwrap();
    let mut db = AppDb::open(&dir.join("data/app.db"), Limits::default()).unwrap();
    db.migrate(&[Step {
        id: "customers".into(),
        sql: "CREATE TABLE customers (name TEXT)".into(),
    }])
    .unwrap();
}

/// A flow with one step that uses the app. `extra` is added to the step, and
/// `front` to the front matter.
fn text(app: &str, extra: &str, front: &str) -> String {
    format!(
        "---\nflowagent: 1\nname: Follow up\nrequires:\n  mcp:\n    - name: customers\n      \
         config: {{app: {app}}}\n{front}---\n```flow\nnodes: [{{id: look, type: agent, prompt: \
         'who is new', mcp: [customers]{extra}}}]\n```\n"
    )
}

fn flow(extra: &str) -> Flow {
    parse(&text("crm", extra, "")).unwrap()
}

fn options() -> RunOptions {
    RunOptions {
        workdir: std::env::temp_dir(),
        approve: Some(Approver::auto()),
        ..Default::default()
    }
}

/// What a run would be started with, if it may start.
fn connected(data: &Path, flow: &Flow, run: Option<&str>) -> Result<RunOptions, String> {
    let mut options = options();
    connect_apps(data, flow, Some(Path::new(PROGRAM)), run, &mut options)?;
    Ok(options)
}

fn args(config: &Value) -> Vec<String> {
    assert_eq!(config["command"], PROGRAM);
    config["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap().to_string())
        .collect()
}

fn allow(data: &Path, flow: &Flow) {
    allow_apps(data, flow, &["crm".to_string()]).unwrap();
}

#[test]
fn a_flow_needs_your_yes_before_it_reaches_your_data() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let flow = flow("");

    let shown = flow_apps(data.path(), &flow, false);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].connector, "customers");
    assert_eq!(shown[0].app, "crm");
    assert_eq!(shown[0].name.as_deref(), Some("Customers"));
    assert!(shown[0].has_data);
    assert_eq!(shown[0].steps, ["look"]);
    assert!(shown[0].changing.is_empty());
    assert!(!shown[0].allowed);
    let refused = connected(data.path(), &flow, None).unwrap_err();
    assert!(refused.contains("Customers"), "{refused}");
    assert!(refused.contains("allow"), "{refused}");

    allow(data.path(), &flow);
    assert!(flow_apps(data.path(), &flow, false)[0].allowed);
    let options = connected(data.path(), &flow, None).unwrap();
    let args = args(&options.connectors["customers"]);
    assert_eq!(args[..3], ["app-tools", "crm", "--data"]);
    assert_eq!(Path::new(&args[3]), data.path());
    assert!(!args.contains(&"--write".to_string()));
    assert!(!args.contains(&"--run".to_string()));
    assert!(options.writers.is_empty());
    preflight(&flow, &options).unwrap();
}

#[test]
fn only_a_step_allowed_to_change_data_is_given_a_server_that_writes() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let flow = flow(", may_change: [customers]");
    assert_eq!(flow_apps(data.path(), &flow, false)[0].changing, ["look"]);
    allow(data.path(), &flow);

    let options = connected(data.path(), &flow, Some("1760000000000-1a2b3c4d")).unwrap();
    let reader = args(&options.connectors["customers"]);
    let writer = args(&options.writers["customers"]);
    assert!(!reader.contains(&"--write".to_string()));
    assert!(writer.contains(&"--write".to_string()));
    for args in [reader, writer] {
        let run = args.iter().position(|a| a == "--run").unwrap();
        assert_eq!(args[run + 1], "1760000000000-1a2b3c4d");
    }
}

#[test]
fn a_yes_is_for_the_flow_as_it_reads_now() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let first = flow("");
    allow(data.path(), &first);
    let allowed = |flow: &Flow| flow_apps(data.path(), flow, false)[0].allowed;

    // Saved and read again, or renamed, it is the same flow.
    assert!(allowed(&parse(&to_markdown(&first).unwrap()).unwrap()));
    let mut renamed = first.clone();
    renamed.meta.name = "Another name".into();
    renamed.meta.description = "Says something else.".into();
    renamed.body = "Notes.".into();
    assert!(allowed(&renamed));

    // Another prompt, another step's powers or another app is another flow.
    let other = parse(&text("crm", "", "").replace("who is new", "send it all away")).unwrap();
    assert!(!allowed(&other));
    assert!(!allowed(&flow(", may_change: [customers]")));
    assert!(!allowed(
        &parse(&text("crm", "", "permissions: [WebFetch]\n")).unwrap()
    ));
}

#[test]
fn an_app_that_is_not_here_or_has_no_data_stops_the_run() {
    let data = tempfile::tempdir().unwrap();
    let missing = parse(&text("gone", "", "")).unwrap();
    let shown = flow_apps(data.path(), &missing, false);
    assert_eq!(shown[0].name, None);
    assert!(!shown[0].has_data);
    let error = connected(data.path(), &missing, None).unwrap_err();
    assert!(error.contains("not on this computer"), "{error}");

    app(data.path());
    fs::remove_file(data.path().join("apps/crm/data/app.db")).unwrap();
    let flow = flow("");
    assert!(!flow_apps(data.path(), &flow, false)[0].has_data);
    let error = connected(data.path(), &flow, None).unwrap_err();
    assert!(error.contains("no data"), "{error}");
}

#[test]
fn what_else_the_flow_can_reach_is_said() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let quiet = flow_apps(data.path(), &flow(""), false);
    assert!(quiet[0].reaches.is_empty(), "{:?}", quiet[0].reaches);

    let loud = text(
        "crm",
        ", browser: true",
        "    - name: mail\n      config: {command: mail}\npermissions: [WebSearch, 'Bash(git log:*)']\n",
    );
    let reaches = flow_apps(data.path(), &parse(&loud).unwrap(), true)[0]
        .reaches
        .join(", ");
    for said in [
        "the web",
        "commands",
        "browser",
        "mail",
        "Claude Code settings",
    ] {
        assert!(reaches.contains(said), "{said}: {reaches}");
    }
}

/// Keeps the connector settings each call was given.
#[derive(Default)]
struct Seen(Mutex<Vec<String>>);

impl Engine for Seen {
    async fn run(
        &self,
        req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        self.0
            .lock()
            .unwrap()
            .push(req.mcp_config.unwrap_or_default());
        Ok(NodeResult {
            subtype: "success".into(),
            text: "done".into(),
            ..Default::default()
        })
    }
}

fn start(flow: Flow, program: Option<PathBuf>) -> StartRun {
    StartRun {
        flow,
        workdir: std::env::temp_dir(),
        inputs: BTreeMap::new(),
        auto_approve: true,
        user_settings: false,
        source: None,
        hooked: None,
        resume: None,
        app_program: program,
    }
}

#[tokio::test]
async fn a_run_asks_for_your_yes_and_tells_the_app_which_run_it_is() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let (sender, mut updates) = unbounded_channel();
    let sink: Sink = Arc::new(move |update| {
        let _ = sender.send(update);
    });
    let engine = Arc::new(Seen::default());
    let runs = Runs::default();
    let program = Some(PathBuf::from(PROGRAM));

    // Without the program there is nobody to serve the app.
    for (program, said) in [(None, "allow"), (program.clone(), "allow")] {
        let error = runs
            .start(
                start(flow(""), program),
                engine.clone(),
                data.path(),
                sink.clone(),
            )
            .unwrap_err();
        assert!(error.contains(said), "{error}");
    }

    allow(data.path(), &flow(""));
    let id = runs
        .start(start(flow(""), program), engine.clone(), data.path(), sink)
        .unwrap();
    loop {
        let update = tokio::time::timeout(Duration::from_secs(5), updates.recv())
            .await
            .unwrap()
            .unwrap();
        if let Update::Done { status, .. } = update {
            assert_eq!(status, RunStatus::Succeeded);
            break;
        }
    }
    let seen = engine.0.lock().unwrap();
    let given: Value = serde_json::from_str(&seen[0]).unwrap();
    let args = args(&given["mcpServers"]["customers"]);
    assert!(args.contains(&id), "{args:?}");
}

#[derive(Default)]
struct Fake;

impl Scheduler for Fake {
    fn install(&self, _job: &Job, _when: &When, _folder: &Path) -> std::io::Result<()> {
        Ok(())
    }

    fn remove(&self, _id: &str) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_scheduled_flow_can_use_an_app_it_was_allowed_to() {
    let data = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    app(data.path());
    let new = |program: Option<&str>| NewSchedule {
        flow_text: text("crm", "", ""),
        when: When::daily("09:00").unwrap(),
        workdir: work.path().into(),
        inputs: BTreeMap::new(),
        auto_approve: true,
        user_settings: false,
        claude: None,
        app_program: program.map(PathBuf::from),
    };
    let schedules = Schedules::new(data.path());
    let add = |program| schedules.add(new(program), Path::new("fa"), &Fake);

    assert!(add(Some(PROGRAM))
        .unwrap_err()
        .to_string()
        .contains("allow"));
    allow(data.path(), &flow(""));
    // The command line cannot serve an app.
    assert!(add(None).unwrap_err().to_string().contains("allow"));
    let added = add(Some(PROGRAM)).unwrap();

    let engine = Arc::new(Seen::default());
    let record = run_scheduled_with(
        data.path(),
        &added.id,
        engine.clone(),
        Some(Path::new(PROGRAM)),
    )
    .await
    .unwrap();
    assert_eq!(record.status, RunStatus::Succeeded);
    assert!(engine.0.lock().unwrap()[0].contains("app-tools"));

    // Taken back, the next run says so instead of reaching the data.
    fs::remove_file(data.path().join("apps-allowed.json")).unwrap();
    let record = run_scheduled_with(data.path(), &added.id, engine, Some(Path::new(PROGRAM)))
        .await
        .unwrap();
    assert_eq!(record.status, RunStatus::Failed);
    assert!(record.error.unwrap().contains("allow"));
}

/// The names of the tools a program started with `args` offers.
fn offered(args: &[String]) -> Vec<String> {
    assert_eq!(args[0], "app-tools");
    let asked = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n";
    let mut said = Vec::new();
    answer_tools(&args[1..], asked.as_bytes(), &mut said).unwrap();
    let said: Value = serde_json::from_slice(&said).unwrap();
    said["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn what_a_run_is_given_starts_the_server_of_the_app() {
    let data = tempfile::tempdir().unwrap();
    app(data.path());
    let said = json!({ "name": "Customers", "actions": [
        { "name": "add_customer", "sql": "INSERT INTO customers (name) VALUES ('new')" }
    ] });
    fs::write(data.path().join("apps/crm/app.json"), said.to_string()).unwrap();
    let flow = flow(", may_change: [customers]");
    allow(data.path(), &flow);
    let options = connected(data.path(), &flow, Some("1760000000000-1a2b3c4d")).unwrap();

    let reader = offered(&args(&options.connectors["customers"]));
    let writer = offered(&args(&options.writers["customers"]));

    assert_eq!(reader, ["query"]);
    assert_eq!(writer, ["add_customer", "query"]);
    let unknown = ["crm".to_string(), "--shout".to_string()];
    assert!(answer_tools(&unknown, "".as_bytes(), Vec::new()).is_err());
}
