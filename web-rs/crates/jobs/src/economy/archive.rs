//! `lib/exchange/archive.server.ts`, `runExchangeArchive`: a gzip CSV per dataset per UTC day in the bucket, its row
//! written only once the stored copy is proven (rmx-server deletes what has a row). The gzip bytes are not Node's;
//! what they unpack to is.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use bytes::Bytes;
use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use md5::{Digest, Md5};
use site_api::db::Moment;
use site_api::fail::Fail;
use site_api::js::{At, DAY};

use super::rmx;
use crate::Ctx;

/// Objects uploaded per run at most.
const MAX_PER_RUN: usize = 12;
/// A day becomes archivable this long after it ends.
const SETTLE_MS: i64 = 30 * 60_000;
const PAGE: i64 = 50_000;
const DATASETS: [&str; 5] = ["trades", "bbo", "depth", "news", "firms"];
const README_KEY: &str = "exchange/README.md";
const README: &str = r#"# RMexcHange research archive

Market data from RMexcHange (rmhstudios.com/rmexchange), a simulated exchange. One gzip-compressed CSV per dataset
per UTC day: `exchange/<dataset>/YYYY/MM/YYYY-MM-DD.csv.gz`. Each file starts with a header row. Every `ts` is
milliseconds since the Unix epoch, UTC; the UTC day of `ts` decides the file. Prices are decimal RMHUSD ("123.45");
quantities are decimals with the instrument's quantity decimals (stocks 0, crypto 4). Only data the public API and
WebSocket already show is included: no order-by-order feed, no account data, nothing about the simulation's hidden
state.

