//! Buttons in an app that run one of your flows. The app lists them in
//! `app.json` and may only ask: which flow a button runs is picked on this
//! computer, what a press would do is shown, and it waits for a yes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use flow_core::{Flow, InputKind};
use flow_runner::{describe, Description, Engine, Hooked, RunEvent};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::allowed::{allow_apps, flow_apps, reaches, FlowApp};
use super::app_dir;
use super::store::Apps;
use crate::document::read_flow;
use crate::history::RunStatus;
use crate::runs::{Runs, Sink, StartRun, Update};

/// Beside the app, not among its files: it is this computer's own answer.
const CHOSEN: &str = "button-flows.json";
const MOST_BUTTONS: usize = 5;
const LONGEST_LABEL: usize = 40;
const LONGEST_ABOUT: usize = 200;
const LONGEST_TEXT: usize = 20_000;
/// What a press may spend when the flow has no limit of its own.
const BUDGET_USD: f64 = 1.0;

/// A button of one app, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    /// The words on it, which the app also calls it by.
    pub name: String,
    pub about: String,
    /// The flow file picked for it on this computer.
    pub flow: Option<String>,
    pub flow_name: Option<String>,
}

#[derive(Deserialize)]
struct Listed {
    name: String,
    #[serde(default)]
    about: String,
}

/// The names and words of the buttons `app.json` lists, or `None` when that is
/// not a list an app may have.
pub(super) fn buttons_in(said: &Value) -> Option<Vec<(String, String)>> {
    let listed: Vec<Listed> = Vec::deserialize(said).ok()?;
    let mut names = HashSet::new();
    let fine = listed.len() <= MOST_BUTTONS
        && listed.iter().all(|button| {
            let name = &button.name;
            !name.is_empty()
                && name.trim() == name
                && name.chars().count() <= LONGEST_LABEL
                && !name.chars().any(char::is_control)
                && button.about.chars().count() <= LONGEST_ABOUT
                && names.insert(name.to_lowercase())
        });
    fine.then(|| listed.into_iter().map(|b| (b.name, b.about)).collect())
}

fn chosen(dir: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(dir.join(CHOSEN))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The app's buttons with the flow picked for each.
pub(super) fn listed(dir: &Path, said: &Value) -> Vec<Button> {
    let mut picks = chosen(dir);
    buttons_in(said)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, about)| {
            let flow = picks.remove(&name);
            let flow_name = flow.as_ref().map(|file| {
                read_flow(Path::new(file)).map_or_else(
                    |_| "a file that cannot be read".to_string(),
                    |flow| flow.meta.name,
                )
            });
            Button {
                name,
                about,
                flow,
                flow_name,
            }
        })
        .collect()
}

/// Code that came from someone else may use its buttons for something else.
pub(super) fn forget_buttons(dir: &Path) {
    let _ = fs::remove_file(dir.join(CHOSEN));
}

/// The app's folder and name, when it has a button of this name.
fn the_app(data: &Path, id: &str, button: &str) -> Result<(PathBuf, String), String> {
    let gone = "That is not one of your apps.";
    let app = Apps::new(data).find(id).ok_or(gone)?;
    if !app.buttons.iter().any(|b| b.name == button) {
        return Err(format!(
            "The app has no button called “{button}” in its app.json."
        ));
    }
    Ok((app_dir(data, id).ok_or(gone)?, app.name))
}

fn short_enough(text: &str) -> Result<(), String> {
    if text.chars().count() > LONGEST_TEXT {
        return Err("The app sent text that is too long for a button.".into());
    }
    Ok(())
}

fn read(file: &Path) -> Result<Flow, String> {
    read_flow(file).map_err(|e| format!("The flow cannot be read: {e}"))
}

/// Where the app's words go in this flow, if a button can run it at all.
fn fits(flow: &Flow, described: &Description) -> Result<Option<String>, String> {
    if !described.checkpoints.is_empty() {
        return Err(
            "This flow stops part way to ask you something, which a button cannot do yet.".into(),
        );
    }
    let inputs = &flow.meta.inputs;
    let empty: Vec<&String> = inputs
        .iter()
        .filter(|(_, spec)| spec.default.is_none())
        .map(|(name, _)| name)
        .collect();
    let target =
        match (empty.as_slice(), inputs.len()) {
            ([one], _) => Some(*one),
            ([], 1) => inputs.keys().next(),
            ([], _) => None,
            _ => return Err(
                "This flow has several things to fill in, and a button fills only one. Give the \
                 others a starting value in the flow's settings."
                    .into(),
            ),
        };
    match target {
        Some(name) if inputs[name].kind != InputKind::Text => Err(
            "This flow asks there for a web address or a file, and an app may only give it plain \
             words."
                .into(),
        ),
        target => Ok(target.cloned()),
    }
}

