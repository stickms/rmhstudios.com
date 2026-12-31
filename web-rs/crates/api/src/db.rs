//! Postgres, under the limits of `lib/db.server.ts`.
//!
//! A statement says the type of each parameter itself (`Arg`), so one written once works both ways: prepared and kept on
//! its connection, or, behind a pooler that shares connections between transactions, sent whole each time.
//!
//! Cast an enum to `::text` in what you select and from `::text` in what you give (`$1::text::"Kind"`): the driver would
//! otherwise ask the database about the type first, on a connection a pooler may not give it twice.

use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use deadpool_postgres::{Manager, ManagerConfig, Object, Pool, RecyclingMethod, Runtime, Timeouts};
use tokio_postgres::error::SqlState;
use tokio_postgres::types::{FromSql, IsNull, ToSql, Type, private::BytesMut, to_sql_checked};
use tokio_postgres::{NoTls, Row};

use crate::fail::Fail;
use crate::js::{At, Big, Json};
use crate::metrics;

/// How long to wait for a connection. Past it the request fails, so that a full pool is not a queue.
const WAIT: Duration = Duration::from_secs(5);
/// A connection nobody has used for this long is closed.
const IDLE: Duration = Duration::from_secs(30);
/// How long a transaction may take before it is rolled back.
const TRANSACTION: Duration = Duration::from_secs(5);
/// Rust's own share of the server's connections. The deploy counts on it (`scripts/db-connection-budget.mjs`).
const MOST_CONNECTIONS: usize = 10;

#[derive(Clone)]
pub struct Db {
    pool: Pool,
    prepare: bool,
}

/// What a statement is given: a value with the type it is sent as.
pub trait Arg: ToSql + Sync {
    fn kind(&self) -> Type;
}

macro_rules! arg {
    ($($rust:ty => $sql:ident, $list:ident;)*) => { $(
        impl Arg for $rust { fn kind(&self) -> Type { Type::$sql } }
        impl Arg for Option<$rust> { fn kind(&self) -> Type { Type::$sql } }
        impl Arg for Vec<$rust> { fn kind(&self) -> Type { Type::$list } }
        impl Arg for &[$rust] { fn kind(&self) -> Type { Type::$list } }
    )* };
}
arg! {
    String => TEXT, TEXT_ARRAY;
    &str => TEXT, TEXT_ARRAY;
    i32 => INT4, INT4_ARRAY;
    i64 => INT8, INT8_ARRAY;
    f64 => FLOAT8, FLOAT8_ARRAY;
    bool => BOOL, BOOL_ARRAY;
    At => TIMESTAMP, TIMESTAMP_ARRAY;
    Json => JSONB, JSONB_ARRAY;
}

