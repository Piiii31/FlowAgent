//! Commands that only look or check. In Auto, a model that has no safety check of its
//! own, such as Claude Code's, may run these without asking. Anything that installs,
//! deletes, sends or leaves the folder is still the person's to allow.
//!
//! The list is short and exact on purpose. A command that joins another, redirects
//! into a file, or reads a variable is not on it, whatever it starts with.

/// Characters that join one command to another, send output to a file, or expand
/// into something else. A command with any of them is more than one thing.
const JOINS: &[char] = &[';', '&', '|', '>', '<', '`', '$', '%', '\n', '\r', '\0'];

/// Whether this one command only looks at the folder or checks it.
pub fn safe_command(command: &str) -> bool {
    let command = command.trim();
    if command.is_empty() || command.contains(JOINS) {
        return false;
    }
    let words: Vec<String> = command.split_whitespace().map(str::to_lowercase).collect();
    let (program, rest) = (words[0].as_str(), &words[1..]);
    // A program named by a path is not one of these.
    if program.contains(['/', '\\']) || rest.iter().any(|word| leaves_the_folder(word)) {
        return false;
    }
    let program = program.strip_suffix(".exe").unwrap_or(program);
    let first = rest.first().map(String::as_str);
    let second = rest.get(1).map(String::as_str);
    match program {
        "echo" | "ls" | "dir" | "pwd" | "cat" | "type" | "head" | "tail" | "wc" | "pytest" => true,
        "git" => matches!(
            first,
            Some("status" | "log" | "diff" | "show" | "rev-parse" | "ls-files")
        ),
        "cargo" => matches!(first, Some("check" | "test" | "build" | "clippy" | "doc")),
        "go" => matches!(first, Some("test" | "build" | "vet")),
        "npm" => match first {
            Some("test" | "ls") => true,
            Some("run") => matches!(second, Some("test" | "build" | "lint" | "typecheck")),
            _ => false,
        },
        "npx" => match first {
            Some("tsc") => rest.iter().any(|word| word == "--noemit"),
            Some("vitest") => second == Some("run"),
            _ => false,
        },
        "node" | "python" | "python3" => {
            rest.len() == 1 && matches!(first, Some("--version" | "-v"))
        }
        _ => false,
    }
}

/// Whether a word points outside the working folder: an absolute path, a drive,
/// the home folder, or a step up.
fn leaves_the_folder(word: &str) -> bool {
    let bytes = word.as_bytes();
    word.starts_with(['/', '\\', '~'])
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || word.split(['/', '\\']).any(|part| part == "..")
}
