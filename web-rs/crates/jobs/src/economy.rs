//! Coins, items, XP and money. Compared row by row, with two runs at the same moment (docs/rust-wave.md).
//!
//! In `JOBS`: economy.community-goals, economy.scheduled-gifts, economy.wishlist-alerts, gifting.birthdays,
//! gifting.exchange-draws, communities.challenge-finalize, exchange.archive, exchange-bots.run, engagement.progression,
//! arcade.rivals.
//!
//! Node's still: exchange-bots.plan and exchange-bots.post (they write with a language model through the
//! personas of lib/rmhark-ai), account.billing-sync and account.billing-reconcile (Stripe), altair.verify-coop, altair.verify-solo and
//! speedrun.reverify (they run the TypeScript game engines again).
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/economy.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-economy.test.ts`.

mod archive;
mod events;
mod exchange_bots;
mod gifts;
mod goals;
mod progression;
mod rivals;
mod rmx;
mod wishlist;

use serde_json::Value;
use site_api::fail::Fail;
use tokio::task::JoinSet;

use crate::{Ctx, Job, job, unknown};

pub const JOBS: &[Job] = &[
    job("economy.community-goals", 10),
    job("economy.scheduled-gifts", 5),
    job("economy.wishlist-alerts", 30),
    job("gifting.birthdays", 30),
    job("gifting.exchange-draws", 10),
    job("communities.challenge-finalize", 10),
    job("exchange.archive", 30),
    job("exchange-bots.run", 5),
    job("engagement.progression", 2),
    job("arcade.rivals", 30),
];

pub async fn run(ctx: &Ctx, name: &str, data: &Value) -> Result<(), Fail> {
    match name {
        "economy.community-goals" => goals::sweep(ctx).await,
        "economy.scheduled-gifts" => gifts::deliver_due(ctx).await,
        "economy.wishlist-alerts" => wishlist::alerts(ctx).await,
        "gifting.birthdays" => events::birthdays(ctx).await,
        "gifting.exchange-draws" => events::exchange_draws(ctx).await,
        "communities.challenge-finalize" => events::challenges(ctx).await,
        "exchange.archive" => archive::run(ctx).await,
        "exchange-bots.run" => exchange_bots::run(ctx).await,
        "engagement.progression" => progression::run(ctx, data).await,
        "arcade.rivals" => rivals::run(ctx).await,
        other => Err(unknown(other)),
    }
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
