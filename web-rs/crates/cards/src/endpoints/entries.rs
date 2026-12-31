//! The page cards of one thing each (`lib/og/api/`): an album, an app, a devlog post, a build, a game, a job, a shared
//! moment, a shared RMH Music result, a replay, a news story and a wiki page. Who may see each is as Node has it.

use std::sync::Arc;
use std::time::Duration;

use http::{HeaderName, Method, header};
use sha1::{Digest, Sha1};
use site_api::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use site_api::fail::Fail;
use site_api::js::{self, At, Json};
use site_api::limit::{Limit, READ};
use site_api::reply::Reply;

use crate::page_card::{self, Byline, PageCard};
use crate::{Boxed, Env, HOUR_DAY_WEEK, OG_LIMIT, chrome::Stat, not_found, png, redirect, undrawn};

const HALF_HOUR: Duration = Duration::from_secs(30 * 60);
const NOINDEX: HeaderName = HeaderName::from_static("x-robots-tag");

type Run = fn(Arc<Env>, Ctx) -> Boxed<'static, Result<Reply, Fail>>;

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let at = |path, limit: Limit, run: Run| {
        let env = env.clone();
        endpoint(Method::GET, path, move |ctx, ()| run(env.clone(), ctx)).for_whom(Who::Unasked).limit(limit)
    };
    let moments = env.clone();
    let wikis = env.clone();
    vec![
        at("/api/og/album/$albumId", OG_LIMIT, |env, ctx| Box::pin(album(env, ctx))),
        at("/api/og/app/$appId", OG_LIMIT, |env, ctx| Box::pin(app(env, ctx))),
        at("/api/og/blog/$slug", OG_LIMIT, |env, ctx| Box::pin(blog(env, ctx))),
        at("/api/og/build/$slug", OG_LIMIT, |env, ctx| Box::pin(build(env, ctx))),
        at("/api/og/game/$gameId", OG_LIMIT, |env, ctx| Box::pin(game(env, ctx))),
        at("/api/og/job/$jobId", OG_LIMIT, |env, ctx| Box::pin(job(env, ctx))),
        at("/api/og/music/$token", READ, |env, ctx| Box::pin(music(env, ctx))),
        at("/api/og/replay/$id", OG_LIMIT, |env, ctx| Box::pin(replay(env, ctx))),
        at("/api/og/story/$slug", OG_LIMIT, |env, ctx| Box::pin(story(env, ctx))),
        endpoint(Method::GET, "/api/og/moment/$id", move |ctx, query: Variant| moment(moments.clone(), ctx, query))
            .for_whom(Who::Unasked)
            .limit(OG_LIMIT),
        endpoint(Method::GET, "/api/og/wiki", move |ctx, query: WikiQuery| wiki(wikis.clone(), ctx, query))
            .for_whom(Who::Unasked)
            .limit(READ),
    ]
}

/// The card, drawn or from memory, with its `Cache-Control`.
async fn answer(env: &Arc<Env>, card: PageCard, ttl: Duration, cache: &str) -> Result<Reply, Fail> {
    let body = page_card::png(env, card, ttl).await.map_err(undrawn)?;
    Ok(png(body, cache))
}

fn counted(n: i64, one: &str, many: &str) -> Stat {
    Stat::new(n.to_string(), if n == 1 { one } else { many })
}

fn lead(mut stat: Stat) -> Stat {
    stat.lead = true;
    stat
}

fn filled(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}

