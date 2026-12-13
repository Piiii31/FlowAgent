use flow_app::recovery::{clear, load, save, Recovery};
use flow_core::{parse, Edge};

fn work() -> Recovery {
    let text = include_str!("../../../examples/flows/hello.md");
    Recovery {
        flow: parse(text).unwrap(),
        path: Some("ideas.md".into()),
        saved_at: 1_760_000_000,
    }
}

#[test]
fn unsaved_work_comes_back_as_it_was() {
    let data = tempfile::tempdir().unwrap();
    save(data.path(), &work()).unwrap();
    let found = load(data.path()).unwrap();
    assert_eq!(found.flow, work().flow);
    assert_eq!(found.path.as_deref(), Some("ideas.md"));
    assert_eq!(found.saved_at, 1_760_000_000);
}

#[test]
fn a_flow_that_is_only_half_written_is_kept_all_the_same() {
    let data = tempfile::tempdir().unwrap();
    let mut work = work();
    work.flow.graph.edges.push(Edge {
        from: "pick".into(),
        to: "nowhere".into(),
    });
    save(data.path(), &work).unwrap();
    assert_eq!(load(data.path()).unwrap().flow, work.flow);
}

#[test]
fn nothing_or_a_damaged_file_gives_nothing() {
    let data = tempfile::tempdir().unwrap();
    assert!(load(data.path()).is_none());
    std::fs::write(data.path().join("recovery.json"), "{\"flow\": 3").unwrap();
    assert!(load(data.path()).is_none());
}

#[test]
fn clearing_forgets_it_and_clearing_nothing_is_fine() {
    let data = tempfile::tempdir().unwrap();
    clear(data.path()).unwrap();
    save(data.path(), &work()).unwrap();
    clear(data.path()).unwrap();
    assert!(load(data.path()).is_none());
}
