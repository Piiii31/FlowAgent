//! The companies and programs a step can be run by: where each one is, whether
//! a key is saved for it, and the engine that talks to all of them.
//!
//! A key lives in the system keychain, like a connector's, and goes no further
//! than the engine: no function here hands one to the window.

use std::path::Path;
use std::sync::Arc;

use flow_agent::cli::find_program;
use flow_agent::probe;
pub use flow_agent::probe::{Tested, ToolSkill};
use flow_agent::{AgentEngine, AnyEngine, Keys, Memory, Prices};
use flow_runner::{ClaudeCli, Provider, Reach};
use serde::Serialize;

use crate::{Keychain, Settings, Vault};

/// Where a key was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeySource {
    /// Saved in the system keychain from Settings.
    Saved,
    /// Set in the environment of the program, as other tools expect.
    Environment,
}

/// The name a provider's key has in the keychain.
pub fn key_name(provider: Provider) -> String {
    format!("provider-{}", provider.id())
}

/// The variable other tools keep this provider's key in.
pub fn env_name(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::OpenAi => Some("OPENAI_API_KEY"),
        Provider::Anthropic => Some("ANTHROPIC_API_KEY"),
        Provider::OpenRouter => Some("OPENROUTER_API_KEY"),
        Provider::DeepSeek => Some("DEEPSEEK_API_KEY"),
        Provider::Groq => Some("GROQ_API_KEY"),
        Provider::Mistral => Some("MISTRAL_API_KEY"),
        _ => None,
    }
}

fn from_environment(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// The key for a provider: the saved one, else the one in the environment.
pub fn find_key_with(
    vault: &dyn Vault,
    provider: Provider,
    env: impl Fn(&str) -> Option<String>,
) -> Option<(String, KeySource)> {
    let usable = |key: String| {
        let key = key.trim().to_string();
        (!key.is_empty()).then_some(key)
    };
    if let Some(key) = vault.get(&key_name(provider)).and_then(usable) {
        return Some((key, KeySource::Saved));
    }
    let key = env(env_name(provider)?).and_then(usable)?;
    Some((key, KeySource::Environment))
}

/// Saves a key for a provider. It is kept as it is, so nothing in it may break
/// a header.
pub fn save_key(vault: &dyn Vault, provider: Provider, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("Paste the key first.".into());
    }
    if key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(
            "That does not look like a key: it has spaces or lines in it. Copy it again.".into(),
        );
    }
    vault.set(&key_name(provider), key)
}

/// Forgets the saved key. A key in the environment is not ours to remove.
pub fn clear_key(vault: &dyn Vault, provider: Provider) -> Result<(), String> {
    vault.delete(&key_name(provider))
}

/// What the engine calls to get a key.
pub fn keys_with<V, F>(vault: V, env: F) -> Keys
where
    V: Vault + Send + Sync + 'static,
    F: Fn(&str) -> Option<String> + Send + Sync + 'static,
{
    Arc::new(move |provider| find_key_with(&vault, provider, &env).map(|(key, _)| key))
}

fn host_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    // `[::1]:8080` keeps its brackets; `host:8080` loses the port.
    match authority.strip_prefix('[') {
        Some(inner) => inner.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    }
}

fn is_this_computer(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1") || host.ends_with(".localhost")
}

/// An address as typed, made ready to use: the web address of a server, ending
/// at the place the chat is asked at (`/v1` when the person gave none).
pub fn clean_address(provider: Provider, text: &str) -> Result<String, String> {
    let text = text.trim().trim_end_matches('/');
    let Some((scheme, rest)) = text.split_once("://") else {
        return Err("Start the address with http:// or https://".into());
    };
    if scheme != "http" && scheme != "https" {
        return Err("Start the address with http:// or https://".into());
    }
    let host = host_of(text);
    if host.is_empty() || text.contains(char::is_whitespace) {
        return Err("That is not a web address.".into());
    }
    // A key must not cross the network in the clear.
    if scheme == "http" && provider.needs_key() && !is_this_computer(host) {
        return Err(
            "A key is only sent to https addresses. Use https://, or an address on this computer."
                .into(),
        );
    }
    let has_path = rest.contains('/');
    Ok(if has_path {
        text.to_string()
    } else {
        format!("{text}/v1")
    })
}

/// Where a provider is asked: the address chosen in Settings, else the usual one.
pub fn address_of(settings: &Settings, provider: Provider) -> Option<String> {
    if provider.reach() != Reach::Server {
        return None;
    }
    settings
        .provider_addresses
        .get(provider.id())
        .map(|address| address.trim().to_string())
        .filter(|address| !address.is_empty())
        .or_else(|| provider.address().map(str::to_string))
}