async fn album(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let slug = ctx.param("albumId");
    let sql = "select id, slug, title, description from album where slug = $1";
    let Some(row) = ctx.db.one("og.album", sql, &[&slug]).await? else { return Ok(not_found()) };
    let album: String = row.try_get(0)?;
    let sql = r#"select type, "thumbKey" from album_slide where "albumId" = $1 order by position, id"#;
    let slides = ctx.db.all("og.album.slides", sql, &[&album]).await?;
    let Some(first) = slides.first() else { return Ok(not_found()) };
    // `albumAssetUrl`.
    let key: String = first.try_get(1)?;
    let key = key.strip_prefix("albums/").unwrap_or(&key);
    let cdn = ctx.build.cdn.trim_end_matches('/');
    let cover = if cdn.is_empty() { format!("/api/albums/asset/{key}") } else { format!("{cdn}/albums/{key}") };
    let total = slides.len();
    let videos = slides.iter().filter(|slide| slide.get::<_, String>(0) == "video").count();
    let images = total - videos;
    let id: String = row.try_get(1)?;
    let mut stats = vec![lead(counted(total as i64, "item", "items"))];
    if images > 0 && videos > 0 {
        stats.push(counted(images as i64, "photo", "photos"));
        stats.push(counted(videos as i64, "video", "videos"));
    }
    let card = PageCard {
        key: format!("album:{id}:{total}:{cover}"),
        eyebrow: "Library album".into(),
        title: row.try_get(2)?,
        subtitle: row.try_get(3)?,
        art: Some(cover),
        path: Some(format!("/library/albums/{id}")),
        stats,
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, HOUR_DAY_WEEK).await
}

async fn app(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let Some(app) = env.data.app(ctx.param("appId")) else { return Ok(not_found()) };
    // An app with its own link-preview image answers with it.
    if let Some(own) = app.og_image_path.as_deref().filter(|path| !path.is_empty()) {
        return Ok(redirect(own, "public, max-age=3600"));
    }
    let card = PageCard {
        key: format!("app:{}", app.id),
        eyebrow: "App".into(),
        title: app.title.clone(),
        subtitle: app.description.clone(),
        lead: app.tags.iter().take(2).cloned().collect::<Vec<_>>().join(" · "),
        art: app.image_path.clone(),
        path: app.href.starts_with('/').then(|| app.href.clone()),
        stats: vec![lead(Stat::new(app.status.as_deref().unwrap_or("Live"), "on RMH"))],
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, HOUR_DAY_WEEK).await
}

async fn blog(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let slug = ctx.param("slug");
    // `publishedLogWhere` with `newsroom: true`.
    let sql = r#"select slug, title, description, date, tags, content, "updatedAt", "newsroomOnly"
        from blog_post where slug = $1 and status = 'published' and "publishedAt" <= $2"#;
    let Some(row) = ctx.db.one("og.blog", sql, &[&slug, &At::now()]).await? else { return Ok(not_found()) };
    let slug: String = row.try_get(0)?;
    let date: String = row.try_get(3)?;
    let tags: Option<Vec<String>> = row.try_get(4)?;
    let content: String = row.try_get(5)?;
    let updated: At = row.try_get(6)?;
    let newsroom: bool = row.try_get(7)?;
    let words = content.split(js::is_space).filter(|word| !word.is_empty()).count();
    // Roughly how many words a minute the devlog's readers get through: 220.
    let minutes = ((words as f64 / 220.0) + 0.5).floor().max(1.0);
    let mut stats = vec![lead(Stat::new(format!("{minutes} min"), "read"))];
    if !date.is_empty() {
        stats.push(Stat::new(date, "published"));
    }
    let card = PageCard {
        key: format!("blog:{slug}:{}", updated.0),
        eyebrow: if newsroom { "Newsroom" } else { "Devlog" }.into(),
        title: row.try_get(1)?,
        subtitle: row.try_get(2)?,
        lead: tags.unwrap_or_default().into_iter().take(3).collect::<Vec<_>>().join(" · "),
        path: Some(if newsroom { format!("/rmh-pmc/newsroom/{slug}") } else { format!("/blog/{slug}") }),
        stats,
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, HOUR_DAY_WEEK).await
}

/// Cut at a word, not mid-word.
fn clip(text: &str, max: usize) -> String {
    if js::len(text) <= max {
        return text.to_owned();
    }
    let cut = js::head(text, max - 1);
    let at = cut.rfind(' ').filter(|at| js::len(&cut[..*at]) as f64 > max as f64 * 0.6);
    let cut = at.map_or(cut, |at| &cut[..at]);
    let cut = cut.trim_end_matches(|c| js::is_space(c) || matches!(c, ',' | ';' | ':' | '.' | '-' | '–' | '—'));
    format!("{cut}…")
}

