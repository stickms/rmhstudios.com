//! In-app notifications: `lib/notifications.server.ts` and the gateway of `lib/notify/dispatch.server.ts`.
//!
//! A notification never fails what it tells of, so these take the `App` and not the endpoint's transaction: **call them
//! after `commit`**. Node does the same; a failed insert inside a transaction would take the action with it.
//!
//! ```ignore
//! notify::create(&ctx, &Notice {
//!     actor: Some(&me.id),
//!     entity: Some(("rmhark", &post)),
//!     preview: Preview::Text(&text),
//!     link: Some(&link),
//!     dedupe_unread: true,
//!     ..Notice::new(&author, Type::Like)
//! })
//! .await;
//! ```

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::{App, visible};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Like,
    Comment,
    Reply,
    Follow,
    Mention,
    Repost,
    System,
}

impl Type {
    pub fn name(self) -> &'static str {
        match self {
            Type::Like => "LIKE",
            Type::Comment => "COMMENT",
            Type::Reply => "REPLY",
            Type::Follow => "FOLLOW",
            Type::Mention => "MENTION",
            Type::Repost => "REPOST",
            Type::System => "SYSTEM",
        }
    }

    /// The title of the push that mirrors it (`pushTitleFor`).
    pub fn push_title(self) -> &'static str {
        match self {
            Type::Like => "New like",
            Type::Comment => "New comment",
            Type::Reply => "New reply",
            Type::Follow => "New follower",
            Type::Mention => "You were mentioned",
            Type::Repost => "New repost",
            Type::System => "RMH Studios",
        }
    }

    /// The row of the settings grid it belongs to (`TYPE_CATEGORY`).
    pub fn category(self) -> Category {
        match self {
            Type::Like | Type::Repost => Category::Social,
            Type::Comment | Type::Reply | Type::Mention => Category::Replies,
            Type::Follow => Category::Follows,
            Type::System => Category::System,
        }
    }

    /// Whether its action can be undone, so a redo writes the row again but must not push again.
    fn retractable(self) -> bool {
        matches!(self, Type::Like | Type::Follow | Type::Repost)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Social,
    Replies,
    Follows,
    Economy,
    Events,
    System,
    Messages,
}

#[derive(Clone, Copy, Debug)]
pub struct Channels {
    pub inapp: bool,
    pub push: bool,
    pub email: bool,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::Social => "social",
            Category::Replies => "replies",
            Category::Follows => "follows",
            Category::Economy => "economy",
            Category::Events => "events",
            Category::System => "system",
            Category::Messages => "messages",
        }
    }

    /// `resolveChannels`: what the member chose over what is chosen for them.
    pub fn channels(self, matrix: Option<&Json>) -> Channels {
        let base = match self {
            Category::System => Channels { inapp: true, push: true, email: true },
            // A direct message makes a push and no inbox row: the list of conversations is the inbox.
            Category::Messages => Channels { inapp: false, push: true, email: false },
            _ => Channels { inapp: true, push: true, email: false },
        };
        let chosen = matrix.and_then(|matrix| matrix.get(self.name()));
        let of = |name: &str, base: bool| chosen.and_then(|row| row.get(name)).and_then(Json::as_bool).unwrap_or(base);
        Channels { inapp: of("inapp", base.inapp), push: of("push", base.push), email: of("email", base.email) }
    }
}

/// A value of a key-based notice: a string or a number.
#[derive(Clone, Debug)]
pub enum Param {
    Text(String),
    Number(f64),
}

impl From<&str> for Param {
    fn from(value: &str) -> Param {
        Param::Text(value.to_owned())
    }
}

impl From<String> for Param {
    fn from(value: String) -> Param {
        Param::Text(value)
    }
}

impl From<i64> for Param {
    fn from(value: i64) -> Param {
        Param::Number(value as f64)
    }
}

/// An instant, for a param whose name ends in `At`.
impl From<At> for Param {
    fn from(value: At) -> Param {
        let quoted = js::stringify(&value).unwrap_or_default();
        Param::Text(String::from_utf8_lossy(&quoted).trim_matches('"').to_owned())
    }
}

/// What is stored of a preview: the English, the key and the params.
type Words = (Option<String>, Option<String>, Option<Json>);

