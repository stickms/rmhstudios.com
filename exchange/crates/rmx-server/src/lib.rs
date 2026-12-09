//! rmx-server: the RMexcHange exchange service (spec "rmx-server"). One engine thread ([`core::Actor`])
//! owns the market; axum serves the internal HTTP API and the WebSocket stream; sqlx persists to the
//! Prisma-defined `exchange_*` tables; restart = latest snapshot + journal replay.

pub mod archive;
pub mod core;
pub mod db;
pub mod driver;
pub mod exchange;
pub mod fine;
pub mod fmt;
pub mod http;
pub mod state;
pub mod token;
pub mod ws;

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::core::{now_ms, Actor, Core};
use crate::driver::{MarketDriver, SimMarket};
use crate::http::{AppState, Shared};

/// Refills the memory-only 1s/5s/15s bars from `exchange_trade` (spec "Sub-minute candles"): the stored trades up
/// to the snapshot, then the bars the journal replay already built on top.
async fn rebuild_fine(
    pool: &sqlx::PgPool,
    core: &mut Core,
    now: rmx_core::Ts,
    upto: i64,
) -> Result<(), sqlx::Error> {
    let mut from = now - fine::FINE_HISTORY_MS;
    from -= from.rem_euclid(60_000);
    let seed = db::index_seed(pool, from).await?;
    let mut rb = fine::FineRebuild::new(&core.state.index_base, seed);
    db::each_trade_since(pool, from, upto, |i, ts, px, qty| rb.trade(i, ts, px, qty)).await?;
    let mut rebuilt = rb.fine;
    rebuilt.extend(std::mem::take(&mut core.state.fine));
    core.state.fine = rebuilt;
    Ok(())
}

pub struct Config {
    pub database_url: String,
    pub secret: String,
    /// Seed for a newly created season (`RMX_SEASON_SEED`); random when unset.
    pub season_seed: Option<u64>,
    /// Run the 250 ms timer (driver, sessions, snapshots). Tests turn it off for determinism.
    pub ticking: bool,
    /// WebSocket connection caps and idle timeout.
    pub ws: ws::WsLimits,
    /// Research-archive segment directory (`RMX_ARCHIVE_DIR`); None turns the recorder off.
    pub archive_dir: Option<std::path::PathBuf>,
}

pub struct App {
    pub state: Shared,
    pub router: axum::Router,
    engine: Option<std::thread::JoinHandle<()>>,
    /// The archive writer thread; it finishes its segments once the engine (holding the recorder) is gone.
    archive: Option<std::thread::JoinHandle<()>>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

pub fn random_seed() -> u64 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_i64(now_ms());
    h.finish() >> 1
}

/// Builds the driver: rmx-sim's market (value model, firms, background traders).
pub fn make_driver(seed: u64, now: i64) -> Box<dyn MarketDriver> {
    Box::new(SimMarket::new(seed, now))
}

impl App {
    pub async fn start(cfg: Config) -> Result<App, String> {
        let pool = db::connect(&cfg.database_url)
            .await
            .map_err(|e| format!("database: {e}"))?;
        let now = now_ms();
        let season = match db::current_season(&pool).await.map_err(|e| e.to_string())? {
            Some(s) => s,
            None => db::create_season(&pool, cfg.season_seed.unwrap_or_else(random_seed), now)
                .await
                .map_err(|e| e.to_string())?,
        };
        let snapshot = db::latest_snapshot(&pool)
            .await
            .map_err(|e| e.to_string())?;
        let journal = db::journal_after(&pool, snapshot.as_ref().map_or(0, |s| s.0))
            .await
            .map_err(|e| e.to_string())?;
        let (ptx, prx) = tokio::sync::mpsc::unbounded_channel();
        let driver = make_driver(season.seed, now);
        db::ensure_bot_rows(&pool, season.id, &driver.bot_accounts())
            .await
            .map_err(|e| e.to_string())?;
        // Trades up to the snapshot are in the database; the journal replay reproduces the rest in memory.
        let snapshot_seq = snapshot.as_ref().map_or(0, |s| s.0);
        let genesis = snapshot.is_none() && journal.is_empty();
        let (mut core, driver_state, replayed) =
            Core::recover(driver, season.clone(), snapshot, journal, now, Some(ptx))?;
        if genesis {
            // Pins the engine's start time and session state, so a replay from here is exact.
            db::write_snapshot(&pool, 0, &core.snapshot_bytes())
                .await
                .map_err(|e| e.to_string())?;
        }
        core.restore_driver(driver_state, &replayed, now);
        if let Err(e) = rebuild_fine(&pool, &mut core, now, snapshot_seq as i64).await {
            // Sub-minute charts are never a reason not to trade: they start from the replayed trades only.
            eprintln!("rmx-server: sub-minute candle rebuild failed: {e}");
        }
        let mut users = db::season_members(&pool, season.id)
            .await
            .map_err(|e| e.to_string())?;
        // A crash between `upsert_member` (an immediate write) and the journalled `OpenAccount` leaves a row the
        // engine never saw. Dropping it from the cache makes the member's next request open the account again.
        users.retain(|account, _| core.ex.engine().account(*account).is_some());
        let members: HashMap<String, (i64, u64)> = users
            .iter()
            .map(|(a, u)| (u.clone(), (season.id, *a)))
            .collect();
        core.state.users = users;
        core.state.next_news_id = core
            .state
            .next_news_id
            .max(db::max_news_id(&pool).await.map_err(|e| e.to_string())? + 1);

        let mut archive = None;
        if let Some(dir) = &cfg.archive_dir {
            // The archive is never a reason not to trade: an unusable directory only turns the recorder off.
            match archive::Recorder::start(dir.clone()) {
                Ok((rec, handle)) => {
                    core.recorder = Some(rec);
                    archive = Some(handle);
                }
                Err(e) => eprintln!(
                    "rmx-server: archive dir {} unusable, recording off: {e}",
                    dir.display()
                ),
            }
        }
        let archive_dropped = core.recorder.as_ref().map(|r| r.dropped());
        let lag = Arc::new(db::PersistLag::default());
        core.lag = lag.clone();
        let persister = tokio::spawn(db::persister(pool.clone(), prx, lag.clone()));
        let (actor, engine) = Actor::spawn(core, cfg.ticking);
        let state: Shared = Arc::new(AppState {
            actor,
            pool,
            secret: cfg.secret,
            members: Mutex::new(members),
            colo_buckets: Mutex::new(HashMap::new()),
            lag,
            archive_dropped,
            ws_limits: cfg.ws,
            ws_conns: Mutex::new(ws::WsConns::default()),
            stream_jobs: Arc::new(tokio::sync::Semaphore::new(ws::STREAM_JOBS)),
        });
        let mut tasks = vec![persister];
        if cfg.ticking {
            tasks.push(tokio::spawn(season_task(state.clone())));
            tasks.push(tokio::spawn(retention_task(
                state.clone(),
                cfg.archive_dir.clone(),
            )));
        }
        Ok(App {
            router: http::router(state.clone()),
            state,
            engine: Some(engine),
            archive,
            tasks,
        })
    }

