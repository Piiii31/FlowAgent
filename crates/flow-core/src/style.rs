//! A card for a kind of step the app does not ship.
//!
//! A flow may carry a few of these, so that whoever opens it sees the same cards,
//! with the same picture and name. A card is plain data: words, a colour and a few
//! lines to draw. It holds no code, no file and no address, and what a step does
//! when it runs is still decided by the step's own settings.

use serde::{Deserialize, Serialize};

use crate::model::EFFORTS;
use crate::names::is_skill_name;
use crate::template::{parts, Part};

/// The most cards one flow may carry.
pub const MAX_STYLES: usize = 24;
pub const MAX_STYLE_NAME: usize = 40;
pub const MAX_STYLE_ABOUT: usize = 140;
pub const MAX_STYLE_PROMPT: usize = 4000;
/// The most lines a picture may be drawn with, and the most letters in one.
pub const MAX_ICON_PATHS: usize = 6;
pub const MAX_ICON_PATH: usize = 600;
/// The most skills one card may name.
const MAX_STYLE_SKILLS: usize = 12;

/// Which list the card is shown in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleGroup {
    #[default]
    Ai,
    Tools,
    Flow,
}

/// The colour behind the picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleTone {
    #[default]
    Rose,
    Lime,
    Amber,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepStyle {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    #[serde(default)]
    pub group: StyleGroup,
    #[serde(default)]
    pub tone: StyleTone,
    /// Lines of an SVG path, drawn one on top of the other in a 24 by 24 box.
    pub icon: Vec<String>,
    /// What a new step made from this card says. `{{previous}}` stands for what
    /// the step before it makes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
}

/// Why one line of a picture cannot be drawn, if it cannot. Only the letters of
/// SVG path data are let through, so nothing else can ride along in it.
pub fn icon_problem(path: &str) -> Option<&'static str> {
    let path = path.trim();
    if path.is_empty() {
        return Some("a picture line is empty");
    }
    if path.chars().count() > MAX_ICON_PATH {
        return Some("a picture line is too long");
    }
    if !path.starts_with(['M', 'm']) {
        return Some("a picture line must start with M");
    }
    let drawn =
        |c: char| c.is_ascii_digit() || " .,-+eE".contains(c) || "MmLlHhVvCcSsQqTtAaZz".contains(c);
    if !path.chars().all(drawn) {
        return Some("a picture line may only hold path letters and numbers");
    }
    None
}

/// Why this card cannot be used, if it cannot.
pub fn style_problem(style: &StepStyle) -> Option<String> {
    let name = style.name.trim();
    if name.is_empty() || name.chars().count() > MAX_STYLE_NAME {
        return Some(format!(
            "the name must be 1 to {MAX_STYLE_NAME} letters long"
        ));
    }
    if name.chars().any(char::is_control) {
        return Some("the name may not hold control characters".into());
    }
    if style.about.chars().count() > MAX_STYLE_ABOUT || style.about.chars().any(char::is_control) {
        return Some(format!(
            "the description may be at most {MAX_STYLE_ABOUT} letters on one line"
        ));
    }
    if style.icon.is_empty() || style.icon.len() > MAX_ICON_PATHS {
        return Some(format!(
            "the picture needs 1 to {MAX_ICON_PATHS} lines to draw"
        ));
    }
    if let Some(why) = style.icon.iter().find_map(|line| icon_problem(line)) {
        return Some(why.into());
    }
    if style.prompt.chars().count() > MAX_STYLE_PROMPT {
        return Some(format!(
            "the starting text may be at most {MAX_STYLE_PROMPT} letters"
        ));
    }
    let stray = parts(&style.prompt)
        .into_iter()
        .find_map(|part| match part {
            Part::Braces { whole, inner } if inner != "previous" => Some(whole),
            _ => None,
        });
    if let Some(whole) = stray {
        return Some(format!(
            "the starting text may only use {{{{previous}}}}, not {whole}"
        ));
    }
    if style
        .effort
        .as_deref()
        .is_some_and(|effort| !EFFORTS.contains(&effort))
    {
        return Some("the effort is not one the app knows".into());
    }
    if style.model.as_deref().is_some_and(|model| {
        model.trim().is_empty()
            || model.chars().count() > 120
            || model.chars().any(char::is_control)
    }) {
        return Some("the model name is not usable".into());
    }
    if style.skills.len() > MAX_STYLE_SKILLS || style.skills.iter().any(|s| !is_skill_name(s)) {
        return Some("a skill name is not usable".into());
    }
    None
}
