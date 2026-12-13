//! An app as a connector for the steps of a flow: the actions it lists in
//! `app.json`, and one free question that only reads. FlowAgent answers them
//! itself, over the pipes of the program Claude Code starts, so a step never
//! touches the database. What an action does is read from its SQL, never taken
//! from what the app says about it.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flow_core::McpServer;
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::app_dir;
use super::db::{AppDb, Limits};
use super::origin::Origin;
use super::store::{snapshot, AppInfo, Apps};
use crate::history::is_id;

const MOST_ACTIONS: usize = 20;
const MOST_INPUTS: usize = 20;
const LONGEST_SQL: usize = 5_000;
const LONGEST_ABOUT: usize = 300;
/// The most rows and letters one answer gives a step.
const MOST_ROWS: usize = 200;
const LONGEST_ANSWER: usize = 40_000;
/// How many runs of an app can be undone.
const KEPT_COPIES: usize = 5;
/// The free question.
const QUERY: &str = "query";
const ONLY_READS: &str = "This step may only read the data of this app. The person can switch on \
May change data for the step in FlowAgent.";

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Action {
    name: String,
    #[serde(default)]
    about: String,
    sql: String,
    #[serde(default)]
    inputs: Vec<Input>,
}

#[derive(Debug, Clone, Deserialize)]
struct Input {
    name: String,
    #[serde(default)]
    about: String,
    #[serde(default, rename = "type")]
    kind: Kind,
    #[serde(default)]
    optional: bool,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    #[default]
    Text,
    Number,
    Integer,
    Boolean,
}

impl Kind {
    fn said(self) -> &'static str {
        match self {
            Kind::Text => "string",
            Kind::Number => "number",
            Kind::Integer => "integer",
            Kind::Boolean => "boolean",
        }
    }

    fn holds(self, value: &Value) -> bool {
        match self {
            Kind::Text => value.is_string(),
            Kind::Number => value.is_number(),
            Kind::Integer => value.as_i64().is_some(),
            Kind::Boolean => value.is_boolean(),
        }
    }
}

