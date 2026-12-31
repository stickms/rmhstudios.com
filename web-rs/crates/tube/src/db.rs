//! Postgres. Every parameter says its own type and no statement is kept, so a pooler that shares connections between
//! transactions (PgBouncer) is as good as the database itself. Times cross as milliseconds: in as
//! `to_timestamp($1::float8 / 1000) at time zone 'utc'`, out as `extract(epoch from …) * 1000`.

use std::str::FromStr;
use std::time::Duration;

use deadpool_postgres::{Manager, ManagerConfig, Object, Pool, RecyclingMethod, Runtime, Timeouts};
use tokio_postgres::config::{Host, SslMode};
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{NoTls, Row};

use crate::tls::{self, Mode};

pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// `connectionTimeoutMillis` of the Node pools.
const WAIT: Duration = Duration::from_secs(10);
const IDLE: Duration = Duration::from_secs(30);

pub type Arg<'a> = (&'a (dyn ToSql + Sync), Type);

pub fn text<T: ToSql + Sync>(value: &T) -> Arg<'_> {
    (value, Type::TEXT)
}
pub fn texts<T: ToSql + Sync>(value: &T) -> Arg<'_> {
    (value, Type::TEXT_ARRAY)
}
pub fn int<T: ToSql + Sync>(value: &T) -> Arg<'_> {
    (value, Type::INT4)
}
pub fn ints<T: ToSql + Sync>(value: &T) -> Arg<'_> {
    (value, Type::INT4_ARRAY)
}
pub fn float<T: ToSql + Sync>(value: &T) -> Arg<'_> {
    (value, Type::FLOAT8)
}
pub fn floats<T: ToSql + Sync>(value: &T) -> Arg<'_> {
    (value, Type::FLOAT8_ARRAY)
}
pub fn boolean<T: ToSql + Sync>(value: &T) -> Arg<'_> {
    (value, Type::BOOL)
}

#[derive(Clone)]
pub struct Db {
    pool: Pool,
}

impl Db {
    /// The error never holds the address, which holds a password.
    pub fn open(url: &str, size: usize) -> Result<Db, String> {
        let pgsslmode = std::env::var("PGSSLMODE").ok();
        let (mode, url) = tls::database(url, pgsslmode.as_deref())?;
        let mut config = tokio_postgres::Config::from_str(&url).map_err(|_| "is not an address")?;
        config.connect_timeout(WAIT);
        let managed = ManagerConfig { recycling_method: RecyclingMethod::Fast };
        let manager = match mode {
            Mode::Off => {
                config.ssl_mode(SslMode::Disable);
                Manager::from_config(config, NoTls, managed)
            }
            Mode::Verify(file) => {
                if !matches!(config.get_hosts(), [Host::Tcp(_)]) {
                    return Err("asks for TLS without one host name".to_owned());
                }
                if std::env::var("PGSSLNEGOTIATION").is_ok_and(|v| !v.is_empty() && v != "postgres") {
                    return Err("has PGSSLNEGOTIATION set, which Rust does not do".to_owned());
                }
                let connector = tls::connector(file.as_deref(), tls::extra_roots().as_deref())?;
                config.ssl_mode(SslMode::Require);
                Manager::from_config(config, tls::Postgres(connector), managed)
            }
        };
        let pool = Pool::builder(manager)
            .max_size(size)
            .runtime(Runtime::Tokio1)
            .timeouts(Timeouts { wait: Some(WAIT), create: Some(WAIT), recycle: Some(WAIT) })
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Db { pool })
    }

    pub fn tidy(&self) {
        self.pool.retain(|_, used| used.last_used() < IDLE);
    }

    pub fn state(&self) -> [usize; 4] {
        let status = self.pool.status();
        [status.size, status.available, status.waiting, status.max_size]
    }

    pub async fn query(&self, sql: &str, args: &[Arg<'_>]) -> Result<Vec<Row>, Error> {
        Ok(self.pool.get().await?.query_typed(sql, args).await?)
    }

    pub async fn execute(&self, sql: &str, args: &[Arg<'_>]) -> Result<u64, Error> {
        Ok(self
            .pool
            .get()
            .await?
            .query_typed_raw(sql, args.iter().map(|(v, t)| (*v, t.clone())))
            .await?
            .count_rows()
            .await?)
    }

    pub async fn begin(&self) -> Result<Tx, Error> {
        let connection = self.pool.get().await?;
        connection.batch_execute("begin").await?;
        Ok(Tx { connection: Some(connection) })
    }
}

trait CountRows {
    async fn count_rows(self) -> Result<u64, tokio_postgres::Error>;
}

impl CountRows for tokio_postgres::RowStream {
    async fn count_rows(self) -> Result<u64, tokio_postgres::Error> {
        use futures_util::TryStreamExt;
        let mut stream = std::pin::pin!(self);
        while stream.try_next().await?.is_some() {}
        Ok(stream.rows_affected().unwrap_or(0))
    }
}

/// Rolled back unless committed.
pub struct Tx {
    connection: Option<Object>,
}

impl Tx {
    pub async fn query(&self, sql: &str, args: &[Arg<'_>]) -> Result<Vec<Row>, Error> {
        let connection = self.connection.as_ref().ok_or("the transaction is over")?;
        Ok(connection.query_typed(sql, args).await?)
    }

    pub async fn commit(mut self) -> Result<(), Error> {
        self.connection.as_ref().ok_or("the transaction is over")?.batch_execute("commit").await?;
        // Only now is the connection fit for somebody else.
        drop(self.connection.take());
        Ok(())
    }
}

impl Drop for Tx {
    fn drop(&mut self) {
        // Closed and not given back, and Postgres rolls back.
        if let Some(connection) = self.connection.take() {
            drop(Object::take(connection));
        }
    }
}
