//! What is behind the "Create with Claude" screen: one plan at a time, which can
//! be changed, stopped and approved. The screen names skills by id only; where
//! they come from, at which commit, and where they go is kept here.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use flow_core::{Flow, McpServer, ToolRef};
use flow_runner::{describe, Description, Engine};
use serde::Serialize;
use skill_hub::{Fetch, Hub};
use tokio::sync::oneshot;

use crate::create::{
    propose, takes_skills, Conversation, CreateError, CreateOptions, ProposeRequest, ProviderNote,
};
use crate::finder::{add_skills, find_skills, skill_steps, Candidate, Pick, Reader};
use crate::skills::available_skills;
use crate::tools::{add_tools, find_tools, tool_steps, ToolCandidate, ToolPick};

/// One thing the person asks for.
pub struct PlanTurn {
    /// The description, or the change they want.
    pub message: String,
    /// Starts over instead of changing the plan there is.
    pub restart: bool,
    pub options: CreateOptions,
    /// Where the flow will work, and where new skills are installed.
    pub folder: PathBuf,
    /// The connectors the person chose for the flow.
    pub connectors: Vec<McpServer>,
    /// What some of those are, by name: the person's apps and what they offer.
    pub about_connectors: std::collections::BTreeMap<String, String>,
    /// The other providers that are ready, so that a step may be given a model of one.
    pub providers: Vec<ProviderNote>,
    /// The model that reads and judges skills.
    pub reading_model: String,
}

/// Everything to read before approving.
#[derive(Debug, Serialize)]
pub struct PlanView {
    pub summary: String,
    pub flow: Flow,
    pub description: Description,
    /// The skills Claude picked, to read.
    pub skills: Vec<Candidate>,
    pub picks: Vec<Pick>,
    /// Programs from GitHub for steps, to read before they are added.
    pub tools: Vec<ToolCandidate>,
    /// What could not be searched or chosen.
    pub problems: Vec<String>,
    /// What this plan has cost so far.
    pub cost_usd: f64,
}

#[derive(Debug, Serialize)]
pub struct Approved {
    pub flow: Flow,
    /// Skills that could not be added, and why.
    pub notes: Vec<String>,
}

#[derive(Clone)]
struct Plan {
    conversation: Conversation,
    flow: Flow,
    /// Everything found, so only these can be installed.
    found: Vec<Candidate>,
    found_tools: Vec<ToolCandidate>,
    folder: PathBuf,
    cost_usd: f64,
}

#[derive(Default)]
struct State {
    plan: Option<Plan>,
    /// Ends the turn under way.
    stop: Option<oneshot::Sender<()>>,
}

#[derive(Default)]
pub struct Planner {
    state: Mutex<State>,
}

impl Planner {
    /// Plans, or changes the plan. Nothing is installed or run. A turn that is
    /// stopped or fails leaves the earlier plan as it was.
    pub async fn turn<E: Engine, F: Fetch>(
        &self,
        turn: PlanTurn,
        engine: &E,
        hub: &Hub<F>,
        progress: &(dyn Fn(String) + Send + Sync),
    ) -> Result<PlanView, CreateError> {
        let (stop, stopped) = oneshot::channel();
        let before = {
            let mut state = self.lock();
            // Dropping the sender of an earlier turn stops that turn too.
            state.stop = Some(stop);
            state.plan.clone().filter(|_| !turn.restart)
        };
        // Dropping the work ends the call to Claude, which ends its process.
        tokio::select! {
            done = self.work(turn, before, engine, hub, progress) => done,
            _ = stopped => Err(CreateError::Stopped),
        }
    }

    /// Stops the turn under way. False when there is none.
    pub fn stop(&self) -> bool {
        let stop = self.lock().stop.take();
        stop.is_some_and(|stop| stop.send(()).is_ok())
    }