/// A name a tool or one of its values may have.
fn plain(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The actions of the app in `folder` that are written well, and what is wrong
/// with the others.
pub(super) fn actions_of(folder: &Path) -> (Vec<Action>, Vec<String>) {
    let said: Value = fs::read_to_string(folder.join("app.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    let listed = match &said["actions"] {
        Value::Null => return (Vec::new(), Vec::new()),
        Value::Array(listed) => listed,
        _ => {
            return (
                Vec::new(),
                vec!["\"actions\" in app.json must be a list".into()],
            )
        }
    };
    let mut problems = Vec::new();
    if listed.len() > MOST_ACTIONS {
        problems.push(format!("app.json lists more than {MOST_ACTIONS} actions"));
    }
    let mut actions: Vec<Action> = Vec::new();
    for item in listed.iter().take(MOST_ACTIONS) {
        let called = item["name"].as_str().unwrap_or("?").to_string();
        let mut wrong = |why: String| problems.push(format!("the action `{called}`: {why}"));
        let action = match Action::deserialize(item) {
            Ok(action) => action,
            Err(e) => {
                wrong(e.to_string());
                continue;
            }
        };
        let mut inputs: Vec<&str> = action.inputs.iter().map(|i| i.name.as_str()).collect();
        inputs.sort_unstable();
        inputs.dedup();
        if !plain(&action.name) || action.name == QUERY {
            wrong("its name must be small letters, digits and _, and not `query`".into());
        } else if actions.iter().any(|other| other.name == action.name) {
            wrong("there are two actions of this name".into());
        } else if action.sql.len() > LONGEST_SQL {
            wrong("its sql is too long".into());
        } else if action.inputs.len() > MOST_INPUTS
            || inputs.len() != action.inputs.len()
            || !inputs.iter().all(|name| plain(name))
        {
            wrong("each input needs a name of its own, in small letters, digits and _".into());
        } else {
            actions.push(action);
        }
    }
    (actions, problems)
}

/// Whether the action can run on the database as it is, and if so whether it
/// only reads.
fn reads_only(db: &mut AppDb, action: &Action) -> Result<bool, String> {
    let found = db.describe(&action.sql).map_err(|e| e.to_string())?;
    let mut used = Vec::new();
    for value in &found.values {
        let name = value
            .as_deref()
            .and_then(|value| value.strip_prefix(':'))
            .ok_or("give every value in its sql a name, such as :name")?;
        if !action.inputs.iter().any(|input| input.name == name) {
            return Err(format!("its sql uses :{name}, which is not in its inputs"));
        }
        used.push(name);
    }
    if let Some(unused) = action
        .inputs
        .iter()
        .find(|input| !used.contains(&input.name.as_str()))
    {
        return Err(format!("its sql does not use the input {:?}", unused.name));
    }
    Ok(found.reads_only)
}

/// What is wrong with the actions of the app in `folder`, tried against the
/// database the app made for itself.
pub fn check_actions(folder: &Path, database: &Path) -> Vec<String> {
    let (actions, mut problems) = actions_of(folder);
    if actions.is_empty() {
        return problems;
    }
    if !database.is_file() {
        problems.push(
            "app.json lists actions, but the app never made a database with db.migrate".into(),
        );
        return problems;
    }
    match AppDb::open_read_only(database, Limits::default()) {
        Err(e) => problems.push(format!("the database could not be opened: {e}")),
        Ok(mut db) => {
            for action in &actions {
                if let Err(why) = reads_only(&mut db, action) {
                    problems.push(format!("the action `{}` cannot run: {why}", action.name));
                }
            }
        }
    }
    problems
}

/// The tables of the app and their columns, as one line. Names that are not
/// plain words are left out: they were written by the app's maker.
fn tables(db: &mut AppDb) -> String {
    let word = |name: &str| {
        !name.is_empty()
            && name.len() <= 40
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let shown: Vec<String> = db
        .tables()
        .unwrap_or_default()
        .into_iter()
        .filter(|(name, _)| word(name))
        .map(|(name, columns)| {
            let columns: Vec<String> = columns.into_iter().filter(|c| word(c)).collect();
            format!("{name}({})", columns.join(", "))
        })
        .collect();
    shown.join("; ")
}

/// Rows as text, cut to what a step can take in.
fn answer_rows(rows: Vec<Value>) -> String {
    let total = rows.len();
    let mut shown: Vec<Value> = rows.into_iter().take(MOST_ROWS).collect();
    loop {
        let mut said = Map::new();
        if shown.len() < total {
            said.insert("moreRows".into(), (total - shown.len()).into());
        }
        said.insert("rows".into(), Value::Array(shown.clone()));
        let text = Value::Object(said).to_string();
        if text.len() <= LONGEST_ANSWER || shown.is_empty() {
            return text;
        }
        shown.truncate(shown.len() / 2);
    }
}

/// The connector of one app.
pub struct ToolServer {
    dir: PathBuf,
    database: PathBuf,
    actions: Vec<Action>,
    /// Some of the app was written on another computer.
    received: bool,
    /// Whether the step may change the data.
    write: bool,
    /// The run it is for, under whose name the copy to go back to is kept.
    run: Option<String>,
}

impl ToolServer {
    pub fn new(data: &Path, id: &str, write: bool, run: Option<&str>) -> Result<Self, String> {
        let app = Apps::new(data).find(id).ok_or("there is no app there")?;
        let dir = app_dir(data, &app.id).ok_or("that is not an app id")?;
        if !app.has_data {
            return Err("the app has no data yet".into());
        }
        if run.is_some_and(|run| !is_id(run)) {
            return Err("that is not a run id".into());
        }
        Ok(ToolServer {
            database: dir.join("data/app.db"),
            actions: actions_of(&dir).0,
            received: Origin::read(&dir).is_some_and(|origin| origin.received),
            dir,
            write,
            run: run.map(str::to_string),
        })
    }

    /// The reply to one message of the connector protocol, if it wants one.
    pub fn handle(&mut self, message: &Value) -> Option<Value> {
        let method = message["method"].as_str()?;
        // A message without an id is a notice, which is not answered.
        let id = message.get("id")?.clone();
        let params = &message["params"];
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "flowagent-app", "version": env!("CARGO_PKG_VERSION") },
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": self.tools() })),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default();
                let (text, failed) = match self.call(name, &params["arguments"]) {
                    Ok(text) => (text, false),
                    Err(why) => (why, true),
                };
                Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
            }
            _ => Err(json!({ "code": -32601, "message": "method not found" })),
        };
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
        })
    }

    fn reader(&self) -> Result<AppDb, String> {
        let limits = Limits {
            rows: 1_000,
            ..Limits::default()
        };
        AppDb::open_read_only(&self.database, limits).map_err(|e| e.to_string())
    }

    fn tools(&self) -> Vec<Value> {
        let Ok(mut db) = self.reader() else {
            return Vec::new();
        };
        let mut tools = Vec::new();
        for action in &self.actions {
            let Ok(reads) = reads_only(&mut db, action) else {
                continue;
            };
            if reads || self.write {
                tools.push(self.tool(action, reads));
            }
        }
        tools.push(json!({
            "name": QUERY,
            "description": format!(
                "Reads the data of this app with one SELECT statement. It cannot change \
                 anything. Tables: {}",
                tables(&mut db)
            ),
            "inputSchema": {
                "type": "object",
                "properties": { "sql": { "type": "string" } },
                "required": ["sql"],
                "additionalProperties": false,
            },
            "annotations": { "readOnlyHint": true },
        }));
        tools
    }

    fn tool(&self, action: &Action, reads: bool) -> Value {
        // The words of someone else's app could tell Claude what to do.
        let own = |about: &str| match self.received {
            true => String::new(),
            false => about.trim().chars().take(LONGEST_ABOUT).collect(),
        };
        let effect = match reads {
            true => "Only reads the data.",
            false => "Changes the data.",
        };
        let properties: Map<String, Value> = action
            .inputs
            .iter()
            .map(|input| {
                let mut said = json!({ "type": input.kind.said() });
                let about = own(&input.about);
                if !about.is_empty() {
                    said["description"] = about.into();
                }
                (input.name.clone(), said)
            })
            .collect();
        let required: Vec<&str> = action
            .inputs
            .iter()
            .filter(|input| !input.optional)
            .map(|input| input.name.as_str())
            .collect();
        json!({
            "name": action.name,
            "description": format!("{} {effect}", own(&action.about)).trim(),
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            },
            "annotations": { "readOnlyHint": reads },
        })
    }

    fn call(&self, name: &str, arguments: &Value) -> Result<String, String> {
        let empty = Map::new();
        let given = match arguments {
            Value::Object(given) => given,
            Value::Null => &empty,
            _ => return Err("the values must be names with values".into()),
        };
        let mut db = self.reader()?;
        if name == QUERY {
            let sql = given
                .get("sql")
                .and_then(Value::as_str)
                .ok_or("give the SELECT statement as `sql`")?;
            let found = db.describe(sql).map_err(|e| e.to_string())?;
            if !found.reads_only {
                return Err("`query` only reads; an action changes the data".into());
            }
            let rows = db.query(sql, &Value::Null).map_err(|e| e.to_string())?;
            return Ok(answer_rows(rows));
        }
        let action = self
            .actions
            .iter()
            .find(|action| action.name == name)
            .ok_or_else(|| format!("there is no action called {name:?}"))?;
        let reads = reads_only(&mut db, action)?;
        if !reads && !self.write {
            return Err(ONLY_READS.into());
        }
        let values = values_for(action, given)?;
        if reads {
            let rows = db.query(&action.sql, &values).map_err(|e| e.to_string())?;
            return Ok(answer_rows(rows));
        }
        drop(db);
        self.keep_copy()
            .map_err(|e| format!("the data could not be copied first, so nothing changed: {e}"))?;
        let mut db = AppDb::open(&self.database, Limits::default()).map_err(|e| e.to_string())?;
        let done = db.run(&action.sql, &values).map_err(|e| e.to_string())?;
        if done.changed > 0 {
            if let Some(run) = &self.run {
                let _ = fs::write(self.dir.join("before").join(format!("{run}.changed")), "");
            }
        }
        Ok(json!({ "changed": done.changed, "lastId": done.last_id }).to_string())
    }

    /// Copies the data as it was before the first change of this run. Several
    /// steps may work at once, each in a process of its own.
    fn keep_copy(&self) -> io::Result<()> {
        let Some(run) = &self.run else {
            return Ok(());
        };
        let folder = self.dir.join("before");
        let copy = folder.join(format!("{run}.db"));
        if copy.is_file() {
            return Ok(());
        }
        fs::create_dir_all(&folder)?;
        let part = folder.join(format!(".{}.db", uuid::Uuid::new_v4().simple()));
        snapshot(&self.database, &part)?;
        // Fails when another process was first, and its copy is the one to keep.
        let placed = match fs::hard_link(&part, &copy) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists && !copy.exists() => {
                fs::rename(&part, &copy)
            }
            _ => Ok(()),
        };
        let _ = fs::remove_file(part);
        placed
    }
}