pub type Args<'a> = &'a [&'a dyn Arg];

/// A statement whose shape depends on what was asked. Values go in through `arg` alone, never into the text.
///
/// ```ignore
/// let mut sql = Sql::new("select id from news_article where status::text = 'PUBLISHED'");
/// if let Some(category) = category {
///     let category = sql.arg(category.to_owned());
///     sql.push(&format!(" and category = {category}"));
/// }
/// ```
#[derive(Default)]
pub struct Sql {
    pub text: String,
    args: Vec<Box<dyn Arg + Send>>,
}

impl Sql {
    pub fn new(text: &str) -> Sql {
        Sql { text: text.to_owned(), args: Vec::new() }
    }

    pub fn push(&mut self, text: &str) -> &mut Sql {
        self.text.push_str(text);
        self
    }

    /// Keeps a value for the statement, and gives its place in the text: `$3`.
    pub fn arg(&mut self, value: impl Arg + Send + 'static) -> String {
        self.args.push(Box::new(value));
        format!("${}", self.args.len())
    }

    /// What it was given, for a transaction to run it with.
    pub fn args(&self) -> Vec<&dyn Arg> {
        self.args.iter().map(|arg| &**arg as &dyn Arg).collect()
    }

    pub async fn all(&self, db: &Db, name: &'static str) -> Result<Vec<Row>, Fail> {
        db.all(name, &self.text, &self.args()).await
    }

    pub async fn one(&self, db: &Db, name: &'static str) -> Result<Option<Row>, Fail> {
        only(name, self.all(db, name).await?)
    }
}

/// Microseconds between 1970 and 2000, where Postgres counts from.
const EPOCH: i64 = 946_684_800_000_000;

impl<'a> FromSql<'a> for At {
    fn from_sql(kind: &Type, raw: &'a [u8]) -> Result<At, Box<dyn std::error::Error + Sync + Send>> {
        if *kind == Type::DATE {
            return Ok(At(i64::from(i32::from_be_bytes(raw.try_into()?)) * crate::js::DAY + EPOCH / 1000));
        }
        let micros = i64::from_be_bytes(raw.try_into()?);
        if matches!(micros, i64::MIN | i64::MAX) {
            return Err("infinity is no date".into());
        }
        Ok(At((micros + EPOCH).div_euclid(1000)))
    }

    fn accepts(kind: &Type) -> bool {
        matches!(*kind, Type::TIMESTAMP | Type::TIMESTAMPTZ | Type::DATE)
    }
}

impl ToSql for At {
    fn to_sql(&self, _: &Type, out: &mut BytesMut) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
        out.extend_from_slice(&(self.0 * 1000 - EPOCH).to_be_bytes());
        Ok(IsNull::No)
    }

    fn accepts(kind: &Type) -> bool {
        matches!(*kind, Type::TIMESTAMP | Type::TIMESTAMPTZ)
    }

    to_sql_checked!();
}

impl<'a> FromSql<'a> for Big {
    fn from_sql(kind: &Type, raw: &'a [u8]) -> Result<Big, Box<dyn std::error::Error + Sync + Send>> {
        i64::from_sql(kind, raw).map(Big)
    }

    fn accepts(kind: &Type) -> bool {
        *kind == Type::INT8
    }
}

impl<'a> FromSql<'a> for Json {
    fn from_sql(kind: &Type, raw: &'a [u8]) -> Result<Json, Box<dyn std::error::Error + Sync + Send>> {
        // `jsonb` is its text behind the number of its format.
        let text = if *kind == Type::JSONB { raw.strip_prefix(&[1]).ok_or("not jsonb")? } else { raw };
        Ok(serde_json::from_slice(text)?)
    }

    fn accepts(kind: &Type) -> bool {
        matches!(*kind, Type::JSON | Type::JSONB)
    }
}

impl ToSql for Json {
    fn to_sql(&self, kind: &Type, out: &mut BytesMut) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
        if *kind == Type::JSONB {
            out.extend_from_slice(&[1]);
        }
        out.extend_from_slice(&crate::js::stringify(self)?);
        Ok(IsNull::No)
    }

    fn accepts(kind: &Type) -> bool {
        matches!(*kind, Type::JSON | Type::JSONB)
    }

    to_sql_checked!();
}

/// Parameters of an address that the Node driver knows nothing of and this one refuses.
fn without_unknown(url: &str) -> Result<String, String> {
    let Some((base, query)) = url.split_once('?') else { return Ok(url.to_owned()) };
    let mut kept = Vec::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        match name {
            // Node checks the server's certificate for these. This crate speaks no TLS, and must not speak without it.
            "sslmode" if value != "disable" => return Err(format!("asks for sslmode={value}, and Rust has no TLS")),
            "ssl" if !matches!(value, "0" | "false") => return Err("asks for ssl, and Rust has no TLS".to_owned()),
            "options" | "application_name" => kept.push(pair),
            _ => {}
        }
    }
    Ok(if kept.is_empty() { base.to_owned() } else { format!("{base}?{}", kept.join("&")) })
}

/// The ports a pooler listens on by custom (`lib/db/query/session.ts`).
fn is_pooler(config: &tokio_postgres::Config) -> bool {
    config.get_ports().iter().any(|port| matches!(port, 6432 | 5433))
}

fn count(name: &str) -> Option<usize> {
    std::env::var(name).ok()?.trim().parse().ok().filter(|n| *n > 0)
}

