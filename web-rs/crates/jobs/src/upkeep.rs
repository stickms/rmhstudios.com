//! Accounts, stored files and the health of the site. Also the two timers of the `jobs` worker that are no
//! queue (`startOncallChecks`, `startMetricsRollup` in server/jobs/index.ts): for `serve`.
//!
//! The group's queues, all Node's until they are in `JOBS`:
//! platform.maintenance, account.finalize-deletions, account.after-erasure, search.embedding-sweep,
//! ops.cohort-retention, ops.deepseek-balance, ops.db-census, communities.modlog-prune, media.sweep,
//! media.clip-sweep, research.pdf-prune, research.r-index, slice-it.analyse, slice-it.regen-stale,
//! vibe-worker.thumbnails.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/upkeep.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-upkeep.test.ts`.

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
