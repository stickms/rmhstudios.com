//! What a member prefers, with what holds for one who never said (`lib/preferences`, `lib/settings/prefs.server.ts`,
//! `lib/email/preferences.server.ts`, `lib/game/assist.server.ts`).

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::viewer::{MONO_FACES, PLACES, TEXT_FACES};
use crate::Shortcut;

use crate::chats;
use crate::db::Upsert;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::upsert::{self, Column, Val};
use crate::valid::{Fields, No, array, boolean, integer, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/preferences/keyboard", keyboard).limit(READ),
        endpoint(Method::GET, "/api/preferences/email", email),
        endpoint(Method::GET, "/api/preferences/notifications", notifications),
        endpoint(Method::GET, "/api/settings/game-assists", game_assists).limit(READ),
        endpoint(Method::PUT, "/api/preferences/email", set_email).limit(a_minute("email-prefs", 20.0)),
        endpoint(Method::PUT, "/api/preferences/notifications", set_notifications).limit(a_minute("notif-prefs", 20.0)),
        endpoint(Method::GET, "/api/notifications/preferences", toggles),
        endpoint(Method::PUT, "/api/notifications/preferences", set_toggles),
        endpoint(Method::GET, "/api/preferences/presence", presence),
        endpoint(Method::PUT, "/api/preferences/presence", set_presence).limit(a_minute("presence-prefs", 20.0)),
        endpoint(Method::GET, "/api/preferences/muted-words", muted_words),
        endpoint(Method::PUT, "/api/preferences/muted-words", set_muted_words).limit(a_minute("muted-words", 30.0)),
        endpoint(Method::PUT, "/api/preferences/conversation", set_conversation)
            .limit(a_minute("conversation-pref", 40.0)),
        endpoint(Method::POST, "/api/settings/game-assists", set_game_assists).limit(WRITE),
        endpoint(Method::PUT, "/api/preferences/keyboard", set_keyboard).limit(WRITE),
        endpoint(Method::GET, "/api/preferences/appearance", appearance),
        endpoint(Method::PUT, "/api/preferences/appearance", set_appearance).limit(a_minute("appearance-prefs", 30.0)),
        endpoint(Method::GET, "/api/preferences/layout", layout),
        endpoint(Method::PUT, "/api/preferences/layout", set_layout).limit(a_minute("layout", 30.0)),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Keyboard {
    single_keys: &'static str,
    /// The keys a shortcut was given, by its id.
    overrides: js::Json,
}

async fn keyboard(ctx: Ctx, (): ()) -> Result<Json<Keyboard>, Fail> {
    let sql = r#"select "singleKeys", overrides from keyboard_preference where "userId" = $1"#;
    let row = ctx.db.one("keyboardPreference.own", sql, &[&ctx.me()?.id]).await?;
    let (mode, overrides) = match &row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => ("on", js::Json::Null),
    };
    Ok(Json(Keyboard {
        single_keys: ["on", "off", "alt"].into_iter().find(|known| *known == mode).unwrap_or("on"),
        overrides: shortcuts(&overrides, &ctx.build.shortcuts),
    }))
}

const MOST_OVERRIDES: usize = 64;

/// `sanitizePrefs`: without shortcuts the site does not have and keys nobody can press or the browser needs.
fn shortcuts(overrides: &js::Json, known: &[String]) -> js::Json {
    let usable = |keys: &js::Json| {
        keys.as_array().is_some_and(|keys| {
            matches!(keys.len(), 1 | 2)
                && keys.iter().all(|key| key.as_str().is_some_and(|key| is_keystroke(key) && !is_reserved(key)))
        })
    };
    let all = overrides.as_object().unwrap_or_default();
    let kept = all.iter().filter(|(id, keys)| known.contains(id) && usable(keys)).take(MOST_OVERRIDES);
    js::Json::Object(kept.cloned().collect())
}

/// `mod+`, `alt+` and `shift+` in this order, each or none, then one character or the name of a key.
fn is_keystroke(spec: &str) -> bool {
    let key = ["mod+", "alt+", "shift+"].iter().fold(spec, |rest, held| rest.strip_prefix(held).unwrap_or(rest));
    let mut chars = key.chars();
    let is_character = match (chars.next(), chars.next()) {
        // One UTF-16 unit, which most emoji are not.
        (Some(one), None) => !js::is_space(one) && one.len_utf16() == 1,
        _ => false,
    };
    let is_name = (2..=16).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && !["mod", "alt", "shift", "control", "ctrl", "meta"].contains(&key);
    js::len(spec) <= 24 && (is_character || is_name)
}

fn is_reserved(spec: &str) -> bool {
    let reserved = ["mod+w", "mod+t", "mod+n", "mod+l", "mod+r", "mod+q", "tab", "escape"];
    reserved.contains(&spec.to_lowercase().as_str())
}

#[derive(Serialize)]
struct Email {
    security: bool,
    announcements: bool,
    product: bool,
    digest: bool,
}

