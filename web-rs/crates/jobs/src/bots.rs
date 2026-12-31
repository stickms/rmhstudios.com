//! The Discord bot (server/discord-bot, a gateway connection that `serve` holds, beside its crons) and the
//! RMHark bot worker (lib/rmhark-ai).
//!
//! Here: none.
//!
//! Node's, discord-bot.*: each tick reads the gateway connection's state and shares the tracker's lock with its
//! handlers, so the five queues and the connection (server/discord-bot/jobs.ts) move together or not at all, and the bot
//! is not ported. No name of theirs is in the list, so `JOBS_RUST` cannot stop or move the gateway.
//!
//! Node's, bot-worker.*: each writes with a language model through the personas of lib/rmhark-ai (post and refresh make
//! pictures too), and `site-api` has neither a model client nor those prompts.
//!
//! The group's queues:
//! discord-bot.care-tick, discord-bot.watch-flush, discord-bot.watch-identity, discord-bot.watch-summary,
//! discord-bot.gateway-heartbeat, bot-worker.maintain, bot-worker.post, bot-worker.reply, bot-worker.dm,
//! bot-worker.refresh, bot-worker.fill.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/bots.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-bots.test.ts`.

use serde_json::Value;
use site_api::fail::Fail;
use tokio::task::JoinSet;

use crate::{Ctx, Job, unknown};

pub const JOBS: &[Job] = &[];

#[allow(clippy::match_single_binding)]
pub async fn run(_ctx: &Ctx, name: &str, _data: &Value) -> Result<(), Fail> {
    match name {
        other => Err(unknown(other)),
    }
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
