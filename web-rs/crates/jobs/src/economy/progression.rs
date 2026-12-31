//! `runProgression` (lib/social/engagement-effects.server.ts): what one like, comment, follow or bookmark earns. Each
//! leg is on its own: one that fails is logged by `site-api` and the next goes on, so the job itself succeeds.

use serde_json::Value;
use site_api::fail::Fail;
use site_api::{progress, webhooks};

use crate::Ctx;

fn text<'a>(of: &'a Value, key: &str) -> Option<&'a str> {
    of.get(key).and_then(Value::as_str).filter(|value| !value.is_empty())
}

pub async fn run(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let Some(actor) = text(data, "actorId") else { return Err(Fail::broke("a progression job without its actorId")) };
    let app = ctx.app().await?;
    if let Some(achievement) = text(data, "achievement") {
        progress::grant_achievement(app, actor, achievement).await;
    }
    let xp = data.get("xp").and_then(Value::as_i64).filter(|xp| *xp != 0);
    let once = data.get("xpOnce").and_then(|once| Some((text(once, "kind")?, text(once, "targetId")?)));
    // The allowance is used up by asking, as in Node, whether or not the amount then pays.
    if let Some(xp) = xp
        && progress::claim_social_xp(app, actor, once).await
    {
        progress::award_xp(app, actor, xp).await;
    }
    if let Some(quest) = text(data, "questKey") {
        progress::progress_quests(app, actor, quest, 1).await;
    }
    if let Some(webhook) = data.get("webhook")
        && let Some(event) = text(webhook, "event")
    {
        webhooks::emit(app, actor, event, webhook.get("data").unwrap_or(&Value::Null)).await;
    }
    Ok(())
}
