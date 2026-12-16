//! A tool as a connector for the steps of a flow. FlowAgent answers over the
//! pipes of the program Claude Code starts. A step can read the tool's README
//! and start the tool with a list of arguments, and nothing else: it never
//! gets a shell, and the tool never leaves its own folder.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flow_core::{run_shape, ToolRef, TOOL_READY};
use serde_json::{json, Value};

use super::exec::{cap, inside, start};

const MOST_ARGS: usize = 100;
const LONGEST_ARG: usize = 4_000;
const MOST_README: usize = 30_000;
/// A step has its own time limit; this only stops a tool that was forgotten.
const LONGEST_RUN: Duration = Duration::from_secs(30 * 60);

pub struct ToolServer {
    dir: PathBuf,
    words: Vec<String>,
    name: String,
    about: String,
    keep: Vec<String>,
}

impl ToolServer {
    /// A server for the tool in `dir`, started as the run line says. The line
    /// must have one of the few allowed shapes, and its script must be there.
    pub fn new(dir: &Path, run: &str, name: &str, keep: Vec<String>) -> Result<Self, String> {
        if !dir.is_dir() {
            return Err(format!("{} is not a folder", dir.display()));
        }
        let words = run_shape(run)?;
        for word in words.iter().skip(1).take(2) {
            let script = [".py", ".js", ".mjs", ".cjs"]
                .iter()
                .any(|e| word.ends_with(e));
            if script && inside(dir, word).is_none() {
                return Err(format!("`{word}` is not in the tool's folder"));
            }
        }
        // What the person was told about the tool when they added it.
        let about = fs::read_to_string(dir.join(TOOL_READY))
            .ok()
            .and_then(|text| serde_json::from_str::<ToolRef>(&text).ok())
            .map(|tool| tool.about)
            .unwrap_or_default();
        Ok(Self::with_words(dir, words, name, &about, keep))
    }

    /// For a run line that was already checked.
    pub fn with_words(
        dir: &Path,
        words: Vec<String>,
        name: &str,
        about: &str,
        keep: Vec<String>,
    ) -> Self {
        ToolServer {
            dir: dir.to_path_buf(),
            words,
            name: name.to_string(),
            about: about.to_string(),
            keep,
        }
    }

    fn tools(&self) -> Value {
        let about = match self.about.is_empty() {
            true => format!("The tool `{}`.", self.name),
            false => format!(
                "{} (the tool `{}`).",
                self.about.trim_end_matches('.'),
                self.name
            ),
        };
        json!([
            {
                "name": "run",
                "description": format!(
                    "{about} Starts `{}` in the tool's own folder and returns what it printed. \
                     Give its options as a list, one item for each word, for example \
                     [\"--city\", \"Lyon\"]. Nothing goes through a shell. Read `readme` first, \
                     or run it with [\"--help\"], to learn what it takes.",
                    self.words.join(" ")
                ),
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "args": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "The tool's own options and values, one word each."
                        }
                    },
                    "additionalProperties": false
                }
            },
            {
                "name": "readme",
                "description": format!("The README of the tool `{}`: what it does and how to use it.", self.name),
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
            }
        ])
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
                "serverInfo": { "name": "flowagent-tool", "version": env!("CARGO_PKG_VERSION") },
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

    fn call(&self, name: &str, arguments: &Value) -> Result<String, String> {
        match name {
            "readme" => Ok(self.readme()),
            "run" => {
                let args = args_of(arguments)?;
                let output = start(&self.dir, &self.words, &args, LONGEST_RUN, &self.keep, None)?;
                let text = cap(&output.text);
                match (output.ok, output.timed_out) {
                    (true, _) if text.is_empty() => Ok("It ended with no output.".into()),
                    (true, _) => Ok(text),
                    (false, true) => Err(format!("It ran too long and was stopped.\n{text}")),
                    (false, false) => Err(format!("It ended with an error.\n{text}")),
                }
            }
            other => Err(format!("there is no action called `{other}`")),
        }
    }

    fn readme(&self) -> String {
        let mut names: Vec<String> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.to_ascii_lowercase().starts_with("readme"))
            .collect();
        names.sort_by_key(|name| !name.to_ascii_lowercase().ends_with(".md"));
        names
            .first()
            .and_then(|name| fs::read(self.dir.join(name)).ok())
            .map(|bytes| {
                String::from_utf8_lossy(&bytes)
                    .chars()
                    .take(MOST_README)
                    .collect()
            })
            .unwrap_or_else(|| "This tool has no README.".into())
    }
}

fn args_of(arguments: &Value) -> Result<Vec<String>, String> {
    let list = match &arguments["args"] {
        Value::Null => return Ok(Vec::new()),
        Value::Array(list) => list,
        _ => return Err("`args` must be a list of text".into()),
    };
    if list.len() > MOST_ARGS {
        return Err(format!("at most {MOST_ARGS} arguments"));
    }
    list.iter()
        .map(|item| match item.as_str() {
            Some(text) if text.chars().count() > LONGEST_ARG => {
                Err(format!("an argument is longer than {LONGEST_ARG} letters"))
            }
            Some(text) if text.contains('\0') => Err("an argument holds a null character".into()),
            Some(text) => Ok(text.to_string()),
            None => Err("`args` must be a list of text".into()),
        })
        .collect()
}

/// Answers messages, one JSON object on a line, until the input ends.
pub fn serve(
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

/// `tool-mcp --dir <folder> --run "<line>" --name <name> [--keep VAR]...`: how
/// a step is given a tool, from the program Claude Code starts.
pub fn run_tool_mcp(args: &[String]) -> Result<(), String> {
    let (mut dir, mut run, mut name, mut keep) = (None, None, None, Vec::new());
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().cloned().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--dir" => dir = Some(value()?),
            "--run" => run = Some(value()?),
            "--name" => name = Some(value()?),
            "--keep" => keep.push(value()?),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    let dir = dir.ok_or("expected --dir <folder>")?;
    let run = run.ok_or("expected --run <line>")?;
    let name = name.unwrap_or_else(|| "tool".into());
    let mut server = ToolServer::new(Path::new(&dir), &run, &name, keep)?;
    let stdin = io::stdin();
    serve(&mut server, stdin.lock(), io::stdout()).map_err(|e| e.to_string())
}
