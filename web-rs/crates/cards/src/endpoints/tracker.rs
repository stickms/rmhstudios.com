//! `/api/og/med-school/$slug`, `/api/og/deadlock-player/$accountId` and `/api/og/deadlock-match/$matchId`: cards drawn
//! from what the pages' own public endpoints say. Where those do not say, the request is left to Node, which knows
//! whether there is no such school or player (404) or only no answer just now.

use std::sync::Arc;

use bytes::Bytes;
use http::Method;
use site_api::endpoint::{Ctx, Endpoint, Who, endpoint};
use site_api::fail::Fail;
use site_api::reply::Reply;

use crate::{Env, OG_LIMIT, Undrawn, deadlock, med, not_found, png, redirect, undrawn};

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let at = |path, run: fn(Arc<Env>, Ctx) -> crate::Boxed<'static, Result<Reply, Fail>>| {
        let env = env.clone();
        endpoint(Method::GET, path, move |ctx, ()| run(env.clone(), ctx)).for_whom(Who::Unasked).limit(OG_LIMIT)
    };
    vec![
        at("/api/og/med-school/$slug", |env, ctx| Box::pin(school(env, ctx))),
        at("/api/og/deadlock-player/$accountId", |env, ctx| Box::pin(player(env, ctx))),
        at("/api/og/deadlock-match/$matchId", |env, ctx| Box::pin(game(env, ctx))),
    ]
}

async fn school(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let slug = ctx.param("slug").to_owned();
    match med::school(&env, &slug).await {
        None => Err(Fail::Node),
        Some(Ok(body)) => Ok(png(body, "public, max-age=1800, s-maxage=21600, stale-while-revalidate=86400")),
        Some(Err(why)) => Err(undrawn(why)),
    }
}

/// A card that could not be drawn answers with the stack's, for a short while.
fn tracked(env: &Env, drawn: Option<Result<Bytes, Undrawn>>, cache: &str) -> Result<Reply, Fail> {
    match drawn {
        None => Err(Fail::Node),
        Some(Ok(body)) => Ok(png(body, cache)),
        Some(Err(why)) => {
            eprintln!("[cards] deadlock: {why:?}");
            Ok(redirect(&env.data.image_for("deadlock"), "public, max-age=300"))
        }
    }
}

fn digits(text: &str, most: usize) -> bool {
    !text.is_empty() && text.len() <= most && text.bytes().all(|b| b.is_ascii_digit())
}

async fn player(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let raw = ctx.param("accountId");
    let account = digits(raw, 10).then(|| raw.parse::<u32>().ok()).flatten().filter(|id| *id > 0);
    let Some(account) = account else { return Ok(not_found()) };
    let drawn = deadlock::player(&env, account).await;
    tracked(&env, drawn, "public, max-age=900, s-maxage=1800, stale-while-revalidate=86400")
}

async fn game(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let raw = ctx.param("matchId");
    let id = digits(raw, 12).then(|| raw.parse::<u64>().ok()).flatten();
    let Some(id) = id else { return Ok(not_found()) };
    let drawn = deadlock::board(&env, id).await;
    tracked(&env, drawn, "public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800")
}
