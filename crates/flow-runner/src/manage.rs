//! The tools of a step that starts flows of its own: those kept in the same file. The step
//! asks here, and the runner runs them beside it, in the same folder, with the same rights
//! and out of the same money.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::toolbox::{ToolAnswer, ToolSpec, Toolbox};

/// The most flows one step has going at once.
pub(crate) const MOST_MANAGED: usize = 4;
/// A wait is answered within this, however long the flows take: some engines give up on a
/// connector after three minutes.
const WAIT_MOST: Duration = Duration::from_secs(150);
/// How much of a flow's result the step is shown at once.
const MOST_RESULT: usize = 30_000;

/// A flow the step may start.
#[derive(Debug)]
pub(crate) struct Listed {
    pub name: String,
    pub description: String,
    /// Each input's name, and whether it has to be given.
    pub inputs: Vec<(String, bool)>,
}

/// The step asking for a flow to be started.
pub(crate) struct Order {
    pub flow: String,
    pub inputs: BTreeMap<String, String>,
    /// Gets the job's id, or why it was not started.
    pub job: oneshot::Sender<Result<String, String>>,
}

#[derive(Debug)]
struct Job {
    id: String,
    flow: String,
    ended: Option<Result<String, String>>,
    cost_usd: f64,
    /// Its result has been given to the step once.
    told: bool,
}

impl Job {
    fn said(&self) -> Value {
        let mut said = json!({
            "job": self.id,
            "flow": self.flow,
            "state": match &self.ended {
                None => "running",
                Some(Ok(_)) => "succeeded",
                Some(Err(_)) => "failed",
            },
        });
        match &self.ended {
            None => {}
            Some(Ok(result)) => said["result"] = json!(clipped(result)),
            Some(Err(why)) => said["error"] = json!(why),
        }
        if self.ended.is_some() {
            said["cost_usd"] = json!((self.cost_usd * 10_000.0).round() / 10_000.0);
        }
        said
    }
}

fn clipped(text: &str) -> String {
    match text.char_indices().nth(MOST_RESULT) {
        None => text.to_string(),
        Some((at, _)) => format!("{}\n[the rest was cut off]", &text[..at]),
    }
}

/// The flows one step has started.
#[derive(Debug)]
pub(crate) struct Board {
    jobs: Mutex<Vec<Job>>,
    /// Counts the jobs that have ended, so that whoever waits wakes up.
    over: watch::Sender<u64>,
}

