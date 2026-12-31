//! Mail, web push, outgoing webhooks and posts to other sites.
//!
//! The group's queues, all Node's until they are in `JOBS`:
//! outbox.drain, notify.quiet-hours-flush, email.weekly-digest, email.campaign, reading.subscriptions-fanout,
//! reading.subscriptions-email, research.watches, streak.reminder-sweep, sohumtracker.voice-alert,
//! webhooks.retry, lights-out.recap, dunesday.daily-lineup, devplatform.recipes-poll, devplatform.recipe-event.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/delivery.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-delivery.test.ts`.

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
