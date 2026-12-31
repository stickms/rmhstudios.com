//! Coins, items, XP and money. Compared row by row, with two runs at the same moment (docs/rust-wave.md).
//!
//! The group's queues, all Node's until they are in `JOBS`:
//! engagement.progression, economy.community-goals, economy.scheduled-gifts, economy.wishlist-alerts,
//! gifting.birthdays, gifting.exchange-draws, arcade.rivals, communities.challenge-finalize, exchange.archive,
//! exchange-bots.run, exchange-bots.plan, exchange-bots.post, account.billing-sync, account.billing-reconcile,
//! altair.verify-coop, altair.verify-solo, speedrun.reverify.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/economy.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-economy.test.ts`.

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
