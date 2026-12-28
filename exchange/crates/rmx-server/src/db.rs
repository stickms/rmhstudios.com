//! Queries wrapped in `AssertSqlSafe` insert only constants (`ms` columns, table names, limits); every value is bound.
//!
//! Postgres via sqlx (runtime queries; the tables come from the migrations in drizzle/). The persister batches
//! engine writes for at most [`BATCH_MS`] and commits each batch in one transaction, journal first, so
//! the journal, the derived tables and the snapshot never disagree after a crash.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::time::Duration;

use rmx_core::{AccountId, Cents, Seq, Side, Ts, VolumeWindow};
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, PgPool, Postgres, Row, Transaction};
use tokio::sync::{mpsc, oneshot};

use crate::core::Season;
use crate::driver::BOT_ACCOUNT_BASE;
use crate::state::{side_str, tif_str, Candle, DbOp, OrderMeta, DAY_MS};

pub const BATCH_MS: u64 = 250;

/// Write batches the engine may have queued and not yet committed before it stops taking member orders. The engine
/// sends a few a second, so this is minutes of backlog: Postgres is slow, not just one batch behind.
pub const MAX_QUEUED_BATCHES: usize = 1_200;
/// How long writes may keep failing before the engine stops taking member orders.
pub const MAX_FAILING_MS: Ts = 15_000;

/// How far the persister is behind the engine (review S2). The engine counts what it sends, the persister what it
/// commits and when a write first failed. Past either limit the exchange is `lagging`: member order entry answers
/// `exchange_unavailable`, `/health` answers 503 and the market's agents pause, so the queue stops growing.
#[derive(Debug, Default)]
pub struct PersistLag {
    queued: AtomicUsize,
    /// When the current run of failed writes began (epoch ms); 0 while writes succeed.
    failing_since: AtomicI64,
}

impl PersistLag {
    pub fn sent(&self) {
        self.queued.fetch_add(1, Ordering::Relaxed);
    }

    pub fn written(&self, batches: usize) {
        self.queued
            .fetch_sub(batches.min(self.queued()), Ordering::Relaxed);
        self.failing_since.store(0, Ordering::Relaxed);
    }

    /// Records a failed write; true on the first failure of a run.
    pub fn failed(&self, now: Ts) -> bool {
        self.failing_since
            .compare_exchange(0, now.max(1), Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    }

    pub fn queued(&self) -> usize {
        self.queued.load(Ordering::Relaxed)
    }

    pub fn lagging(&self, now: Ts) -> bool {
        let since = self.failing_since.load(Ordering::Relaxed);
        self.queued() > MAX_QUEUED_BATCHES || (since != 0 && now - since > MAX_FAILING_MS)
    }
}

pub enum PersistMsg {
    Ops(Vec<DbOp>),
    /// Answered once everything sent before it is committed.
    Flush(oneshot::Sender<()>),
}

pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(10))
        .connect(url)
        .await
}

// ─── Persister ───────────────────────────────────────────────────────────

#[derive(Default)]
struct Batch {
    journal: Vec<(Seq, Ts, String)>,
    orders: HashMap<u64, OrderMeta>,
    trades: Vec<DbOp>,
    fills: Vec<DbOp>,
    balances: HashMap<AccountId, (Cents, Cents)>,
    positions: HashMap<(AccountId, String), (i64, i64, i64)>,
    volume: HashMap<(String, i64), Cents>,
    candles: HashMap<(String, &'static str, Ts), Candle>,
    news: Vec<(i64, crate::driver::News)>,
    firm_stats: Vec<(Ts, crate::driver::FirmStats)>,
    snapshot: Option<(Seq, Vec<u8>)>,
}

impl Batch {
    fn is_empty(&self) -> bool {
        self.journal.is_empty()
            && self.orders.is_empty()
            && self.balances.is_empty()
            && self.positions.is_empty()
            && self.candles.is_empty()
            && self.news.is_empty()
            && self.firm_stats.is_empty()
            && self.snapshot.is_none()
    }

