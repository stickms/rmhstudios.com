//! Reminders and fan-outs: who is told that something is about to happen or has.
//!
//! The group's queues, all Node's until they are in `JOBS`:
//! event.reminder, events.update-fanout, communities.post-alerts, rmhtube.party-fanout,
//! news.story-article-fanout, games.update-fanout, fanouts.reclaim, rmhtube.party-reminders,
//! communities.read-along-parts, communities.recurring, study.due-reminders, study-buddy.expire,
//! reminders.fire, tournaments.checkin-open, tournament-match-claims, tournament-match-schedule,
//! jam.theme-resolve, feed.poll-ended, rmhtype.challenge-expiry.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/notices.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-notices.test.ts`.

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