#[derive(Clone, Debug, Default)]
pub enum Preview<'a> {
    #[default]
    None,
    /// Words that are a member's own, or a sentence that has no key.
    Text(&'a str),
    /// `notice(key, params)`: the key and params are stored for the inbox to say in the reader's language, and the
    /// English of `NOTICE_TEMPLATES` is stored beside them for push and mail.
    Key { key: &'a str, params: Vec<(&'a str, Param)> },
    /// A key whose stored English is the caller's own sentence (`{ ...notice(key, params), fallback }`).
    Said { text: &'a str, key: &'a str, params: Vec<(&'a str, Param)> },
}

impl<'a> Preview<'a> {
    pub fn key(key: &'a str, params: Vec<(&'a str, Param)>) -> Preview<'a> {
        Preview::Key { key, params }
    }

    /// The English, the key and the params to store. A key the build does not know is an error: nothing is written.
    fn read(&self, app: &App) -> Result<Words, Fail> {
        match self {
            Preview::None => Ok((None, None, None)),
            Preview::Text(text) => Ok((Some((*text).to_owned()), None, None)),
            Preview::Key { key, params } => {
                let template =
                    app.build.notices.get(*key).ok_or_else(|| Fail::broke(format_args!("no notice {key}")))?;
                Ok((Some(fill(template, params)), Some((*key).to_owned()), Some(stored(params))))
            }
            Preview::Said { text, key, params } => {
                Ok((Some((*text).to_owned()), Some((*key).to_owned()), Some(stored(params))))
            }
        }
    }
}

fn stored(params: &[(&str, Param)]) -> Json {
    let one = |(name, value): &(&str, Param)| {
        let value = match value {
            Param::Text(text) => Json::String(text.clone()),
            Param::Number(number) => Json::Number(*number),
        };
        ((*name).to_owned(), value)
    };
    Json::Object(params.iter().map(one).collect())
}

/// `noticeColumns`, for a row written or reworded without `create`: the English, the key and the params.
pub fn columns(app: &App, preview: &Preview<'_>) -> Result<Words, Fail> {
    preview.read(app)
}

/// "1 Dec 2026, 14:30 UTC" (`formatNoticeInstantUtc`).
fn utc(iso: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let Some(at) = At::parse(iso) else { return iso.to_owned() };
    let (year, month, day) = at.date();
    let minutes = at.0.rem_euclid(js::DAY) / 60_000;
    let month = MONTHS[(month - 1) as usize];
    format!("{day} {month} {year}, {:02}:{:02} UTC", minutes / 60, minutes % 60)
}

