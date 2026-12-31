//! The Discord bot (server/discord-bot, a gateway connection that `serve` holds, beside its crons) and the
//! RMHark bot worker (lib/rmhark-ai).
//!
//! Node's, discord-bot.*: each tick reads the gateway connection's state and shares the tracker's lock with its
//! handlers, so the five queues and the connection (server/discord-bot/jobs.ts) move together or not at all, and the bot
//! is not ported. No name of theirs is in the list, so `JOBS_RUST` cannot stop or move the gateway.
//!
//! Here: the six bot-worker.* queues (`src/bots/`). Without `DEEPSEEK_API_KEY` a run does nothing, as Node registers
//! nothing. What differs from Node: a stock photograph is cut by our own reading of libvips' `attention` and written by
//! another encoder, a feed that is not well-formed XML gives no headlines, and a comment written ahead is taken
//! before it is published, so that two runs never publish it twice. The exchange's trading bots are not here.
//!
//! The group's queues:
//! discord-bot.care-tick, discord-bot.watch-flush, discord-bot.watch-identity, discord-bot.watch-summary,
//! discord-bot.gateway-heartbeat, bot-worker.maintain, bot-worker.post, bot-worker.reply, bot-worker.dm,
//! bot-worker.refresh, bot-worker.fill.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/bots.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-bots.test.ts`.

use std::sync::{LazyLock, Mutex, PoisonError};

use futures_util::stream::{self, StreamExt};
use serde_json::Value;
use site_api::fail::Fail;
use site_api::js::At;
use site_api::llm;
use tokio::task::JoinSet;

use crate::{Ctx, Job, job, unknown};

mod config;
mod headlines;
mod looks;
mod net;
mod persona;
mod pictures;
mod prompts;
mod rng;
mod talk;

use config::{Config, Settings};
use rng::Rng;

pub const JOBS: &[Job] = &[
    job("bot-worker.maintain", 5),
    job("bot-worker.post", 10),
    job("bot-worker.reply", 10),
    job("bot-worker.dm", 5),
    job("bot-worker.refresh", 30),
    job("bot-worker.fill", 30),
];

/// Runs `tasks` with at most `limit` under way, started in order.
async fn limited<F: Future<Output = ()>>(limit: usize, tasks: Vec<F>) {
    stream::iter(tasks).buffer_unordered(limit).collect::<()>().await;
}

/// One run of a tick: what it works with.
struct Bots<'a> {
    ctx: &'a Ctx,
    cfg: Config,
    rng: Rng,
}

/// What the process remembers between runs, as the Node worker does: the last settings read and when they were
/// saved, and when the pool was last topped up and by which save.
#[derive(Default)]
struct Memory {
    settings: Option<Settings>,
    saved: Option<At>,
    maintained: Option<(At, Option<At>)>,
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

fn memory() -> std::sync::MutexGuard<'static, Memory> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Bots<'_> {
    async fn saved_settings(&self) -> Result<Option<(Settings, At)>, Fail> {
        let row = self
            .ctx
            .db
            .one(
                "jobs.bots.settings",
                r#"select "targetBotCount", "createBatch", "createIntervalMin", "postRateMultiplier",
                     "maxPostsPerTick", "updatedAt" from bot_worker_settings where id = 'default'"#,
                &[],
            )
            .await?;
        let Some(row) = row else { return Ok(None) };
        let int = |i: usize| row.try_get::<_, i32>(i).map(i64::from);
        let settings = Settings {
            target: int(0)?,
            batch: int(1)?,
            interval_min: int(2)?,
            multiplier: row.try_get(3)?,
            max_posts: int(4)?,
        };
        Ok(Some((settings.clamped(), row.try_get(5)?)))
    }

    /// The saved row, else the environment's defaults. A failed read keeps the last good value.
    async fn settings(&self) -> Settings {
        let read = self.saved_settings().await;
        let mut memory = memory();
        match read {
            Ok(saved) => {
                memory.settings = Some(saved.map_or(self.cfg.defaults, |(settings, _)| settings));
                memory.saved = saved.map(|(_, at)| at);
            }
            Err(why) => eprintln!("[bots] settings failed: {why:?}"),
        }
        memory.settings.unwrap_or(self.cfg.defaults)
    }

    /// Tops the pool up when one is due. Making bots waits for DeepSeek's off-peak hours.
    async fn maintain(&self) -> Result<(), Fail> {
        let now = self.ctx.now;
        if config::is_peak(now) {
            return Ok(());
        }
        let s = self.settings().await;
        {
            let mut memory = memory();
            let saved = memory.saved;
            let due = match memory.maintained {
                None => true,
                Some((last, seen)) => {
                    saved.is_some_and(|saved| saved.0 > seen.map_or(0, |seen| seen.0))
                        || now.0 - last.0 >= s.interval_min * config::MINUTE
                }
            };
            if !due {
                return Ok(());
            }
            memory.maintained = Some((now, saved));
        }
        self.maintain_pool(s).await
    }
}

/// A tick never fails its job, so pg-boss never retries it and nothing is posted twice.
pub async fn run(ctx: &Ctx, name: &str, _data: &Value) -> Result<(), Fail> {
    if !llm::is_configured() {
        return Ok(());
    }
    let bots = Bots { ctx, cfg: Config::load(), rng: Rng::from_env() };
    let done = match name {
        "bot-worker.maintain" => bots.maintain().await,
        "bot-worker.post" => bots.post_tick().await,
        "bot-worker.reply" => bots.reply_tick().await,
        "bot-worker.dm" => bots.dm_tick().await,
        "bot-worker.refresh" => bots.refresh().await,
        "bot-worker.fill" => bots.fill_tick().await,
        other => return Err(unknown(other)),
    };
    if let Err(why) = done {
        eprintln!("[bots] tick failed: {name}: {why:?}");
    }
    Ok(())
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
