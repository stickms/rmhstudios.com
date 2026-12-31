//! The database: the `SELECT 1` probe and the reads of pg-boss's tables and of the daily puzzles (cmd/status/dbprobe.go).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use tokio::sync::Mutex;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, Row};
use tokio_postgres_rustls::MakeRustlsConnect;

use crate::model::{CustomProbe, ProbeResult, Status};
use crate::notify::{Heartbeat, QUEUE_HEARTBEAT, Reader, job_queues};

/// `sslmode=prefer` and `require` encrypt and check nothing, as pgx and libpq have it.
#[derive(Debug)]
struct AnyCertificate(rustls::crypto::WebPkiSupportedAlgorithms);

impl ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &CertificateDer,
        _: &[CertificateDer],
        _: &ServerName,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0)
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.supported_schemes()
    }
}

// ring and not aws-lc: it needs no more than a C compiler in the image.
#[allow(deprecated)]
fn connector() -> Option<MakeRustlsConnect> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let algorithms = provider.signature_verification_algorithms;
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .ok()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(AnyCertificate(algorithms)))
        .with_no_client_auth();
    Some(MakeRustlsConnect::new(config))
}

/// A failure, in words that name no role, database, host or address: the status page is public.
struct Failure {
    public: String,
    full: String,
}

fn failure(connecting: bool, e: &tokio_postgres::Error) -> Failure {
    let what = if connecting { "connection failed" } else { "query failed" };
    let public = match e.code() {
        Some(code) => format!("{what} (SQLSTATE {})", code.code()),
        None => what.to_string(),
    };
    let full = std::error::Error::source(e).map_or_else(|| e.to_string(), |s| format!("{e}: {s}"));
    Failure { public, full }
}

fn timed_out() -> Failure {
    Failure { public: "timeout".into(), full: "timeout".into() }
}

/// One connection, made on first use and made again once it is gone.
struct Db {
    dsn: String,
    timeout: Duration,
    client: Mutex<Option<Arc<Client>>>,
}

impl Db {
    fn new(dsn: &str, timeout: Duration) -> Arc<Db> {
        Arc::new(Db { dsn: dsn.into(), timeout, client: Mutex::new(None) })
    }

    async fn client(&self) -> Result<Arc<Client>, Failure> {
        let mut held = self.client.lock().await;
        if let Some(c) = held.as_ref().filter(|c| !c.is_closed()) {
            return Ok(c.clone());
        }
        let mut config: tokio_postgres::Config = self.dsn.parse().map_err(|e: tokio_postgres::Error| Failure {
            public: "configuration error".into(),
            full: e.to_string(),
        })?;
        config.connect_timeout(self.timeout);
        let Some(tls) = connector() else { return Err(timed_out()) };
        let (client, connection) = config.connect(tls).await.map_err(|e| failure(true, &e))?;
        tokio::spawn(connection);
        let client = Arc::new(client);
        *held = Some(client.clone());
        Ok(client)
    }

    /// The limit is on a task of its own, so no query is dropped half read.
    async fn query(self: Arc<Db>, sql: String, args: Vec<Box<dyn ToSql + Sync + Send>>) -> Result<Vec<Row>, Failure> {
        let db = self.clone();
        let task = tokio::spawn(async move {
            let client = db.client().await?;
            let params: Vec<&(dyn ToSql + Sync)> = args.iter().map(|a| &**a as &(dyn ToSql + Sync)).collect();
            client.query(sql.as_str(), &params).await.map_err(|e| failure(false, &e))
        });
        match tokio::time::timeout(self.timeout, task).await {
            Ok(Ok(result)) => result,
            _ => {
                if let Ok(mut held) = self.client.try_lock() {
                    *held = None;
                }
                Err(timed_out())
            }
        }
    }
}

