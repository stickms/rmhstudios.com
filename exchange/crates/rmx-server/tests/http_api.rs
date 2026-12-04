//! Every endpoint against a real Postgres: status codes, auth, semantics, and (with RMX_WRITE_FIXTURES=1)
//! example responses written to `lib/exchange/__tests__/fixtures/rmx-server/` for the TS contract test.

mod common;

use axum::http::StatusCode;
use common::*;
use rmx_server::driver::{FirmStats, News};
use serde_json::{json, Value};

fn fixture(name: &str, v: &Value) {
    if std::env::var("RMX_WRITE_FIXTURES").is_err() {
        return;
    }
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../lib/exchange/__tests__/fixtures/rmx-server"
    );
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(
        format!("{dir}/{name}.json"),
        serde_json::to_string_pretty(v).unwrap() + "\n",
    )
    .unwrap();
}

#[tokio::test]
async fn internal_auth_is_required() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    for (secret, user) in [
        (None, Some("u1")),
        (Some("wrong"), Some("u1")),
        (Some(""), None),
    ] {
        for path in [
            "/v1/markets",
            "/v1/account",
            "/v1/orders",
            "/v1/seasons/current",
        ] {
            let (s, body) = call_with(&app, "GET", path, secret, user, None).await;
            assert_eq!(s, StatusCode::UNAUTHORIZED, "{path} with {secret:?}");
            assert_eq!(body["error"]["code"], "unauthorized");
        }
    }
    let (s, body) = call_with(
        &app,
        "POST",
        "/v1/orders",
        Some("nope"),
        Some("u1"),
        Some(order("RMHC", "buy", "limit", "1", Some("1.00"))),
    )
    .await;
    assert_eq!(
        (s, body["error"]["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthorized"))
    );
    // Right secret, no member: private routes refuse, public ones answer.
    let (s, body) = call(&app, "GET", "/v1/account", None, None).await;
    assert_eq!(
        (s, body["error"]["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("unauthorized"))
    );
    assert_eq!(
        call(&app, "GET", "/v1/markets", None, None).await.0,
        StatusCode::OK
    );
    // Health needs nothing.
    let (s, body) = call_with(&app, "GET", "/health", None, None, None).await;
    assert_eq!((s, body["ok"].as_bool()), (StatusCode::OK, Some(true)));
    app.stop(false).await;
}

#[tokio::test]
async fn every_endpoint_answers_in_contract_shape() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let (alice, bob) = ("user_alice", "user_bob");

    let (s, acct) = call(&app, "GET", "/v1/account", Some(alice), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(acct["cash"], "100000.00");
    assert_eq!(acct["feeTier"], 0);
    assert_eq!(acct["nextTierAt"], "1000000.00");
    endow(&app, bob, "RMHC", 100_000).await; // 10.0000 RMHC

    // Bob offers 5 RMHC; Alice lifts 2 with a market order, then rests a bid.
    let (s, ask) = call(
        &app,
        "POST",
        "/v1/orders",
        Some(bob),
        Some(order("RMHC", "sell", "limit", "5", Some("3.21"))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{ask}");
    assert_eq!(
        (ask["status"].as_str(), ask["qty"].as_str()),
        (Some("open"), Some("5.0000"))
    );
    let (s, mkt) = call(
        &app,
        "POST",
        "/v1/orders",
        Some(alice),
        Some(order("RMHC", "buy", "market", "2", None)),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{mkt}");
    assert_eq!(
        (mkt["status"].as_str(), mkt["filledQty"].as_str()),
        (Some("filled"), Some("2.0000"))
    );
    let mut bid = order("RMHC", "buy", "limit", "1.5", Some("3.10"));
    bid["clientOrderId"] = "my-bid.1".into();
    let (s, bid) = call(&app, "POST", "/v1/orders", Some(alice), Some(bid)).await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(bid["clientOrderId"], "my-bid.1");
    let (_, stock) = call(
        &app,
        "POST",
        "/v1/orders",
        Some(alice),
        Some(order("PEAR", "buy", "limit", "10", Some("100.00"))),
    )
    .await;
    assert_eq!(
        stock["status"], "open",
        "limit orders rest even when the stock session is closed"
    );

    // Errors: shape, code, status.
    let cases = [
        (
            order("RMHC", "buy", "limit", "1000000", Some("3.00")),
            "insufficient_funds",
            400,
        ),
        (
            // Selling beyond the 2 held shorts the rest, which needs 50% of its value in free cash.
            order("RMHC", "sell", "limit", "1000000", Some("3.00")),
            "insufficient_margin",
            400,
        ),
        (
            order("NOPE", "buy", "limit", "1", Some("3.00")),
            "unknown_symbol",
            404,
        ),
        (
            order("PEAR", "buy", "limit", "1.5", Some("3.00")),
            "invalid_qty",
            400,
        ),
        (
            order("RMHC", "buy", "limit", "1", Some("3.001")),
            "invalid_price",
            400,
        ),
        (
            order("RMHC", "buy", "limit", "0", Some("3.00")),
            "invalid_qty",
            400,
        ),
    ];
    for (body, code, status) in cases {
        let (s, e) = call(&app, "POST", "/v1/orders", Some(alice), Some(body)).await;
        assert_eq!(
            (s.as_u16(), e["error"]["code"].as_str()),
            (status, Some(code)),
            "{e}"
        );
        if code == "insufficient_funds" {
            fixture("error", &e);
        }
    }
    let mut po = order("RMHC", "buy", "limit", "1", Some("3.21"));
    po["postOnly"] = true.into();
    let (s, e) = call(&app, "POST", "/v1/orders", Some(alice), Some(po)).await;
    assert_eq!(
        (s.as_u16(), e["error"]["code"].as_str()),
        (400, Some("post_only_would_cross"))
    );

    // News and delayed firm stats come from the driver; inject one of each.
    app.state
        .actor
        .call(|c| {
            c.publish_news(vec![News {
                ts: 1_796_310_000_000,
                symbols: vec!["PFZL".into()],
                headline: "Pfizzle drug trial fails".into(),
            }]);
            let stats = vec![FirmStats {
                id: "rmh-river".into(),
                name: "RMH River Trading".into(),
                instruments: vec!["RMHC".into()],
                equity: 2_600_000_000,
                pnl_day: -12_345,
                pnl_season: 98_765,
                volume: 5_550_000,
                market_share_bp: 3_125,
                avg_spread_bp: 4.5,
            }];
            let now = rmx_server::core::now_ms();
            c.state
                .firm_samples
                .push((now - 20 * 60_000, stats.clone()));
            c.state.firm_samples.push((now, vec![])); // too fresh to publish
        })
        .await
        .unwrap();
    flush(&app).await;

    let get = |path: &'static str, user: Option<&'static str>| {
        let app = &app;
        async move {
            let (s, v) = call(app, "GET", path, user, None).await;
            assert_eq!(s, StatusCode::OK, "{path}: {v}");
            v
        }
    };
    let markets = get("/v1/markets", None).await;
    assert_eq!(markets.as_array().unwrap().len(), 23);
    assert_eq!(markets[20]["symbol"], "RMHC");
    assert_eq!(markets[20]["status"], "open");
    fixture("markets", &markets);

    let ticker = get("/v1/markets/RMHC/ticker", None).await;
    assert_eq!(
        (
            ticker["last"].as_str(),
            ticker["ask"].as_str(),
            ticker["bid"].as_str()
        ),
        (Some("3.21"), Some("3.21"), Some("3.10"))
    );
    assert_eq!(ticker["volume"], "2.0000");
    fixture("ticker", &ticker);

    let book = get("/v1/markets/RMHC/book?depth=5", None).await;
    assert_eq!(book["asks"], json!([["3.21", "3.0000"]]));
    assert_eq!(book["bids"], json!([["3.10", "1.5000"]]));
    fixture("book", &book);

    let trades = get("/v1/markets/RMHC/trades?limit=10", None).await;
    assert_eq!(trades.as_array().unwrap().len(), 1);
    assert_eq!(
        (trades[0]["px"].as_str(), trades[0]["aggressor"].as_str()),
        (Some("3.21"), Some("buy"))
    );
    fixture("trades", &trades);
    let before = trades[0]["id"].as_str().unwrap().to_string();
    let (_, older) = call(
        &app,
        "GET",
        &format!("/v1/markets/RMHC/trades?before={before}"),
        None,
        None,
    )
    .await;
    assert_eq!(older, json!([]));

    for iv in ["1m", "5m", "15m", "1h", "1d"] {
        let (s, c) = call(
            &app,
            "GET",
            &format!("/v1/markets/RMHC/candles?interval={iv}&limit=5"),
            None,
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            (c[0]["o"].as_str(), c[0]["v"].as_str()),
            (Some("3.21"), Some("2.0000")),
            "{iv}"
        );
        if iv == "1m" {
            fixture("candles", &c);
        }
    }
    let (s, _) = call(
        &app,
        "GET",
        "/v1/markets/RMHC/candles?interval=2m",
        None,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = call(
        &app,
        "GET",
        "/v1/markets/RMHC/candles?interval=1m&from=2026-12-03T00:00:00Z&to=9999999999999",
        None,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    // Stock sessions may be closed while this runs (no stock trades, no index tick): seed one index row so the
    // endpoint's formatting is exercised either way.
    sqlx::query("INSERT INTO exchange_candle (symbol, interval, t, o, h, l, c, v) VALUES ('RMH20', '1h', now(), 100000, 100420, 99950, 100217, 0) ON CONFLICT DO NOTHING")
        .execute(&app.state.pool).await.unwrap();
    let index = get("/v1/index/RMH20/candles?interval=1h", None).await;
    assert_eq!(index.as_array().unwrap().last().unwrap()["c"], "1002.17");
    fixture("index_candles", &index);
    assert_eq!(
        call(
            &app,
            "GET",
            "/v1/index/RMH30/candles?interval=1h",
            None,
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    let news = get("/v1/news?limit=5", None).await;
    assert_eq!(
        (news[0]["headline"].as_str(), news[0]["symbols"][0].as_str()),
        (Some("Pfizzle drug trial fails"), Some("PFZL"))
    );
    fixture("news", &news);
    let (_, none) = call(&app, "GET", "/v1/news?symbol=PEAR", None, None).await;
    assert_eq!(none, json!([]));

    let acct = get("/v1/account", Some(alice)).await;
    assert_eq!(acct["positions"][0]["symbol"], "RMHC");
    assert_eq!(acct["positions"][0]["qty"], "2.0000");
    assert_eq!(acct["positions"][0]["avgPx"], "3.21");
    // 2 RMHC at 3.21 = 6.42 + 0.15% taker fee (rounded up to 0.01): cash 100000 - 6.43.
    assert_eq!(acct["cash"], "99993.57");
    assert_eq!(acct["volume30d"], "6.42");
    fixture("account", &acct);
    fixture("order", &mkt);

    let open = get("/v1/orders", Some(alice)).await;
    assert_eq!(open.as_array().unwrap().len(), 2);
    let all = get("/v1/orders?status=all&limit=10", Some(alice)).await;
    assert_eq!(all.as_array().unwrap().len(), 3);
    fixture("orders", &all);
    let only_pear = get("/v1/orders?symbol=PEAR", Some(alice)).await;
    assert_eq!(only_pear.as_array().unwrap().len(), 1);

    let fills = get("/v1/fills", Some(alice)).await;
    assert_eq!(
        (fills[0]["liquidity"].as_str(), fills[0]["fee"].as_str()),
        (Some("taker"), Some("0.01"))
    );
    fixture("fills", &fills);
    let bob_fills = get("/v1/fills?symbol=RMHC", Some(bob)).await;
    assert_eq!(
        (
            bob_fills[0]["liquidity"].as_str(),
            bob_fills[0]["side"].as_str()
        ),
        (Some("maker"), Some("sell"))
    );

    // Cancel one (someone else's id is not_found), then all.
    let bid_id = bid["id"].as_str().unwrap();
    let (s, e) = call(
        &app,
        "DELETE",
        &format!("/v1/orders/{bid_id}"),
        Some(bob),
        None,
    )
    .await;
    assert_eq!(
        (s, e["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found"))
    );
    let (s, c) = call(
        &app,
        "DELETE",
        &format!("/v1/orders/{bid_id}"),
        Some(alice),
        None,
    )
    .await;
    assert_eq!(
        (s, c["status"].as_str()),
        (StatusCode::OK, Some("cancelled"))
    );
    fixture("cancelled_order", &c);
    let (s, c) = call(&app, "DELETE", "/v1/orders?symbol=PEAR", Some(alice), None).await;
    assert_eq!((s, c.clone()), (StatusCode::OK, json!({ "cancelled": 1 })));
    fixture("cancel_all", &c);
    assert_eq!(get("/v1/orders", Some(alice)).await, json!([]));
    flush(&app).await;

    let lb = get("/v1/leaderboard", None).await;
    assert_eq!(lb.as_array().unwrap().len(), 2, "both traded: {lb}");
    assert_eq!(lb[0]["rank"], 1);
    fixture("leaderboard", &lb);

    let season = get("/v1/seasons/current", None).await;
    assert_eq!(season["id"], acct["season"]["id"]);
    fixture("season", &season);

    let firms = get("/v1/firms", None).await;
    assert_eq!(
        firms.as_array().unwrap().len(),
        1,
        "the 20-minute-old sample, not the fresh one"
    );
    assert_eq!(firms[0]["marketSharePct"], "31.25");
    assert!(firms[0].get("positions").is_none());
    fixture("firms", &firms);

    // Database rows written for the trade.
    let pool = &app.state.pool;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM exchange_fill")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    let v: i64 = sqlx::query_scalar(
        "SELECT notional FROM exchange_volume_daily WHERE user_id = 'user_alice'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(v, 642);
    let pos: (i64, i64) = sqlx::query_as("SELECT qty, avg_px FROM exchange_position p JOIN exchange_account a ON a.id = p.account_id WHERE a.user_id = 'user_alice' AND symbol = 'RMHC'")
        .fetch_one(pool).await.unwrap();
    assert_eq!(pos, (20_000, 321));
    let candles: i64 =
        sqlx::query_scalar("SELECT count(*) FROM exchange_candle WHERE symbol = 'RMHC'")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(candles, 5);
    app.stop(false).await;
}

#[tokio::test]
async fn season_rollover_settles_and_resets() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    endow(&app, "seller", "RMHC", 100_000).await;
    call(
        &app,
        "POST",
        "/v1/orders",
        Some("seller"),
        Some(order("RMHC", "sell", "limit", "5", Some("3.00"))),
    )
    .await;
    let (s, _) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("buyer"),
        Some(order("RMHC", "buy", "limit", "2", Some("3.00"))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let (_, before) = call(&app, "GET", "/v1/account", Some("buyer"), None).await;
    let old = before["season"]["id"].as_str().unwrap().to_string();

    let next = rmx_server::rollover(&app.state, 42).await.unwrap();
    assert_ne!(next.id.to_string(), old);
    let pool = &app.state.pool;
    let status: String = sqlx::query_scalar("SELECT status FROM exchange_season WHERE id = $1")
        .bind(old.parse::<i64>().unwrap())
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(status, "ended");
    let seed: i64 = sqlx::query_scalar("SELECT seed FROM exchange_season WHERE id = $1")
        .bind(next.id)
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(seed, 42);

    // Old account: holdings settled into cash at the last price, so its final equity stays put.
    let (cash, held): (i64, i64) = sqlx::query_as(
        "SELECT a.cash, COALESCE((SELECT sum(qty) FROM exchange_position p WHERE p.account_id = a.id), 0)::bigint
         FROM exchange_account a WHERE a.user_id = 'buyer' AND a.season_id = $1",
    )
    .bind(old.parse::<i64>().unwrap())
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        (cash, held),
        (
            before["equity"]
                .as_str()
                .unwrap()
                .replace('.', "")
                .parse()
                .unwrap(),
            0
        )
    );
    let (_, lb) = call(
        &app,
        "GET",
        &format!("/v1/leaderboard?season={old}"),
        None,
        None,
    )
    .await;
    assert_eq!(lb.as_array().unwrap().len(), 2);

    // New season: a fresh 100,000.00 account, 30-day volume carried over.
    let (_, after) = call(&app, "GET", "/v1/account", Some("buyer"), None).await;
    assert_eq!(after["cash"], "100000.00");
    assert_eq!(after["positions"], json!([]));
    assert_eq!(after["season"]["id"], next.id.to_string());
    assert_eq!(after["volume30d"], before["volume30d"]);
    let (_, lb) = call(&app, "GET", "/v1/leaderboard", None, None).await;
    assert_eq!(lb, json!([]), "nobody has traded in the new season yet");
    app.stop(false).await;
}

/// Review S2: when Postgres stops taking the engine's writes, the exchange stops acknowledging member orders it could
/// not keep and reports itself unhealthy, then takes orders again once the backlog is written.
#[tokio::test]
async fn a_failing_database_stops_member_orders_and_fails_health_until_it_recovers() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let buy = || order("RMHC", "buy", "limit", "0.1", Some("1.00"));
    let (s, v) = call(&app, "POST", "/v1/orders", Some("ada"), Some(buy())).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    flush(&app).await;

    // Every journal write now fails.
    sqlx::query("ALTER TABLE exchange_journal RENAME TO exchange_journal_away")
        .execute(&pool)
        .await
        .unwrap();
    let (s, v) = call(&app, "POST", "/v1/orders", Some("ada"), Some(buy())).await;
    assert_eq!(s, StatusCode::CREATED, "a short blip is absorbed: {v}");
    tokio::time::sleep(std::time::Duration::from_millis(
        rmx_server::db::MAX_FAILING_MS as u64 + 1_500,
    ))
    .await;
    let (s, v) = call(&app, "POST", "/v1/orders", Some("ada"), Some(buy())).await;
    assert_eq!(
        (s, v["error"]["code"].as_str()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("exchange_unavailable")
        )
    );
    let (s, body) = call_with(&app, "GET", "/health", None, None, None).await;
    assert_eq!(
        (s, body["ok"].as_bool()),
        (StatusCode::SERVICE_UNAVAILABLE, Some(false))
    );

    // Postgres is back: the retried batch lands and orders are taken again.
    sqlx::query("ALTER TABLE exchange_journal_away RENAME TO exchange_journal")
        .execute(&pool)
        .await
        .unwrap();
    flush(&app).await;
    let (s, body) = call_with(&app, "GET", "/health", None, None, None).await;
    assert_eq!((s, body["ok"].as_bool()), (StatusCode::OK, Some(true)));
    let (s, v) = call(&app, "POST", "/v1/orders", Some("ada"), Some(buy())).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    app.stop(false).await;
}

#[tokio::test]
async fn members_short_and_cover_with_margin_fields() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let (alice, bob) = ("user_alice", "user_bob");
    endow(&app, bob, "RMHC", 100_000).await; // 10.0000 RMHC
    call(&app, "GET", "/v1/account", Some(alice), None).await;

    // Alice holds nothing and sells 4 into Bob's bid: a short of 4 at 3.00.
    let (s, _) = call(
        &app,
        "POST",
        "/v1/orders",
        Some(bob),
        Some(order("RMHC", "buy", "limit", "4", Some("3.00"))),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, o) = call(
        &app,
        "POST",
        "/v1/orders",
        Some(alice),
        Some(order("RMHC", "sell", "limit", "4", Some("3.00"))),
    )
    .await;
    assert_eq!(
        (s, o["status"].as_str()),
        (StatusCode::CREATED, Some("filled")),
        "{o}"
    );
    flush(&app).await;
    let (_, acct) = call(&app, "GET", "/v1/account", Some(alice), None).await;
    let p = &acct["positions"][0];
    assert_eq!(
        (p["symbol"].as_str(), p["qty"].as_str(), p["side"].as_str()),
        (Some("RMHC"), Some("-4.0000"), Some("short"))
    );
    assert_eq!(p["avgPx"], "3.00");
    // 12.00 proceeds + 6.00 extra margin locked.
    assert_eq!(p["locked"], "18.00");
    assert_eq!(acct["marginUsed"], "18.00");
    assert_eq!(acct["shortValue"], "12.00");
    assert_eq!(acct["maintenance"], "3.60");
    assert_eq!(acct["marginStatus"], "ok");
    assert_eq!(acct["borrowRatePct"], "0.0200");
    assert!(p["buyInPx"].as_str().unwrap().parse::<f64>().unwrap() > 3.0);
    // Cash 100,000 + 12.00 - 0.02 taker fee; free cash leaves the 18.00 locked out.
    assert_eq!(acct["cash"], "100011.98");
    assert_eq!(acct["available"], "99993.98");
    assert_eq!(acct["equity"], "99999.98");
    fixture("account_short", &acct);

    // Bob offers 4 at 2.50; Alice covers: 2.00 realized, nothing locked, no position.
    call(
        &app,
        "POST",
        "/v1/orders",
        Some(bob),
        Some(order("RMHC", "sell", "limit", "4", Some("2.50"))),
    )
    .await;
    let (s, o) = call(
        &app,
        "POST",
        "/v1/orders",
        Some(alice),
        Some(order("RMHC", "buy", "limit", "4", Some("2.50"))),
    )
    .await;
    assert_eq!(
        (s, o["status"].as_str()),
        (StatusCode::CREATED, Some("filled")),
        "{o}"
    );
    let (_, acct) = call(&app, "GET", "/v1/account", Some(alice), None).await;
    assert_eq!(acct["positions"], json!([]));
    assert_eq!(acct["marginUsed"], "0.00");
    assert_eq!(acct["marginStatus"], "none");
    assert_eq!(acct["realizedPnl"], "2.00");
    assert_eq!(acct["cash"], "100001.96");
    app.stop(false).await;
}
