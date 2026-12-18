//! `flowagent import`: n8n workflow files as flows, with a plain report of what
//! was kept, what was said in words, and what was left out.

use std::path::{Path, PathBuf};

use flow_app::n8n::{read_file, Imported};
use flow_app::write_flow;

use crate::printer::clean;
use crate::{FAILED, USAGE};

/// A file name for a flow: lower case words joined by `-`.
fn file_stem(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "workflow".into()
    } else {
        out
    }
}

/// Where each workflow is written. A file name for `out` is used when there is
/// one workflow; otherwise `out` is a folder, which is made if it is not there.
fn targets(out: Option<&Path>, all: &[Imported]) -> Result<Vec<PathBuf>, (u8, String)> {
    let one_file = out
        .filter(|o| all.len() == 1 && o.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")));
    let paths: Vec<PathBuf> = match one_file {
        Some(file) => vec![file.to_path_buf()],
        None => {
            let folder = out.map_or_else(|| PathBuf::from("."), Path::to_path_buf);
            let mut taken: Vec<String> = Vec::new();
            all.iter()
                .map(|imported| {
                    let stem = file_stem(&imported.flow.meta.name);
                    let mut name = stem.clone();
                    let mut n = 2;
                    while taken.contains(&name) {
                        name = format!("{stem}-{n}");
                        n += 1;
                    }
                    taken.push(name.clone());
                    folder.join(format!("{name}.md"))
                })
                .collect()
        }
    };
    if let Some(existing) = paths.iter().find(|p| p.exists()) {
        return Err((
            USAGE,
            format!(
                "{} already exists. Pick another place with -o, or move the file away.",
                existing.display()
            ),
        ));
    }
    Ok(paths)
}

pub fn execute(files: &[PathBuf], out: Option<&Path>) -> Result<(), (u8, String)> {
    let mut all: Vec<Imported> = Vec::new();
    for file in files {
        all.extend(read_file(file).map_err(|e| (USAGE, e.to_string()))?);
    }
    let paths = targets(out, &all)?;
    if let Some(parent) = paths.first().and_then(|p| p.parent()) {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| (FAILED, format!("cannot make {}: {e}", parent.display())))?;
        }
    }
    let workdir = std::env::current_dir().unwrap_or_default();
    let mut unchecked = false;
    for (imported, path) in all.iter().zip(&paths) {
        write_flow(path, &imported.flow).map_err(|e| (FAILED, e))?;
        show(imported, path);
        if let Err(e) = flow_runner::check(&imported.flow, &workdir) {
            eprintln!(
                "warning: this flow does not check yet: {}",
                clean(&e.to_string())
            );
            unchecked = true;
        }
    }
    if unchecked {
        return Err((FAILED, "a flow that was written does not check".into()));
    }
    Ok(())
}

fn show(imported: &Imported, path: &Path) {
    let report = &imported.report;
    let name = clean(&imported.flow.meta.name);
    println!(
        "{name}  ({} nodes, {} steps)",
        report.nodes,
        imported.flow.graph.nodes.len()
    );
    println!(
        "  Carried over: {}   Said in words: {}   Left out: {}",
        report.carried.len(),
        report.rewritten.len(),
        report.left_out.len()
    );
    if !imported.needs.is_empty() {
        let list: Vec<String> = imported.needs.iter().map(|n| clean(&n.service)).collect();
        println!("  Needs: {}", list.join(", "));
    }
    if let Some(schedule) = &report.schedule {
        println!("  It ran in n8n: {}", clean(schedule));
    }
    for line in &report.left_out {
        println!("  Left out: {} ({})", clean(&line.node), clean(&line.note));
    }
    for note in &report.notes {
        println!("  Note: {}", clean(note));
    }
    println!("  Saved: {}\n", clean(&path.display().to_string()));
}
