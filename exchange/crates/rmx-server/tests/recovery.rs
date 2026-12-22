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
        archive_dir: None,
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
    rmx_server::db::upsert_member(&pool, season, "ghost", 10_000_000)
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

/// Review S4: retention keeps the newest snapshots, the journal back to the oldest of them plus a 2-hour margin (in
/// batches, so a large backlog takes several statements), and the trade tape for 7 days and then until its UTC day
/// has a verified archive object (spec "Research archive").
#[tokio::test]
async fn retention_keeps_recent_snapshots_the_journal_they_need_and_a_week_of_trades() {
    let Some(url) = fresh_db().await else { return };
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    // Snapshots at 30_000, 30_010, ..., 30_060: the newest five start at 30_020.
    sqlx::query("INSERT INTO exchange_snapshot (seq, state) SELECT s, '\\x00' FROM generate_series(30000, 30060, 10) s")
        .execute(&pool)
        .await
        .unwrap();
    // 30_100 journal rows a day old, more than three delete batches below the oldest kept snapshot...
    sqlx::query(
        "INSERT INTO exchange_journal (seq, ts, event) SELECT s, now() - interval '1 day', '{}' FROM generate_series(1, 30100) s",
    )
    .execute(&pool)
    .await
    .unwrap();
    // ...except the first five, written an hour ago: inside the margin.
    sqlx::query("UPDATE exchange_journal SET ts = now() - interval '1 hour' WHERE seq <= 5")
        .execute(&pool)
        .await
        .unwrap();
    // 1: past the week and archived (goes); 3: past the week, its day not archived (stays); 2: inside the week, its
    // day archived (stays).
    for (id, age) in [(1i64, "9 days"), (3, "8 days"), (2, "6 days")] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO exchange_trade (id, seq, symbol, price, qty, aggressor, maker_order_id, taker_order_id, ts)
             VALUES ($1, $1, 'RMHC', 100, 1, 'buy', 1, 2, now() - interval '{age}')"
        )))
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    }
    for age in ["9 days", "6 days"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO exchange_archive (dataset, day, key, bytes, md5, rows)
             VALUES ('trades', ((now() - interval '{age}') AT TIME ZONE 'UTC')::date, 'k', 1, 'm', 1)"
        )))
        .execute(&pool)
        .await
        .unwrap();
    }
    // Another dataset's row for trade 3's day does not release it.
    sqlx::query(
        "INSERT INTO exchange_archive (dataset, day, key, bytes, md5, rows)
         VALUES ('news', ((now() - interval '8 days') AT TIME ZONE 'UTC')::date, 'k', 1, 'm', 1)",
    )
    .execute(&pool)
    .await
    .unwrap();
    rmx_server::db::retention(&pool).await.unwrap();

    let snaps: Vec<i64> = sqlx::query_scalar("SELECT seq FROM exchange_snapshot ORDER BY seq")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(snaps, vec![30_020, 30_030, 30_040, 30_050, 30_060]);
    let below: i64 = sqlx::query_scalar("SELECT count(*) FROM exchange_journal WHERE seq <= 30020")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        below, 5,
        "only the rows inside the 2-hour margin stay below the oldest kept snapshot"
    );
    let above: i64 = sqlx::query_scalar("SELECT count(*) FROM exchange_journal WHERE seq > 30020")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(above, 80, "everything recovery needs stays");
    let trades: Vec<i64> = sqlx::query_scalar("SELECT id FROM exchange_trade ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        trades,
        vec![2, 3],
        "the tape keeps 7 days, and an unarchived day until it is archived"
    );
    let days = rmx_server::db::archived_days(&pool, &["news", "bbo"])
        .await
        .unwrap();
    assert_eq!(days.len(), 1);
    assert!(days.iter().all(|(d, day)| d == "news" && day.len() == 10));
}

