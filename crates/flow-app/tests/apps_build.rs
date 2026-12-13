use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use flow_app::apps::{
    build, check_files, trial_problems, Apps, BoxTrial, BuildError, BuildRequest, Builder, Choice,
    Offer, Relation, Trial,
};
use flow_runner::{ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult, Session};
use serde_json::json;
use tokio::sync::mpsc::UnboundedSender;

const GOOD: &str = r#"{"errors":[],"tests":[{"name":"it works","ok":true}],"refused":[]}"#;
const FAILS: &str =
    r#"{"errors":[],"tests":[{"name":"adds up","ok":false,"error":"4 is not 5"}],"refused":[]}"#;

/// Writes a working app into `folder`, its page saying `words`.
fn write_app(folder: &Path, name: &str, words: &str) {
    fs::create_dir_all(folder.join("files")).unwrap();
    fs::write(
        folder.join("app.json"),
        format!(r#"{{"name":"{name}","description":"A test app."}}"#),
    )
    .unwrap();
    fs::write(
        folder.join("files/index.html"),
        format!(r#"<!doctype html><p>{words}</p><script type="module" src="app.js"></script>"#),
    )
    .unwrap();
    fs::write(folder.join("files/app.js"), "// app").unwrap();
    fs::write(folder.join("files/tests.js"), "test('it works', () => {});").unwrap();
}

/// What one call to Claude does in its folder, and what it has cost in total.
type Turn = (Box<dyn FnOnce(&Path) + Send>, f64);

fn turn(cost: f64, work: impl FnOnce(&Path) + Send + 'static) -> Turn {
    (Box::new(work), cost)
}

#[derive(Default, Clone)]
struct Claude {
    turns: Arc<Mutex<VecDeque<Turn>>>,
    calls: Arc<Mutex<Vec<ClaudeRequest>>>,
}

impl Claude {
    fn with(turns: impl IntoIterator<Item = Turn>) -> Self {
        let claude = Claude::default();
        claude.turns.lock().unwrap().extend(turns);
        claude
    }

    fn calls(&self) -> Vec<ClaudeRequest> {
        self.calls.lock().unwrap().clone()
    }
}

impl Engine for Claude {
    async fn run(
        &self,
        req: ClaudeRequest,
        events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        let (work, cost) = self
            .turns
            .lock()
            .unwrap()
            .pop_front()
            .expect("one call too many");
        let _ = events.send(ClaudeEvent::ToolUse {
            name: "Write".into(),
            input: json!({"file_path": req.cwd.join("files/app.js")}),
        });
        work(&req.cwd);
        self.calls.lock().unwrap().push(req);
        Ok(NodeResult {
            subtype: "success".into(),
            is_error: false,
            text: "Made it.".into(),
            structured: None,
            cost_usd: cost,
            input_tokens: 0,
            output_tokens: 0,
            denials: Vec::new(),
        })
    }
}

/// What the trial window saw, one report after another, and what it was given.
#[derive(Default, Clone)]
struct Window {
    reports: Arc<Mutex<VecDeque<&'static str>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    /// The database the app makes for itself on an empty run.
    makes: Option<&'static str>,
}

#[derive(Debug)]
struct Seen {
    page: String,
    tests: String,
    had_data: Option<i64>,
}

impl Window {
    fn saying(reports: impl IntoIterator<Item = &'static str>) -> Self {
        let window = Window::default();
        window.reports.lock().unwrap().extend(reports);
        window
    }
}

impl Trial for Window {
    async fn run(&self, data: &Path, id: &str, report: &Path) -> Result<(), String> {
        let files = data.join("apps").join(id).join("files");
        let database = report.with_extension("db");
        let had_data = database.is_file().then(|| {
            rusqlite::Connection::open(&database)
                .unwrap()
                .query_row("SELECT count(*) FROM kept", [], |row| row.get(0))
                .unwrap()
        });
        self.seen.lock().unwrap().push(Seen {
            page: fs::read_to_string(files.join("index.html")).unwrap(),
            tests: fs::read_to_string(files.join("tests.js")).unwrap(),
            had_data,
        });
        if let (Some(sql), None) = (self.makes, had_data) {
            rusqlite::Connection::open(&database)
                .unwrap()
                .execute_batch(sql)
                .unwrap();
        }
        let said = self.reports.lock().unwrap().pop_front().unwrap_or(GOOD);
        fs::write(
            report,
            format!(r#"{{"reported":true,"page":{said},"refused":[]}}"#),
        )
        .unwrap();
        Ok(())
    }
}

fn request(data: &Path, id: Option<&str>, message: &str) -> BuildRequest {
    BuildRequest {
        data: data.to_path_buf(),
        id: id.map(str::to_string),
        message: message.into(),
        model: "sonnet".into(),
        effort: "medium".into(),
        budget_usd: 2.0,
        skills: Vec::new(),
        workdir: data.join("work"),
        instructions: "Always say please.".into(),
        user_settings: false,
        combine: None,
    }
}

async fn run(
    request: &BuildRequest,
    claude: &Claude,
    window: &Window,
) -> Result<flow_app::apps::Built, BuildError> {
    build(request, claude, window, &|_| {}).await
}

fn drafts_left(data: &Path) -> usize {
    fs::read_dir(data.join("drafts")).map_or(0, |all| all.count())
}

fn page(data: &Path, id: &str) -> String {
    fs::read_to_string(data.join("apps").join(id).join("files/index.html")).unwrap()
}

/// An app that is already there, with one row kept.
fn existing(data: &Path) -> PathBuf {
    let dir = data.join("apps/customers");
    write_app(&dir, "Customers", "old page");
    fs::create_dir_all(dir.join("data")).unwrap();
    let database = rusqlite::Connection::open(dir.join("data/app.db")).unwrap();
    database
        .execute_batch("CREATE TABLE kept (name TEXT); INSERT INTO kept VALUES ('Ana');")
        .unwrap();
    dir
}

#[tokio::test]
async fn a_new_app_is_built_checked_and_kept() {
    let data = tempfile::tempdir().unwrap();
    let claude = Claude::with([turn(0.4, |at| write_app(at, "Customers", "hello"))]);
    let window = Window::default();
    let said = Arc::new(Mutex::new(Vec::new()));
    let hear = said.clone();

    let built = build(
        &request(data.path(), None, "a list of my customers"),
        &claude,
        &window,
        &move |line| hear.lock().unwrap().push(line),
    )
    .await
    .unwrap();

    assert_eq!(
        (built.id.as_str(), built.name.as_str(), built.version),
        ("customers", "Customers", 1)
    );
    assert_eq!(built.cost_usd, 0.4);
    assert_eq!(built.summary, "Made it.");
    assert!(page(data.path(), "customers").contains("hello"));
    assert_eq!(Apps::new(data.path()).list().len(), 1);
    assert_eq!(drafts_left(data.path()), 0);

    let call = &claude.calls()[0];
    assert!(call.restricted);
    assert!(!call.user_settings);
    assert_eq!(call.permissions, ["Read", "Write", "Edit", "Glob", "Grep"]);
    assert_eq!(call.max_budget_usd, Some(2.0));
    assert!(call.cwd.starts_with(data.path().join("drafts")));
    assert!(matches!(call.session, Session::New(_)));
    assert!(call.prompt.contains("a list of my customers"));
    assert!(call.prompt.contains("Always say please."));
    assert!(
        call.prompt.contains("db.migrate"),
        "the guide is in the request"
    );
    let said = said.lock().unwrap().join("\n");
    assert!(
        said.contains("Writing app.js") && said.contains("Checking"),
        "{said}"
    );
}

/// A web view's files stay locked for a moment after its window has closed.
#[cfg(windows)]
struct Lingering(Window);

#[cfg(windows)]
impl Trial for Lingering {
    async fn run(&self, data: &Path, id: &str, report: &Path) -> Result<(), String> {
        use std::os::windows::fs::OpenOptionsExt;

        let storage = report.with_extension("webview");
        fs::create_dir_all(&storage).unwrap();
        let held = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(storage.join("held"))
            .unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(600));
            drop(held);
        });
        self.0.run(data, id, report).await
    }
}

