use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use flow_app::apps::{choose_flow, Apps, Choice, Offer, Relation};
use zip::write::SimpleFileOptions;

/// One person's computer: FlowAgent's folder, and somewhere to put files.
struct Person(tempfile::TempDir);

impl Person {
    fn new() -> Self {
        Person(tempfile::tempdir().unwrap())
    }

    fn data(&self) -> &Path {
        self.0.path()
    }

    fn apps(&self) -> Apps {
        Apps::new(self.data())
    }

    fn folder(&self, id: &str) -> PathBuf {
        self.data().join("apps").join(id)
    }

    fn makes(&self, id: &str, name: &str, words: &str) {
        let folder = self.folder(id);
        fs::create_dir_all(folder.join("files")).unwrap();
        fs::write(
            folder.join("app.json"),
            format!(r#"{{"name":"{name}","description":"A test app."}}"#),
        )
        .unwrap();
        self.edits(id, words);
        fs::write(folder.join("files/app.js"), "// app").unwrap();
        fs::write(folder.join("files/tests.js"), "test('it works', () => {});").unwrap();
    }

    fn edits(&self, id: &str, words: &str) {
        fs::write(
            self.folder(id).join("files/index.html"),
            format!(r#"<!doctype html><p>{words}</p><script type="module" src="app.js"></script>"#),
        )
        .unwrap();
    }

    fn page(&self, id: &str) -> String {
        fs::read_to_string(self.folder(id).join("files/index.html")).unwrap()
    }

    fn keeps(&self, id: &str, name: &str) {
        fs::create_dir_all(self.folder(id).join("data")).unwrap();
        let database = rusqlite::Connection::open(self.folder(id).join("data/app.db")).unwrap();
        database
            .execute_batch("CREATE TABLE IF NOT EXISTS kept (name TEXT)")
            .unwrap();
        database
            .execute("INSERT INTO kept VALUES (?1)", [name])
            .unwrap();
    }

    fn rows(&self, id: &str) -> Vec<String> {
        let database = rusqlite::Connection::open(self.folder(id).join("data/app.db")).unwrap();
        let mut all = database
            .prepare("SELECT name FROM kept ORDER BY name")
            .unwrap();
        let names = all.query_map([], |row| row.get(0)).unwrap();
        names.map(Result::unwrap).collect()
    }

    fn shares(&self, id: &str, include_data: bool) -> PathBuf {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let file = self.data().join(format!("{id}-{number}.flowapp"));
        self.apps().share(id, include_data, &file).unwrap();
        file
    }

    fn reviews(&self, file: &Path) -> Offer {
        self.apps().review(file).unwrap()
    }

    fn takes(&self, offer: &Offer, choice: Choice) -> String {
        self.apps().accept(&offer.token, choice).unwrap()
    }

    fn receives(&self, file: &Path, choice: Choice) -> String {
        self.takes(&self.reviews(file), choice)
    }
}

/// Ana made a customer list and Ben has it.
fn shared_once() -> (Person, Person) {
    let (ana, ben) = (Person::new(), Person::new());
    ana.makes("customers", "Customers", "first");
    ben.receives(&ana.shares("customers", false), Choice::Add);
    (ana, ben)
}

#[test]
fn a_shared_app_is_looked_at_before_it_is_added() {
    let (ana, ben) = (Person::new(), Person::new());
    ana.makes("customers", "Customers", "hello");

    let offer = ben.reviews(&ana.shares("customers", false));
    assert_eq!(offer.relation, Relation::New);
    assert_eq!((offer.name.as_str(), offer.version), ("Customers", 1));
    assert_eq!(offer.description, "A test app.");
    assert_eq!(offer.files, ["app.js", "index.html", "tests.js"]);
    assert!(!offer.has_data);
    assert!(offer.yours.is_none());
    assert!(ben.apps().list().is_empty());

    let id = ben.takes(&offer, Choice::Add);
    assert_eq!(id, "customers");
    assert!(ben.page(&id).contains("hello"));
    assert!(ben.apps().find(&id).unwrap().received);
    assert!(!ana.apps().find("customers").unwrap().received);
    // The offer is used up.
    assert!(ben.apps().accept(&offer.token, Choice::Add).is_err());
}

#[test]
fn data_goes_only_when_it_is_asked_for() {
    let (ana, ben) = (Person::new(), Person::new());
    ana.makes("customers", "Customers", "hello");
    ana.keeps("customers", "Kim");

    let without = ana.shares("customers", false);
    assert!(!ben.reviews(&without).has_data);

    let offer = ben.reviews(&ana.shares("customers", true));
    assert!(offer.has_data);
    let id = ben.takes(&offer, Choice::Add);
    assert_eq!(ben.rows(&id), ["Kim"]);
}

#[test]
fn a_newer_version_updates_the_app_and_leaves_the_data() {
    let (ana, ben) = shared_once();
    ben.keeps("customers", "Lee");
    ana.edits("customers", "second");
    ana.keeps("customers", "Kim");

    let offer = ben.reviews(&ana.shares("customers", true));
    assert_eq!(offer.relation, Relation::Update);
    assert_eq!(offer.changed, ["index.html"]);
    assert!(offer.added.is_empty() && offer.removed.is_empty());
    assert_eq!(offer.yours.as_ref().unwrap().id, "customers");

    ben.takes(&offer, Choice::Replace);
    assert!(ben.page("customers").contains("second"));
    assert_eq!(ben.rows("customers"), ["Lee"]);
    let app = ben.apps().find("customers").unwrap();
    assert_eq!((app.version, app.previous), (2, Some(1)));
    assert_eq!(ben.apps().list().len(), 1);
    ben.apps().go_back("customers").unwrap();
    assert!(ben.page("customers").contains("first"));
}

#[test]
fn the_same_and_an_older_version_are_told_apart() {
    let (ana, ben) = (Person::new(), Person::new());
    ana.makes("customers", "Customers", "first");
    let old = ana.shares("customers", false);
    ben.receives(&old, Choice::Add);
    assert_eq!(ben.reviews(&old).relation, Relation::Same);

    ana.edits("customers", "second");
    ben.receives(&ana.shares("customers", false), Choice::Replace);
    assert_eq!(ben.reviews(&old).relation, Relation::Older);
}

#[test]
fn when_both_changed_it_theirs_can_be_taken_and_yours_is_still_there() {
    let (ana, ben) = shared_once();
    ben.edits("customers", "for a dentist");
    ana.edits("customers", "for a bakery");

    let offer = ben.reviews(&ana.shares("customers", false));
    assert_eq!(offer.relation, Relation::Diverged);
    assert!(offer.can_combine);
    // Adding it next to yours is not one of the choices.
    assert!(ben.apps().accept(&offer.token, Choice::Add).is_err());

    ben.takes(&offer, Choice::Replace);
    assert!(ben.page("customers").contains("bakery"));
    ben.apps().go_back("customers").unwrap();
    assert!(ben.page("customers").contains("dentist"));
}

#[test]
fn a_version_shared_back_is_an_update_for_the_first_person() {
    let (ana, ben) = shared_once();
    ana.keeps("customers", "Kim");
    ben.edits("customers", "for a dentist");

    let offer = ana.reviews(&ben.shares("customers", false));
    assert_eq!(offer.relation, Relation::Update);
    ana.takes(&offer, Choice::Replace);
    assert!(ana.page("customers").contains("dentist"));
    assert!(ana.apps().find("customers").unwrap().received);
    assert_eq!(ana.rows("customers"), ["Kim"]);
}

#[test]
fn an_app_that_is_received_never_brings_a_yes_to_its_sites() {
    let (ana, ben) = (Person::new(), Person::new());
    ana.makes("weather", "Weather", "first");
    let wants = |sites: &str| {
        let manifest = format!(r#"{{"name":"Weather","sites":[{sites}]}}"#);
        fs::write(ana.folder("weather").join("app.json"), manifest).unwrap();
    };
    wants(r#""api.example.com""#);
    flow_app::apps::allow_sites(ana.data(), "weather", true).unwrap();

    // Ana's yes does not travel.
    let offer = ben.reviews(&ana.shares("weather", true));
    assert_eq!(offer.sites, ["api.example.com"]);
    let id = ben.takes(&offer, Choice::Add);
    assert!(ben.apps().find(&id).unwrap().allowed_sites.is_empty());

    // Ben says yes, and a newer version from Ana asks again.
    flow_app::apps::allow_sites(ben.data(), &id, true).unwrap();
    wants(r#""api.example.com","more.example.net""#);
    ana.edits("weather", "second");
    ben.receives(&ana.shares("weather", false), Choice::Replace);

    let app = ben.apps().find(&id).unwrap();
    assert_eq!(app.sites, ["api.example.com", "more.example.net"]);
    assert!(app.allowed_sites.is_empty());
}

#[test]
fn a_file_the_person_turns_down_is_thrown_away() {
    let (ana, ben) = (Person::new(), Person::new());
    ana.makes("customers", "Customers", "hello");
    let offer = ben.reviews(&ana.shares("customers", false));

    ben.apps().discard(&offer.token);

    assert!(ben.apps().accept(&offer.token, Choice::Add).is_err());
    assert_eq!(left_in_inbox(&ben), 0);
}

#[test]
fn a_token_that_is_not_one_reaches_nothing() {
    let (_, ben) = shared_once();
    for token in ["", "..", "../apps", "apps/customers"] {
        ben.apps().discard(token);
        assert!(ben.apps().accept(token, Choice::Add).is_err(), "{token}");
    }
    assert!(ben.page("customers").contains("first"));
}

fn left_in_inbox(person: &Person) -> usize {
    fs::read_dir(person.data().join("inbox")).map_or(0, |all| all.count())
}

const ABOUT: &str = r#"{"format":1,"family":"f1","lineage":[]}"#;
const APP: &str = r#"{"name":"Customers"}"#;
const PAGE: &str = "<!doctype html><p>hi</p>";
const TESTS: &str = "test('it works', () => {});";

/// An entry to put in a package in place of the good one, or to take out.
type Entry<'a> = (&'a str, Option<&'a [u8]>);

/// A package written by hand: the good one, with `changes` put over it.
fn package(folder: &Path, changes: &[Entry]) -> PathBuf {
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("flowapp.json", ABOUT.as_bytes()),
        ("app.json", APP.as_bytes()),
        ("files/index.html", PAGE.as_bytes()),
        ("files/tests.js", TESTS.as_bytes()),
    ];
    for &(name, content) in changes {
        entries.retain(|entry| entry.0 != name);
        if let Some(content) = content {
            entries.push((name, content));
        }
    }
    let file = folder.join("made.flowapp");
    let mut zip = zip::ZipWriter::new(fs::File::create(&file).unwrap());
    for (name, content) in entries {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap();
    file
}

#[test]
fn a_package_written_by_hand_is_read_like_any_other() {
    let ben = Person::new();
    let file = package(ben.data(), &[]);
    assert_eq!(ben.reviews(&file).relation, Relation::New);
}

#[test]
fn a_package_that_is_broken_or_reaches_outside_is_refused() {
    let big = vec![b'a'; 3 * 1024 * 1024];
    let newer = r#"{"format":2,"family":"f1","lineage":[]}"#;
    let sites = r#"{"name":"Customers","sites":["127.0.0.1"]}"#;
    let outside = r#"<img src="https://example.com/x.png">"#;
    let script = b"// x".as_slice();
    let mut bad: Vec<(&str, Vec<Entry>)> = vec![
        (
            "a newer format",
            vec![("flowapp.json", Some(newer.as_bytes()))],
        ),
        ("no flowapp.json", vec![("flowapp.json", None)]),
        ("no app.json", vec![("app.json", None)]),
        ("no page", vec![("files/index.html", None)]),
        (
            "wants a number address",
            vec![("app.json", Some(sites.as_bytes()))],
        ),
        (
            "links outside",
            vec![("files/index.html", Some(outside.as_bytes()))],
        ),
        (
            "a file too large",
            vec![("files/big.js", Some(big.as_slice()))],
        ),
        (
            "data that is not a database",
            vec![("data.db", Some(script))],
        ),
        (
            "two names Windows sees as one",
            vec![("files/a.js", Some(script)), ("files/A.js", Some(script))],
        ),
    ];
    for name in [
        "files/../../evil.js",
        "files/../evil.js",
        "/files/evil.js",
        "files\\evil.js",
        "files//evil.js",
        "files/C:evil.js",
        "files/con.js",
        "files/a./b.js",
        "files/ a.js",
        "files/a\u{202e}.js",
        "files/evil.exe",
        "files/no-kind",
        "files/a/b/c/d/e/f/g/h.js",
        "notes.txt",
        "other/a.js",
        "allowed-sites.json",
    ] {
        bad.push((name, vec![(name, Some(script))]));
    }
    for (what, changes) in bad {
        let ben = Person::new();
        let file = package(ben.data(), &changes);
        let answer = ben.apps().review(&file);
        assert!(answer.is_err(), "accepted: {what}");
        assert!(ben.apps().list().is_empty());
        assert_eq!(left_in_inbox(&ben), 0, "left behind: {what}");
        assert!(!ben.data().join("evil.js").exists());
        assert!(!ben.data().parent().unwrap().join("evil.js").exists());
    }
}

#[test]
fn a_link_too_many_files_and_something_else_than_a_package_are_refused() {
    let ben = Person::new();
    let file = ben.data().join("made.flowapp");

    fs::write(&file, "not a zip at all").unwrap();
    assert!(ben.apps().review(&file).is_err());

    let mut zip = zip::ZipWriter::new(fs::File::create(&file).unwrap());
    zip.add_symlink("files/link.js", "../../x", SimpleFileOptions::default())
        .unwrap();
    zip.finish().unwrap();
    assert!(ben.apps().review(&file).unwrap_err().contains("link"));

    let names: Vec<String> = (0..250).map(|n| format!("files/{n}.js")).collect();
    let many: Vec<Entry> = names
        .iter()
        .map(|name| (name.as_str(), Some(b"// x".as_slice())))
        .collect();
    let file = package(ben.data(), &many);
    assert!(ben.apps().review(&file).unwrap_err().contains("too many"));
    assert_eq!(left_in_inbox(&ben), 0);
}

#[test]
fn a_chosen_flow_never_travels_and_new_code_forgets_it() {
    let (ana, ben) = (Person::new(), Person::new());
    ana.makes("customers", "Customers", "first");
    let says = |person: &Person| {
        let manifest = r#"{"name":"Customers","buttons":[{"name":"Draft"}]}"#;
        fs::write(person.folder("customers").join("app.json"), manifest).unwrap();
    };
    says(&ana);
    let picks = |person: &Person| {
        let file = person.data().join("draft.md");
        let text = "---\nflowagent: 1\nname: Draft it\n---\n```flow\nnodes: \
                    [{id: a, type: agent, prompt: 'Draft'}]\n```\n";
        fs::write(&file, text).unwrap();
        choose_flow(person.data(), "customers", "Draft", Some(&file)).unwrap();
    };
    let chosen = |person: &Person| {
        person.apps().find("customers").unwrap().buttons[0]
            .flow
            .clone()
    };
    picks(&ana);

    ben.receives(&ana.shares("customers", true), Choice::Add);
    assert_eq!(chosen(&ben), None);

    picks(&ben);
    ana.edits("customers", "second");
    ben.receives(&ana.shares("customers", false), Choice::Replace);
    assert_eq!(chosen(&ben), None);
}
