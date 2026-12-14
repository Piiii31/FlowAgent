//! The box: `flowagent-desktop app <id>` starts this program again as a window
//! of its own that shows one app. It is built on the web view alone, so the page
//! has no bridge to FlowAgent: no commands, no plugins, nothing to call. All it
//! can reach is what the private `flowapp://` address below answers.

use std::borrow::Cow;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flow_app::apps::{
    answer_db, answer_fetch, answer_tools, app_dir, ask_line, failed_change, may_navigate,
    page_ask, read_reply, safe_file_name, serve, AppDb, Limits, HEADERS, PAGE_GUARD, REFRESH,
    SCHEME, TRIAL_HARNESS,
};
use flow_app::{data_dir, Settings, Theme};
use serde_json::json;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use wry::http::{Method, Request, Response};
use wry::{
    NewWindowResponse, PermissionResponse, RequestAsyncResponder, WebContext, WebViewBuilder,
};

/// A trial that has not reported by now has frozen or never started.
const TRIAL_LIMIT: Duration = Duration::from_secs(40);
/// Refusals can arrive just after the page's report does.
const SETTLE: Duration = Duration::from_millis(1500);
/// The most a page may send in one request.
const LARGEST_REQUEST: usize = 8 * 1024 * 1024;
const JSON: &str = "application/json; charset=utf-8";
/// After a no, how long the next press waits, so an app cannot ask at once again.
const QUIET: Duration = Duration::from_secs(2);

enum Mode {
    /// A window for the user.
    Open,
    /// The check of a new build: hidden, with a database and browser storage
    /// thrown away afterwards, running the app's tests.
    Trial(PathBuf),
    /// For the check of the box itself: hidden, the app's own folders, and the
    /// page sends the report on its own.
    Probe(PathBuf),
}

struct Arguments {
    id: String,
    data: PathBuf,
    mode: Mode,
}

fn arguments() -> Option<Arguments> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "app" {
        return None;
    }
    let id = args.next()?.into_string().ok()?;
    let mut parsed = Arguments {
        id,
        data: data_dir(),
        mode: Mode::Open,
    };
    while let Some(name) = args.next() {
        let value = PathBuf::from(args.next()?);
        match name.to_str()? {
            "--data" => parsed.data = value,
            "--trial" => parsed.mode = Mode::Trial(value),
            "--probe" => parsed.mode = Mode::Probe(value),
            _ => return None,
        }
    }
    Some(parsed)
}

/// Debug builds can switch a layer off, to show that a test of the box really
/// does notice an open one. Release builds have no such switch.
pub(crate) fn switched_off(layer: &str) -> bool {
    cfg!(debug_assertions)
        && std::env::var("FLOWAGENT_BOX_CONTROL")
            .is_ok_and(|off| off.split(',').any(|name| name == layer))
}

/// What the page was refused, for the report of a trial.
#[derive(Clone, Default)]
struct Refused(Arc<Mutex<Vec<String>>>);

impl Refused {
    fn note(&self, what: String) {
        let mut list = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if list.len() < 100 {
            list.push(what);
        }
    }

    fn list(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn answer(status: u16, content_type: &str, body: Vec<u8>) -> Response<Cow<'static, [u8]>> {
    let mut response = Response::builder()
        .status(status)
        .header("Content-Type", content_type);
    for (name, value) in HEADERS {
        if *name == "Content-Security-Policy" && switched_off("csp") {
            continue;
        }
        response = response.header(*name, *value);
    }
    response
        .body(Cow::Owned(body))
        .unwrap_or_else(|_| Response::new(Cow::Owned(Vec::new())))
}

fn nothing() -> Response<Cow<'static, [u8]>> {
    answer(404, "text/plain; charset=utf-8", Vec::new())
}

/// What the window's own thread is asked to do.
enum Signal {
    Reported(Vec<u8>),
    Save(Vec<u8>, RequestAsyncResponder),
    /// From FlowAgent: the app was asked for again, or is about to be deleted.
    Front,
    Close,
    /// Something else wrote to the app's database.
    Changed,
    /// The page pressed a button that runs a flow.
    Press(Vec<u8>, RequestAsyncResponder),
    /// What FlowAgent says came of a press.
    Answer(u64, String),
}