    fn add(&mut self, op: DbOp) {
        match op {
            DbOp::Journal { seq, ts, event } => self.journal.push((seq, ts, event)),
            DbOp::Order(m) => {
                self.orders.insert(m.id, m);
            }
            t @ DbOp::Trade { .. } => self.trades.push(t),
            f @ DbOp::Fill { .. } => self.fills.push(f),
            DbOp::Balance {
                account,
                cash,
                reserved,
            } => {
                self.balances.insert(account, (cash, reserved));
            }
            DbOp::Position {
                account,
                symbol,
                qty,
                reserved,
                avg_px,
            } => {
                self.positions
                    .insert((account, symbol), (qty, reserved, avg_px));
            }
            DbOp::Volume {
                user_id,
                day,
                notional,
            } => *self.volume.entry((user_id, day)).or_default() += notional,
            DbOp::Candle {
                symbol,
                interval,
                candle,
            } => {
                self.candles.insert((symbol, interval, candle.t), candle);
            }
            DbOp::News { id, news } => self.news.push((id, news)),
            DbOp::Snapshot { seq, state } => self.snapshot = Some((seq, state)),
            DbOp::FirmStats { ts, stats } => {
                self.firm_stats.extend(stats.into_iter().map(|s| (ts, s)))
            }
        }
    }
}

/// Runs until the channel closes. A failed batch is retried (never dropped): the engine keeps running and
/// the batch grows until Postgres is back.
pub async fn persister(
    pool: PgPool,
    mut rx: mpsc::UnboundedReceiver<PersistMsg>,
    lag: std::sync::Arc<PersistLag>,
) {
    let mut batch = Batch::default();
    let mut taken = 0usize;
    let mut waiters: Vec<oneshot::Sender<()>> = Vec::new();
    loop {
        // Wait for the first message of a batch, then gather for up to BATCH_MS.
        match rx.recv().await {
            Some(PersistMsg::Ops(ops)) => {
                taken += 1;
                ops.into_iter().for_each(|o| batch.add(o))
            }
            Some(PersistMsg::Flush(w)) => waiters.push(w),
            None => {}
        }
        let deadline = tokio::time::Instant::now() + Duration::from_millis(BATCH_MS);
        let mut closed = false;
        while waiters.is_empty() {
            match tokio::time::timeout_at(deadline, rx.recv()).await {
                Ok(Some(PersistMsg::Ops(ops))) => {
                    taken += 1;
                    ops.into_iter().for_each(|o| batch.add(o))
                }
                Ok(Some(PersistMsg::Flush(w))) => waiters.push(w),
                Ok(None) => {
                    closed = true;
                    break;
                }
                Err(_) => break,
            }
        }
        // Take whatever is already queued too, so a flush covers everything sent before it.
        while let Ok(m) = rx.try_recv() {
            match m {
                PersistMsg::Ops(ops) => {
                    taken += 1;
                    ops.into_iter().for_each(|o| batch.add(o))
                }
                PersistMsg::Flush(w) => waiters.push(w),
            }
        }
        if !batch.is_empty() {
            let b = std::mem::take(&mut batch);
            let mut delay = 200;
            loop {
                match write_batch(&pool, &b).await {
                    Ok(()) => break,
                    Err(e) => {
                        if lag.failed(crate::core::now_ms()) {
                            eprintln!(
                                "rmx-server: ERROR: persisting a batch failed; retrying, and refusing member orders if it keeps failing: {e}"
                            );
                        } else {
                            eprintln!("rmx-server: persisting a batch failed, retrying: {e}");
                        }
                        tokio::time::sleep(Duration::from_millis(delay)).await;
                        delay = (delay * 2).min(5_000);
                    }
                }
            }
        }
        lag.written(std::mem::take(&mut taken));
        for w in waiters.drain(..) {
            let _ = w.send(());
        }
        if closed || rx.is_closed() && rx.is_empty() {
            return;
        }
    }
}

fn ms_to_s(ms: Ts) -> f64 {
    ms as f64 / 1000.0
}

async fn write_batch(pool: &PgPool, b: &Batch) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    if !b.journal.is_empty() {
        sqlx::query(
            "INSERT INTO exchange_journal (seq, ts, event)
             SELECT s, to_timestamp(t), e::jsonb FROM UNNEST($1::bigint[], $2::float8[], $3::text[]) AS u(s, t, e)
             ON CONFLICT (seq) DO NOTHING",
        )
        .bind(b.journal.iter().map(|j| j.0 as i64).collect::<Vec<_>>())
        .bind(b.journal.iter().map(|j| ms_to_s(j.1)).collect::<Vec<_>>())
        .bind(b.journal.iter().map(|j| j.2.clone()).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    write_orders(&mut tx, b).await?;
    write_trades_fills(&mut tx, b).await?;
    if !b.balances.is_empty() {
        let (ids, vals): (Vec<i64>, Vec<(Cents, Cents)>) =
            b.balances.iter().map(|(k, v)| (*k as i64, *v)).unzip();
        sqlx::query(
            "UPDATE exchange_account a SET cash = u.c, reserved = u.r, updated_at = now()
             FROM UNNEST($1::bigint[], $2::bigint[], $3::bigint[]) AS u(id, c, r) WHERE a.id = u.id",
        )
        .bind(ids)
        .bind(vals.iter().map(|v| v.0).collect::<Vec<_>>())
        .bind(vals.iter().map(|v| v.1).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    if !b.positions.is_empty() {
        let rows: Vec<_> = b.positions.iter().collect();
        sqlx::query(
            "INSERT INTO exchange_position (account_id, symbol, qty, reserved, avg_px, updated_at)
             SELECT a, s, q, r, p, now() FROM UNNEST($1::bigint[], $2::text[], $3::bigint[], $4::bigint[], $5::bigint[])
               AS u(a, s, q, r, p)
             WHERE EXISTS (SELECT 1 FROM exchange_account x WHERE x.id = u.a)
             ON CONFLICT (account_id, symbol) DO UPDATE
               SET qty = EXCLUDED.qty, reserved = EXCLUDED.reserved, avg_px = EXCLUDED.avg_px, updated_at = now()",
        )
        .bind(rows.iter().map(|r| r.0 .0 as i64).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.0 .1.clone()).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1 .0).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1 .1).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1 .2).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    if !b.volume.is_empty() {
        let rows: Vec<_> = b.volume.iter().collect();
        sqlx::query(
            "INSERT INTO exchange_volume_daily (user_id, day, notional)
             SELECT u, DATE '1970-01-01' + d::int, n FROM UNNEST($1::text[], $2::bigint[], $3::bigint[]) AS x(u, d, n)
             ON CONFLICT (user_id, day) DO UPDATE SET notional = exchange_volume_daily.notional + EXCLUDED.notional",
        )
        .bind(rows.iter().map(|r| r.0 .0.clone()).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.0 .1).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| *r.1).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    if !b.candles.is_empty() {
        let rows: Vec<_> = b.candles.iter().collect();
        sqlx::query(
            "INSERT INTO exchange_candle (symbol, interval, t, o, h, l, c, v)
             SELECT s, i, to_timestamp(t), o, h, l, c, v FROM UNNEST($1::text[], $2::text[], $3::float8[], $4::bigint[],
               $5::bigint[], $6::bigint[], $7::bigint[], $8::bigint[]) AS u(s, i, t, o, h, l, c, v)
             ON CONFLICT (symbol, interval, t) DO UPDATE
               SET o = EXCLUDED.o, h = EXCLUDED.h, l = EXCLUDED.l, c = EXCLUDED.c, v = EXCLUDED.v",
        )
        .bind(rows.iter().map(|r| r.0 .0.clone()).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.0 .1.to_string()).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| ms_to_s(r.1.t)).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1.o).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1.h).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1.l).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1.c).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1.v).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await?;
    }
    for (id, n) in &b.news {
        sqlx::query(
            "INSERT INTO exchange_news (id, ts, symbols, headline) VALUES ($1, to_timestamp($2), $3, $4)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id)
        .bind(ms_to_s(n.ts))
        .bind(&n.symbols)
        .bind(n.headline.chars().take(280).collect::<String>())
        .execute(&mut *tx)
        .await?;
    }
    for (ts, s) in &b.firm_stats {
        sqlx::query(
            "INSERT INTO exchange_firm_stats (firm_id, ts, equity, pnl_day, pnl_season, volume, market_share, avg_spread_bp)
             VALUES ($1, to_timestamp($2), $3, $4, $5, $6, $7, $8)",
        )
        .bind(&s.id)
        .bind(ms_to_s(*ts))
        .bind(s.equity)
        .bind(s.pnl_day)
        .bind(s.pnl_season)
        .bind(s.volume)
        .bind(s.market_share_bp)
        .bind(s.avg_spread_bp)
        .execute(&mut *tx)
        .await?;
    }
    if let Some((seq, state)) = &b.snapshot {
        sqlx::query("INSERT INTO exchange_snapshot (seq, state) VALUES ($1, $2)")
            .bind(*seq as i64)
            .bind(state)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM exchange_snapshot WHERE id NOT IN (SELECT id FROM exchange_snapshot ORDER BY seq DESC, id DESC LIMIT 3)",
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

async fn write_orders(tx: &mut Transaction<'_, Postgres>, b: &Batch) -> Result<(), sqlx::Error> {
    if b.orders.is_empty() {
        return Ok(());
    }
    let o: Vec<&OrderMeta> = b.orders.values().collect();
    sqlx::query(
        "INSERT INTO exchange_order (id, account_id, symbol, side, type, price, qty, filled_qty, tif, post_only,
           client_order_id, status, created_at, updated_at)
         SELECT id, a, s, sd, ty, p, q, f, tif, po, cid, st, to_timestamp(c), to_timestamp(u)
         FROM UNNEST($1::bigint[], $2::bigint[], $3::text[], $4::text[], $5::text[], $6::bigint[], $7::bigint[],
           $8::bigint[], $9::text[], $10::bool[], $11::text[], $12::text[], $13::float8[], $14::float8[])
           AS x(id, a, s, sd, ty, p, q, f, tif, po, cid, st, c, u)
         ON CONFLICT (id) DO UPDATE
           SET filled_qty = EXCLUDED.filled_qty, status = EXCLUDED.status, updated_at = EXCLUDED.updated_at",
    )
    .bind(o.iter().map(|m| m.id as i64).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.account as i64).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.symbol.clone()).collect::<Vec<_>>())
    .bind(o.iter().map(|m| side_str(m.side).to_string()).collect::<Vec<_>>())
    .bind(o.iter().map(|m| if m.limit.is_some() { "limit" } else { "market" }.to_string()).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.limit).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.qty).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.filled).collect::<Vec<_>>())
    .bind(o.iter().map(|m| tif_str(m.tif).to_string()).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.post_only).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.client_order_id.clone()).collect::<Vec<_>>())
    .bind(o.iter().map(|m| m.status.clone()).collect::<Vec<_>>())
    .bind(o.iter().map(|m| ms_to_s(m.created)).collect::<Vec<_>>())
    .bind(o.iter().map(|m| ms_to_s(m.updated)).collect::<Vec<_>>())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[allow(clippy::type_complexity)]
