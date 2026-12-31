//! The Med Schools ingest (server/medschools-worker, features/medschools/scrape).
//!
//! In Rust (`JOBS`): medschools.rmh-publish.
//!
//! Node's: medschools.cycletrack, medschools.backfill, medschools.admit-live, medschools.interviews,
//! medschools.admit-history, medschools.admit-school-results, medschools.admit-forums,
//! medschools.admit-curriculum, medschools.sdn-live, medschools.sdn-backfill, medschools.sdn-interviews and
//! medschools.secondaries (other sites, HTML, model reading), and medschools.forecast (the statistics engine of
//! `features/medschools/engine/stats`, which Rust does not have).
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/medschools.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-medschools.test.ts`.

use serde_json::Value;
use site_api::fail::Fail;
use tokio::task::JoinSet;

use crate::{Ctx, Job, job, unknown};

mod publish;

pub const JOBS: &[Job] = &[job("medschools.rmh-publish", 30)];

pub async fn run(ctx: &Ctx, name: &str, data: &Value) -> Result<(), Fail> {
    match name {
        "medschools.rmh-publish" => publish::run(ctx, data["manual"] == Value::Bool(true)).await,
        other => Err(unknown(other)),
    }
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