/// FlowAgent tells a window it opened what to do, one order on a line. When the
/// line ends, FlowAgent is no longer there, and the window goes with it: a later
/// FlowAgent would not know about it, and could not delete its app.
fn listen(input: impl BufRead, mut tell: impl FnMut(Signal) -> bool) {
    for line in input.lines() {
        let signal = match line.as_deref().map(str::trim) {
            Ok("front") => Signal::Front,
            Ok("close") => Signal::Close,
            Ok(other) => match read_reply(other) {
                Some((ask, body)) => Signal::Answer(ask, body),
                None => continue,
            },
            Err(_) => break,
        };
        if !tell(signal) {
            return;
        }
    }
    tell(Signal::Close);
}

/// Everything the page can ask for goes through here.
struct Door {
    files: PathBuf,
    database: mpsc::Sender<(Vec<u8>, RequestAsyncResponder)>,
    internet: mpsc::Sender<(Vec<u8>, RequestAsyncResponder)>,
    window: Mutex<EventLoopProxy<Signal>>,
    reporting: bool,
}

impl Door {
    fn open(&self, request: Request<Vec<u8>>, responder: RequestAsyncResponder) {
        if request.uri().host() != Some("localhost") || request.body().len() > LARGEST_REQUEST {
            return responder.respond(nothing());
        }
        if request.method() == Method::GET {
            let served = serve(&self.files, request.uri().path());
            return responder.respond(answer(served.status, served.content_type, served.body));
        }
        if request.method() != Method::POST {
            return responder.respond(nothing());
        }
        let path = request.uri().path().to_string();
        let body = request.into_body();
        match path.as_str() {
            // The database has its own thread, so a slow question does not
            // hold up the window.
            "/__flow/db" => {
                if let Err(unsent) = self.database.send((body, responder)) {
                    unsent.0 .1.respond(nothing());
                }
            }
            "/__flow/fetch" => {
                if let Err(unsent) = self.internet.send((body, responder)) {
                    unsent.0 .1.respond(nothing());
                }
            }
            "/__flow/save" => self.send(Signal::Save(body, responder)),
            "/__flow/flow" => self.send(Signal::Press(body, responder)),
            "/__flow/trial" if self.reporting => {
                self.send(Signal::Reported(body));
                responder.respond(answer(200, JSON, b"{}".to_vec()));
            }
            _ => responder.respond(nothing()),
        }
    }

    fn send(&self, signal: Signal) {
        let window = self.window.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = window.send_event(signal);
    }
}

/// How often the database is looked at for changes by someone else.
const LOOK: Duration = Duration::from_secs(2);