async fn build(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let asked = ctx.param("slug");
    let select = r#"select b.id, b.slug, b.title, b.description, b."thumbnailUrl", b.visibility::text,
            coalesce(b.price, 0), b."likeCount", b."viewCount", b."updatedAt", c.name,
            coalesce(p."displayName", u.name), u.handle, coalesce(p."customImage", u.image),
            (select s.url from build_screenshot s where s."buildId" = b.id order by s.position, s.id limit 1)
        from user_build b join "user" u on u.id = b."userId" left join user_profile p on p."userId" = u.id
            left join build_category c on c.id = b."categoryId" where "#;
    // By id, then by slug.
    let by_id = format!("{select}b.id = $1");
    let by_slug = format!("{select}b.slug = $1");
    let found = match ctx.db.one("og.build.byId", &by_id, &[&asked]).await? {
        Some(row) => Some(row),
        None => ctx.db.one("og.build.bySlug", &by_slug, &[&asked]).await?,
    };
    // Nobody is signed in here, so a private build is not there.
    let Some(row) = found.filter(|row| row.get::<_, String>(5) != "PRIVATE") else { return Ok(not_found()) };
    let id: String = row.try_get(0)?;
    let slug: String = row.try_get(1)?;
    let description: String = row.try_get(3)?;
    let thumbnail: Option<String> = row.try_get(4)?;
    let price: i32 = row.try_get(6)?;
    let likes: i32 = row.try_get(7)?;
    let views: i32 = row.try_get(8)?;
    let updated: At = row.try_get(9)?;
    let art = thumbnail.or(row.try_get(14)?);
    let byline = match filled(row.try_get(11)?) {
        Some(name) => Some(Byline { name, handle: row.try_get(12)?, image: row.try_get(13)? }),
        None => None,
    };
    let mut stats =
        vec![lead(if price > 0 { Stat::new(price.to_string(), "coins") } else { Stat::new("Free", "to try") })];
    if likes > 0 {
        stats.push(counted(likes.into(), "like", "likes"));
    }
    if views > 0 {
        stats.push(counted(views.into(), "view", "views"));
    }
    let card = PageCard {
        key: format!("build:{id}:{}:{}:{price}:{}", updated.0, likes.div_euclid(5), art.as_deref().unwrap_or("")),
        eyebrow: "User build".into(),
        lead: row.try_get::<_, Option<String>>(10)?.unwrap_or_default(),
        title: row.try_get(2)?,
        subtitle: clip(&description, if filled(art.clone()).is_some() { 64 } else { 100 }),
        art,
        byline,
        path: Some(format!("/builds/{slug}")),
        stats,
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, HOUR_DAY_WEEK).await
}

async fn game(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let Some(game) = env.data.game(ctx.param("gameId")) else { return Ok(not_found()) };
    // A review or a guide that a moderator removed counts for nothing.
    let sql = r#"select
            coalesce(floor((select avg(stars)::float8 from game_review
                where "gameId" = $1 and "moderatedAt" is null) * 10 + 0.5) / 10, 0)::float8,
            (select count(*) from game_review where "gameId" = $1 and "moderatedAt" is null),
            (select count(*) from game_guide where "gameId" = $1 and published and "moderatedAt" is null)"#;
    let row = ctx.db.one("og.game", sql, &[&game.id.as_str()]).await?;
    let row = row.ok_or_else(|| Fail::broke("no figures"))?;
    let average: f64 = row.try_get(0)?;
    let reviews: i64 = row.try_get(1)?;
    let guides: i64 = row.try_get(2)?;
    // A game nobody has rated yet leads with its status instead of a zero.
    let mut stats = vec![lead(if reviews > 0 {
        Stat::new(format!("{average:.1}"), "rating")
    } else {
        Stat::new(game.status.as_deref().unwrap_or("Playable"), "on RMH")
    })];
    if reviews > 0 {
        stats.push(counted(reviews, "review", "reviews"));
    }
    if guides > 0 {
        stats.push(counted(guides, "guide", "guides"));
    }
    let card = PageCard {
        key: format!("game:{}:{average}:{}:{guides}", game.id, reviews / 5),
        eyebrow: "Game hub".into(),
        title: game.title.clone(),
        subtitle: game.description.clone(),
        lead: game.tags.iter().take(2).cloned().collect::<Vec<_>>().join(" · "),
        art: game.image_path.clone(),
        path: Some(format!("/games/{}", game.id)),
        stats,
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, HOUR_DAY_WEEK).await
}

