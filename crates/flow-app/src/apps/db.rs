//! The database of one app. The app writes its own SQL, so what it may do is
//! decided here: one SQLite file and nothing else, within limits.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rusqlite::config::DbConfig;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::limits::Limit;
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{Connection, OpenFlags, Statement};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

const LONGEST_VALUE: i32 = 4 * 1024 * 1024;
const LONGEST_SQL: i32 = 100_000;
const LARGEST_ANSWER: usize = 8 * 1024 * 1024;
/// Changing the shape of a large database takes longer than one question.
const MIGRATION_TIMES: u32 = 6;
const OURS: &str = "_flow_";

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub time: Duration,
    pub rows: usize,
    /// The largest the file may grow, in pages of 4 KB.
    pub pages: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            time: Duration::from_secs(5),
            rows: 10_000,
            pages: 65_536,
        }
    }
}

/// One named change to the shape of the database. Names, not numbers, so the
/// changes of two people who both changed one app can be combined.
#[derive(Debug, Clone, Deserialize)]
pub struct Step {
    pub id: String,
    pub sql: String,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub changed: u64,
    pub last_id: i64,
}

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("that is not allowed in an app's database")]
    Refused,
    #[error("that took too long and was stopped")]
    TooSlow,
    #[error("that answer is too large; ask for less at a time")]
    TooMuch,
    #[error("{0}")]
    Values(String),
    #[error("the change {id:?} failed: {source}")]
    Step { id: String, source: Box<DbError> },
    #[error("{0}")]
    Sql(String),
}

impl From<rusqlite::Error> for DbError {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::ffi::ErrorCode;
        if matches!(error, rusqlite::Error::MultipleStatement) {
            return DbError::Values("give one statement at a time".into());
        }
        match error.sqlite_error_code() {
            Some(ErrorCode::AuthorizationForStatementDenied) => DbError::Refused,
            Some(ErrorCode::OperationInterrupted) => DbError::TooSlow,
            _ => DbError::Sql(error.to_string()),
        }
    }
}

/// What the hooks on the connection look at while the app's SQL runs.
#[derive(Default)]
struct Watch {
    /// Set while the SQL came from the app and not from here.
    on: AtomicBool,
    until: Mutex<Option<Instant>>,
}

pub struct AppDb {
    conn: Connection,
    watch: Arc<Watch>,
    limits: Limits,
}

/// What a statement is, without running it.
pub(super) struct Described {
    /// The values it wants, in order, with their mark: `:name`.
    pub(super) values: Vec<Option<String>>,
    pub(super) reads_only: bool,
}

