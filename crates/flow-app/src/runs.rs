//! The runs started from the app: they report as they go, wait at checkpoints
//! for an answer, and can be stopped.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use flow_core::{to_markdown, Flow};
use flow_runner::{
    preflight, unix_now, wait_for, Approver, Checkpoint, Engine, Hooked, LimitChoice, LimitGate,
    Paused, RunEvent, RunOptions, Spend,
};
use serde::Serialize;
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

use crate::conductor_http::bridged;
use crate::connectors::Keychain;
use crate::history::{History, NewRun, RunStatus, Trigger};
use crate::library::Library;
use crate::roles::fill_roles;
use crate::run::{run_recorded, CALL_TIMEOUT};
use crate::settings::Settings;
use crate::tools::with_tools;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Update {
    Event {
        run: String,
        event: RunEvent,
    },
    /// The run waits until `answer` is called.
    Checkpoint {
        run: String,
        node: String,
        message: String,
        input: String,
        /// `input` is Claude's plan for this step.
        plan: bool,
    },
    /// A step ran into a limit. The run waits until `choose` is called, and keeps
    /// everything it has done meanwhile.
    Paused {
        run: String,
        node: String,
        /// Unix seconds, when anything said when it lifts.
        resets_at: Option<u64>,
        reason: String,
        /// Set when a spending limit stopped the step, not an account's.
        spend: Option<Spend>,
        /// The model that ran out.
        model: Option<String>,
    },
    /// A paused step is waiting for the limit to lift. It can still be told to go on.
    Waiting {
        run: String,
        node: String,
        /// Unix seconds.
        until: u64,
    },
    /// The last update of a run.
    Done {
        run: String,
        status: RunStatus,
        cost_usd: Option<f64>,
        error: Option<String>,
    },
}

pub type Sink = Arc<dyn Fn(Update) + Send + Sync>;

pub struct StartRun {
    pub flow: Flow,
    pub workdir: PathBuf,
    pub inputs: BTreeMap<String, String>,
    pub auto_approve: bool,
    pub user_settings: bool,
    /// The file the flow was opened from or saved to.
    pub source: Option<String>,
    /// The token saver's hooks, when it is on.
    pub hooked: Option<Hooked>,
    /// An earlier run whose finished steps are kept where they have not changed.
    pub resume: Option<String>,
}

struct Active {
    sink: Sink,
    abort: Option<AbortHandle>,
    /// Checkpoint node id to whoever waits for its answer.
    waiting: HashMap<String, oneshot::Sender<Option<String>>>,
    /// Step id to whoever waits to hear what to do about its limit.
    limits: HashMap<String, oneshot::Sender<LimitChoice>>,
}

#[derive(Default, Clone)]
pub struct Runs {
    active: Arc<Mutex<HashMap<String, Active>>>,
}

impl Runs {
    /// Checks the flow, then runs it in the background. Must be called from
    /// inside a tokio runtime. Returns the run's id.
    pub fn start<E: Engine>(
        &self,
        run: StartRun,
        engine: Arc<E>,
        data: &Path,
        sink: Sink,
    ) -> Result<String, String> {
        if !run.workdir.is_dir() {
            return Err(format!("{} is not a folder", run.workdir.display()));
        }
        let (ready, conversations) = match &run.resume {
            Some(id) => {
                let earlier = History::new(data)
                    .load(id)
                    .map_err(|_| "the earlier run to go on from could not be read".to_string())?;
                (earlier.ready(), earlier.sessions())
            }
            None => Default::default(),
        };
        let options = RunOptions {
            ready,
            resume: conversations,
            // So that a step cut off by a limit can go on where it was.
            keep_sessions: true,
            on_limit: None,
            inputs: run.inputs,
            workdir: run.workdir,
            user_settings: run.user_settings,
            timeout: Some(CALL_TIMEOUT),
            // Stands in until the run has an id to ask under.
            approve: Some(Approver::auto()),
            connectors: Default::default(),
            hooked: run.hooked,
            tools: None,
            serve: Some(bridged()),
        };
        // Calls with no steps yet are filled in: from the file's own flows, or the saved ones.
        let mut flow = run.flow;
        Library::new(data).expand(&mut flow)?;
        // Kept before the roles are filled, so that what is kept runs on any computer.
        let text = to_markdown(&flow).ok();
        fill_roles(&mut flow, &Settings::load(data));
        // The tools the flow carries, and the values the person saved for them.
        let mut options = with_tools(&Keychain, data, &flow, options);
        let inputs = preflight(&flow, &options).map_err(|e| e.to_string())?;

        let recorder = History::new(data)
            .start(NewRun {
                flow: flow.meta.name.clone(),
                workdir: options.workdir.clone(),
                inputs,
                trigger: Trigger::Manual,
                source: run.source,
                text,
                user_settings: options.user_settings,
            })
            .ok();
        let id = match &recorder {
            Some(recorder) => recorder.id().to_string(),
            None => uuid::Uuid::new_v4().simple().to_string(),
        };
        if !run.auto_approve {
            options.approve = Some(self.ask_through(id.clone()));
        }
        options.on_limit = Some(self.limit_through(id.clone()));
        self.lock().insert(
            id.clone(),
            Active {
                sink: sink.clone(),
                abort: None,
                waiting: HashMap::new(),
                limits: HashMap::new(),
            },
        );

        let runs = self.clone();
        let task_id = id.clone();
        let task = tokio::spawn(async move {
            let id = task_id;
            let events = {
                let (sink, id) = (sink.clone(), id.clone());
                move |event| {
                    // What a step looked like is for the history alone.
                    if !matches!(event, RunEvent::Fingerprint { .. }) {
                        sink(Update::Event {
                            run: id.clone(),
                            event,
                        })
                    }
                }
            };
            let outcome = run_recorded(&flow, engine, options, recorder, events).await;
            // A stopped run has already said how it ended.
            if runs.lock().remove(&id).is_none() {
                return;
            }
            let (status, cost_usd, error) = match outcome.report {
                Ok(report) => {
                    let status = match report.failed.is_empty() {
                        true => RunStatus::Succeeded,
                        false => RunStatus::Failed,
                    };
                    (status, Some(report.cost_usd), None)
                }
                Err(e) => (RunStatus::Failed, None, Some(e.to_string())),
            };
            sink(Update::Done {
                run: id,
                status,
                cost_usd,
                error,
            });
        });
        if let Some(active) = self.lock().get_mut(&id) {
            active.abort = Some(task.abort_handle());
        }
        Ok(id)
    }

