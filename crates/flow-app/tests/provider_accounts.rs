use std::collections::HashMap;
use std::sync::Mutex;

use flow_app::providers::{find_key_with, KeySource};
use flow_app::{ProviderAccounts, Vault};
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

fn in_use(vault: &Store, provider: Provider) -> Option<String> {
    find_key_with(vault, provider, no_env).map(|(key, _)| key)
}

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn the_first_account_is_the_one_in_use() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    let work = accounts
        .add(&vault, Provider::OpenRouter, "Work", "sk-work")
        .unwrap();
    let book = accounts.book(&vault, Provider::OpenRouter);
    assert_eq!(book.active.as_deref(), Some(work.id.as_str()));
    assert_eq!(book.accounts.len(), 1);
    // The rest of the app reads the key in use from where it always did.
    assert_eq!(
        in_use(&vault, Provider::OpenRouter).as_deref(),
        Some("sk-work")
    );
}

#[test]
fn adding_another_does_not_change_the_one_in_use() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    accounts
        .add(&vault, Provider::OpenAi, "Work", "sk-1")
        .unwrap();
    accounts
        .add(&vault, Provider::OpenAi, "Personal", "sk-2")
        .unwrap();
    assert_eq!(in_use(&vault, Provider::OpenAi).as_deref(), Some("sk-1"));
    assert_eq!(accounts.book(&vault, Provider::OpenAi).accounts.len(), 2);
}

#[test]
fn using_an_account_makes_its_key_the_one_in_use() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    accounts
        .add(&vault, Provider::Groq, "Work", "gsk-1")
        .unwrap();
    let second = accounts
        .add(&vault, Provider::Groq, "Personal", "gsk-2")
        .unwrap();
    accounts
        .use_account(&vault, Provider::Groq, &second.id)
        .unwrap();
    assert_eq!(in_use(&vault, Provider::Groq).as_deref(), Some("gsk-2"));
    assert_eq!(
        accounts.book(&vault, Provider::Groq).active.as_deref(),
        Some(second.id.as_str())
    );
    // Going back finds the first key where it was left.
    let first = accounts.book(&vault, Provider::Groq).accounts[0].id.clone();
    accounts
        .use_account(&vault, Provider::Groq, &first)
        .unwrap();
    assert_eq!(in_use(&vault, Provider::Groq).as_deref(), Some("gsk-1"));
}

#[test]
fn accounts_of_one_provider_do_not_touch_another() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    accounts
        .add(&vault, Provider::OpenAi, "Work", "sk-openai")
        .unwrap();
    accounts
        .add(&vault, Provider::DeepSeek, "Work", "sk-deep")
        .unwrap();
    assert_eq!(
        in_use(&vault, Provider::OpenAi).as_deref(),
        Some("sk-openai")
    );
    assert_eq!(
        in_use(&vault, Provider::DeepSeek).as_deref(),
        Some("sk-deep")
    );
    assert!(accounts.book(&vault, Provider::Mistral).accounts.is_empty());
}

#[test]
fn a_key_saved_before_there_were_accounts_shows_up_as_main() {
    let (dir, vault) = (folder(), Store::default());
    vault.set("provider-openrouter", "sk-old").unwrap();
    let accounts = ProviderAccounts::new(dir.path());
    let book = accounts.book(&vault, Provider::OpenRouter);
    assert_eq!(book.accounts.len(), 1);
    assert_eq!(book.accounts[0].name, "Main");
    assert_eq!(book.active.as_deref(), Some(book.accounts[0].id.as_str()));

    // Adding a second one keeps the old key, and it can be switched back to.
    let second = accounts
        .add(&vault, Provider::OpenRouter, "Team", "sk-team")
        .unwrap();
    assert_eq!(
        in_use(&vault, Provider::OpenRouter).as_deref(),
        Some("sk-old")
    );
    accounts
        .use_account(&vault, Provider::OpenRouter, &second.id)
        .unwrap();
    assert_eq!(
        in_use(&vault, Provider::OpenRouter).as_deref(),
        Some("sk-team")
    );
    let main = accounts.book(&vault, Provider::OpenRouter).accounts[0]
        .id
        .clone();
    accounts
        .use_account(&vault, Provider::OpenRouter, &main)
        .unwrap();
    assert_eq!(
        in_use(&vault, Provider::OpenRouter).as_deref(),
        Some("sk-old")
    );
}

#[test]
fn removing_the_one_in_use_moves_to_another_and_removing_the_last_forgets_the_key() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    let first = accounts
        .add(&vault, Provider::Mistral, "Work", "m-1")
        .unwrap();
    let second = accounts
        .add(&vault, Provider::Mistral, "Personal", "m-2")
        .unwrap();

    accounts
        .remove(&vault, Provider::Mistral, &first.id)
        .unwrap();
    let book = accounts.book(&vault, Provider::Mistral);
    assert_eq!(book.accounts.len(), 1);
    assert_eq!(book.active.as_deref(), Some(second.id.as_str()));
    assert_eq!(in_use(&vault, Provider::Mistral).as_deref(), Some("m-2"));
    assert!(vault
        .get("provider-mistral#work")
        .is_none_or(|key| key.is_empty()));

    accounts
        .remove(&vault, Provider::Mistral, &second.id)
        .unwrap();
    assert!(accounts.book(&vault, Provider::Mistral).accounts.is_empty());
    assert!(in_use(&vault, Provider::Mistral).is_none());
}

