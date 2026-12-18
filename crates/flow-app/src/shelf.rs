//! The step cards the person has added to their own app: one file in the app's
//! folder. A card comes from a flow somebody shared, or from one the person made
//! with an AI. It is plain data, so adding it runs nothing; it only puts the card
//! in the Add a step list.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use flow_core::{style_problem, StepStyle};
use serde::{Deserialize, Serialize};

/// The most cards kept. Past it the person removes one first.
const MOST: usize = 60;

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    styles: BTreeMap<String, StepStyle>,
}

pub struct Shelf {
    file: PathBuf,
}

/// A name for the shelf: the flow's own, or that with a number when it is taken.
fn free_id(taken: &BTreeMap<String, StepStyle>, wanted: &str) -> String {
    if !taken.contains_key(wanted) {
        return wanted.to_string();
    }
    (2..)
        .map(|n| format!("{wanted}-{n}"))
        .find(|id| !taken.contains_key(id))
        .unwrap_or_else(|| wanted.to_string())
}

fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= 60
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

impl Shelf {
    pub fn new(data_dir: &Path) -> Self {
        Shelf {
            file: data_dir.join("styles.json"),
        }
    }

    /// Every card that can still be used. A card that does not pass the checks, for
    /// instance one from a file edited by hand, is left out.
    pub fn list(&self) -> BTreeMap<String, StepStyle> {
        let stored: Stored = fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        stored
            .styles
            .into_iter()
            .filter(|(id, style)| plain_id(id) && style_problem(style).is_none())
            .collect()
    }

    fn keep(&self, styles: BTreeMap<String, StepStyle>) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&Stored { styles }).map_err(|e| e.to_string())?;
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder).map_err(|e| format!("cannot keep the step cards: {e}"))?;
        }
        // Written whole or not at all.
        let draft = self.file.with_extension("json.new");
        fs::write(&draft, text).map_err(|e| format!("cannot keep the step cards: {e}"))?;
        fs::rename(&draft, &self.file).map_err(|e| format!("cannot keep the step cards: {e}"))
    }

    /// Puts cards on the shelf. One that is already there, with the same words
    /// and picture, is not added again. Returns the names the new ones got.
    pub fn add(&self, cards: &BTreeMap<String, StepStyle>) -> Result<Vec<String>, String> {
        let mut shelf = self.list();
        let mut added = Vec::new();
        for (wanted, card) in cards {
            if !plain_id(wanted) {
                return Err(format!("`{wanted}` is not a usable name for a step card."));
            }
            if let Some(why) = style_problem(card) {
                return Err(format!("The step card `{wanted}` cannot be used: {why}."));
            }
            if shelf.values().any(|kept| kept == card) {
                continue;
            }
            if shelf.len() >= MOST {
                return Err(format!(
                    "You already keep {MOST} step cards. Remove one to make room."
                ));
            }
            let id = free_id(&shelf, wanted);
            shelf.insert(id.clone(), card.clone());
            added.push(id);
        }
        if !added.is_empty() {
            self.keep(shelf)?;
        }
        Ok(added)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let mut shelf = self.list();
        if shelf.remove(id).is_none() {
            return Err("There is no such step card.".into());
        }
        self.keep(shelf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flow_core::{StyleGroup, StyleTone};

    fn card(name: &str) -> StepStyle {
        StepStyle {
            name: name.into(),
            about: String::new(),
            group: StyleGroup::Ai,
            tone: StyleTone::Rose,
            icon: vec!["M4 4h16v16H4z".into()],
            prompt: "Do this:\n{{previous}}".into(),
            model: None,
            effort: None,
            skills: Vec::new(),
        }
    }

    fn cards(items: &[(&str, &str)]) -> BTreeMap<String, StepStyle> {
        items
            .iter()
            .map(|(id, name)| (id.to_string(), card(name)))
            .collect()
    }

    #[test]
    fn cards_are_kept_listed_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = Shelf::new(dir.path());
        assert!(shelf.list().is_empty());
        assert_eq!(
            shelf.add(&cards(&[("poster", "Poster")])).unwrap(),
            ["poster"]
        );
        assert_eq!(shelf.list()["poster"].name, "Poster");
        shelf.remove("poster").unwrap();
        assert!(shelf.list().is_empty());
        assert!(shelf.remove("poster").is_err());
    }

    #[test]
    fn the_same_card_is_not_added_twice_and_a_clash_gets_a_new_name() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = Shelf::new(dir.path());
        shelf.add(&cards(&[("poster", "Poster")])).unwrap();
        assert!(shelf
            .add(&cards(&[("poster", "Poster")]))
            .unwrap()
            .is_empty());
        // Another card that wants the same name is kept beside it.
        assert_eq!(
            shelf.add(&cards(&[("poster", "Banner")])).unwrap(),
            ["poster-2"]
        );
        let kept = shelf.list();
        assert_eq!(kept["poster"].name, "Poster");
        assert_eq!(kept["poster-2"].name, "Banner");
    }

    #[test]
    fn a_card_that_fails_the_checks_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = Shelf::new(dir.path());
        let mut bad = card("Poster");
        bad.icon = vec!["<script>alert(1)</script>".into()];
        let err = shelf
            .add(&[("poster".to_string(), bad)].into())
            .unwrap_err();
        assert!(err.contains("poster"), "{err}");
        assert!(shelf.add(&cards(&[("po ster", "Poster")])).is_err());
        assert!(shelf.list().is_empty());
        assert!(!dir.path().join("styles.json").exists());
    }

    #[test]
    fn a_file_edited_by_hand_cannot_bring_a_bad_card_back() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("styles.json"),
            r#"{"styles":{
                "good":{"name":"Good","icon":["M0 0h1"]},
                "evil":{"name":"Evil","icon":["<svg onload=x>"]},
                "../up":{"name":"Up","icon":["M0 0h1"]}
            }}"#,
        )
        .unwrap();
        let kept = Shelf::new(dir.path()).list();
        assert_eq!(kept.keys().collect::<Vec<_>>(), ["good"]);
    }

    #[test]
    fn a_broken_file_is_an_empty_shelf() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("styles.json"), "not json").unwrap();
        let shelf = Shelf::new(dir.path());
        assert!(shelf.list().is_empty());
        assert_eq!(
            shelf.add(&cards(&[("poster", "Poster")])).unwrap(),
            ["poster"]
        );
    }

    #[test]
    fn the_shelf_has_a_limit() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = Shelf::new(dir.path());
        let many: BTreeMap<String, StepStyle> = (0..MOST)
            .map(|n| (format!("c{n}"), card(&format!("Card {n}"))))
            .collect();
        shelf.add(&many).unwrap();
        assert!(shelf.add(&cards(&[("one-more", "One more")])).is_err());
    }
}
