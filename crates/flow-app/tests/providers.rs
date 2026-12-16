use std::collections::HashMap;
use std::sync::Mutex;

use flow_app::providers::{
    clean_address, clear_key, find_key_with, keys_with, program_signed_in, save_key, statuses,
    KeySource,
};
use flow_app::{Settings, Vault};
use flow_runner::Provider;

#[derive(Default)]
struct Store(Mutex<HashMap<String, String>>);

impl Vault for Store {
    fn get(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap().get(key).cloned()
    }
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(key.into(), value.into());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(key);
        Ok(())
    }
}

fn no_env(_: &str) -> Option<String> {
    None
}

#[test]
fn a_saved_key_is_found_and_says_where_it_came_from() {
    let vault = Store::default();
    save_key(&vault, Provider::OpenAi, "  sk-abc  ").unwrap();

    let (key, source) = find_key_with(&vault, Provider::OpenAi, no_env).unwrap();

    assert_eq!(key, "sk-abc");
    assert_eq!(source, KeySource::Saved);
    // It is kept for that provider only.
    assert!(find_key_with(&vault, Provider::DeepSeek, no_env).is_none());
}

#[test]
fn a_key_in_the_environment_is_used_when_none_is_saved() {
    let vault = Store::default();
    let env = |name: &str| (name == "OPENROUTER_API_KEY").then(|| "or-key".to_string());

    let (key, source) = find_key_with(&vault, Provider::OpenRouter, env).unwrap();

    assert_eq!(key, "or-key");
    assert_eq!(source, KeySource::Environment);
}

#[test]
fn a_saved_key_wins_over_the_environment() {
    let vault = Store::default();
    save_key(&vault, Provider::Groq, "saved").unwrap();
    let env = |_: &str| Some("from-env".to_string());

    let (key, source) = find_key_with(&vault, Provider::Groq, env).unwrap();

    assert_eq!((key.as_str(), source), ("saved", KeySource::Saved));
}

#[test]
fn clearing_a_key_leaves_nothing_behind() {
    let vault = Store::default();
    save_key(&vault, Provider::Mistral, "abc").unwrap();

    clear_key(&vault, Provider::Mistral).unwrap();

    assert!(find_key_with(&vault, Provider::Mistral, no_env).is_none());
}

#[test]
fn a_key_with_spaces_or_lines_inside_is_refused() {
    let vault = Store::default();
    assert!(save_key(&vault, Provider::OpenAi, "sk abc").is_err());
    assert!(save_key(&vault, Provider::OpenAi, "sk\nabc").is_err());
    assert!(save_key(&vault, Provider::OpenAi, "   ").is_err());
    assert!(vault.0.lock().unwrap().is_empty());
}

#[test]
fn the_engine_asks_for_keys_the_same_way() {
    let vault = Store::default();
    save_key(&vault, Provider::DeepSeek, "ds").unwrap();
    let keys = keys_with(vault, no_env);

    assert_eq!(keys(Provider::DeepSeek).as_deref(), Some("ds"));
    assert_eq!(keys(Provider::Groq), None);
}

#[test]
fn an_address_without_a_path_gets_v1() {
    assert_eq!(
        clean_address(Provider::Ollama, " http://localhost:11434 ").unwrap(),
        "http://localhost:11434/v1"
    );
    assert_eq!(
        clean_address(Provider::LmStudio, "http://localhost:1234/v1/").unwrap(),
        "http://localhost:1234/v1"
    );
    // A path someone chose stays as it is.
    assert_eq!(
        clean_address(
            Provider::OpenRouter,
            "https://gateway.example.com/openai/v1"
        )
        .unwrap(),
        "https://gateway.example.com/openai/v1"
    );
}

#[test]
fn an_address_that_is_not_a_web_address_is_refused() {
    assert!(clean_address(Provider::Ollama, "localhost:11434").is_err());
    assert!(clean_address(Provider::Ollama, "ftp://host/v1").is_err());
    assert!(clean_address(Provider::Ollama, "").is_err());
    assert!(clean_address(Provider::Ollama, "http://a b/v1").is_err());
}

#[test]
fn a_key_is_never_sent_over_plain_http_except_to_this_computer() {
    assert!(clean_address(Provider::OpenAi, "http://api.example.com/v1").is_err());
    assert!(clean_address(Provider::OpenAi, "http://localhost:8080/v1").is_ok());
    assert!(clean_address(Provider::OpenAi, "http://127.0.0.1:8080/v1").is_ok());
    // A model on another computer of the same network needs no key.
    assert!(clean_address(Provider::Ollama, "http://192.168.1.20:11434").is_ok());
}