async fn email(ctx: Ctx, (): ()) -> Result<Json<Email>, Fail> {
    let sql = r#"select "emailSecurity", "emailAnnouncements", "emailProduct", "emailDigest"
        from notification_preference where "userId" = $1"#;
    Ok(Json(match ctx.db.one("notificationPreference.email", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Email {
            security: row.try_get(0)?,
            announcements: row.try_get(1)?,
            product: row.try_get(2)?,
            digest: row.try_get(3)?,
        },
        None => Email { security: true, announcements: true, product: false, digest: false },
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notifications {
    /// What of each kind reaches them, and by which way.
    matrix: js::Json,
    quiet_start: Option<i32>,
    quiet_end: Option<i32>,
    tz: Option<String>,
    email_digest: bool,
}

async fn notifications(ctx: Ctx, (): ()) -> Result<Json<Notifications>, Fail> {
    let sql = r#"select matrix, "quietStart", "quietEnd", tz, "emailDigest",
            likes and reposts, comments and mentions, follows, system
        from notification_preference where "userId" = $1"#;
    let Some(row) = ctx.db.one("notificationPreference.matrix", sql, &[&ctx.me()?.id]).await? else {
        let matrix = js::Json::Object(Vec::new());
        return Ok(Json(Notifications { matrix, quiet_start: None, quiet_end: None, tz: None, email_digest: false }));
    };
    let mut matrix = fields(row.try_get(0)?);
    // What was switched off by the older switches is off here too (`foldColumnsIntoMatrix`).
    for (at, category) in ["social", "replies", "follows", "system"].into_iter().enumerate() {
        if !row.try_get::<_, bool>(5 + at)? {
            let ways = matrix.iter().find(|(name, _)| name == category).map(|(_, ways)| ways.clone());
            let mut ways = fields(ways.unwrap_or_default());
            put(&mut ways, "inapp", js::Json::Bool(false));
            put(&mut matrix, category, js::Json::Object(ways));
        }
    }
    Ok(Json(Notifications {
        matrix: js::Json::Object(matrix),
        quiet_start: row.try_get(1)?,
        quiet_end: row.try_get(2)?,
        tz: row.try_get(3)?,
        email_digest: row.try_get(4)?,
    }))
}

fn fields(value: js::Json) -> Vec<(String, js::Json)> {
    if let js::Json::Object(fields) = value { fields } else { Vec::new() }
}

/// `{ ...fields, [name]: value }`.
fn put(fields: &mut Vec<(String, js::Json)>, name: &str, value: js::Json) {
    match fields.iter_mut().find(|(known, _)| known == name) {
        Some((_, known)) => *known = value,
        None => fields.push((name.to_owned(), value)),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameAssists {
    assists: Assists,
    honoured_by: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Assists {
    hold_to_press: bool,
    /// How slow a game may run: 1 is its own speed.
    speed_floor: f64,
    calm_visuals: bool,
    color_safe: bool,
    no_timed_input: bool,
}

async fn assists_of(ctx: &Ctx) -> Result<Assists, Fail> {
    let sql = r#"select "holdToPress", "speedFloorPerMille", "calmVisuals", "colorSafe", "noTimedInput"
        from game_assist_preference where "userId" = $1"#;
    Ok(match ctx.db.one("gameAssistPreference.own", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Assists {
            hold_to_press: row.try_get(0)?,
            speed_floor: (f64::from(row.try_get::<_, i32>(1)?) / 1000.0).clamp(0.5, 1.0),
            calm_visuals: row.try_get(2)?,
            color_safe: row.try_get(3)?,
            no_timed_input: row.try_get(4)?,
        },
        None => Assists {
            hold_to_press: false,
            speed_floor: 1.0,
            calm_visuals: false,
            color_safe: false,
            no_timed_input: false,
        },
    })
}

async fn game_assists(ctx: Ctx, (): ()) -> Result<Json<GameAssists>, Fail> {
    Ok(Json(GameAssists { assists: assists_of(&ctx).await?, honoured_by: ctx.build.assisted_games.clone() }))
}

struct NewAssists {
    hold_to_press: Option<bool>,
    speed_floor: Option<f64>,
    calm_visuals: Option<bool>,
    color_safe: Option<bool>,
    no_timed_input: Option<bool>,
}

impl Input for NewAssists {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let speed = |value: &js::Json| value.as_f64().filter(|speed| (0.5..=1.0).contains(speed)).ok_or(No);
        Ok(NewAssists {
            hold_to_press: fields.maybe("holdToPress", boolean)?,
            speed_floor: fields.maybe("speedFloor", speed)?,
            calm_visuals: fields.maybe("calmVisuals", boolean)?,
            color_safe: fields.maybe("colorSafe", boolean)?,
            no_timed_input: fields.maybe("noTimedInput", boolean)?,
        })
    }
}

async fn set_game_assists(ctx: Ctx, new: NewAssists) -> Result<Json<GameAssists>, Fail> {
    let old = assists_of(&ctx).await?;
    let next = Assists {
        hold_to_press: new.hold_to_press.unwrap_or(old.hold_to_press),
        speed_floor: new.speed_floor.unwrap_or(old.speed_floor),
        calm_visuals: new.calm_visuals.unwrap_or(old.calm_visuals),
        color_safe: new.color_safe.unwrap_or(old.color_safe),
        no_timed_input: new.no_timed_input.unwrap_or(old.no_timed_input),
    };
    let mut row = Upsert::new();
    row.new_only("userId", ctx.me()?.id.clone())
        .set("holdToPress", next.hold_to_press)
        // `Math.round`.
        .set("speedFloorPerMille", (next.speed_floor * 1000.0 + 0.5).floor() as i32)
        .set("calmVisuals", next.calm_visuals)
        .set("colorSafe", next.color_safe)
        .set("noTimedInput", next.no_timed_input)
        .set("updatedAt", At::now());
    row.run(&ctx.db, "gameAssistPreference.save", "game_assist_preference", r#""userId""#, r#""userId""#).await?;
    Ok(Json(GameAssists { assists: next, honoured_by: ctx.build.assisted_games.clone() }))
}

const fn a_minute(name: &'static str, most: f64) -> Limit {
    Limit::new(name, most, 60_000)
}

/// Mutes and channels are kept for a minute by whoever sends a notification. A change drops them.
async fn forget_notification_prefs(ctx: &Ctx, member: &str) {
    ctx.cache.drop_key(&format!("notif-pref:{member}")).await;
}

/// `.strict()`, partial: any of the four.
struct NewEmail([Option<bool>; 4]);

const EMAIL: [(&str, &str); 4] = [
    ("security", "emailSecurity"),
    ("announcements", "emailAnnouncements"),
    ("product", "emailProduct"),
    ("digest", "emailDigest"),
];

impl Input for NewEmail {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&EMAIL.map(|(name, _)| name))?;
        let mut new = [None; 4];
        for (at, (name, _)) in EMAIL.iter().enumerate() {
            new[at] = fields.maybe(name, boolean)?;
        }
        Ok(NewEmail(new))
    }
}

async fn set_email(ctx: Ctx, NewEmail(new): NewEmail) -> Result<Json<Email>, Fail> {
    let me = &ctx.me()?.id;
    let mut row = Upsert::new();
    row.new_only("userId", me.clone());
    for ((_, column), value) in EMAIL.iter().zip(new) {
        if let Some(value) = value {
            row.set(column, value);
        }
    }
    let returning = r#""emailSecurity", "emailAnnouncements", "emailProduct", "emailDigest""#;
    let row = row
        .run(&ctx.db, "notificationPreference.setEmail", "notification_preference", r#""userId""#, returning)
        .await?;
    forget_notification_prefs(&ctx, me).await;
    Ok(Json(Email {
        security: row.try_get(0)?,
        announcements: row.try_get(1)?,
        product: row.try_get(2)?,
        digest: row.try_get(3)?,
    }))
}

const CATEGORIES: [&str; 7] = ["social", "replies", "follows", "economy", "events", "system", "messages"];
const WAYS: [&str; 3] = ["inapp", "push", "email"];
/// The columns of the older switches, and the category of the grid each stands for (`CATEGORY_COLUMNS`).
const COLUMNS: [(&str, &[&str]); 4] = [
    ("social", &["likes", "reposts"]),
    ("replies", &["comments", "mentions"]),
    ("follows", &["follows"]),
    ("system", &["system"]),
];

struct NewNotifications {
    matrix: Option<js::Json>,
    quiet_start: Option<Option<i32>>,
    quiet_end: Option<Option<i32>>,
    tz: Option<Option<String>>,
}

impl Input for NewNotifications {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        // `z.partialRecord`: any of the categories and no other, each with any of the ways.
        let matrix = |value: &js::Json| {
            let categories = value.as_object().ok_or(No)?;
            let mut kept = Vec::new();
            for (category, ways) in categories {
                if !CATEGORIES.contains(&category.as_str()) {
                    return Err(No);
                }
                let ways: Fields<'_> = object(ways)?;
                let mut said = Vec::new();
                for way in WAYS {
                    if let Some(on) = ways.maybe(way, boolean)? {
                        said.push((way.to_owned(), js::Json::Bool(on)));
                    }
                }
                kept.push((category.clone(), js::Json::Object(said)));
            }
            Ok(js::Json::Object(kept))
        };
        let minute = |value: &js::Json| integer(0..=1439)(value).map(|minute| minute as i32);
        Ok(NewNotifications {
            matrix: fields.maybe("matrix", matrix)?,
            quiet_start: fields.nullable("quietStart", minute)?,
            quiet_end: fields.nullable("quietEnd", minute)?,
            tz: fields.nullable("tz", |value| text(0..=40)(value).map(str::to_owned))?,
        })
    }
}

/// Whether a category reaches the inbox (`resolveChannels`): every one does unless it was switched off, but messages.
fn in_app(matrix: &js::Json, category: &str) -> bool {
    matrix
        .get(category)
        .and_then(|ways| ways.get("inapp"))
        .and_then(js::Json::as_bool)
        .unwrap_or(category != "messages")
}

async fn set_notifications(ctx: Ctx, new: NewNotifications) -> Result<Json<Notifications>, Fail> {
    let me = &ctx.me()?.id;
    let mut row = Upsert::new();
    row.new_only("userId", me.clone());
    if let Some(matrix) = new.matrix {
        // The grid's in-app column is what the older switches say (`columnsFromMatrix`).
        for (category, columns) in COLUMNS {
            let on = in_app(&matrix, category);
            for column in columns {
                row.set(column, on);
            }
        }
        row.set("matrix", matrix);
    }
    if let Some(start) = new.quiet_start {
        row.set("quietStart", start);
    }
    if let Some(end) = new.quiet_end {
        row.set("quietEnd", end);
    }
    if let Some(tz) = new.tz {
        row.set("tz", tz);
    }
    let returning = r#"matrix, "quietStart", "quietEnd", tz, "emailDigest""#;
    let table = "notification_preference";
    let row = row.run(&ctx.db, "notificationPreference.setMatrix", table, r#""userId""#, returning).await?;
    forget_notification_prefs(&ctx, me).await;
    Ok(Json(Notifications {
        matrix: row.try_get(0)?,
        quiet_start: row.try_get(1)?,
        quiet_end: row.try_get(2)?,
        tz: row.try_get(3)?,
        email_digest: row.try_get(4)?,
    }))
}

/// The six switches, in the order both answers have them.
const TOGGLES: [&str; 6] = ["likes", "comments", "follows", "mentions", "reposts", "system"];

#[derive(Serialize)]
struct Toggles {
    likes: bool,
    comments: bool,
    follows: bool,
    mentions: bool,
    reposts: bool,
    system: bool,
}

impl Toggles {
    fn read(row: &tokio_postgres::Row) -> Result<Toggles, Fail> {
        Ok(Toggles {
            likes: row.try_get(0)?,
            comments: row.try_get(1)?,
            follows: row.try_get(2)?,
            mentions: row.try_get(3)?,
            reposts: row.try_get(4)?,
            system: row.try_get(5)?,
        })
    }

    fn is_on(&self, column: &str) -> bool {
        match column {
            "likes" => self.likes,
            "comments" => self.comments,
            "follows" => self.follows,
            "mentions" => self.mentions,
            "reposts" => self.reposts,
            _ => self.system,
        }
    }
}

async fn toggles(ctx: Ctx, (): ()) -> Result<Json<Toggles>, Fail> {
    let sql = r#"select likes, comments, follows, mentions, reposts, system from notification_preference
        where "userId" = $1"#;
    Ok(Json(match ctx.db.one("notificationPreference.toggles", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Toggles::read(&row)?,
        None => Toggles { likes: true, comments: true, follows: true, mentions: true, reposts: true, system: true },
    }))
}

struct NewToggles([Option<bool>; 6]);

impl Input for NewToggles {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let mut new = [None; 6];
        for (at, name) in TOGGLES.iter().enumerate() {
            new[at] = fields.maybe(name, boolean)?;
        }
        Ok(NewToggles(new))
    }
}

async fn set_toggles(ctx: Ctx, NewToggles(new): NewToggles) -> Result<Json<Toggles>, Fail> {
    let me = &ctx.me()?.id;
    let mut row = Upsert::new();
    row.new_only("userId", me.clone());
    for (column, value) in TOGGLES.iter().zip(new) {
        if let Some(value) = value {
            row.set(column, value);
        }
    }
    let returning = "likes, comments, follows, mentions, reposts, system, matrix";
    let table = "notification_preference";
    let row = row.run(&ctx.db, "notificationPreference.setToggles", table, r#""userId""#, returning).await?;
    let now = Toggles::read(&row)?;
    // The grid follows, so the two never disagree (`matrixFromColumns`).
    let mut matrix = fields(row.try_get(6)?);
    for (category, columns) in COLUMNS {
        let ways = matrix.iter().find(|(name, _)| name == category).map(|(_, ways)| ways.clone());
        let mut ways = fields(ways.unwrap_or_default());
        put(&mut ways, "inapp", js::Json::Bool(columns.iter().all(|column| now.is_on(column))));
        put(&mut matrix, category, js::Json::Object(ways));
    }
    let sql = r#"update notification_preference set matrix = $2 where "userId" = $1 returning "userId""#;
    ctx.db.one("notificationPreference.followToggles", sql, &[me, &js::Json::Object(matrix)]).await?;
    forget_notification_prefs(&ctx, me).await;
    Ok(Json(now))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Presence {
    presence_visibility: String,
    presence_detail: bool,
}

async fn presence(ctx: Ctx, (): ()) -> Result<Json<Presence>, Fail> {
    let sql = r#"select "presenceVisibility", "presenceDetail" from user_profile where "userId" = $1"#;
    Ok(Json(match ctx.db.one("userProfile.presence", sql, &[&ctx.me()?.id]).await? {
        Some(row) => Presence { presence_visibility: row.try_get(0)?, presence_detail: row.try_get(1)? },
        None => Presence { presence_visibility: "mutuals".to_owned(), presence_detail: true },
    }))
}

struct NewPresence(Option<&'static str>, Option<bool>);

impl Input for NewPresence {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewPresence(
            fields.maybe("presenceVisibility", one_of(&["mutuals", "followers", "nobody"]))?,
            fields.maybe("presenceDetail", boolean)?,
        ))
    }
}

/// A member's row in `user_profile`, made if it is not there.
pub(super) fn profile_row(member: &str) -> Upsert {
    let mut row = Upsert::new();
    row.new_only("id", cuid()).new_only("userId", member.to_owned()).set("updatedAt", At::now());
    row
}

async fn set_presence(ctx: Ctx, NewPresence(visibility, detail): NewPresence) -> Result<Json<Presence>, Fail> {
    let mut row = profile_row(&ctx.me()?.id);
    if let Some(visibility) = visibility {
        row.set("presenceVisibility", visibility);
    }
    if let Some(detail) = detail {
        row.set("presenceDetail", detail);
    }
    let returning = r#""presenceVisibility", "presenceDetail""#;
    let row = row.run(&ctx.db, "userProfile.setPresence", "user_profile", r#""userId""#, returning).await?;
    Ok(Json(Presence { presence_visibility: row.try_get(0)?, presence_detail: row.try_get(1)? }))
}

#[derive(Serialize)]
struct MutedWords {
    words: Vec<String>,
    /// When a word stops muting, by the word.
    expiries: js::Json,
}

/// How far ahead a word may end (`MAX_MUTE_MS`).
const MOST_MUTE: i64 = 366 * js::DAY;

/// `cleanExpiries`: the ends of the listed words, those still ahead and none too far, as JavaScript orders the keys.
fn ends_of(words: &[String], end: impl Fn(&str) -> Option<f64>, now: f64) -> Result<js::Json, Fail> {
    let ends = words.iter().filter_map(|word| {
        let at = end(word).filter(|at| *at > now)?;
        Some((word.clone(), js::Json::Number(at.min(now + MOST_MUTE as f64))))
    });
    let written = js::stringify(&js::Json::Object(ends.collect()))?;
    js::Json::parse(&written).ok_or_else(|| Fail::broke("JSON that cannot be read back"))
}

async fn muted_words(ctx: Ctx, (): ()) -> Result<Json<MutedWords>, Fail> {
    let sql = r#"select "mutedWords", "mutedWordExpiries" from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.ownMutedWords", sql, &[&ctx.me()?.id]).await?;
    let (words, ends): (Vec<String>, js::Json) = match &row {
        Some(row) => (row.try_get::<_, Option<_>>(0)?.unwrap_or_default(), row.try_get(1)?),
        None => (Vec::new(), js::Json::Null),
    };
    let now = At::now().0 as f64;
    let end = |word: &str| ends.get(word).and_then(js::Json::as_f64);
    let words: Vec<String> = words.into_iter().filter(|word| end(word).is_none_or(|end| end > now)).collect();
    let expiries = ends_of(&words, end, now)?;
    Ok(Json(MutedWords { words, expiries }))
}

struct NewMutedWords {
    words: Vec<String>,
    ends: Vec<(String, f64)>,
}

/// A word as it is kept: trimmed, in lower case, and not too long.
fn muted_word(raw: &str) -> String {
    let lower = js::trim(raw).to_lowercase();
    js::head(&lower, 50).to_owned()
}

impl Input for NewMutedWords {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let words = fields.must("words", array(0..=400, text(0..=usize::MAX)))?;
        let ends = |value: &js::Json| {
            let ends = value.as_object().ok_or(No)?.iter();
            ends.map(|(word, at)| Ok((muted_word(word), at.as_f64().filter(|at| at.is_finite()).ok_or(No)?)))
                .collect::<Result<Vec<_>, No>>()
        };
        let ends = fields.maybe("expiries", ends)?.unwrap_or_default();
        let mut listed: Vec<String> = Vec::new();
        for word in words.into_iter().map(muted_word) {
            if !word.is_empty() && !listed.contains(&word) {
                listed.push(word);
            }
            if listed.len() >= 100 {
                break;
            }
        }
        Ok(NewMutedWords { words: listed, ends })
    }
}

async fn set_muted_words(ctx: Ctx, new: NewMutedWords) -> Result<Json<MutedWords>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now().0 as f64;
    // The last of two spellings of a word wins.
    let end = |word: &str| new.ends.iter().rev().find(|(known, _)| known == word).map(|(_, at)| *at);
    let words: Vec<String> = new.words.iter().filter(|word| end(word).is_none_or(|end| end > now)).cloned().collect();
    let expiries = ends_of(&words, end, now)?;
    let mut row = profile_row(me);
    row.set("mutedWords", words.clone()).set("mutedWordExpiries", expiries.clone());
    row.run(&ctx.db, "userProfile.setMutedWords", "user_profile", r#""userId""#, r#""userId""#).await?;
    // The feed keeps this list.
    ctx.cache.drop_key(&format!("muted-words:{me}")).await;
    Ok(Json(MutedWords { words, expiries }))
}

/// `scopeKey`: a kind of conversation and an id.
fn scope_key(value: &str) -> Option<String> {
    (js::points(value) <= 80 && chats::is_scope_key(value)).then(|| value.to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Conversation {
    scope_key: String,
    mute_until: Option<At>,
    mentions_only: bool,
    pinned: bool,
    mode: &'static str,
}

const CONVERSATION: &str = r#""muteUntil", "mentionsOnly", pinned"#;

impl Conversation {
    fn of(scope_key: String, row: Option<&tokio_postgres::Row>) -> Result<Conversation, Fail> {
        let (mute_until, mentions_only, pinned): (Option<At>, bool, bool) = match row {
            Some(row) => (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?),
            None => (None, false, false),
        };
        let mode = match mute_until {
            Some(until) if until > At::now() => "none",
            _ if mentions_only => "mentions",
            _ => "all",
        };
        Ok(Conversation { scope_key, mute_until, mentions_only, pinned, mode })
    }
}

struct NewConversation {
    scope: String,
    mute_until: Option<Option<At>>,
    mentions_only: Option<bool>,
    pinned: Option<bool>,
}

impl Input for NewConversation {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let moment = |value: &js::Json| {
            value.as_str().filter(|text| super::saves::is_datetime(text)).and_then(At::parse).ok_or(No)
        };
        Ok(NewConversation {
            scope: fields.must("scopeKey", |value| value.as_str().and_then(scope_key).ok_or(No))?,
            mute_until: fields.nullable("muteUntil", moment)?,
            mentions_only: fields.maybe("mentionsOnly", boolean)?,
            pinned: fields.maybe("pinned", boolean)?,
        })
    }
}

/// `setConversationPref`: what was said, and nothing else.
async fn save_conversation(ctx: &Ctx, scope: String, new: &NewConversation) -> Result<Conversation, Fail> {
    let mut row = Upsert::new();
    row.new_only("userId", ctx.me()?.id.clone()).new_only("scopeKey", scope.clone()).set("updatedAt", At::now());
    if let Some(until) = new.mute_until {
        row.set("muteUntil", until);
    }
    if let Some(only) = new.mentions_only {
        row.set("mentionsOnly", only);
    }
    if let Some(pinned) = new.pinned {
        row.set("pinned", pinned);
    }
    let key = r#""userId", "scopeKey""#;
    let row = row.run(&ctx.db, "conversationPref.save", "conversation_pref", key, CONVERSATION).await?;
    Conversation::of(scope, Some(&row))
}

/// How many conversations can be pinned (`CONVERSATION_PIN_LIMIT`).
const MOST_PINS: usize = 5;

#[derive(Serialize)]
struct PinLimit {
    error: String,
    code: &'static str,
    max: usize,
}

/// `setPinned`: pinning needs the member to be in the direct conversation and fewer than five pinned, counted under a
/// lock. None when it was refused for not being theirs.
async fn set_pinned(ctx: &Ctx, chat: &str, pinned: bool) -> Result<Result<Conversation, Reply>, Fail> {
    let me = &ctx.me()?.id;
    let scope = format!("dm:{chat}");
    if !pinned {
        let sql = r#"update conversation_pref set pinned = false, "updatedAt" = $3
            where "userId" = $1 and "scopeKey" = $2 returning "userId""#;
        ctx.db.all("conversationPref.unpin", sql, &[me, &scope, &At::now()]).await?;
        let sql = r#"select "muteUntil", "mentionsOnly", pinned from conversation_pref
            where "userId" = $1 and "scopeKey" = $2"#;
        let row = ctx.db.one("conversationPref.own", sql, &[me, &scope]).await?;
        return Ok(Ok(Conversation::of(scope, row.as_ref())?));
    }
    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("conversationPref.lockPins", lock, &[&format!("conversation-pins:{me}")]).await?;
    let held = r#"select "scopeKey" from conversation_pref
        where "userId" = $1 and pinned and "scopeKey" like 'dm:%' limit 50"#;
    let mut ids = vec![chat.to_owned()];
    for row in tx.all("conversationPref.pins", held, &[me]).await? {
        let key: String = row.try_get(0)?;
        ids.extend(key.strip_prefix("dm:").filter(|id| !id.is_empty()).map(str::to_owned));
    }
    let held = ids.split_off(1);
    // Those of them the member is still in and may see, and not the one with themselves.
    let mut wanted = held.clone();
    wanted.push(chat.to_owned());
    let mut sql = crate::db::Sql::new("select c.id from chat c where c.id = any(");
    let (wanted, own) = (sql.arg(wanted), sql.arg(chats::own_key(me)));
    sql.push(&format!(r#"{wanted}) and c."dmKey" <> {own} and "#));
    chats::inbox(&mut sql, "c", me);
    let live = tx.run("chat.pinnable", &sql).await?;
    let live: Vec<String> = live.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    if !live.iter().any(|id| id == chat) {
        return Ok(Err(Reply::code(400, "INVALID_INPUT", "Check the form and try again")));
    }
    let (kept, stale): (Vec<String>, Vec<String>) = held.into_iter().partition(|id| live.contains(id));
    if !stale.is_empty() {
        let stale: Vec<String> = stale.iter().map(|id| format!("dm:{id}")).collect();
        let sql = r#"update conversation_pref set pinned = false, "updatedAt" = $3
            where "userId" = $1 and "scopeKey" = any($2) returning "userId""#;
        tx.all("conversationPref.unpinStale", sql, &[me, &stale, &At::now()]).await?;
    }
    if !kept.iter().any(|id| id == chat) && kept.len() >= MOST_PINS {
        // Node's transaction returns here and commits, the cleared pins with it.
        tx.commit().await?;
        let error = format!("You can pin up to {MOST_PINS} conversations. Unpin one first");
        let body = PinLimit { error, code: "CONVERSATION_PIN_LIMIT", max: MOST_PINS };
        return Ok(Err(Reply::json(&body)?.status(http::StatusCode::CONFLICT)));
    }
    let sql = r#"insert into conversation_pref ("userId", "scopeKey", pinned, "updatedAt") values ($1, $2, true, $3)
        on conflict ("userId", "scopeKey") do update set pinned = true, "updatedAt" = $3
        returning "muteUntil", "mentionsOnly", pinned"#;
    let row = tx.one("conversationPref.pin", sql, &[me, &scope, &At::now()]).await?;
    tx.commit().await?;
    Ok(Ok(Conversation::of(scope, row.as_ref())?))
}

async fn set_conversation(ctx: Ctx, mut new: NewConversation) -> Result<Reply, Fail> {
    let scope = new.scope.clone();
    let Some(pinned) = new.pinned else { return Reply::json(&save_conversation(&ctx, scope, &new).await?) };
    let chat = scope.strip_prefix("dm:").filter(|id| !id.is_empty());
    let mut view = None;
    match chat {
        None if pinned => return Ok(Reply::code(400, "INVALID_INPUT", "Check the form and try again")),
        None => {}
        Some(chat) => match set_pinned(&ctx, chat, pinned).await? {
            Ok(done) => view = Some(done),
            Err(refused) => return Ok(refused),
        },
    }
    // What else was said is saved beside the pin. A pin of what cannot be pinned is saved as it came.
    let others = new.mute_until.is_some() || new.mentions_only.is_some();
    match view {
        Some(view) if !others => Reply::json(&view),
        _ => {
            if others {
                new.pinned = None;
            }
            Reply::json(&save_conversation(&ctx, scope, &new).await?)
        }
    }
}

/// The member's own row of a table that has one for each.
fn own_key(ctx: &Ctx) -> Result<[Column; 1], Fail> {
    Ok([("userId", Val::text(&ctx.me()?.id))])
}

struct NewKeyboard {
    single_keys: &'static str,
    overrides: Vec<(String, Vec<String>)>,
}

impl Input for NewKeyboard {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let single_keys = fields.must("singleKeys", one_of(&["on", "off", "alt"]))?;
        let mut overrides = Vec::new();
        for (id, keys) in fields.must("overrides", |value| value.as_object().ok_or(No))? {
            // Zod leaves this one out of a record.
            if id == "__proto__" {
                continue;
            }
            let keys =
                array(1..=2, |key| key.as_str().filter(|key| is_keystroke(key)).map(str::to_owned).ok_or(No))(keys)?;
            if js::points(id) > 64 {
                return Err(Invalid::Body);
            }
            overrides.push((id.clone(), keys));
        }
        if overrides.len() > MOST_OVERRIDES {
            return Err(Invalid::Body);
        }
        Ok(NewKeyboard { single_keys, overrides })
    }
}

/// `validateOverrides`: each is a shortcut of the site, none takes a key the browser needs, and none meets another one
/// that is heard in the same place.
fn are_usable(overrides: &[(String, Vec<String>)], keymap: &[Shortcut]) -> bool {
    /// A keystroke in one spelling (`normalize` in `lib/shortcuts/registry.ts`).
    fn canonical(spec: &str) -> String {
        let lower = js::trim(spec).to_lowercase();
        if lower == "+" {
            return lower;
        }
        let mut parts: Vec<&str> = lower.split('+').collect();
        let key = parts.pop().filter(|key| !key.is_empty()).unwrap_or("+");
        let held: String = ["mod", "alt", "shift"]
            .into_iter()
            .filter(|held| parts.contains(held))
            .map(|held| format!("{held}+"))
            .collect();
        held + key
    }
    let applied: Vec<(&str, Vec<String>, &str)> = keymap
        .iter()
        .map(|shortcut| {
            let own = overrides.iter().find(|(id, _)| *id == shortcut.id);
            let keys = own.map_or(&shortcut.keys, |(_, keys)| keys);
            (shortcut.id.as_str(), keys.iter().map(|key| canonical(key)).collect(), shortcut.scope.as_str())
        })
        .collect();
    overrides.iter().all(|(id, keys)| {
        let Some((_, own, scope)) = applied.iter().find(|(known, ..)| known == id) else { return false };
        // The command palette is one key.
        (id != "site.palette" || keys.len() == 1)
            && !keys.iter().any(|key| is_reserved(&canonical(key)))
            && !applied.iter().any(|(other, theirs, place)| {
                other != id
                    && (scope == place || *scope == "global" || *place == "global")
                    && (own.starts_with(theirs) || theirs.starts_with(own))
            })
    })
}

async fn set_keyboard(ctx: Ctx, new: NewKeyboard) -> Result<Json<Keyboard>, Fail> {
    if !are_usable(&new.overrides, &ctx.build.keymap) {
        return Err(Reply::error(400, "Invalid input").into());
    }
    let strings = |keys: Vec<String>| js::Json::Array(keys.into_iter().map(js::Json::String).collect());
    let overrides = js::Json::Object(new.overrides.into_iter().map(|(id, keys)| (id, strings(keys))).collect());
    let row = upsert::Upsert {
        table: "keyboard_preference",
        key: &own_key(&ctx)?,
        create_only: &[],
        set: &[("singleKeys", Val::text(new.single_keys)), ("overrides", Val::Json(overrides))],
        updated_at: true,
        returning: r#""singleKeys", overrides"#,
    }
    .run(&ctx.db, "keyboardPreference.upsert")
    .await?;
    let mode: &str = row.try_get(0)?;
    Ok(Json(Keyboard {
        single_keys: ["on", "off", "alt"].into_iter().find(|known| *known == mode).unwrap_or("on"),
        overrides: shortcuts(&row.try_get(1)?, &ctx.build.shortcuts),
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Appearance {
    style: Option<String>,
    font_scale: Option<i32>,
    density: Option<String>,
    readable_font: bool,
    color_vision: Option<String>,
    jelly_motion: Option<String>,
    font_main: Option<String>,
    font_reading: Option<String>,
    font_mono: Option<String>,
    updated_at: Option<At>,
}

const APPEARANCE: &str = r#"style, "fontScale", density, "readableFont", "colorVision", "jellyMotion", "fontMain",
    "fontReading", "fontMono", "updatedAt""#;

impl Appearance {
    fn read(row: &Row) -> Result<Appearance, Fail> {
        Ok(Appearance {
            style: row.try_get(0)?,
            font_scale: row.try_get(1)?,
            density: row.try_get(2)?,
            readable_font: row.try_get(3)?,
            color_vision: row.try_get(4)?,
            jelly_motion: row.try_get(5)?,
            font_main: row.try_get(6)?,
            font_reading: row.try_get(7)?,
            font_mono: row.try_get(8)?,
            updated_at: row.try_get(9)?,
        })
    }
}

async fn appearance(ctx: Ctx, (): ()) -> Result<Json<Appearance>, Fail> {
    let sql = format!(r#"select {APPEARANCE} from appearance_preference where "userId" = $1"#);
    let row = ctx.db.one("appearancePreference.own", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(match row {
        Some(row) => Appearance::read(&row)?,
        None => Appearance {
            style: None,
            font_scale: None,
            density: None,
            readable_font: false,
            color_vision: None,
            jelly_motion: None,
            font_main: None,
            font_reading: None,
            font_mono: None,
            updated_at: None,
        },
    }))
}

struct NewAppearance(Vec<Column>);

impl Input for NewAppearance {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let mut set = Vec::new();
        let chosen = |name: &str, allowed: &dyn Fn(&str) -> bool| -> Result<Option<Option<String>>, No> {
            fields.nullable(name, |value| value.as_str().filter(|value| allowed(value)).map(str::to_owned).ok_or(No))
        };
        if let Some(style) = chosen("style", &|style| ["default", "graphite"].contains(&style))? {
            set.push(("style", Val::Text(style)));
        }
        let scale = fields.nullable("fontScale", |value| {
            let value = value.as_f64().ok_or(No)?;
            [875, 1000, 1125, 1250].into_iter().find(|known| f64::from(*known) == value).ok_or(No)
        })?;
        if let Some(scale) = scale {
            set.push(("fontScale", Val::Int(scale)));
        }
        if let Some(density) = chosen("density", &|density| ["cozy", "compact"].contains(&density))? {
            set.push(("density", Val::Text(density)));
        }
        if let Some(readable) = fields.maybe("readableFont", boolean)? {
            set.push(("readableFont", Val::Bool(readable)));
        }
        let visions = ["none", "deuteranopia", "protanopia", "tritanopia"];
        if let Some(vision) = chosen("colorVision", &|vision| visions.contains(&vision))? {
            set.push(("colorVision", Val::Text(vision.filter(|vision| vision != "none"))));
        }
        if let Some(motion) = chosen("jellyMotion", &|motion| ["lively", "still"].contains(&motion))? {
            set.push(("jellyMotion", Val::Text(motion)));
        }
        // Retired: older pages still send it.
        chosen("flyover", &|flyover| ["on", "off"].contains(&flyover))?;
        if let Some(face) = chosen("fontMain", &|face| TEXT_FACES.contains(&face))? {
            set.push(("fontMain", Val::Text(face)));
        }
        if let Some(face) = chosen("fontReading", &|face| face == "same" || TEXT_FACES.contains(&face))? {
            set.push(("fontReading", Val::Text(face)));
        }
        if let Some(face) = chosen("fontMono", &|face| MONO_FACES.contains(&face))? {
            set.push(("fontMono", Val::Text(face)));
        }
        Ok(NewAppearance(set))
    }
}

async fn set_appearance(ctx: Ctx, NewAppearance(mut set): NewAppearance) -> Result<Json<Appearance>, Fail> {
    // What older pages left in the retired colours goes with any save.
    set.extend([("accent", Val::Text(None)), ("customAccent", Val::Text(None))]);
    let row = upsert::Upsert {
        table: "appearance_preference",
        key: &own_key(&ctx)?,
        create_only: &[],
        set: &set,
        updated_at: true,
        returning: APPEARANCE,
    }
    .run(&ctx.db, "appearancePreference.upsert")
    .await?;
    ctx.cache.drop_key(&format!("appearance:seed:{}", ctx.me()?.id)).await;
    Ok(Json(Appearance::read(&row)?))
}

const WIDGETS: [&str; 8] = ["arcade", "streak", "continue", "friends", "ladder", "livenow", "events", "wallet"];

/// All of them but the wallet: the desktop's own column.
const DEFAULT_STACK: usize = 7;

/// Every place but the feed, and but those that are only there once pinned.
fn hideable() -> &'static [&'static str] {
    &PLACES[1..PLACES.len() - 1]
}

fn is_slug(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn strings(values: Vec<String>) -> js::Json {
    js::Json::Array(values.into_iter().map(js::Json::String).collect())
}

/// The texts of a list that are allowed, each once.
fn known_of<'a>(value: Option<&'a js::Json>, allowed: &[&str]) -> Vec<&'a str> {
    let mut kept: Vec<&str> = Vec::new();
    for item in value.and_then(js::Json::as_array).unwrap_or_default().iter().filter_map(js::Json::as_str) {
        if allowed.contains(&item) && !kept.contains(&item) {
            kept.push(item);
        }
    }
    kept
}

/// `parseSidebarPref`.
fn sidebar(raw: &js::Json) -> Result<js::Json, Fail> {
    let owned = |items: Vec<&str>| strings(items.into_iter().map(str::to_owned).collect());
    let pinned = known_of(raw.get("pinned"), &PLACES);
    let mut hidden = known_of(raw.get("hidden"), hideable());
    hidden.retain(|place| !pinned.contains(place));
    let order = known_of(raw.get("order"), &PLACES);
    let mut kept = vec![
        ("pinned".to_owned(), owned(pinned)),
        ("hidden".to_owned(), owned(hidden)),
        ("order".to_owned(), owned(order)),
    ];
    let mut segments = Vec::new();
    let (mut placed, mut ids): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for entry in raw.get("segments").and_then(js::Json::as_array).unwrap_or_default().iter().take(12) {
        if entry.as_object().is_none() && entry.as_array().is_none() {
            continue;
        }
        let asked = entry.get("id").and_then(js::Json::as_str);
        let id = match asked.filter(|id| is_slug(id, 24) && !ids.iter().any(|known| known == id)) {
            Some(id) => id.to_owned(),
            None => {
                let mut n = segments.len();
                while ids.contains(&format!("g{n}")) {
                    n += 1;
                }
                format!("g{n}")
            }
        };
        ids.push(id.clone());
        let mut items = Vec::new();
        for item in entry.get("items").and_then(js::Json::as_array).unwrap_or_default() {
            let Some(item) = item.as_str() else { continue };
            if PLACES.contains(&item) && !placed.iter().any(|known| known == item) {
                placed.push(item.to_owned());
                items.push(item.to_owned());
            }
        }
        let name = entry.get("name").and_then(js::Json::as_str).map(js::one_line).unwrap_or_default();
        segments.push(js::Json::Object(vec![
            ("id".to_owned(), js::Json::String(id)),
            ("name".to_owned(), js::Json::String(js::head(&name, 32).to_owned())),
            ("items".to_owned(), strings(items)),
        ]));
    }
    if !segments.is_empty() {
        kept.push(("segments".to_owned(), js::Json::Array(segments)));
    }
    Ok(js::Json::Object(kept))
}

fn widget(kind: &str, collapsed: bool) -> js::Json {
    let mut item = vec![("kind".to_owned(), js::Json::String(kind.to_owned()))];
    if collapsed {
        item.push(("collapsed".to_owned(), js::Json::Bool(true)));
    }
    js::Json::Object(item)
}

/// `parseHomeStack`.
fn home_stack(raw: &js::Json) -> js::Json {
    let mut kept = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for entry in raw.as_array().unwrap_or_default() {
        let kind = entry.as_str().or_else(|| entry.get("kind")?.as_str());
        let Some(kind) = kind.filter(|kind| WIDGETS.contains(kind) && !seen.contains(kind)) else { continue };
        seen.push(kind);
        kept.push(widget(kind, entry.get("collapsed").and_then(js::Json::as_bool) == Some(true)));
    }
    if kept.is_empty() {
        kept = WIDGETS[..DEFAULT_STACK].iter().map(|kind| widget(kind, false)).collect();
    }
    js::Json::Array(kept)
}

/// `parseToolPins`: tools there are, once each. A pin on a tool that was folded into another goes to that one.
fn tool_pins<'a>(stored: impl Iterator<Item = &'a str>, tools: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for pin in stored {
        let pin = if pin == "image" { "compress" } else { pin };
        if tools.iter().any(|tool| tool == pin) && !kept.iter().any(|known| known == pin) {
            kept.push(pin.to_owned());
        }
    }
    kept
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    sidebar: js::Json,
    home_stack: js::Json,
    tool_pins: Vec<String>,
}

/// A stored row, or none, as the page applies it (`applied`).
fn applied(row: Option<&Row>, tools: &[String]) -> Result<Layout, Fail> {
    let (side, stack, pins): (js::Json, js::Json, js::Json) = match row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?),
        None => (js::Json::Null, js::Json::Null, js::Json::Null),
    };
    // By shape first, at most 64 of them, and then by what there is (`parseToolPinIds`).
    let mut shaped: Vec<&str> = Vec::new();
    for pin in pins.as_array().unwrap_or_default().iter().filter_map(js::Json::as_str) {
        if shaped.len() < 64 && is_slug(pin, 40) && !shaped.contains(&pin) {
            shaped.push(pin);
        }
    }
    Ok(Layout {
        sidebar: sidebar(&side)?,
        home_stack: home_stack(&stack),
        tool_pins: tool_pins(shaped.into_iter(), tools),
    })
}

async fn layout(ctx: Ctx, (): ()) -> Result<Json<Layout>, Fail> {
    let sql = r#"select sidebar, "homeStack", "toolPins" from layout_preference where "userId" = $1"#;
    let row = ctx.db.one("layoutPreference.own", sql, &[&ctx.me()?.id]).await?;
    Ok(Json(applied(row.as_ref(), &ctx.build.tools)?))
}

struct NewLayout {
    sidebar: Option<js::Json>,
    home_stack: Option<js::Json>,
    tool_pins: Option<Vec<String>>,
}

/// A list of places, no longer than there are.
fn places<'a>(allowed: &'static [&'static str]) -> impl Fn(&'a js::Json) -> Result<js::Json, No> {
    move |value| {
        let kept = array(0..=allowed.len(), |item| {
            item.as_str().filter(|item| allowed.contains(item)).map(str::to_owned).ok_or(No)
        })(value)?;
        Ok(strings(kept))
    }
}

fn new_segment(value: &js::Json) -> Result<js::Json, No> {
    let fields = object(value)?;
    let id = fields.must("id", |id| id.as_str().filter(|id| is_slug(id, 24)).ok_or(No))?;
    let name = fields.must("name", text(0..=32))?;
    Ok(js::Json::Object(vec![
        ("id".to_owned(), js::Json::String(id.to_owned())),
        ("name".to_owned(), js::Json::String(name.to_owned())),
        ("items".to_owned(), fields.must("items", places(&PLACES))?),
    ]))
}

fn new_sidebar(value: &js::Json) -> Result<js::Json, No> {
    let fields: Fields<'_> = object(value)?;
    let mut kept = Vec::new();
    for (name, allowed) in [("pinned", &PLACES[..]), ("hidden", hideable()), ("order", &PLACES[..])] {
        if let Some(list) = fields.maybe(name, places(allowed))? {
            kept.push((name.to_owned(), list));
        }
    }
    if let Some(segments) = fields.maybe("segments", array(0..=12, new_segment))? {
        kept.push(("segments".to_owned(), js::Json::Array(segments)));
    }
    Ok(js::Json::Object(kept))
}

impl Input for NewLayout {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let stack = fields.maybe(
            "homeStack",
            array(0..=WIDGETS.len(), |item| {
                let item = object(item)?;
                let kind = item.must("kind", |kind| kind.as_str().filter(|kind| WIDGETS.contains(kind)).ok_or(No))?;
                let mut kept = vec![("kind".to_owned(), js::Json::String(kind.to_owned()))];
                if let Some(collapsed) = item.maybe("collapsed", boolean)? {
                    kept.push(("collapsed".to_owned(), js::Json::Bool(collapsed)));
                }
                Ok(js::Json::Object(kept))
            }),
        )?;
        let pins = fields.maybe(
            "toolPins",
            array(0..=64, |pin| pin.as_str().filter(|pin| is_slug(pin, 40)).map(str::to_owned).ok_or(No)),
        )?;
        Ok(NewLayout {
            sidebar: fields.maybe("sidebar", new_sidebar)?,
            home_stack: stack.map(js::Json::Array),
            tool_pins: pins,
        })
    }
}

async fn set_layout(ctx: Ctx, new: NewLayout) -> Result<Json<Layout>, Fail> {
    let mut set = Vec::new();
    set.extend(new.sidebar.map(|value| ("sidebar", Val::Json(value))));
    set.extend(new.home_stack.map(|value| ("homeStack", Val::Json(value))));
    let pins = new.tool_pins.map(|pins| strings(tool_pins(pins.iter().map(String::as_str), &ctx.build.tools)));
    set.extend(pins.map(|value| ("toolPins", Val::Json(value))));
    let row = upsert::Upsert {
        table: "layout_preference",
        key: &own_key(&ctx)?,
        create_only: &[],
        set: &set,
        updated_at: true,
        returning: r#"sidebar, "homeStack", "toolPins""#,
    }
    .run(&ctx.db, "layoutPreference.upsert")
    .await?;
    ctx.cache.drop_key(&format!("layout:seed:{}", ctx.me()?.id)).await;
    Ok(Json(applied(Some(&row), &ctx.build.tools)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_keys_that_can_be_pressed() {
        for good in ["a", "?", "+", "K", "é", "mod+k", "mod++", "mod+alt+shift+arrowup", "enter", "f12", "shift+escape"]
        {
            assert!(is_keystroke(good) && !is_reserved(good), "{good}");
        }
        for bad in ["", " ", "ab c", "alt+mod+k", "mod+", "mod", "ctrl", "mod+meta", "Enter", "1a", "👍", "\u{a0}"] {
            assert!(!is_keystroke(bad), "{bad}");
        }
        assert!(is_reserved("mod+W") && is_reserved("tab") && !is_reserved("mod+shift+w"));
    }

    #[test]
    fn only_shortcuts_the_site_has_are_kept() {
        let stored = r#"{"a":["g","h"],"x":["b"],"b":["mod+w"],"c":["1","2","3"],"d":[],"e":"g","f":["k"]}"#;
        let known = ["a", "b", "c", "d", "e", "f"].map(str::to_owned);
        let kept = shortcuts(&js::Json::parse(stored.as_bytes()).unwrap(), &known);
        assert_eq!(kept, js::Json::parse(br#"{"a":["g","h"],"f":["k"]}"#).unwrap());
    }
}