/// Picks the flow a button runs on this computer, or with `None` picks none.
pub fn choose_flow(data: &Path, id: &str, button: &str, flow: Option<&Path>) -> Result<(), String> {
    let (dir, _) = the_app(data, id, button)?;
    let mut picks = chosen(&dir);
    match flow {
        None => {
            picks.remove(button);
        }
        Some(file) => {
            let flow = read(file)?;
            fits(&flow, &describe(&flow, data))?;
            let file = file.to_str().ok_or("That file name cannot be kept.")?;
            picks.insert(button.to_string(), file.to_string());
        }
    }
    serde_json::to_vec(&picks)
        .map_err(std::io::Error::from)
        .and_then(|said| fs::write(dir.join(CHOSEN), said))
        .map_err(|e| format!("Your choice could not be saved: {e}"))
}

/// What a press would do, shown before the yes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Press {
    pub app_name: String,
    pub flow_name: String,
    /// The most it may spend.
    pub budget_usd: f64,
    /// The flow had no limit of its own, so this is the one a button gives.
    pub given_limit: bool,
    /// The app's words, when the flow has somewhere to put them.
    pub sends: Option<String>,
    /// Where the flow reaches.
    pub reaches: Vec<String>,
    /// The tools its steps may use.
    pub permissions: Vec<String>,
    /// Steps where Claude picks its own tools, and steps in your browser. They
    /// need a yes of their own, as when the flow is run by hand.
    pub auto: Vec<String>,
    pub browser: Vec<String>,
    /// The apps whose data it uses.
    pub apps: Vec<FlowApp>,
}

/// A press that waits for its answer: what was shown, and exactly that to run.
pub struct Prepared {
    pub press: Press,
    flow: Flow,
    source: String,
    inputs: BTreeMap<String, String>,
}

/// The presses that wait for a yes or an answer, from windows that are still
/// open, by app and number.
#[derive(Default)]
pub struct Pending(HashMap<(String, u64), Option<Prepared>>);

impl Pending {
    /// A window asked something.
    pub fn asked(&mut self, app: &str, ask: u64) {
        self.0.insert((app.to_string(), ask), None);
    }

    /// Keeps what was made ready for it. False when its window has gone.
    pub fn ready(&mut self, app: &str, ask: u64, prepared: Prepared) -> bool {
        let Some(kept) = self.0.get_mut(&(app.to_string(), ask)) else {
            return false;
        };
        *kept = Some(prepared);
        true
    }

    /// Takes what to run. The press still waits for its answer.
    pub fn take(&mut self, app: &str, ask: u64) -> Option<Prepared> {
        self.0.get_mut(&(app.to_string(), ask))?.take()
    }

    /// The press is over, answered or its window gone. True when it still waited.
    pub fn forget(&mut self, app: &str, ask: u64) -> bool {
        self.0.remove(&(app.to_string(), ask)).is_some()
    }
}

/// Looks at what a press of `button` with `text` would do. Nothing runs.
pub fn prepare_press(data: &Path, id: &str, button: &str, text: &str) -> Result<Prepared, String> {
    short_enough(text)?;
    let (dir, app_name) = the_app(data, id, button)?;
    let Some(source) = chosen(&dir).remove(button) else {
        return Err(format!(
            "No flow is picked for “{button}” yet. Pick one under Apps."
        ));
    };
    let mut flow = read(Path::new(&source))?;
    let described = describe(&flow, data);
    let target = fits(&flow, &described)?;
    let given_limit = flow.meta.budget_usd.is_none();
    let budget_usd = *flow.meta.budget_usd.get_or_insert(BUDGET_USD);
    // With nothing to say, the flow keeps its own starting value.
    let inputs: BTreeMap<String, String> = target
        .filter(|_| !text.is_empty())
        .map(|name| (name, text.to_string()))
        .into_iter()
        .collect();
    let press = Press {
        app_name,
        flow_name: flow.meta.name.clone(),
        budget_usd,
        given_limit,
        sends: inputs.values().next().cloned(),
        reaches: reaches(&flow, &described, false),
        permissions: described.permissions,
        auto: described.auto,
        browser: described.browser,
        apps: flow_apps(data, &flow, false),
    };
    Ok(Prepared {
        press,
        flow,
        source,
        inputs,
    })
}

/// Where a press runs, and with what.
pub struct PressSetup {
    pub folder: PathBuf,
    /// The token saver's hooks, when it is on.
    pub hooked: Option<Hooked>,
    /// The program that answers for your apps: the FlowAgent app.
    pub app_program: Option<PathBuf>,
}

type Done = Box<dyn FnOnce(Result<String, String>) + Send>;

