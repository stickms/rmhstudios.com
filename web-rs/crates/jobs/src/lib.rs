//! The jobs that may run in Rust instead of the Node workers (docs/rust-jobs.md).
//!
//! A job is moved by its queue's name, in `JOBS_RUST`. Node reads the same variable and does not attach a worker to a
//! name that is there and in its copy of the lists (`server/jobs/rust-jobs.ts`); a test keeps the two equal. Who makes
//! the schedules and supervises is Node, or with `scheduler` in `JOBS_RUST` this process (`sched`).
//!
//! One module for each group of queues, with its own list and its own `run`.

pub mod base;
pub mod boss;
pub mod ctx;
pub mod sched;
pub mod tasks;

pub mod bots;
pub mod content;
pub mod delivery;
pub mod economy;
pub mod ladder;
pub mod medschools;
pub mod notices;
pub mod upkeep;

pub use ctx::Ctx;

use serde_json::Value;
use site_api::fail::Fail;
use tokio::task::JoinSet;

/// A queue, how long to wait before asking it again (what `server/jobs/queue-policy.ts` gives its cron; 2 s for one
/// with no schedule), and how many of its jobs run at once (`localConcurrency`).
#[derive(Clone, Copy)]
pub struct Job {
    pub name: &'static str,
    pub poll_seconds: u64,
    pub workers: usize,
}

pub const fn job(name: &'static str, poll_seconds: u64) -> Job {
    Job { name, poll_seconds, workers: 1 }
}

impl Job {
    pub const fn workers(self, workers: usize) -> Job {
        Job { workers, ..self }
    }
}

/// Every group's list, in the order of `run`'s and `serve`'s.
const GROUPS: [&[Job]; 9] = [
    base::JOBS,
    notices::JOBS,
    economy::JOBS,
    delivery::JOBS,
    content::JOBS,
    upkeep::JOBS,
    ladder::JOBS,
    medschools::JOBS,
    bots::JOBS,
];

/// Every job this process can run.
pub fn jobs() -> impl Iterator<Item = &'static Job> {
    GROUPS.into_iter().flatten()
}

/// The name in `JOBS_RUST` that is no queue: the scheduler (`sched`).
pub const SCHEDULER: &str = "scheduler";

/// The names in `JOBS_RUST`: between commas, with no spaces around them.
pub fn names_in(value: &str) -> Vec<&str> {
    value.split(',').map(site_api::js::trim).filter(|name| !name.is_empty()).collect()
}

pub fn unknown(name: &str) -> Fail {
    Fail::broke(format_args!("no job is called {name}"))
}

/// Runs a job once, with the data it was sent with.
pub async fn run(ctx: &Ctx, name: &str, data: &Value) -> Result<(), Fail> {
    let has = |group: &[Job]| group.iter().any(|job| job.name == name);
    match () {
        () if has(base::JOBS) => base::run(ctx, name, data).await,
        () if has(notices::JOBS) => notices::run(ctx, name, data).await,
        () if has(economy::JOBS) => economy::run(ctx, name, data).await,
        () if has(delivery::JOBS) => delivery::run(ctx, name, data).await,
        () if has(content::JOBS) => content::run(ctx, name, data).await,
        () if has(upkeep::JOBS) => upkeep::run(ctx, name, data).await,
        () if has(ladder::JOBS) => ladder::run(ctx, name, data).await,
        () if has(medschools::JOBS) => medschools::run(ctx, name, data).await,
        () if has(bots::JOBS) => bots::run(ctx, name, data).await,
        () => Err(unknown(name)),
    }
}

/// Starts what each group runs beside its queues. `taken` are the names this process takes.
pub fn serve(ctx: &Ctx, taken: &[&str], tasks: &mut JoinSet<()>) {
    let of = |group: &[Job]| -> Vec<&str> {
        taken.iter().copied().filter(|name| group.iter().any(|job| job.name == *name)).collect()
    };
    notices::serve(ctx, &of(notices::JOBS), tasks);
    economy::serve(ctx, &of(economy::JOBS), tasks);
    delivery::serve(ctx, &of(delivery::JOBS), tasks);
    content::serve(ctx, &of(content::JOBS), tasks);
    upkeep::serve(ctx, &of(upkeep::JOBS), tasks);
    ladder::serve(ctx, &of(ladder::JOBS), tasks);
    medschools::serve(ctx, &of(medschools::JOBS), tasks);
    bots::serve(ctx, &of(bots::JOBS), tasks);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_as_node_reads_them() {
        assert_eq!(names_in(" a.b, ,c ,"), ["a.b", "c"]);
        assert!(names_in("").is_empty());
    }

    #[test]
    fn a_queue_belongs_to_one_group() {
        let mut names: Vec<&str> = jobs().map(|job| job.name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