/// The values of one call, checked against what the action takes.
fn values_for(action: &Action, given: &Map<String, Value>) -> Result<Value, String> {
    if let Some(unknown) = given
        .keys()
        .find(|name| !action.inputs.iter().any(|input| input.name == **name))
    {
        return Err(format!(
            "{:?} takes no value called {unknown:?}",
            action.name
        ));
    }
    let mut values = Map::new();
    for input in &action.inputs {
        let value = given.get(&input.name).unwrap_or(&Value::Null);
        if value.is_null() && !input.optional {
            return Err(format!("{:?} is needed", input.name));
        }
        if !value.is_null() && !input.kind.holds(value) {
            return Err(format!("{:?} must be a {}", input.name, input.kind.said()));
        }
        values.insert(input.name.clone(), value.clone());
    }
    Ok(Value::Object(values))
}

/// What Claude is told, by connector name, about the apps a flow is given: the
/// names of their actions, and nothing their makers wrote in words.
pub fn about_apps(data: &Path, connectors: &[McpServer]) -> BTreeMap<String, String> {
    let apps = Apps::new(data);
    let mut about = BTreeMap::new();
    for connector in connectors {
        let Some(id) = connector.app() else {
            continue;
        };
        let (Some(app), Ok(server)) = (apps.find(id), ToolServer::new(data, id, true, None)) else {
            continue;
        };
        let actions: Vec<String> = server
            .tools()
            .iter()
            .map(|tool| {
                let does = match tool["annotations"]["readOnlyHint"] == json!(true) {
                    true => "reads",
                    false => "changes",
                };
                format!("{} ({does})", tool["name"].as_str().unwrap_or_default())
            })
            .collect();
        let name: String = app
            .name
            .chars()
            .filter(|c| !c.is_control() && *c != '"')
            .take(60)
            .collect();
        let called = match server.received {
            true => "an app of theirs".to_string(),
            false => format!("their app \"{name}\""),
        };
        about.insert(
            connector.name.clone(),
            format!(
                "{called}, on this computer. Its actions: {}. `query` answers one SELECT",
                actions.join(", ")
            ),
        );
    }
    about
}

