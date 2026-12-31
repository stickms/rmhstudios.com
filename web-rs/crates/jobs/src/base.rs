//! The first twelve: statements on Postgres and nothing else, in `tasks.rs`. Test: `rust-jobs.test.ts`.

use serde_json::Value;
use site_api::fail::Fail;

use crate::{Ctx, Job, job, tasks, unknown};

pub const JOBS: &[Job] = &[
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

pub async fn run(ctx: &Ctx, name: &str, _data: &Value) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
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
        other => Err(unknown(other)),
    }
}