/// `fillNotice`: each `{{name}}` by its param, nothing for one that is not given.
fn fill(template: &str, params: &[(&str, Param)]) -> String {
    let word = |name: &str| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        match after.find("}}").filter(|end| word(&after[..*end])) {
            Some(end) => {
                out.push_str(&rest[..start]);
                let name = &after[..end];
                if let Some((_, value)) = params.iter().find(|(known, _)| *known == name) {
                    let text = match value {
                        Param::Text(text) => text.clone(),
                        Param::Number(number) => js::stringify(number)
                            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                            .unwrap_or_default(),
                    };
                    out.push_str(&if name.ends_with("At") { utc(&text) } else { text });
                }
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(&rest[..start + 1]);
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `CreateNotificationInput`.
#[derive(Clone, Debug)]
pub struct Notice<'a> {
    pub user: &'a str,
    /// Who did it. None for the site's own.
    pub actor: Option<&'a str>,
    pub kind: Type,
    /// The type and the id of what it is about.
    pub entity: Option<(&'a str, &'a str)>,
    pub preview: Preview<'a>,
    pub link: Option<&'a str>,
    pub group_key: Option<&'a str>,
    /// Where the type alone does not say: tips and awards are `System` rows of `Economy`.
    pub category: Option<Category>,
    /// Some(true): no push. None: decided here from the grid and the quiet hours.
    pub skip_push: Option<bool>,
    /// An unread row of the same actor, type and entity is refreshed instead of another one written.
    pub dedupe_unread: bool,
    /// With `dedupe_unread`: one row for the entity whoever acts, which moves to the newest actor and link.
    pub dedupe_any_actor: bool,
    /// The conversation it is about (`post:<root>`): the recipient's All / Mentions / None for it is heeded.
    pub conversation: Option<&'a str>,
    /// Whether the recipient was addressed, for "Mentions only". None: whether it is a mention.
    pub addressed: Option<bool>,
}

impl<'a> Notice<'a> {
    pub fn new(user: &'a str, kind: Type) -> Notice<'a> {
        Notice {
            user,
            actor: None,
            kind,
            entity: None,
            preview: Preview::None,
            link: None,
            group_key: None,
            category: None,
            skip_push: None,
            dedupe_unread: false,
            dedupe_any_actor: false,
            conversation: None,
            addressed: None,
        }
    }

    /// A notice nobody can turn off: moderation, sign-in alerts, a reminder the member set.
    fn unmutable(&self) -> bool {
        self.kind == Type::System
            && self.entity.is_some_and(|(kind, _)| matches!(kind, "strike" | "moderation" | "security" | "reminder"))
    }

    fn category_of(&self) -> Category {
        self.category.unwrap_or(self.kind.category())
    }
}

/// The preferences as Node keeps them in the cache both servers use.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Prefs {
    likes: bool,
    comments: bool,
    follows: bool,
    mentions: bool,
    reposts: bool,
    system: bool,
    matrix: Json,
    quiet_start: Option<i32>,
    quiet_end: Option<i32>,
    tz: Option<String>,
}

async fn load_prefs(app: &App, user: &str) -> Result<Option<Arc<Prefs>>, Fail> {
    app.cache
        .maybe(&format!("notif-pref:{user}"), Keep::ms(60_000), async || {
            let row = app
                .db
                .one(
                    "notificationPreference.byUser",
                    r#"select likes, comments, follows, mentions, reposts, system, matrix, "quietStart", "quietEnd", tz
                       from notification_preference where "userId" = $1"#,
                    &[&user],
                )
                .await?;
            row.map(|row| {
                Ok(Prefs {
                    likes: row.try_get(0)?,
                    comments: row.try_get(1)?,
                    follows: row.try_get(2)?,
                    mentions: row.try_get(3)?,
                    reposts: row.try_get(4)?,
                    system: row.try_get(5)?,
                    matrix: row.try_get(6)?,
                    quiet_start: row.try_get(7)?,
                    quiet_end: row.try_get(8)?,
                    tz: row.try_get(9)?,
                })
            })
            .transpose()
        })
        .await
}

/// `invalidateNotificationPrefs`: after any write to a member's preferences.
pub async fn forget_preferences(app: &App, user: &str) {
    app.cache.drop_key(&format!("notif-pref:{user}")).await;
}

fn muted(notice: &Notice<'_>, prefs: Option<&Prefs>) -> bool {
    let Some(prefs) = prefs.filter(|_| !notice.unmutable()) else { return false };
    if let Some(category) = notice.category.filter(|category| *category != notice.kind.category()) {
        return !category.channels(Some(&prefs.matrix)).inapp;
    }
    !match notice.kind {
        Type::Like => prefs.likes,
        Type::Comment | Type::Reply => prefs.comments,
        Type::Follow => prefs.follows,
        Type::Mention => prefs.mentions,
        Type::Repost => prefs.reposts,
        Type::System => prefs.system,
    }
}

/// `inQuietHours(minutesInTz(now, tz), start, end)`. The database knows the time zones.
async fn quiet_now(app: &App, start: Option<i32>, end: Option<i32>, tz: Option<&str>) -> Result<bool, Fail> {
    let (Some(start), Some(end)) = (start, end) else { return Ok(false) };
    if start == end {
        return Ok(false);
    }
    let now = At::now();
    let tz = tz.filter(|tz| !tz.is_empty()).unwrap_or("UTC");
    let row = app
        .db
        .one(
            "notify.minutes",
            r#"select (extract(hour from t) * 60 + extract(minute from t))::int4 from (
                 select ($2::timestamp at time zone 'UTC')
                   at time zone coalesce((select name from pg_timezone_names where lower(name) = lower($1) limit 1), 'UTC') as t
               ) as here"#,
            &[&tz, &now],
        )
        .await?;
    let minutes: i32 = row.ok_or_else(|| Fail::broke("no time"))?.try_get(0)?;
    Ok(if start < end { minutes >= start && minutes < end } else { minutes >= start || minutes < end })
}

/// What to do with the push of a caller that did not decide.
#[derive(PartialEq)]
enum Push {
    Send,
    Drop,
    Hold,
}

async fn push_decision(app: &App, notice: &Notice<'_>, prefs: Option<&Prefs>) -> Result<Push, Fail> {
    if notice.skip_push == Some(true) {
        return Ok(Push::Drop);
    }
    let Some(prefs) = prefs.filter(|_| notice.skip_push.is_none()) else { return Ok(Push::Send) };
    if !notice.category_of().channels(Some(&prefs.matrix)).push {
        return Ok(Push::Drop);
    }
    if notice.unmutable() {
        return Ok(Push::Send);
    }
    let quiet = quiet_now(app, prefs.quiet_start, prefs.quiet_end, prefs.tz.as_deref()).await?;
    Ok(if quiet { Push::Hold } else { Push::Send })
}

/// Whether this is the first push of (recipient, actor, type, entity) in a day, for what can be undone and redone.
async fn first_push(app: &App, notice: &Notice<'_>) -> bool {
    let Some(actor) = notice.actor else { return true };
    if !notice.dedupe_unread || !notice.kind.retractable() {
        return true;
    }
    let (entity_type, entity_id) = notice.entity.unwrap_or_default();
    let subject = format!("{}:{actor}:{}:{entity_type}:{entity_id}", notice.user, notice.kind.name());
    const ONCE: Limit = Limit::new("notif-repush", 1.0, 24 * 60 * 60 * 1000).exact();
    app.limiter.check(&ONCE, &subject).await.is_none()
}

/// Whether the conversation's choice lets this through (`shouldDeliver`).
async fn conversation_allows(app: &App, user: &str, scope: &str, mention: bool) -> Result<bool, Fail> {
    let valid = scope.split_once(':').is_some_and(|(kind, id)| {
        matches!(kind, "dm" | "group" | "space" | "post" | "game-thread")
            && (1..=60).contains(&id.len())
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    });
    if !valid {
        return Ok(true);
    }
    let row = app
        .db
        .one(
            "conversationPref.one",
            r#"select "muteUntil", "mentionsOnly" from conversation_pref where "userId" = $1 and "scopeKey" = $2"#,
            &[&user, &scope],
        )
        .await?;
    let Some(row) = row else { return Ok(true) };
    let until: Option<At> = row.try_get(0)?;
    if until.is_some_and(|until| until.0 > At::now().0) {
        return Ok(false);
    }
    Ok(mention || !row.try_get::<_, bool>(1)?)
}

const UNREAD_TTL: Duration = Duration::from_secs(60);

/// `adjustNotifUnread`: nudges a warm unread counter, never below zero. A cold one fills itself at the next read.
pub async fn adjust_unread(app: &App, user: &str, delta: i64) {
    let Some(redis) = app.redis.as_ref().filter(|_| delta != 0) else { return };
    let key = format!("notif:unread:{user}");
    let warm = redis.get(&key).await.is_some_and(|value| Json::parse(&value).is_some_and(|v| v.as_f64().is_some()));
    if !warm {
        return;
    }
    if let Some(next) = redis.incr_by(&key, delta, UNREAD_TTL).await.filter(|next| *next < 0) {
        redis.incr_by(&key, -next, UNREAD_TTL).await;
    }
}

/// The payload of a push, in the order Node writes it.
#[derive(Serialize)]
pub struct Payload<'a> {
    pub title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<&'a str>,
}

