//! Flows the person starred, kept inside the app: one file for each, named after
//! the flow, so a favorite stays when the file it came from is moved or deleted.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use flow_core::{is_device_name, to_markdown, Flow, Graph, NodeKind};
use serde::Serialize;

use crate::document::read_flow;

/// The longest file name, in letters.
const LONGEST: usize = 60;

/// One favorite, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Favorite {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Every step, those inside a loop too.
    pub steps: usize,
    /// When it was last kept, in seconds since 1970.
    pub saved: u64,
}

/// The file name for a flow's name: lower case words joined by dashes.
pub fn id_for(name: &str) -> String {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mut id: String = words.join("-").chars().take(LONGEST).collect();
    id = id.trim_end_matches('-').to_string();
    if id.is_empty() {
        id = "flow".into();
    }
    if is_device_name(&id) {
        id = format!("flow-{id}");
    }
    id
}

/// Whether this could be a name made by `id_for`. The window sends these back, so
/// nothing else may reach the folder.
fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= LONGEST
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id == id.to_lowercase()
        && id.chars().all(|c| c.is_alphanumeric() || c == '-')
        && !is_device_name(id)
}

fn count(graph: &Graph) -> usize {
    graph
        .nodes
        .iter()
        .map(|node| {
            1 + match &node.kind {
                NodeKind::Loop(looped) => count(&looped.body),
                NodeKind::Flow(step) => count(&step.body),
                _ => 0,
            }
        })
        .sum()
}

pub struct Favorites {
    dir: PathBuf,
}

impl Favorites {
    pub fn new(data_dir: &Path) -> Self {
        Favorites {
            dir: data_dir.join("favorites"),
        }
    }

    fn file(&self, id: &str) -> Result<PathBuf, String> {
        match is_id(id) {
            true => Ok(self.dir.join(format!("{id}.md"))),
            false => Err("That is not one of your favorites.".into()),
        }
    }

