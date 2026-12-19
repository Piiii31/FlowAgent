use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flow_app::{Conductor, FlowJob, JobState, Library, Runs};
use flow_runner::{ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult, Toolbox};
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::Semaphore;

/// Answers at once, and remembers which model it was asked to use.
#[derive(Default)]
struct Echo {
    models: Mutex<Vec<Option<String>>>,
}

impl Engine for Echo {
    async fn run(
        &self,
        req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        self.models.lock().unwrap().push(req.model.clone());
        Ok(NodeResult {
            subtype: "success".into(),
            text: format!("out:{}", req.prompt),
            cost_usd: 0.25,
            ..Default::default()
        })
    }
}

/// Answers only when it is let to.
struct Gated(Arc<Semaphore>);

impl Engine for Gated {
    async fn run(
        &self,
        req: ClaudeRequest,
        _events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        self.0.acquire().await.unwrap().forget();
        Ok(NodeResult {
            subtype: "success".into(),
            text: format!("late:{}", req.prompt),
            ..Default::default()
        })
    }
}

struct Bench {
    data: tempfile::TempDir,
    folder: tempfile::TempDir,
    conductor: Conductor,
    tools: Arc<dyn Toolbox>,
    seen: Arc<Mutex<Vec<FlowJob>>>,
}

fn bench<E: Engine + 'static>(engine: E, wait: Duration) -> (Bench, Arc<E>) {
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let engine = Arc::new(engine);
    let runs = Runs::default();
    let launch = {
        let (runs, engine, data) = (runs.clone(), engine.clone(), data.path().to_path_buf());
        Arc::new(move |run, sink| runs.start(run, engine.clone(), &data, sink))
    };
    let stop = {
        let runs = runs.clone();
        Arc::new(move |id: &str| runs.stop(id))
    };
    let seen = Arc::new(Mutex::new(Vec::new()));
    let changed = {
        let seen = seen.clone();
        Arc::new(move |job| seen.lock().unwrap().push(job))
    };
    let conductor =
        Conductor::new(data.path().to_path_buf(), launch, stop, changed).waiting_at_most(wait);
    let tools = conductor.toolbox(folder.path().to_path_buf(), None);
    (
        Bench {
            data,
            folder,
            conductor,
            tools,
            seen,
        },
        engine,
    )
}

impl Bench {
    async fn call(&self, tool: &str, input: Value) -> Result<String, String> {
        self.tools.call(tool, input).await
    }

    /// Saves a flow file the way a person would, and lists it.
    fn save(&self, file: &str, text: &str) -> PathBuf {
        let path = self.folder.path().join(file);
        std::fs::write(&path, text).unwrap();
        Library::new(self.data.path()).record(&path).unwrap();
        path
    }
}

fn file(name: &str, extra_front: &str, graph: &str) -> String {
    format!("---\nflowagent: 1\nname: {name}\ndescription: Does {name}\n{extra_front}---\n```flow\n{graph}\n```\n")
}

const ONE: &str = "nodes:\n  - { id: a, type: agent, prompt: \"hello {{inputs.topic}}\" }\n  - { id: shown, type: output }\nedges:\n  - a -> shown";
const TOPIC: &str = "inputs:\n  topic: { type: text, required: true }\n";

fn json_of(text: &str) -> Value {
    let start = text.find('{').expect("an object");
    serde_json::from_str(&text[start..]).unwrap()
}

#[tokio::test]
async fn the_list_says_what_each_flow_asks_for_uses_and_calls() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save("one.md", &file("One", TOPIC, ONE));
    let list: Value =
        serde_json::from_str(&bench.call("list_flows", json!({})).await.unwrap()).unwrap();
    assert_eq!(list[0]["name"], "One");
    assert_eq!(list[0]["description"], "Does One");
    assert_eq!(list[0]["inputs"][0]["name"], "topic");
    assert_eq!(list[0]["inputs"][0]["required"], true);
    assert_eq!(list[0]["runs_from_here"], true);
    assert_eq!(list[0]["ends_with_output_step"], true);
}

#[tokio::test]
async fn an_empty_library_says_so() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    let said = bench.call("list_flows", json!({})).await.unwrap();
    assert!(said.contains("no saved flows"), "{said}");
}

