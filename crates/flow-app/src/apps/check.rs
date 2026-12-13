//! What is looked at before an app is given to the person: its files, and what
//! the trial window saw. Each problem is worded so that Claude can act on it.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::buttons::buttons_in;
use super::db::NOT_CHANGED;
use super::net::{is_site, MOST_SITES};
use super::serve::content_type;
use super::tools::actions_of;

const MOST_FILES: usize = 100;
const LARGEST_FILE: u64 = 2 * 1024 * 1024;
const LARGEST_APP: u64 = 8 * 1024 * 1024;
const DEEPEST: usize = 6;
const LONGEST_NAME: usize = 60;
const LONGEST_ABOUT: usize = 300;
const MOST_PROBLEMS: usize = 20;

/// What is wrong with the files of the app in `folder`, which holds `app.json`
/// and `files/`.
pub fn check_files(folder: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    manifest(&folder.join("app.json"), &mut problems);
    let files = folder.join("files");
    if !files.join("index.html").is_file() {
        problems.push("files/index.html is missing".into());
    }
    let tests = fs::read_to_string(files.join("tests.js")).unwrap_or_default();
    if !tests.contains("test(") {
        problems.push("files/tests.js is missing or has no test() in it".into());
    }
    let mut tally = Tally::default();
    walk(&files, "files", 0, &mut tally, &mut problems);
    problems.extend(actions_of(folder).1);
    if tally.count > MOST_FILES {
        problems.push(format!("there are more than {MOST_FILES} files"));
    }
    if tally.size > LARGEST_APP {
        problems.push("all files together are larger than 8 MB".into());
    }
    problems.truncate(MOST_PROBLEMS);
    problems
}

fn manifest(file: &Path, problems: &mut Vec<String>) {
    let said = fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    let Some(Value::Object(said)) = said else {
        problems.push("app.json is missing or is not a JSON object".into());
        return;
    };
    let name = said
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        problems.push("app.json needs a \"name\" of 1 to 60 characters".into());
    }
    match said.get("description") {
        None => {}
        Some(Value::String(about)) if about.chars().count() <= LONGEST_ABOUT => {}
        _ => problems.push("the \"description\" in app.json must be a short text".into()),
    }
    let sites = match said.get("sites") {
        None => true,
        Some(Value::Array(sites)) => {
            sites.len() <= MOST_SITES && sites.iter().all(|s| s.as_str().is_some_and(is_site))
        }
        Some(_) => false,
    };
    if !sites {
        problems.push(
            "\"sites\" in app.json must be a list of at most 10 host names such as \
             \"api.example.com\": no https://, no path, no port and no number address"
                .into(),
        );
    }
    if said
        .get("buttons")
        .is_some_and(|listed| buttons_in(listed).is_none())
    {
        problems.push(
            "\"buttons\" in app.json must be a list of at most 5 buttons, each with a \"name\" \
             of 1 to 40 characters that no other has, and optionally an \"about\" of at most 200"
                .into(),
        );
    }
}

#[derive(Default)]
struct Tally {
    count: usize,
    size: u64,
}

fn walk(dir: &Path, shown: &str, depth: usize, tally: &mut Tally, problems: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if tally.count > MOST_FILES {
            return;
        }
        let shown = format!("{shown}/{}", entry.file_name().to_string_lossy());
        // Says what the entry itself is, not what a link leads to.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            problems.push(format!("{shown} is a link; an app holds only files"));
        } else if kind.is_dir() {
            if depth == DEEPEST {
                problems.push(format!("{shown} is nested too deeply"));
            } else {
                walk(&entry.path(), &shown, depth + 1, tally, problems);
            }
        } else {
            tally.count += 1;
            one(&entry.path(), &shown, tally, problems);
        }
    }
}

fn one(path: &Path, shown: &str, tally: &mut Tally, problems: &mut Vec<String>) {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let Some(kind) = content_type(extension) else {
        problems.push(format!("{shown} is not a kind of file an app can have"));
        return;
    };
    let size = fs::metadata(path).map_or(0, |meta| meta.len());
    tally.size += size;
    if size > LARGEST_FILE {
        problems.push(format!("{shown} is larger than 2 MB"));
        return;
    }
    let runs = ["text/html", "text/javascript", "text/css", "image/svg"];
    if runs.iter().any(|start| kind.starts_with(start))
        && fs::read_to_string(path).is_ok_and(|text| links_outside(&text))
    {
        problems.push(format!(
            "{shown} links to an outside address, but the app has no internet"
        ));
    }
}

/// Whether the page would load or open something from outside. A web address
/// in words is fine; the box stops whatever this misses.
fn links_outside(text: &str) -> bool {
    const ASSIGNED: [&str; 5] = ["src", "srcset", "href", "poster", "action"];
    const NAMED: [&str; 4] = ["url(", "import", "from", "fetch("];
    let text = text.to_ascii_lowercase();
    let outside = |rest: &str| {
        let rest = rest
            .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '('));
        ["http:", "https:", "//"]
            .iter()
            .any(|start| rest.starts_with(start))
    };
    let after = |word: &str| {
        text.match_indices(word)
            .map(|(at, found)| &text[at + found.len()..])
            .collect::<Vec<_>>()
    };
    ASSIGNED.iter().any(|word| {
        after(word)
            .into_iter()
            .any(|rest| rest.trim_start().strip_prefix('=').is_some_and(outside))
    }) || NAMED
        .iter()
        .any(|word| after(word).into_iter().any(outside))
}

/// What the trial window's report says is wrong.
pub fn trial_problems(report: &str) -> Vec<String> {
    seen_in(report, true)
}

pub(super) fn seen_in(report: &str, tests_expected: bool) -> Vec<String> {
    let report: Value = serde_json::from_str(report).unwrap_or(Value::Null);
    if report["reported"] != true || !report["page"].is_object() {
        return vec![
            "the app did not finish starting in the trial window, or froze; look for an endless \
             loop or an error while it loads"
                .into(),
        ];
    }
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let said = |value: &Value| value.as_str().unwrap_or("?").to_string();
    let mut problems: Vec<String> = list(&report["page"]["errors"])
        .iter()
        .map(|error| format!("error in the app: {}", said(error)))
        .collect();
    let tests = list(&report["page"]["tests"]);
    problems.extend(tests.iter().filter(|test| test["ok"] != true).map(|test| {
        format!(
            "the test \"{}\" failed: {}",
            said(&test["name"]),
            said(&test["error"])
        )
    }));
    if tests_expected && tests.is_empty() {
        problems.push("the trial ran no test: files/tests.js must define one with test()".into());
    }
    let refused: Vec<String> = list(&report["refused"])
        .iter()
        .map(said)
        // A step that failed is noted by the host, and the page often says it too.
        .filter(|refused| {
            let told = |why: &str| problems.iter().any(|problem| problem.contains(why));
            !refused.strip_prefix(NOT_CHANGED).is_some_and(told)
        })
        .map(|refused| format!("in the trial window: {refused}"))
        .collect();
    problems.extend(refused);
    problems.truncate(MOST_PROBLEMS);
    problems
}
