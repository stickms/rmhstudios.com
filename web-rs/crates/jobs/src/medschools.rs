//! The Med Schools ingest (server/medschools-worker, features/medschools/scrape).
//!
//! The group's queues, all Node's until they are in `JOBS`:
//! medschools.cycletrack, medschools.backfill, medschools.admit-live, medschools.interviews,
//! medschools.admit-history, medschools.admit-school-results, medschools.admit-forums,
//! medschools.admit-curriculum, medschools.sdn-live, medschools.sdn-backfill, medschools.sdn-interviews,
//! medschools.secondaries, medschools.rmh-publish, medschools.forecast.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/medschools.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-medschools.test.ts`.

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