async fn job(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let id = ctx.param("jobId");
    // `getJobDetail` for nobody, over the shared catalogue only (`catalogJobWhere`): a member's own job is not here,
    // nor is one that has ended, is unverified or is not early-career.
    let sql = r#"select j.title, j."descriptionSummary", c.name, j."remoteStatus"::text, j.city, j.state, j.country,
            j."compensationMin", j."compensationMax", j."compensationCurrency", j."compensationInterval"
        from ladder_job j join ladder_company c on c.id = j."companyId"
        where j.id = $1 and j."ownerId" is null and j.status::text = 'active' and c.enabled
            and j."earlyCareerClassification"::text in ('yes', 'probable')
            and (select v.status::text from ladder_verification v where v."jobId" = j.id
                order by v."checkedAt" desc, v.id limit 1) in ('verified_active', 'verified_probable')"#;
    let Some(row) = ctx.db.one("og.job", sql, &[&id]).await? else { return Ok(not_found()) };
    let title: String = row.try_get(0)?;
    let summary: Option<String> = row.try_get(1)?;
    let company: String = row.try_get(2)?;
    let company = js::trim(&company);
    let remote: String = row.try_get(3)?;
    let city = filled(row.try_get(4)?);
    let state = filled(row.try_get(5)?);
    let country = filled(row.try_get(6)?);
    let local = filled(Some([city, state].into_iter().flatten().collect::<Vec<_>>().join(", "))).or(country);
    let place = match (remote.as_str(), local) {
        ("remote", _) => "Remote".to_owned(),
        ("hybrid", None) => "Hybrid".to_owned(),
        (_, None) => "On site".to_owned(),
        ("hybrid", Some(local)) => format!("{local} · hybrid"),
        (_, Some(local)) => local,
    };
    let min = row.try_get::<_, Option<i32>>(7)?.filter(|n| *n != 0);
    let max = row.try_get::<_, Option<i32>>(8)?.filter(|n| *n != 0);
    let currency: Option<String> = row.try_get(9)?;
    let interval: Option<String> = row.try_get(10)?;
    let figure = |n: i32| {
        if n >= 1000 { format!("{}K", (f64::from(n) / 1000.0 + 0.5).floor()) } else { n.to_string() }
    };
    let range = match (min, max) {
        (Some(min), Some(max)) if min != max => Some(format!("{}–{}", figure(min), figure(max))),
        (min, max) => max.or(min).map(figure),
    };
    let mut stats = vec![lead(Stat::new(place, "location"))];
    if let Some(range) = range {
        let currency = if currency.as_deref() == Some("USD") { "$" } else { "" };
        let suffix = match interval.as_deref() {
            Some("hourly") => "/hr",
            Some("monthly") => "/mo",
            _ => "",
        };
        stats.push(Stat::new(format!("{currency}{range}{suffix}"), "pay"));
    }
    let at = if company.is_empty() { String::new() } else { format!(" at {company}") };
    let card = PageCard {
        key: format!("job:{id}:0"),
        eyebrow: "RMH Ladder".into(),
        title,
        subtitle: filled(summary)
            .unwrap_or_else(|| format!("Verified early-career opening{at}, tracked by RMH Ladder.")),
        lead: company.to_owned(),
        path: Some(format!("/rmhladder/jobs/{id}")),
        stats,
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, "public, max-age=1800, s-maxage=21600, stale-while-revalidate=86400").await
}

