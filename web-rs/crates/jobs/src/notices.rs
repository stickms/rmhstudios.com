//! Reminders and fan-outs: who is told that something is about to happen or has.
//!
//! In `JOBS`: what `notices/` ports, each with the TypeScript it mirrors named above it (a change to either is a
//! change to both). The group's other queues stay Node's: event.reminder (repeating events), communities.recurring and
//! communities.read-along-parts (they publish posts), tournament-match-claims (settles matches and pays),
//! study.due-reminders (flashcard scheduling and time zones), rmhtype.challenge-expiry (the passages' titles are
//! TypeScript data).
//!
//! A queue moved here: a `job(..)` line in `JOBS`, an arm of one name in `run`, and the same name in
//! `server/jobs/rust-names/notices.ts`. Its comparison test: `scripts/web-rs/__tests__/rust-jobs-notices.test.ts`.

mod due;
mod fanout;
mod fanouts;
mod polls;

use serde_json::Value;
use site_api::fail::Fail;
use site_api::notify::{self, Notice, Preview, Type};
use tokio::task::JoinSet;

use crate::{Ctx, Job, job, unknown};

pub const JOBS: &[Job] = &[
    job("events.update-fanout", 2),
    job("communities.post-alerts", 2),
    job("rmhtube.party-fanout", 2),
    job("news.story-article-fanout", 2),
    job("games.update-fanout", 2),
    job("fanouts.reclaim", 5),
    job("rmhtube.party-reminders", 10),
    job("study-buddy.expire", 5),
    job("reminders.fire", 5),
    job("tournaments.checkin-open", 5),
    job("tournament-match-schedule", 5),
    job("jam.theme-resolve", 5),
    job("feed.poll-ended", 5),
];

pub async fn run(ctx: &Ctx, name: &str, data: &Value) -> Result<(), Fail> {
    match name {
        "events.update-fanout" => fanouts::event_update(ctx, data).await,
        "communities.post-alerts" => fanouts::post_alerts(ctx, data).await,
        "rmhtube.party-fanout" => fanouts::tube_party(ctx, data).await,
        "news.story-article-fanout" => fanouts::story_article(ctx, data).await,
        "games.update-fanout" => fanouts::game_update(ctx, data).await,
        "fanouts.reclaim" => fanout::reclaim(ctx).await,
        "rmhtube.party-reminders" => due::party_reminders(ctx).await,
        "study-buddy.expire" => due::study_buddy(ctx).await,
        "reminders.fire" => due::reminders(ctx).await,
        "tournaments.checkin-open" => due::check_in(ctx).await,
        "tournament-match-schedule" => due::match_schedule(ctx).await,
        "jam.theme-resolve" => polls::jam_themes(ctx).await,
        "feed.poll-ended" => polls::poll_ended(ctx).await,
        other => Err(unknown(other)),
    }
}

/// `createNotification` of a `SYSTEM` notice about `entity`, which is what most of these are.
fn system<'a>(user: &'a str, entity: (&'a str, &'a str), preview: Preview<'a>, link: &'a str) -> Notice<'a> {
    Notice { entity: Some(entity), preview, link: Some(link), ..Notice::new(user, Type::System) }
}

/// A notice never fails what it tells of: what went wrong is logged by `create`.
async fn tell(ctx: &Ctx, notice: &Notice<'_>) -> Result<(), Fail> {
    notify::create(ctx.app().await?, notice).await;
    Ok(())
}

/// What runs beside the queues for as long as the process does. `taken` are the names of `JOBS_RUST` that are this
/// group's; a task ends when `ctx.stopping` says so.
pub fn serve(_ctx: &Ctx, _taken: &[&str], _tasks: &mut JoinSet<()>) {}
