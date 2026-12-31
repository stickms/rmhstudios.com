//! Mail, web push, outgoing webhooks and posts to other sites.
//!
//! Here: outbox.drain, notify.quiet-hours-flush, webhooks.retry, sohumtracker.voice-alert, streak.reminder-sweep,
//! lights-out.recap. Node's: email.weekly-digest, email.campaign, reading.subscriptions-fanout,
//! reading.subscriptions-email, research.watches, dunesday.daily-lineup, devplatform.recipes-poll,
//! devplatform.recipe-event.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/delivery.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-delivery.test.ts`.

mod held;
mod outbox;
mod puzzle;
mod recap;
mod streak;
mod voice;

use serde_json::Value;
use site_api::fail::Fail;
use site_api::webhooks;
use tokio::task::JoinSet;

use crate::{Ctx, Job, job, unknown};

pub const JOBS: &[Job] = &[
    job("outbox.drain", 5),
    job("notify.quiet-hours-flush", 10),
    job("webhooks.retry", 5),
    job("sohumtracker.voice-alert", 5),
    job("streak.reminder-sweep", 30),
    job("lights-out.recap", 10),
];

pub async fn run(ctx: &Ctx, name: &str, _data: &Value) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    match name {
        "outbox.drain" => outbox::drain(db, now).await,
        "notify.quiet-hours-flush" => held::flush_due(db, now).await,
        "webhooks.retry" => webhooks::deliver_due(db, 50, now).await,
        "sohumtracker.voice-alert" => voice::sweep(db, now).await,
        "streak.reminder-sweep" => streak::sweep(db, now).await,
        "lights-out.recap" => recap::run(db, now).await,
        other => Err(unknown(other)),
    }
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