/// Whether a program has what it needs to answer: a sign-in file or a key in
/// the environment. This only looks, so it can be wrong after a sign-out.
pub fn program_signed_in(
    provider: Provider,
    home: Option<&Path>,
    env: impl Fn(&str) -> Option<String>,
) -> Option<bool> {
    let has = |name: &str| env(name).is_some_and(|value| !value.trim().is_empty());
    let there =
        |folder: &str, file: &str| home.is_some_and(|home| home.join(folder).join(file).is_file());
    match provider {
        Provider::Gemini => Some(
            has("GEMINI_API_KEY") || has("GOOGLE_API_KEY") || there(".gemini", "oauth_creds.json"),
        ),
        Provider::Codex => {
            let own = env("CODEX_HOME")
                .filter(|folder| !folder.is_empty())
                .is_some_and(|folder| Path::new(&folder).join("auth.json").is_file());
            Some(own || there(".codex", "auth.json"))
        }
        _ => None,
    }
}

/// What the Settings screen shows for one provider. Never a key.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub id: String,
    /// `program` for one that FlowAgent starts, `server` for one it asks.
    pub reach: &'static str,
    /// For a program: whether it was found.
    pub installed: Option<bool>,
    /// For a program that is not Claude: whether it looks signed in.
    pub signed_in: Option<bool>,
    pub needs_key: bool,
    pub has_key: bool,
    pub key_source: Option<KeySource>,
    /// For a server: where it is asked.
    pub address: Option<String>,
    pub default_address: Option<String>,
    pub custom_address: bool,
}

fn home() -> Option<std::path::PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(Into::into)
}

/// One entry per provider, in the order of [`Provider::ALL`].
pub fn statuses(
    settings: &Settings,
    vault: &dyn Vault,
    env: impl Fn(&str) -> Option<String> + Copy,
) -> Vec<ProviderStatus> {
    let home = home();
    Provider::ALL
        .iter()
        .map(|&provider| {
            let found = find_key_with(vault, provider, env);
            let server = provider.reach() == Reach::Server;
            let installed = match provider {
                Provider::Claude => Some(settings.claude_program().is_ok()),
                Provider::Gemini | Provider::Codex => Some(find_program(provider).is_ok()),
                _ => None,
            };
            let address = address_of(settings, provider);
            let default_address = server
                .then(|| provider.address().map(str::to_string))
                .flatten();
            ProviderStatus {
                id: provider.id().into(),
                reach: if server { "server" } else { "program" },
                installed,
                signed_in: program_signed_in(provider, home.as_deref(), env),
                needs_key: provider.needs_key(),
                has_key: found.is_some(),
                key_source: found.map(|(_, source)| source),
                custom_address: address.is_some() && address != default_address,
                address,
                default_address,
            }
        })
        .collect()
}

/// [`statuses`] with the real keychain and environment.
pub fn statuses_now(settings: &Settings) -> Vec<ProviderStatus> {
    statuses(settings, &Keychain, from_environment)
}

/// The engine that runs models behind an address, set up from Settings.
pub fn agent_engine<V>(data: &Path, settings: &Settings, vault: V) -> AgentEngine
where
    V: Vault + Send + Sync + 'static,
{
    let mut engine = AgentEngine::new(keys_with(vault, from_environment));
    for provider in Provider::ALL {
        if let Some(address) = address_of(settings, provider) {
            engine.addresses.insert(provider, address);
        }
    }
    engine.prices = Prices {
        own: settings
            .model_prices
            .iter()
            .map(|(name, price)| (name.clone(), *price))
            .collect(),
    };
    engine.memory = Some(Memory::new(data.join("agent")));
    engine.context_tokens = settings.agent_context_tokens.max(4_000) as usize;
    engine
}

/// The engine for runs: Claude Code for Claude, and the rest for the rest.
pub fn engine_for(data: &Path, settings: &Settings, claude: ClaudeCli) -> AnyEngine {
    AnyEngine::new(claude, agent_engine(data, settings, Keychain))
}

/// What a server offers, to pick a model from.
pub fn models_of(
    settings: &Settings,
    vault: &dyn Vault,
    provider: Provider,
) -> Result<Vec<String>, String> {
    let address = address_of(settings, provider).ok_or_else(|| {
        format!(
            "{} starts by itself and does not give a list. Type the model's name, or leave it empty for its own choice.",
            provider.id()
        )
    })?;
    let key = find_key_with(vault, provider, from_environment).map(|(key, _)| key);
    if provider.needs_key() && key.is_none() {
        return Err("Save a key first.".into());
    }
    probe::list_models(provider, &address, key.as_deref())
}

/// Asks a model to use a tool, to learn whether it can.
pub fn test_of(
    settings: &Settings,
    vault: &dyn Vault,
    provider: Provider,
    model: &str,
) -> Result<Tested, String> {
    let model = model.trim();
    if model.is_empty() {
        return Err("Choose a model to test.".into());
    }
    let address = address_of(settings, provider)
        .ok_or_else(|| "Only models FlowAgent runs itself can be tested here.".to_string())?;
    let key = find_key_with(vault, provider, from_environment).map(|(key, _)| key);
    if provider.needs_key() && key.is_none() {
        return Err("Save a key first.".into());
    }
    probe::test_model(provider, &address, key.as_deref(), model)
}