#[tokio::test]
async fn run_flow_waits_and_gives_the_result_and_the_cost() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(10));
    bench.save("one.md", &file("One", TOPIC, ONE));
    let said = bench
        .call(
            "run_flow",
            json!({"name": "one", "inputs": {"topic": "solar"}}),
        )
        .await
        .unwrap();
    let done = json_of(&said);
    assert_eq!(done["state"], "succeeded", "{said}");
    assert_eq!(done["result"], "out:hello solar");
    assert!((done["cost_usd"].as_f64().unwrap() - 0.25).abs() < 1e-9);
    assert!((bench.conductor.spent() - 0.25).abs() < 1e-9);
    // The window heard it begin and end.
    let seen = bench.seen.lock().unwrap();
    assert_eq!(seen.first().unwrap().state, JobState::Running);
    assert_eq!(seen.last().unwrap().state, JobState::Succeeded);
}

#[tokio::test]
async fn a_model_chosen_by_the_manager_is_used_for_every_step() {
    let (bench, engine) = bench(Echo::default(), Duration::from_secs(10));
    bench.save("one.md", &file("One", TOPIC, ONE));
    bench
        .call(
            "run_flow",
            json!({"name": "One", "inputs": {"topic": "x"}, "model": "openrouter:some/model:free"}),
        )
        .await
        .unwrap();
    assert_eq!(
        engine.models.lock().unwrap().as_slice(),
        [Some("openrouter:some/model:free".to_string())]
    );
}

#[tokio::test]
async fn a_flow_that_is_not_there_or_a_wrong_input_is_told_in_words() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save("one.md", &file("One", TOPIC, ONE));
    let missing = bench
        .call("run_flow", json!({"name": "Two"}))
        .await
        .unwrap_err();
    assert!(missing.contains("The saved flows are: One"), "{missing}");
    let wrong = bench
        .call("run_flow", json!({"name": "One", "inputs": {"nope": "x"}}))
        .await
        .unwrap_err();
    assert!(
        wrong.contains("no input called nope") && wrong.contains("topic"),
        "{wrong}"
    );
    let none = bench
        .call("run_flow", json!({"name": "One"}))
        .await
        .unwrap_err();
    assert!(!none.is_empty());
}

#[tokio::test]
async fn a_flow_that_stops_for_a_person_is_not_run_from_here() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save(
        "ask.md",
        &file(
            "Ask",
            "",
            "nodes:\n  - { id: a, type: agent, prompt: go }\n  - { id: c, type: checkpoint }\nedges:\n  - a -> c",
        ),
    );
    let said = bench
        .call("run_flow", json!({"name": "Ask"}))
        .await
        .unwrap_err();
    assert!(said.contains("checkpoint"), "{said}");
    let list: Value =
        serde_json::from_str(&bench.call("list_flows", json!({})).await.unwrap()).unwrap();
    assert_eq!(list[0]["runs_from_here"], false);
}

#[tokio::test]
async fn flows_start_side_by_side_and_four_is_the_most() {
    let gate = Arc::new(Semaphore::new(0));
    let (bench, _) = bench(Gated(gate.clone()), Duration::from_secs(10));
    bench.save(
        "one.md",
        &file(
            "One",
            "",
            "nodes:\n  - { id: a, type: agent, prompt: slow }",
        ),
    );
    let mut ids = Vec::new();
    for _ in 0..4 {
        let said = bench
            .call("start_flow", json!({"name": "One"}))
            .await
            .unwrap();
        ids.push(json_of(&said)["job"].as_str().unwrap().to_string());
    }
    let fifth = bench
        .call("start_flow", json!({"name": "One"}))
        .await
        .unwrap_err();
    assert!(fifth.contains("most at once"), "{fifth}");

    let status = json_of(&bench.call("flow_status", json!({})).await.unwrap());
    assert_eq!(status["jobs"].as_array().unwrap().len(), 4);
    assert_eq!(status["jobs"][0]["state"], "running");

    // One finishing makes room.
    gate.add_permits(4);
    for id in &ids {
        let done = json_of(&bench.call("wait_flow", json!({"job": id})).await.unwrap());
        assert_eq!(done["state"], "succeeded");
        assert_eq!(done["result"], "late:slow");
    }
    assert!(bench
        .call("start_flow", json!({"name": "One"}))
        .await
        .is_ok());
}