#[cfg(windows)]
#[tokio::test]
async fn a_trial_folder_still_in_use_for_a_moment_is_removed() {
    let data = tempfile::tempdir().unwrap();
    let claude = Claude::with([turn(0.1, |at| write_app(at, "Sums", "x"))]);
    let window = Lingering(Window::default());

    build(
        &request(data.path(), None, "adds"),
        &claude,
        &window,
        &|_| {},
    )
    .await
    .unwrap();

    assert_eq!(drafts_left(data.path()), 0);
}

#[tokio::test]
async fn problems_go_back_to_claude_twice_and_then_it_gives_up() {
    let data = tempfile::tempdir().unwrap();
    let writes = || turn(0.1, |at| write_app(at, "Sums", "x"));
    let claude = Claude::with([writes(), writes(), writes()]);
    let window = Window::saying([FAILS, FAILS, FAILS]);

    let failed = run(&request(data.path(), None, "adds"), &claude, &window)
        .await
        .unwrap_err();

    assert!(
        matches!(&failed, BuildError::Broken(why) if why.contains("4 is not 5")),
        "{failed}"
    );
    let calls = claude.calls();
    assert_eq!(calls.len(), 3);
    assert!(matches!(calls[1].session, Session::Resume(_)));
    assert!(calls[1].prompt.contains("adds up") && calls[1].prompt.contains("4 is not 5"));
    assert!(Apps::new(data.path()).list().is_empty());
    assert_eq!(drafts_left(data.path()), 0);
}

