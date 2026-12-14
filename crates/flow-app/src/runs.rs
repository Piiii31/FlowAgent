//! The runs started from the app: they report as they go, wait at checkpoints
//! for an answer, and can be stopped.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use flow_core::{to_markdown, Flow};
use flow_runner::{preflight, Approver, Checkpoint, Engine, Hooked, RunEvent, RunOptions};
use serde::Serialize;
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

use crate::apps::{connect_apps, tidy_copies};
use crate::history::{History, NewRun, RunStatus, Trigger};
use crate::run::{run_recorded, CALL_TIMEOUT};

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
    /// The program that answers for your apps: the FlowAgent app.
    pub app_program: Option<PathBuf>,
}

struct Active {
    sink: Sink,
    /// Where the apps the run may have changed are.
    data: PathBuf,
    abort: Option<AbortHandle>,
    /// Checkpoint node id to whoever waits for its answer.
    waiting: HashMap<String, oneshot::Sender<Option<String>>>,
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
        let ready = match &run.resume {
            Some(id) => History::new(data)
                .load(id)
                .map_err(|_| "the earlier run to go on from could not be read".to_string())?
                .ready(),
            None => Default::default(),
        };
        let mut options = RunOptions {
            ready,
            inputs: run.inputs,
            workdir: run.workdir,
            user_settings: run.user_settings,
            timeout: Some(CALL_TIMEOUT),
            // Stands in until the run has an id to ask under.
            approve: Some(Approver::auto()),
            connectors: Default::default(),
            writers: Default::default(),
            hooked: run.hooked,
        };
        let program = run.app_program.as_deref();
        connect_apps(data, &run.flow, program, None, &mut options)?;
        let inputs = preflight(&run.flow, &options).map_err(|e| e.to_string())?;

        let recorder = History::new(data)
            .start(NewRun {
                flow: run.flow.meta.name.clone(),
                workdir: options.workdir.clone(),
                inputs,
                trigger: Trigger::Manual,
                source: run.source,
                text: to_markdown(&run.flow).ok(),
                user_settings: options.user_settings,
            })
            .ok();
        let id = match &recorder {
            Some(recorder) => recorder.id().to_string(),
            None => uuid::Uuid::new_v4().simple().to_string(),
        };
        // The apps learn which run it is, to keep the data as it was before it.
        if recorder.is_some() {
            connect_apps(data, &run.flow, program, Some(&id), &mut options)?;
        }
        if !run.auto_approve {
            options.approve = Some(self.ask_through(id.clone()));
        }
        self.lock().insert(
            id.clone(),
            Active {
                sink: sink.clone(),
                data: data.into(),
                abort: None,
                waiting: HashMap::new(),
            },
        );

        let runs = self.clone();
        let (task_id, data) = (id.clone(), data.to_path_buf());
        let task = tokio::spawn(async move {
            let (flow, id) = (run.flow, task_id);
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
            tidy_copies(&data, &id);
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

    /// Stops a run and its calls to Claude. `false` when it is not running.
    pub fn stop(&self, run: &str) -> bool {
        let Some(active) = self.lock().remove(run) else {
            return false;
        };
        if let Some(abort) = active.abort {
            abort.abort();
        }
        tidy_copies(&active.data, run);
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

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Active>> {
        // Nothing here can be left half done by a panic.
        self.active.lock().unwrap_or_else(|e| e.into_inner())
    }
}