/// What a shared RMH Music result says (`readPayload` and `cardLines`): lead, score, stars and the line under them.
/// None for a payload of no known shape.
fn music_lines(payload: &Json) -> Option<Result<(String, String, f64, String), Fail>> {
    let int = |name: &str| payload.get(name).and_then(Json::as_f64).filter(|n| n.fract() == 0.0);
    let text = |name: &str| payload.get(name).and_then(Json::as_str);
    let nullable = |name: &str| match payload.get(name) {
        Some(Json::Null) => Some(None),
        _ => int(name).map(Some),
    };
    if payload.get("v").and_then(Json::as_f64) != Some(1.0) {
        return None;
    }
    let (score, stars) = (int("score")?, int("stars")?);
    let title = format!("{score} points");
    match text("kind")? {
        "daily" => {
            let date = text("date")?;
            let (played, skipped) = (int("played")?, int("skipped")?);
            let (right, average) = (nullable("right")?, nullable("avgMs")?);
            let mut parts = Vec::new();
            if let Some(right) = right {
                parts.push(format!("{right} of {played} right"));
            }
            if let Some(average) = average {
                // Tenths of a second, a half rounded up, as `Intl` rounds.
                let tenths = (average / 100.0 + 0.5).floor() as i64;
                parts.push(format!("{}.{} s a note", tenths / 10, (tenths % 10).abs()));
            }
            if skipped > 0.0 {
                parts.push("without chords".to_owned());
            }
            Some(
                day_month_year(date)
                    .map(|day| (format!("Daily sight reading · {day}"), title, stars, parts.join(" · "))),
            )
        }
        "song" => {
            text("songId")?;
            let mode = match text("mode")? {
                "wait" => "Wait for me",
                "play" => "Play along",
                _ => return None,
            };
            let version = text("version").filter(|v| matches!(*v, "piano" | "guitar" | "voice"))?;
            let cut = |name| text(name).map(|value| js::head(value, 120)).filter(|value| !value.is_empty());
            let lead = match (cut("title"), cut("composer")) {
                (Some(song), Some(composer)) => format!("{song} — {composer}"),
                (Some(song), None) => song.to_owned(),
                _ => "A song".to_owned(),
            };
            Some(Ok((lead, title, stars, format!("{mode} · {version}"))))
        }
        _ => None,
    }
}

/// `2026-09-01` as en-GB writes it, `1 Sept 2026`. A date that is none is a failure, as it is in Node.
fn day_month_year(date: &str) -> Result<String, Fail> {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"];
    let mut parts = date.split('-');
    let mut number = || parts.next().and_then(|part| part.parse::<u32>().ok());
    let read = (number(), number(), number());
    let (Some(year), Some(month @ 1..=12), Some(day @ 1..=31)) = read else {
        return Err(Fail::broke("a shared result names no date"));
    };
    Ok(format!("{day} {} {year}", MONTHS[month as usize - 1]))
}

async fn music(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let gone = || Ok(not_found().header(NOINDEX, "noindex"));
    let token = ctx.param("token");
    let plain = token.len() == 22 && token.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    if !plain {
        return gone();
    }
    // Stopped, hidden and expired are all "gone", and so are a banned author and a bot's, and a Daily run that a
    // moderator took off the board.
    let sql = r#"select s.payload, s."showName", coalesce(p."displayName", u.name), coalesce(p."customImage", u.image)
        from music_share s join "user" u on u.id = s."userId" left join user_profile p on p."userId" = u.id
        where s.token = $1 and s."stoppedAt" is null and s."hiddenAt" is null and s."expiresAt" > $2
            and not u."isBot" and (u."bannedUntil" is null or u."bannedUntil" < $2)
            and (s.kind <> 'daily' or exists
                (select 1 from music_sprint_daily d where d.id = s."rowId" and d."hiddenAt" is null))"#;
    let Some(row) = ctx.db.one("og.music", sql, &[&token, &At::now()]).await? else { return gone() };
    let payload: Json = row.try_get(0)?;
    let Some(lines) = music_lines(&payload) else { return gone() };
    let (lead_line, title, stars, subtitle) = lines?;
    let show: bool = row.try_get(1)?;
    let name = if show { filled(row.try_get(2)?) } else { None };
    let image: Option<String> = if show { row.try_get(3)? } else { None };
    let card = PageCard {
        key: format!(
            "music:{token}:{}:{}:{}",
            serde_json::to_string(&payload).map_err(Fail::broke)?,
            name.as_deref().unwrap_or(""),
            image.as_deref().unwrap_or("")
        ),
        eyebrow: "RMH Music".into(),
        lead: lead_line,
        title,
        subtitle,
        stats: vec![lead(Stat::new(format!("{stars} of 3"), "stars"))],
        byline: name.map(|name| Byline { name, handle: None, image }),
        art: Some("/images/games/rmhmusic.webp".into()),
        path: Some("/rmhmusic".into()),
        ..PageCard::default()
    };
    // Ten minutes: stopping a link must take its card down within that.
    let answer = answer(&env, card, Duration::from_secs(600), "public, max-age=600, s-maxage=600").await?;
    Ok(answer.header(NOINDEX, "noindex"))
}