/// `holdNotification`: parks a push that quiet hours suppress. A failure is only logged.
async fn hold(app: &App, user: &str, category: Category, payload: &Payload<'_>, dedupe: Option<&str>) {
    let work = async {
        let stored = js::stringify(payload)?;
        let stored = Json::parse(&stored).ok_or_else(|| Fail::broke("no payload"))?;
        app.db
            .all(
                "heldNotification.create",
                r#"insert into held_notification ("userId", category, channel, payload, "dedupeKey")
                   values ($1, $2, 'push', $3, $4)"#,
                &[&user, &category.name(), &stored, &dedupe.map(|key| js::head(key, 160))],
            )
            .await
            .map(drop)
    };
    if let Err(error) = work.await {
        eprintln!("[api] notify: hold failed: {error:?}");
    }
}

/// `tag` and the batching key of a notice that names none.
fn tag_of(notice: &Notice<'_>) -> Option<String> {
    notice.entity.filter(|(kind, id)| !kind.is_empty() && !id.is_empty()).map(|(kind, id)| format!("{kind}:{id}"))
}

fn dedupe_of(notice: &Notice<'_>) -> Option<String> {
    notice.group_key.map(str::to_owned).or_else(|| tag_of(notice).map(|tag| format!("{}:{tag}", notice.kind.name())))
}

