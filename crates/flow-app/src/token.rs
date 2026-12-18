//! The GitHub token, kept in the system keychain. It raises GitHub's limit for
//! skill searches. The app can store it and ask whether there is one, but never
//! reads it back into the window.

use keyring::{Entry, Error};

/// The name the keychain entry was saved under, from before the app was called Noon.
/// Changing it would lose every saved token.
const SERVICE: &str = "FlowAgent";
const ACCOUNT: &str = "github-token";

/// The token to use: `GITHUB_TOKEN` wins over the stored one. An empty one
/// counts as none.
pub fn choose_token(env: Option<String>, stored: Option<String>) -> Option<String> {
    [env, stored]
        .into_iter()
        .flatten()
        .map(|token| token.trim().to_string())
        .find(|token| !token.is_empty())
}

/// What to keep for what was typed or pasted. `None` means forget the token.
pub fn clean_token(typed: Option<&str>) -> Result<Option<String>, String> {
    let token = typed.unwrap_or_default().trim();
    if token.is_empty() {
        return Ok(None);
    }
    if !token.chars().all(|c| c.is_ascii_graphic()) {
        return Err(
            "That does not look like a GitHub token. Copy only the token, which has no spaces."
                .to_string(),
        );
    }
    Ok(Some(token.to_string()))
}

/// Stores the token in the system keychain, or removes it.
pub fn set_token(token: Option<&str>) -> Result<(), String> {
    let token = clean_token(token)?;
    let entry = Entry::new(SERVICE, ACCOUNT).map_err(unavailable)?;
    match token {
        Some(token) => entry.set_password(&token).map_err(unavailable),
        None => match entry.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(unavailable(error)),
        },
    }
}

/// The token in the system keychain, if there is one.
pub fn stored_token() -> Option<String> {
    Entry::new(SERVICE, ACCOUNT).ok()?.get_password().ok()
}

fn unavailable(error: Error) -> String {
    format!("The system keychain could not be used: {error}")
}