Files may be gzip multi-member streams (gzip, zcat, Python's gzip, pandas and most readers handle them). A day the
exchange was down for, or before a dataset was recorded, may be short or hold only the header.

## trades/
Every trade, in engine order.
| column | meaning |
|---|---|
| ts | trade time |
| symbol | instrument |
| price | trade price |
| qty | quantity |
| aggressor | `buy` or `sell`: the side of the order that took liquidity |
| trade_id | trade id (the engine sequence number; increasing) |

## bbo/
Best bid and ask whenever they change, as of each 50 ms book batch of the public `book:<SYM>` feed.
| column | meaning |
|---|---|
| ts | engine time of the batch |
| symbol | instrument |
| bid, bid_qty | best bid price and the total quantity at it; empty when there is no bid |
| ask, ask_qty | best ask price and the total quantity at it; empty when there is no ask |

## depth/
The top 10 price levels of every instrument's book, once a second (what `GET /markets/{sym}/book` returns).
| column | meaning |
|---|---|
| ts | engine time of the snapshot |
| symbol | instrument |
| bid1, bid1_qty … bid10, bid10_qty | bid levels, best first; empty past the book's depth |
| ask1, ask1_qty … ask10, ask10_qty | ask levels, best first; empty past the book's depth |

## news/
Headlines as published on the `news` channel.
| column | meaning |
|---|---|
| ts | publication time |
| news_id | headline id |
| symbols | affected instruments, `;`-separated (empty: market-wide) |
| headline | the text |

## firms/
The market-making firms' public stats, sampled each minute and published 15 minutes later (`GET /firms`).
| column | meaning |
|---|---|
| ts | when the sample was taken |
| firm_id | firm slug |
| equity | firm equity, RMHUSD |
| pnl_day | P&L since the UTC day began, RMHUSD |
| pnl_season | P&L this season, RMHUSD |
| volume | notional traded this season, RMHUSD |
| market_share_pct | share of all traded notional this season, percent |
| avg_spread_bp | average quoted spread, basis points |
"#;

fn header(dataset: &str) -> String {
    match dataset {
        "trades" => "ts,symbol,price,qty,aggressor,trade_id".to_owned(),
        "bbo" => "ts,symbol,bid,bid_qty,ask,ask_qty".to_owned(),
        "news" => "ts,news_id,symbols,headline".to_owned(),
        "firms" => "ts,firm_id,equity,pnl_day,pnl_season,volume,market_share_pct,avg_spread_bp".to_owned(),
        _ => {
            let levels: Vec<String> = ["bid", "ask"]
                .iter()
                .flat_map(|side| (1..=10).map(move |i| format!("{side}{i},{side}{i}_qty")))
                .collect();
            format!("ts,symbol,{}", levels.join(","))
        }
    }
}

/// `v / 10^d` with exactly `d` decimals.
fn dec(v: i64, d: u32) -> String {
    if d == 0 {
        return v.to_string();
    }
    let a = v.unsigned_abs();
    let s = 10u64.pow(d);
    format!("{}{}.{:0width$}", if v < 0 { "-" } else { "" }, a / s, a % s, width = d as usize)
}

fn csv_field(text: &str) -> String {
    match text.contains(['"', ',', '\r', '\n']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text.to_owned(),
    }
}

fn day_of(at: At) -> String {
    at.to_string()[..10].to_owned()
}

fn gzip(text: &[u8]) -> Result<Vec<u8>, Fail> {
    let mut to = GzEncoder::new(Vec::new(), Compression::default());
    to.write_all(text).map_err(Fail::broke)?;
    to.finish().map_err(Fail::broke)
}

/// Newlines in a gzip (multi-member) stream; an error on a corrupt one.
fn count_lines(gz: &[u8]) -> Result<usize, Fail> {
    let mut from = MultiGzDecoder::new(gz);
    let mut chunk = vec![0; 64 * 1024];
    let mut lines = 0;
    loop {
        let read = from.read(&mut chunk).map_err(Fail::broke)?;
        if read == 0 {
            return Ok(lines);
        }
        lines += chunk[..read].iter().filter(|byte| **byte == b'\n').count();
    }
}

fn names(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect()
}

fn is_day(name: &str) -> bool {
    name.len() == 10
        && name.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

struct Built {
    body: Vec<u8>,
    rows: i64,
}

/// A recorded day: the header, then its segments byte for byte. None while one is still being written.
fn from_segments(dataset: &str, folder: PathBuf) -> Result<Option<Built>, Fail> {
    let mut found = names(&folder);
    if found.iter().any(|name| name.ends_with(".part")) {
        return Ok(None);
    }
    found.retain(|name| name.ends_with(".csv.gz"));
    found.sort();
    let mut body = gzip(format!("{}\n", header(dataset)).as_bytes())?;
    for name in found {
        body.extend(std::fs::read(folder.join(name)).map_err(Fail::broke)?);
    }
    let rows = count_lines(&body)? as i64 - 1;
    Ok(Some(Built { body, rows }))
}

fn add(built: &mut Built, lines: &[String]) -> Result<(), Fail> {
    if !lines.is_empty() {
        built.rows += lines.len() as i64;
        built.body.extend(gzip(format!("{}\n", lines.join("\n")).as_bytes())?);
    }
    Ok(())
}

async fn from_rows(ctx: &Ctx, dataset: &str, day: &str, decimals: &HashMap<String, u32>) -> Result<Built, Fail> {
    let from = At::parse(day).ok_or_else(|| Fail::broke("not a day"))?;
    let (from, to) = (Moment(from), Moment(from.plus(DAY)));
    let mut built = Built { body: gzip(format!("{}\n", header(dataset)).as_bytes())?, rows: 0 };
    match dataset {
        "trades" => {
            let mut after = -1i64;
            loop {
                let rows = ctx
                    .db
                    .all(
                        "jobs.xarchive.trades",
                        "select id, symbol, price, qty, aggressor, ts from exchange_trade
                         where ts >= $1 and ts < $2 and id > $3 order by id limit $4",
                        &[&from, &to, &after, &PAGE],
                    )
                    .await?;
                let mut lines = Vec::with_capacity(rows.len());
                for row in &rows {
                    after = row.try_get(0)?;
                    let symbol: String = row.try_get(1)?;
                    let d =
                        *decimals.get(&symbol).ok_or_else(|| Fail::broke(format_args!("unknown symbol {symbol}")))?;
                    let aggressor: String = row.try_get(4)?;
                    let ts: At = row.try_get(5)?;
                    let (price, qty) = (dec(row.try_get(2)?, 2), dec(row.try_get(3)?, d));
                    lines.push(format!("{},{symbol},{price},{qty},{aggressor},{after}", ts.0));
                }
                add(&mut built, &lines)?;
                if (rows.len() as i64) < PAGE {
                    break;
                }
            }
        }
        "news" => {
            let rows = ctx
                .db
                .all(
                    "jobs.xarchive.news",
                    "select ts, id, symbols, headline from exchange_news where ts >= $1 and ts < $2 order by id",
                    &[&from, &to],
                )
                .await?;
            let mut lines = Vec::with_capacity(rows.len());
            for row in &rows {
                let ts: At = row.try_get(0)?;
                let id: i64 = row.try_get(1)?;
                let symbols: Option<Vec<String>> = row.try_get(2)?;
                let headline: String = row.try_get(3)?;
                let headline = headline.replace("\r\n", " ").replace('\n', " ");
                let symbols = csv_field(&symbols.unwrap_or_default().join(";"));
                lines.push(format!("{},{id},{symbols},{}", ts.0, csv_field(&headline)));
            }
            add(&mut built, &lines)?;
        }
        _ => {
            let rows = ctx
                .db
                .all(
                    "jobs.xarchive.firms",
                    r#"select ts, firm_id, equity, pnl_day, pnl_season, volume, market_share, avg_spread_bp
                       from exchange_firm_stats where ts >= $1 and ts < $2 order by ts, firm_id"#,
                    &[&from, &to],
                )
                .await?;
            let mut lines = Vec::with_capacity(rows.len());
            for row in &rows {
                let ts: At = row.try_get(0)?;
                let firm: String = row.try_get(1)?;
                let mut money = Vec::new();
                for column in 2..7 {
                    money.push(dec(row.try_get(column)?, 2));
                }
                let spread = super::exchange_bots::to_fixed(row.try_get(7)?, 2);
                lines.push(format!("{},{firm},{},{spread}", ts.0, money.join(",")));
            }
            add(&mut built, &lines)?;
        }
    }
    Ok(built)
}

/// `{symbol: qtyDecimals}` from rmx-server's market list.
async fn qty_decimals() -> Result<HashMap<String, u32>, Fail> {
    let answer = rmx::request("GET", "/v1/markets", &[], None, None, Some(&rmx::MARKETS)).await?;
    let markets = answer.ok().ok_or_else(|| Fail::broke("markets refused"))?;
    let all = markets.as_array().map(Vec::as_slice).unwrap_or_default();
    Ok(all.iter().filter_map(|m| Some((m["symbol"].as_str()?.to_owned(), m["qtyDecimals"].as_f64()? as u32))).collect())
}

fn object_storage() -> bool {
    ["S3_BUCKET", "S3_ENDPOINT", "S3_ACCESS_KEY_ID", "S3_SECRET_ACCESS_KEY"]
        .iter()
        .all(|name| std::env::var(name).is_ok_and(|value| !value.is_empty()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub async fn run(ctx: &Ctx) -> Result<(), Fail> {
    if !object_storage() {
        return Ok(());
    }
    let dir = std::env::var("EXCHANGE_ARCHIVE_DIR").ok().filter(|dir| !dir.is_empty()).map(PathBuf::from);
    let last_day = day_of(ctx.now.plus(-SETTLE_MS - DAY));
    let mut done = HashSet::new();
    for row in ctx.db.all("jobs.xarchive.done", "select dataset, day from exchange_archive", &[]).await? {
        let dataset: String = row.try_get(0)?;
        done.insert(format!("{dataset}/{}", day_of(row.try_get(1)?)));
    }

    let mut todo: Vec<(&str, String)> = Vec::new();
    for dataset in DATASETS {
        let mut days: Vec<String> = match dataset {
            "bbo" | "depth" => dir.as_ref().map(|dir| names(&dir.join(dataset))).unwrap_or_default(),
            _ => {
                let sql = match dataset {
                    "trades" => "select min(ts) from exchange_trade",
                    "news" => "select min(ts) from exchange_news",
                    _ => "select min(ts) from exchange_firm_stats",
                };
                let first: Option<At> = match ctx.db.one("jobs.xarchive.first", sql, &[]).await? {
                    Some(row) => row.try_get(0)?,
                    None => None,
                };
                let mut days = Vec::new();
                if let Some(first) = first {
                    let mut at = At::parse(&day_of(first)).ok_or_else(|| Fail::broke("not a day"))?;
                    while day_of(at) <= last_day {
                        days.push(day_of(at));
                        at = at.plus(DAY);
                    }
                }
                days
            }
        };
        days.retain(|day| is_day(day) && *day <= last_day && !done.contains(&format!("{dataset}/{day}")));
        days.sort();
        todo.extend(days.into_iter().map(|day| (dataset, day)));
    }
    todo.sort_by(|a, b| a.1.cmp(&b.1));

    let app = ctx.app().await?;
    let mut decimals: Option<HashMap<String, u32>> = None;
    let mut uploaded = 0;
    for (dataset, day) in todo.iter().take(MAX_PER_RUN) {
        if *ctx.stopping.borrow() {
            break;
        }
        let key = format!("exchange/{dataset}/{}/{}/{day}.csv.gz", &day[..4], &day[5..7]);
        let one = async {
            let built = match *dataset {
                "bbo" | "depth" => {
                    let Some(dir) = &dir else { return Ok(false) };
                    let (folder, dataset) = (dir.join(dataset).join(day), (*dataset).to_owned());
                    let built = tokio::task::spawn_blocking(move || from_segments(&dataset, folder));
                    match built.await.map_err(Fail::broke)?? {
                        Some(built) => built,
                        None => return Ok(false),
                    }
                }
                _ => {
                    if *dataset == "trades" && decimals.is_none() {
                        decimals = Some(qty_decimals().await?);
                    }
                    let none = HashMap::new();
                    from_rows(ctx, dataset, day, decimals.as_ref().unwrap_or(&none)).await?
                }
            };
            let md5 = hex(&Md5::digest(&built.body));
            let (bytes, rows) = (built.body.len() as i64, built.rows);
            if !app.storage.put_verified(&key, Bytes::from(built.body), "application/gzip").await? {
                return Err(Fail::broke("stored object does not match (size or MD5)"));
            }
            ctx.db
                .all(
                    "jobs.xarchive.record",
                    "insert into exchange_archive(dataset, day, key, bytes, md5, rows, verified_at)
                     values ($1, ($2::text)::date, $3, $4, $5, $6, $7)
                     on conflict (dataset, day) do update set key = excluded.key, bytes = excluded.bytes,
                       md5 = excluded.md5, rows = excluded.rows, verified_at = excluded.verified_at",
                    &[dataset, &day.as_str(), &key.as_str(), &bytes, &md5.as_str(), &rows, &Moment(At::now())],
                )
                .await?;
            Ok::<bool, Fail>(true)
        };
        match one.await {
            Ok(true) => uploaded += 1,
            Ok(false) => {}
            Err(error) => eprintln!("[exchange.archive] failed {key} {error:?}"),
        }
    }

    if uploaded > 0 || app.storage.size(README_KEY).await != Some(README.len() as u64) {
        app.storage
            .put_verified(README_KEY, Bytes::from_static(README.as_bytes()), "text/markdown; charset=utf-8")
            .await?;
    }
    Ok(())
}
