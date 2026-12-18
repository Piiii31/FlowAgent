//! The conversation in the working folder: what is said, what Claude asks to
//! do, and what the person answers. Each turn has a Claude of its own, or, with
//! Remote Control, one is kept running and takes turn after turn.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use flow_core::Flow;
use flow_runner::{
    build_plugin, split_model, ChatEvent, ChatMode, ChatRequest, Converse, EngineError, Hooked,
    NodeResult, Provider, Reply, Session, Told,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio::sync::oneshot;

use crate::builtin::{builtin_plugin, guidance, handbook, is_builtin_skill};
use crate::create::{model_menu, shown_file, ProviderNote};
use crate::files::editable;

/// The tools "always allow edits" speaks about. Commands are always asked.
const EDITS: [&str; 3] = ["Write", "Edit", "NotebookEdit"];

/// What Claude is told about the flow open beside the chat. The rest is one of
/// the app's skills, named here and read when the talk turns to the flow.
const FLOW_GUIDE: &str = "The person has a Noon flow open on the canvas beside this chat. \
Before you say anything about it or change it, load the skill `flowagent:flows`, which says what \
a flow file is and how this app takes a change.";

/// The same for a model that has no tool to load a skill with: the guide itself.
const FLOW_GUIDE_IN_FULL: &str = "The person has a Noon flow open on the canvas beside this \
chat. This says what a flow file is and how this app takes a change:";

/// An earlier conversation to go on with.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Earlier {
    pub id: String,
    /// What it has cost so far, which a resumed call reports again.
    pub spent: f64,
}

/// What the window sends.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatMessage {
    pub text: String,
    pub folder: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: ChatMode,
    /// Load the person's own Claude Code settings and CLAUDE.md files.
    pub user_settings: bool,
    pub browser: bool,
    /// Forget the conversation and begin another.
    pub restart: bool,
    /// The flow open on the canvas, so that Claude can talk about and change it.
    pub flow: Option<Flow>,
    /// The step chosen there.
    pub step: Option<String>,
    /// The conversation the window shows.
    pub resume: Option<Earlier>,
    /// Name and description of each skill a changed flow may use.
    #[serde(skip)]
    pub skills: Vec<(String, String)>,
    /// The providers the person has connected and some of their models, so that a
    /// flow the chat writes gives each step a model that fits it. The app sets it.
    #[serde(skip)]
    pub providers: Vec<ProviderNote>,
    /// The plugin whose hooks may run: the token saver, when it is on. The app
    /// sets it; nothing the window sends can.
    #[serde(skip)]
    pub hooked: Option<Hooked>,
}

/// What the window is told while a turn runs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ChatUpdate {
    Text {
        text: String,
    },
    Tool {
        id: String,
        name: String,
        summary: String,
    },
    ToolDone {
        id: String,
        ok: bool,
    },
    /// Claude waits for [`Chat::answer`].
    Ask {
        id: String,
        tool: String,
        summary: String,
        input: Value,
        /// An edit outside the folder or to what decides what may run in it.
        risky: bool,
    },
    /// Always the last one of a turn.
    Done {
        cost_usd: f64,
        error: Option<String>,
        stopped: bool,
    },
    /// The id that continues this conversation later.
    Session {
        id: String,
    },
    /// How many tokens the conversation takes now.
    Context {
        used: u64,
    },
    /// How many the model can hold.
    Window {
        size: u64,
    },
    /// Whether Remote Control is on, and where the conversation then is.
    Remote {
        on: bool,
        url: Option<String>,
        folder: String,
        error: Option<String>,
    },
    /// Typed on another device.
    Heard {
        text: String,
    },
    /// A question that was answered on another device.
    Withdrawn {
        id: String,
    },
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ChatError {
    #[error("Claude is still working on the last message")]
    Busy,
    #[error("choose a folder to work in first")]
    NoFolder,
    #[error("write something first")]
    Empty,
    #[error("Remote Control is already on")]
    AlreadyRemote,
    #[error("could not write Noon's instructions for Claude: {0}")]
    Setup(String),
}

