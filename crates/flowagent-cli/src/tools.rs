//! `flowagent tools`: see and add the programs a flow uses.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Subcommand;
use flow_app::tools::{install_tool, tool_ready, tools_dir};
use flow_app::{data_dir, web_hub};
use flow_core::{parse, Flow, ToolRef};
use flow_runner::{setup_info, SetupInfo};

use crate::printer::clean;

const FAILED: u8 = 1;
const USAGE: u8 = 2;

#[derive(Subcommand)]
pub enum ToolsCommand {
    /// Show the programs a flow file uses, and whether they are installed
    List { file: PathBuf },
    /// Download and set up the programs a flow file uses
    Install {
        file: PathBuf,
        /// Go ahead with setup lines that are not the usual install steps
        #[arg(long)]
        allow_unusual: bool,
        /// Install without asking for confirmation
        #[arg(long)]
        yes: bool,
    },
}

pub struct Failure {
    pub code: u8,
    pub message: String,
}

fn failure(code: u8, message: impl std::fmt::Display) -> Failure {
    Failure {
        code,
        message: message.to_string(),
    }
}

fn load(file: &Path) -> Result<Flow, Failure> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| failure(USAGE, format!("cannot read {}: {e}", file.display())))?;
    parse(&text).map_err(|e| failure(USAGE, e))
}

pub async fn execute(
    command: ToolsCommand,
    confirm: &mut dyn FnMut(&str) -> bool,
) -> Result<(), Failure> {
    let tools = tools_dir(&data_dir());
    match command {
        ToolsCommand::List { file } => {
            let flow = load(&file)?;
            if flow.meta.requires.tools.is_empty() {
                println!("This flow uses no tools from GitHub.");
            }
            for tool in &flow.meta.requires.tools {
                show(tool, &tools);
            }
            Ok(())
        }
        ToolsCommand::Install {
            file,
            allow_unusual,
            yes,
        } => {
            let flow = load(&file)?;
            let hub = web_hub();
            for tool in &flow.meta.requires.tools {
                if tool_ready(&tools, tool) {
                    println!("{} is already installed.", clean(&tool.name));
                    continue;
                }
                show(tool, &tools);
                let question = format!("Download and set up {}?", clean(&tool.name));
                if !yes && !confirm(&question) {
                    return Err(failure(USAGE, "nothing was installed"));
                }
                let progress: flow_app::tools::Progress =
                    Arc::new(|line| println!("  {}", clean(&line)));
                install_tool(&hub, tool, &tools, allow_unusual, progress)
                    .await
                    .map_err(|why| failure(FAILED, format!("{}: {why}", clean(&tool.name))))?;
                println!("{} is installed.", clean(&tool.name));
            }
            Ok(())
        }
    }
}

/// What a person reads before a program is added.
fn show(tool: &ToolRef, tools: &Path) {
    let state = match tool_ready(tools, tool) {
        true => "installed",
        false => "not installed",
    };
    println!("{} ({state})", clean(&tool.name));
    println!(
        "  from: github.com/{} at {}",
        clean(&tool.repo),
        &tool.git_ref[..7.min(tool.git_ref.len())]
    );
    if !tool.about.is_empty() {
        println!("  about: {}", clean(&tool.about));
    }
    println!("  setup:");
    for line in tool.setup.iter().map(|line| setup_info(line)) {
        println!("    {}", describe_line(&line));
    }
    println!("  run: {}", clean(&tool.run));
    if !tool.env.is_empty() {
        println!("  reads: {}", clean(&tool.env.join(", ")));
    }
}

fn describe_line(line: &SetupInfo) -> String {
    let judged = match line.judged {
        "usual" => "usual".to_string(),
        "unusual" => format!("unusual, needs your agreement: {}", line.why),
        _ => format!("never run: {}", line.why),
    };
    format!("{}  [{}]", clean(&line.line), clean(&judged))
}
