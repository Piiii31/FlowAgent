//! Which program or service answers a step. A model name in a flow can start
//! with the provider's name and a colon, such as `gemini:2.5-pro` or
//! `ollama:llama3.1:8b`. A name without one is Claude, so every flow written
//! before providers existed still means what it did.

use serde::{Deserialize, Serialize};

/// Who answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// Claude Code, the person's own login.
    Claude,
    /// Gemini CLI.
    Gemini,
    /// Codex CLI.
    Codex,
    /// OpenCode, which runs on a key of any company.
    OpenCode,
    Ollama,
    LmStudio,
    /// Any server that speaks the OpenAI way, at an address the person gives:
    /// llama.cpp, vLLM, a company's own.
    Local,
    OpenAi,
    /// Anthropic's API with a key, not Claude Code.
    Anthropic,
    OpenRouter,
    DeepSeek,
    Groq,
    Mistral,
}

/// How a provider is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// A program on this computer that has its own login and its own tools.
    Program,
    /// A server that answers over HTTP. Noon's own agent loop does the work.
    Server,
}

impl Provider {
    pub const ALL: [Provider; 13] = [
        Provider::Claude,
        Provider::Gemini,
        Provider::Codex,
        Provider::OpenCode,
        Provider::Ollama,
        Provider::LmStudio,
        Provider::Local,
        Provider::OpenAi,
        Provider::Anthropic,
        Provider::OpenRouter,
        Provider::DeepSeek,
        Provider::Groq,
        Provider::Mistral,
    ];

    /// The word before the colon in a model name.
    pub fn id(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Gemini => "gemini",
            Provider::Codex => "codex",
            Provider::OpenCode => "opencode",
            Provider::Ollama => "ollama",
            Provider::LmStudio => "lmstudio",
            Provider::Local => "local",
            Provider::OpenAi => "openai",
            Provider::Anthropic => "anthropic",
            Provider::OpenRouter => "openrouter",
            Provider::DeepSeek => "deepseek",
            Provider::Groq => "groq",
            Provider::Mistral => "mistral",
        }
    }

    pub fn from_id(id: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn reach(self) -> Reach {
        match self {
            Provider::Claude | Provider::Gemini | Provider::Codex | Provider::OpenCode => {
                Reach::Program
            }
            _ => Reach::Server,
        }
    }

    /// The program to look for on this computer.
    pub fn program(self) -> Option<&'static str> {
        match self {
            Provider::Claude => Some("claude"),
            Provider::Gemini => Some("gemini"),
            Provider::Codex => Some("codex"),
            Provider::OpenCode => Some("opencode"),
            _ => None,
        }
    }

    /// Where its server is, until the person says otherwise. Every address
    /// ends where the OpenAI-style paths begin (`/chat/completions`, `/models`).
    pub fn address(self) -> Option<&'static str> {
        match self {
            Provider::Ollama => Some("http://localhost:11434/v1"),
            Provider::LmStudio => Some("http://localhost:1234/v1"),
            Provider::Local => Some("http://localhost:8080/v1"),
            Provider::OpenAi => Some("https://api.openai.com/v1"),
            Provider::Anthropic => Some("https://api.anthropic.com/v1"),
            Provider::OpenRouter => Some("https://openrouter.ai/api/v1"),
            Provider::DeepSeek => Some("https://api.deepseek.com/v1"),
            Provider::Groq => Some("https://api.groq.com/openai/v1"),
            Provider::Mistral => Some("https://api.mistral.ai/v1"),
            _ => None,
        }
    }

    /// Whether it cannot be used without a key. A server on this computer
    /// takes one only when the person has set one up that way.
    pub fn needs_key(self) -> bool {
        matches!(
            self,
            Provider::OpenAi
                | Provider::Anthropic
                | Provider::OpenRouter
                | Provider::DeepSeek
                | Provider::Groq
                | Provider::Mistral
        )
    }

    /// Whether the model runs on this computer and so costs nothing to ask.
    pub fn is_local(self) -> bool {
        matches!(
            self,
            Provider::Ollama | Provider::LmStudio | Provider::Local
        )
    }
}

/// A model name, taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub provider: Provider,
    /// What the provider is asked for. `None` means its own default.
    pub model: Option<String>,
}

/// Splits `provider:model`. Only the first colon counts, so a model such as
/// `llama3.1:8b` keeps its tag. A word before a colon that is not a provider is
/// part of a Claude model name.
pub fn split_model(model: Option<&str>) -> Target {
    let Some(text) = model.map(str::trim).filter(|text| !text.is_empty()) else {
        return Target {
            provider: Provider::Claude,
            model: None,
        };
    };
    if let Some((word, rest)) = text.split_once(':') {
        if let Some(provider) = Provider::from_id(&word.to_ascii_lowercase()) {
            let rest = rest.trim();
            return Target {
                provider,
                model: (!rest.is_empty()).then(|| rest.to_string()),
            };
        }
    }
    Target {
        provider: Provider::Claude,
        model: Some(text.to_string()),
    }
}

/// The name a flow stores: the model alone for Claude, else with its provider.
pub fn join_model(provider: Provider, model: Option<&str>) -> Option<String> {
    let model = model.map(str::trim).filter(|model| !model.is_empty());
    match (provider, model) {
        (Provider::Claude, model) => model.map(str::to_string),
        (provider, Some(model)) => Some(format!("{}:{model}", provider.id())),
        (provider, None) => Some(format!("{}:", provider.id())),
    }
}