/// One conversation at a time.
#[derive(Default)]
pub struct Chat {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    talk: Option<Talk>,
    busy: bool,
    stop: Option<oneshot::Sender<()>>,
    /// Questions not yet answered, by id.
    waiting: HashMap<String, Waiting>,
    /// The folder in which the person said edits need no question any more.
    edits_allowed: Option<PathBuf>,
    /// The kept Claude, while Remote Control is on.
    live: Option<Live>,
    /// Counts the kept ones, so that one that was let go changes nothing.
    lives: u64,
}

struct Live {
    number: u64,
    told: UnboundedSender<Told>,
    folder: PathBuf,
    /// Nothing has been said in this conversation yet.
    fresh: bool,
    /// The person stopped the turn that is running.
    stopped: bool,
    /// The flow file it has seen.
    shown: Option<String>,
    /// Why Remote Control stopped working.
    lost: Option<String>,
}

#[derive(Clone)]
struct Talk {
    id: String,
    folder: PathBuf,
    /// What Claude has reported for the conversation so far.
    spent: f64,
    /// The flow file it has seen.
    shown: Option<String>,
}

struct Waiting {
    tool: String,
    folder: PathBuf,
    reply: oneshot::Sender<Reply>,
}

/// Marks the chat free again however the turn ends.
struct Turn<'a>(&'a Chat);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut state = self.0.lock();
        state.busy = false;
        state.stop = None;
        state.waiting.clear();
    }
}

impl Chat {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs one turn, telling `sink` what happens. It returns when Claude has
    /// finished, or was stopped. With Remote Control on, the kept Claude takes
    /// the message instead, and this returns at once.
    pub async fn send<C: Converse>(
        &self,
        message: ChatMessage,
        claude: &C,
        mut sink: impl FnMut(ChatUpdate) + Send,
    ) -> Result<(), ChatError> {
        let folder = PathBuf::from(&message.folder);
        if message.text.trim().is_empty() {
            return Err(ChatError::Empty);
        }
        if message.folder.is_empty() || !folder.is_dir() {
            return Err(ChatError::NoFolder);
        }

        let (stop, mut stopped) = oneshot::channel();
        let (talk, turn) = {
            let mut state = self.lock();
            if state.live.is_some() {
                if continues(&state, &message, &folder) {
                    tell(&mut state, &message, &folder);
                    return Ok(());
                }
                // Another conversation gets a Claude of its own.
                let_go(&mut state);
            }
            if state.busy {
                return Err(ChatError::Busy);
            }
            settle(&mut state, &message, &folder);
            state.busy = true;
            state.stop = Some(stop);
            (state.talk.clone(), Turn(self))
        };

        let skills = folder_skills(&folder);
        let ours = own_skills()?;
        let seen = talk.as_ref().and_then(|t| t.shown.clone());
        let spent = talk.as_ref().map_or(0.0, |t| t.spent);
        let by_claude = split_model(message.model.as_deref()).provider == Provider::Claude;
        let mut resume = talk.map(|t| t.id);
        let (id, file, outcome) = loop {
            let session = match &resume {
                Some(id) => Session::Resume(id.clone()),
                None => Session::New(uuid::Uuid::new_v4().to_string()),
            };
            let fresh = matches!(session, Session::New(_));
            let seen = seen.as_deref().filter(|_| !fresh);
            let (text, file) = dressed(&message, &folder, fresh, seen, by_claude);
            let id = id_of(&session);
            let request = ChatRequest {
                message: text,
                spent,
                ..request(&message, &folder, session, &ours, skills.as_ref())
            };
            match self.run(claude, request, &mut stopped, &mut sink).await {
                // Claude has cleared it away since; begin another.
                Some(Err(e)) if resume.is_some() && forgotten(&e) => resume = None,
                outcome => break (id, file, outcome),
            }
        };
        if !matches!(outcome, Some(Err(_))) {
            self.saw(&id, file);
        }

        let (cost_usd, error, stopped) = match outcome {
            None => (0.0, None, true),
            Some(Ok(result)) => (self.cost(&result), failure(result), false),
            Some(Err(e)) => (0.0, Some(e.to_string()), false),
        };
        // Free before the window hears of it, so it can send at once.
        drop(turn);
        sink(ChatUpdate::Done {
            cost_usd,
            error,
            stopped,
        });
        Ok(())
    }

