//! More than one account for a company that sells its models by key: a person
//! with a work and a personal OpenRouter key can carry on with the other when
//! one runs out.
//!
//! Each account keeps its key in the system keychain, under a name of its own.
//! The key in use is also kept where the rest of the app has always looked for a
//! provider's key (`providers::key_name`), so nothing else had to change to learn
//! about accounts. The list of accounts, with no keys in it, is a file in the
//! app's data folder.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use flow_runner::Provider;
use serde::{Deserialize, Serialize};

use crate::providers::{check_key, key_name};
use crate::Vault;

const FILE: &str = "provider-accounts.json";
const LONGEST_NAME: usize = 40;
/// What a key saved before there were accounts is called.
const MAIN: &str = "Main";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccount {
    /// Letters, digits and dashes.
    pub id: String,
    pub name: String,
}

/// The accounts of one provider, and which one is in use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub active: Option<String>,
    pub accounts: Vec<ProviderAccount>,
}

/// The accounts of every provider, by the provider's id.
type Books = BTreeMap<String, Book>;

pub struct ProviderAccounts {
    file: PathBuf,
}

/// Where one account's own key is kept.
fn slot(provider: Provider, id: &str) -> String {
    format!("{}#{id}", key_name(provider))
}

fn only_keyed(provider: Provider) -> Result<(), String> {
    match provider.needs_key() {
        true => Ok(()),
        false => Err("That one has no key, so it has no accounts here.".into()),
    }
}

fn io_say(e: io::Error) -> String {
    format!("The accounts could not be saved: {e}")
}

fn has(vault: &dyn Vault, name: &str) -> bool {
    vault.get(name).is_some_and(|key| !key.trim().is_empty())
}

impl ProviderAccounts {
    pub fn new(data_dir: &Path) -> Self {
        ProviderAccounts {
            file: data_dir.join(FILE),
        }
    }