impl Db {
    /// Connects when it is first asked something. The error never holds the address, which holds a password.
    pub fn open(url: &str, size: &str) -> Result<Db, String> {
        let mut config = tokio_postgres::Config::from_str(&without_unknown(url)?).map_err(|_| "is not an address")?;
        config.ssl_mode(tokio_postgres::config::SslMode::Disable);
        let pooler = is_pooler(&config);
        let prepare = match std::env::var("DATABASE_PREPARE").ok().filter(|asked| !asked.is_empty()) {
            Some(asked) => !matches!(asked.as_str(), "0" | "false"),
            None => !pooler,
        };
        // A pooler does not take these from a connection. There they belong to the database's role.
        if !pooler {
            let mut options = config.get_options().unwrap_or_default().to_owned();
            for (name, setting) in [
                ("DATABASE_STATEMENT_TIMEOUT_MS", "statement_timeout"),
                ("DATABASE_IDLE_TX_TIMEOUT_MS", "idle_in_transaction_session_timeout"),
            ] {
                if let Some(ms) = count(name) {
                    options.push_str(&format!(" -c {setting}={ms}"));
                }
            }
            if !options.is_empty() {
                config.options(options.trim());
            }
        }
        config.connect_timeout(WAIT);
        let size = count("WEB_RS_DATABASE_POOL_SIZE")
            .unwrap_or_else(|| MOST_CONNECTIONS.min(count(size).unwrap_or(MOST_CONNECTIONS)));
        let manager = Manager::from_config(config, NoTls, ManagerConfig { recycling_method: RecyclingMethod::Fast });
        let pool = Pool::builder(manager)
            .max_size(size)
            .runtime(Runtime::Tokio1)
            .timeouts(Timeouts { wait: Some(WAIT), create: Some(WAIT), recycle: Some(WAIT) })
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Db { pool, prepare })
    }

    /// Closes connections that are not used. For as long as the process lives.
    pub async fn tidy(self) {
        loop {
            tokio::time::sleep(IDLE / 3).await;
            self.pool.retain(|_, use_of| use_of.last_used() < IDLE);
        }
    }

    /// Open connections, free ones, requests waiting for one, and the most there can be.
    pub fn state(&self) -> [usize; 4] {
        let status = self.pool.status();
        [status.size, status.available, status.waiting, status.max_size]
    }

    async fn connection(&self) -> Result<Held, Fail> {
        let connection = self.pool.get().await.map(|connection| Held { connection: Some(connection), busy: false });
        connection.map_err(|error| match error {
            deadpool_postgres::PoolError::Backend(error) => error.into(),
            error => Fail::broke(format_args!("no database connection: {error}")),
        })
    }

    /// Every row. `name` is what the statement is called in the metrics, such as `session.byToken`.
    pub async fn all(&self, name: &'static str, sql: &str, args: Args<'_>) -> Result<Vec<Row>, Fail> {
        let mut connection = self.connection().await?;
        connection.busy = true;
        let rows = run(&connection, self.prepare, name, sql, args).await;
        connection.busy = false;
        rows
    }

    /// The one row, or none. More than one is a mistake in the statement.
    pub async fn one(&self, name: &'static str, sql: &str, args: Args<'_>) -> Result<Option<Row>, Fail> {
        only(name, self.all(name, sql, args).await?)
    }

    /// A transaction. It is rolled back unless it is committed, also when the request is given up.
    pub async fn begin(&self) -> Result<Tx, Fail> {
        // Before `begin` is sent: should this be given up while it is on its way, the connection must not go back.
        let tx = Tx {
            connection: Some(self.connection().await?),
            prepare: self.prepare,
            until: Instant::now() + TRANSACTION,
            failed: AtomicBool::new(false),
            running: AtomicUsize::new(0),
        };
        if let Some(connection) = &tx.connection {
            connection.batch_execute("begin").await?;
        }
        Ok(tx)
    }
}

fn only(name: &str, mut rows: Vec<Row>) -> Result<Option<Row>, Fail> {
    if rows.len() > 1 {
        return Err(Fail::broke(format_args!("{name} found {} rows and not one", rows.len())));
    }
    Ok(rows.pop())
}

/// A connection out of the pool. It goes back only when nothing is running on it: whoever got it next would wait for a
/// query that nobody reads.
struct Held {
    connection: Option<Object>,
    busy: bool,
}