    /// Stops the engine after committing everything queued; `snapshot` writes a final snapshot first
    /// (graceful shutdown). Without it this behaves like a crash right after the last batch committed.
    pub async fn stop(mut self, snapshot: bool) {
        self.state.actor.stop(snapshot).await;
        if let Some(h) = self.engine.take() {
            let _ = tokio::task::spawn_blocking(move || h.join()).await;
        }
        if let Some(h) = self.archive.take() {
            let _ = tokio::task::spawn_blocking(move || h.join()).await;
        }
        for t in &self.tasks {
            t.abort();
        }
    }
}

/// Ends the season at `ends_at`: settle members, start the next season with a new seed.
async fn season_task(s: Shared) {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let Ok(ends) = s.actor.call(|c| c.season.ends_at).await else {
            return;
        };
        if now_ms() >= ends {
            if let Err(e) = rollover(&s, random_seed()).await {
                eprintln!("rmx-server: season rollover failed, will retry: {e}");
            }
        }
    }
}

/// Settles the current season (member holdings become cash at the last price, so the final equity stays
/// in the old season's rows), marks it ended, and opens the next one. Members get fresh 100,000.00
/// accounts in the new season on their next call.
pub async fn rollover(s: &Shared, seed: u64) -> Result<core::Season, String> {
    let gone = |_| "engine stopped".to_string();
    let (old, flushed) = s
        .actor
        .call(|c| {
            c.settle_season(now_ms());
            (c.season.id, c.persist_flush())
        })
        .await
        .map_err(gone)?;
    if let Some(f) = flushed {
        let _ = f.await;
    }
    db::end_season(&s.pool, old)
        .await
        .map_err(|e| e.to_string())?;
    let next = db::create_season(&s.pool, seed, now_ms())
        .await
        .map_err(|e| e.to_string())?;
    let n = next.clone();
    s.actor
        .call(move |c| c.start_season(n, now_ms()))
        .await
        .map_err(gone)?;
    let bots = s
        .actor
        .call(|c| c.driver.bot_accounts())
        .await
        .map_err(gone)?;
    db::ensure_bot_rows(&s.pool, next.id, &bots)
        .await
        .map_err(|e| e.to_string())?;
    // Old-season cache entries are ignored by season id; drop them to free memory.
    s.members
        .lock()
        .expect("lock")
        .retain(|_, (sid, _)| *sid == next.id);
    Ok(next)
}

async fn retention_task(s: Shared, archive_dir: Option<std::path::PathBuf>) {
    loop {
        if let Err(e) = db::retention(&s.pool).await {
            eprintln!("rmx-server: retention failed: {e}");
        }
        if let Some(dir) = archive_dir.clone() {
            // Local segments go once their day's R2 object is verified (`exchange_archive`).
            match db::archived_days(&s.pool, &archive::DATASETS).await {
                Ok(done) => {
                    let _ = tokio::task::spawn_blocking(move || archive::prune(&dir, &done)).await;
                }
                Err(e) => eprintln!("rmx-server: archive prune failed: {e}"),
            }
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}