#[test]
fn removing_one_that_is_not_in_use_leaves_the_key_in_use_alone() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    accounts
        .add(&vault, Provider::OpenAi, "Work", "sk-1")
        .unwrap();
    let second = accounts
        .add(&vault, Provider::OpenAi, "Personal", "sk-2")
        .unwrap();
    accounts
        .remove(&vault, Provider::OpenAi, &second.id)
        .unwrap();
    assert_eq!(in_use(&vault, Provider::OpenAi).as_deref(), Some("sk-1"));
    assert_eq!(accounts.book(&vault, Provider::OpenAi).accounts.len(), 1);
}

#[test]
fn names_are_trimmed_and_may_not_be_empty_and_ids_stay_apart() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    assert!(accounts.add(&vault, Provider::Groq, "   ", "gsk").is_err());
    let one = accounts
        .add(&vault, Provider::Groq, "  Work  ", "gsk-1")
        .unwrap();
    let two = accounts
        .add(&vault, Provider::Groq, "Work", "gsk-2")
        .unwrap();
    assert_eq!(one.name, "Work");
    assert_ne!(one.id, two.id);
    let long = "x".repeat(80);
    let third = accounts
        .add(&vault, Provider::Groq, &long, "gsk-3")
        .unwrap();
    assert_eq!(third.name.chars().count(), 40);
}

#[test]
fn a_key_that_would_break_a_header_is_refused_and_nothing_is_kept() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    assert!(accounts
        .add(&vault, Provider::OpenAi, "Work", "sk abc")
        .is_err());
    assert!(accounts
        .add(&vault, Provider::OpenAi, "Work", "sk\nabc")
        .is_err());
    assert!(accounts
        .add(&vault, Provider::OpenAi, "Work", "  ")
        .is_err());
    assert!(accounts.book(&vault, Provider::OpenAi).accounts.is_empty());
    assert!(in_use(&vault, Provider::OpenAi).is_none());
}

#[test]
fn only_providers_that_take_a_key_have_accounts() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    assert!(accounts.add(&vault, Provider::Ollama, "Work", "x").is_err());
    assert!(accounts.add(&vault, Provider::Gemini, "Work", "x").is_err());
    assert!(accounts.add(&vault, Provider::Claude, "Work", "x").is_err());
}

#[test]
fn saving_a_key_from_the_models_page_replaces_the_one_in_use() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());

    // With no account yet, it makes the first one.
    accounts
        .save_in_use(&vault, Provider::OpenRouter, "sk-a")
        .unwrap();
    let book = accounts.book(&vault, Provider::OpenRouter);
    assert_eq!(book.accounts.len(), 1);
    assert_eq!(
        in_use(&vault, Provider::OpenRouter).as_deref(),
        Some("sk-a")
    );

    // With one, it replaces that account's key, and it can be switched back to.
    accounts
        .save_in_use(&vault, Provider::OpenRouter, "sk-b")
        .unwrap();
    assert_eq!(
        accounts.book(&vault, Provider::OpenRouter).accounts.len(),
        1
    );
    assert_eq!(
        in_use(&vault, Provider::OpenRouter).as_deref(),
        Some("sk-b")
    );
    let id = accounts.book(&vault, Provider::OpenRouter).accounts[0]
        .id
        .clone();
    let other = accounts
        .add(&vault, Provider::OpenRouter, "Team", "sk-t")
        .unwrap();
    accounts
        .use_account(&vault, Provider::OpenRouter, &other.id)
        .unwrap();
    accounts
        .use_account(&vault, Provider::OpenRouter, &id)
        .unwrap();
    assert_eq!(
        in_use(&vault, Provider::OpenRouter).as_deref(),
        Some("sk-b")
    );
}

#[test]
fn a_key_in_the_environment_is_not_an_account_and_is_left_alone() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    assert!(accounts.book(&vault, Provider::OpenAi).accounts.is_empty());
    let found = find_key_with(&vault, Provider::OpenAi, |name| {
        (name == "OPENAI_API_KEY").then(|| "env-key".to_string())
    })
    .unwrap();
    assert_eq!(found, ("env-key".to_string(), KeySource::Environment));
}

#[test]
fn the_list_is_remembered_between_launches_and_holds_no_keys() {
    let (dir, vault) = (folder(), Store::default());
    {
        let accounts = ProviderAccounts::new(dir.path());
        accounts
            .add(&vault, Provider::OpenAi, "Work", "sk-secret-1")
            .unwrap();
        accounts
            .add(&vault, Provider::OpenAi, "Personal", "sk-secret-2")
            .unwrap();
    }
    let again = ProviderAccounts::new(dir.path());
    let book = again.book(&vault, Provider::OpenAi);
    assert_eq!(
        book.accounts
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>(),
        ["Work", "Personal"]
    );
    for entry in std::fs::read_dir(dir.path()).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap_or_default();
        assert!(!text.contains("sk-secret"), "a key was written to a file");
    }
}

#[test]
fn using_an_account_that_does_not_exist_says_so() {
    let (dir, vault) = (folder(), Store::default());
    let accounts = ProviderAccounts::new(dir.path());
    assert!(accounts
        .use_account(&vault, Provider::OpenAi, "nope")
        .is_err());
    assert!(accounts.remove(&vault, Provider::OpenAi, "nope").is_err());
}