#[tokio::test]
async fn waiting_gives_up_politely_and_the_flow_goes_on() {
    let gate = Arc::new(Semaphore::new(0));
    let (bench, _) = bench(Gated(gate.clone()), Duration::from_millis(150));
    bench.save(
        "one.md",
        &file(
            "One",
            "",
            "nodes:\n  - { id: a, type: agent, prompt: slow }",
        ),
    );
    let said = bench
        .call("run_flow", json!({"name": "One"}))
        .await
        .unwrap();
    let going = json_of(&said);
    assert_eq!(going["state"], "running");
    assert!(going["note"].as_str().unwrap().contains("wait_flow"));
    gate.add_permits(1);
    let done = json_of(
        &bench
            .call("wait_flow", json!({"job": going["job"], "seconds": 5}))
            .await
            .unwrap(),
    );
    assert_eq!(done["state"], "succeeded");
}

#[tokio::test]
async fn a_flow_can_be_stopped() {
    let gate = Arc::new(Semaphore::new(0));
    let (bench, _) = bench(Gated(gate), Duration::from_secs(5));
    bench.save(
        "one.md",
        &file(
            "One",
            "",
            "nodes:\n  - { id: a, type: agent, prompt: slow }",
        ),
    );
    let id = json_of(
        &bench
            .call("start_flow", json!({"name": "One"}))
            .await
            .unwrap(),
    )["job"]
        .as_str()
        .unwrap()
        .to_string();
    let said = bench.call("stop_flow", json!({"job": id})).await.unwrap();
    assert!(said.contains("Stopped"), "{said}");
    let state = json_of(&bench.call("wait_flow", json!({"job": id})).await.unwrap());
    assert_eq!(state["state"], "stopped");
    assert!(state.get("result").is_none());
}

#[tokio::test]
async fn no_new_flow_starts_past_the_spending_limit() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(10));
    bench.save("one.md", &file("One", TOPIC, ONE));
    bench.conductor.set_cap(0.20);
    bench
        .call("run_flow", json!({"name": "One", "inputs": {"topic": "a"}}))
        .await
        .unwrap();
    let again = bench
        .call("run_flow", json!({"name": "One", "inputs": {"topic": "b"}}))
        .await
        .unwrap_err();
    assert!(again.contains("limit"), "{again}");
    // A new chat begins with nothing spent.
    bench.conductor.reset();
    assert!(bench
        .call("run_flow", json!({"name": "One", "inputs": {"topic": "c"}}))
        .await
        .is_ok());
}

#[tokio::test]
async fn a_written_flow_is_saved_listed_and_can_be_run() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(10));
    let text = file("Fresh", TOPIC, ONE);
    let said = bench
        .call("write_flow", json!({"markdown": text}))
        .await
        .unwrap();
    assert!(said.contains("Saved the flow Fresh"), "{said}");
    assert!(bench.folder.path().join("flows").join("fresh.md").exists());

    let done = json_of(
        &bench
            .call(
                "run_flow",
                json!({"name": "fresh", "inputs": {"topic": "t"}}),
            )
            .await
            .unwrap(),
    );
    assert_eq!(done["result"], "out:hello t");

    // The same name is not replaced by accident.
    let twice = bench
        .call("write_flow", json!({"markdown": text}))
        .await
        .unwrap_err();
    assert!(twice.contains("overwrite"), "{twice}");
    let again = bench
        .call("write_flow", json!({"markdown": text, "overwrite": true}))
        .await
        .unwrap();
    assert!(again.contains("fresh.md"), "{again}");
    let read = bench
        .call("read_flow", json!({"name": "Fresh"}))
        .await
        .unwrap();
    assert!(
        read.contains("name: Fresh") && read.contains("```flow"),
        "{read}"
    );
}

#[tokio::test]
async fn a_flow_that_is_not_valid_is_refused_with_the_reasons() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    let wrong = bench
        .call("write_flow", json!({"markdown": file("Bad", "", "nodes:\n  - { id: a, type: agent, prompt: \"{{nobody.output}}\" }")}))
        .await
        .unwrap_err();
    assert!(wrong.contains("not valid"), "{wrong}");
    let not_a_flow = bench
        .call("write_flow", json!({"markdown": "just words"}))
        .await
        .unwrap_err();
    assert!(not_a_flow.contains("not a flow file"), "{not_a_flow}");
    assert!(!Path::new(&bench.folder.path().join("flows")).exists());
}