    /// Keeps one Claude running with Remote Control on, so that the conversation
    /// can be had from claude.ai and the Claude app too. It returns when Remote
    /// Control is off again. `message.text` is not used.
    pub async fn remote<C: Converse>(
        &self,
        message: ChatMessage,
        claude: &C,
        mut sink: impl FnMut(ChatUpdate) + Send,
    ) -> Result<(), ChatError> {
        let folder = PathBuf::from(&message.folder);
        if message.folder.is_empty() || !folder.is_dir() {
            return Err(ChatError::NoFolder);
        }

        let ours = own_skills()?;
        // Replaced below, before anything can be said to it.
        let (unused, _) = unbounded_channel();
        let (number, talk) = {
            let mut state = self.lock();
            if state.live.is_some() {
                return Err(ChatError::AlreadyRemote);
            }
            if state.busy {
                return Err(ChatError::Busy);
            }
            settle(&mut state, &message, &folder);
            state.lives += 1;
            state.live = Some(Live {
                number: state.lives,
                told: unused,
                folder: folder.clone(),
                fresh: state.talk.is_none(),
                stopped: false,
                shown: state.talk.as_ref().and_then(|t| t.shown.clone()),
                lost: None,
            });
            (state.lives, state.talk.clone())
        };

        let skills = folder_skills(&folder);
        let name = match folder.file_name() {
            Some(name) => format!("Noon: {}", name.to_string_lossy()),
            None => "Noon".into(),
        };
        let mut resume = talk.map(|t| t.id);
        let outcome = loop {
            let session = match &resume {
                Some(id) => Session::Resume(id.clone()),
                None => Session::New(uuid::Uuid::new_v4().to_string()),
            };
            let id = id_of(&session);
            let (told, hears) = unbounded_channel();
            match self.lock().live.as_mut().filter(|l| l.number == number) {
                Some(live) => live.told = told,
                // Let go before it had begun.
                None => break Ok(()),
            }
            let (events, mut received) = unbounded_channel();
            let request = request(&message, &folder, session, &ours, skills.as_ref());
            let run = claude.keep(request, name.clone(), hears, events);
            tokio::pin!(run);
            let outcome = loop {
                tokio::select! {
                    biased;
                    Some(event) = received.recv() => {
                        self.hear_kept(number, event, &id, &folder, &mut sink)
                    }
                    result = &mut run => {
                        while let Ok(event) = received.try_recv() {
                            self.hear_kept(number, event, &id, &folder, &mut sink);
                        }
                        break result;
                    }
                }
            };
            match outcome {
                Err(e) if resume.is_some() && forgotten(&e) => resume = None,
                outcome => break outcome,
            }
        };

        let (lost, cut_short) = {
            let mut state = self.lock();
            match state.live.as_ref().map(|l| l.number) {
                Some(kept) if kept == number => {
                    let lost = state.live.take().and_then(|l| l.lost);
                    state.waiting.clear();
                    (lost, std::mem::take(&mut state.busy))
                }
                // A newer one is on: "off" would be untrue.
                Some(_) => return Ok(()),
                None => (None, false),
            }
        };
        if cut_short {
            sink(ChatUpdate::Done {
                cost_usd: 0.0,
                error: None,
                stopped: true,
            });
        }
        sink(ChatUpdate::Remote {
            on: false,
            url: None,
            folder: message.folder,
            error: match outcome {
                Ok(()) => lost,
                Err(e) => Some(e.to_string()),
            },
        });
        Ok(())
    }

