//! `/api/og/page/$path`, any page that has no card of its own, and `/api/og/section/$file`, the sections.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http::Method;
use site_api::endpoint::{Ctx, Endpoint, Who, endpoint};
use site_api::fail::Fail;
use site_api::reply::Reply;

use crate::data::StaticCard;
use crate::page_card::{self, PageCard};
use crate::{
    Env, HOUR_DAY_WEEK, OG_LIMIT, Undrawn, ai, deadlock, deeplink, facts, med, media, not_found, png, redirect,
    research, words,
};

const HALF_HOUR: Duration = Duration::from_secs(30 * 60);
const FIVE_MINUTES: &str = "public, max-age=300";

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let at = |path, run: fn(Arc<Env>, Ctx) -> crate::Boxed<'static, Result<Reply, Fail>>| {
        let env = env.clone();
        endpoint(Method::GET, path, move |ctx, ()| run(env.clone(), ctx)).for_whom(Who::Unasked).limit(OG_LIMIT)
    };
    vec![
        at("/api/og/page/$path", |env, ctx| Box::pin(page(env, ctx))),
        at("/api/og/section/$file", |env, ctx| Box::pin(section(env, ctx))),
    ]
}

/// A path of a page from the one segment of the address, `~` for `/`.
fn page_path(segment: &str) -> Option<String> {
    let path = format!("/{}", segment.replace('~', "/"));
    let mut chars = path[1..].chars();
    let first = chars.next()?;
    let plain = (first.is_ascii_alphanumeric() || first == '_' || first == '@')
        && path[1..].bytes().all(|b| b.is_ascii_alphanumeric() || b"_./@-".contains(&b))
        && !path.contains("..")
        && !path.starts_with("/api")
        && !path.starts_with("/_")
        && path.len() <= 300;
    plain.then_some(path)
}

fn section_card(env: &Env, path: &str, cache: &str) -> Reply {
    let file = env.data.file_for(path).unwrap_or("default");
    redirect(&env.data.image_for(file), cache)
}

async fn page(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let Some(path) = page_path(ctx.param("path")) else { return Ok(not_found()) };
    let found = match env.host.page(&path).await {
        Some(html) => facts::facts(&env.data, &path, &html),
        None => None,
    };
    let Some(found) = found else { return Ok(section_card(&env, &path, FIVE_MINUTES)) };
    let eyebrow = env.data.static_card_for(&path).map(|card| card.eyebrow.clone());
    let words = words::card_words(&found.title, &found.description, &path, eyebrow.as_deref());
    Ok(match draw_page(&env, &path, words, &found.pictures).await {
        Ok(body) => png(body, HOUR_DAY_WEEK),
        // A full queue is a moment, not a fault, so nothing keeps that answer.
        Err(Undrawn::Busy) => section_card(&env, &path, "no-store"),
        Err(Undrawn::Failed(why)) => {
            eprintln!("[cards] {path}: {why}");
            section_card(&env, &path, FIVE_MINUTES)
        }
    })
}

/// An app with its own card design keeps it here too.
async fn draw_page(env: &Arc<Env>, path: &str, words: words::Words, pictures: &[String]) -> Result<Bytes, Undrawn> {
    let words::Words { eyebrow, title, subtitle } = words;
    match path.split('/').nth(1).unwrap_or("") {
        "deeplink" => deeplink::card(env, &eyebrow, &title, &subtitle).await,
        "deadlock" => deadlock::page_card(env, &title, &subtitle).await,
        "med" => med::section(env, "index", &title, &subtitle).await,
        "rmh-research" => {
            let kind = if path.strip_prefix("/rmh-research/reports/").is_some_and(|rest| !rest.is_empty()) {
                "Report"
            } else {
                "Papers and researchers"
            };
            research::card(env, &format!("page:{path}:{title}|{subtitle}"), kind, &title, &[subtitle], path).await
        }
        _ => {
            let art = media::first_large(env, pictures).await;
            let subtitle = match art {
                Some(_) => words::card_line(&subtitle, words::LINE_MAX_BESIDE_ART),
                None => subtitle,
            };
            let card = PageCard {
                key: format!("page:{path}:{eyebrow}|{title}|{subtitle}"),
                eyebrow,
                title,
                subtitle,
                art,
                path: Some(path.to_owned()),
                ..PageCard::default()
            };
            page_card::png(env, card, HALF_HOUR).await
        }
    }
}