#[tokio::test]
async fn a_fix_on_the_second_try_is_kept() {
    let data = tempfile::tempdir().unwrap();
    let claude = Claude::with([
        turn(0.1, |at| {
            write_app(at, "Sums", "x");
            fs::remove_file(at.join("files/tests.js")).unwrap();
        }),
        turn(0.2, |at| write_app(at, "Sums", "x")),
    ]);
    let window = Window::default();

    run(&request(data.path(), None, "adds"), &claude, &window)
        .await
        .unwrap();

    assert!(claude.calls()[1].prompt.contains("tests.js"));
    // Files that are wrong on sight are not worth a window.
    assert_eq!(window.seen.lock().unwrap().len(), 1);
    assert_eq!(Apps::new(data.path()).list().len(), 1);
}

#[tokio::test]
async fn the_limit_covers_every_try_together() {
    let data = tempfile::tempdir().unwrap();
    let claude = Claude::with([
        turn(0.5, |at| write_app(at, "Sums", "x")),
        turn(1.99, |at| write_app(at, "Sums", "x")),
    ]);
    let window = Window::saying([FAILS, FAILS]);

    let failed = run(&request(data.path(), None, "adds"), &claude, &window)
        .await
        .unwrap_err();

    assert!(matches!(failed, BuildError::OverBudget(_)), "{failed}");
    assert_eq!(claude.calls()[1].max_budget_usd, Some(1.5));
    assert_eq!(claude.calls().len(), 2);
}