/// The Database probe: up with `SELECT 1 ok`, else down with a public word for why.
pub fn probe(dsn: &str, timeout: Duration) -> CustomProbe {
    let db = Db::new(dsn, timeout);
    // A long outage is logged once, not at every probe.
    let last = Arc::new(std::sync::Mutex::new(String::new()));
    Arc::new(move || {
        let (db, last) = (db.clone(), last.clone());
        Box::pin(async move {
            let start = Instant::now();
            match db.query("SELECT 1".into(), Vec::new()).await {
                Ok(_) => {
                    last.lock().unwrap_or_else(|e| e.into_inner()).clear();
                    ProbeResult {
                        status: Status::Up,
                        latency_ms: Some(start.elapsed().as_millis() as i64),
                        detail: "SELECT 1 ok".into(),
                    }
                }
                Err(f) => {
                    let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
                    if *last != f.full {
                        crate::LOG.warn("database probe failed", &[("error", f.full.clone().into())]);
                        *last = f.full;
                    }
                    ProbeResult { status: Status::Down, latency_ms: None, detail: f.public }
                }
            }
        })
    })
}

/// PGBOSS_SCHEMA when it is a plain name, else `None`: it is written into a query.
pub fn pgboss_schema(value: &str) -> Option<String> {
    let schema = if value.is_empty() { "pgboss" } else { value };
    let ok = schema.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && schema.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    ok.then(|| schema.to_string())
}

/// The last completed run of each queue.
pub fn job_freshness(dsn: &str, schema: &str, timeout: Duration) -> Reader<HashMap<String, i64>> {
    let db = Db::new(dsn, timeout);
    let sql = format!(
        "SELECT name::text, (extract(epoch from max(completed_on)) * 1000)::bigint FROM {schema}.job WHERE name = ANY($1::text[]) AND state = 'completed' GROUP BY name"
    );
    Arc::new(move || {
        let (db, sql) = (db.clone(), sql.clone());
        Box::pin(async move {
            let rows = db.query(sql, vec![Box::new(job_queues())]).await.map_err(|f| f.full)?;
            let mut out = HashMap::new();
            for row in rows {
                let name: String = row.try_get(0).map_err(|e| e.to_string())?;
                if let Some(at) = row.try_get::<_, Option<i64>>(1).map_err(|e| e.to_string())? {
                    out.insert(name, at);
                }
            }
            Ok(out)
        })
    })
}

pub fn heartbeat_query(schema: &str) -> String {
    format!(
        "SELECT EXISTS (SELECT 1 FROM {schema}.schedule WHERE name = $1),\n\t\t(SELECT (extract(epoch from max(completed_on)) * 1000)::bigint FROM {schema}.job WHERE name = $1 AND state = 'completed')"
    )
}

pub fn discord_heartbeat(dsn: &str, schema: &str, timeout: Duration) -> Reader<Heartbeat> {
    let db = Db::new(dsn, timeout);
    let sql = heartbeat_query(schema);
    Arc::new(move || {
        let (db, sql) = (db.clone(), sql.clone());
        Box::pin(async move {
            let rows = db.query(sql, vec![Box::new(QUEUE_HEARTBEAT)]).await.map_err(|f| f.full)?;
            let row = rows.first().ok_or("no rows")?;
            Ok(Heartbeat {
                scheduled: row.try_get(0).map_err(|e| e.to_string())?,
                last_completed: row.try_get(1).map_err(|e| e.to_string())?,
            })
        })
    })
}

/// The latest UTC day for which all six daily puzzle modes exist.
pub fn puzzles_ready_for(dsn: &str, timeout: Duration) -> Reader<Option<i64>> {
    let db = Db::new(dsn, timeout);
    const SQL: &str = r#"SELECT to_char(max("date"), 'YYYY-MM-DD') FROM (
		SELECT "date" FROM doctrine_puzzle
		WHERE "date" >= ((now() AT TIME ZONE 'utc')::date - 2)
		GROUP BY "date" HAVING count(DISTINCT "mode") >= 6) d"#;
    Arc::new(move || {
        let db = db.clone();
        Box::pin(async move {
            let rows = db.query(SQL.into(), Vec::new()).await.map_err(|f| f.full)?;
            let row = rows.first().ok_or("no rows")?;
            let day: Option<String> = row.try_get(0).map_err(|e| e.to_string())?;
            Ok(day.and_then(|d| site_svc::gotime::parse_day(&d)))
        })
    })
}
