//! `lib/exchange-bots`: the `run` queue (`jobs.server.ts`, `runner.server.ts`), the deterministic passes of the trader
//! bots. No model: `plan` and `post` are Node's. An order goes to rmx-server as the bot's own member.

mod evaluate;
mod execution;
mod strategy;

pub use execution::to_fixed;

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures_util::{StreamExt, stream};
use serde_json::{Map, Value, json};
use site_api::App;
use site_api::fail::Fail;
use site_api::js::{self, At};
use site_api::limit::Limit;

use self::evaluate::{Candle, Headline, Intent, Position, View};
use self::execution::{Caps, Open, Spec, Tier};
use self::strategy::Strategy;
use super::rmx;
use crate::Ctx;

const CANDLE_LOOKBACK_MS: i64 = 4 * 3_600_000;
const SEEN_NEWS_KEEP: usize = 50;
/// `exchangeHandler('trade')`: the member's own order budget, shared with the routes.
const MEMBER_ORDERS: Limit = Limit::new("exchange-trade", 20.0, 2_000).exact();

/// Sends of the last minute, all bots together and each: they live as long as the process.
#[derive(Default)]
struct Windows {
    global: Vec<i64>,
    bots: HashMap<String, Vec<i64>>,
}

static WINDOWS: Mutex<Option<Windows>> = Mutex::new(None);

fn count(sent: &mut Vec<i64>, now: i64) -> i64 {
    sent.retain(|at| now - at < 60_000);
    sent.len() as i64
}

fn windows<R>(f: impl FnOnce(&mut Windows) -> R) -> R {
    f(WINDOWS.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default())
}

fn take_global(now: i64, per_minute: i64) -> bool {
    windows(|w| {
        let room = count(&mut w.global, now) < per_minute;
        if room {
            w.global.push(now);
        }
        room
    })
}

/// A slot of the bot's and one of everybody's, both or neither: bots run beside each other.
fn take_both(bot: &str, now: i64, per_bot: i64, global: i64) -> bool {
    windows(|w| {
        let mine = w.bots.entry(bot.to_owned()).or_default();
        let room = count(mine, now) < per_bot && count(&mut w.global, now) < global;
        if room {
            mine.push(now);
            w.global.push(now);
        }
        room
    })
}

fn random() -> f64 {
    let bits = u64::from_str_radix(&site_api::id::hex::<8>(), 16).unwrap_or_default();
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

struct Settings {
    enabled: bool,
    bot_orders: i64,
    global_orders: i64,
    caps: Caps,
}

/// `loadSettings` through `clampTraderSettings`, the knobs a pass reads.
async fn settings(ctx: &Ctx) -> Result<Settings, Fail> {
    let row = ctx
        .db
        .one(
            "jobs.xbots.settings",
            r#"select "tradersEnabled", "traderBotOrdersPerMin", "traderMaxOpenOrders", "traderMaxPositionPct",
                      "traderGlobalOrdersPerMin" from bot_worker_settings where id = 'default'"#,
            &[],
        )
        .await?;
    let (enabled, bot, open, position, global) = match row {
        Some(row) => (
            row.try_get(0)?,
            row.try_get::<_, i32>(1)?,
            row.try_get::<_, i32>(2)?,
            row.try_get::<_, i32>(3)?,
            row.try_get::<_, i32>(4)?,
        ),
        None => (false, 4, 6, 25, 120),
    };
    Ok(Settings {
        enabled,
        bot_orders: i64::from(bot.clamp(1, 30)),
        global_orders: i64::from(global.clamp(1, 600)),
        caps: Caps { max_open: i64::from(open.clamp(1, 20)), max_position_pct: f64::from(position.clamp(1, 100)) },
    })
}

struct Trader {
    bot: String,
    tier: Tier,
    liquidity: bool,
    strategy: Value,
    state: Map<String, Value>,
    due: bool,
    orders_day: Option<String>,
    orders_today: i32,
}

/// The job: two passes, half a minute apart. A failure is logged, never retried (a retry could trade twice).
pub async fn run(ctx: &Ctx) -> Result<(), Fail> {
    let set = |name: &str| std::env::var(name).is_ok_and(|value| !value.is_empty());
    if !set("DEEPSEEK_API_KEY") || rmx::secret().is_empty() {
        return Ok(());
    }
    let began = Instant::now();
    let mut stopping = ctx.stopping.clone();
    for i in 0..2 {
        let started = Instant::now();
        let waited = if i == 0 { 0 } else { began.elapsed().as_millis() as i64 };
        match pass(ctx, ctx.now.plus(waited)).await {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                eprintln!("[jobs] exchange_bots.tick_failed: {error:?}");
                break;
            }
        }
        if i == 0 {
            let wait = Duration::from_secs(30).saturating_sub(started.elapsed());
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                _ = stopping.wait_for(|stop| *stop) => break,
            }
        }
    }
    Ok(())
}