/// `toLocaleString('en-US')` of a whole number.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = if n < 0 { "-".to_owned() } else { String::new() };
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `getShapeLabel(getDailyShape(seed))` (`lib/lights-out/shapes.ts`), in the order of `SHAPES`.
const LIGHTS_OUT_SHAPES: [&str; 16] = [
    "3×3",
    "3×4",
    "4×3",
    "4×4",
    "3×5",
    "5×3",
    "△4",
    "△5",
    "◇ Diamond",
    "✚ Plus",
    "H-Shape",
    "◻ Ring",
    "↑ Arrow",
    "U-Shape",
    "⦿ Butterfly",
    "T-Shape",
];

fn replay_subtitle(game: &str, data: &Json) -> Option<String> {
    match game {
        "lights-out" => {
            let seed = data.get("seed")?.as_f64()?;
            if seed < 0.0 || seed.fract() != 0.0 {
                return None;
            }
            let shape = LIGHTS_OUT_SHAPES[(seed % LIGHTS_OUT_SHAPES.len() as f64) as usize];
            Some(match data.get("inputs").and_then(Json::as_array) {
                Some(moves) => format!("{shape} · {} moves", moves.len()),
                None => shape.to_owned(),
            })
        }
        "slice-it" => data.get("track")?.as_str().map(str::to_owned),
        _ => None,
    }
}

async fn replay(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = r#"select r.id, r.game, r.version, r.score, r.data, r.visibility,
            coalesce(p."displayName", u.name), u.handle, coalesce(p."customImage", u.image)
        from game_replay r join "user" u on u.id = r."userId" left join user_profile p on p."userId" = u.id
        where r.id = $1"#;
    // Only public replays have a card, so that unlisted ones do not leak a preview.
    let found = ctx.db.one("og.replay", sql, &[&id]).await?;
    let Some(row) = found.filter(|row| row.get::<_, String>(5) == "public") else { return Ok(not_found()) };
    let id: String = row.try_get(0)?;
    let game: String = row.try_get(1)?;
    let version: String = row.try_get(2)?;
    let score: Option<i32> = row.try_get(3)?;
    let data: Json = row.try_get(4)?;
    let title = match game.as_str() {
        "lights-out" => "Lights Out",
        "slice-it" => "Slice It!",
        "daily-puzzle" => "Daily Puzzles",
        "neon-driftway" => "Neon Driftway",
        other => other,
    }
    .to_owned();
    let subtitle = replay_subtitle(&game, &data);
    let seen = format!(
        "{id}:{version}:{}:{title}:{}",
        score.map_or_else(|| "null".to_owned(), |score| score.to_string()),
        subtitle.as_deref().unwrap_or("")
    );
    let hash: String = Sha1::digest(seen.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect();
    let name: Option<String> = row.try_get(6)?;
    let card = PageCard {
        key: format!("replay:{id}:{hash}"),
        eyebrow: "Replay".into(),
        title,
        subtitle: subtitle.unwrap_or_default(),
        path: Some(format!("/replays/{id}")),
        byline: Some(Byline {
            name: name.unwrap_or_else(|| "Someone".to_owned()),
            handle: row.try_get(7)?,
            image: row.try_get(8)?,
        }),
        stats: score.map(|score| lead(Stat::new(grouped(score.into()), "score"))).into_iter().collect(),
        ..PageCard::default()
    };
    // A replay never changes.
    let day = Duration::from_secs(24 * 60 * 60);
    let answer = answer(&env, card, day, "public, max-age=31536000, immutable").await?;
    Ok(answer.header(header::ETAG, &format!("\"{hash}\"")))
}

async fn story(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let slug = ctx.param("slug");
    let sql = "select id, slug, title, summary from news_story where slug = $1";
    let Some(row) = ctx.db.one("og.story", sql, &[&slug]).await? else { return Ok(not_found()) };
    let id: String = row.try_get(0)?;
    // The same set the page lists: published, of the first 200.
    let sql = r#"select count(*), min(date collate "en-x-icu"), max(date collate "en-x-icu") from news_article
        where status = 'PUBLISHED'
            and slug in (select "articleSlug" from news_story_article where "storyId" = $1 order by id limit 200)"#;
    let figures = ctx.db.one("og.story.articles", sql, &[&id]).await?;
    let figures = figures.ok_or_else(|| Fail::broke("no figures"))?;
    let count: i64 = figures.try_get(0)?;
    let first = filled(figures.try_get(1)?);
    let last = filled(figures.try_get(2)?);
    let slug: String = row.try_get(1)?;
    let mut stats = Vec::new();
    // "0 articles" reads as a dead page.
    if count > 0 {
        stats.push(lead(counted(count, "article", "articles")));
        if let Some(first) = &first {
            stats.push(Stat::new(first.clone(), "first"));
        }
        if let Some(last) = last.clone().filter(|last| Some(last) != first.as_ref()) {
            stats.push(Stat::new(last, "latest"));
        }
    }
    let card = PageCard {
        key: format!("story:{slug}:{count}:{}", last.as_deref().unwrap_or("")),
        eyebrow: "News story".into(),
        title: row.try_get(2)?,
        subtitle: row.try_get(3)?,
        path: Some(format!("/news/stories/{slug}")),
        stats,
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, HOUR_DAY_WEEK).await
}

/// `?variant=story`.
struct Variant {
    story: bool,
}

impl Input for Variant {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Variant { story: given.query.first("variant") == Some("story") })
    }
}

