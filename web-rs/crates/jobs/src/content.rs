//! Posts, messages, feeds, moderation runs and the texts a model writes.
//!
//! The group's queues, all Node's until they are in `JOBS`:
//! messages.send-scheduled, posts.publish-scheduled, posts.expire, posts.auto-delete, links.dead-link-rescue,
//! blog.publish-due, news.ingest, news.feed-pick, discovery.post-created, discovery.daily, discovery.today,
//! deadlock.sync, daily-puzzles.prewarm, doctrine.daily-puzzles, doctrine.sahur-activation,
//! doctrine.reputation-decay, bulk.run, bulk.reclaim, moderation.sweep, moderation.sweep-reclaim,
//! profile-links.reverify, communities.contributors.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/content.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-content.test.ts`.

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
