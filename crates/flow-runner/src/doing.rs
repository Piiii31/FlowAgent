//! What to show on a running step for each thing Claude does. It names files and
//! sites, never a command, a search or anything else that was passed to a tool.

use serde_json::Value;

use crate::skills::PLUGIN_NAME;

/// `None` for what a person does not need to see.
pub fn doing_now(tool: &str, input: &Value) -> Option<String> {
    if let Some(rest) = tool.strip_prefix("mcp__") {
        return Some(match rest.split("__").next()? {
            "claude-in-chrome" => "Working in your Chrome".into(),
            server => format!("Using {server}"),
        });
    }
    let file = |verb: &str| {
        let path = input["file_path"]
            .as_str()
            .or_else(|| input["notebook_path"].as_str());
        let name = path
            .and_then(|path| path.rsplit(['/', '\\']).next())
            .filter(|name| !name.is_empty());
        format!("{verb} {}", name.unwrap_or("a file"))
    };
    Some(match tool {
        "Read" => file("Reading"),
        "Write" => file("Writing"),
        "Edit" | "MultiEdit" | "NotebookEdit" => file("Changing"),
        "Glob" => "Looking for files".into(),
        "Grep" => "Searching in files".into(),
        "Bash" | "PowerShell" => "Running a command".into(),
        "WebSearch" => "Searching the web".into(),
        "WebFetch" => match input["url"].as_str().and_then(host) {
            Some(host) => format!("Reading a page on {host}"),
            None => "Reading a web page".into(),
        },
        "Skill" => match input["skill"].as_str() {
            Some(name) => {
                let ours = format!("{PLUGIN_NAME}:");
                format!(
                    "Using the skill {}",
                    name.strip_prefix(&ours).unwrap_or(name)
                )
            }
            None => "Using a skill".into(),
        },
        "Agent" | "Task" => "Starting a helper".into(),
        _ => return None,
    })
}

/// The file a tool call writes or changes.
pub(crate) fn written_by(tool: &str, input: &Value) -> Option<String> {
    if !matches!(tool, "Write" | "Edit" | "MultiEdit" | "NotebookEdit") {
        return None;
    }
    let path = input["file_path"]
        .as_str()
        .or_else(|| input["notebook_path"].as_str())?;
    (!path.is_empty()).then(|| path.to_string())
}

/// The site of a web address, without the name, password, port or path in it.
fn host(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?.split(':').next()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    (host.contains('.') && host.chars().all(plain)).then_some(host)
}