/// One pass over every due bot. False when there is nothing to do: off, down or closed.
async fn pass(ctx: &Ctx, now: At) -> Result<bool, Fail> {
    let s = settings(ctx).await?;
    if !s.enabled {
        return Ok(false);
    }
    let rows = ctx
        .db
        .all(
            "jobs.xbots.traders",
            r#"select t."botId", t.tier, t.liquidity, t.strategy::text, t.state::text,
                      (t."nextLookAt" is null or t."nextLookAt" <= $1), t."ordersDay", t."ordersToday"
               from exchange_bot_trader t join "user" u on u.id = t."botId"
               where (u."bannedUntil" is null or u."bannedUntil" < $1)
                 and t.strategy is not null and t.strategy <> 'null'::jsonb
               order by t."createdAt""#,
            &[&now],
        )
        .await?;
    let mut traders = Vec::with_capacity(rows.len());
    for row in &rows {
        let tier: String = row.try_get(1)?;
        let strategy: String = row.try_get(3)?;
        let state: Option<String> = row.try_get(4)?;
        traders.push(Trader {
            bot: row.try_get(0)?,
            tier: Tier::of(&tier),
            liquidity: row.try_get(2)?,
            strategy: serde_json::from_str(&strategy).map_err(Fail::broke)?,
            state: state.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default(),
            due: row.try_get(5)?,
            orders_day: row.try_get(6)?,
            orders_today: row.try_get(7)?,
        });
    }
    if traders.is_empty() {
        return Ok(false);
    }
    // The member's order budget: without it no bot may order.
    let app = ctx.app().await?;

    let Ok(answer) = rmx::request("GET", "/v1/markets", &[], None, None, Some(&rmx::MARKETS)).await else {
        return Ok(false);
    };
    let markets = answer.ok().unwrap_or_default();
    let open: HashMap<&str, &Value> = markets
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|m| m["status"] == "open")
        .filter_map(|m| Some((m["symbol"].as_str()?, m)))
        .collect();
    if open.is_empty() {
        return Ok(false);
    }

    let due: Vec<(Trader, Option<Strategy>)> = traders
        .into_iter()
        .filter(|t| t.due)
        .map(|t| {
            let strategy = Strategy::parse(&t.strategy);
            (t, strategy)
        })
        .collect();
    let mut wanted: Vec<&str> = Vec::new();
    for symbol in due.iter().filter_map(|(_, s)| s.as_ref()).flat_map(|s| &s.symbols) {
        if open.contains_key(symbol.as_str()) && !wanted.contains(&symbol.as_str()) {
            wanted.push(symbol);
        }
    }

    // Public market data, read once per pass for every symbol a due bot trades.
    let mut views = HashMap::new();
    let mut specs = HashMap::new();
    for symbol in wanted {
        let ticker_path = format!("/v1/markets/{symbol}/ticker");
        let candles_path = format!("/v1/markets/{symbol}/candles");
        let from = now.0 - CANDLE_LOOKBACK_MS;
        let query = [("interval", "1m".to_owned()), ("from", from.to_string()), ("limit", "1000".to_owned())];
        let (ticker, candles) = tokio::join!(
            rmx::request("GET", &ticker_path, &[], None, None, Some(&rmx::TICKER)),
            rmx::request("GET", &candles_path, &query, None, None, Some(&rmx::CANDLES)),
        );
        let (Ok(ticker), Ok(candles)) = (ticker, candles) else { return Ok(false) };
        let Some(ticker) = ticker.ok() else { continue };
        let candles = candles.ok().unwrap_or_default();
        let mut candles: Vec<Candle> = candles
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|c| Candle { t: ts(&c["t"]), h: num(&c["h"]), l: num(&c["l"]), c: num(&c["c"]) })
            .collect();
        candles.sort_by(|a, b| a.t.total_cmp(&b.t));
        let price = |key: &str| (!ticker[key].is_null()).then(|| num(&ticker[key]));
        let view =
            View { symbol: symbol.to_owned(), candles, bid: price("bid"), ask: price("ask"), last: price("last") };
        views.insert(symbol.to_owned(), view);
        let market = open[symbol];
        let spec = Spec {
            tick: market["tickSize"].as_str().unwrap_or_default().to_owned(),
            qty_decimals: num(&market["qtyDecimals"]) as u32,
        };
        specs.insert(symbol.to_owned(), spec);
    }
    let limit = [("limit", "50".to_owned())];
    let news: Vec<Headline> = rmx::request("GET", "/v1/news", &limit, None, None, Some(&rmx::NEWS))
        .await
        .ok()
        .and_then(rmx::Answer::ok)
        .unwrap_or_default()
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|n| Headline {
            id: id_of(&n["id"]),
            ts: ts(&n["ts"]),
            symbols: n["symbols"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
        })
        .collect();

    let market = Market { views, specs, news };
    stream::iter(&due)
        .for_each_concurrent(4, |(trader, strategy)| {
            let (market, s) = (&market, &s);
            async move {
                let Some(strategy) = strategy else { return };
                if let Err(error) = bot(ctx, app, s, trader, strategy, market, now).await {
                    eprintln!("[jobs] exchange_bots.bot_failed: {} {error:?}", trader.bot);
                }
            }
        })
        .await;
    Ok(true)
}