impl std::ops::Deref for Held {
    type Target = Object;
    fn deref(&self) -> &Object {
        self.connection.as_ref().expect("it is there until it is dropped")
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.busy
            && let Some(connection) = self.connection.take()
        {
            close(connection, true);
        }
    }
}

/// Takes a connection out of the pool for good, and stops what is `running` on it.
fn close(connection: Object, running: bool) {
    if running && let Ok(runtime) = tokio::runtime::Handle::try_current() {
        let cancel = connection.cancel_token();
        // It may have ended by itself meanwhile.
        runtime.spawn(async move { drop(cancel.cancel_query(NoTls).await) });
    }
    drop(Object::take(connection));
}

pub struct Tx {
    connection: Option<Held>,
    prepare: bool,
    until: Instant,
    /// A statement failed: nothing of it will be kept.
    failed: AtomicBool,
    /// Statements that are under way.
    running: AtomicUsize,
}

impl Tx {
    pub async fn all(&self, name: &'static str, sql: &str, args: Args<'_>) -> Result<Vec<Row>, Fail> {
        let Some(connection) = &self.connection else { return Err(Fail::broke("the transaction is over")) };
        // Counted down only by a statement that ended: one that was given up is still running when the transaction is
        // dropped, and is stopped there.
        self.running.fetch_add(1, Ordering::Relaxed);
        let work = async {
            let rows = run_once(connection, self.prepare, name, sql, args).await;
            self.running.fetch_sub(1, Ordering::Relaxed);
            rows
        };
        let rows = tokio::time::timeout_at(self.until.into(), work)
            .await
            .map_err(|_| Fail::broke(format_args!("the transaction took over {TRANSACTION:?}, in {name}")))
            .and_then(|rows| rows.map_err(Fail::from));
        if rows.is_err() {
            self.failed.store(true, Ordering::Relaxed);
        }
        rows
    }

    pub async fn one(&self, name: &'static str, sql: &str, args: Args<'_>) -> Result<Option<Row>, Fail> {
        only(name, self.all(name, sql, args).await?)
    }

    pub async fn commit(mut self) -> Result<(), Fail> {
        let Some(connection) = &self.connection else { return Err(Fail::broke("the transaction is over")) };
        // Postgres takes `commit` after a failed statement for a rollback, and reports no error.
        if self.failed.load(Ordering::Relaxed) {
            return Err(Fail::broke("a statement of the transaction failed, so it is rolled back"));
        }
        connection.batch_execute("commit").await?;
        // Only now is the connection fit for somebody else.
        drop(self.connection.take());
        Ok(())
    }
}

impl Drop for Tx {
    fn drop(&mut self) {
        // Not committed: the connection is closed and not given back, and Postgres rolls back.
        if let Some(connection) = self.connection.take().and_then(|mut held| held.connection.take()) {
            close(connection, self.running.load(Ordering::Relaxed) > 0);
        }
    }
}

async fn run(
    connection: &Object,
    prepare: bool,
    name: &'static str,
    sql: &str,
    args: Args<'_>,
) -> Result<Vec<Row>, Fail> {
    match run_once(connection, prepare, name, sql, args).await {
        // The table changed under a kept statement (a migration), or the connection has lost it.
        Err(error)
            if prepare
                && error.code().is_some_and(|code| {
                    *code == SqlState::FEATURE_NOT_SUPPORTED || *code == SqlState::INVALID_SQL_STATEMENT_NAME
                }) =>
        {
            connection.statement_cache.clear();
            Ok(run_once(connection, prepare, name, sql, args).await?)
        }
        other => Ok(other?),
    }
}

