//! What a member has done and is (`lib/profile.server.ts`, `lib/achievements.server.ts`, `lib/analytics.server.ts`). A
//! profile says only what its owner lets the viewer see.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, LIVE_LIST, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::Limit;
use crate::people;
use crate::reply::{Json, Reply};
use crate::valid::{self, No};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/achievements/$userId", achievements)
            .for_whom(Who::Unasked)
            .cached(LIVE_LIST)
            // Who has just unlocked something looks here.
            .not_micro(),
        endpoint(Method::GET, "/api/profile/analytics", analytics).limit(Limit::new("creator-analytics", 30.0, 60_000)),
        endpoint(Method::GET, "/api/profile/$id", profile)
            .for_whom(Who::Anybody)
            .limit(Limit::new("profile", 30.0, 60_000).saying("Rate limited")),
    ]
}

#[derive(Serialize)]
struct Achievements {
    stats: Stats,
    achievements: Vec<Achieved>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    unlocked: usize,
    total: usize,
    coins_earned: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Achieved {
    id: String,
    name: String,
    description: String,
    icon: String,
    category: String,
    tier: String,
    group: Option<String>,
    target: f64,
    coin_reward: f64,
    secret: bool,
    unlocked: bool,
    unlocked_at: Option<At>,
    progress: f64,
}

async fn achievements(ctx: Ctx, (): ()) -> Result<Json<Achievements>, Fail> {
    let sql = r#"select id from "user" where id = $1 or handle = $1 limit 1"#;
    let Some(member) = ctx.db.one("user.byIdOrHandle", sql, &[&ctx.param("userId")]).await? else {
        return Err(Reply::error(404, "User not found").into());
    };
    let sql = r#"select "achievementId", progress, "unlockedAt" from user_achievement where "userId" = $1"#;
    let rows = ctx.db.all("userAchievement.ofMember", sql, &[&member.try_get::<_, String>(0)?]).await?;
    let rows = rows
        .iter()
        .map(|row| Ok((row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?))))
        .collect::<Result<HashMap<&str, (i32, Option<At>)>, Fail>>()?;
    let achieved: Vec<Achieved> = ctx
        .build
        .achievements
        .iter()
        .map(|def| {
            let (progress, unlocked_at) = rows.get(def.id.as_str()).copied().unwrap_or_default();
            let unlocked = unlocked_at.is_some();
            // A secret is kept until it is found.
            let shown = |text: &String, masked: &str| {
                if def.secret && !unlocked { masked.to_owned() } else { text.clone() }
            };
            Achieved {
                id: def.id.clone(),
                name: shown(&def.name, "???"),
                description: shown(&def.description, "Hidden achievement"),
                icon: shown(&def.icon, "❓"),
                category: def.category.clone(),
                tier: def.tier.clone(),
                group: def.group.clone(),
                target: def.target,
                coin_reward: def.coin_reward,
                secret: def.secret,
                unlocked,
                unlocked_at,
                progress: f64::from(progress).min(def.target),
            }
        })
        .collect();
    let unlocked = achieved.iter().filter(|one| one.unlocked);
    Ok(Json(Achievements {
        stats: Stats {
            unlocked: unlocked.clone().count(),
            total: achieved.len(),
            coins_earned: unlocked.map(|one| one.coin_reward).sum::<f64>() + 0.0,
        },
        achievements: achieved,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Analytics {
    summary: Summary,
    follower_count: i32,
    daily: Vec<Day>,
    top_posts: Vec<Post>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    posts: i64,
    impressions: i64,
    likes: i64,
    comments: i64,
    reposts: i64,
    engagement_rate: f64,
}

#[derive(Serialize)]
struct Day {
    date: String,
    posts: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Post {
    id: String,
    content: String,
    created_at: At,
    views: i32,
    likes: i32,
    comments: i32,
    reposts: i32,
}

/// How many days the chart shows.
const WINDOW: i64 = 30;

/// The reader's own posts, and nobody else's.
async fn analytics(ctx: Ctx, (): ()) -> Result<Json<Analytics>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let since = now.plus(-WINDOW * DAY);
    let sums = r#"select count(*), coalesce(sum("viewCount"), 0)::int8, coalesce(sum("likeCount"), 0)::int8,
            coalesce(sum("commentCount"), 0)::int8, coalesce(sum("repostCount"), 0)::int8,
            (select "followerCount" from "user" where id = $1)
        from rmheet where "userId" = $1 and "deletedAt" is null"#;
    let days = r#"select to_char("createdAt", 'YYYY-MM-DD'), count(*) from rmheet
        where "userId" = $1 and "deletedAt" is null and "createdAt" >= $2 group by 1"#;
    let top = r#"select id, content, "createdAt", "viewCount", "likeCount", "commentCount", "repostCount" from rmheet
        where "userId" = $1 and "deletedAt" is null order by "viewCount" desc, id limit 5"#;
    let (mine, days_args): ([&dyn Arg; 1], [&dyn Arg; 2]) = ([me], [me, &since]);
    let (sums, days, top) = tokio::try_join!(
        ctx.db.one("rmheet.sums", sums, &mine),
        ctx.db.all("rmheet.perDay", days, &days_args),
        ctx.db.all("rmheet.mostSeen", top, &mine),
    )?;
    let sums = sums.ok_or_else(|| Fail::broke("nothing was counted"))?;
    let sum = |at: usize| sums.try_get::<_, i64>(at);
    let (impressions, likes, comments, reposts) = (sum(1)?, sum(2)?, sum(3)?, sum(4)?);
    let days = days
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<HashMap<String, i64>, Fail>>()?;
    let daily = (0..WINDOW).rev().map(|ago| {
        let date = now.plus(-ago * DAY).to_string()[..10].to_owned();
        Day { posts: days.get(&date).copied().unwrap_or(0), date }
    });
    let post = |row: &Row| {
        Ok(Post {
            id: row.try_get(0)?,
            content: row.try_get(1)?,
            created_at: row.try_get(2)?,
            views: row.try_get(3)?,
            likes: row.try_get(4)?,
            comments: row.try_get(5)?,
            reposts: row.try_get(6)?,
        })
    };
    Ok(Json(Analytics {
        summary: Summary {
            posts: sum(0)?,
            impressions,
            likes,
            comments,
            reposts,
            engagement_rate: if impressions > 0 {
                (likes + comments + reposts) as f64 / impressions as f64
            } else {
                0.0
            },
        },
        follower_count: sums.try_get::<_, Option<i32>>(5)?.unwrap_or(0),
        daily: daily.collect(),
        top_posts: top.iter().map(post).collect::<Result<_, Fail>>()?,
    }))
}

/// `ProfilePayload`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    cosmetics: Any,
    is_online: bool,
    presence: Presence,
    tip_goal: Option<i32>,
    tip_goal_label: Option<String>,
    tips_this_month: f64,
    membership_price_coins: Option<i32>,
    member_count: i64,
    is_member: bool,
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    image: String,
    is_verified: bool,
    is_admin: bool,
    is_bot: bool,
    created_at: At,
    bio: Option<String>,
    location: Option<String>,
    website: Option<String>,
    links: Vec<Link>,
    banner_url: Option<String>,
    show_likes: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    show_supporter_marks: Option<bool>,
    guestbook_mode: String,
    birthday_today: bool,
    dm_privacy: String,
    dm_requests: bool,
    follow_list_visibility: &'static str,
    can_see_follow_lists: bool,
    profile_song_spotify_id: Option<String>,
    profile_song_title: Option<String>,
    profile_song_artist: Option<String>,
    profile_song_preview_url: Option<String>,
    profile_song_album_art: Option<String>,
    status: Option<Status>,
    modules: Vec<Module>,
    pronouns: Option<String>,
    timezone: Option<String>,
    pronunciation_url: Option<String>,
    coins: f64,
    follower_count: i32,
    following_count: i32,
    rmhark_count: i32,
    is_following: bool,
    follows_you: bool,
    viewer_has_muted: bool,
    viewer_has_blocked: bool,
    is_own_profile: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    handle_cooldown_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    has_custom_avatar: Option<bool>,
}

/// What a viewer may know of whether they are here.
#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Presence {
    Offline,
    Online,
    #[serde(rename_all = "camelCase")]
    Away {
        last_seen_at: At,
    },
    InGame {
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<Any>,
    },
}

#[derive(Serialize)]
struct Link {
    label: String,
    url: String,
}

#[derive(Serialize)]
pub(super) struct Status {
    pub(super) emoji: Option<String>,
    pub(super) text: String,
}

async fn profile(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    match shown(&ctx).await {
        // Node's handler says so itself, and an answer of its own has other headers than an exception.
        Err(Fail::Broke(broke)) => {
            eprintln!("[api] profile: {broke:?}");
            Ok(Reply::error(500, "Internal Server Error"))
        }
        shown => Reply::json(&shown?),
    }
}

async fn shown(ctx: &Ctx) -> Result<Profile, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    // By their handle, else by their id. Node remembers for ten seconds that there is nobody, and Rust looks each time.
    let sql = r#"select u.id, u.name, u.username, u.handle, u."handleChangedAt", u.image, u."isVerified", u."isAdmin",
            u."isBot", u."createdAt", u."lastSeenAt", u."deletionScheduledAt", b.month, b.day, u."followerCount",
            u."followingCount", u."postCount", l.modules, x.pronouns, x.timezone, x."pronunciationKey",
            exists (select 1 from follow f where f."followerId" = $2 and f."followingId" = u.id),
            exists (select 1 from follow f where f."followerId" = u.id and f."followingId" = $2),
            exists (select 1 from user_mute m where m."muterId" = $2 and m."mutedId" = u.id
                and (m."expiresAt" is null or m."expiresAt" > $3)),
            exists (select 1 from user_block k where k."blockerId" = $2 and k."blockedId" = u.id),
            (select count(*) from creator_membership s where s."creatorId" = u.id and s."expiresAt" > $3),
            exists (select 1 from creator_membership s where s."creatorId" = u.id and s."supporterId" = $2
                and s."expiresAt" > $3),
            array(select i."itemId"::text from user_inventory i where i."userId" = u.id and i.equipped),
            coalesce((select a."isAdmin" from "user" a where a.id = $2), false)
        from "user" u left join user_birthday b on b."userId" = u.id left join profile_layout l on l."userId" = u.id
            left join profile_plus x on x."userId" = u.id
        where u.handle = $1 or u.id = $1 order by (u.handle is not distinct from $1) desc limit 1"#;
    let now = At::now();
    let row = ctx.db.one("user.profile", sql, &[&ctx.param("id"), &viewer, &now]).await?;
    let not_found = || Err(Reply::code(404, "MESSAGE_USER_NOT_FOUND", "User not found").into());
    let Some(user) = row else { return not_found() };
    let id: String = user.try_get(0)?;
    let is_own = viewer.as_ref() == Some(&id);
    // An account that is about to be deleted is gone at once, but for an admin and for its owner, who may come back.
    if user.try_get::<_, Option<At>>(11)?.is_some() && !ctx.is_admin() && !is_own {
        return not_found();
    }
    let sql = r#"select "displayName", "customImage", "bannerUrl", bio, location, website, links, "showLikes",
            "showSupporterMarks", "guestbookMode", "dmPrivacy"::text, "dmRequests", "profileSongSpotifyId",
            "profileSongTitle", "profileSongArtist", "profileSongPreviewUrl", "profileSongAlbumArt", "statusEmoji",
            "statusText", "statusExpires", "presenceVisibility", "presenceDetail", "followListVisibility", "tipGoal",
            "tipGoalLabel", "membershipPriceCoins", coins::float8
        from user_profile where "userId" = $1"#;
    let own = ctx.db.one("userProfile.whole", sql, &[&id]).await?;
    let text = |at: usize| maybe(own.as_ref(), at);
    let flag = |at: usize, or: bool| Ok::<_, Fail>(field::<bool>(own.as_ref(), at)?.unwrap_or(or));
    let (is_following, is_followed): (bool, bool) = (user.try_get(21)?, user.try_get(22)?);
    let tip_goal: Option<i32> = field(own.as_ref(), 23)?;
    let tips = async {
        if tip_goal.is_none_or(|goal| goal <= 0) {
            return Ok(0.0);
        }
        let (year, month, _) = now.date();
        let month = At::parse(&format!("{year:04}-{month:02}-01")).ok_or_else(|| Fail::broke("no month"))?;
        let sql = r#"select coalesce(sum(amount), 0)::float8 from coin_transaction
            where "recipientId" = $1 and type = 'TIP' and amount > 0 and "createdAt" >= $2"#;
        let row = ctx.db.one("coinTransaction.tips", sql, &[&id, &month]).await?;
        row.map_or(Ok(0.0), |row| Ok(row.try_get(0)?))
    };
    let seen: Option<At> = user.try_get(10)?;
    let audience = match text(20)?.as_deref().unwrap_or("mutuals") {
        _ if is_own => true,
        "followers" => is_following,
        "mutuals" => is_following && is_followed,
        // Nobody, and any word that is not known.
        _ => false,
    };
    let shows_detail = is_own || flag(21, true)?;
    let presence = async {
        if !audience { Ok(Presence::Offline) } else { Ok::<_, Fail>(presence(ctx, &id, seen, shows_detail).await) }
    };
    let (tips_this_month, presence) = tokio::try_join!(tips, presence)?;

    let visibility = match text(22)?.as_deref() {
        None | Some("everyone") => "everyone",
        Some("mutuals") => "mutuals",
        _ => "me",
    };
    let is_mutual = is_following && is_followed;
    let changed: Option<At> = user.try_get(4)?;
    let cooldown = changed.map_or(0, |changed| (30 * DAY - (At::now().0 - changed.0)).max(0));
    let custom_image = text(1)?;
    let image = custom_image.clone().or(user.try_get(5)?).filter(|image| !image.is_empty());
    let items: Vec<String> = user.try_get(27)?;
    let price: Option<i32> = field(own.as_ref(), 25)?;
    let birthday: (Option<i32>, Option<i32>) = (user.try_get(12)?, user.try_get(13)?);
    Ok(Profile {
        cosmetics: people::cosmetics(&ctx.build.cosmetics, &items).unwrap_or(Any::Object(Vec::new())),
        // As the owner lets the viewer know it, and not as it is.
        is_online: matches!(presence, Presence::Online | Presence::InGame { .. }),
        presence,
        tip_goal,
        tip_goal_label: text(24)?,
        tips_this_month,
        membership_price_coins: price.filter(|price| *price > 0),
        member_count: user.try_get(25)?,
        is_member: user.try_get(26)?,
        name: text(0)?.or(user.try_get(1)?),
        username: user.try_get(2)?,
        handle: user.try_get(3)?,
        image: image.unwrap_or_else(|| "/images/social/default_avatar.png".to_owned()),
        is_verified: user.try_get(6)?,
        is_admin: user.try_get(7)?,
        is_bot: user.try_get(8)?,
        created_at: user.try_get(9)?,
        bio: text(3)?,
        location: text(4)?,
        website: text(5)?,
        links: links(field::<Any>(own.as_ref(), 6)?.as_ref()),
        banner_url: text(2)?,
        show_likes: flag(7, false)?,
        show_supporter_marks: if is_own { Some(flag(8, true)?) } else { None },
        guestbook_mode: text(9)?.unwrap_or_else(|| "off".to_owned()),
        birthday_today: matches!(birthday, (Some(month), Some(day)) if is_birthday(month.into(), day.into(), now)),
        dm_privacy: text(10)?.unwrap_or_else(|| "EVERYONE".to_owned()),
        dm_requests: flag(11, false)?,
        follow_list_visibility: visibility,
        can_see_follow_lists: is_own
            || visibility == "everyone"
            || user.try_get(28)?
            || visibility == "mutuals" && is_mutual,
        profile_song_spotify_id: text(12)?,
        profile_song_title: text(13)?,
        profile_song_artist: text(14)?,
        profile_song_preview_url: text(15)?,
        profile_song_album_art: text(16)?,
        status: status(text(17)?, text(18)?, field(own.as_ref(), 19)?, At::now()),
        modules: modules(user.try_get::<_, Option<Any>>(17)?.as_ref()),
        pronouns: user.try_get(18)?,
        timezone: user.try_get(19)?,
        pronunciation_url: user
            .try_get::<_, Option<&str>>(20)?
            .filter(|key| !key.is_empty())
            .map(|key| pronunciation(&id, key)),
        coins: field(own.as_ref(), 26)?.unwrap_or(10.0),
        follower_count: user.try_get(14)?,
        following_count: user.try_get(15)?,
        rmhark_count: user.try_get(16)?,
        is_following,
        follows_you: !is_own && is_followed,
        viewer_has_muted: !is_own && user.try_get(23)?,
        viewer_has_blocked: !is_own && user.try_get(24)?,
        is_own_profile: is_own,
        handle_cooldown_ms: is_own.then_some(cooldown),
        has_custom_avatar: is_own.then_some(custom_image.is_some_and(|image| !image.is_empty())),
        id,
    })
}

/// A column of a row that may not be there.
fn field<'a, T: tokio_postgres::types::FromSql<'a>>(row: Option<&'a Row>, at: usize) -> Result<Option<T>, Fail> {
    Ok(row.map(|row| row.try_get::<_, Option<T>>(at)).transpose()?.flatten())
}

fn maybe(row: Option<&Row>, at: usize) -> Result<Option<String>, Fail> {
    field(row, at)
}

/// `resolveProfilePresence` for who may know it. What Redis does not say is no reason to fail.
async fn presence(app: &App, id: &str, seen: Option<At>, shows_detail: bool) -> Presence {
    let online = match &app.redis {
        Some(redis) => redis.is_online(id).await,
        None => None,
    };
    let since = seen.map(|seen| At::now().0 - seen.0);
    if !online.unwrap_or(since.is_some_and(|since| since < 2 * 60_000)) {
        return match (seen, since) {
            (Some(last_seen_at), Some(since)) if since < 15 * 60_000 => Presence::Away { last_seen_at },
            _ => Presence::Offline,
        };
    }
    if shows_detail && let Some(redis) = &app.redis {
        let activity = redis.get(&format!("presence:activity:{id}")).await.and_then(|raw| Any::parse(&raw));
        if let Some(activity) = activity.filter(|activity| activity.get("kind").and_then(Any::as_str) == Some("game")) {
            return Presence::InGame { label: activity.get("label").cloned() };
        }
    }
    Presence::Online
}

/// `resolveStatus`. One whose time is up is none.
pub(super) fn status(emoji: Option<String>, text: Option<String>, expires: Option<At>, now: At) -> Option<Status> {
    let trimmed = |text: Option<String>| text.map(|text| js::trim(&text).to_owned()).filter(|text| !text.is_empty());
    let (emoji, text) = (trimmed(emoji), trimmed(text));
    if emoji.is_none() && text.is_none() || expires.is_some_and(|expires| expires < now) {
        return None;
    }
    Some(Status { emoji, text: text.unwrap_or_default() })
}

/// `isBirthdayOn`. Who was born on a leap day has it on the 28th in other years.
fn is_birthday(month: i64, day: i64, now: At) -> bool {
    let (year, this_month, today) = now.date();
    let is_leap = year % 4 == 0 && year % 100 != 0 || year % 400 == 0;
    this_month == month && today == if (month, day) == (2, 29) && !is_leap { 28 } else { day }
}

/// `pronunciationUrl`: where the clip is, with the name of its file as its version.
fn pronunciation(id: &str, key: &str) -> String {
    let file = key.rsplit('/').next().unwrap_or_default();
    let version = match file.rsplit_once('.') {
        Some((name, end)) if !end.is_empty() && end.bytes().all(|b| b.is_ascii_alphanumeric()) => name,
        _ => file,
    };
    format!("/api/profile/{}/pronunciation?v={}", js::encode_component(id), js::encode_component(version))
}

/// `parseProfileLinks`: an entry that is no link with a label is not shown.
fn links(stored: Option<&Any>) -> Vec<Link> {
    let link = |entry: &Any| {
        let fields = valid::object(entry).ok()?;
        let label = fields.must("label", valid::trimmed(1..=30)).ok()?;
        let url = js::trim(fields.must("url", valid::text(0..=200)).ok()?);
        url::Url::parse(url).ok()?;
        let url = url.replace(['\t', '\n', '\r'], "");
        let start = url.to_ascii_lowercase();
        (start.starts_with("http://") || start.starts_with("https://")).then(|| Link { label: label.to_owned(), url })
    };
    stored.and_then(Any::as_array).unwrap_or_default().iter().filter_map(link).collect()
}

/// A part of the showcase, with what of its settings is known.
#[derive(Serialize)]
pub(super) struct Module {
    pub(super) kind: String,
    pub(super) config: Any,
}

const MOST_MODULES: usize = 12;
const PLAIN_MODULES: [&str; 9] =
    ["stats", "status", "wishlist", "slice-it", "now", "stamps", "webrings", "endorsements", "counter"];
const MADE_KINDS: [&str; 6] = ["connections", "lights-out", "deck", "chart", "build", "deadlock-build"];

/// `parseLayout`: an entry that is not what its kind should be is left out.
pub(super) fn modules(stored: Option<&Any>) -> Vec<Module> {
    let entries = stored.and_then(Any::as_array).unwrap_or_default();
    entries.iter().filter_map(|entry| module(entry).ok()).take(MOST_MODULES).collect()
}

pub(super) fn module(entry: &Any) -> Result<Module, No> {
    let text = |text: &str| Any::String(text.to_owned());
    let one = |name: &str, value: Any| Any::Object(vec![(name.to_owned(), value)]);
    let fields = valid::object(entry)?;
    let kind = fields.must("kind", valid::text(0..=20))?;
    // Only a text needs settings at all.
    let config = fields.maybe("config", valid::object)?;
    let config = match kind {
        "about" => {
            let written = config.ok_or(No)?.maybe("text", valid::text(0..=600))?;
            one("text", text(written.unwrap_or_default()))
        }
        "top-four" => {
            let item = |item: &Any| {
                let fields = valid::object(item)?;
                let kind = fields.must("kind", valid::one_of(&["game", "app"]))?;
                let id = fields.must("id", valid::text(1..=64))?;
                Ok(Any::Object(vec![("kind".to_owned(), text(kind)), ("id".to_owned(), text(id))]))
            };
            let items = config.map(|config| config.maybe("items", valid::array(0..=4, item))).transpose()?.flatten();
            one("items", Any::Array(items.unwrap_or_default()))
        }
        "made" => {
            let kinds = valid::array(0..=MADE_KINDS.len(), valid::one_of(&MADE_KINDS));
            let kinds = config.map(|config| config.maybe("kinds", kinds)).transpose()?.flatten();
            one("kinds", Any::Array(kinds.unwrap_or(MADE_KINDS.to_vec()).into_iter().map(text).collect()))
        }
        plain if PLAIN_MODULES.contains(&plain) => Any::Object(Vec::new()),
        _ => return Err(No),
    };
    Ok(Module { kind: kind.to_owned(), config })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leap_day_is_kept_on_the_day_before() {
        let on = |day: &str| At::parse(day).unwrap();
        assert!(is_birthday(2, 29, on("2028-02-29")) && !is_birthday(2, 29, on("2028-02-28")));
        assert!(is_birthday(2, 29, on("2026-02-28")) && !is_birthday(2, 29, on("2026-03-01")));
        assert!(is_birthday(12, 30, on("2026-12-30T23:59:59Z")) && !is_birthday(11, 30, on("2026-12-30")));
    }

    #[test]
    fn a_link_that_is_none_is_not_shown() {
        let stored = r#"[{"label":" a ","url":" https://x.y/é "},{"label":"b","url":"javascript:alert(1)"},
            {"label":"","url":"https://x.y"},{"label":"c","url":"https://"},{"label":"d","url":"http:/x.y"},
            {"label":"e","url":"HTTP://x\n.y"},{"label":"f"},null,{"label":"g","url":"java\nscript:alert(1)//http://"}]"#;
        let shown = links(Any::parse(stored.as_bytes()).as_ref());
        let shown: Vec<_> = shown.iter().map(|link| (link.label.as_str(), link.url.as_str())).collect();
        assert_eq!(shown, [("a", "https://x.y/é"), ("e", "HTTP://x.y")]);
    }
}