    fn view(id: String, path: &Path, flow: &Flow) -> Favorite {
        let saved = fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs());
        Favorite {
            id,
            name: flow.meta.name.clone(),
            description: flow.meta.description.clone(),
            steps: count(&flow.graph),
            saved,
        }
    }

    /// Newest first. A file that is not a flow is left out.
    pub fn list(&self) -> Vec<Favorite> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut found: Vec<Favorite> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                let id = path.file_stem()?.to_str()?.to_string();
                if path.extension()?.to_str()? != "md" || !is_id(&id) {
                    return None;
                }
                let flow = read_flow(&path).ok()?;
                Some(Self::view(id, &path, &flow))
            })
            .collect();
        found.sort_by(|a, b| b.saved.cmp(&a.saved).then_with(|| a.name.cmp(&b.name)));
        found
    }

    /// Keeps the flow. One with the same name is replaced.
    pub fn add(&self, flow: &Flow) -> Result<Favorite, String> {
        let id = id_for(&flow.meta.name);
        let path = self.file(&id)?;
        let text = to_markdown(flow).map_err(|e| e.to_string())?;
        fs::create_dir_all(&self.dir).map_err(|e| format!("cannot keep the favorite: {e}"))?;
        // Written whole or not at all.
        let draft = self.dir.join(format!("{id}.md.new"));
        fs::write(&draft, text).map_err(|e| format!("cannot keep the favorite: {e}"))?;
        fs::rename(&draft, &path).map_err(|e| format!("cannot keep the favorite: {e}"))?;
        Ok(Self::view(id, &path, flow))
    }

    pub fn load(&self, id: &str) -> Result<Flow, String> {
        read_flow(&self.file(id)?)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        fs::remove_file(self.file(id)?).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => "There is no such favorite.".to_string(),
            _ => format!("cannot remove the favorite: {e}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flow_core::parse;

    fn flow(name: &str, about: &str) -> Flow {
        parse(&format!(
            "---\nflowagent: 1\nname: {name}\ndescription: {about}\n---\n# {name}\nText.\n\n```flow\n\
             nodes:\n  - {{ id: write, type: agent, prompt: \"Write it\" }}\n  - {{ id: check, type: agent, prompt: \"Check {{{{write.output}}}}\" }}\nedges:\n  - write -> check\n```\n"
        ))
        .unwrap()
    }

    #[test]
    fn a_name_becomes_a_plain_file_name() {
        assert_eq!(id_for("Weekly update"), "weekly-update");
        assert_eq!(id_for("  A/B: C?! "), "a-b-c");
        assert_eq!(id_for("Été au café"), "été-au-café");
        assert_eq!(id_for("***"), "flow");
        assert_eq!(id_for("CON"), "flow-con");
        assert!(id_for(&"x".repeat(300)).len() <= 80);
    }

    #[test]
    fn a_flow_is_kept_listed_opened_and_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let favorites = Favorites::new(dir.path());
        assert!(favorites.list().is_empty());

        let kept = favorites
            .add(&flow("Weekly update", "Turns notes into an update."))
            .unwrap();
        assert_eq!(kept.id, "weekly-update");
        assert_eq!(kept.steps, 2);
        let listed = favorites.list();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Weekly update");
        assert_eq!(listed[0].description, "Turns notes into an update.");

        let opened = favorites.load("weekly-update").unwrap();
        assert_eq!(opened.meta.name, "Weekly update");
        assert_eq!(opened.graph.nodes.len(), 2);

        favorites.remove("weekly-update").unwrap();
        assert!(favorites.list().is_empty());
        assert!(favorites.load("weekly-update").is_err());
    }

    #[test]
    fn the_same_name_updates_instead_of_adding() {
        let dir = tempfile::tempdir().unwrap();
        let favorites = Favorites::new(dir.path());
        favorites.add(&flow("Report", "First.")).unwrap();
        favorites.add(&flow("Report", "Second.")).unwrap();
        let listed = favorites.list();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].description, "Second.");
    }

    #[test]
    fn a_name_the_window_made_up_cannot_reach_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let favorites = Favorites::new(dir.path());
        favorites.add(&flow("Ok", "x")).unwrap();
        for bad in [
            "../history",
            "a/b",
            "a\\b",
            "",
            "..",
            ".hidden",
            "CON",
            "x.md",
            "has space",
        ] {
            assert!(favorites.load(bad).is_err(), "{bad}");
            assert!(favorites.remove(bad).is_err(), "{bad}");
        }
        assert_eq!(favorites.list().len(), 1);
    }

    #[test]
    fn a_file_that_is_not_a_flow_is_left_out_of_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let favorites = Favorites::new(dir.path());
        favorites.add(&flow("Good", "x")).unwrap();
        std::fs::write(dir.path().join("favorites").join("broken.md"), "not a flow").unwrap();
        std::fs::write(dir.path().join("favorites").join("notes.txt"), "x").unwrap();
        let names: Vec<String> = favorites.list().into_iter().map(|f| f.name).collect();
        assert_eq!(names, vec!["Good".to_string()]);
    }

    #[test]
    fn steps_inside_a_loop_are_counted() {
        let looped = parse(
            "---\nflowagent: 1\nname: L\n---\n# L\n\n```flow\nnodes:\n  - id: again\n    type: loop\n    max_iterations: 2\n    until: \"good\"\n    body:\n      nodes:\n        - { id: a, type: agent, prompt: \"x\" }\n        - { id: b, type: agent, prompt: \"y\" }\n      edges:\n        - a -> b\nedges: []\n```\n",
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Favorites::new(dir.path()).add(&looped).unwrap().steps, 3);
    }

    #[test]
    fn steps_inside_a_flow_step_are_counted() {
        let grouped = parse(
            "---\nflowagent: 1\nname: G\n---\n# G\n\n```flow\nnodes:\n  - id: g\n    type: flow\n    body:\n      nodes:\n        - { id: a, type: agent, prompt: \"x\" }\n        - { id: b, type: agent, prompt: \"y\" }\n      edges:\n        - a -> b\nedges: []\n```\n",
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Favorites::new(dir.path()).add(&grouped).unwrap().steps, 3);
    }
}
