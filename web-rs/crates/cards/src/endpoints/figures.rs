//! `/api/og/elections` and `/api/og/rmexchange-trade/$id`: cards drawn from figures.

use std::sync::Arc;

use http::Method;
use site_api::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use site_api::fail::Fail;
use site_api::limit::READ;
use site_api::reply::Reply;

use crate::{Env, OG_LIMIT, elections, not_found, png, redirect, trade, undrawn};

/// The query, each part no longer than Node takes.
struct Query(elections::Asked);

impl Input for Query {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let text = |name: &str, most: usize| match given.query.last(name) {
            Some(value) if site_api::js::len(value) > most => Err(Invalid::Query),
            value => Ok(value.map(str::to_owned)),
        };
        text("v", 12)?;
        Ok(Query(elections::Asked {
            cycle: text("cycle", 10)?,
            p: text("p", 400)?,
            race: text("race", 80)?,
            section: text("section", 20)?,
        }))
    }
}

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let (boards, trades) = (env.clone(), env.clone());
    vec![
        endpoint(Method::GET, "/api/og/elections", move |_: Ctx, Query(asked)| election(boards.clone(), asked))
            .for_whom(Who::Unasked)
            .limit(READ),
        endpoint(Method::GET, "/api/og/rmexchange-trade/$id", move |ctx, ()| traded(trades.clone(), ctx))
            .for_whom(Who::Unasked)
            .limit(OG_LIMIT),
    ]
}

async fn election(env: Arc<Env>, asked: elections::Asked) -> Result<Reply, Fail> {
    Ok(match elections::card(&env, &asked).await {
        // Short: the board moves on election night.
        Ok(body) => png(body, "public, max-age=60, s-maxage=120, stale-while-revalidate=600"),
        Err(why) => {
            eprintln!("[cards] elections: {why:?}");
            redirect("/images/og/default.png", "public, max-age=60")
        }
    })
}

async fn traded(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let Some(card) = trade::read(&ctx, ctx.param("id")).await? else { return Ok(not_found()) };
    let body = trade::card(&env, card).await.map_err(undrawn)?;
    Ok(png(body, "public, max-age=600, s-maxage=600"))
}