/// Answers the page's database questions one at a time, in order, and tells the
/// window when something else has written to the file.
fn database(
    path: PathBuf,
    refused: Refused,
    window: EventLoopProxy<Signal>,
) -> mpsc::Sender<(Vec<u8>, RequestAsyncResponder)> {
    let (jobs, waiting) = mpsc::channel::<(Vec<u8>, RequestAsyncResponder)>();
    std::thread::spawn(move || {
        let mut open = None;
        let mut seen = None;
        loop {
            let (body, responder) = match waiting.recv_timeout(LOOK) {
                Ok(job) => job,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(Ok(db)) = &open {
                        let now = AppDb::data_version(db);
                        if now != seen {
                            seen = now;
                            let _ = window.send_event(Signal::Changed);
                        }
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            if open.is_none() {
                open = Some(
                    path.parent()
                        .map(std::fs::create_dir_all)
                        .transpose()
                        .map_err(|e| e.to_string())
                        .and_then(|_| {
                            AppDb::open(&path, Limits::default()).map_err(|e| e.to_string())
                        }),
                );
            }
            let said = match &mut open {
                Some(Ok(db)) => answer_db(db, &body),
                other => {
                    let why = match other {
                        Some(Err(why)) => why.clone(),
                        _ => "the database is not open".into(),
                    };
                    json!({"ok": false, "error": why}).to_string().into_bytes()
                }
            };
            if let Some(why) = failed_change(&body, &said) {
                refused.note(why);
            }
            // Where the page starts from. Its own writes do not change it.
            if seen.is_none() {
                if let Some(Ok(db)) = &open {
                    seen = db.data_version();
                }
            }
            responder.respond(answer(200, JSON, said));
        }
    });
    jobs
}

/// How many fetches can be under way at once. The others wait in line.
const FETCHERS: usize = 4;

/// The app's way out, on threads of its own: a slow site holds up neither the
/// window nor the database. The gate in `flow-app` decides what may go.
fn internet(
    data: PathBuf,
    id: String,
    online: bool,
) -> mpsc::Sender<(Vec<u8>, RequestAsyncResponder)> {
    let (jobs, waiting) = mpsc::channel::<(Vec<u8>, RequestAsyncResponder)>();
    let waiting = Arc::new(Mutex::new(waiting));
    for _ in 0..FETCHERS {
        let (waiting, data, id) = (waiting.clone(), data.clone(), id.clone());
        std::thread::spawn(move || loop {
            let job = waiting
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv();
            let Ok((body, responder)) = job else { break };
            let said = if online {
                answer_fetch(&data, &id, &body)
            } else {
                json!({"ok": false, "error": "the check of an app runs without the internet"})
                    .to_string()
                    .into_bytes()
            };
            responder.respond(answer(200, JSON, said));
        });
    }
    jobs
}

/// The page asks to save text; the user picks where, or says no.
fn save(window: &Window, body: &[u8], hidden: bool) -> serde_json::Value {
    #[derive(serde::Deserialize)]
    struct Asked {
        name: String,
        content: String,
    }
    let Ok(asked) = serde_json::from_slice::<Asked>(body) else {
        return json!({"ok": false, "error": "nothing to save"});
    };
    // A hidden window has nobody to ask.
    let chosen = (!hidden)
        .then(|| {
            rfd::FileDialog::new()
                .set_parent(window)
                .set_file_name(safe_file_name(&asked.name))
                .save_file()
        })
        .flatten();
    match chosen.map(|path| std::fs::write(path, asked.content)) {
        Some(Ok(())) => json!({"ok": true, "saved": true}),
        Some(Err(e)) => json!({"ok": false, "error": format!("could not save: {e}")}),
        None => json!({"ok": true, "saved": false}),
    }
}

/// The presses of this window. One waits at a time.
struct Presses {
    asked: u64,
    waiting: Option<(u64, RequestAsyncResponder)>,
    said_no: Option<Instant>,
}

impl Presses {
    fn new() -> Self {
        // Another number for every window, so that an answer meant for an
        // earlier window of the same app reaches nobody.
        let asked = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        Presses {
            asked,
            waiting: None,
            said_no: None,
        }
    }

    /// Passes the press on to FlowAgent, which asks the person and answers.
    /// `out` is where FlowAgent listens, when there is one.
    fn ask(&mut self, body: &[u8], out: Option<impl Write>, responder: RequestAsyncResponder) {
        let busy = self.waiting.is_some() || self.said_no.is_some_and(|at| at.elapsed() < QUIET);
        let why = match (out, busy) {
            (None, _) => "there is no FlowAgent to ask".to_string(),
            (_, true) => "FlowAgent is still busy with the last press".to_string(),
            (Some(mut out), false) => match page_ask(self.asked + 1, body) {
                Ok(ask) => {
                    let said = writeln!(out, "{}", ask_line(&ask)).and_then(|()| out.flush());
                    match said {
                        Ok(()) => {
                            self.asked = ask.ask;
                            self.waiting = Some((ask.ask, responder));
                            return;
                        }
                        Err(_) => "FlowAgent is not there".to_string(),
                    }
                }
                Err(why) => why,
            },
        };
        let said = json!({"ok": false, "error": why}).to_string().into_bytes();
        responder.respond(answer(200, JSON, said));
    }

    fn answer(&mut self, ask: u64, body: String) {
        let ours = self.waiting.as_ref().is_some_and(|(n, _)| *n == ask);
        let Some((_, responder)) = self.waiting.take_if(|_| ours) else {
            return;
        };
        let said: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        if said["ran"] == false {
            self.said_no = Some(Instant::now());
        }
        responder.respond(answer(200, JSON, body.into_bytes()));
    }
}

fn write_report(to: &Path, page: Option<&[u8]>, refused: &Refused) -> bool {
    let page: serde_json::Value = page
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or(serde_json::Value::Null);
    let report = json!({
        "reported": !page.is_null(),
        "page": page,
        "refused": refused.list(),
    });
    std::fs::write(to, report.to_string()).is_ok()
}

/// The name in the app's `app.json`, or its id.
fn title(dir: &Path, id: &str) -> String {
    std::fs::read_to_string(dir.join("app.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|manifest| manifest["name"].as_str().map(str::to_string))
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| id.to_string())
}

/// `app-tools <id> ...`: how Claude Code starts this program to answer a flow's
/// step about one of the apps, over its input and output, with no window.
pub fn run_tools() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != "app-tools" {
        return None;
    }
    let args: Vec<String> = args.map(|arg| arg.to_string_lossy().into_owned()).collect();
    let answered = answer_tools(&args, std::io::stdin().lock(), std::io::stdout().lock());
    Some(match answered {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("the app could not be asked: {e}");
            ExitCode::FAILURE
        }
    })
}

/// `None` when the program was not started to show an app. Once the window is
/// open this never returns: closing it ends the process.
pub fn run_box() -> Option<ExitCode> {
    if std::env::args_os().nth(1)? != "app" {
        return None;
    }
    match open() {
        Ok(()) => Some(ExitCode::SUCCESS),
        Err(e) => {
            eprintln!("the app could not be opened: {e}");
            Some(ExitCode::FAILURE)
        }
    }
}

/// The box has only been made safe with Windows' web view. Elsewhere no app is
/// opened or built until its network can be shut there too.
pub(crate) fn supported() -> Result<(), &'static str> {
    if cfg!(windows) {
        Ok(())
    } else {
        Err("Apps work only on Windows for now.")
    }
}

