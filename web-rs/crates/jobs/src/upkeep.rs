//! Accounts, stored files and the health of the site. Also the two timers of the `jobs` worker that are no
//! queue (`startOncallChecks`, `startMetricsRollup` in server/jobs/index.ts): for `serve`.
//!
//! In `JOBS`: platform.maintenance, communities.modlog-prune, media.sweep, media.clip-sweep, research.pdf-prune,
//! ops.cohort-retention, ops.deepseek-balance, account.after-erasure, ops.db-census.
//!
//! Node's still: account.finalize-deletions (the erasure transaction: the statements of some forty feature modules,
//! the group, event and billing hand-overs), search.embedding-sweep (the indexer, and `site_api::llm` has no
//! embeddings), research.r-index (the OpenAlex client and its credit gate), slice-it.analyse and
//! slice-it.regen-stale (the beatmap generator, some 4,000 lines of audio analysis), vibe-worker.thumbnails (a
//! headless browser), and the two timers.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/upkeep.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-upkeep.test.ts`.

mod census;
mod erasure;
mod maintenance;
mod ops;
mod sweeps;

use serde_json::Value;
use site_api::fail::Fail;
use tokio::task::JoinSet;

use crate::{Ctx, Job, job, unknown};

pub const JOBS: &[Job] = &[
    job("platform.maintenance", 30),
    job("communities.modlog-prune", 30),
    job("media.sweep", 30),
    job("media.clip-sweep", 30),
    job("research.pdf-prune", 30),
    job("ops.cohort-retention", 30),
    job("ops.deepseek-balance", 30),
    job("account.after-erasure", 2).workers(2),
    job("ops.db-census", 30),
];

pub async fn run(ctx: &Ctx, name: &str, data: &Value) -> Result<(), Fail> {
    match name {
        "platform.maintenance" => maintenance::run(ctx).await,
        "communities.modlog-prune" => ops::modlog(ctx).await,
        "media.sweep" => sweeps::media(ctx).await,
        "media.clip-sweep" => sweeps::clips(ctx).await,
        "research.pdf-prune" => sweeps::pdfs(ctx).await,
        "ops.cohort-retention" => ops::cohorts(ctx).await,
        "ops.deepseek-balance" => ops::deepseek(ctx).await,
        "account.after-erasure" => erasure::after(ctx, data).await,
        "ops.db-census" => census::run(ctx).await,
        other => Err(unknown(other)),
    }
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