async fn deliver(app: &Arc<App>, notice: &Notice<'_>) -> Result<bool, Fail> {
    // A block, in either direction, silences the other person.
    if let Some(actor) = notice.actor
        && !notice.unmutable()
        && visible::blocked(app, Some(notice.user)).await?.iter().any(|id| id == actor)
    {
        return Ok(false);
    }
    if let Some(scope) = notice.conversation
        && !notice.unmutable()
    {
        let mention = notice.addressed.unwrap_or(notice.kind == Type::Mention);
        if !conversation_allows(app, notice.user, scope, mention).await? {
            return Ok(false);
        }
    }
    let prefs = load_prefs(app, notice.user).await?;
    if muted(notice, prefs.as_deref()) {
        return Ok(false);
    }

    let (text, key, params) = notice.preview.read(app)?;
    let entity_type = notice.entity.map(|(kind, _)| kind);
    // A type with no id, as `createNotification` takes one, is given as an empty id.
    let entity_id = notice.entity.map(|(_, id)| id).filter(|id| !id.is_empty());

    if notice.dedupe_unread {
        let mut sql = crate::db::Sql::new(r#"select id from notification where not read"#);
        let user = sql.arg(notice.user.to_owned());
        let kind = sql.arg(notice.kind.name());
        sql.push(&format!(r#" and "userId" = {user} and type = {kind}::text::"NotificationType""#));
        if !notice.dedupe_any_actor {
            let actor = sql.arg(notice.actor.map(str::to_owned));
            sql.push(&format!(r#" and "actorId" is not distinct from {actor}"#));
        }
        let entity = sql.arg(entity_type.map(str::to_owned));
        sql.push(&format!(r#" and "entityType" is not distinct from {entity}"#));
        let entity = sql.arg(entity_id.map(str::to_owned));
        sql.push(&format!(r#" and "entityId" is not distinct from {entity} limit 1"#));
        if let Some(row) = sql.one(&app.db, "notification.unreadOfSame").await? {
            // Back to the top, and no second push.
            let id: String = row.try_get(0)?;
            let mut sql = crate::db::Sql::new(r#"update notification set "createdAt" = "#);
            let now = sql.arg(At::now());
            sql.push(&now);
            if notice.dedupe_any_actor {
                let actor = sql.arg(notice.actor.map(str::to_owned));
                let link = sql.arg(notice.link.map(str::to_owned));
                sql.push(&format!(r#", "actorId" = {actor}, link = {link}"#));
            }
            if let Some(text) = text {
                let text = sql.arg(text);
                let key = sql.arg(key);
                let params = sql.arg(params);
                sql.push(&format!(r#", preview = {text}, "previewKey" = {key}, "previewParams" = {params}"#));
            }
            let id = sql.arg(id);
            sql.push(&format!(" where id = {id}"));
            sql.all(&app.db, "notification.refresh").await?;
            return Ok(true);
        }
    }

    let id = id::cuid();
    app.db
        .all(
            "notification.create",
            r#"insert into notification (id, "userId", "actorId", type, "entityType", "entityId", preview, "previewKey",
                 "previewParams", link, "groupKey")
               values ($1, $2, $3, $4::text::"NotificationType", $5, $6, $7, $8, $9, $10, $11)"#,
            &[
                &id,
                &notice.user,
                &notice.actor,
                &notice.kind.name(),
                &entity_type,
                &entity_id,
                &text.as_deref().map(|text| js::head(text, 280)),
                &key,
                &params,
                &notice.link,
                &notice.group_key,
            ],
        )
        .await?;
    adjust_unread(app, notice.user, 1).await;

    let push = push_decision(app, notice, prefs.as_deref()).await?;
    if push == Push::Drop || !first_push(app, notice).await {
        return Ok(true);
    }
    let url = notice.link.unwrap_or("/notifications");
    let tag = tag_of(notice);
    if push == Push::Hold {
        let body = text.as_deref().filter(|text| !text.is_empty());
        let payload = Payload { title: notice.kind.push_title(), body, url: Some(url), tag: tag.as_deref() };
        hold(app, notice.user, notice.category_of(), &payload, dedupe_of(notice).as_deref()).await;
        return Ok(true);
    }
    let payload =
        Payload { title: notice.kind.push_title(), body: text.as_deref(), url: Some(url), tag: tag.as_deref() };
    crate::push::mirror(app, notice.user, &payload, Some((&id, notice.kind, entity_type)));
    Ok(true)
}

/// `createNotification`, answering as `deliverNotification` does: whether the recipient now has it. Nothing for one's
/// own action, a block, a mute or a failure, which is only logged.
pub async fn create(app: &Arc<App>, notice: &Notice<'_>) -> bool {
    if notice.actor == Some(notice.user) {
        return false;
    }
    deliver(app, notice).await.unwrap_or_else(|error| {
        eprintln!("[api] notifications: {error:?}");
        false
    })
}

/// `removeNotification`: the action was undone, so its unread row goes.
pub async fn remove(app: &App, user: &str, actor: &str, kind: Type, entity_type: &str, entity_id: &str) {
    let removed = app
        .db
        .all(
            "notification.remove",
            r#"delete from notification where "userId" = $1 and "actorId" = $2 and type = $3::text::"NotificationType"
                 and "entityType" = $4 and "entityId" = $5 and not read returning 1"#,
            &[&user, &actor, &kind.name(), &entity_type, &entity_id],
        )
        .await;
    match removed {
        Ok(rows) if !rows.is_empty() => adjust_unread(app, user, -(rows.len() as i64)).await,
        Ok(_) => {}
        Err(error) => eprintln!("[api] notifications: not removed: {error:?}"),
    }
}

/// `dispatch`: a notice by its category's channels and the quiet hours. `notice.category` says the category (the type's
/// if none), `notice.conversation` the conversation, `notice.addressed` whether it was a mention. `critical` is for
/// account security and legal notices alone: quiet hours do not hold them.
pub async fn dispatch(app: &Arc<App>, notice: &Notice<'_>, critical: bool) {
    if let Err(error) = dispatched(app, notice, critical).await {
        eprintln!("[api] notify: dispatch failed: {error:?}");
    }
}

async fn dispatched(app: &Arc<App>, notice: &Notice<'_>, critical: bool) -> Result<(), Fail> {
    if let Some(actor) = notice.actor
        && actor != notice.user
        && !critical
        && visible::blocked(app, Some(notice.user)).await?.iter().any(|id| id == actor)
    {
        return Ok(());
    }
    if let Some(scope) = notice.conversation {
        let mention = notice.addressed.unwrap_or(notice.kind == Type::Mention);
        if !conversation_allows(app, notice.user, scope, mention).await? {
            return Ok(());
        }
    }
    let row = app
        .db
        .one(
            "notificationPreference.channels",
            r#"select matrix, "quietStart", "quietEnd", tz from notification_preference where "userId" = $1"#,
            &[&notice.user],
        )
        .await?;
    let category = notice.category_of();
    let (mut matrix, mut start, mut end, mut tz) = (None::<Json>, None, None, None::<String>);
    if let Some(row) = row {
        (matrix, start, end, tz) = (Some(row.try_get(0)?), row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
    }
    let channels = category.channels(matrix.as_ref());
    let quiet = !critical && quiet_now(app, start, end, tz.as_deref()).await?;
    let push = channels.push && !quiet;
    let url = notice.link.unwrap_or("/notifications");
    let tag = tag_of(notice);
    let (text, _, _) = notice.preview.read(app)?;
    let title = notice.kind.push_title();

    if channels.inapp || critical {
        // Only what `dispatch` passes on: it has checked the conversation itself, and dedupes nothing.
        create(
            app,
            &Notice {
                category: Some(category),
                skip_push: Some(!push),
                dedupe_unread: false,
                dedupe_any_actor: false,
                conversation: None,
                addressed: None,
                ..notice.clone()
            },
        )
        .await;
    } else if push {
        let payload = Payload { title, body: text.as_deref(), url: Some(url), tag: tag.as_deref() };
        crate::push::mirror(app, notice.user, &payload, None);
    }
    if channels.push && quiet {
        let said = !matches!(notice.preview, Preview::None | Preview::Text(""));
        let body = said.then(|| text.as_deref().unwrap_or_default());
        let payload = Payload { title, body, url: Some(url), tag: tag.as_deref() };
        hold(app, notice.user, category, &payload, dedupe_of(notice).as_deref()).await;
    }
    Ok(())
}
