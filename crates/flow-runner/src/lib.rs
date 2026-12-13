//! Runs FlowAgent flows on the user's own Claude Code.

mod chat;
mod claude;
mod describe;
mod doing;
mod engine;
mod events;
mod executor;
mod hooked;
mod models;
mod preflight;
mod skills;

pub use chat::{chat_args, ChatEvent, ChatMode, ChatRequest, Converse, Reply, Told};
pub use claude::{build_args, Browser, ClaudeRequest, Session};
pub use describe::{describe, AppUse, Description, InputInfo, McpInfo, NodeInfo, SkillInfo};
pub use doing::doing_now;
pub use engine::{ClaudeCli, Engine, EngineError};
pub use events::{parse_line, ClaudeEvent, NodeResult};
pub use executor::{run_flow, HelperNews, RunEvent, RunReport};
pub use hooked::Hooked;
pub use models::{cheapest, ModelInfo};
pub use preflight::{check, preflight, Approver, Checkpoint, PreflightError, Ready, RunOptions};
pub use skills::{build_plugin, find_skill, skill_search_dirs, SkillError, PLUGIN_NAME};
