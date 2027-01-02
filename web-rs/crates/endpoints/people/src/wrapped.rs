//! A member's year in numbers (`lib/wrapped/wrapped.server.ts`). The paragraph about it is written by a job; where there
//! is none, one is made of the numbers.

use http::Method;
use serde::Serialize;

use crate::cache::Keep;
use crate::db::Args;
use crate::endpoint::{Ctx, Endpoint, Query, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/wrapped", wrapped).limit(Limit::new("wrapped", 10.0, 60_000))]
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// What the marks count, in the order of the answer (`MARK_KINDS`).
const KINDS: [&str; 6] = ["checkIns", "posts", "likes", "comments", "followers", "achievements"];

async fn wrapped(ctx: Ctx, query: Query) -> Result<Json<Any>, Fail> {
    let (now_year, ..) = At::now().date();
    let asked = js::parse_int(query.first("year").unwrap_or_default());
    let year = asked
        .filter(|year| year.is_finite() && *year >= 2020.0 && *year <= now_year as f64)
        .map_or(now_year, |year| year as i64);
    let me = &ctx.me()?.id;
    // Kept for six hours in this process, as Node keeps its own.
    let load = async || {
        let written = js::stringify(&year_of(&ctx, me, year).await?)?;
        Any::parse(&written).ok_or_else(|| Fail::broke("JSON that cannot be read back"))
    };
    let kept = ctx.cache.get(&format!("wrapped-year:{me}:{year}"), Keep::ms(6 * 3_600_000).here(), load).await?;
    Ok(Json((*kept).clone()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Year {
    year: i64,
    posts: i64,
    likes_received: i64,
    comments_received: i64,
    new_followers: i64,
    achievements_unlocked: i64,
    coins_earned: i64,
    level: i64,
    longest_streak: i32,
    busiest_month: Option<&'static str>,
    top_post: Option<Top>,
    play: Option<Play>,
    blurb: String,
    blurb_source: &'static str,
    marks: Marks,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Top {
    id: String,
    content: String,
    like_count: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Play {
    seconds: i64,
    titles: usize,
    top: Vec<Played>,
    card_drops: i64,
    badges: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Played {
    game_id: String,
    title: String,
    seconds: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Marks {
    check_ins: Vec<(i32, i32)>,
    posts: Vec<(i32, i32)>,
    likes: Vec<(i32, i32)>,
    comments: Vec<(i32, i32)>,
    followers: Vec<(i32, i32)>,
    achievements: Vec<(i32, i32)>,
}

/// Midnight at the start of a year.
fn start_of(year: i64) -> Result<At, Fail> {
    At::parse(&format!("{year:04}-01-01")).ok_or_else(|| Fail::broke("no such year"))
}

async fn year_of(ctx: &Ctx, me: &str, year: i64) -> Result<Year, Fail> {
    let (start, end) = (start_of(year)?, start_of(year + 1)?);
    let args: Args<'_> = &[&me, &start, &end];
    let counts = r#"select
        (select count(*) from rmheet where "userId" = $1 and "deletedAt" is null and "createdAt" >= $2 and "createdAt" < $3),
        (select count(*) from rmheet_like l join rmheet p on p.id = l."rmheetId"
            where p."userId" = $1 and l."createdAt" >= $2 and l."createdAt" < $3),
        (select count(*) from rmheet_comment c join rmheet p on p.id = c."rmheetId"
            where p."userId" = $1 and c."createdAt" >= $2 and c."createdAt" < $3 and c."userId" <> $1),
        (select count(*) from follow where "followingId" = $1 and "createdAt" >= $2 and "createdAt" < $3),
        (select count(*) from user_achievement where "userId" = $1 and "unlockedAt" >= $2 and "unlockedAt" < $3),
        (select coalesce(sum(amount), 0)::bigint from coin_transaction
            where "recipientId" = $1 and amount > 0 and "createdAt" >= $2 and "createdAt" < $3),
        (select xp::bigint from user_profile where "userId" = $1),
        (select longest from streak where "userId" = $1 and kind = 'daily')"#;
    let months = r#"select extract(month from "createdAt")::int, count(*) from rmheet
        where "userId" = $1 and "deletedAt" is null and "createdAt" >= $2 and "createdAt" < $3 group by 1 order by 1"#;
    let top = r#"select id, content, "likeCount" from rmheet
        where "userId" = $1 and "deletedAt" is null and "createdAt" >= $2 and "createdAt" < $3
        order by "likeCount" desc, id limit 1"#;
    let marks = r#"select 0, floor((extract(epoch from "createdAt") - extract(epoch from $2)) / 86400)::int, count(*)::int
            from coin_transaction
            where "recipientId" = $1 and "createdAt" >= $2 and "createdAt" < $3 and "entityType" = 'streak' group by 2
        union all
        select 1, floor((extract(epoch from "createdAt") - extract(epoch from $2)) / 86400)::int, count(*)::int
            from rmheet where "userId" = $1 and "deletedAt" is null and "createdAt" >= $2 and "createdAt" < $3 group by 2
        union all
        select 2, floor((extract(epoch from l."createdAt") - extract(epoch from $2)) / 86400)::int, count(*)::int
            from rmheet_like l join rmheet p on p.id = l."rmheetId"
            where p."userId" = $1 and l."createdAt" >= $2 and l."createdAt" < $3 group by 2
        union all
        select 3, floor((extract(epoch from c."createdAt") - extract(epoch from $2)) / 86400)::int, count(*)::int
            from rmheet_comment c join rmheet p on p.id = c."rmheetId"
            where p."userId" = $1 and c."userId" <> $1 and c."createdAt" >= $2 and c."createdAt" < $3 group by 2
        union all
        select 4, floor((extract(epoch from "createdAt") - extract(epoch from $2)) / 86400)::int, count(*)::int
            from follow where "followingId" = $1 and "createdAt" >= $2 and "createdAt" < $3 group by 2
        union all
        select 5, floor((extract(epoch from "unlockedAt") - extract(epoch from $2)) / 86400)::int, count(*)::int
            from user_achievement where "userId" = $1 and "unlockedAt" >= $2 and "unlockedAt" < $3 group by 2
        order by 1, 2"#;
    let played = r#"select "gameId", sum(seconds)::bigint from game_playtime_day
        where "userId" = $1 and day >= $2 and day < $3 group by 1 order by 2 desc, "gameId" collate "en-x-icu""#;
    let extras = r#"select (select count(*) from card_drop where "userId" = $1 and "createdAt" >= $2 and "createdAt" < $3),
        (select count(*) from game_badge where "userId" = $1 and "craftedAt" >= $2 and "craftedAt" < $3)"#;
    let (counts, months, top, marked, played, extras) = tokio::try_join!(
        ctx.db.one("wrapped.counts", counts, args),
        ctx.db.all("wrapped.months", months, args),
        ctx.db.one("wrapped.topPost", top, args),
        ctx.db.all("wrapped.marks", marks, args),
        ctx.db.all("wrapped.played", played, args),
        ctx.db.one("wrapped.extras", extras, args),
    )?;
    let counts = counts.ok_or_else(|| Fail::broke("no counts"))?;
    let extras = extras.ok_or_else(|| Fail::broke("no counts"))?;
    let (posts, likes, comments, followers, achievements): (i64, i64, i64, i64, i64) =
        (counts.try_get(0)?, counts.try_get(1)?, counts.try_get(2)?, counts.try_get(3)?, counts.try_get(4)?);
    let xp = counts.try_get::<_, Option<i64>>(6)?.unwrap_or(0);

    // The month with most posts, the earliest of equals.
    let (mut busiest, mut most) = (None, 0i64);
    for row in &months {
        let (month, count): (i32, i64) = (row.try_get(0)?, row.try_get(1)?);
        if count > most {
            (busiest, most) = (usize::try_from(month - 1).ok().and_then(|at| MONTHS.get(at).copied()), count);
        }
    }

    let top_post = match top {
        Some(row) => Some(Top { id: row.try_get(0)?, content: row.try_get(1)?, like_count: row.try_get(2)? }),
        None => None,
    };
    let mut marks = Marks::default();
    for row in &marked {
        let (kind, mark): (i32, (i32, i32)) = (row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?));
        let list = match KINDS.get(kind as usize) {
            Some(&"checkIns") => &mut marks.check_ins,
            Some(&"posts") => &mut marks.posts,
            Some(&"likes") => &mut marks.likes,
            Some(&"comments") => &mut marks.comments,
            Some(&"followers") => &mut marks.followers,
            _ => &mut marks.achievements,
        };
        list.push(mark);
    }

    // Only the site's own titles count.
    let mut all = Vec::new();
    for row in &played {
        let (game_id, seconds): (String, i64) = (row.try_get(0)?, row.try_get(1)?);
        if let Some(known) = ctx.build.titles.get(&game_id).filter(|_| seconds > 0) {
            all.push(Played { title: known.title.clone(), game_id, seconds });
        }
    }
    let seconds: i64 = all.iter().map(|played| played.seconds).sum();
    let (card_drops, badges): (i64, i64) = (extras.try_get(0)?, extras.try_get(1)?);
    let titles = all.len();
    all.truncate(3);
    let play = (seconds != 0 || card_drops != 0 || badges != 0).then_some(Play {
        seconds,
        titles,
        top: all,
        card_drops,
        badges,
    });

    let (blurb, blurb_source) = match narrative(ctx, me, year).await {
        Some(written) => (written, "ai"),
        None => (templated(year, posts, likes, followers, achievements), "template"),
    };
    Ok(Year {
        year,
        posts,
        likes_received: likes,
        comments_received: comments,
        new_followers: followers,
        achievements_unlocked: achievements,
        coins_earned: counts.try_get(5)?,
        level: if xp <= 0 { 0 } else { (xp as f64 / 100.0).sqrt().floor() as i64 },
        longest_streak: counts.try_get::<_, Option<i32>>(7)?.unwrap_or(0),
        busiest_month: busiest,
        top_post,
        play,
        blurb,
        blurb_source,
        marks,
    })
}

/// What the job wrote of the year, if it has.
async fn narrative(ctx: &Ctx, me: &str, year: i64) -> Option<String> {
    let kept = ctx.redis.as_ref()?.get(&format!("wrapped:narrative:{year}:{me}")).await?;
    Any::parse(&kept)?.as_str().filter(|text| !text.is_empty()).map(str::to_owned)
}

/// `templatedBlurb`.
fn templated(year: i64, posts: i64, likes: i64, followers: i64, achievements: i64) -> String {
    if posts == 0 && likes == 0 && followers == 0 {
        return format!("{year} was a quiet one — here's to a louder year ahead on RMH Studios!");
    }
    let many = |count: i64, one: &str, rest: &str| {
        (count != 0).then(|| format!("{count} {one}{}{rest}", if count == 1 { "" } else { "s" }))
    };
    let bits = [
        many(posts, "post", ""),
        many(likes, "like", " earned"),
        many(followers, "new follower", ""),
        many(achievements, "achievement", ""),
    ];
    let bits = bits.into_iter().flatten().collect::<Vec<_>>().join(", ");
    format!("What a year! In {year} you racked up {bits}. Thanks for being part of RMH Studios. 🎉")
}
