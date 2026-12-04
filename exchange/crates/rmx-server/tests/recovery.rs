//! Restart recovery: kill after the last committed batch, restart from snapshot + journal, and get the same
//! books, balances, positions, open orders and derived state.

mod common;

use axum::http::StatusCode;
use common::*;
use rmx_core::{symbol_id, INSTRUMENTS};
use rmx_server::App;
use serde_json::{json, Value};

/// Everything a restart must reproduce.
async fn fingerprint(app: &App, users: &[&str]) -> Value {
    let ids: Vec<(String, u64)> = {
        let m = app.state.members.lock().unwrap();
        users.iter().map(|u| (u.to_string(), m[*u].1)).collect()
    };
    app.state
        .actor
        .call(move |c| {
            let books: Vec<Value> = INSTRUMENTS
                .iter()
                .map(|i| c.book_json(symbol_id(i.symbol).unwrap(), 10_000))
                .map(|mut b| {
                    // `seq` counts published batches (timing-dependent), not engine state.
                    b.as_object_mut().unwrap().remove("ts");
                    b.as_object_mut().unwrap().remove("seq");
                    b
                })
                .collect();
            let accounts: Vec<Value> = ids
                .iter()
                .map(|(u, id)| {
                    let mut a = c.account_json(*id).unwrap();
                    a["openOrders"] = c.open_orders(*id, None).iter().map(|o| o.json()).collect();
                    json!({ "user": u, "account": a })
                })
                .collect();
            let mut ticker = c.ticker_json(symbol_id("RMHC").unwrap());
            ticker.as_object_mut().unwrap().remove("ts");
            json!({
                "seq": c.state.last_seq,
                "books": books,
                "accounts": accounts,
                "candles": c.state.candle("RMHC", "1m").map(|k| k.json(4)),
                "ticker": ticker,
                "fees": c.ex.engine().fees_collected(),
            })
        })
        .await
        .unwrap()
}

