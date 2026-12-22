#![allow(dead_code)]
//! Test harness: a fresh Postgres database per test with the committed Prisma migrations applied, and an
//! in-process server. Needs `RMX_TEST_DATABASE_URL` (an admin URL, e.g.
//! `postgres://rmx@127.0.0.1:55432/postgres`); without it the database tests print a skip note and pass.

use std::sync::atomic::{AtomicU32, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use rmx_server::exchange::Cmd;
use rmx_server::{App, Config};
use serde_json::Value;
use sqlx::{Connection, PgConnection};
use tower::ServiceExt;

pub const SECRET: &str = "test-internal-secret";
static N: AtomicU32 = AtomicU32::new(0);

/// A new empty database with the exchange migrations, or None when no test Postgres is configured.
pub async fn fresh_db() -> Option<String> {
    let Ok(admin) = std::env::var("RMX_TEST_DATABASE_URL") else {
        eprintln!("SKIP: set RMX_TEST_DATABASE_URL to run database tests");
        return None;
    };
    let name = format!(
        "rmx_t_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    );
    let mut c = PgConnection::connect(&admin).await.expect("connect admin");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP DATABASE IF EXISTS {name}")))
        .execute(&mut c)
        .await
        .unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut c)
        .await
        .unwrap();
    let url = match admin.rfind('/') {
        Some(i) => format!("{}/{name}", &admin[..i]),
        None => panic!("admin url needs a database path"),
    };
    let mut db = PgConnection::connect(&url).await.unwrap();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../prisma/migrations");
    for m in [
        "20270112090000_exchange",
        "20270113090000_exchange_firms",
        "20270114090000_exchange_archive",
    ] {
        let sql = std::fs::read_to_string(format!("{root}/{m}/migration.sql")).unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&mut db).await.unwrap();
    }
    Some(url)
}

pub async fn start(url: &str) -> App {
    start_with(url, Default::default()).await
}

pub async fn start_with(url: &str, ws: rmx_server::ws::WsLimits) -> App {
    App::start(Config {
        database_url: url.into(),
        secret: SECRET.into(),
        season_seed: Some(7),
        ticking: false,
        ws,
        archive_dir: None,
    })
    .await
    .expect("start")
}

pub async fn call(
    app: &App,
    method: &str,
    path: &str,
    user: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    call_with(app, method, path, Some(SECRET), user, body).await
}

pub async fn call_with(
    app: &App,
    method: &str,
    path: &str,
    secret: Option<&str>,
    user: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(path);
    if let Some(s) = secret {
        b = b.header("X-RMX-Internal", s);
    }
    if let Some(u) = user {
        b = b.header("X-RMX-Account", u);
    }
    let req = match body {
        Some(v) => b
            .header("Content-Type", "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let res = app.router.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Waits until everything the engine produced so far is committed.
pub async fn flush(app: &App) {
    if let Some(rx) = app.state.actor.call(|c| c.persist_flush()).await.unwrap() {
        rx.await.unwrap();
    }
}

/// Gives `user` a holding directly (what a season endowment or a bot would do).
pub async fn endow(app: &App, user: &str, symbol: &str, qty: i64) -> u64 {
    let (s, _) = call(app, "GET", "/v1/account", Some(user), None).await;
    assert_eq!(s, StatusCode::OK);
    let id = app.state.members.lock().unwrap().get(user).unwrap().1;
    let sym = rmx_core::symbol_id(symbol).unwrap();
    app.state
        .actor
        .call(move |c| {
            c.run(Cmd::SetPosition {
                account: id,
                symbol: sym,
                qty,
            })
        })
        .await
        .unwrap()
        .unwrap();
    id
}

pub fn order(symbol: &str, side: &str, ty: &str, qty: &str, price: Option<&str>) -> Value {
    let mut v =
        serde_json::json!({ "symbol": symbol, "side": side, "type": ty, "qty": qty, "tif": "gtc" });
    if let Some(p) = price {
        v["price"] = p.into();
    }
    v
}
