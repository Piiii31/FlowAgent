use std::collections::BTreeSet;

use flow_app::templates;
use flow_core::{parse, validate};

#[test]
fn every_example_opens_and_says_what_it_does() {
    for template in templates() {
        let flow = parse(template.text).unwrap_or_else(|e| panic!("{}: {e}", template.id));
        validate(&flow).unwrap_or_else(|e| panic!("{}: {e:?}", template.id));
        assert!(!flow.meta.description.is_empty(), "{}", template.id);
    }
}

#[test]
fn every_example_in_the_folder_is_offered_once_and_the_simplest_comes_first() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/flows");
    let files: BTreeSet<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.trim_end_matches(".md").to_string()
        })
        .collect();
    let offered: BTreeSet<String> = templates().iter().map(|t| t.id.to_string()).collect();
    assert_eq!(offered, files);
    assert_eq!(templates().len(), files.len());
    assert_eq!(templates()[0].id, "hello");
}