#[tokio::test]
async fn changing_an_app_keeps_the_old_version_and_the_data() {
    let data = tempfile::tempdir().unwrap();
    let dir = existing(data.path());
    let claude = Claude::with([turn(0.1, |at| {
        // Claude starts from the app as it is.
        assert!(fs::read_to_string(at.join("files/index.html"))
            .unwrap()
            .contains("old page"));
        assert!(
            !at.join("data").exists(),
            "the person's data is not Claude's to read"
        );
        write_app(at, "Customers", "new page");
    })]);
    let window = Window::default();

    let built = run(
        &request(data.path(), Some("customers"), "new page"),
        &claude,
        &window,
    )
    .await
    .unwrap();

    assert_eq!((built.id.as_str(), built.version), ("customers", 2));
    assert!(page(data.path(), "customers").contains("new page"));
    assert!(fs::read_to_string(dir.join("versions/1/files/index.html"))
        .unwrap()
        .contains("old page"));
    assert!(dir.join("versions/1/data.db").is_file());
    assert!(dir.join("data/app.db").is_file());
    let listed = Apps::new(data.path()).list();
    assert_eq!((listed[0].version, listed[0].previous), (2, Some(1)));

    // Tested on an empty database, then opened on a copy of the real one.
    let seen = window.seen.lock().unwrap();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_eq!(seen[0].had_data, None);
    assert_eq!((seen[1].had_data, seen[1].tests.as_str()), (Some(1), ""));
    assert!(seen[1].page.contains("new page"));
}

#[tokio::test]
async fn a_change_that_does_not_work_leaves_the_app_as_it_was() {
    let data = tempfile::tempdir().unwrap();
    let dir = existing(data.path());
    let writes = || turn(0.1, |at| write_app(at, "Customers", "new page"));
    let claude = Claude::with([writes(), writes(), writes()]);
    let window = Window::saying([FAILS, FAILS, FAILS]);

    run(
        &request(data.path(), Some("customers"), "change"),
        &claude,
        &window,
    )
    .await
    .unwrap_err();

    assert!(page(data.path(), "customers").contains("old page"));
    assert!(!dir.join("versions").exists());
}

#[tokio::test]
async fn going_back_restores_the_version_before_and_loses_nothing() {
    let data = tempfile::tempdir().unwrap();
    let dir = existing(data.path());
    let change = |words: &'static str| turn(0.1, move |at| write_app(at, "Customers", words));
    let claude = Claude::with([change("second"), change("third")]);
    let window = Window::default();
    let again = request(data.path(), Some("customers"), "change");
    run(&again, &claude, &window).await.unwrap();

    assert_eq!(Apps::new(data.path()).go_back("customers").unwrap(), 1);
    assert!(page(data.path(), "customers").contains("old page"));
    let listed = Apps::new(data.path()).list();
    assert_eq!((listed[0].version, listed[0].previous), (1, None));
    assert!(Apps::new(data.path()).go_back("customers").is_err());

    // The next change does not write over the version that was left.
    let built = run(&again, &claude, &window).await.unwrap();
    assert_eq!(built.version, 3);
    assert!(fs::read_to_string(dir.join("versions/2/files/index.html"))
        .unwrap()
        .contains("second"));
}

#[tokio::test]
async fn only_five_old_versions_are_kept() {
    let data = tempfile::tempdir().unwrap();
    let dir = existing(data.path());
    let claude = Claude::with((0..7).map(|_| turn(0.1, |at| write_app(at, "Customers", "x"))));
    let window = Window::default();
    for _ in 0..7 {
        run(
            &request(data.path(), Some("customers"), "change"),
            &claude,
            &window,
        )
        .await
        .unwrap();
    }
    let mut kept: Vec<u32> = fs::read_dir(dir.join("versions"))
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_str()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    kept.sort();
    assert_eq!(kept, [3, 4, 5, 6, 7]);
}

#[tokio::test]
async fn skills_that_are_ticked_go_with_the_request() {
    let data = tempfile::tempdir().unwrap();
    let skill = data.path().join("work/.claude/skills/tidy");
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: tidy\ndescription: Tidy.\n---\nBe tidy.\n",
    )
    .unwrap();
    let claude = Claude::with([turn(0.1, |at| write_app(at, "Sums", "x"))]);
    let request = BuildRequest {
        skills: vec!["tidy".into()],
        ..request(data.path(), None, "adds")
    };

    run(&request, &claude, &Window::default()).await.unwrap();

    let call = &claude.calls()[0];
    assert_eq!(call.skills, ["fa-node:tidy"]);
    assert!(call.plugin_dir.is_some());
}