async fn write_trades_fills(
    tx: &mut Transaction<'_, Postgres>,
    b: &Batch,
) -> Result<(), sqlx::Error> {
    if !b.trades.is_empty() {
        let mut cols: (
            Vec<i64>,
            Vec<i64>,
            Vec<String>,
            Vec<i64>,
            Vec<i64>,
            Vec<String>,
            Vec<i64>,
            Vec<i64>,
            Vec<f64>,
        ) = Default::default();
        for t in &b.trades {
            if let DbOp::Trade {
                id,
                seq,
                symbol,
                price,
                qty,
                aggressor,
                maker_order,
                taker_order,
                ts,
            } = t
            {
                cols.0.push(*id);
                cols.1.push(*seq as i64);
                cols.2.push(symbol.clone());
                cols.3.push(*price);
                cols.4.push(*qty);
                cols.5.push(side_str(*aggressor).into());
                cols.6.push(*maker_order as i64);
                cols.7.push(*taker_order as i64);
                cols.8.push(ms_to_s(*ts));
            }
        }
        sqlx::query(
            "INSERT INTO exchange_trade (id, seq, symbol, price, qty, aggressor, maker_order_id, taker_order_id, ts)
             SELECT id, sq, s, p, q, a, m, t, to_timestamp(ts) FROM UNNEST($1::bigint[], $2::bigint[], $3::text[],
               $4::bigint[], $5::bigint[], $6::text[], $7::bigint[], $8::bigint[], $9::float8[]) AS u(id, sq, s, p, q, a, m, t, ts)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(cols.0).bind(cols.1).bind(cols.2).bind(cols.3).bind(cols.4)
        .bind(cols.5).bind(cols.6).bind(cols.7).bind(cols.8)
        .execute(&mut **tx)
        .await?;
    }
    if !b.fills.is_empty() {
        let mut c: (
            Vec<i64>,
            Vec<i64>,
            Vec<i64>,
            Vec<i64>,
            Vec<String>,
            Vec<String>,
            Vec<i64>,
            Vec<i64>,
            Vec<i64>,
            Vec<String>,
            Vec<f64>,
        ) = Default::default();
        for f in &b.fills {
            if let DbOp::Fill {
                id,
                order_id,
                account,
                trade_id,
                symbol,
                side,
                price,
                qty,
                fee,
                maker,
                ts,
            } = f
            {
                c.0.push(*id);
                c.1.push(*order_id as i64);
                c.2.push(*account as i64);
                c.3.push(*trade_id);
                c.4.push(symbol.clone());
                c.5.push(side_str(*side).into());
                c.6.push(*price);
                c.7.push(*qty);
                c.8.push(*fee);
                c.9.push(if *maker { "maker" } else { "taker" }.into());
                c.10.push(ms_to_s(*ts));
            }
        }
        sqlx::query(
            "INSERT INTO exchange_fill (id, order_id, account_id, trade_id, symbol, side, price, qty, fee, liquidity, ts)
             SELECT id, o, a, t, s, sd, p, q, f, l, to_timestamp(ts) FROM UNNEST($1::bigint[], $2::bigint[], $3::bigint[],
               $4::bigint[], $5::text[], $6::text[], $7::bigint[], $8::bigint[], $9::bigint[], $10::text[], $11::float8[])
               AS u(id, o, a, t, s, sd, p, q, f, l, ts)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(c.0).bind(c.1).bind(c.2).bind(c.3).bind(c.4).bind(c.5)
        .bind(c.6).bind(c.7).bind(c.8).bind(c.9).bind(c.10)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

// ─── Startup ─────────────────────────────────────────────────────────────

const MS: &str = "(extract(epoch from {}) * 1000)::bigint";

fn ms(col: &'static str) -> String {
    MS.replace("{}", col)
}

fn season_from(row: &sqlx::postgres::PgRow) -> Season {
    Season {
        id: row.get("id"),
        seed: row.get::<i64, _>("seed") as u64,
        starts_at: row.get("s"),
        ends_at: row.get("e"),
    }
}

/// First instant of the next calendar month (UTC) after `now`.
pub fn next_month_start(now: Ts) -> Ts {
    // Civil-from-days (Howard Hinnant), enough for a month boundary.
    let days = now.div_euclid(DAY_MS);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    // days_from_civil(ny, nm, 1)
    let yy = if nm <= 2 { ny - 1 } else { ny };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = if nm > 2 { nm - 3 } else { nm + 9 };
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) * DAY_MS
}

pub async fn current_season(pool: &PgPool) -> Result<Option<Season>, sqlx::Error> {
    let q = format!(
        "SELECT id, seed, {} AS s, {} AS e FROM exchange_season WHERE status = 'active' ORDER BY id DESC LIMIT 1",
        ms("starts_at"),
        ms("ends_at")
    );
    Ok(sqlx::query(AssertSqlSafe(q.as_str()))
        .fetch_optional(pool)
        .await?
        .as_ref()
        .map(season_from))
}

pub async fn create_season(pool: &PgPool, seed: u64, now: Ts) -> Result<Season, sqlx::Error> {
    let q = format!(
        "INSERT INTO exchange_season (seed, starts_at, ends_at) VALUES ($1, to_timestamp($2), to_timestamp($3))
         RETURNING id, seed, {} AS s, {} AS e",
        ms("starts_at"),
        ms("ends_at")
    );
    let row = sqlx::query(AssertSqlSafe(q.as_str()))
        .bind(seed as i64)
        .bind(ms_to_s(now))
        .bind(ms_to_s(next_month_start(now)))
        .fetch_one(pool)
        .await?;
    Ok(season_from(&row))
}

pub async fn end_season(pool: &PgPool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE exchange_season SET status = 'ended' WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn season_by_id(pool: &PgPool, id: i64) -> Result<Option<Season>, sqlx::Error> {
    let q = format!(
        "SELECT id, seed, {} AS s, {} AS e FROM exchange_season WHERE id = $1",
        ms("starts_at"),
        ms("ends_at")
    );
    Ok(sqlx::query(AssertSqlSafe(q.as_str()))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .as_ref()
        .map(season_from))
}

pub async fn latest_snapshot(pool: &PgPool) -> Result<Option<(u64, Vec<u8>)>, sqlx::Error> {
    let row =
        sqlx::query("SELECT seq, state FROM exchange_snapshot ORDER BY seq DESC, id DESC LIMIT 1")
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|r| (r.get::<i64, _>("seq") as u64, r.get("state"))))
}

pub async fn journal_after(pool: &PgPool, seq: u64) -> Result<Vec<(u64, Ts, Value)>, sqlx::Error> {
    let q = format!(
        "SELECT seq, {} AS t, event FROM exchange_journal WHERE seq > $1 ORDER BY seq",
        ms("ts")
    );
    let rows = sqlx::query(AssertSqlSafe(q.as_str())).bind(seq as i64).fetch_all(pool).await?;
    Ok(rows
        .iter()
        .map(|r| {
            (
                r.get::<i64, _>("seq") as u64,
                r.get::<i64, _>("t"),
                r.get::<Value, _>("event"),
            )
        })
        .collect())
}

pub async fn write_snapshot(pool: &PgPool, seq: u64, state: &[u8]) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO exchange_snapshot (seq, state) VALUES ($1, $2)")
        .bind(seq as i64)
        .bind(state)
        .execute(pool)
        .await?;
    Ok(())
}

/// Member accounts of a season: account id -> user id.
pub async fn season_members(
    pool: &PgPool,
    season: i64,
) -> Result<HashMap<AccountId, String>, sqlx::Error> {
    let rows = sqlx::query("SELECT id, user_id FROM exchange_account WHERE season_id = $1 AND user_id IS NOT NULL AND NOT is_bot")
        .bind(season)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get::<i64, _>("id") as AccountId, r.get("user_id")))
        .collect())
}