#[tokio::test]
async fn a_flow_built_from_flows_hands_one_result_to_the_next() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(10));
    bench.save("one.md", &file("One", TOPIC, ONE));
    let boss = file(
        "Boss",
        "",
        "nodes:\n  - id: first\n    type: flow\n    calls: One\n    with: { topic: seed }\n    body: { nodes: [] }\n  - id: second\n    type: flow\n    calls: One\n    with: { topic: \"{{first.output}}\" }\n    body: { nodes: [] }\n  - { id: shown, type: output }\nedges:\n  - first -> second\n  - second -> shown",
    );
    let said = bench
        .call("write_flow", json!({"markdown": boss}))
        .await
        .unwrap();
    assert!(said.contains("Saved"), "{said}");
    let list: Value =
        serde_json::from_str(&bench.call("list_flows", json!({})).await.unwrap()).unwrap();
    let boss_row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "Boss")
        .unwrap();
    assert_eq!(boss_row["calls"], json!(["One"]));

    let done = json_of(
        &bench
            .call("run_flow", json!({"name": "Boss"}))
            .await
            .unwrap(),
    );
    assert_eq!(done["state"], "succeeded", "{done}");
    // The second flow was given what the first made.
    assert_eq!(done["result"], "out:hello out:hello seed");
}

#[test]
fn only_reading_waiting_and_a_missions_own_pieces_need_no_question() {
    let (bench, _) = bench_without_a_runtime();
    let looks: Vec<String> = bench
        .tools
        .tools()
        .into_iter()
        .filter(|t| t.looks)
        .map(|t| t.name)
        .collect();
    assert_eq!(
        looks,
        [
            "list_flows",
            "read_flow",
            "wait_flow",
            "wait_any",
            "flow_status",
            // What was built on this computer before, as list_flows looks at what is saved.
            "find_work",
            // The app keeps these inside what the person approved for the mission.
            "set_piece",
            "start_piece",
            "mission_status",
            "note_mission",
            "stop_flow"
        ]
    );
    let asks: Vec<String> = bench
        .tools
        .tools()
        .into_iter()
        .filter(|t| !t.looks)
        .map(|t| t.name)
        .collect();
    assert_eq!(
        asks,
        [
            "write_flow",
            "run_flow",
            "start_flow",
            "propose_mission",
            "continue_mission"
        ]
    );
}

/// A bench for a test that needs no runtime.
fn bench_without_a_runtime() -> (Bench, Arc<Echo>) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _guard = rt.enter();
    bench(Echo::default(), Duration::from_secs(1))
}

#[tokio::test]
async fn what_the_manager_did_can_be_kept_as_one_flow() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(10));
    bench.save("one.md", &file("One", TOPIC, ONE));
    let first = json_of(
        &bench
            .call(
                "run_flow",
                json!({"name": "One", "inputs": {"topic": "seed"}}),
            )
            .await
            .unwrap(),
    );
    // The second was given exactly what the first made.
    let handed = first["result"].as_str().unwrap().to_string();
    bench
        .call(
            "run_flow",
            json!({"name": "One", "inputs": {"topic": handed}}),
        )
        .await
        .unwrap();

    let flow = bench.conductor.as_flow().unwrap();
    // Named after what it joins, not after whatever was said in the chat.
    assert_eq!(flow.meta.name, "One");
    let text = flow_core::to_markdown(&flow).unwrap();
    assert!(text.contains("calls: One"), "{text}");
    // The first is given what the person wrote; the second what the first made.
    assert!(
        text.contains("seed") && text.contains("{{one.output}}"),
        "{text}"
    );
    assert!(
        text.contains("one -> one_2") || text.contains("- one -> one_2"),
        "{text}"
    );

    // And it runs, on its own, once the saved flow is filled in.
    let mut whole = flow.clone();
    Library::new(bench.data.path()).expand(&mut whole).unwrap();
    assert!(flow_core::validate(&whole).is_ok());
}

#[tokio::test]
async fn nothing_to_keep_when_nothing_finished() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    assert!(bench.conductor.as_flow().is_err());
}