async fn run_once(
    connection: &Object,
    prepare: bool,
    name: &'static str,
    sql: &str,
    args: Args<'_>,
) -> Result<Vec<Row>, tokio_postgres::Error> {
    let started = Instant::now();
    let kinds: Vec<Type> = args.iter().map(|arg| arg.kind()).collect();
    let rows = if prepare {
        let statement = connection.prepare_typed_cached(sql, &kinds).await;
        match statement {
            Ok(statement) => {
                let values: Vec<&(dyn ToSql + Sync)> = args.iter().map(|arg| *arg as &(dyn ToSql + Sync)).collect();
                connection.query(&statement, &values).await
            }
            Err(error) => Err(error),
        }
    } else {
        let values: Vec<(&(dyn ToSql + Sync), Type)> =
            args.iter().zip(kinds).map(|(arg, kind)| (*arg as &(dyn ToSql + Sync), kind)).collect();
        connection.query_typed(sql, &values).await
    };
    metrics::query(name, started.elapsed(), rows.is_ok());
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_that_asks_for_tls_is_refused() {
        for url in
            ["postgres://a:b@h/d?sslmode=require", "postgres://h/d?x=1&sslmode=verify-full", "postgres://h/d?ssl=true"]
        {
            assert!(without_unknown(url).is_err(), "{url}");
        }
        assert_eq!(without_unknown("postgres://h/d?schema=public&sslmode=disable").unwrap(), "postgres://h/d");
        assert_eq!(
            without_unknown("postgres://h/d?options=-c%20lock_timeout%3D5s&pgbouncer=true").unwrap(),
            "postgres://h/d?options=-c%20lock_timeout%3D5s"
        );
    }

    #[test]
    fn a_pooler_is_known_by_its_port() {
        let of = |url: &str| is_pooler(&tokio_postgres::Config::from_str(url).unwrap());
        assert!(of("postgres://h:6432/d") && !of("postgres://h:5432/d") && !of("postgres://h/d"));
    }
    /// With a database at `DATABASE_URL`, as `machine.sh check` has one. CI has none here.
    fn one_connection() -> Option<Db> {
        let url = std::env::var("DATABASE_URL").ok().filter(|url| !url.is_empty())?;
        let mut db = Db::open(&url, "").unwrap();
        db.pool.resize(1);
        db.prepare = true;
        Some(db)
    }

    async fn sleepers(db: &Db, mark: &str) -> i64 {
        let sql = "select count(*) from pg_stat_activity where state = 'active' and pid <> pg_backend_pid()
            and position($1 in query) > 0";
        db.one("test.sleepers", sql, &[&mark]).await.unwrap().unwrap().try_get(0).unwrap()
    }

    #[tokio::test]
    async fn a_query_that_was_given_up_keeps_nobody_waiting() {
        let Some(db) = one_connection() else { return };
        let brief = Duration::from_millis(200);
        let given_up = db.all("test.sleep", "select pg_sleep(20) /* given up */", &[]);
        assert!(tokio::time::timeout(brief, given_up).await.is_err());
        // The next one gets another connection, at once.
        let next = tokio::time::timeout(Duration::from_secs(2), db.one("test.one", "select 1", &[]));
        assert!(next.await.unwrap().unwrap().is_some());

        let tx = db.begin().await.unwrap();
        let given_up = tx.all("test.sleep", "select pg_sleep(20) /* in a transaction */", &[]);
        assert!(tokio::time::timeout(brief, given_up).await.is_err());
        drop(tx);
        tokio::time::sleep(brief).await;
        // And the server was told to stop both.
        for mark in ["given up */", "in a transaction */"] {
            assert_eq!(sleepers(&db, mark).await, 0, "{mark}");
        }
    }

    #[tokio::test]
    async fn a_transaction_that_was_never_begun_leaves_nothing_open() {
        let Some(db) = one_connection() else { return };
        // Given up at every point of its way in.
        for steps in 0..6 {
            let mut begin = Box::pin(db.begin());
            for _ in 0..steps {
                if futures_util::FutureExt::now_or_never(&mut begin).is_some() {
                    break;
                }
                tokio::task::yield_now().await;
            }
            drop(begin);
            // `now()` stands still within a transaction.
            let mut moments = [At(0); 2];
            for moment in &mut moments {
                tokio::time::sleep(Duration::from_millis(5)).await;
                let row = db.one("test.now", "select now()", &[]).await.unwrap().unwrap();
                *moment = row.get(0);
            }
            assert_ne!(moments[0], moments[1], "after {steps} steps");
        }
    }
}