struct Market {
    views: HashMap<String, View>,
    specs: HashMap<String, Spec>,
    news: Vec<Headline>,
}

fn num(value: &Value) -> f64 {
    value.as_str().map_or_else(|| value.as_f64().unwrap_or(f64::NAN), js::number)
}

/// `tsMs`: a number, or `Date.parse` of a string.
fn ts(value: &Value) -> f64 {
    match value.as_str() {
        Some(text) => At::parse(text).map_or(f64::NAN, |at| at.0 as f64),
        None => value.as_f64().unwrap_or(f64::NAN),
    }
}

fn id_of(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

async fn read(path: &str, query: &[(&str, String)], bot: &str, shape: &rmx::T) -> Result<Option<Value>, Fail> {
    Ok(rmx::request("GET", path, query, Some(bot), None, Some(shape)).await?.ok())
}

async fn bot(
    ctx: &Ctx,
    app: &App,
    s: &Settings,
    t: &Trader,
    parsed: &Strategy,
    market: &Market,
    now: At,
) -> Result<(), Fail> {
    let Some(account) = read("/v1/account", &[], &t.bot, &rmx::ACCOUNT).await? else { return Ok(()) };
    let shorting = account.get("marginStatus").is_some() || account.get("marginUsed").is_some();
    let long_short = shorting && parsed.long_short;
    let strategy = execution::tier_strategy(parsed, t.tier, t.liquidity);
    let equity = num(&account["equity"]);
    let available = match account["available"].as_str() {
        Some(text) => js::number(text),
        None => num(&account["cash"]) - num(&account["reserved"]),
    };

    // Position open times: the first look that sees a position stamps it; flat clears it.
    let mut opened = t.state.get("openedAt").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut positions = HashMap::new();
    for p in account["positions"].as_array().into_iter().flatten() {
        let qty = num(&p["qty"]);
        if qty == 0.0 {
            continue;
        }
        let symbol = p["symbol"].as_str().unwrap_or_default().to_owned();
        let at = opened.entry(symbol.clone()).or_insert(Value::Null);
        if at.is_null() {
            *at = json!(now.0);
        }
        positions.insert(symbol, Position { qty, avg_px: num(&p["avgPx"]), opened_at: at.as_f64() });
    }
    opened.retain(|symbol, _| positions.contains_key(symbol));

    let query = [("status", "open".to_owned()), ("limit", "100".to_owned())];
    let orders = read("/v1/orders", &query, &t.bot, &rmx::ORDERS).await?.unwrap_or_default();
    let open: Vec<Open> = orders
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|o| Open {
            id: id_of(&o["id"]),
            symbol: o["symbol"].as_str().unwrap_or_default().to_owned(),
            buy: o["side"] == "buy",
            price: o["price"].as_str().filter(|p| !p.is_empty()).map(js::number),
        })
        .collect();

    let mine: HashMap<&str, &View> = market
        .views
        .iter()
        .filter(|(symbol, _)| strategy.symbols.contains(symbol))
        .map(|(symbol, view)| (symbol.as_str(), view))
        .collect();
    let seen: Vec<String> = t
        .state
        .get("seenNews")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let intents = evaluate::evaluate(
        &strategy,
        &evaluate::Look {
            now: now.0 as f64,
            equity,
            long_short,
            views: &mine,
            positions: &positions,
            news: &market.news,
            seen: &seen.iter().map(String::as_str).collect::<HashSet<_>>(),
        },
        &mut random,
    );
    let plan = execution::plan(
        &execution::Input {
            intents: &intents,
            strategy: &strategy,
            tier: t.tier,
            equity,
            free_cash: available,
            long_short,
            views: &mine,
            specs: &market.specs,
            positions: &positions,
            open: &open,
            caps: s.caps,
        },
        &mut random,
    );

    let mut placed = 0;
    for order in &plan.cancels {
        if !take_global(now.0, s.global_orders) {
            break;
        }
        rmx::request("DELETE", &format!("/v1/orders/{order}"), &[], Some(&t.bot), None, None).await?;
    }
    for order in &plan.orders {
        if !take_both(&t.bot, now.0, s.bot_orders, s.global_orders) {
            break;
        }
        if app.limiter.check(&MEMBER_ORDERS, &format!("user:{}", t.bot)).await.is_some() {
            break;
        }
        let body = order.body();
        match rmx::request("POST", "/v1/orders", &[], Some(&t.bot), Some(&body), Some(&rmx::ORDER)).await? {
            rmx::Answer::Ok(_) => placed += 1,
            rmx::Answer::Refused(code) => eprintln!("[jobs] exchange_bots.order_refused: {} {code}", t.bot),
        }
    }

    let mut news = seen;
    for intent in &intents {
        if let Intent::Enter { news_id: Some(id), .. } = intent {
            news.push(id.clone());
        }
    }
    let mut kept = HashSet::new();
    news.retain(|id| kept.insert(id.clone()));
    let news = news.split_off(news.len().saturating_sub(SEEN_NEWS_KEEP));
    let mut state = t.state.clone();
    state.insert("openedAt".to_owned(), Value::Object(opened));
    state.insert("seenNews".to_owned(), json!(news));

    let day = now.to_string()[..10].to_owned();
    let today = if t.orders_day.as_deref() == Some(day.as_str()) { t.orders_today } else { 0 } + placed;
    let next = At((now.0 as f64 + execution::next_look_delay(&strategy, t.tier, &mut random) * 1000.0) as i64);
    ctx.db
        .all(
            "jobs.xbots.looked",
            r#"update exchange_bot_trader set state = ($2::text)::jsonb, equity = $3, "nextLookAt" = $4, "ordersDay" = $5,
                      "ordersToday" = $6 where "botId" = $1"#,
            &[
                &t.bot.as_str(),
                &Value::Object(state).to_string().as_str(),
                &account["equity"].as_str().unwrap_or_default(),
                &next,
                &day.as_str(),
                &today,
            ],
        )
        .await?;
    Ok(())
}