/// A flow whose step may use these tools.
fn allowed_to(name: &str, permissions: &str) -> String {
    file(
        name,
        &format!("permissions: {permissions}\n"),
        "nodes:\n  - { id: a, type: agent, prompt: \"go\" }",
    )
}

fn says(rights: &[flow_runner::Right]) -> Vec<&str> {
    rights.iter().map(|r| r.says.as_str()).collect()
}

#[tokio::test]
async fn a_flow_that_can_run_commands_is_not_started_without_a_yes() {
    let (bench, engine) = bench(Echo::default(), Duration::from_secs(5));
    bench.save("build.md", &allowed_to("Build", "[Read, Bash]"));
    for tool in ["run_flow", "start_flow"] {
        let refused = bench
            .call(tool, json!({"name": "Build"}))
            .await
            .unwrap_err();
        assert!(refused.contains("run any command"), "{refused}");
        assert!(refused.contains("not allowed"), "{refused}");
    }
    assert!(engine.models.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_yes_lets_it_run_and_holds_until_a_new_chat() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save("build.md", &allowed_to("Build", "[Bash, Write]"));
    let input = json!({"name": "Build"});
    let wanted = bench.tools.wants("run_flow", &input);
    assert_eq!(
        says(&wanted),
        [
            "run any command on this computer",
            "create and change files"
        ]
    );
    bench.tools.allow(&wanted);
    assert!(bench.tools.wants("start_flow", &input).is_empty());
    bench.call("run_flow", input.clone()).await.unwrap();

    bench.conductor.reset();
    assert_eq!(bench.tools.wants("run_flow", &input).len(), 2);
    assert!(bench.call("run_flow", input).await.is_err());
}

#[tokio::test]
async fn a_flow_that_only_looks_needs_no_yes() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save(
        "look.md",
        &allowed_to("Look", "[Read, Grep, Glob, TodoWrite]"),
    );
    assert!(bench
        .tools
        .wants("run_flow", &json!({"name": "Look"}))
        .is_empty());
    bench
        .call("run_flow", json!({"name": "Look"}))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_narrow_command_is_said_as_what_it_is() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save(
        "t.md",
        &allowed_to(
            "Tests",
            "[\"Bash(npm test)\", \"WebFetch\", \"Read(//c/Users)\"]",
        ),
    );
    assert_eq!(
        says(&bench.tools.wants("run_flow", &json!({"name": "Tests"}))),
        [
            "run commands matching `npm test`",
            "open web addresses",
            "use Read(//c/Users)"
        ]
    );
}

#[tokio::test]
async fn connectors_auto_steps_and_the_browser_are_rights_too() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    let front = "requires:\n  mcp:\n    - { name: used, config: { command: npx, args: [\"some-server\"] } }\n    - { name: spare, config: { url: \"https://example.test\" } }\n";
    bench.save(
        "w.md",
        &file(
            "Wide",
            front,
            "nodes:\n  - { id: a, type: agent, prompt: go, mcp: [used] }\n  - { id: b, type: agent, prompt: go, mode: auto }\n  - { id: c, type: agent, prompt: go, browser: true }",
        ),
    );
    let wanted = bench.tools.wants("run_flow", &json!({"name": "Wide"}));
    assert_eq!(
        says(&wanted),
        [
            "start the connector used (npx some-server)",
            "use any tool a step chooses (Auto mode)",
            "use your Chrome browser"
        ]
    );
}

#[tokio::test]
async fn a_changed_connector_is_asked_about_again() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    let with = |arg: &str| {
        file(
            "Linked",
            &format!("requires:\n  mcp:\n    - {{ name: c, config: {{ command: npx, args: [\"{arg}\"] }} }}\n"),
            "nodes:\n  - { id: a, type: agent, prompt: go, mcp: [c] }",
        )
    };
    let path = bench.save("l.md", &with("first"));
    let input = json!({"name": "Linked"});
    bench.tools.allow(&bench.tools.wants("run_flow", &input));
    assert!(bench.tools.wants("run_flow", &input).is_empty());
    std::fs::write(path, with("second")).unwrap();
    assert_eq!(bench.tools.wants("run_flow", &input).len(), 1);
}