pub async fn max_news_id(pool: &PgPool) -> Result<i64, sqlx::Error> {
    Ok(
        sqlx::query("SELECT COALESCE(MAX(id), 0) AS m FROM exchange_news")
            .fetch_one(pool)
            .await?
            .get("m"),
    )
}

/// Creates (or finds) the member's account row for the season.
pub async fn upsert_member(
    pool: &PgPool,
    season: i64,
    user: &str,
    cash: Cents,
) -> Result<AccountId, sqlx::Error> {
    let row = sqlx::query(
        "INSERT INTO exchange_account (user_id, season_id, cash) VALUES ($1, $2, $3)
         ON CONFLICT (season_id, user_id) DO UPDATE SET user_id = EXCLUDED.user_id RETURNING id",
    )
    .bind(user)
    .bind(season)
    .bind(cash)
    .fetch_one(pool)
    .await?;
    Ok(row.get::<i64, _>("id") as AccountId)
}

pub async fn ensure_bot_rows(
    pool: &PgPool,
    season: i64,
    bots: &[(AccountId, Option<String>)],
) -> Result<(), sqlx::Error> {
    for (id, firm) in bots {
        sqlx::query(
            "INSERT INTO exchange_account (id, is_bot, firm_id, season_id, cash) VALUES ($1, true, $2, $3, 0)
             ON CONFLICT (id) DO UPDATE SET firm_id = EXCLUDED.firm_id, season_id = EXCLUDED.season_id",
        )
        .bind(*id as i64)
        .bind(firm)
        .bind(season)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// The member's 30-day volume window, from `exchange_volume_daily` (it carries across seasons).
pub async fn volume_window(
    pool: &PgPool,
    user: &str,
    now: Ts,
) -> Result<VolumeWindow, sqlx::Error> {
    let today = now.div_euclid(DAY_MS);
    let rows = sqlx::query(
        "SELECT (day - DATE '1970-01-01')::bigint AS d, notional FROM exchange_volume_daily
         WHERE user_id = $1 AND day > DATE '1970-01-01' + ($2::bigint - 30)::int",
    )
    .bind(user)
    .bind(today)
    .fetch_all(pool)
    .await?;
    let mut w = VolumeWindow {
        last_day: today,
        ..Default::default()
    };
    for r in rows {
        let d: i64 = r.get("d");
        let n: i64 = r.get("notional");
        if d <= today {
            w.buckets[d.rem_euclid(30) as usize] += n;
            w.total += n;
        }
    }
    Ok(w)
}

/// Snapshots kept. Recovery needs only the newest; the older ones are fallbacks.
pub const SNAPSHOTS_KEPT: i64 = 5;

/// Rows one retention DELETE removes at most, so no statement holds its locks for long; each table is deleted in a
/// loop of these until nothing matches. Autovacuum reclaims the space; nothing runs VACUUM FULL.
pub const RETENTION_BATCH: u64 = 10_000;
/// Journal rows older than the oldest kept snapshot are kept this much longer, for debugging a recent incident.
pub const JOURNAL_MARGIN: &str = "2 hours";

/// Retention, run hourly (spec "Persistence"):
/// - the newest [`SNAPSHOTS_KEPT`] snapshots (one a minute);
/// - the journal back to the oldest kept snapshot, so recovery can start from any of them, plus [`JOURNAL_MARGIN`].
///   It is internal recovery data;
/// - the public trade tape for 7 days, and past that until its day is archived to R2;
/// - candles and members' orders and fills forever (members' history).
///
/// Bot orders and fills are no longer written; the bot rows deleted below are from before that.
pub async fn retention(pool: &PgPool) -> Result<(), sqlx::Error> {
    delete_in_batches(
        pool,
        "exchange_snapshot",
        "seq < COALESCE((SELECT MIN(seq) FROM (SELECT seq FROM exchange_snapshot ORDER BY seq DESC LIMIT $1) AS kept), 0)",
        Some(SNAPSHOTS_KEPT),
    )
    .await?;
    delete_in_batches(
        pool,
        "exchange_journal",
        &format!(
            "ts < now() - interval '{JOURNAL_MARGIN}' AND seq <= COALESCE((SELECT MIN(seq) FROM exchange_snapshot), 0)"
        ),
        None,
    )
    .await?;
    // A day of the tape goes only once its R2 archive object is verified (spec "Research archive"): the
    // site's exchange.archive job writes the `exchange_archive` row after checking the upload.
    delete_in_batches(pool, "exchange_trade", TRADE_RETENTION, None).await?;
    let bot = "(account_id >= $1 OR account_id IN (SELECT id FROM exchange_account WHERE is_bot))";
    delete_in_batches(
        pool,
        "exchange_fill",
        &format!("ts < now() - interval '1 day' AND {bot}"),
        Some(BOT_ACCOUNT_BASE as i64),
    )
    .await?;
    delete_in_batches(
        pool,
        "exchange_order",
        &format!("status <> 'open' AND updated_at < now() - interval '1 day' AND {bot}"),
        Some(BOT_ACCOUNT_BASE as i64),
    )
    .await?;
    Ok(())
}

/// Trades older than 7 days whose UTC day has a verified archive object.
pub const TRADE_RETENTION: &str =
    "ts < now() - interval '7 days' AND EXISTS (SELECT 1 FROM exchange_archive a \
     WHERE a.dataset = 'trades' AND a.day = (exchange_trade.ts AT TIME ZONE 'UTC')::date)";

/// `(dataset, YYYY-MM-DD)` of every verified archive object among `datasets`.
pub async fn archived_days(
    pool: &PgPool,
    datasets: &[&str],
) -> Result<std::collections::HashSet<(String, String)>, sqlx::Error> {
    let ds: Vec<String> = datasets.iter().map(|d| d.to_string()).collect();
    let rows = sqlx::query(
        "SELECT dataset, to_char(day, 'YYYY-MM-DD') AS day FROM exchange_archive WHERE dataset = ANY($1)",
    )
    .bind(ds)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| (r.get::<String, _>("dataset"), r.get::<String, _>("day")))
        .collect())
}