/// `mulberry32`.
fn mulberry(mut state: u32) -> impl FnMut() -> f64 {
    move || {
        state = state.wrapping_add(0x6d2b_79f5);
        let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Four apps with art, in a new order every ten minutes, the same for all who ask inside them.
fn pick_gallery(env: &Env) -> Vec<String> {
    let mut pool: Vec<String> = env
        .data
        .apps
        .iter()
        .filter(|app| !app.hidden && !app.unlisted)
        .filter_map(|app| app.image_path.clone())
        .collect();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |at| at.as_millis());
    let mut random = mulberry((now / 600_000) as u32);
    for i in (1..pool.len()).rev() {
        let j = (random() * (i + 1) as f64).floor() as usize;
        pool.swap(i, j);
    }
    pool.truncate(4);
    pool
}

async fn section(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let file = ctx.param("file").to_owned();
    let Some(card) = env.data.static_card(&file).filter(|card| card.file != "default").cloned() else {
        return Ok(not_found());
    };
    Ok(match draw_section(&env, &ctx, &card).await {
        Ok((body, cache)) => png(body, cache),
        Err(why) => {
            let cache = match why {
                Undrawn::Busy => "no-store",
                Undrawn::Failed(why) => {
                    eprintln!("[cards] section {file}: {why}");
                    FIVE_MINUTES
                }
            };
            redirect("/images/og/default.png", cache)
        }
    })
}

async fn draw_section(env: &Arc<Env>, ctx: &Ctx, card: &StaticCard) -> Result<(Bytes, &'static str), Undrawn> {
    let StaticCard { file, eyebrow, title, subtitle, path, art, .. } = card;
    // RMH Med Schools, Deeplink, Deadlock and Adaptive Intelligence keep their own looks on their cards.
    if file == "med" || file == "med-live" {
        let kind = if file == "med" { "index" } else { "live" };
        return Ok((med::section(env, kind, title, subtitle).await?, HOUR_DAY_WEEK));
    }
    if file == "deeplink" {
        return Ok((deeplink::card(env, eyebrow, title, subtitle).await?, HOUR_DAY_WEEK));
    }
    if file == "deadlock" {
        let body = deadlock::stack(env, ctx, title, subtitle).await?;
        return Ok((body, "public, max-age=900, s-maxage=900, stale-while-revalidate=3600"));
    }
    if path == "/adaptive-intelligence" || path.starts_with("/adaptive-intelligence/") {
        let body = ai::card(env, file, eyebrow, title, subtitle, path, art.as_deref()).await?;
        return Ok((body, HOUR_DAY_WEEK));
    }
    let stats = stats_for(env, ctx, card).await;
    let gallery = if card.gallery.is_some() { pick_gallery(env) } else { Vec::new() };
    let cache = if gallery.is_empty() { HOUR_DAY_WEEK } else { "public, max-age=600, s-maxage=600" };
    let figures: Vec<String> = stats.iter().map(|s| format!("{}{}", s.value, s.label)).collect();
    let card = PageCard {
        key: format!("section:{file}:{}", figures.join(",")),
        eyebrow: eyebrow.clone(),
        title: title.clone(),
        subtitle: subtitle.clone(),
        stats,
        art: art.clone(),
        gallery,
        path: Some(path.clone()),
        ..PageCard::default()
    };
    Ok((page_card::png(env, card, HALF_HOUR).await?, cache))
}

/// The figures on a section card (`lib/og/live-stats.server.ts`): the catalog's, the communities counted, else its own.
async fn stats_for(env: &Env, ctx: &Ctx, card: &StaticCard) -> Vec<crate::chrome::Stat> {
    if let Some(stats) = env.data.stats.get(&card.file) {
        return stats.clone();
    }
    if card.file == "communities" {
        let sql = "select count(*) from community where \"isPrivate\" = false";
        match ctx.db.one("og.communities", sql, &[]).await {
            Ok(Some(row)) => {
                let n: i64 = row.get(0);
                if n > 0 {
                    let label = if n == 1 { "community" } else { "communities" };
                    return vec![crate::chrome::Stat { value: n.to_string(), label: label.into(), lead: true }];
                }
            }
            Ok(None) => {}
            Err(why) => eprintln!("[cards] the communities were not counted: {why:?}"),
        }
    }
    card.stats.clone().unwrap_or_default()
}
