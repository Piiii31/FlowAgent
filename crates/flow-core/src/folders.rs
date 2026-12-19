//! The folders a step says it writes, so that two never write the same place at once.

/// A folder inside the project, as `writes` names it: relative, with `/`, and without `..`.
/// `.` is the whole project.
pub fn project_folder(path: &str) -> Result<String, String> {
    let bad = || format!("`{path}` is not a folder inside the project");
    let slashed = path.trim().replace('\\', "/");
    if slashed.is_empty() || slashed.starts_with('/') || slashed.contains(':') {
        return Err(bad());
    }
    let parts: Vec<&str> = slashed
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    if parts.contains(&"..") {
        return Err(bad());
    }
    Ok(if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    })
}

/// Whether one folder is the other or inside it. Letter case is not told apart, as Windows
/// and macOS do not.
fn holds(outer: &str, inner: &str) -> bool {
    let (outer, inner) = (outer.to_lowercase(), inner.to_lowercase());
    outer == "."
        || inner == outer
        || inner
            .strip_prefix(&outer)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether two lists of folders name any place in common. Each is as [`project_folder`]
/// gives it.
pub fn folders_meet(one: &[String], other: &[String]) -> bool {
    one.iter()
        .any(|a| other.iter().any(|b| holds(a, b) || holds(b, a)))
}