/// What `app-tools` starts: `<id> --data <folder> [--write] [--run <run>]`.
/// Answers for that app until the input ends.
pub fn answer_tools(
    args: &[String],
    input: impl BufRead,
    output: impl Write,
) -> Result<(), String> {
    let mut args = args.iter();
    let id = args.next().ok_or("expected: app-tools <id>")?;
    let (mut data, mut write, mut run) = (None, false, None);
    while let Some(name) = args.next() {
        match name.as_str() {
            "--write" => write = true,
            "--data" => data = args.next(),
            "--run" => run = args.next(),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    let data = data.ok_or("expected: --data <folder>")?;
    let mut server = ToolServer::new(Path::new(data), id, write, run.map(String::as_str))?;
    serve_tools(&mut server, input, output).map_err(|e| e.to_string())
}

/// Answers messages, one JSON object on a line, until the input ends.
pub fn serve_tools(
    server: &mut ToolServer,
    input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str(&line) {
            Ok(message) => server.handle(&message),
            Err(_) => Some(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": { "code": -32700, "message": "that is not JSON" },
            })),
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// The runs that changed this app and can be undone, oldest first.
fn undoable(dir: &Path) -> Vec<String> {
    let before = dir.join("before");
    let mut runs: Vec<String> = fs::read_dir(&before)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".changed").map(str::to_string))
        .filter(|run| is_id(run) && before.join(format!("{run}.db")).is_file())
        .collect();
    runs.sort();
    runs
}