/// What a run has said so far.
struct Heard {
    said: BTreeMap<String, String>,
    trouble: Option<String>,
    done: Option<Done>,
}

/// The person said yes. Runs what was shown and gives `done` what goes back to
/// the app: what the last steps answered. Gives the run's id, to stop it by.
pub fn run_press<E: Engine>(
    runs: &Runs,
    prepared: Prepared,
    engine: Arc<E>,
    data: &Path,
    setup: PressSetup,
    done: impl FnOnce(Result<String, String>) + Send + 'static,
) -> Result<String, String> {
    // The yes to this press covers the apps the question named.
    let used: Vec<String> = prepared.press.apps.iter().map(|a| a.app.clone()).collect();
    if !used.is_empty() {
        allow_apps(data, &prepared.flow, &used)?;
    }
    let graph = &prepared.flow.graph;
    let going_on: HashSet<&str> = graph.edges.iter().map(|e| e.from.as_str()).collect();
    let last: Vec<String> = graph
        .nodes
        .iter()
        .filter(|node| !going_on.contains(node.id.as_str()))
        .map(|node| node.id.clone())
        .collect();
    let heard = Mutex::new(Heard {
        said: BTreeMap::new(),
        trouble: None,
        done: Some(Box::new(done)),
    });
    let asked = runs.clone();
    let sink: Sink = Arc::new(move |update| {
        let mut heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
        match update {
            Update::Event {
                event: RunEvent::Finished { node, output, .. },
                ..
            } => {
                heard.said.insert(node, output);
            }
            Update::Event {
                event: RunEvent::Failed { error, .. },
                ..
            } => {
                heard.trouble.get_or_insert(error);
            }
            Update::Event { .. } => {}
            // Nobody is there to be asked.
            Update::Checkpoint { run, node, .. } => {
                asked.answer(&run, &node, None);
            }
            Update::Done { status, error, .. } => {
                let Some(done) = heard.done.take() else {
                    return;
                };
                done(match status {
                    RunStatus::Succeeded => Ok(last
                        .iter()
                        .filter_map(|node| heard.said.get(node))
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n\n")),
                    RunStatus::Cancelled => Err("You stopped the flow.".into()),
                    _ => {
                        let why = error.or_else(|| heard.trouble.take());
                        let why = why.unwrap_or_else(|| "a step failed".into());
                        Err(format!("The flow did not finish: {why}"))
                    }
                });
            }
        }
    });
    runs.start(
        StartRun {
            flow: prepared.flow,
            workdir: setup.folder,
            inputs: prepared.inputs,
            auto_approve: false,
            user_settings: false,
            source: Some(prepared.source),
            hooked: setup.hooked,
            resume: None,
            app_program: setup.app_program,
        },
        engine,
        data,
        sink,
    )
}

/// What the box writes to FlowAgent when the page presses a button.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonAsk {
    /// Which press of this window it is.
    pub ask: u64,
    pub button: String,
    pub text: String,
}

/// What FlowAgent tells the window back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Ran(String),
    /// The person said no.
    Declined,
    Failed(String),
}

/// What the page sent to the box, taken only if it is a press of a fair size.
pub fn page_ask(ask: u64, body: &[u8]) -> Result<ButtonAsk, String> {
    #[derive(Deserialize)]
    struct Asked {
        button: String,
        #[serde(default)]
        text: String,
    }
    let asked: Asked =
        serde_json::from_slice(body).map_err(|_| "that is not a press of a button")?;
    if asked.button.chars().count() > LONGEST_LABEL {
        return Err("The app has no button of that name.".into());
    }
    short_enough(&asked.text)?;
    Ok(ButtonAsk {
        ask,
        button: asked.button,
        text: asked.text,
    })
}

/// One line, for the box's output.
pub fn ask_line(ask: &ButtonAsk) -> String {
    format!("ask {}", json!(ask))
}

pub fn parse_ask(line: &str) -> Option<ButtonAsk> {
    serde_json::from_str(line.strip_prefix("ask ")?).ok()
}

/// One line, for the box's input.
pub fn reply_line(ask: u64, reply: &Reply) -> String {
    let body = match reply {
        Reply::Ran(text) => json!({"ok": true, "ran": true, "text": text}),
        Reply::Declined => json!({"ok": true, "ran": false}),
        Reply::Failed(why) => json!({"ok": false, "error": why}),
    };
    format!("answer {ask} {body}")
}

/// The press it answers, and what the page is told.
pub fn read_reply(line: &str) -> Option<(u64, String)> {
    let (ask, body) = line.strip_prefix("answer ")?.split_once(' ')?;
    Some((ask.parse().ok()?, body.to_string()))
}
