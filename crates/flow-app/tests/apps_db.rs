//! An app's own database: what it can do, and what it is refused.

use std::time::{Duration, Instant};

use flow_app::apps::{answer_db, failed_change, AppDb, Limits, Step};
use serde_json::{json, Value};

fn step(id: &str, sql: &str) -> Step {
    Step {
        id: id.into(),
        sql: sql.into(),
    }
}

fn customers() -> Step {
    step(
        "add-customers",
        "CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT NOT NULL)",
    )
}

fn open(dir: &tempfile::TempDir) -> AppDb {
    AppDb::open(&dir.path().join("app.db"), Limits::default()).unwrap()
}

fn with_customers(dir: &tempfile::TempDir) -> AppDb {
    let mut db = open(dir);
    db.migrate(&[customers()]).unwrap();
    db
}

#[test]
fn each_named_step_is_applied_once_and_the_data_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = open(&dir);

    assert_eq!(db.migrate(&[customers()]).unwrap(), ["add-customers"]);
    db.run("INSERT INTO customers (name) VALUES (?)", &json!(["Ana"]))
        .unwrap();
    drop(db);

    let mut db = open(&dir);
    let phone = step("add-phone", "ALTER TABLE customers ADD COLUMN phone TEXT");
    assert_eq!(
        db.migrate(&[customers(), phone.clone()]).unwrap(),
        ["add-phone"]
    );
    assert!(db.migrate(&[customers(), phone]).unwrap().is_empty());
    let rows = db
        .query("SELECT name, phone FROM customers", &Value::Null)
        .unwrap();
    assert_eq!(rows, [json!({"name": "Ana", "phone": null})]);
}

#[test]
fn a_step_that_fails_leaves_the_database_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = open(&dir);

    let broken = step("break", "CREATE TABLE a (x); CREATE TABLE (");
    let error = db.migrate(&[customers(), broken]).unwrap_err().to_string();

    assert!(error.contains("break"), "{error}");
    assert!(db.query("SELECT * FROM customers", &Value::Null).is_err());
    assert_eq!(db.migrate(&[customers()]).unwrap(), ["add-customers"]);
}

#[test]
fn values_go_in_by_place_or_by_name_and_come_back_with_their_kind() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = open(&dir);
    db.migrate(&[step(
        "t",
        "CREATE TABLE t (id INTEGER PRIMARY KEY, a, b, c, d)",
    )])
    .unwrap();

    let changed = db
        .run(
            "INSERT INTO t (a, b, c, d) VALUES (?, ?, ?, ?)",
            &json!(["x", 2, 2.5, true]),
        )
        .unwrap();
    assert_eq!((changed.changed, changed.last_id), (1, 1));
    db.run(
        "UPDATE t SET d = :d WHERE id = :id",
        &json!({"d": null, "id": 1}),
    )
    .unwrap();

    let rows = db.query("SELECT a, b, c, d FROM t", &Value::Null).unwrap();
    assert_eq!(rows, [json!({"a": "x", "b": 2, "c": 2.5, "d": null})]);
    assert!(db
        .run("INSERT INTO t (a) VALUES (?)", &json!([{"deep": 1}]))
        .is_err());
}

#[test]
fn an_app_cannot_reach_past_its_own_database() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = with_customers(&dir);
    let other = dir.path().join("other.db");
    let other = other.to_str().unwrap().replace('\'', "''");

    for sql in [
        format!("ATTACH DATABASE '{other}' AS other"),
        format!("VACUUM INTO '{other}'"),
        "VACUUM".to_string(),
        "PRAGMA writable_schema = ON".to_string(),
        "PRAGMA max_page_count = 100000000".to_string(),
        "BEGIN".to_string(),
        "SAVEPOINT a".to_string(),
        "SELECT load_extension('x')".to_string(),
        "DELETE FROM _flow_migrations".to_string(),
        "DROP TABLE _flow_migrations".to_string(),
        "SELECT 1; DELETE FROM customers".to_string(),
    ] {
        assert!(db.run(&sql, &Value::Null).is_err(), "{sql}");
    }
    let sneaky = step("sneaky", &format!("COMMIT; ATTACH '{other}' AS o; BEGIN"));
    assert!(db.migrate(&[sneaky]).is_err());

    assert!(!dir.path().join("other.db").exists());
    assert!(db.query("SELECT * FROM customers", &Value::Null).is_ok());
    assert!(db
        .query("PRAGMA table_info(customers)", &Value::Null)
        .is_ok());
}