/// The apps whose data this run changed and can be put back.
pub fn changed_apps(data: &Path, run: &str) -> Vec<AppInfo> {
    let apps = Apps::new(data).list();
    apps.into_iter()
        .filter(|app| {
            app_dir(data, &app.id).is_some_and(|dir| undoable(&dir).iter().any(|r| r == run))
        })
        .collect()
}

/// Once a run has ended: a copy taken for a change that changed nothing goes,
/// and so do copies older than the newest few.
pub fn tidy_copies(data: &Path, run: &str) {
    if !is_id(run) {
        return;
    }
    for app in Apps::new(data).list() {
        let Some(before) = app_dir(data, &app.id).map(|dir| dir.join("before")) else {
            continue;
        };
        if !before.join(format!("{run}.changed")).is_file() {
            let _ = fs::remove_file(before.join(format!("{run}.db")));
        }
        let runs = app_dir(data, &app.id).map(|dir| undoable(&dir));
        let runs = runs.unwrap_or_default();
        for old in &runs[..runs.len().saturating_sub(KEPT_COPIES)] {
            let _ = fs::remove_file(before.join(format!("{old}.changed")));
            let _ = fs::remove_file(before.join(format!("{old}.db")));
        }
    }
}

/// Puts the data of the app back as it was before the run. It may be open.
pub fn undo_changes(data: &Path, id: &str, run: &str) -> Result<(), String> {
    let dir = app_dir(data, id).ok_or("That is not one of your apps.")?;
    if !undoable(&dir).iter().any(|kept| kept == run) {
        return Err("There is nothing of that run to undo.".into());
    }
    let before = dir.join("before");
    let copy = before.join(format!("{run}.db"));
    restore(&copy, &dir.join("data/app.db"))
        .map_err(|e| format!("The data could not be put back: {e}"))?;
    let _ = fs::remove_file(before.join(format!("{run}.changed")));
    let _ = fs::remove_file(copy);
    Ok(())
}

fn restore(copy: &Path, database: &Path) -> Result<(), String> {
    let said = |e: rusqlite::Error| e.to_string();
    let from = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(said)?;
    let mut to = Connection::open(database).map_err(said)?;
    to.busy_timeout(Duration::from_secs(3)).map_err(said)?;
    let backup = Backup::new(&from, &mut to).map_err(said)?;
    for _ in 0..100 {
        match backup.step(-1).map_err(said)? {
            StepResult::Done => return Ok(()),
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    Err("the app is busy".into())
}
