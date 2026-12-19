//! The Noon flow format. No I/O and no processes live here.

mod call;
mod command;
mod folders;
mod markdown;
mod model;
mod names;
mod order;
mod style;
mod template;
mod validate;

pub use call::{embed, expand, expand_own, prefixed, workers_of};
pub use command::{
    is_commit, is_repo, judge_setup, run_shape, tool_problem, words, Judged, TOOL_READY,
};
pub use folders::{folders_meet, project_folder};
pub use markdown::{parse, split_brought, to_markdown, ParseError, FILES_MARK};
pub use model::*;
pub use names::{is_device_name, is_skill_name};
pub use order::{layers, Cycle};
pub use style::{
    icon_problem, style_problem, StepStyle, StyleGroup, StyleTone, MAX_ICON_PATH, MAX_ICON_PATHS,
    MAX_STYLES, MAX_STYLE_ABOUT, MAX_STYLE_NAME, MAX_STYLE_PROMPT,
};
pub use template::{refs, render, Ref, TemplateError};
pub use validate::{ancestors, validate, ValidationError};
