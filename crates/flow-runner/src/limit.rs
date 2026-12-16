//! A step that stops because the account's allowance ran out, or because the
//! service is too busy. It is not a failure of the step: what the step did so far
//! is worth keeping, so the run pauses and a person (or a rule) says what next.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::engine::EngineError;
use crate::events::NodeResult;

/// When Claude does not say when the limit lifts, look again after this long.
pub const DEFAULT_WAIT: Duration = Duration::from_secs(5 * 60);
/// Waiting to the second would try a moment too early.
const MARGIN: Duration = Duration::from_secs(5);

/// Words in Claude's error text that mean "not now" rather than "not possible".
/// The exact message was never recorded, so this is deliberately wide.
const PHRASES: [&str; 11] = [
    "hit your limit",
    "usage limit",
    "limit reached",
    "reached your limit",
    "rate limit",
    "rate_limit",
    "too many requests",
    "overloaded",
    "out of extra usage",
    "quota",
    "429",
];

/// What a `rate_limit_event` line said.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimit {
    /// The allowance is used up, as opposed to a warning that it is running low.
    pub rejected: bool,
    /// Unix seconds.
    pub resets_at: Option<u64>,
}

/// What a step had cost when it reached a spending limit, in dollars.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Spend {
    pub spent: f64,
    pub cap: f64,
}

/// A stop that will pass.
#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    /// Unix seconds when it lifts, if anything said.
    pub resets_at: Option<u64>,
    /// Claude's own words, or what the process printed.
    pub reason: String,
    /// Set when the stop is a spending limit, not an account's: only a person can
    /// lift it, by allowing more.
    pub spend: Option<Spend>,
}

/// Whether a finished call stopped on a limit. `seen` is the last rate limit
/// report the call itself made.
pub fn of_result(result: &NodeResult, seen: Option<RateLimit>) -> Option<Limit> {
    if !result.is_error {
        return None;
    }
    let told = seen.filter(|s| s.rejected);
    if told.is_none() && !says_limit(&result.text) {
        return None;
    }
    Some(Limit {
        resets_at: told
            .and_then(|s| s.resets_at)
            .or_else(|| stamp_in(&result.text)),
        reason: reason(&result.text, "the account's limit was reached"),
        spend: None,
    })
}

/// Whether Claude Code ended without a result because of a limit.
pub fn of_error(error: &EngineError) -> Option<Limit> {
    match error {
        EngineError::NoResult { stderr, .. } if says_limit(stderr) => Some(Limit {
            resets_at: stamp_in(stderr),
            reason: reason(stderr, "the service is too busy"),
            spend: None,
        }),
        _ => None,
    }
}

fn says_limit(text: &str) -> bool {
    let text = text.to_lowercase();
    PHRASES.iter().any(|phrase| text.contains(phrase))
}

/// Older Claude Code versions end the text with `|<unix seconds>`.
fn stamp_in(text: &str) -> Option<u64> {
    let (_, after) = text.rsplit_once('|')?;
    let digits: String = after
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    // Ten digits: seconds since 1970, from about 2001 to 2286.
    (digits.len() == 10).then(|| digits.parse().ok()).flatten()
}

fn reason(text: &str, otherwise: &str) -> String {
    let text = text.trim();
    match text.is_empty() {
        true => otherwise.into(),
        false => text.chars().take(300).collect(),
    }
}

/// How long to wait for a limit to lift.
pub fn wait_for(resets_at: Option<u64>, now: u64) -> Duration {
    match resets_at {
        // Already over: nothing to wait for.
        Some(at) if at <= now => Duration::ZERO,
        Some(at) => Duration::from_secs(at - now) + MARGIN,
        None => DEFAULT_WAIT,
    }
}

/// Seconds since 1970.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Which account the calls from now on are made as.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum AccountChange {
    /// The one in use.
    #[default]
    Keep,
    /// The one Claude Code uses without being told which.
    Own,
    /// The one whose sign-in is kept in this configuration folder.
    Folder(PathBuf),
}

/// Another account, or another model, to carry on with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Switch {
    pub account: AccountChange,
    /// The model to use in place of the one that ran out.
    pub model: Option<String>,
}

/// What to do about a limit.
#[derive(Debug, Clone, PartialEq)]
pub enum LimitChoice {
    /// Wait until it lifts, then carry on.
    Wait,
    /// Try again right now.
    Now,
    Switch(Switch),
    /// Allow this many dollars more, with another model if one is named. For a
    /// spending limit only.
    Raise {
        usd: f64,
        model: Option<String>,
    },
    /// Give up on the step.
    Stop,
}

/// What a person is told about a paused step.
#[derive(Debug, Clone)]
pub struct Paused {
    pub node: String,
    pub limit: Limit,
    pub model: Option<String>,
}

type Choice = Pin<Box<dyn Future<Output = LimitChoice> + Send>>;

/// Answers a pause. Without one, a limit ends the step as an error.
#[derive(Clone)]
pub struct LimitGate(Arc<dyn Fn(Paused) -> Choice + Send + Sync>);

impl LimitGate {
    pub fn new<F, Fut>(ask: F) -> Self
    where
        F: Fn(Paused) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = LimitChoice> + Send + 'static,
    {
        LimitGate(Arc::new(move |paused| Box::pin(ask(paused))))
    }

    /// For a run nobody watches: waits for limits to lift, up to `cap` in all,
    /// and then gives up on the step.
    pub fn patient(cap: Duration) -> Self {
        let waited = Arc::new(Mutex::new(Duration::ZERO));
        Self::new(move |paused| {
            let waited = waited.clone();
            async move {
                // Nobody is there to say that more money may be spent.
                if paused.limit.spend.is_some() {
                    return LimitChoice::Stop;
                }
                let wait = wait_for(paused.limit.resets_at, unix_now());
                let mut total = waited.lock().unwrap_or_else(|e| e.into_inner());
                if *total + wait > cap {
                    return LimitChoice::Stop;
                }
                *total += wait;
                LimitChoice::Wait
            }
        })
    }

    pub fn ask(&self, paused: Paused) -> Choice {
        (self.0)(paused)
    }
}

impl std::fmt::Debug for LimitGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LimitGate")
    }
}