impl AppDb {
    pub fn open(path: &Path, limits: Limits) -> Result<Self, DbError> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        Self::defend(&conn)?;
        conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.query_row(
            &format!("PRAGMA max_page_count = {}", limits.pages),
            [],
            |_| Ok(()),
        )?;
        Self::watched(conn, limits)
    }

    /// The same database, where nothing can be written.
    pub fn open_read_only(path: &Path, limits: Limits) -> Result<Self, DbError> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        Self::defend(&conn)?;
        Self::watched(conn, limits)
    }

    /// The file may have come from someone else, with its own views and
    /// triggers.
    fn defend(conn: &Connection) -> Result<(), DbError> {
        conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
        Ok(())
    }

    /// Puts the limits and the rules for the app's SQL on the connection.
    fn watched(mut conn: Connection, limits: Limits) -> Result<Self, DbError> {
        // No second file: not by ATTACH, and not by VACUUM INTO, which attaches.
        conn.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0)?;
        conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, LONGEST_VALUE)?;
        conn.set_limit(Limit::SQLITE_LIMIT_SQL_LENGTH, LONGEST_SQL)?;

        let watch = Arc::new(Watch::default());
        let seen = Arc::clone(&watch);
        conn.authorizer(Some(move |context: AuthContext<'_>| {
            if !seen.on.load(Ordering::SeqCst) || allowed(&context.action) {
                Authorization::Allow
            } else {
                Authorization::Deny
            }
        }))?;
        let seen = Arc::clone(&watch);
        conn.progress_handler(
            1000,
            Some(move || {
                let until = *seen.until.lock().unwrap_or_else(PoisonError::into_inner);
                until.is_some_and(|until| Instant::now() > until)
            }),
        )?;
        Ok(AppDb {
            conn,
            watch,
            limits,
        })
    }

    /// The rows a statement gives, each as a name-to-value map.
    pub fn query(&mut self, sql: &str, params: &Value) -> Result<Vec<Value>, DbError> {
        let limit = self.limits.rows;
        self.guarded(self.limits.time, |conn| {
            let mut statement = conn.prepare(sql)?;
            bind(&mut statement, params)?;
            rows(&mut statement, limit)
        })
    }

    /// A statement that changes something.
    pub fn run(&mut self, sql: &str, params: &Value) -> Result<Changed, DbError> {
        let limit = self.limits.rows;
        self.guarded(self.limits.time, |conn| {
            let mut statement = conn.prepare(sql)?;
            bind(&mut statement, params)?;
            let before = conn.total_changes();
            rows(&mut statement, limit)?;
            Ok(Changed {
                changed: conn.total_changes() - before,
                last_id: conn.last_insert_rowid(),
            })
        })
    }

    /// Applies the steps not applied yet, all or none, and names them.
    pub fn migrate(&mut self, steps: &[Step]) -> Result<Vec<String>, DbError> {
        let mut ids: Vec<&str> = steps.iter().map(|step| step.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != steps.len() || ids.iter().any(|id| id.is_empty() || id.len() > 100) {
            return Err(DbError::Values(
                "every change needs a short name of its own".into(),
            ));
        }
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS _flow_migrations (
               id TEXT PRIMARY KEY,
               applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
             );
             BEGIN IMMEDIATE",
        )?;
        let applied = self.apply(steps);
        let end = if applied.is_ok() {
            "COMMIT"
        } else {
            "ROLLBACK"
        };
        self.conn.execute_batch(end)?;
        applied
    }

    fn apply(&mut self, steps: &[Step]) -> Result<Vec<String>, DbError> {
        let mut applied = Vec::new();
        for step in steps {
            let done: bool = self.conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM _flow_migrations WHERE id = ?)",
                [&step.id],
                |row| row.get(0),
            )?;
            if done {
                continue;
            }
            self.guarded(self.limits.time * MIGRATION_TIMES, |conn| {
                Ok(conn.execute_batch(&step.sql)?)
            })
            .map_err(|source| DbError::Step {
                id: step.id.clone(),
                source: Box::new(source),
            })?;
            self.conn
                .execute("INSERT INTO _flow_migrations (id) VALUES (?)", [&step.id])?;
            applied.push(step.id.clone());
        }
        Ok(applied)
    }

    /// What the statement wants and whether it only reads. Nothing is run.
    pub(super) fn describe(&mut self, sql: &str) -> Result<Described, DbError> {
        self.guarded(self.limits.time, |conn| {
            let statement = conn.prepare(sql)?;
            Ok(Described {
                values: (1..=statement.parameter_count())
                    .map(|at| statement.parameter_name(at).map(str::to_string))
                    .collect(),
                reads_only: statement.readonly(),
            })
        })
    }

    /// A number that changes when someone else writes to the file, such as a
    /// flow or the undo of one.
    pub fn data_version(&self) -> Option<i64> {
        self.conn
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .ok()
    }

    /// The tables and views of the app, each with its columns.
    pub(super) fn tables(&mut self) -> Result<Vec<(String, Vec<String>)>, DbError> {
        let text = |row: &Value| row["name"].as_str().unwrap_or_default().to_string();
        let found = self.query(
            "SELECT name FROM sqlite_master WHERE type IN ('table', 'view') \
             AND name NOT LIKE 'sqlite!_%' ESCAPE '!' AND name NOT LIKE '!_flow!_%' ESCAPE '!' \
             ORDER BY name",
            &Value::Null,
        )?;
        found
            .iter()
            .map(text)
            .map(|table| {
                let columns =
                    self.query("SELECT name FROM pragma_table_info(?)", &json!([table]))?;
                Ok((table, columns.iter().map(text).collect()))
            })
            .collect()
    }

    /// Runs the app's SQL with the rules on and a time limit.
    fn guarded<T>(
        &mut self,
        time: Duration,
        work: impl FnOnce(&Connection) -> Result<T, DbError>,
    ) -> Result<T, DbError> {
        let set = |until| {
            *self
                .watch
                .until
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = until;
        };
        set(Some(Instant::now() + time));
        self.watch.on.store(true, Ordering::SeqCst);
        let result = work(&self.conn);
        self.watch.on.store(false, Ordering::SeqCst);
        set(None);
        result
    }
}

/// What the app's SQL may do. Everything about other files, transactions,
/// settings of the database and FlowAgent's own tables is refused.
fn allowed(action: &AuthAction<'_>) -> bool {
    let ours = |name: &str| name.to_ascii_lowercase().starts_with(OURS);
    match *action {
        AuthAction::Attach { .. }
        | AuthAction::Detach { .. }
        | AuthAction::Transaction { .. }
        | AuthAction::Savepoint { .. }
        | AuthAction::Unknown { .. } => false,
        // Only the ones that describe tables.
        AuthAction::Pragma { pragma_name, .. } => matches!(
            pragma_name.to_ascii_lowercase().as_str(),
            "table_info"
                | "table_xinfo"
                | "index_list"
                | "index_info"
                | "index_xinfo"
                | "foreign_key_list"
                | "data_version"
        ),
        AuthAction::Function { function_name } => {
            !function_name.eq_ignore_ascii_case("load_extension")
        }
        AuthAction::CreateTable { table_name }
        | AuthAction::DropTable { table_name }
        | AuthAction::Insert { table_name }
        | AuthAction::Delete { table_name }
        | AuthAction::Update { table_name, .. }
        | AuthAction::AlterTable { table_name, .. }
        | AuthAction::CreateIndex { table_name, .. }
        | AuthAction::DropIndex { table_name, .. }
        | AuthAction::CreateTrigger { table_name, .. }
        | AuthAction::DropTrigger { table_name, .. } => !ours(table_name),
        _ => true,
    }
}