/// `DELETE FROM table WHERE cond` in statements of at most [`RETENTION_BATCH`] rows. `cond` may use `$1` (`bind`).
async fn delete_in_batches(
    pool: &PgPool,
    table: &str,
    cond: &str,
    bind: Option<i64>,
) -> Result<u64, sqlx::Error> {
    let sql = format!(
        "DELETE FROM {table} WHERE ctid IN (SELECT ctid FROM {table} WHERE {cond} LIMIT {RETENTION_BATCH})"
    );
    let mut total = 0;
    loop {
        let mut q = sqlx::query(AssertSqlSafe(sql.as_str()));
        if let Some(b) = bind {
            q = q.bind(b);
        }
        let n = q.execute(pool).await?.rows_affected();
        total += n;
        if n < RETENTION_BATCH {
            return Ok(total);
        }
    }
}

// ─── Reads (history the engine does not keep) ────────────────────────────

pub fn side_of(s: &str) -> Side {
    if s == "sell" {
        Side::Sell
    } else {
        Side::Buy
    }
}

pub async fn trades(
    pool: &PgPool,
    symbol: &str,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<sqlx::postgres::PgRow>, sqlx::Error> {
    let q = format!(
        "SELECT id, price, qty, aggressor, {} AS ts FROM exchange_trade WHERE symbol = $1 AND id < $2 ORDER BY id DESC LIMIT $3",
        ms("ts")
    );
    sqlx::query(AssertSqlSafe(q.as_str()))
        .bind(symbol)
        .bind(before.unwrap_or(i64::MAX))
        .bind(limit)
        .fetch_all(pool)
        .await
}

/// Each stock's close in the last stored 1m bar before `before` (minute-aligned): its last price then, the seed
/// of the index for [`crate::fine::FineRebuild`]. One indexed lookup per stock.
pub async fn index_seed(
    pool: &PgPool,
    before: Ts,
) -> Result<Vec<Option<rmx_core::Price>>, sqlx::Error> {
    let mut seed = vec![None; rmx_core::INSTRUMENTS.len()];
    for (i, inst) in rmx_core::INSTRUMENTS.iter().enumerate() {
        if inst.kind != rmx_core::Kind::Stock {
            continue;
        }
        seed[i] = sqlx::query_scalar(
            "SELECT c FROM exchange_candle WHERE symbol = $1 AND interval = '1m' AND t < to_timestamp($2)
             ORDER BY t DESC LIMIT 1",
        )
        .bind(inst.symbol)
        .bind(ms_to_s(before))
        .fetch_optional(pool)
        .await?;
    }
    Ok(seed)
}

/// Streams the trades at or after `from` with `id <= upto` in sequence order into `f(symbol index, ts, px, qty)`.
/// Streamed, not collected: 12 hours of trades can be a million rows.
pub async fn each_trade_since(
    pool: &PgPool,
    from: Ts,
    upto: i64,
    mut f: impl FnMut(usize, Ts, i64, i64),
) -> Result<(), sqlx::Error> {
    use futures_util::TryStreamExt;
    let q = format!(
        "SELECT symbol, price, qty, {} AS ts FROM exchange_trade WHERE ts >= to_timestamp($1) AND id <= $2 ORDER BY id",
        ms("ts")
    );
    let mut rows = sqlx::query(AssertSqlSafe(q.as_str())).bind(ms_to_s(from)).bind(upto).fetch(pool);
    while let Some(r) = rows.try_next().await? {
        let sym: String = r.get("symbol");
        if let Some(id) = rmx_core::symbol_id(&sym) {
            f(id.0 as usize, r.get("ts"), r.get("price"), r.get("qty"));
        }
    }
    Ok(())
}

pub async fn candles(
    pool: &PgPool,
    symbol: &str,
    interval: &str,
    from: Option<Ts>,
    to: Option<Ts>,
    limit: i64,
) -> Result<Vec<Candle>, sqlx::Error> {
    let q = format!(
        "SELECT {} AS t, o, h, l, c, v FROM exchange_candle WHERE symbol = $1 AND interval = $2
           AND t >= to_timestamp($3) AND t <= to_timestamp($4) ORDER BY t DESC LIMIT $5",
        ms("t")
    );
    let rows = sqlx::query(AssertSqlSafe(q.as_str()))
        .bind(symbol)
        .bind(interval)
        .bind(ms_to_s(from.unwrap_or(0)))
        .bind(ms_to_s(to.unwrap_or(4_102_444_800_000)))
        .bind(limit)
        .fetch_all(pool)
        .await?;
    let mut v: Vec<Candle> = rows
        .iter()
        .map(|r| Candle {
            t: r.get("t"),
            o: r.get("o"),
            h: r.get("h"),
            l: r.get("l"),
            c: r.get("c"),
            v: r.get("v"),
        })
        .collect();
    v.reverse();
    Ok(v)
}

pub async fn news(
    pool: &PgPool,
    symbol: Option<&str>,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<sqlx::postgres::PgRow>, sqlx::Error> {
    let q = format!(
        "SELECT id, {} AS ts, COALESCE(symbols, '{{}}') AS symbols, headline FROM exchange_news
         WHERE id < $1 AND ($2::text IS NULL OR $2 = ANY(symbols)) ORDER BY id DESC LIMIT $3",
        ms("ts")
    );
    sqlx::query(AssertSqlSafe(q.as_str()))
        .bind(before.unwrap_or(i64::MAX))
        .bind(symbol)
        .bind(limit)
        .fetch_all(pool)
        .await
}

pub async fn fills(
    pool: &PgPool,
    account: AccountId,
    symbol: Option<&str>,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<sqlx::postgres::PgRow>, sqlx::Error> {
    let q = format!(
        "SELECT id, order_id, symbol, side, price, qty, fee, liquidity, {} AS ts FROM exchange_fill
         WHERE account_id = $1 AND ($2::text IS NULL OR symbol = $2) AND id < $3 ORDER BY id DESC LIMIT $4",
        ms("ts")
    );
    sqlx::query(AssertSqlSafe(q.as_str()))
        .bind(account as i64)
        .bind(symbol)
        .bind(before.unwrap_or(i64::MAX))
        .bind(limit)
        .fetch_all(pool)
        .await
}

pub async fn orders(
    pool: &PgPool,
    account: AccountId,
    symbol: Option<&str>,
    limit: i64,
) -> Result<Vec<OrderMeta>, sqlx::Error> {
    let q = format!(
        "SELECT id, symbol, side, price, qty, filled_qty, tif, post_only, client_order_id, status,
           {} AS c, {} AS u FROM exchange_order
         WHERE account_id = $1 AND ($2::text IS NULL OR symbol = $2) ORDER BY id DESC LIMIT $3",
        ms("created_at"),
        ms("updated_at")
    );
    let rows = sqlx::query(AssertSqlSafe(q.as_str()))
        .bind(account as i64)
        .bind(symbol)
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| OrderMeta {
            id: r.get::<i64, _>("id") as u64,
            account,
            symbol: r.get("symbol"),
            side: side_of(r.get("side")),
            limit: r.get("price"),
            qty: r.get("qty"),
            filled: r.get("filled_qty"),
            tif: match r.get::<&str, _>("tif") {
                "ioc" => rmx_core::TimeInForce::Ioc,
                "day" => rmx_core::TimeInForce::Day,
                _ => rmx_core::TimeInForce::Gtc,
            },
            post_only: r.get("post_only"),
            client_order_id: r.get("client_order_id"),
            status: r.get("status"),
            created: r.get("c"),
            updated: r.get("u"),
        })
        .collect())
}

/// Member accounts of a season with at least one fill: (account, user, cash).
pub async fn leaderboard_accounts(
    pool: &PgPool,
    season: i64,
) -> Result<Vec<(AccountId, String, Cents)>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT a.id, a.user_id, a.cash FROM exchange_account a
         WHERE a.season_id = $1 AND NOT a.is_bot AND a.user_id IS NOT NULL
           AND EXISTS (SELECT 1 FROM exchange_fill f WHERE f.account_id = a.id)",
    )
    .bind(season)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            (
                r.get::<i64, _>("id") as AccountId,
                r.get("user_id"),
                r.get("cash"),
            )
        })
        .collect())
}