impl Board {
    pub fn new() -> Board {
        Board {
            jobs: Mutex::default(),
            over: watch::channel(0).0,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Job>> {
        self.jobs.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn start(&self, id: &str, flow: &str) {
        self.lock().push(Job {
            id: id.into(),
            flow: flow.into(),
            ended: None,
            cost_usd: 0.0,
            told: false,
        });
    }

    pub fn end(&self, id: &str, ended: Result<String, String>, cost_usd: f64) {
        if let Some(job) = self.lock().iter_mut().find(|job| job.id == id) {
            job.ended = Some(ended);
            job.cost_usd = cost_usd;
        }
        self.over.send_modify(|count| *count += 1);
    }

    /// The first job wanted whose result has not been given, with the ids still running.
    /// With `again`, one that was given counts too.
    fn take(&self, only: Option<&[String]>, again: bool) -> (Option<Value>, Vec<String>) {
        let mut jobs = self.lock();
        let wanted = |job: &Job| only.is_none_or(|ids| ids.contains(&job.id));
        let running: Vec<String> = jobs
            .iter()
            .filter(|job| wanted(job) && job.ended.is_none())
            .map(|job| job.id.clone())
            .collect();
        let found = jobs
            .iter_mut()
            .find(|job| wanted(job) && job.ended.is_some() && (again || !job.told))
            .map(|job| {
                job.told = true;
                job.said()
            });
        (found, running)
    }

    /// Waits for whichever job wanted ends next, or for `limit`.
    async fn wait(
        &self,
        only: Option<&[String]>,
        again: bool,
        limit: Duration,
    ) -> Result<String, String> {
        let mut over = self.over.subscribe();
        let deadline = Instant::now() + limit.min(WAIT_MOST);
        loop {
            let (found, running) = self.take(only, again);
            let mut said = match found {
                Some(said) => said,
                None if running.is_empty() => {
                    return Err(
                        "nothing is running, and every result has been given. Start a flow, or give your answer"
                            .into(),
                    )
                }
                None if tokio::time::timeout_at(deadline, over.changed())
                    .await
                    .is_ok() =>
                {
                    continue
                }
                None => json!({ "note": "None has finished yet. Wait again." }),
            };
            said["still_running"] = json!(running);
            return Ok(serde_json::to_string_pretty(&said).unwrap_or_default());
        }
    }
}

/// The tools themselves.
#[derive(Debug)]
pub(crate) struct Hands {
    flows: Vec<Listed>,
    board: Arc<Board>,
    orders: mpsc::UnboundedSender<Order>,
}

impl std::fmt::Debug for Order {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Order({})", self.flow)
    }
}

impl Hands {
    pub fn new(
        flows: Vec<Listed>,
        board: Arc<Board>,
        orders: mpsc::UnboundedSender<Order>,
    ) -> Hands {
        Hands {
            flows,
            board,
            orders,
        }
    }

    fn list(&self) -> String {
        let flows: Vec<Value> = self
            .flows
            .iter()
            .map(|flow| {
                json!({
                    "name": flow.name,
                    "description": flow.description,
                    "inputs": flow.inputs.iter().map(|(name, needed)| {
                        json!({ "name": name, "required": needed })
                    }).collect::<Vec<_>>(),
                })
            })
            .collect();
        serde_json::to_string_pretty(&json!({ "flows": flows })).unwrap_or_default()
    }

    async fn start(&self, input: &Value) -> ToolAnswer {
        let flow = input["name"]
            .as_str()
            .ok_or("`name` is needed: the name of a flow")?
            .to_string();
        let mut inputs = BTreeMap::new();
        if let Some(given) = input.get("inputs").filter(|v| !v.is_null()) {
            let given = given
                .as_object()
                .ok_or("`inputs` is an object: each input's name and its text")?;
            for (name, value) in given {
                let text = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_string);
                inputs.insert(name.clone(), text);
            }
        }
        let (job, heard) = oneshot::channel();
        let gone = "the step is over, so nothing more is started";
        self.orders
            .send(Order { flow, inputs, job })
            .map_err(|_| gone)?;
        let id = heard.await.map_err(|_| gone)??;
        Ok(format!(
            "Started as job {id}. Call wait_any or wait_flow to get what it makes."
        ))
    }
}

fn spec(name: &str, about: &str, properties: Value, required: &[&str]) -> ToolSpec {
    ToolSpec {
        name: name.into(),
        description: about.into(),
        properties,
        required: required.iter().map(|s| s.to_string()).collect(),
        looks: true,
    }
}

impl Toolbox for Hands {
    fn tools(&self) -> Vec<ToolSpec> {
        let seconds = json!({ "type": "integer", "description": "How long to wait at most" });
        vec![
            spec(
                "list_flows",
                "Lists the flows you may start: name, what each does and what it asks for.",
                json!({}),
                &[],
            ),
            spec(
                "start_flow",
                "Starts one of the listed flows and returns at once with a job id, so you can start several and do other work. At most four run at once, and what they cost comes out of this step's money.",
                json!({
                    "name": { "type": "string", "description": "The flow's name, as list_flows shows it" },
                    "inputs": { "type": "object", "description": "What the flow asks for, by input name, as text" },
                }),
                &["name"],
            ),
            spec(
                "wait_any",
                "Waits until any one of the flows you started finishes, and gives its result, with the jobs still running. Each result is given once.",
                json!({ "seconds": seconds }),
                &[],
            ),
            spec(
                "wait_flow",
                "Waits for one started flow to finish and gives its result.",
                json!({
                    "job": { "type": "string", "description": "The job id start_flow gave" },
                    "seconds": seconds,
                }),
                &["job"],
            ),
            spec(
                "flow_status",
                "Says how each flow you started stands.",
                json!({}),
                &[],
            ),
        ]
    }

    fn call<'a>(
        &'a self,
        name: &'a str,
        input: Value,
    ) -> Pin<Box<dyn Future<Output = ToolAnswer> + Send + 'a>> {
        Box::pin(async move {
            let limit = input["seconds"]
                .as_u64()
                .map_or(WAIT_MOST, Duration::from_secs);
            match name {
                "list_flows" => Ok(self.list()),
                "start_flow" => self.start(&input).await,
                "wait_any" => self.board.wait(None, false, limit).await,
                "wait_flow" => {
                    let id = input["job"]
                        .as_str()
                        .ok_or("`job` is needed: the id start_flow gave")?
                        .to_string();
                    if !self.board.lock().iter().any(|job| job.id == id) {
                        return Err(format!("there is no job {id}"));
                    }
                    self.board.wait(Some(&[id]), true, limit).await
                }
                "flow_status" => {
                    let jobs: Vec<Value> = self.board.lock().iter().map(Job::said).collect();
                    Ok(serde_json::to_string_pretty(&json!({ "jobs": jobs })).unwrap_or_default())
                }
                other => Err(format!("there is no tool called {other}")),
            }
        })
    }
}