#[test]
fn a_query_that_never_ends_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let limits = Limits {
        time: Duration::from_millis(200),
        ..Limits::default()
    };
    let mut db = AppDb::open(&dir.path().join("app.db"), limits).unwrap();

    let start = Instant::now();
    let endless =
        "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n) SELECT count(*) FROM n";

    assert!(db.query(endless, &Value::Null).is_err());
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(db.query("SELECT 1 AS one", &Value::Null).is_ok());
}

#[test]
fn too_many_rows_and_too_much_data_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let limits = Limits {
        rows: 10,
        pages: 64,
        ..Limits::default()
    };
    let mut db = AppDb::open(&dir.path().join("app.db"), limits).unwrap();
    db.migrate(&[step("t", "CREATE TABLE t (x)")]).unwrap();

    let rows =
        "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n LIMIT 11) SELECT x FROM n";
    assert!(db.query(rows, &Value::Null).is_err());
    let big = "INSERT INTO t VALUES (zeroblob(1000000))";
    assert!(db.run(big, &Value::Null).is_err());
    assert!(db
        .run("INSERT INTO t VALUES (zeroblob(8000000))", &Value::Null)
        .is_err());
}

#[test]
fn a_page_asks_in_json_and_is_answered_in_json() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = open(&dir);
    let mut ask = |request: Value| -> Value {
        serde_json::from_slice(&answer_db(&mut db, request.to_string().as_bytes())).unwrap()
    };

    let done = ask(json!({"op": "migrate", "steps": [{"id": "t", "sql": "CREATE TABLE t (x)"}]}));
    assert_eq!(done, json!({"ok": true, "applied": ["t"]}));
    let done = ask(json!({"op": "run", "sql": "INSERT INTO t VALUES (?)", "params": [7]}));
    assert_eq!(done, json!({"ok": true, "changed": 1, "lastId": 1}));
    let done = ask(json!({"op": "query", "sql": "SELECT x FROM t"}));
    assert_eq!(done, json!({"ok": true, "rows": [{"x": 7}]}));
    let failed = ask(json!({"op": "query", "sql": "SELECT nope"}));
    assert_eq!(failed["ok"], false);
    assert!(
        failed["error"].as_str().unwrap().contains("nope"),
        "{failed}"
    );
    assert_eq!(ask(json!({"op": "steal"}))["ok"], false);
}

#[test]
fn a_change_of_shape_that_fails_can_be_told_from_a_question_that_fails() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = with_customers(&dir);
    let said = |db: &mut AppDb, request: Value| {
        let request = request.to_string().into_bytes();
        let answer = answer_db(db, &request);
        failed_change(&request, &answer)
    };

    let why = said(
        &mut db,
        json!({"op": "migrate", "steps": [{"id": "bad", "sql": "ALTER TABLE nobody ADD x TEXT"}]}),
    );
    assert!(why.unwrap().contains("bad"));
    let fine = json!({"op": "migrate", "steps": [{"id": "ok", "sql": "CREATE TABLE t (a)"}]});
    assert_eq!(said(&mut db, fine), None);
    let question = json!({"op": "query", "sql": "SELECT * FROM nobody"});
    assert_eq!(said(&mut db, question), None);
}

#[test]
fn a_window_can_tell_that_someone_else_wrote() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("app.db");
    let mut window = AppDb::open(&path, Limits::default()).unwrap();
    window
        .run("CREATE TABLE notes (words TEXT)", &serde_json::Value::Null)
        .unwrap();
    let before = window.data_version().unwrap();

    window
        .run(
            "INSERT INTO notes VALUES ('mine')",
            &serde_json::Value::Null,
        )
        .unwrap();
    assert_eq!(window.data_version().unwrap(), before, "its own writes");

    let mut flow = AppDb::open(&path, Limits::default()).unwrap();
    flow.run(
        "INSERT INTO notes VALUES ('theirs')",
        &serde_json::Value::Null,
    )
    .unwrap();
    assert_ne!(window.data_version().unwrap(), before);
}
