//! Finds, checks and installs Claude Code skills from GitHub.

mod fetch;
mod github;
mod install;
mod scan;

use std::io;

pub use fetch::{Cached, Fetch, Web};
pub use github::{
    parse_source, Hub, RemoteFile, RemoteSkill, RepoHit, RepoLook, SkillFile, SkillFiles, Snapshot,
    Source, OFFICIAL,
};
pub use install::{install, installed, remove, Installed, Origin};
pub use scan::{scan, Report};

#[derive(Debug, thiserror::Error)]
pub enum HubError {
    #[error("`{0}` is not a GitHub repository (use owner/name or its link)")]
    BadSource(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("GitHub's limit for requests is used up; add a GitHub token (GITHUB_TOKEN, or Settings in the app), or wait {0} and try again")]
    RateLimited(String),
    #[error("could not reach GitHub: {0}")]
    Http(String),
    #[error("GitHub answered something unexpected: {0}")]
    BadResponse(String),
    #[error("too large: {0}")]
    TooLarge(String),
    #[error("refusing a file path that could write outside the skill: {0:?}")]
    UnsafePath(String),
    #[error("`{0}` is not a usable skill name")]
    BadName(String),
    #[error("`{0}` is already installed (--force replaces it)")]
    Exists(String),
    #[error("`{0}` was not installed by FlowAgent, so it is left alone")]
    NotOurs(String),
    #[error("{0}")]
    Io(#[from] io::Error),
}
