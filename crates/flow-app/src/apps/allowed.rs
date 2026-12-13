//! Which flows may use which of your apps. A yes is for a flow as it reads now:
//! its steps, what they can reach and what they may change. Change any of that,
//! or open someone else's flow, and FlowAgent asks again. A run is given the
//! way to an app only with that yes.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

use flow_core::{to_markdown, Flow};
use flow_runner::{describe, Description, RunOptions};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::store::Apps;

const FILE: &str = "apps-allowed.json";
/// How many times a yes is remembered. Older ones are asked again.
const REMEMBERED: usize = 500;

/// An app a flow uses, and what to tell the person before it does.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowApp {
    /// The name the steps call it by.
    pub connector: String,
    /// The app's id.
    pub app: String,
    /// Its name here, when it is on this computer.
    pub name: Option<String>,
    pub has_data: bool,
    /// The steps that use it.
    pub steps: Vec<String>,
    /// Those of them that may change its data.
    pub changing: Vec<String>,
    /// The person said yes to this flow using it.
    pub allowed: bool,
    /// Where else the same flow reaches, so that data could leave with it.
    pub reaches: Vec<String>,
}

/// What the flow is, without the words that are only there to be read.
fn mark(flow: &Flow) -> String {
    let mut plain = flow.clone();
    plain.meta.name.clear();
    plain.meta.description.clear();
    plain.meta.budget_usd = None;
    plain.body.clear();
    let text = to_markdown(&plain).unwrap_or_default();
    Sha256::digest(text)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn remembered(data: &Path) -> Vec<String> {
    fs::read_to_string(data.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(super) fn reaches(flow: &Flow, described: &Description, user_settings: bool) -> Vec<String> {
    let tools: BTreeSet<&str> = flow
        .meta
        .permissions
        .iter()
        .map(|p| p.split('(').next().unwrap_or(p))
        .collect();
    let mut found = Vec::new();
    if tools.contains("WebFetch") || tools.contains("WebSearch") {
        found.push("the web".to_string());
    }
    if tools.contains("Bash") || tools.contains("PowerShell") {
        found.push("commands on this computer".into());
    }
    if !described.browser.is_empty() {
        found.push("your browser".into());
    }
    if !described.auto.is_empty() {
        found.push("whatever auto mode chooses".into());
    }
    for server in &described.mcp {
        found.push(format!("the connector {}", server.name));
    }
    if user_settings {
        found.push("what your Claude Code settings allow".into());
    }
    found
}

/// The apps the steps of the flow use.
pub fn flow_apps(data: &Path, flow: &Flow, user_settings: bool) -> Vec<FlowApp> {
    // The folder only matters for finding skills, which are not asked about.
    let described = describe(flow, data);
    let reaches = reaches(flow, &described, user_settings);
    let yes = remembered(data);
    let mark = mark(flow);
    let apps = Apps::new(data);
    described
        .apps
        .into_iter()
        .map(|used| {
            let found = apps.find(&used.app);
            FlowApp {
                allowed: yes.contains(&format!("{mark}:{}", used.app)),
                has_data: found.as_ref().is_some_and(|app| app.has_data),
                name: found.map(|app| app.name),
                connector: used.connector,
                app: used.app,
                steps: used.steps,
                changing: used.changing,
                reaches: reaches.clone(),
            }
        })
        .collect()
}

/// The person said yes: this flow may use these apps.
pub fn allow_apps(data: &Path, flow: &Flow, apps: &[String]) -> Result<(), String> {
    let mut yes = remembered(data);
    let mark = mark(flow);
    for app in apps {
        let said = format!("{mark}:{app}");
        yes.retain(|old| *old != said);
        yes.push(said);
    }
    let old = yes.len().saturating_sub(REMEMBERED);
    let save = || -> io::Result<()> {
        fs::create_dir_all(data)?;
        fs::write(data.join(FILE), serde_json::to_vec(&yes[old..])?)
    };
    save().map_err(|e| format!("Your answer could not be saved: {e}"))
}

/// Gives the run the way to the apps its flow uses, or says why it may not have
/// it. `program` is the FlowAgent app, which answers for them; without it
/// nothing is given, and the check of the flow refuses it.
pub fn connect_apps(
    data: &Path,
    flow: &Flow,
    program: Option<&Path>,
    run: Option<&str>,
    options: &mut RunOptions,
) -> Result<(), String> {
    let Some(program) = program else {
        return Ok(());
    };
    // A step works in another folder than FlowAgent does.
    let folder = std::path::absolute(data).unwrap_or_else(|_| data.into());
    for used in flow_apps(data, flow, options.user_settings) {
        let Some(name) = &used.name else {
            return Err(format!(
                "The step {} uses an app that is not on this computer. Add the app in \
                 FlowAgent first.",
                used.steps.join(", ")
            ));
        };
        if !used.has_data {
            return Err(format!(
                "{name} has no data yet. Open the app once, then run the flow."
            ));
        }
        if !used.allowed {
            return Err(format!(
                "This flow has not been allowed to use {name}. Open the flow in FlowAgent \
                 and allow it there."
            ));
        }
        let mut args = vec![
            "app-tools".to_string(),
            used.app.clone(),
            "--data".into(),
            folder.display().to_string(),
        ];
        if let Some(run) = run {
            args.extend(["--run".into(), run.into()]);
        }
        let program = program.display().to_string();
        let server = |args: &[String]| json!({ "command": program, "args": args });
        options
            .connectors
            .insert(used.connector.clone(), server(&args));
        if !used.changing.is_empty() {
            args.push("--write".into());
            options.writers.insert(used.connector, server(&args));
        }
    }
    Ok(())
}
