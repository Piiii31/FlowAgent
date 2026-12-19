//! Runs a flow and writes its history as it goes.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use flow_core::parse;
use flow_runner::{
    run_flow, ClaudeCli, Engine, LimitGate, PreflightError, RunEvent, RunOptions, RunReport,
};
use tokio::sync::mpsc::unbounded_channel;

use crate::connectors::{with_saved_keys, Keychain};
use crate::history::{History, NewRun, Recorder, RunRecord, Trigger};
use crate::library::Library;
use crate::providers::engine_for;
use crate::roles::fill_roles;
use crate::schedule::{ScheduleError, Schedules};
use crate::settings::Settings;
use crate::tools::with_tools;

/// The longest one call to Claude may take, unless told otherwise.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(60 * 60);

pub struct Outcome {
    pub report: Result<RunReport, PreflightError>,
    pub record: Option<RunRecord>,
}

/// Records each event, then passes it on. Dropping the future stops the run,
/// and the history then says it was cancelled.
pub async fn run_recorded<E: Engine>(
    flow: &flow_core::Flow,
    engine: Arc<E>,
    options: RunOptions,
    mut recorder: Option<Recorder>,
    mut on_event: impl FnMut(RunEvent),
) -> Outcome {
    let mut tell = |event: RunEvent, recorder: &mut Option<Recorder>| {
        if let Some(recorder) = recorder {
            recorder.event(&event);
        }
        on_event(event);
    };
    let (sender, mut receiver) = unbounded_channel();
    // Every run comes through here: from the app, the command line or a schedule.
    let options = with_saved_keys(&Keychain, flow, options);
    let running = run_flow(flow, engine, options, sender);
    tokio::pin!(running);
    let report = loop {
        tokio::select! {
            Some(event) = receiver.recv() => tell(event, &mut recorder),
            report = &mut running => break report,
        }
    };
    while let Ok(event) = receiver.try_recv() {
        tell(event, &mut recorder);
    }
    let record = recorder.map(|recorder| match &report {
        Ok(report) => recorder.finish(Some(report)),
        Err(e) => recorder.fail(e.to_string()),
    });
    Outcome { report, record }
}

/// What a scheduler starts: runs the saved copy of the flow with nobody
/// watching. Whatever happens ends up in the history. `hide_window` is for a
/// caller that has no console of its own.
pub async fn run_scheduled(
    data: &Path,
    id: &str,
    hide_window: bool,
) -> Result<RunRecord, ScheduleError> {
    let saved = Schedules::new(data)
        .load(id)?
        .claude
        .filter(|path| path.is_file());
    let claude = match saved {
        Some(program) => ClaudeCli {
            program,
            hide_window,
        },
        // If there is none, the nodes fail and the history says so.
        None => ClaudeCli::discover().unwrap_or_else(|_| ClaudeCli {
            program: "claude".into(),
            hide_window,
        }),
    };
    let claude = ClaudeCli {
        hide_window,
        ..claude
    };
    // Claude Code runs the Claude steps; the rest go where their model names say.
    let engine = engine_for(data, &Settings::load(data), claude);
    run_scheduled_with(data, id, Arc::new(engine)).await
}

pub async fn run_scheduled_with<E: Engine>(
    data: &Path,
    id: &str,
    engine: Arc<E>,
) -> Result<RunRecord, ScheduleError> {
    let schedules = Schedules::new(data);
    let schedule = schedules.load(id)?;
    let text = std::fs::read_to_string(schedules.flow_file(id));
    let recorder = History::new(data).start(NewRun {
        flow: schedule.flow.clone(),
        workdir: schedule.workdir.clone(),
        inputs: schedule.inputs.clone(),
        trigger: Trigger::Scheduled,
        source: None,
        text: text.as_ref().ok().cloned(),
        user_settings: schedule.user_settings,
    })?;

    let flow = text
        .map_err(|e| format!("cannot read the saved flow: {e}"))
        .and_then(|text| parse(&text).map_err(|e| e.to_string()))
        .and_then(|mut flow| Library::new(data).expand(&mut flow).map(|()| flow));
    let mut flow = match flow {
        Ok(flow) => flow,
        Err(e) => return Ok(recorder.fail(e)),
    };
    let settings = Settings::load(data);
    fill_roles(&mut flow, &settings);
    // Nobody is there to choose, so limits are waited out, up to a cap.
    let patience = settings.unattended_wait_minutes;
    let options = RunOptions {
        timeout: Some(CALL_TIMEOUT),
        on_limit: Some(LimitGate::patient(Duration::from_secs(
            u64::from(patience) * 60,
        ))),
        ..schedule.options()
    };
    let options = with_tools(&Keychain, data, &flow, options);
    let outcome = run_recorded(&flow, engine, options, Some(recorder), |_| {}).await;
    // A record was passed in, so one comes back.
    outcome
        .record
        .ok_or_else(|| ScheduleError::NoSuchSchedule(id.into()))
}
