//! What the desktop app does that needs no window: history, schedules and
//! creating flows. The command line uses the same code.

pub mod artifact;
mod builtin;
mod chat;
mod claude_status;
mod connectors;
mod create;
mod data;
mod document;
mod favorites;
mod files;
mod finder;
mod github;
mod history;
mod hub;
pub mod install;
mod library;
mod links;
mod models;
pub mod n8n;
mod planner;
mod profiles;
mod provider_accounts;
pub mod providers;
pub mod recovery;
pub mod registry;
mod run;
mod runs;
pub mod saver;
mod schedule;
mod settings;
mod shelf;
mod skills;
mod store;
mod system;
mod templates;
mod token;
pub mod tools;

pub use builtin::{builtin_plugin, handbook, is_builtin_skill};
pub use chat::{Chat, ChatError, ChatMessage, ChatUpdate, Earlier};
pub use claude_status::{
    claude_status, claude_status_as, parse_auth_status, sign_in, ClaudeStatus,
};
pub use connectors::{
    claude_settings_file, filled_connector, keep_connector, needed_keys, parse_connector,
    read_claude_servers, readiness, resolve_connectors, save_keys, servers_of_claude,
    with_saved_keys, ConnectorError, Draft, Keychain, Pasted, Readiness, Secret, Trusted, Vault,
};
pub use create::{
    changed_flow, newly_unlisted, propose, providers_named, unlisted_models, Conversation,
    CreateError, CreateOptions, Need, Proposal, ProposeRequest, ProviderNote, Unlisted,
};
pub use data::data_dir;
pub use document::{pin_skills, problems, read_flow, write_flow};
pub use favorites::{id_for, Favorite, Favorites};
pub use files::{editable, inside, list_folder, make_folder, Entry, FileError};
pub use finder::{add_skills, find_skills, skill_steps, Candidate, Pick, Reader, Search};
pub use flow_agent::AnyEngine;
pub use github::{
    account, gist_file_name, is_github_link, publish_gist, Account, Api, GitHub, Published, Reply,
    TOKEN_PAGE,
};
pub use history::{
    HelperRecord, History, NewRun, NodeRecord, NodeStatus, Recorder, RunRecord, RunStatus, Trigger,
    KEPT_RUNS,
};
pub use hub::{global_skills, project_skills, web_hub};
pub use library::{Library, SavedFlow};
pub use links::is_claude_link;
pub use models::{
    reading_choices, reading_model, reading_without_claude, ModelList, ReadingChoices,
};
pub use planner::{Approved, PlanTurn, PlanView, Planner};
pub use profiles::{Profile, ProfileError, Profiles, OWN_ACCOUNT};
pub use provider_accounts::{Book, ProviderAccount, ProviderAccounts};
pub use run::{run_recorded, run_scheduled, run_scheduled_with, Outcome, CALL_TIMEOUT};
pub use runs::{Runs, Sink, StartRun, Update};
pub use saver::{find_python, python_candidates, Saver, SaverError, SAVER_PIN};
pub use schedule::{NewSchedule, Schedule, ScheduleError, Schedules, When};
pub use settings::{ModelCost, Settings, Spacing, TextSize, Theme};
pub use shelf::Shelf;
pub use skills::available_skills;
pub use store::{install_reviewed, list_repo, review, ListedSkill, Listing, Review, ReviewedSkill};
pub use system::{
    cron_line, crontab_with, crontab_without, launch_agent, task_xml, Job, Scheduler,
    SystemScheduler,
};
pub use templates::{templates, Template};
pub use token::{choose_token, clean_token, set_token, stored_token};