    async fn work<E: Engine, F: Fetch>(
        &self,
        turn: PlanTurn,
        before: Option<Plan>,
        engine: &E,
        hub: &Hub<F>,
        progress: &(dyn Fn(String) + Send + Sync),
    ) -> Result<PlanView, CreateError> {
        let reading_model = turn.reading_model;
        let request = ProposeRequest {
            message: turn.message,
            conversation: before.as_ref().map(|plan| plan.conversation.clone()),
            options: turn.options,
            skills: available_skills(&turn.folder),
            connectors: turn.connectors,
            about_connectors: turn.about_connectors,
            providers: turn.providers,
            workdir: turn.folder,
        };
        let proposal = propose(&request, engine, progress).await?;
        let (options, folder) = (request.options, request.workdir);

        let reader = Reader {
            engine,
            model: reading_model,
            user_settings: options.user_settings,
            workdir: &folder,
        };
        let steps = skill_steps(&proposal.flow.graph);
        // A plan without skills is still worth having.
        let search = find_skills(hub, &reader, &proposal.needs, &steps, progress).await;
        // Programs are looked for only where Claude asked, which costs nothing else.
        let tools = match proposal.tools.is_empty() {
            true => Default::default(),
            false => {
                let steps = tool_steps(&proposal.flow.graph);
                find_tools(hub, &reader, &proposal.tools, &steps, progress).await
            }
        };
        let cost_usd = before.map_or(0.0, |plan| plan.cost_usd)
            + proposal.cost_usd
            + search.cost_usd
            + tools.cost_usd;
        // What is wrong with the plan itself comes first, then what could not be searched.
        let mut problems = proposal.warnings;
        problems.extend(search.problems);
        problems.extend(tools.problems);
        let view = PlanView {
            summary: proposal.summary,
            description: describe(&proposal.flow, &folder),
            skills: search.candidates.clone(),
            picks: search.picks,
            tools: tools.candidates.clone(),
            problems,
            cost_usd,
            flow: proposal.flow.clone(),
        };
        self.lock().plan = Some(Plan {
            conversation: proposal.conversation,
            flow: proposal.flow,
            found: search.candidates,
            found_tools: tools.candidates,
            folder,
            cost_usd,
        });
        Ok(view)
    }

    /// Installs the ticked skills and hands over the flow.
    pub async fn approve<F: Fetch>(
        &self,
        hub: &Hub<F>,
        picks: &[Pick],
        allow_risky: bool,
    ) -> Result<Approved, String> {
        let plan = self
            .lock()
            .plan
            .clone()
            .ok_or("there is no plan to approve")?;
        let mut chosen = Vec::new();
        for pick in picks {
            if !takes_skills(&plan.flow.graph, &pick.step) {
                return Err(format!("the plan has no step `{}` for a skill", pick.step));
            }
            let skill = plan
                .found
                .iter()
                .find(|skill| skill.id == pick.id)
                .ok_or_else(|| format!("`{}` is not one of the skills found", pick.id))?;
            chosen.push((pick.step.clone(), skill.clone()));
        }
        let mut flow = plan.flow;
        let folder: &Path = &plan.folder;
        let notes = add_skills(hub, &mut flow, &chosen, allow_risky, folder).await?;
        Ok(Approved { flow, notes })
    }

    /// Writes the tools the person chose into the flow, with the steps that use
    /// them. Nothing is fetched here: the tools are installed after this, once
    /// the person has agreed to what their setup does. Gives back the tools that
    /// were added.
    pub fn with_tools(
        &self,
        mut flow: Flow,
        picks: &[ToolPick],
    ) -> Result<(Flow, Vec<ToolRef>), String> {
        let plan = self
            .lock()
            .plan
            .clone()
            .ok_or("there is no plan to approve")?;
        let steps = tool_steps(&flow.graph);
        let mut chosen = Vec::new();
        for pick in picks {
            if !steps.iter().any(|(id, _)| *id == pick.step) {
                return Err(format!("the plan has no step `{}` for a tool", pick.step));
            }
            let found = plan
                .found_tools
                .iter()
                .find(|tool| tool.id == pick.id && tool.step == pick.step)
                .ok_or_else(|| format!("`{}` is not one of the tools found", pick.id))?;
            chosen.push(found.clone());
        }
        add_tools(&mut flow, &chosen);
        let added = flow
            .meta
            .requires
            .tools
            .iter()
            .filter(|tool| {
                chosen
                    .iter()
                    .any(|c| c.tool.repo == tool.repo && c.tool.git_ref == tool.git_ref)
            })
            .cloned()
            .collect();
        Ok((flow, added))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