fn bind(statement: &mut Statement<'_>, params: &Value) -> Result<(), DbError> {
    let wanted = statement.parameter_count();
    let given: Vec<(usize, &Value)> = match params {
        Value::Null => Vec::new(),
        Value::Array(list) => list.iter().enumerate().map(|(i, v)| (i + 1, v)).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(name, value)| {
                for mark in [':', '@', '$'] {
                    if let Some(index) = statement.parameter_index(&format!("{mark}{name}"))? {
                        return Ok((index, value));
                    }
                }
                Err(DbError::Values(format!(
                    "the SQL has no value called {name:?}"
                )))
            })
            .collect::<Result<_, DbError>>()?,
        _ => {
            return Err(DbError::Values(
                "values must be a list or names with values".into(),
            ))
        }
    };
    if given.len() != wanted {
        return Err(DbError::Values(format!(
            "the SQL has {wanted} values to fill and {} were given",
            given.len()
        )));
    }
    for (index, value) in given {
        let value = match value {
            Value::Null => SqlValue::Null,
            Value::Bool(yes) => SqlValue::Integer(i64::from(*yes)),
            Value::Number(number) => match number.as_i64() {
                Some(whole) => SqlValue::Integer(whole),
                None => SqlValue::Real(number.as_f64().unwrap_or(0.0)),
            },
            Value::String(text) => SqlValue::Text(text.clone()),
            _ => {
                return Err(DbError::Values(
                    "only text, numbers, true, false and null can be stored".into(),
                ))
            }
        };
        statement.raw_bind_parameter(index, value)?;
    }
    Ok(())
}

fn rows(statement: &mut Statement<'_>, limit: usize) -> Result<Vec<Value>, DbError> {
    let names: Vec<String> = statement.column_names().map(str::to_string).collect();
    let mut found = Vec::new();
    let mut size = 0;
    let mut rows = statement.raw_query();
    while let Some(row) = rows.next()? {
        let mut map = Map::new();
        for (i, name) in names.iter().enumerate() {
            let value = match row.get_ref(i)? {
                ValueRef::Null | ValueRef::Blob(_) => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                ValueRef::Text(bytes) => {
                    size += bytes.len();
                    Value::String(String::from_utf8_lossy(bytes).into_owned())
                }
            };
            size += name.len() + 8;
            map.insert(name.clone(), value);
        }
        found.push(Value::Object(map));
        if found.len() > limit || size > LARGEST_ANSWER {
            return Err(DbError::TooMuch);
        }
    }
    Ok(found)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Asked {
    Query {
        sql: String,
        #[serde(default)]
        params: Value,
    },
    Run {
        sql: String,
        #[serde(default)]
        params: Value,
    },
    Migrate {
        steps: Vec<Step>,
    },
}

/// Answers what a page asks of its database, in JSON both ways.
pub fn answer_db(db: &mut AppDb, request: &[u8]) -> Vec<u8> {
    let answer = serde_json::from_slice::<Asked>(request)
        .map_err(|e| DbError::Values(format!("that is not a database request: {e}")))
        .and_then(|asked| match asked {
            Asked::Query { sql, params } => {
                let rows = db.query(&sql, &params)?;
                Ok(json!({"ok": true, "rows": rows}))
            }
            Asked::Run { sql, params } => {
                let changed = db.run(&sql, &params)?;
                Ok(json!({"ok": true, "changed": changed.changed, "lastId": changed.last_id}))
            }
            Asked::Migrate { steps } => {
                let applied = db.migrate(&steps)?;
                Ok(json!({"ok": true, "applied": applied}))
            }
        })
        .unwrap_or_else(|e| json!({"ok": false, "error": e.to_string()}));
    answer.to_string().into_bytes()
}

/// How `failed_change` starts.
pub(super) const NOT_CHANGED: &str = "the database could not be changed: ";

/// Why a change to the shape of the database failed, when `answer_db` was asked
/// for one. A trial notes this: the app may keep it to itself, and it must not
/// pass on data it cannot take.
pub fn failed_change(request: &[u8], answer: &[u8]) -> Option<String> {
    let asked: Value = serde_json::from_slice(request).ok()?;
    let answer: Value = serde_json::from_slice(answer).ok()?;
    (asked["op"] == "migrate" && answer["ok"] == false).then(|| {
        let why = answer["error"].as_str().unwrap_or("no reason given");
        format!("{NOT_CHANGED}{why}")
    })
}