async fn moment(env: Arc<Env>, ctx: Ctx, query: Variant) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = r#"select m.kind, m.payload, u.name, u.handle, u.image
        from shared_moment m join "user" u on u.id = m."userId" where m.id = $1"#;
    let Some(row) = ctx.db.one("og.moment", sql, &[&id]).await? else { return Ok(not_found()) };
    let kind: String = row.try_get(0)?;
    let label = match kind.as_str() {
        "achievement" => "Achievement unlocked",
        "rank" => "Rank up",
        "streak" => "Streak milestone",
        "pass_tier" => "Battle pass",
        "arcade" => "Arcade clear",
        "wrapped_stat" => "RMH Wrapped",
        "market" => "Marketplace",
        _ => return Ok(not_found()),
    };
    // `sanitizeMomentPayload`: without a hero value there is nothing else either.
    let payload: Json = row.try_get(1)?;
    let said = |name: &str, most: usize| {
        let text = js::trim(payload.get(name)?.as_str()?);
        (!text.is_empty()).then(|| js::head(text, most).to_owned())
    };
    let value = said("value", 60);
    let (title, subtitle) = match value {
        Some(_) => (said("title", 80), said("subtitle", 120)),
        None => (None, None),
    };
    let value = value.unwrap_or_default();
    let name: Option<String> = row.try_get(2)?;
    let handle: Option<String> = row.try_get(3)?;
    let image: Option<String> = row.try_get(4)?;
    let shown = filled(name).or_else(|| filled(handle.clone())).unwrap_or_default();
    let path = format!("/moments/{id}");
    let key = [
        "moment",
        &path,
        &kind,
        title.as_deref().unwrap_or(""),
        &value,
        subtitle.as_deref().unwrap_or(""),
        &shown,
        handle.as_deref().unwrap_or(""),
        image.as_deref().unwrap_or(""),
    ]
    .join("|");
    let card = PageCard {
        key,
        eyebrow: title.unwrap_or_else(|| label.to_owned()),
        title: if value.is_empty() { "RMH Studios".to_owned() } else { value },
        subtitle: subtitle.unwrap_or_default(),
        byline: (!shown.is_empty()).then_some(Byline { name: shown, handle, image }),
        path: Some(path),
        story: query.story,
        ..PageCard::default()
    };
    answer(&env, card, HALF_HOUR, "public, max-age=31536000, s-maxage=31536000, immutable").await
}