    fn load(&self) -> Books {
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, books: &Books) -> Result<(), String> {
        let part = self.file.with_extension("part");
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(io_say)?;
        }
        let text = serde_json::to_vec_pretty(books).map_err(|e| io_say(io::Error::other(e)))?;
        std::fs::write(&part, text).map_err(io_say)?;
        std::fs::rename(part, &self.file).map_err(io_say)
    }

    /// The accounts of a provider. A key saved before there were accounts is the
    /// account called Main.
    pub fn book(&self, vault: &dyn Vault, provider: Provider) -> Book {
        let mut books = self.load();
        match books.remove(provider.id()) {
            Some(book) if !book.accounts.is_empty() => book,
            _ if provider.needs_key() && has(vault, &key_name(provider)) => Book {
                active: Some(slug(MAIN)),
                accounts: vec![ProviderAccount {
                    id: slug(MAIN),
                    name: MAIN.into(),
                }],
            },
            _ => Book::default(),
        }
    }

    /// Writes a key saved before there were accounts down as the account Main, so
    /// it has a place of its own to come back to.
    fn settle(
        &self,
        vault: &dyn Vault,
        books: &mut Books,
        provider: Provider,
    ) -> Result<(), String> {
        let stored = books
            .get(provider.id())
            .is_some_and(|b| !b.accounts.is_empty());
        if stored {
            return Ok(());
        }
        let book = self.book(vault, provider);
        if let Some(id) = &book.active {
            let key = vault.get(&key_name(provider)).unwrap_or_default();
            vault.set(&slot(provider, id), &key)?;
        }
        if !book.accounts.is_empty() {
            books.insert(provider.id().into(), book);
        }
        Ok(())
    }

    /// Makes an account and keeps its key. The first one is put in use; later ones
    /// wait until they are chosen.
    pub fn add(
        &self,
        vault: &dyn Vault,
        provider: Provider,
        name: &str,
        key: &str,
    ) -> Result<ProviderAccount, String> {
        only_keyed(provider)?;
        let name: String = name.trim().chars().take(LONGEST_NAME).collect();
        let name = name.trim().to_string();
        if name.is_empty() {
            return Err("Give the account a name.".into());
        }
        let key = check_key(key)?;
        let mut books = self.load();
        self.settle(vault, &mut books, provider)?;
        let book = books.entry(provider.id().into()).or_default();
        let base = match slug(&name) {
            slug if slug.is_empty() => "account".to_string(),
            slug => slug,
        };
        let mut id = base.clone();
        let mut number = 1;
        while book.accounts.iter().any(|a| a.id == id) {
            number += 1;
            id = format!("{base}-{number}");
        }
        vault.set(&slot(provider, &id), key)?;
        let account = ProviderAccount { id, name };
        book.accounts.push(account.clone());
        if book.active.is_none() {
            book.active = Some(account.id.clone());
            vault.set(&key_name(provider), key)?;
        }
        self.save(&books)?;
        Ok(account)
    }

    /// Makes an account the one in use: its key is the one the app sends from now on.
    pub fn use_account(
        &self,
        vault: &dyn Vault,
        provider: Provider,
        id: &str,
    ) -> Result<(), String> {
        only_keyed(provider)?;
        let mut books = self.load();
        self.settle(vault, &mut books, provider)?;
        let book = books
            .get_mut(provider.id())
            .filter(|b| b.accounts.iter().any(|a| a.id == id));
        let Some(book) = book else {
            return Err("There is no such account.".into());
        };
        let key = vault
            .get(&slot(provider, id))
            .filter(|key| !key.trim().is_empty())
            .ok_or("That account has no key saved. Add it again.")?;
        vault.set(&key_name(provider), &key)?;
        book.active = Some(id.into());
        self.save(&books)
    }

    /// Forgets an account and its key. If it was in use, the next one is, and if it
    /// was the last, the provider has no key.
    pub fn remove(&self, vault: &dyn Vault, provider: Provider, id: &str) -> Result<(), String> {
        only_keyed(provider)?;
        let mut books = self.load();
        self.settle(vault, &mut books, provider)?;
        let Some(book) = books
            .get_mut(provider.id())
            .filter(|b| b.accounts.iter().any(|a| a.id == id))
        else {
            return Err("There is no such account.".into());
        };
        book.accounts.retain(|a| a.id != id);
        vault.delete(&slot(provider, id))?;
        if book.active.as_deref() == Some(id) {
            match book.accounts.first().map(|a| a.id.clone()) {
                Some(next) => {
                    let key = vault.get(&slot(provider, &next)).unwrap_or_default();
                    vault.set(&key_name(provider), &key)?;
                    book.active = Some(next);
                }
                None => {
                    vault.delete(&key_name(provider))?;
                    book.active = None;
                }
            }
        }
        if book.accounts.is_empty() {
            books.remove(provider.id());
        }
        self.save(&books)
    }

    /// What the key box on the models page does: it replaces the key of the account
    /// in use, or makes the first account when there is none.
    pub fn save_in_use(
        &self,
        vault: &dyn Vault,
        provider: Provider,
        key: &str,
    ) -> Result<(), String> {
        only_keyed(provider)?;
        let key = check_key(key)?;
        let book = self.book(vault, provider);
        let Some(id) = book.active else {
            return self.add(vault, provider, MAIN, key).map(|_| ());
        };
        let mut books = self.load();
        self.settle(vault, &mut books, provider)?;
        vault.set(&slot(provider, &id), key)?;
        vault.set(&key_name(provider), key)?;
        self.save(&books)
    }

    /// What the remove button on the models page does: forgets the account in use.
    pub fn clear_in_use(&self, vault: &dyn Vault, provider: Provider) -> Result<(), String> {
        only_keyed(provider)?;
        match self.book(vault, provider).active {
            Some(id) => self.remove(vault, provider, &id),
            None => vault.delete(&key_name(provider)),
        }
    }
}

/// Lowercase letters and digits, with single dashes between.
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        match c.is_ascii_alphanumeric() {
            true => slug.push(c.to_ascii_lowercase()),
            false if !slug.ends_with('-') => slug.push('-'),
            false => {}
        }
    }
    slug.trim_matches('-').to_string()
}