#[tokio::test]
async fn what_a_called_flow_may_do_counts_too() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save("build.md", &allowed_to("Build", "[Bash]"));
    bench.save(
        "outer.md",
        &file(
            "Outer",
            "",
            "nodes:\n  - { id: inner, type: flow, calls: Build, with: {}, body: { nodes: [] } }",
        ),
    );
    let refused = bench
        .call("run_flow", json!({"name": "Outer"}))
        .await
        .unwrap_err();
    assert!(refused.contains("run any command"), "{refused}");
}

/// What was asked: the tool and what it was given.
type Questions = Arc<Mutex<Vec<(String, Value)>>>;

/// Answers every question the same way, and remembers them.
fn answering(yes: bool) -> (flow_app::Asker, Questions) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let asker: flow_app::Asker = Arc::new(move |tool: &str, input: Value| {
        seen.lock().unwrap().push((tool.to_string(), input));
        let (reply, answer) = tokio::sync::oneshot::channel();
        let _ = reply.send(match yes {
            true => flow_runner::Reply::Allow,
            false => flow_runner::Reply::Deny("no".into()),
        });
        answer
    });
    (asker, asked)
}

#[tokio::test]
async fn when_nothing_else_asked_the_manager_asks_itself() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    bench.save("build.md", &allowed_to("Build", "[Bash]"));
    let folder = bench.folder.path().to_path_buf();

    let (no, asked) = answering(false);
    let tools = bench.conductor.toolbox_asking(folder.clone(), None, no);
    let refused = tools
        .call("run_flow", json!({"name": "Build"}))
        .await
        .unwrap_err();
    assert!(refused.contains("not allowed"), "{refused}");
    assert_eq!(asked.lock().unwrap()[0].0, "run_flow");

    let (yes, asked) = answering(true);
    let tools = bench.conductor.toolbox_asking(folder, None, yes);
    tools
        .call("run_flow", json!({"name": "Build"}))
        .await
        .unwrap();
    tools
        .call("run_flow", json!({"name": "Build"}))
        .await
        .unwrap();
    assert_eq!(asked.lock().unwrap().len(), 1, "one yes is enough");
}

#[tokio::test]
async fn a_saved_flow_is_not_given_more_rights_without_a_yes() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    let path = bench.save("mine.md", &allowed_to("Mine", "[Read]"));
    let more = json!({"markdown": allowed_to("Mine", "[Read, Bash]"), "overwrite": true});
    let refused = bench.call("write_flow", more.clone()).await.unwrap_err();
    assert!(refused.contains("run any command"), "{refused}");
    assert!(!std::fs::read_to_string(&path).unwrap().contains("Bash"));

    bench.tools.allow(&bench.tools.wants("write_flow", &more));
    bench.call("write_flow", more).await.unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("Bash"));
}

#[tokio::test]
async fn a_new_flow_may_be_saved_with_rights_since_saving_runs_nothing() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    let new = json!({"markdown": allowed_to("Fresh", "[Bash]")});
    assert!(bench.tools.wants("write_flow", &new).is_empty());
    bench.call("write_flow", new).await.unwrap();
}

#[test]
fn a_flow_that_cannot_be_saved_is_refused_before_the_person_is_asked() {
    let (bench, _) = bench(Echo::default(), Duration::from_secs(5));
    let refused = |markdown: String| {
        bench
            .tools
            .refuses("write_flow", &json!({"markdown": markdown}))
    };
    let lost = "nodes:\n  - { id: a, type: agent, prompt: \"{{nobody.output}}\" }";
    let why = refused(file("Bad", "", lost)).expect("not valid");
    assert!(why.contains("not valid"), "{why}");
    let why = refused("just words".into()).expect("not a flow");
    assert!(why.contains("not a flow file"), "{why}");
    assert_eq!(refused(file("Fresh", TOPIC, ONE)), None);
    assert!(!bench.folder.path().join("flows").exists());

    // Nor is one whose name is taken, unless it is to replace that one.
    bench.save("taken.md", &file("Taken", TOPIC, ONE));
    let why = refused(file("Taken", TOPIC, ONE)).expect("taken");
    assert!(why.contains("overwrite"), "{why}");
    let replace = json!({"markdown": file("Taken", TOPIC, ONE), "overwrite": true});
    assert_eq!(bench.tools.refuses("write_flow", &replace), None);
}
