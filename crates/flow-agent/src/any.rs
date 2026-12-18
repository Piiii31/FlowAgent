//! One engine for every provider: a step's model name says who answers it.

use std::path::PathBuf;

use flow_runner::{
    split_model, ClaudeCli, ClaudeEvent, ClaudeRequest, Engine, EngineError, NodeResult, Provider,
    Session, NODE_ROLE,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::agent::{skills_text, AgentEngine};
use crate::cli::{
    codex_args, find_program, gemini_args, opencode_args, run_program, their_session, Codex,
    Gemini, OpenCode,
};
use crate::repair::repair_json;

/// Claude Code for Claude, the other command-line agents for Gemini, Codex and
/// OpenCode, and Noon's own agent for every model behind an address.
pub struct AnyEngine {
    pub claude: ClaudeCli,
    pub agent: AgentEngine,
}

impl AnyEngine {
    pub fn new(claude: ClaudeCli, agent: AgentEngine) -> Self {
        Self { claude, agent }
    }
}

fn failed(text: impl Into<String>) -> NodeResult {
    NodeResult {
        subtype: "error_during_execution".into(),
        is_error: true,
        text: text.into(),
        ..Default::default()
    }
}

impl Engine for AnyEngine {
    async fn run(
        &self,
        mut req: ClaudeRequest,
        events: UnboundedSender<ClaudeEvent>,
    ) -> Result<NodeResult, EngineError> {
        let target = split_model(req.model.as_deref());
        match target.provider {
            Provider::Claude => {
                // `claude:opus` is `opus` to Claude Code.
                req.model = target.model;
                self.claude.run(req, events).await
            }
            Provider::Gemini | Provider::Codex | Provider::OpenCode => {
                let limit = req.timeout;
                let work = self.program(req, target.provider, target.model, events, NODE_ROLE);
                match limit {
                    Some(limit) => tokio::time::timeout(limit, work)
                        .await
                        .map_err(|_| EngineError::Timeout(limit))?,
                    None => work.await,
                }
            }
            _ => self.agent.run(req, events).await,
        }
    }
}

impl AnyEngine {
    /// Runs Gemini CLI, Codex CLI or OpenCode. `role` is what the program is told it is.
    pub(crate) async fn program(
        &self,
        req: ClaudeRequest,
        provider: Provider,
        model: Option<String>,
        events: UnboundedSender<ClaudeEvent>,
        role: &str,
    ) -> Result<NodeResult, EngineError> {
        let program: PathBuf = match find_program(provider) {
            Ok(program) => program,
            Err(text) => return Ok(failed(text)),
        };
        let label = match provider {
            Provider::Gemini => "Gemini CLI",
            Provider::OpenCode => "OpenCode",
            _ => "Codex CLI",
        };
        if !req.mcp_allow.is_empty() {
            return Ok(failed(format!(
                "Steps run by {label} cannot use Noon's connectors ({}) yet. Use a Claude model, or a model Noon runs itself such as openrouter:google/gemini-2.5-pro, for a step that needs them.",
                req.mcp_allow.join(", ")
            )));
        }

        let mut prompt = format!("{role}\n\n{}", req.prompt);
        prompt.push_str(&skills_text(&req));
        if let Some(schema) = &req.json_schema {
            prompt.push_str(&format!(
                "\n\nReply with only a JSON object that fits this JSON schema, and nothing else: {schema}"
            ));
        }
        let memory = self.agent.memory.as_ref();
        let resume = their_session(&req, memory);
        let ours = match &req.session {
            Session::New(id) | Session::Resume(id) => Some(id.as_str()),
            Session::None => None,
        };
        let session = memory.zip(ours);

        // Codex wants the shape of the answer in a file.
        let schema_file = match (provider, &req.json_schema) {
            (Provider::Codex, Some(schema)) => {
                let mut file = tempfile::Builder::new().suffix(".json").tempfile()?;
                std::io::Write::write_all(&mut file, schema.as_bytes())?;
                Some(file.into_temp_path())
            }
            _ => None,
        };
        let args = match provider {
            Provider::Gemini => gemini_args(&req, model.as_deref(), resume.as_deref()),
            Provider::OpenCode => opencode_args(&req, model.as_deref(), resume.as_deref()),
            _ => codex_args(
                &req,
                model.as_deref(),
                resume.as_deref(),
                schema_file.as_deref(),
            ),
        };
        let hide = self.claude.hide_window;
        let mut result = match provider {
            Provider::Gemini => {
                run_program::<Gemini>(&program, args, prompt, &req.cwd, hide, &events, session)
                    .await?
            }
            Provider::OpenCode => {
                run_program::<OpenCode>(&program, args, prompt, &req.cwd, hide, &events, session)
                    .await?
            }
            _ => {
                run_program::<Codex>(&program, args, prompt, &req.cwd, hide, &events, session)
                    .await?
            }
        };
        drop(schema_file);

        if req.json_schema.is_some() && !result.is_error {
            match repair_json(&result.text).filter(|value| value.is_object() || value.is_array()) {
                Some(value) => result.structured = Some(value),
                None => {
                    result.is_error = true;
                    result.subtype = "error_during_execution".into();
                    result.text = format!("{label} did not answer in the shape that was asked for");
                }
            }
        }
        Ok(result)
    }
}