#[test]
fn every_provider_gets_a_status_with_its_address() {
    let vault = Store::default();
    save_key(&vault, Provider::OpenAi, "sk").unwrap();
    let mut settings = Settings::default();
    settings
        .provider_addresses
        .insert("ollama".into(), "http://localhost:9999/v1".into());

    let all = statuses(&settings, &vault, no_env);

    assert_eq!(all.len(), Provider::ALL.len());
    let ollama = all.iter().find(|s| s.id == "ollama").unwrap();
    assert_eq!(ollama.address.as_deref(), Some("http://localhost:9999/v1"));
    assert!(ollama.custom_address);
    assert_eq!(
        ollama.default_address.as_deref(),
        Some("http://localhost:11434/v1")
    );
    let openai = all.iter().find(|s| s.id == "openai").unwrap();
    assert!(openai.has_key);
    assert_eq!(openai.key_source, Some(KeySource::Saved));
    assert!(!openai.custom_address);
    let groq = all.iter().find(|s| s.id == "groq").unwrap();
    assert!(!groq.has_key);
    assert_eq!(groq.key_source, None);
    // The programs have no address; the answer is whether they are there.
    let gemini = all.iter().find(|s| s.id == "gemini").unwrap();
    assert_eq!(gemini.address, None);
}

#[test]
fn the_status_never_holds_a_key() {
    let vault = Store::default();
    save_key(&vault, Provider::OpenAi, "sk-very-secret").unwrap();

    let all = statuses(&Settings::default(), &vault, no_env);

    let text = serde_json::to_string(&all).unwrap();
    assert!(!text.contains("sk-very-secret"), "{text}");
}

#[test]
fn signed_in_to_gemini_is_a_file_or_a_key() {
    let home = tempfile::tempdir().unwrap();

    assert_eq!(
        program_signed_in(Provider::Gemini, Some(home.path()), no_env),
        Some(false)
    );

    std::fs::create_dir_all(home.path().join(".gemini")).unwrap();
    std::fs::write(home.path().join(".gemini").join("oauth_creds.json"), "{}").unwrap();
    assert_eq!(
        program_signed_in(Provider::Gemini, Some(home.path()), no_env),
        Some(true)
    );

    let other = tempfile::tempdir().unwrap();
    let env = |name: &str| (name == "GEMINI_API_KEY").then(|| "k".to_string());
    assert_eq!(
        program_signed_in(Provider::Gemini, Some(other.path()), env),
        Some(true)
    );
}

#[test]
fn signed_in_to_codex_is_its_auth_file() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(
        program_signed_in(Provider::Codex, Some(home.path()), no_env),
        Some(false)
    );

    std::fs::create_dir_all(home.path().join(".codex")).unwrap();
    std::fs::write(home.path().join(".codex").join("auth.json"), "{}").unwrap();
    assert_eq!(
        program_signed_in(Provider::Codex, Some(home.path()), no_env),
        Some(true)
    );
}

#[test]
fn only_the_other_programs_can_be_signed_in_by_file() {
    assert_eq!(
        program_signed_in(Provider::Claude, None, no_env),
        None,
        "Claude has its own check"
    );
    assert_eq!(program_signed_in(Provider::Ollama, None, no_env), None);
}

#[test]
fn the_engine_is_set_up_from_settings() {
    let data = tempfile::tempdir().unwrap();
    let mut settings = Settings::default();
    settings
        .provider_addresses
        .insert("lmstudio".into(), "http://192.168.1.9:1234/v1".into());
    settings.model_prices.insert(
        "openai:gpt-x".into(),
        flow_agent::Price {
            input: 1.0,
            output: 2.0,
        },
    );
    settings.agent_context_tokens = 64_000;

    let engine = flow_app::providers::agent_engine(data.path(), &settings, Store::default());

    assert_eq!(
        engine
            .addresses
            .get(&Provider::LmStudio)
            .map(String::as_str),
        Some("http://192.168.1.9:1234/v1")
    );
    // The usual address is there for the rest.
    assert_eq!(
        engine.addresses.get(&Provider::Ollama).map(String::as_str),
        Some("http://localhost:11434/v1")
    );
    assert_eq!(engine.context_tokens, 64_000);
    assert_eq!(
        engine.prices.own.get("openai:gpt-x").map(|p| p.output),
        Some(2.0)
    );
    assert!(
        engine.memory.is_some(),
        "a stopped step can be taken up again"
    );
}

#[test]
fn a_context_that_is_too_small_to_work_is_raised() {
    let data = tempfile::tempdir().unwrap();
    let settings = Settings {
        agent_context_tokens: 10,
        ..Settings::default()
    };

    let engine = flow_app::providers::agent_engine(data.path(), &settings, Store::default());

    assert!(engine.context_tokens >= 4_000);
}

#[test]
fn provider_settings_come_back_after_saving() {
    let dir = tempfile::tempdir().unwrap();
    let mut settings = Settings::default();
    settings
        .provider_addresses
        .insert("ollama".into(), "http://10.0.0.5:11434/v1".into());
    settings.agent_context_tokens = 16_000;
    settings.save(dir.path()).unwrap();

    let back = Settings::load(dir.path());

    assert_eq!(back.provider_addresses, settings.provider_addresses);
    assert_eq!(back.agent_context_tokens, 16_000);
}

#[test]
fn an_old_settings_file_gets_the_new_fields_filled_in() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.json"), r#"{"theme":"dark"}"#).unwrap();

    let settings = Settings::load(dir.path());

    assert!(settings.provider_addresses.is_empty());
    assert_eq!(settings.agent_context_tokens, 32_000);
}