/// `wikiOgQuery`.
struct WikiQuery {
    page: Option<String>,
}

impl Input for WikiQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let page = given.query.last("page").map(js::trim);
        match page {
            Some(page) if !(1..=255).contains(&js::len(page)) => Err(Invalid::Query),
            page => Ok(WikiQuery { page: page.map(str::to_owned) }),
        }
    }
}

const WIKI_NAME: &str = "RMH Studios Wiki";
const WIKI_TAGLINE: &str = "The reference for rmhstudios.com: its games, apps, feed and economy.";

struct WikiPage {
    title: String,
    extract: String,
    revision: String,
    main: bool,
}

/// The page as the wiki's API has it, or None when the wiki does not have it.
fn wiki_page(body: &[u8]) -> Option<WikiPage> {
    let json: serde_json::Value = serde_json::from_slice(body).ok()?;
    let found = json.pointer("/query/pages/0")?;
    let is = |name: &str| found.get(name).and_then(serde_json::Value::as_bool) == Some(true);
    let revision = found.get("lastrevid")?.as_u64().filter(|revision| *revision != 0)?;
    if is("missing") || is("invalid") {
        return None;
    }
    let title = found.get("title")?.as_str()?.to_owned();
    let extract = found.get("extract").and_then(|extract| extract.as_str()).unwrap_or("");
    let extract = extract.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let main = json.pointer("/query/general/mainpage").and_then(|main| main.as_str()) == Some(&title);
    Some(WikiPage { title, extract, revision: revision.to_string(), main })
}

async fn wiki(env: Arc<Env>, _ctx: Ctx, query: WikiQuery) -> Result<Reply, Fail> {
    let base = std::env::var("WIKI_PUBLIC_URL").ok().filter(|url| !url.is_empty());
    let base = base.unwrap_or_else(|| "https://wiki.rmhstudios.com".to_owned());
    let base = base.trim_end_matches('/');
    let host = base.split_once("://").map_or(base, |(_, rest)| rest);
    let host = host.split('/').next().unwrap_or(host).to_owned();
    let page = match &query.page {
        Some(page) => {
            let url = format!(
                "{base}/api.php?action=query&format=json&formatversion=2&redirects=1&prop=info%7Cextracts&exintro=1&explaintext=1&exsentences=2&titles={}&meta=siteinfo&siprop=general",
                js::encode_component(page)
            );
            // Node asks the wiki where this server cannot: its answer is the card.
            let body = env.host.remote(&url, 1 << 20).await.ok_or(Fail::Node)?;
            wiki_page(&body)
        }
        None => None,
    };
    let card = match page.filter(|page| !page.main) {
        Some(page) => {
            // `/wiki/Coins_and_memberships`, as MediaWiki writes its own links.
            let name = js::encode_component(&page.title.replace(' ', "_")).replace("%2F", "/").replace("%3A", ":");
            PageCard {
                key: format!("wiki:{}:{}", page.title, page.revision),
                eyebrow: "Wiki".into(),
                lead: WIKI_NAME.into(),
                title: page.title,
                subtitle: if page.extract.is_empty() { WIKI_TAGLINE.into() } else { page.extract },
                host: Some(host),
                path: Some(format!("/wiki/{name}")),
                ..PageCard::default()
            }
        }
        None => PageCard {
            key: "wiki:main".into(),
            eyebrow: "Wiki".into(),
            title: WIKI_NAME.into(),
            subtitle: WIKI_TAGLINE.into(),
            host: Some(host),
            ..PageCard::default()
        },
    };
    answer(&env, card, HALF_HOUR, HOUR_DAY_WEEK).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_is_cut_at_a_word() {
        assert_eq!(clip("chain corners, clip them all", 20), "chain corners…");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(day_month_year("2026-09-01").unwrap(), "1 Sept 2026");
    }
}