async fn trade_a_bit(app: &App, round: u32) {
    let px = |base: u32, k: u32| format!("{}.{:02}", base + k / 100, k % 100);
    for k in 0..12 {
        let (s, v) = call(
            app,
            "POST",
            "/v1/orders",
            Some("maker"),
            Some(order(
                "RMHC",
                "sell",
                "limit",
                "0.5",
                Some(&px(3, 20 + k + round)),
            )),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        let (s, v) = call(
            app,
            "POST",
            "/v1/orders",
            Some("taker"),
            Some(order(
                "RMHC",
                "buy",
                "limit",
                "0.25",
                Some(&px(3, k + round)),
            )),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
    }
    // Crossing orders: a market buy sweeps two levels, an IOC partially fills.
    call(
        app,
        "POST",
        "/v1/orders",
        Some("taker"),
        Some(order("RMHC", "buy", "market", "0.75", None)),
    )
    .await;
    let mut ioc = order("RMHC", "buy", "limit", "2", Some(&px(3, 24 + round)));
    ioc["tif"] = "ioc".into();
    call(app, "POST", "/v1/orders", Some("taker"), Some(ioc)).await;
    // Resting stock orders (stock sessions may be closed; they rest either way) and a cancel.
    let (_, o) = call(
        app,
        "POST",
        "/v1/orders",
        Some("taker"),
        Some(order("PEAR", "buy", "limit", "3", Some("150.00"))),
    )
    .await;
    call(
        app,
        "POST",
        "/v1/orders",
        Some("maker"),
        Some(order("MHRD", "sell", "limit", "2", Some("410.00"))),
    )
    .await;
    let (s, _) = call(
        app,
        "DELETE",
        &format!("/v1/orders/{}", o["id"].as_str().unwrap()),
        Some("taker"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn restart_replays_the_journal_without_a_snapshot() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    endow(&app, "maker", "RMHC", 500_000).await;
    endow(&app, "maker", "MHRD", 10).await;
    call(&app, "GET", "/v1/account", Some("taker"), None).await;
    trade_a_bit(&app, 0).await;
    let before = fingerprint(&app, &["maker", "taker"]).await;
    assert!(before["seq"].as_u64().unwrap() > 50);
    app.stop(false).await; // only the empty genesis snapshot: recovery is a full journal replay

    let seqs: Vec<i64> = sqlx::query_scalar("SELECT seq FROM exchange_snapshot")
        .fetch_all(&sqlx::PgPool::connect(&url).await.unwrap())
        .await
        .unwrap();
    assert_eq!(seqs, vec![0]);
    let app = start(&url).await;
    let after = fingerprint(&app, &["maker", "taker"]).await;
    assert_eq!(after, before);

    // And it keeps trading from there with ids that do not collide.
    let (s, o) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("taker"),
        Some(order("RMHC", "buy", "limit", "0.1", Some("1.00"))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let max_before = before["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|a| {
            a["account"]["openOrders"]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| o["id"].as_str().unwrap().parse::<u64>().unwrap())
        })
        .max()
        .unwrap();
    assert!(o["id"].as_str().unwrap().parse::<u64>().unwrap() > max_before);
    app.stop(false).await;
}

#[tokio::test]
async fn restart_from_snapshot_plus_journal_tail() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    endow(&app, "maker", "RMHC", 500_000).await;
    endow(&app, "maker", "MHRD", 10).await;
    call(&app, "GET", "/v1/account", Some("taker"), None).await;
    trade_a_bit(&app, 0).await;
    app.state.actor.call(|c| c.snapshot()).await.unwrap();
    trade_a_bit(&app, 50).await; // after the snapshot: only in the journal
    let before = fingerprint(&app, &["maker", "taker"]).await;
    app.stop(false).await;

    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let (snap_seq,): (i64,) = sqlx::query_as("SELECT max(seq) FROM exchange_snapshot")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (tail,): (i64,) = sqlx::query_as("SELECT count(*) FROM exchange_journal WHERE seq > $1")
        .bind(snap_seq)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        snap_seq > 0 && tail > 20,
        "snapshot at {snap_seq}, {tail} journal rows after it"
    );

    let app = start(&url).await;
    assert_eq!(fingerprint(&app, &["maker", "taker"]).await, before);
    // A graceful stop writes a final snapshot; the next start needs no replay and still matches.
    app.stop(true).await;
    let (snap2,): (i64,) = sqlx::query_as("SELECT max(seq) FROM exchange_snapshot")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(snap2 as u64, before["seq"].as_u64().unwrap());
    let app = start(&url).await;
    assert_eq!(fingerprint(&app, &["maker", "taker"]).await, before);
    app.stop(false).await;
}

#[tokio::test]
async fn a_corrupt_journal_refuses_to_start() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    endow(&app, "maker", "RMHC", 500_000).await;
    trade_a_bit(&app, 0).await;
    app.stop(false).await;
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    // Drop a command row from the middle: replay can no longer reproduce the sequence.
    sqlx::query("DELETE FROM exchange_journal WHERE seq = (SELECT min(seq) FROM exchange_journal WHERE event->'cmds' @> '[{\"cmd\": \"submit\"}]')")
        .execute(&pool)
        .await
        .unwrap();
    let r = rmx_server::App::start(rmx_server::Config {
        database_url: url.clone(),
        secret: SECRET.into(),
        season_seed: None,
        ticking: false,
        ws: Default::default(),
    })
    .await;
    assert!(
        r.is_err(),
        "startup must fail loudly on a journal it cannot reproduce"
    );
}