    /// Answers a waiting checkpoint: text to pass on, or `None` to reject.
    pub fn answer(&self, run: &str, node: &str, answer: Option<String>) -> bool {
        let waiting = self
            .lock()
            .get_mut(run)
            .and_then(|active| active.waiting.remove(node));
        waiting.is_some_and(|waiting| waiting.send(answer).is_ok())
    }

    /// Tells a step at its limit what to do. `false` when it is not waiting.
    pub fn choose(&self, run: &str, node: &str, choice: LimitChoice) -> bool {
        let waiting = self
            .lock()
            .get_mut(run)
            .and_then(|active| active.limits.remove(node));
        waiting.is_some_and(|waiting| waiting.send(choice).is_ok())
    }

    /// Stops a run and its calls to Claude. `false` when it is not running.
    pub fn stop(&self, run: &str) -> bool {
        let Some(active) = self.lock().remove(run) else {
            return false;
        };
        if let Some(abort) = active.abort {
            abort.abort();
        }
        (active.sink)(Update::Done {
            run: run.into(),
            status: RunStatus::Cancelled,
            cost_usd: None,
            error: None,
        });
        true
    }

    /// For when the app closes.
    pub fn stop_all(&self) -> usize {
        let ids: Vec<String> = self.lock().keys().cloned().collect();
        ids.iter().filter(|id| self.stop(id)).count()
    }

    fn ask_through(&self, run: String) -> Approver {
        let runs = self.clone();
        Approver::new(move |point: Checkpoint| {
            let (sender, receiver) = oneshot::channel();
            let sink = runs.lock().get_mut(&run).map(|active| {
                active.waiting.insert(point.node.clone(), sender);
                active.sink.clone()
            });
            if let Some(sink) = sink {
                sink(Update::Checkpoint {
                    run: run.clone(),
                    node: point.node,
                    message: point.message,
                    input: point.input,
                    plan: point.plan,
                });
            }
            // A dropped sender, as when the run is stopped, is a rejection.
            async move { receiver.await.ok().flatten() }
        })
    }

    /// Tells the window a step is at its limit and waits for its answer. Waiting
    /// for the limit to lift can be cut short; any other answer ends the pause.
    fn limit_through(&self, run: String) -> LimitGate {
        let runs = self.clone();
        LimitGate::new(move |paused: Paused| {
            let (runs, run) = (runs.clone(), run.clone());
            async move {
                let choice = runs
                    .listen(&run, &paused.node, |run, node| Update::Paused {
                        run,
                        node,
                        resets_at: paused.limit.resets_at,
                        reason: paused.limit.reason.clone(),
                        spend: paused.limit.spend,
                        model: paused.model.clone(),
                    })
                    .await;
                // Money is not waited for: asking again is the only way to go on.
                if choice == LimitChoice::Wait && paused.limit.spend.is_some() {
                    return LimitChoice::Now;
                }
                if choice != LimitChoice::Wait {
                    return choice;
                }
                let wait = wait_for(paused.limit.resets_at, unix_now());
                let until = unix_now() + wait.as_secs();
                let again = runs.listen(&run, &paused.node, |run, node| Update::Waiting {
                    run,
                    node,
                    until,
                });
                tokio::select! {
                    () = tokio::time::sleep(wait) => LimitChoice::Now,
                    choice = again => choice,
                }
            }
        })
    }

    /// Says `update` and then waits for the next answer to this step. If the run
    /// is stopped meanwhile, the answer is to give up.
    fn listen(
        &self,
        run: &str,
        node: &str,
        update: impl FnOnce(String, String) -> Update,
    ) -> impl std::future::Future<Output = LimitChoice> {
        let (sender, receiver) = oneshot::channel();
        let sink = self.lock().get_mut(run).map(|active| {
            active.limits.insert(node.to_string(), sender);
            active.sink.clone()
        });
        if let Some(sink) = sink {
            sink(update(run.to_string(), node.to_string()));
        }
        async move { receiver.await.unwrap_or(LimitChoice::Stop) }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Active>> {
        // Nothing here can be left half done by a panic.
        self.active.lock().unwrap_or_else(|e| e.into_inner())
    }
}
