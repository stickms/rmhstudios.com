//! The jobs that may run in Rust instead of the `jobs` worker (docs/rust-jobs.md).
//!
//! A job is moved by its queue's name, in `JOBS_RUST`. Node reads the same variable and does not attach a worker to a
//! name that is there and in its copy of `NAMES` (`server/jobs/rust-jobs.ts`); a test keeps the two lists equal. Node
//! goes on creating the queues and firing the schedules, and supervising: a job whose worker died expires there.

pub mod boss;
pub mod tasks;

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;

/// A queue, and how long to wait before asking it again: what `server/jobs/queue-policy.ts` gives its cron.
#[derive(Clone, Copy)]
pub struct Job {
    pub name: &'static str,
    pub poll_seconds: u64,
}

const fn job(name: &'static str, poll_seconds: u64) -> Job {
    Job { name, poll_seconds }
}

/// Every job this process can run.
pub const JOBS: [Job; 12] = [
    job("achievements.rarity", 30),
    job("security-log.prune", 30),
    job("moderation.mutes.expire", 30),
    job("account.handle-changes.erase", 30),
    job("sync.tombstones.prune", 30),
    job("messages.edit-prune", 30),
    job("rmhtube.chat-prune", 30),
    job("slice-it.revision-prune", 30),
    job("dream-rift.coop-prune", 30),
    job("profile.visit-sweep", 30),
    job("chat.expire-messages", 10),
    job("ops.data-cleanup", 30),
];

/// The names in `JOBS_RUST`: between commas, with no spaces around them.
pub fn names_in(value: &str) -> Vec<&str> {
    value.split(',').map(site_api::js::trim).filter(|name| !name.is_empty()).collect()
}

/// Runs a job once, as of `now`.
pub async fn run(db: &Db, name: &str, now: At) -> Result<(), Fail> {
    match name {
        "achievements.rarity" => tasks::rarity(db).await,
        "security-log.prune" => tasks::security_log(db, now).await,
        "moderation.mutes.expire" => tasks::mutes(db, now).await,
        "account.handle-changes.erase" => tasks::handle_changes(db, now).await,
        "sync.tombstones.prune" => tasks::tombstones(db, now).await,
        "messages.edit-prune" => tasks::message_edits(db, now).await,
        "rmhtube.chat-prune" => tasks::tube_chat(db, now).await,
        "slice-it.revision-prune" => tasks::revisions(db, now).await,
        "dream-rift.coop-prune" => tasks::coop_runs(db, now).await,
        "profile.visit-sweep" => tasks::profile_visits(db, now).await,
        "chat.expire-messages" => tasks::expired_messages(db, now).await,
        "ops.data-cleanup" => tasks::cleanup(db, now, &tasks::Cleanup::from_env()).await,
        other => Err(Fail::broke(format_args!("no job is called {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_as_node_reads_them() {
        assert_eq!(names_in(" a.b, ,c ,"), ["a.b", "c"]);
        assert!(names_in("").is_empty());
    }
}
