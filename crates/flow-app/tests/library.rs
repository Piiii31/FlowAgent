use std::fs;
use std::path::Path;

use flow_app::{write_flow, Library};
use flow_core::parse;

fn flow(name: &str, description: &str) -> flow_core::Flow {
    parse(&format!(
        "---\nflowagent: 1\nname: {name}\ndescription: {description}\n---\n```flow\nnodes:\n  - {{ id: a, type: agent, prompt: write }}\n  - {{ id: b, type: agent, prompt: check }}\nedges:\n  - a -> b\n```\n"
    ))
    .unwrap()
}

/// A flow file saved in `dir`, as the person would have saved it.
fn saved(dir: &Path, file: &str, name: &str) -> std::path::PathBuf {
    let path = dir.join(file);
    write_flow(&path, &flow(name, "Does a thing")).unwrap();
    path
}

#[test]
fn a_saved_flow_is_in_the_list_with_what_the_file_says() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = saved(files.path(), "news.md", "News");
    let library = Library::new(data.path());

    library.record(&path).unwrap();

    let list = library.list();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "News");
    assert_eq!(list[0].description, "Does a thing");
    assert_eq!(list[0].steps, 2);
    assert_eq!(list[0].path, path.to_string_lossy());
    assert!(!list[0].missing);
    assert!(list[0].saved > 0);
}

#[test]
fn saving_the_same_file_again_does_not_add_it_twice() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = saved(files.path(), "news.md", "News");
    let library = Library::new(data.path());

    library.record(&path).unwrap();
    library.record(&path).unwrap();

    assert_eq!(library.list().len(), 1);
}

#[test]
fn the_list_shows_what_the_file_says_now_and_not_what_it_said_when_saved() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = saved(files.path(), "news.md", "News");
    let library = Library::new(data.path());
    library.record(&path).unwrap();

    write_flow(&path, &flow("Daily news", "Changed")).unwrap();

    assert_eq!(library.list()[0].name, "Daily news");
}

#[test]
fn the_most_recently_written_file_comes_first() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let older = saved(files.path(), "a.md", "Older");
    let newer = saved(files.path(), "b.md", "Newer");
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(&older)
        .unwrap()
        .set_modified(past)
        .unwrap();
    let library = Library::new(data.path());
    library.record(&older).unwrap();
    library.record(&newer).unwrap();

    let names: Vec<String> = library.list().into_iter().map(|one| one.name).collect();

    assert_eq!(names, ["Newer", "Older"]);
}

#[test]
fn a_file_that_was_moved_or_deleted_stays_in_the_list_as_missing() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = saved(files.path(), "news.md", "News");
    let library = Library::new(data.path());
    library.record(&path).unwrap();

    fs::remove_file(&path).unwrap();

    let list = library.list();
    assert_eq!(list.len(), 1);
    assert!(list[0].missing);
    assert_eq!(list[0].name, "news");
}

#[test]
fn forgetting_a_flow_takes_it_off_the_list_and_leaves_the_file() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = saved(files.path(), "news.md", "News");
    let library = Library::new(data.path());
    library.record(&path).unwrap();

    library.forget(&path.to_string_lossy()).unwrap();

    assert!(library.list().is_empty());
    assert!(path.exists());
}

#[test]
fn a_file_that_is_not_a_flow_is_not_recorded() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("notes.md");
    fs::write(&path, "just some notes").unwrap();
    let library = Library::new(data.path());

    assert!(library.record(&path).is_err());
    assert!(library.list().is_empty());
}

#[test]
fn a_damaged_list_file_is_an_empty_list_and_is_replaced_by_the_next_save() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    fs::write(data.path().join("library.json"), "{ not json").unwrap();
    let path = saved(files.path(), "news.md", "News");
    let library = Library::new(data.path());

    assert!(library.list().is_empty());
    library.record(&path).unwrap();

    assert_eq!(library.list().len(), 1);
}

#[test]
fn a_flow_kept_inside_the_apps_own_folder_is_not_listed() {
    // Favorites and recovery files live there; they have their own places on screen.
    let data = tempfile::tempdir().unwrap();
    let inside = data.path().join("favorites");
    fs::create_dir_all(&inside).unwrap();
    let path = saved(&inside, "news.md", "News");
    let library = Library::new(data.path());

    library.record(&path).unwrap();

    assert!(library.list().is_empty());
}

#[test]
fn only_the_two_hundred_newest_are_remembered() {
    let data = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let library = Library::new(data.path());
    for at in 0..205 {
        let path = saved(files.path(), &format!("f{at}.md"), &format!("Flow {at}"));
        library.record(&path).unwrap();
    }

    assert_eq!(library.list().len(), 200);
}