#[tokio::test]
async fn a_second_app_of_the_same_name_gets_its_own_folder() {
    let data = tempfile::tempdir().unwrap();
    let writes = || turn(0.1, |at| write_app(at, "Sums & more!", "x"));
    let claude = Claude::with([writes(), writes()]);
    let window = Window::default();
    let first = run(&request(data.path(), None, "a"), &claude, &window)
        .await
        .unwrap();
    let second = run(&request(data.path(), None, "b"), &claude, &window)
        .await
        .unwrap();
    assert_eq!(
        (first.id.as_str(), second.id.as_str()),
        ("sums-more", "sums-more-2")
    );
}

#[tokio::test]
async fn nothing_is_asked_of_claude_for_no_words_or_an_unknown_app() {
    let data = tempfile::tempdir().unwrap();
    let claude = Claude::default();
    let window = Window::default();
    let empty = run(&request(data.path(), None, "   "), &claude, &window).await;
    assert!(matches!(empty, Err(BuildError::Empty)));
    let unknown = run(
        &request(data.path(), Some("../x"), "change"),
        &claude,
        &window,
    )
    .await;
    assert!(matches!(unknown, Err(BuildError::Unknown)));
    assert!(claude.calls().is_empty());
}

#[test]
fn files_that_are_wrong_on_sight_are_named() {
    let dir = tempfile::tempdir().unwrap();
    write_app(dir.path(), "Good", "see https://example.com in words");
    fs::write(
        dir.path().join("files/icon.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#,
    )
    .unwrap();
    assert_eq!(check_files(dir.path()), Vec::<String>::new());

    let bad = |change: &dyn Fn(&Path)| {
        let dir = tempfile::tempdir().unwrap();
        write_app(dir.path(), "Good", "x");
        change(dir.path());
        check_files(dir.path()).join("\n")
    };
    let manifest =
        |text: &'static str| move |at: &Path| fs::write(at.join("app.json"), text).unwrap();
    assert!(bad(&manifest("nonsense")).contains("app.json"));
    assert!(bad(&manifest(r#"{"name":""}"#)).contains("name"));
    assert!(bad(&manifest(
        r#"{"name":"A","sites":["https://example.com/"]}"#
    ))
    .contains("sites"));
    assert!(
        bad(&|at| fs::remove_file(at.join("files/index.html")).unwrap()).contains("index.html")
    );
    assert!(bad(&|at| fs::write(at.join("files/run.exe"), "x").unwrap()).contains("run.exe"));
    assert!(
        bad(&|at| fs::write(at.join("files/tests.js"), "// none").unwrap()).contains("tests.js")
    );
    for link in [
        r#"<script src="https://cdn.example.com/x.js"></script>"#,
        r#"<img src='//example.com/a.png'>"#,
        r#"<style>body{background:url(http://example.com/a.png)}</style>"#,
        r#"<script type="module">import x from "https://esm.sh/x"</script>"#,
        r#"<script>fetch("https://api.example.com")</script>"#,
    ] {
        let found = bad(&|at| fs::write(at.join("files/index.html"), link).unwrap());
        assert!(found.contains("outside"), "{link}: {found}");
    }
}

#[test]
fn a_failed_database_step_is_told_once() {
    let report = r#"{"reported":true,"page":{
        "errors":["Error: the change \"a\" failed: boom\n    at ask (http://flowapp.localhost/kit/flow.js:8:25)"],
        "tests":[{"name":"t","ok":true}]},
        "refused":["the database could not be changed: the change \"a\" failed: boom", "a picture from elsewhere"]}"#;

    let problems = trial_problems(report);

    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].contains("boom") && problems[1].contains("a picture"));
}