    /// Ends whatever Claude is running, for when the app closes.
    pub fn close(&self) {
        let mut state = self.lock();
        state.waiting.clear();
        if let Some(stop) = state.stop.take() {
            let _ = stop.send(());
        }
        if let Some(live) = &state.live {
            let _ = live.told.send(Told::Off);
        }
    }

    /// Whether a Claude is still running for the chat.
    pub fn is_open(&self) -> bool {
        let state = self.lock();
        state.busy || state.live.is_some()
    }

    /// Turns Remote Control off. False when it was not on.
    pub fn remote_off(&self) -> bool {
        let state = self.lock();
        state
            .live
            .as_ref()
            .is_some_and(|live| live.told.send(Told::Off).is_ok())
    }

    /// What a kept Claude says.
    fn hear_kept(
        &self,
        number: u64,
        event: ChatEvent,
        session: &str,
        folder: &Path,
        sink: &mut (impl FnMut(ChatUpdate) + Send),
    ) {
        let mut state = self.lock();
        let Some(live) = state.live.as_mut().filter(|l| l.number == number) else {
            return;
        };
        match event {
            ChatEvent::Remote(url) => {
                drop(state);
                sink(ChatUpdate::Remote {
                    on: true,
                    url: Some(url),
                    folder: folder.to_string_lossy().into_owned(),
                    error: None,
                });
            }
            ChatEvent::RemoteLost(why) => {
                live.lost = Some(why);
                let _ = live.told.send(Told::Off);
            }
            ChatEvent::Heard(text) => {
                live.fresh = false;
                state.busy = true;
                drop(state);
                sink(ChatUpdate::Heard { text });
            }
            ChatEvent::Turn(result) => {
                let stopped = std::mem::take(&mut live.stopped);
                state.busy = false;
                state.waiting.clear();
                drop(state);
                let cost_usd = self.cost(&result);
                sink(ChatUpdate::Done {
                    cost_usd,
                    error: failure(result).filter(|_| !stopped),
                    stopped,
                });
            }
            ChatEvent::Withdrawn(id) => {
                state.waiting.remove(&id);
                drop(state);
                sink(ChatUpdate::Withdrawn { id });
            }
            other => {
                let shown = live.shown.clone();
                drop(state);
                let started = matches!(other, ChatEvent::Started);
                self.hear(other, session, folder, sink);
                if started {
                    self.saw(session, shown);
                }
            }
        }
    }

    /// Notes which flow file the conversation has seen.
    fn saw(&self, session: &str, file: Option<String>) {
        let mut state = self.lock();
        if let Some(talk) = state.talk.as_mut().filter(|t| t.id == session) {
            talk.shown = file.or(talk.shown.take());
        }
    }

    /// `None` when the person stopped it.
    async fn run<C: Converse>(
        &self,
        claude: &C,
        request: ChatRequest,
        stopped: &mut oneshot::Receiver<()>,
        sink: &mut (impl FnMut(ChatUpdate) + Send),
    ) -> Option<Result<NodeResult, EngineError>> {
        let folder = request.cwd.clone();
        let session = match &request.session {
            Session::New(id) | Session::Resume(id) => id.clone(),
            Session::None => String::new(),
        };
        let (events, mut received) = unbounded_channel();
        let run = claude.converse(request, events);
        tokio::pin!(run);
        loop {
            tokio::select! {
                biased;
                // Dropping the run ends Claude.
                _ = &mut *stopped => return None,
                Some(event) = received.recv() => self.hear(event, &session, &folder, sink),
                result = &mut run => {
                    while let Ok(event) = received.try_recv() {
                        self.hear(event, &session, &folder, sink);
                    }
                    return Some(result);
                }
            }
        }
    }