async fn fine_bars(app: &App) -> Vec<Value> {
    let mut all = Vec::new();
    for iv in ["1s", "5s", "15s"] {
        let (s, v) = call(
            app,
            "GET",
            &format!("/v1/markets/RMHC/candles?interval={iv}"),
            None,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{v}");
        assert!(!v.as_array().unwrap().is_empty(), "{iv} has bars");
        all.push(v);
    }
    all
}

/// The memory-only 1s/5s/15s bars: the trades before the snapshot come back from `exchange_trade`, the journal tail
/// from the replay, and the bucket they share is merged, so a restart serves the same bars it served before.
#[tokio::test]
async fn sub_minute_candles_are_rebuilt_from_trades_on_restart() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    endow(&app, "maker", "RMHC", 500_000).await;
    endow(&app, "maker", "MHRD", 10).await;
    call(&app, "GET", "/v1/account", Some("taker"), None).await;
    trade_a_bit(&app, 0).await;
    app.state.actor.call(|c| c.snapshot()).await.unwrap();
    trade_a_bit(&app, 50).await;
    flush(&app).await;
    let before = fine_bars(&app).await;
    app.stop(false).await;

    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let (stored,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM exchange_candle WHERE interval IN ('1s', '5s', '15s')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored, 0, "sub-minute bars are never written");

    let app = start(&url).await;
    assert_eq!(fine_bars(&app).await, before);
    app.stop(false).await;
}