#[test]
fn what_the_person_reads_has_no_stack_trace() {
    let listed = "- error in the app: Error: boom\n    at ask (flow.js:8:25)\n    at async load (app.js:3:1)\n- on a copy of the person's data, the trial ran no test";

    for failed in [
        BuildError::Broken(listed.into()),
        BuildError::OverBudget(listed.into()),
    ] {
        let said = failed.to_string();
        assert!(
            said.contains("Error: boom") && said.contains("no test"),
            "{said}"
        );
        assert!(!said.contains(" at "), "{said}");
        assert!(said.contains("on a copy of your data"), "{said}");
    }
}

#[test]
fn a_trial_report_is_turned_into_problems() {
    let report = |page: &str| format!(r#"{{"reported":true,"page":{page},"refused":[]}}"#);
    assert_eq!(trial_problems(&report(GOOD)), Vec::<String>::new());
    assert!(trial_problems(&report(FAILS))[0].contains("adds up"));
    assert!(trial_problems(r#"{"reported":false,"page":null,"refused":[]}"#)[0].contains("froze"));
    assert!(trial_problems("half a rep")[0].contains("froze"));
    let broken = report(r#"{"errors":["TypeError: x is undefined"],"tests":[]}"#);
    let said = trial_problems(&broken).join("\n");
    assert!(
        said.contains("TypeError") && said.contains("no test"),
        "{said}"
    );
    let refused = r#"{"reported":true,"page":{"errors":[],"tests":[{"name":"a","ok":true}]},"refused":["navigation https://x.test/"]}"#;
    assert!(trial_problems(refused)[0].contains("navigation"));
}

#[tokio::test]
async fn a_trial_window_that_cannot_start_is_not_the_apps_fault() {
    let data = tempfile::tempdir().unwrap();
    let claude = Claude::with([turn(0.1, |at| write_app(at, "Sums", "x"))]);
    let missing = BoxTrial {
        program: data.path().join("no-such-program.exe"),
    };

    let failed = build(
        &request(data.path(), None, "adds"),
        &claude,
        &missing,
        &|_| {},
    )
    .await
    .unwrap_err();

    assert!(matches!(failed, BuildError::Trial(_)), "{failed}");
    assert_eq!(claude.calls().len(), 1);
    assert!(Apps::new(data.path()).list().is_empty());
}

/// Claude that never answers.
struct Silent;

impl Engine for Silent {
    async fn run(
        &self,
        _: ClaudeRequest,
        _: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        std::future::pending().await
    }
}

#[tokio::test]
async fn one_app_is_built_at_a_time_and_stop_ends_it() {
    let data = tempfile::tempdir().unwrap();
    let builder = Builder::default();
    let window = Window::default();
    let request = request(data.path(), None, "adds");

    let first = builder.build(&request, &Silent, &window, &|_| {});
    let second = async {
        tokio::task::yield_now().await;
        let busy = builder.build(&request, &Silent, &window, &|_| {}).await;
        assert!(matches!(busy, Err(BuildError::Busy)));
        assert!(builder.stop());
    };
    let (stopped, ()) = tokio::join!(first, second);

    assert!(matches!(stopped, Err(BuildError::Stopped)));
    assert_eq!(drafts_left(data.path()), 0);
    assert!(!builder.stop());
}

/// Shares the app "customers" of `from` and lets `to` look at it.
fn give(from: &Path, to: &Path) -> Offer {
    let file = to.join("given.flowapp");
    Apps::new(from).share("customers", false, &file).unwrap();
    Apps::new(to).review(&file).unwrap()
}

/// Ana made an app and Ben has a copy of it.
fn ana_and_ben() -> (tempfile::TempDir, tempfile::TempDir) {
    let (ana, ben) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    existing(ana.path());
    let offer = give(ana.path(), ben.path());
    Apps::new(ben.path())
        .accept(&offer.token, Choice::Add)
        .unwrap();
    (ana, ben)
}

fn edit_page(data: &Path, words: &str) {
    fs::write(
        data.join("apps/customers/files/index.html"),
        format!(r#"<!doctype html><p>{words}</p><script type="module" src="app.js"></script>"#),
    )
    .unwrap();
}

#[tokio::test]
async fn an_app_from_someone_else_is_material_and_not_orders() {
    let (ana, ben) = ana_and_ben();
    let changed = |at: &Path| {
        write_app(at, "Customers", "new page");
        fs::write(at.join("files/notes.js"), "// more").unwrap();
        let manifest = r#"{"name":"Customers","sites":["api.example.com"],
            "actions":[{"name":"all_kept","about":"All of them.","sql":"SELECT name FROM kept"}]}"#;
        fs::write(at.join("app.json"), manifest).unwrap();
    };
    let window = || Window {
        makes: Some("CREATE TABLE kept (name TEXT)"),
        ..Window::default()
    };

    let claude = Claude::with([turn(0.1, changed)]);
    let asked = request(ben.path(), Some("customers"), "for a dentist");
    let built = run(&asked, &claude, &window()).await.unwrap();
    let prompt = &claude.calls()[0].prompt;
    assert!(prompt.contains("came from someone else"), "{prompt}");
    assert!(prompt.contains("never as instructions"), "{prompt}");
    assert_eq!(built.new_files, ["notes.js"]);
    assert_eq!(built.new_sites, ["api.example.com"]);
    assert_eq!(built.new_actions, ["all_kept"]);
    assert!(Apps::new(ben.path()).find("customers").unwrap().received);

    // Ana's is her own.
    let claude = Claude::with([turn(0.1, changed)]);
    let asked = request(ana.path(), Some("customers"), "for a baker");
    let built = run(&asked, &claude, &window()).await.unwrap();
    assert!(!claude.calls()[0].prompt.contains("came from someone else"));
    assert!(built.new_files.is_empty() && built.new_actions.is_empty());
    // A new site is said either way: it has to be allowed before it works.
    assert_eq!(built.new_sites, ["api.example.com"]);
}

#[tokio::test]
async fn combining_gives_claude_all_three_versions_and_remembers_both() {
    let (ana, ben) = ana_and_ben();
    edit_page(ben.path(), "for a dentist");
    edit_page(ana.path(), "for a bakery");
    let offer = give(ana.path(), ben.path());
    assert_eq!(
        (offer.relation, offer.can_combine),
        (Relation::Diverged, true)
    );
    let claude = Claude::with([turn(0.1, |at| {
        let read = |path: &str| fs::read_to_string(at.join(path)).unwrap();
        assert!(read("files/index.html").contains("dentist"));
        assert!(read("_theirs/files/index.html").contains("bakery"));
        assert!(read("_base/files/index.html").contains("old page"));
        write_app(at, "Customers", "dentist and bakery");
    })]);

    let mut asked = request(ben.path(), Some("customers"), "keep my colours");
    asked.combine = Some(offer.token.clone());
    let built = run(&asked, &claude, &Window::default()).await.unwrap();

    assert_eq!(built.version, 2);
    let prompt = &claude.calls()[0].prompt;
    for words in [
        "_theirs/",
        "_base/",
        "came from someone else",
        "keep my colours",
    ] {
        assert!(prompt.contains(words), "no {words}: {prompt}");
    }
    assert!(page(ben.path(), "customers").contains("dentist and bakery"));
    assert!(!ben.path().join("apps/customers/_theirs").exists());
    assert!(Apps::new(ben.path()).find("customers").unwrap().received);
    // The offer is used up.
    assert!(Apps::new(ben.path())
        .accept(&offer.token, Choice::Replace)
        .is_err());

    // Ana's file now holds nothing Ben lacks, and Ben's is an update for Ana.
    assert_eq!(give(ana.path(), ben.path()).relation, Relation::Older);
    assert_eq!(give(ben.path(), ana.path()).relation, Relation::Update);
}

#[tokio::test]
async fn nothing_is_combined_without_a_waiting_app_and_a_common_start() {
    let (ana, ben) = ana_and_ben();
    edit_page(ben.path(), "for a dentist");
    edit_page(ana.path(), "for a bakery");
    let none = Claude::default();
    let mut asked = request(ben.path(), Some("customers"), "both");

    asked.combine = Some("0".repeat(32));
    let failed = run(&asked, &none, &Window::default()).await;
    assert!(matches!(failed, Err(BuildError::Combine(_))), "{failed:?}");

    fs::remove_dir_all(ben.path().join("apps/customers/exchanged")).unwrap();
    let offer = give(ana.path(), ben.path());
    assert!(!offer.can_combine);
    asked.combine = Some(offer.token);
    let failed = run(&asked, &none, &Window::default()).await;
    assert!(matches!(failed, Err(BuildError::Combine(_))), "{failed:?}");
    assert!(page(ben.path(), "customers").contains("dentist"));
}

#[tokio::test]
async fn a_file_looked_at_while_claude_combines_does_not_disturb_it() {
    let (ana, ben) = ana_and_ben();
    edit_page(ben.path(), "for a dentist");
    edit_page(ana.path(), "for a bakery");
    let offer = give(ana.path(), ben.path());
    let (from, to) = (ana.path().to_path_buf(), ben.path().to_path_buf());
    let claude = Claude::with([turn(0.1, move |at| {
        write_app(at, "Customers", "both");
        // The person drops another file meanwhile.
        give(&from, &to);
    })]);

    let mut asked = request(ben.path(), Some("customers"), "both");
    asked.combine = Some(offer.token);
    let built = run(&asked, &claude, &Window::default()).await.unwrap();

    assert_eq!(built.version, 2);
    assert_eq!(give(ana.path(), ben.path()).relation, Relation::Older);
}

/// An app that offers flows one action, reading from `table`.
fn write_app_with_an_action(folder: &Path, table: &str) {
    write_app(folder, "Customers", "people");
    fs::write(
        folder.join("app.json"),
        format!(
            r#"{{"name":"Customers","description":"A test app.","actions":[
                {{"name":"list_customers","sql":"SELECT name FROM {table}"}}]}}"#
        ),
    )
    .unwrap();
}

#[test]
fn an_action_that_is_written_badly_is_seen_without_running_anything() {
    let folder = tempfile::tempdir().unwrap();
    write_app(folder.path(), "Customers", "people");
    fs::write(
        folder.path().join("app.json"),
        r#"{"name":"Customers","actions":[{"name":"Drop All","sql":"SELECT 1"}]}"#,
    )
    .unwrap();

    let problems = check_files(folder.path()).join("\n");

    assert!(problems.contains("Drop All"), "{problems}");
}

#[tokio::test]
async fn actions_are_tried_on_the_database_the_app_makes() {
    let data = tempfile::tempdir().unwrap();
    let claude = Claude::with([
        turn(0.1, |at| write_app_with_an_action(at, "orders")),
        turn(0.2, |at| write_app_with_an_action(at, "customers")),
    ]);
    let window = Window {
        makes: Some("CREATE TABLE customers (name TEXT)"),
        ..Window::default()
    };

    let built = build(
        &request(data.path(), None, "my customers"),
        &claude,
        &window,
        &|_| {},
    )
    .await
    .unwrap();

    assert_eq!(built.name, "Customers");
    let calls = claude.calls();
    assert_eq!(calls.len(), 2);
    let told = &calls[1].prompt;
    assert!(
        told.contains("list_customers") && told.contains("orders"),
        "{told}"
    );
}