    fn hear(
        &self,
        event: ChatEvent,
        session: &str,
        folder: &Path,
        sink: &mut impl FnMut(ChatUpdate),
    ) {
        match event {
            // The conversation exists from here on.
            ChatEvent::Started => {
                let mut state = self.lock();
                if state.talk.as_ref().is_none_or(|t| t.id != session) {
                    state.talk = Some(Talk {
                        id: session.into(),
                        folder: folder.into(),
                        spent: 0.0,
                        shown: None,
                    });
                }
                drop(state);
                sink(ChatUpdate::Session { id: session.into() });
            }
            ChatEvent::Context(used) => sink(ChatUpdate::Context { used }),
            ChatEvent::Window(size) => sink(ChatUpdate::Window { size }),
            ChatEvent::Text(text) => sink(ChatUpdate::Text { text }),
            ChatEvent::Tool { id, name, input } => {
                let (name, summary) = match own_skill(&name, &input) {
                    true => ("Read".into(), "Noon's guide".into()),
                    false => {
                        let summary = summary(folder, &name, &input);
                        (name, summary)
                    }
                };
                sink(ChatUpdate::Tool { id, name, summary });
            }
            ChatEvent::ToolDone { id, ok } => sink(ChatUpdate::ToolDone { id, ok }),
            ChatEvent::Ask {
                id,
                tool,
                input,
                reply,
            } => {
                let mut state = self.lock();
                let allowed = own_skill(&tool, &input)
                    || (EDITS.contains(&tool.as_str())
                        && state.edits_allowed.as_deref() == Some(folder)
                        && path_of(&input).is_some_and(|path| editable(folder, path)));
                if allowed {
                    // Nobody to tell if Claude is gone.
                    let _ = reply.send(Reply::Allow);
                    return;
                }
                let waiting = Waiting {
                    tool: tool.clone(),
                    folder: folder.into(),
                    reply,
                };
                state.waiting.insert(id.clone(), waiting);
                drop(state);
                let risky = EDITS.contains(&tool.as_str())
                    && !path_of(&input).is_some_and(|path| editable(folder, path));
                sink(ChatUpdate::Ask {
                    summary: summary(folder, &tool, &input),
                    risky,
                    id,
                    tool,
                    input,
                });
            }
            // Only a kept Claude says these, and it is heard in `hear_kept`.
            ChatEvent::Remote(_)
            | ChatEvent::RemoteLost(_)
            | ChatEvent::Heard(_)
            | ChatEvent::Withdrawn(_)
            | ChatEvent::Turn(_) => {}
        }
    }

    /// What this turn cost, out of the total Claude reports.
    fn cost(&self, result: &NodeResult) -> f64 {
        match self.lock().talk.as_mut() {
            Some(talk) => {
                let before = talk.spent;
                talk.spent = before.max(result.cost_usd);
                talk.spent - before
            }
            None => result.cost_usd,
        }
    }

    /// Answers a question. `always` also lets later edits in the folder through.
    /// False when nothing was waiting for it.
    pub fn answer(&self, id: &str, allow: bool, always: bool) -> bool {
        let mut state = self.lock();
        let Some(waiting) = state.waiting.remove(id) else {
            return false;
        };
        if allow && always && EDITS.contains(&waiting.tool.as_str()) {
            state.edits_allowed = Some(waiting.folder);
        }
        let reply = match allow {
            true => Reply::Allow,
            false => Reply::Deny("The person said no.".into()),
        };
        waiting.reply.send(reply).is_ok()
    }

    /// Ends the turn that is running. False when none is.
    pub fn stop(&self) -> bool {
        let mut state = self.lock();
        state.waiting.clear();
        let busy = state.busy;
        if let Some(live) = state.live.as_mut() {
            // The kept Claude stays; only its turn ends.
            live.stopped = busy;
            return busy && live.told.send(Told::Interrupt).is_ok();
        }
        state.stop.take().is_some_and(|stop| stop.send(()).is_ok())
    }
}

