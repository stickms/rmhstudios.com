//! Posts, messages, feeds, moderation runs and the texts a model writes.
//!
//! Here: posts.expire, posts.auto-delete, links.dead-link-rescue, blog.publish-due, discovery.post-created,
//! discovery.daily, discovery.today, doctrine.sahur-activation, doctrine.reputation-decay, communities.contributors,
//! profile-links.reverify, bulk.run, bulk.reclaim, moderation.sweep-reclaim, moderation.sweep,
//! news.feed-pick.
//!
//! Node's: messages.send-scheduled and posts.publish-scheduled (no send or publish pipeline in Rust),
//! daily-puzzles.prewarm and doctrine.daily-puzzles (their puzzle banks are TypeScript), news.ingest,
//! deadlock.sync.
//!
//! The group's queues:
//! messages.send-scheduled, posts.publish-scheduled, posts.expire, posts.auto-delete, links.dead-link-rescue,
//! blog.publish-due, news.ingest, news.feed-pick, discovery.post-created, discovery.daily, discovery.today,
//! deadlock.sync, daily-puzzles.prewarm, doctrine.daily-puzzles, doctrine.sahur-activation,
//! doctrine.reputation-decay, bulk.run, bulk.reclaim, moderation.sweep, moderation.sweep-reclaim,
//! profile-links.reverify, communities.contributors.
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/content.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-content.test.ts`.

mod alerts;
mod blog;
mod bulk;
mod communities;
mod discovery;
mod doctrine;
mod feed_pick;
mod links;
mod posts;
mod reclaim;
mod rescue;
mod sweeps;

use serde_json::Value;
use site_api::fail::Fail;
use tokio::task::JoinSet;

use crate::{Ctx, Job, job, unknown};

pub const JOBS: &[Job] = &[
    job("posts.expire", 10),
    job("posts.auto-delete", 30),
    job("links.dead-link-rescue", 30),
    job("blog.publish-due", 5),
    job("discovery.post-created", 2),
    job("discovery.daily", 30),
    job("discovery.today", 30),
    job("doctrine.sahur-activation", 5),
    job("doctrine.reputation-decay", 30),
    job("communities.contributors", 30),
    job("profile-links.reverify", 30),
    job("bulk.run", 2).workers(4),
    job("bulk.reclaim", 5),
    job("moderation.sweep-reclaim", 5),
    job("moderation.sweep", 2).workers(2),
    job("news.feed-pick", 30),
];

pub async fn run(ctx: &Ctx, name: &str, data: &Value) -> Result<(), Fail> {
    match name {
        "posts.expire" => posts::expire(ctx).await,
        "posts.auto-delete" => posts::auto_delete(ctx).await,
        "links.dead-link-rescue" => rescue::run(ctx).await,
        "blog.publish-due" => blog::publish(ctx).await,
        "discovery.post-created" => alerts::post_created(ctx, data).await,
        "discovery.daily" => discovery::daily(ctx).await,
        "discovery.today" => discovery::today(ctx).await,
        "doctrine.sahur-activation" => doctrine::sahur(ctx).await,
        "doctrine.reputation-decay" => doctrine::decay(ctx).await,
        "communities.contributors" => communities::contributors(ctx).await,
        "profile-links.reverify" => links::reverify(ctx).await,
        "bulk.run" => bulk::run(ctx, data).await,
        "bulk.reclaim" => reclaim::bulk(ctx).await,
        "moderation.sweep-reclaim" => reclaim::sweeps(ctx).await,
        "moderation.sweep" => sweeps::run(ctx, data).await,
        "news.feed-pick" => feed_pick::run(ctx).await,
        other => Err(unknown(other)),
    }
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
