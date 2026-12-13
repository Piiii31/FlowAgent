//! Which GitHub token is used. The keychain itself is not touched here: tests
//! must not write into the credential store of the machine they run on.

use flow_app::{choose_token, clean_token};

fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

#[test]
fn the_environment_wins_over_the_stored_token() {
    assert_eq!(
        choose_token(some("from-env"), some("stored")),
        some("from-env")
    );
}

#[test]
fn the_stored_token_is_used_without_an_environment_one() {
    assert_eq!(choose_token(None, some("stored")), some("stored"));
}

#[test]
fn an_empty_token_counts_as_none() {
    assert_eq!(choose_token(some(""), some("stored")), some("stored"));
    assert_eq!(choose_token(some("  "), None), None);
    assert_eq!(choose_token(None, some("")), None);
}

#[test]
fn a_pasted_token_loses_the_space_around_it() {
    assert_eq!(clean_token(Some("  ghp_abc123\n")), Ok(some("ghp_abc123")));
}

#[test]
fn nothing_means_forget_the_token() {
    assert_eq!(clean_token(None), Ok(None));
    assert_eq!(clean_token(Some("   ")), Ok(None));
}

#[test]
fn something_that_cannot_be_a_token_is_refused() {
    // A space or a line break inside would break the request header, and
    // usually means more than the token was copied.
    assert!(clean_token(Some("token: ghp_abc")).is_err());
    assert!(clean_token(Some("ghp_abc\nghp_def")).is_err());
    assert!(clean_token(Some("ghp_é")).is_err());
}