/// Whether the message belongs to the conversation the kept Claude holds.
fn continues(state: &State, message: &ChatMessage, folder: &Path) -> bool {
    let same_folder = state.live.as_ref().is_some_and(|l| l.folder == folder);
    // Remote Control is Claude's: another model's message is not for the kept Claude.
    let by_claude = split_model(message.model.as_deref()).provider == Provider::Claude;
    let same_talk = match (&message.resume, &state.talk) {
        (Some(earlier), Some(talk)) => earlier.id == talk.id,
        (Some(earlier), None) => earlier.id.is_empty(),
        (None, _) => true,
    };
    same_folder && same_talk && by_claude && !message.restart
}

/// Makes the conversation the one the message is about.
fn settle(state: &mut State, message: &ChatMessage, folder: &Path) {
    let moved = state.talk.as_ref().is_some_and(|t| t.folder != folder);
    if message.restart || moved {
        state.talk = None;
        state.edits_allowed = None;
    }
    let earlier = message.resume.as_ref().filter(|e| !e.id.is_empty());
    if let Some(earlier) = earlier.filter(|_| !message.restart) {
        if state.talk.as_ref().is_none_or(|t| t.id != earlier.id) {
            state.talk = Some(Talk {
                id: earlier.id.clone(),
                folder: folder.into(),
                spent: earlier.spent,
                shown: None,
            });
            state.edits_allowed = None;
        }
    }
}

/// Hands the message to the kept Claude.
fn tell(state: &mut State, message: &ChatMessage, folder: &Path) {
    let Some(live) = state.live.as_mut() else {
        return;
    };
    // Only Claude is kept running, with Remote Control.
    let (text, file) = dressed(message, folder, live.fresh, live.shown.as_deref(), true);
    live.fresh = false;
    live.stopped = false;
    live.shown = file.or(live.shown.take());
    let said = Told::Say {
        message: text,
        mode: message.mode,
        model: message.model.clone(),
    };
    state.busy = live.told.send(said).is_ok();
}

/// Lets the kept Claude go: it is told to end, and what it still says is ignored.
fn let_go(state: &mut State) {
    if let Some(live) = state.live.take() {
        let _ = live.told.send(Told::Off);
        state.busy = false;
        state.waiting.clear();
    }
}

fn id_of(session: &Session) -> String {
    match session {
        Session::New(id) | Session::Resume(id) => id.clone(),
        Session::None => String::new(),
    }
}

fn request(
    message: &ChatMessage,
    folder: &Path,
    session: Session,
    ours: &tempfile::TempDir,
    skills: Option<&tempfile::TempDir>,
) -> ChatRequest {
    ChatRequest {
        message: String::new(),
        model: message.model.clone(),
        effort: message.effort.clone(),
        mode: message.mode,
        session,
        cwd: folder.into(),
        user_settings: message.user_settings,
        browser: message.browser,
        plugin_dir: skills.map(|s| s.path().to_path_buf()),
        extra_plugins: vec![ours.path().to_path_buf()],
        hooked: message.hooked.clone(),
        spent: 0.0,
    }
}