fn open() -> Result<(), String> {
    supported()?;
    let args = arguments().ok_or("expected: app <id> [--data <folder>]")?;
    let dir = app_dir(&args.data, &args.id).ok_or("that is not an app id")?;
    let files = dir.join("files");
    if !files.join("index.html").is_file() {
        return Err("there is no app there".into());
    }
    let (database_file, storage, report, harness) = match args.mode {
        Mode::Open => (dir.join("data/app.db"), dir.join("webview"), None, false),
        Mode::Probe(to) => (
            dir.join("data/app.db"),
            dir.join("webview"),
            Some(to),
            false,
        ),
        Mode::Trial(to) => (
            to.with_extension("db"),
            to.with_extension("webview"),
            Some(to),
            true,
        ),
    };
    let hidden = report.is_some();
    let theme = Settings::load(&args.data).theme;

    let event_loop = EventLoopBuilder::<Signal>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title(title(&dir, &args.id))
        .with_inner_size(LogicalSize::new(1000.0, 700.0))
        .with_visible(!hidden)
        .with_theme(match theme {
            Theme::Light => Some(tao::window::Theme::Light),
            Theme::Dark => Some(tao::window::Theme::Dark),
            Theme::System => None,
        })
        .build(&event_loop)
        .map_err(|e| e.to_string())?;

    if !hidden {
        let window = event_loop.create_proxy();
        std::thread::spawn(move || {
            listen(std::io::stdin().lock(), |signal| {
                window.send_event(signal).is_ok()
            });
        });
    }
    let refused = Refused::default();
    let door = Door {
        files,
        database: database(database_file, refused.clone(), event_loop.create_proxy()),
        internet: internet(args.data.clone(), args.id.clone(), !harness),
        window: Mutex::new(event_loop.create_proxy()),
        reporting: hidden,
    };
    let (navigation, new_window, download, permission) = (
        refused.clone(),
        refused.clone(),
        refused.clone(),
        refused.clone(),
    );
    // Its own browser storage, shared with no other app and not with FlowAgent.
    let mut context = WebContext::new(Some(storage));
    let mut builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_asynchronous_custom_protocol(SCHEME.to_string(), move |_, request, responder| {
            door.open(request, responder)
        })
        .with_navigation_handler(move |url| {
            let allowed = may_navigate(&url);
            if !allowed {
                navigation.note(format!("navigation {url}"));
            }
            allowed
        })
        .with_new_window_req_handler(move |url, _| {
            new_window.note(format!("window {url}"));
            NewWindowResponse::Deny
        })
        .with_download_started_handler(move |url, _| {
            download.note(format!("download {url}"));
            false
        })
        .with_permission_handler(move |kind| {
            permission.note(format!("permission {kind:?}"));
            PermissionResponse::Deny
        })
        .with_devtools(false)
        .with_url(format!("{SCHEME}://localhost/"));
    if !switched_off("guard") {
        builder = builder.with_initialization_script_for_main_only(PAGE_GUARD, false);
    }
    if harness {
        builder = builder.with_initialization_script_for_main_only(TRIAL_HARNESS, true);
    }
    if !hidden {
        builder = builder.with_initialization_script_for_main_only(REFRESH, true);
    }
    // What shuts the network is set on Windows' web view; `supported` keeps the
    // box closed where there is nothing like it yet.
    #[cfg(windows)]
    {
        use wry::WebViewBuilderExtWindows;
        builder = builder
            .with_browser_accelerator_keys(false)
            .with_theme(match theme {
                Theme::Light => wry::Theme::Light,
                Theme::Dark => wry::Theme::Dark,
                Theme::System => wry::Theme::Auto,
            });
        if !switched_off("proxy") {
            builder = builder.with_additional_browser_args(flow_app::apps::BROWSER_ARGS);
        }
    }
    let webview = builder.build(&window).map_err(|e| e.to_string())?;

    let mut presses = Presses::new();
    let deadline = Instant::now() + TRIAL_LIMIT;
    let mut page: Option<Vec<u8>> = None;
    let mut leave_at = None;
    event_loop.run(move |event, _, control| {
        // Kept alive as long as the window is.
        let _keep = (&webview, &context);
        *control = match (&report, leave_at) {
            (None, _) => ControlFlow::Wait,
            (Some(_), at) => ControlFlow::WaitUntil(at.unwrap_or(deadline)),
        };
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control = ControlFlow::Exit,
            Event::UserEvent(Signal::Reported(body)) => {
                page = Some(body);
                let at = Instant::now() + SETTLE;
                leave_at = Some(at);
                *control = ControlFlow::WaitUntil(at);
            }
            Event::UserEvent(Signal::Save(body, responder)) => {
                let said = save(&window, &body, report.is_some());
                responder.respond(answer(200, JSON, said.to_string().into_bytes()));
            }
            Event::UserEvent(Signal::Front) => {
                window.set_minimized(false);
                // A test leaves the focus where it is: taking it presses a key.
                if !switched_off("focus") {
                    window.set_focus();
                }
            }
            Event::UserEvent(Signal::Close) => *control = ControlFlow::Exit,
            Event::UserEvent(Signal::Press(body, responder)) => {
                let out = report.is_none().then(std::io::stdout);
                presses.ask(&body, out, responder);
            }
            Event::UserEvent(Signal::Answer(ask, body)) => presses.answer(ask, body),
            Event::UserEvent(Signal::Changed) => {
                let _ = webview.evaluate_script("window.__flowChanged?.()");
            }
            _ => {}
        }
        if let Some(to) = &report {
            if Instant::now() >= leave_at.unwrap_or(deadline) {
                let written = write_report(to, page.as_deref(), &refused);
                *control = ControlFlow::ExitWithCode(if written { 0 } else { 1 });
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_does_as_it_is_told_and_goes_when_flowagent_does() {
        let mut closing = Vec::new();

        // The line ends after two orders: FlowAgent is no longer there.
        listen(
            "front\nhello\nanswer 2 {\"ok\":true}\n".as_bytes(),
            |signal| {
                closing.push(match signal {
                    Signal::Close => "close".to_string(),
                    Signal::Front => "front".to_string(),
                    Signal::Answer(ask, body) => format!("{ask} {body}"),
                    _ => "other".to_string(),
                });
                true
            },
        );

        assert_eq!(closing, ["front", "2 {\"ok\":true}", "close"]);
    }
}