/// Runs the engine's timer by hand: `secs` of simulated time from now.
async fn tick_for(app: &App, secs: i64) {
    app.state
        .actor
        .call(move |c| {
            let t0 = rmx_server::core::now_ms();
            for k in 1..=secs * 4 {
                c.tick(t0 + k * 250);
            }
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn agents_make_markets_and_a_crash_restart_replays_their_orders() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let (firms,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM exchange_account WHERE is_bot AND firm_id IS NOT NULL",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(firms, 5, "one account per market-making firm");

    tick_for(&app, 30).await;
    // Crypto trades 24/7, so RMHC has a two-sided book whenever the test runs.
    let (s, book) = call(
        &app,
        "GET",
        "/v1/markets/RMHC/book?depth=5",
        Some("m"),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(
        !book["bids"].as_array().unwrap().is_empty()
            && !book["asks"].as_array().unwrap().is_empty(),
        "{book}"
    );
    let (s, v) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("m"),
        Some(order("RMHC", "buy", "market", "1", None)),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    flush(&app).await;
    let (_, fills) = call(&app, "GET", "/v1/fills", Some("m"), None).await;
    assert!(
        !fills.as_array().unwrap().is_empty(),
        "a member market order fills against the firms: {v}"
    );
    tick_for(&app, 5).await;
    let firm_stats = app
        .state
        .actor
        .call(|c| c.state.firm_samples.len())
        .await
        .unwrap();
    assert!(firm_stats > 0, "firm stats are sampled");
    let (_, public) = call(&app, "GET", "/v1/firms", Some("m"), None).await;
    assert_eq!(
        public,
        json!([]),
        "firm stats stay unpublished for 15 minutes"
    );

    flush(&app).await;
    let before = fingerprint(&app, &["m"]).await;
    app.stop(false).await;

    // Replay re-applies every journaled input, agents' orders included, or startup fails.
    let app = start(&url).await;
    let after = fingerprint(&app, &["m"]).await;
    assert_eq!(after["accounts"], before["accounts"]);
    assert!(after["seq"].as_u64() >= before["seq"].as_u64());
    tick_for(&app, 5).await;
    let (_, book) = call(
        &app,
        "GET",
        "/v1/markets/RMHC/book?depth=5",
        Some("m"),
        None,
    )
    .await;
    assert!(
        !book["bids"].as_array().unwrap().is_empty(),
        "the firms requote after a restart: {book}"
    );
    app.stop(false).await;
}

/// A crash after `upsert_member` wrote the member's row but before its `OpenAccount` reached the journal: the restart
/// must not trust the row, so the member's next request opens the account in the engine instead of `unknown_account`.
#[tokio::test]
async fn a_member_row_the_journal_never_opened_is_opened_on_next_use() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    app.stop(false).await;

    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let season: i64 = sqlx::query_scalar("SELECT id FROM exchange_season WHERE status = 'active'")
        .fetch_one(&pool)
        .await
        .unwrap();
    rmx_server::db::upsert_member(&pool, season, "ghost", 100_000_00)
        .await
        .unwrap();

    let app = start(&url).await;
    let (s, v) = call(&app, "GET", "/v1/account", Some("ghost"), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("ghost"),
        Some(order("RMHC", "buy", "limit", "0.1", Some("1.00"))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    app.stop(false).await;
}

/// Review S4: retention keeps the newest snapshots and the journal back to the oldest of them, so recovery can start
/// from any kept snapshot, and drops the rest once it is a day old.
#[tokio::test]
async fn retention_keeps_recent_snapshots_and_the_journal_they_need() {
    let Some(url) = fresh_db().await else { return };
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    for seq in [10i64, 20, 30, 40, 50, 60, 70] {
        sqlx::query("INSERT INTO exchange_snapshot (seq, state) VALUES ($1, '\\x00')")
            .bind(seq)
            .execute(&pool)
            .await
            .unwrap();
    }
    for seq in 1i64..=80 {
        sqlx::query("INSERT INTO exchange_journal (seq, ts, event) VALUES ($1, now() - interval '2 days', '{}')")
            .bind(seq)
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO exchange_journal (seq, ts, event) VALUES (5000, now(), '{}')")
        .execute(&pool)
        .await
        .unwrap();
    rmx_server::db::retention(&pool).await.unwrap();
    let snaps: Vec<i64> = sqlx::query_scalar("SELECT seq FROM exchange_snapshot ORDER BY seq")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(snaps, vec![30, 40, 50, 60, 70]);
    let first: i64 = sqlx::query_scalar("SELECT min(seq) FROM exchange_journal")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        first, 31,
        "old rows go up to and including the oldest kept snapshot"
    );
    let recent: i64 = sqlx::query_scalar("SELECT count(*) FROM exchange_journal WHERE seq = 5000")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(recent, 1);
}