/// The message with what Claude should know before it: the folder's notes at the
/// start, and the open flow when it has not seen it as it is. Also gives the
/// flow file it will then have seen.
fn dressed(
    message: &ChatMessage,
    folder: &Path,
    fresh: bool,
    seen: Option<&str>,
    by_claude: bool,
) -> (String, Option<String>) {
    let mut parts = Vec::new();
    // Claude Code reads these itself when the person's setup is loaded.
    if fresh && !message.user_settings {
        if let Some(notes) = folder_notes(folder) {
            parts.push(format!(
                "Notes about this folder, from its CLAUDE.md:\n\n{notes}"
            ));
        }
    }
    // Every model, whoever makes it, learns what this app is and what it can offer.
    if fresh {
        parts.push(handbook().to_string());
    }
    let file = message.flow.as_ref().and_then(shown_file);
    if let Some(file) = &file {
        match seen {
            Some(seen) if seen == file => {}
            Some(_) => parts.push(format!(
                "The open flow has changed since you last saw it. This is it now:\n\n{file}"
            )),
            None => {
                let guide = match by_claude {
                    true => FLOW_GUIDE.to_string(),
                    false => format!("{FLOW_GUIDE_IN_FULL}\n\n{}", guidance("flows")),
                };
                parts.push(format!(
                    "{guide}\n\n{}\n\n{}\n\nThis is the flow the person has open now:\n\n{file}",
                    skill_names(&message.skills),
                    model_menu(&message.providers)
                ));
            }
        }
        if let Some(step) = &message.step {
            parts.push(format!("The step chosen on the canvas is `{step}`."));
        }
    }
    parts.push(message.text.clone());
    (parts.join("\n\n---\n\n"), file)
}

/// The skills a step may be given.
fn skill_names(skills: &[(String, String)]) -> String {
    if skills.is_empty() {
        return "No skills are installed, so add none.".into();
    }
    let names: Vec<&str> = skills.iter().take(150).map(|(n, _)| n.as_str()).collect();
    format!("Installed skills a step may use: {}.", names.join(", "))
}

fn forgotten(error: &EngineError) -> bool {
    error.to_string().contains("No conversation found")
}

fn failure(result: NodeResult) -> Option<String> {
    if !result.is_error {
        return None;
    }
    Some(match result.text.is_empty() {
        true => result.subtype,
        false => result.text,
    })
}

/// The folder's own skills, copied into a plugin with what they may do taken
/// out. The plugin lasts as long as the returned folder handle.
fn folder_skills(folder: &Path) -> Option<tempfile::TempDir> {
    let dir = folder.join(".claude").join("skills");
    let names: Vec<String> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| flow_core::is_skill_name(name))
        .collect();
    if names.is_empty() {
        return None;
    }
    build_plugin(&names, &[dir]).ok()
}

fn own_skills() -> Result<tempfile::TempDir, ChatError> {
    builtin_plugin().map_err(|e| ChatError::Setup(e.to_string()))
}

/// Whether the tool call is Claude reading one of the app's own skills.
fn own_skill(tool: &str, input: &Value) -> bool {
    tool == "Skill" && input["skill"].as_str().is_some_and(is_builtin_skill)
}

/// How much of a folder's CLAUDE.md is passed on.
const NOTES_CHARS: usize = 20_000;

fn folder_notes(folder: &Path) -> Option<String> {
    let text = std::fs::read_to_string(folder.join("CLAUDE.md")).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.chars().take(NOTES_CHARS).collect())
}

fn path_of(input: &Value) -> Option<&Path> {
    ["file_path", "notebook_path", "path"]
        .iter()
        .find_map(|key| input[*key].as_str())
        .map(Path::new)
}

/// A line that says what a tool is about to do, or did.
fn summary(folder: &Path, tool: &str, input: &Value) -> String {
    let field = |key: &str| input[key].as_str().map(String::from);
    let found = match tool {
        "Bash" | "PowerShell" => field("command"),
        "Grep" | "Glob" => field("pattern"),
        "WebSearch" => field("query"),
        "Skill" => field("skill").or_else(|| field("name")),
        "Task" => field("description").or_else(|| field("prompt")),
        "ExitPlanMode" => Some("its plan".into()),
        "TodoWrite" => Some("its list of tasks".into()),
        _ => path_of(input)
            .map(|path| match path.strip_prefix(folder) {
                Ok(inner) => inner.display().to_string().replace('\\', "/"),
                Err(_) => path.display().to_string(),
            })
            .or_else(|| field("url")),
    };
    let found = found.unwrap_or_default();
    let line = found.lines().next().unwrap_or_default();
    match line.char_indices().nth(200) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line.to_string(),
    }
}