/// Taker bids, a member sells beyond what it holds (a short), part of it is covered.
async fn short_a_bit(app: &App, round: u32) {
    let px = format!("3.{:02}", 10 + round);
    let (s, v) = call(
        app,
        "POST",
        "/v1/orders",
        Some("taker"),
        Some(order("RMHC", "buy", "limit", "2", Some(&px))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let (s, v) = call(
        app,
        "POST",
        "/v1/orders",
        Some("shorty"),
        Some(order("RMHC", "sell", "limit", "2", Some(&px))),
    )
    .await;
    assert_eq!(
        (s, v["status"].as_str()),
        (StatusCode::CREATED, Some("filled")),
        "{v}"
    );
    let (s, v) = call(
        app,
        "POST",
        "/v1/orders",
        Some("maker"),
        Some(order("RMHC", "sell", "limit", "0.5", Some("3.05"))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let (s, v) = call(
        app,
        "POST",
        "/v1/orders",
        Some("shorty"),
        Some(order("RMHC", "buy", "limit", "0.5", Some("3.05"))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    // A resting short (its margin held) and a resting cover (borrowing collateral).
    call(
        app,
        "POST",
        "/v1/orders",
        Some("shorty"),
        Some(order("RMHC", "sell", "limit", "1", Some("9.00"))),
    )
    .await;
    call(
        app,
        "POST",
        "/v1/orders",
        Some("shorty"),
        Some(order("RMHC", "buy", "limit", "0.5", Some("1.00"))),
    )
    .await;
}

#[tokio::test]
async fn shorts_in_the_journal_replay_after_a_restart() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    endow(&app, "maker", "RMHC", 500_000).await;
    for u in ["taker", "shorty"] {
        call(&app, "GET", "/v1/account", Some(u), None).await;
    }
    short_a_bit(&app, 0).await;
    app.state.actor.call(|c| c.snapshot()).await.unwrap();
    short_a_bit(&app, 5).await; // only in the journal
    let before = fingerprint(&app, &["maker", "taker", "shorty"]).await;
    let shorty = &before["accounts"][2]["account"];
    assert_eq!(shorty["positions"][0]["qty"], "-3.0000");
    assert_ne!(shorty["marginUsed"], "0.00");
    app.stop(false).await;
    let app = start(&url).await;
    assert_eq!(
        fingerprint(&app, &["maker", "taker", "shorty"]).await,
        before
    );
    app.stop(false).await;
}

/// Production upgrade: a snapshot written before shorting existed (no version, no marks), and a journal tail
/// in which a member's oversell was refused. The replay must refuse it again; shorting is on afterwards.
#[tokio::test]
async fn a_v1_snapshot_and_journal_restart_cleanly_then_shorting_is_on() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    endow(&app, "maker", "RMHC", 500_000).await;
    call(&app, "GET", "/v1/account", Some("taker"), None).await;
    app.state
        .actor
        .call(|c| {
            let _ = c.run(rmx_server::exchange::Cmd::SetShorting { on: false });
        })
        .await
        .unwrap();
    trade_a_bit(&app, 0).await;
    // The snapshot as v1 wrote it.
    let (seq, bytes) = app
        .state
        .actor
        .call(|c| {
            c.snapshot();
            (c.state.last_seq, c.snapshot_bytes())
        })
        .await
        .unwrap();
    let mut v: Value = serde_json::from_slice(&bytes).unwrap();
    v.as_object_mut().unwrap().remove("version");
    let eng = v["engine"].as_object_mut().unwrap();
    for k in ["shorting", "marks", "short_accounts"] {
        eng.remove(k);
    }
    eng["schedule"]
        .as_object_mut()
        .unwrap()
        .remove("borrow_rate");
    // In the tail: an oversell v1 refused.
    let (s, e) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("taker"),
        Some(order("RMHC", "sell", "limit", "100", Some("3.00"))),
    )
    .await;
    assert_eq!(
        (s.as_u16(), e["error"]["code"].as_str()),
        (400, Some("insufficient_position"))
    );
    trade_a_bit(&app, 50).await;
    let before = fingerprint(&app, &["maker", "taker"]).await;
    app.stop(false).await;

    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    sqlx::query("UPDATE exchange_snapshot SET state = $1 WHERE seq = $2")
        .bind(serde_json::to_vec(&v).unwrap())
        .bind(seq as i64)
        .execute(&pool)
        .await
        .unwrap();
    let app = start(&url).await;
    assert_eq!(fingerprint(&app, &["maker", "taker"]).await, before);
    assert!(app
        .state
        .actor
        .call(|c| c.ex.engine().shorting())
        .await
        .unwrap());
    let (s, o) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("taker"),
        Some(order("RMHC", "sell", "limit", "100", Some("9.00"))),
    )
    .await;
    assert_eq!(
        (s, o["status"].as_str()),
        (StatusCode::CREATED, Some("open")),
        "{o}"
    );
    app.stop(false).await;
}

/// What the Street publishes per firm, read live from the driver.
async fn firm_stats(app: &App) -> Vec<rmx_server::driver::FirmStats> {
    app.state
        .actor
        .call(|c| {
            let d = &mut c.driver;
            c.ex.lend(|e| (d.firm_stats(e), Vec::new()))
        })
        .await
        .unwrap()
}

/// Agents trade for a minute, the snapshot is taken, then a member's market buys hit the firms (journal only).
/// Returns the snapshot's seq and the firm stats just before the stop.
async fn trade_snapshot_then_buy(app: &App) -> (u64, Vec<rmx_server::driver::FirmStats>) {
    tick_for(app, 60).await;
    let seq = app
        .state
        .actor
        .call(|c| {
            c.snapshot();
            c.state.last_seq
        })
        .await
        .unwrap();
    call(app, "GET", "/v1/account", Some("m"), None).await;
    for sym in ["RMHC", "RMEME", "HODL"] {
        let (s, v) = call(
            app,
            "POST",
            "/v1/orders",
            Some("m"),
            Some(order(sym, "buy", "market", "1", None)),
        )
        .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
    }
    flush(app).await;
    (seq, firm_stats(app).await)
}

/// The Street's season figures (P&L, volume, share, average spread) and today's P&L come back after a crash
/// restart exactly as they were: the snapshot carries the firm books and the replayed tail is booked into them.
#[tokio::test]
async fn firm_stats_survive_a_restart() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let (_, before) = trade_snapshot_then_buy(&app).await;
    assert!(
        before.iter().any(|f| f.volume > 0 && f.pnl_season != 0),
        "{before:?}"
    );
    assert!(before.iter().any(|f| f.avg_spread_bp > 0.0), "{before:?}");
    app.stop(false).await;

    let app = start(&url).await;
    assert_eq!(firm_stats(&app).await, before);
    app.stop(false).await;
}

/// A snapshot written before the firm books were saved (driver state null) still loads; the books then start
/// over from the restart, as they used to.
#[tokio::test]
async fn a_snapshot_without_firm_books_still_loads() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let (seq, before) = trade_snapshot_then_buy(&app).await;
    app.stop(false).await;

    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let (bytes,): (Vec<u8>,) = sqlx::query_as("SELECT state FROM exchange_snapshot WHERE seq = $1")
        .bind(seq as i64)
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut v: Value = serde_json::from_slice(&bytes).unwrap();
    v["driver"] = Value::Null;
    sqlx::query("UPDATE exchange_snapshot SET state = $1 WHERE seq = $2")
        .bind(serde_json::to_vec(&v).unwrap())
        .bind(seq as i64)
        .execute(&pool)
        .await
        .unwrap();

    let app = start(&url).await;
    let after = firm_stats(&app).await;
    assert_eq!(after.len(), before.len());
    for (a, b) in after.iter().zip(&before) {
        assert!(
            a.volume < b.volume || b.volume == 0,
            "{} restarted its volume",
            a.id
        );
        assert_eq!(a.pnl_season, a.pnl_day);
    }
    app.stop(false).await;
}
