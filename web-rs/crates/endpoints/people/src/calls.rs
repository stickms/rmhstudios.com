//! Calls: what was called, whom the phone does not ring for, who may call and how it is answered
//! (`lib/call/api`, `lib/groupcall.server.ts`). Ringing itself is the hub's.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/calls/history", history).limit(READ),
        endpoint(Method::GET, "/api/calls/mute", mutes).limit(READ),
        endpoint(Method::POST, "/api/calls/mute", mute).limit(Limit::new("call-mute", 30.0, 60_000)),
        endpoint(Method::DELETE, "/api/calls/mute", unmute).limit(WRITE),
        endpoint(Method::GET, "/api/calls/privacy", privacy).limit(READ),
        endpoint(Method::PUT, "/api/calls/privacy", set_privacy).limit(WRITE),
        endpoint(Method::GET, "/api/calls/answer", answer).limit(READ),
        endpoint(Method::PUT, "/api/calls/answer", set_answer).limit(WRITE),
        endpoint(Method::GET, "/api/groupcalls/active", active_room).limit(READ),
        endpoint(Method::GET, "/api/groupcalls/history", rooms).limit(READ),
    ]
}

/// `userDisplaySelect` as a row is passed on: nothing resolved.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Peer {
    id: String,
    name: Option<String>,
    image: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    is_verified: bool,
    is_admin: bool,
    is_bot: bool,
    profile: Option<PeerProfile>,
    inventory: Vec<Worn>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PeerProfile {
    display_name: Option<String>,
    custom_image: Option<String>,
    hide_counts_on_mine: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Worn {
    item_id: String,
}

fn peer(row: &Row) -> Result<Peer, Fail> {
    let has_profile: bool = row.try_get(8)?;
    let worn: Vec<String> = row.try_get(12)?;
    Ok(Peer {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        image: row.try_get(2)?,
        username: row.try_get(3)?,
        handle: row.try_get(4)?,
        is_verified: row.try_get(5)?,
        is_admin: row.try_get(6)?,
        is_bot: row.try_get(7)?,
        profile: if has_profile {
            Some(PeerProfile {
                display_name: row.try_get(9)?,
                custom_image: row.try_get(10)?,
                hide_counts_on_mine: row.try_get(11)?,
            })
        } else {
            None
        },
        inventory: worn.into_iter().map(|item_id| Worn { item_id }).collect(),
    })
}

struct HistoryQuery {
    conversation: Option<String>,
    take: i64,
}

impl Input for HistoryQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let conversation = given.query.text("conversationId", 0..=64)?;
        Ok(HistoryQuery {
            conversation: conversation.filter(|id| !id.is_empty()).map(str::to_owned),
            take: given.query.integer("take", 1..=50)?.unwrap_or(20),
        })
    }
}

#[derive(Serialize)]
struct Calls {
    calls: Vec<Call>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Call {
    id: String,
    status: String,
    created_at: At,
    duration_sec: i32,
    outgoing: bool,
    peer: Peer,
}

async fn history(ctx: Ctx, query: HistoryQuery) -> Result<Json<Calls>, Fail> {
    let mut sql = Sql::new("");
    let me = sql.arg(ctx.me()?.id.clone());
    let mut only = String::new();
    if let Some(conversation) = query.conversation {
        only = format!(r#" and c."conversationId" = {}"#, sql.arg(conversation));
    }
    let take = sql.arg(query.take);
    sql.push(&format!(
        r#"select u.id, u.name, u.image, u.username, u.handle, u."isVerified", u."isAdmin", u."isBot",
            up."userId" is not null, up."displayName", up."customImage", coalesce(up."hideCountsOnMine", false),
            array(select i."itemId"::text from user_inventory i where i."userId" = u.id and i.equipped order by i.id),
            c.id, c.status::text, c."createdAt", c."durationSec", c."callerId" = {me}
        from call c
        join "user" u on u.id = case when c."callerId" = {me} then c."calleeId" else c."callerId" end
        left join user_profile up on up."userId" = u.id
        where (c."callerId" = {me} or c."calleeId" = {me}){only}
        order by c."createdAt" desc, c.id limit {take}"#
    ));
    let rows = sql.all(&ctx.db, "call.history").await?;
    let calls = rows.iter().map(|row| {
        Ok(Call {
            id: row.try_get(13)?,
            status: row.try_get(14)?,
            created_at: row.try_get(15)?,
            duration_sec: row.try_get(16)?,
            outgoing: row.try_get(17)?,
            peer: peer(row)?,
        })
    });
    Ok(Json(Calls { calls: calls.collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Mutes {
    mutes: Vec<Mute>,
}

#[derive(Serialize)]
struct Mute {
    until: At,
    user: Chip,
}

/// `userChipSelect`.
#[derive(Serialize)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

async fn mutes(ctx: Ctx, (): ()) -> Result<Json<Mutes>, Fail> {
    let sql = r#"select m.until, u.id, u.handle, u.name, u.image from call_mute m
        join "user" u on u.id = m."mutedUserId" where m."userId" = $1 and m.until > $2
        order by m.until, m.id limit 100"#;
    let rows = ctx.db.all("callMute.active", sql, &[&ctx.me()?.id, &At::now()]).await?;
    let mutes = rows.iter().map(|row| {
        let user = Chip { id: row.try_get(1)?, handle: row.try_get(2)?, name: row.try_get(3)?, image: row.try_get(4)? };
        Ok(Mute { until: row.try_get(0)?, user })
    });
    Ok(Json(Mutes { mutes: mutes.collect::<Result<_, Fail>>()? }))
}

/// `targetUserId`.
fn target(body: &js::Json) -> Result<String, No> {
    Ok(object(body)?.must("targetUserId", text(1..=64))?.to_owned())
}

struct NewMute {
    target: String,
    lasts: i64,
}

impl Input for NewMute {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let duration = object(given.body)?.must("duration", one_of(&["1h", "8h", "24h", "1w"]))?;
        let hours = match duration {
            "1h" => 1,
            "8h" => 8,
            "24h" => 24,
            _ => 7 * 24,
        };
        Ok(NewMute { target: target(given.body)?, lasts: hours * 3_600_000 })
    }
}

#[derive(Serialize)]
struct Muted {
    muted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<At>,
}

async fn mute(ctx: Ctx, new: NewMute) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if new.target == *me {
        return Ok(Reply::error(400, "You cannot mute yourself"));
    }
    if ctx.db.one("user.exists", r#"select 1 from "user" where id = $1"#, &[&new.target]).await?.is_none() {
        return Ok(Reply::error(404, "User not found"));
    }
    let until = At::now().plus(new.lasts);
    let sql = r#"insert into call_mute (id, "userId", "mutedUserId", until) values ($1, $2, $3, $4)
        on conflict ("userId", "mutedUserId") do update set until = $4"#;
    ctx.db.all("callMute.upsert", sql, &[&id::cuid(), me, &new.target, &until]).await?;
    Reply::json(&Muted { muted: true, until: Some(until) })
}

struct Target(String);

impl Input for Target {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Target(target(given.body)?))
    }
}

async fn unmute(ctx: Ctx, Target(target): Target) -> Result<Json<Muted>, Fail> {
    let sql = r#"delete from call_mute where "userId" = $1 and "mutedUserId" = $2"#;
    ctx.db.all("callMute.delete", sql, &[&ctx.me()?.id, &target]).await?;
    Ok(Json(Muted { muted: false, until: None }))
}

const PRIVACIES: &[&str] = &["everyone", "mutuals", "nobody"];
const MODES: &[&str] = &["ring", "ring_reply", "reply_only"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Privacy {
    call_privacy: String,
}

async fn privacy(ctx: Ctx, (): ()) -> Result<Json<Privacy>, Fail> {
    let sql = r#"select "callPrivacy" from notification_preference where "userId" = $1"#;
    let row = ctx.db.one("notificationPreference.callPrivacy", sql, &[&ctx.me()?.id]).await?;
    let value: Option<String> = row.map(|row| row.try_get(0)).transpose()?;
    let call_privacy = value.filter(|value| PRIVACIES.contains(&value.as_str()));
    Ok(Json(Privacy { call_privacy: call_privacy.unwrap_or_else(|| "mutuals".to_owned()) }))
}

struct NewPrivacy(&'static str);

impl Input for NewPrivacy {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewPrivacy(object(given.body)?.must("callPrivacy", one_of(PRIVACIES))?))
    }
}

/// What is kept of their preferences is made anew.
async fn forget_preferences(ctx: &Ctx, member: &str) {
    ctx.cache.drop_key(&format!("notif-pref:{member}")).await;
}

async fn set_privacy(ctx: Ctx, NewPrivacy(value): NewPrivacy) -> Result<Json<Privacy>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"insert into notification_preference ("userId", "callPrivacy") values ($1, $2)
        on conflict ("userId") do update set "callPrivacy" = $2"#;
    ctx.db.all("notificationPreference.setCallPrivacy", sql, &[me, &value]).await?;
    forget_preferences(&ctx, me).await;
    Ok(Json(Privacy { call_privacy: value.to_owned() }))
}

#[derive(Serialize)]
struct Answering {
    mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

async fn answer(ctx: Ctx, (): ()) -> Result<Json<Answering>, Fail> {
    let sql = r#"select "callAnswerMode", "callBusyNote" from notification_preference where "userId" = $1"#;
    let row = ctx.db.one("notificationPreference.callAnswer", sql, &[&ctx.me()?.id]).await?;
    let (mode, note): (Option<String>, Option<String>) = match &row {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (None, None),
    };
    let mode = mode.filter(|mode| MODES.contains(&mode.as_str())).unwrap_or_else(|| "ring".to_owned());
    Ok(Json(Answering { mode, note: Some(note.unwrap_or_default()) }))
}

/// `normalizeBusyNote`: one line without control or direction characters, at most 200 long.
fn busy_note(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{200b}'..='\u{200f}' => ' ',
            '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => ' ',
            c => c,
        })
        .collect();
    let line = js::one_line(&cleaned);
    js::trim(js::head(&line, 200)).to_owned()
}

struct NewAnswer {
    mode: &'static str,
    /// Not sent, or empty for none.
    note: Option<String>,
}

impl Input for NewAnswer {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewAnswer {
            mode: fields.must("mode", one_of(MODES))?,
            note: fields.maybe("note", text(0..=800))?.map(busy_note),
        })
    }
}

async fn set_answer(ctx: Ctx, new: NewAnswer) -> Result<Json<Answering>, Fail> {
    let me = &ctx.me()?.id;
    match &new.note {
        Some(note) => {
            let kept = Some(note.clone()).filter(|note| !note.is_empty());
            let sql = r#"insert into notification_preference ("userId", "callAnswerMode", "callBusyNote")
                values ($1, $2, $3) on conflict ("userId") do update set "callAnswerMode" = $2, "callBusyNote" = $3"#;
            ctx.db.all("notificationPreference.setCallAnswer", sql, &[me, &new.mode, &kept]).await?;
        }
        None => {
            let sql = r#"insert into notification_preference ("userId", "callAnswerMode") values ($1, $2)
                on conflict ("userId") do update set "callAnswerMode" = $2"#;
            ctx.db.all("notificationPreference.setCallMode", sql, &[me, &new.mode]).await?;
        }
    }
    forget_preferences(&ctx, me).await;
    Ok(Json(Answering { mode: new.mode.to_owned(), note: new.note }))
}

struct OfRoom {
    party: bool,
    id: String,
}

impl Input for OfRoom {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let origin = given.query.one_of("origin", &["community", "party"])?.ok_or(Invalid::Query)?;
        let id = given.query.text("originId", 1..=64)?.ok_or(Invalid::Query)?.to_owned();
        Ok(OfRoom { party: origin == "party", id })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Active<'a> {
    origin: &'a str,
    origin_id: &'a str,
    room: Option<Room>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Room {
    call_id: String,
    host_id: String,
    started_at: Option<At>,
    participant_count: i64,
    full: bool,
}

/// A community's room, for its members. Party rooms are only found over the socket.
async fn active_room(ctx: Ctx, of: OfRoom) -> Result<Reply, Fail> {
    if of.party {
        return Ok(Reply::error(404, "Party rooms are only discoverable over the socket"));
    }
    let sql = r#"select 1 from community_member where "communityId" = $1 and "userId" = $2"#;
    if ctx.db.one("communityMember.role", sql, &[&of.id, &ctx.me()?.id]).await?.is_none() {
        return Ok(Reply::error(404, "Not found"));
    }
    let sql = r#"select c.id, c."hostId", c."startedAt",
            (select count(*) from group_call_participant p where p."callId" = c.id and p.status = 'JOINED')
        from group_call c
        where c."communityId" = $1 and c.status in ('ACTIVE', 'RINGING') and c."endedAt" is null
          and (c.title is null or exists
              (select 1 from group_call_participant p where p."callId" = c.id and p.status = 'JOINED'))
        order by c."createdAt" desc, c.id limit 1"#;
    let room = match ctx.db.one("groupCall.activeOfCommunity", sql, &[&of.id]).await? {
        Some(row) => {
            let participant_count: i64 = row.try_get(3)?;
            Some(Room {
                call_id: row.try_get(0)?,
                host_id: row.try_get(1)?,
                started_at: row.try_get(2)?,
                participant_count,
                full: participant_count >= 8,
            })
        }
        None => None,
    };
    Reply::json(&Active { origin: "community", origin_id: &of.id, room })
}

struct RoomsQuery {
    take: i64,
    cursor: Option<String>,
}

impl Input for RoomsQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let take = given.query.integer("take", 1..=50)?.unwrap_or(20);
        let cursor = given.query.text("cursor", 0..=64)?.filter(|cursor| !cursor.is_empty()).map(str::to_owned);
        Ok(RoomsQuery { take, cursor })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rooms {
    calls: Vec<Past>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Past {
    call_id: String,
    origin: &'static str,
    origin_id: Option<String>,
    conversation_id: Option<String>,
    host_id: String,
    hosted: bool,
    status: String,
    created_at: At,
    started_at: Option<At>,
    ended_at: Option<At>,
    peak_participants: i32,
    #[serde(rename = "self")]
    own: Own,
    participant_count: i64,
    participants: Vec<Person>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Own {
    status: String,
    invited_at: At,
    joined_at: Option<At>,
    left_at: Option<At>,
    duration_sec: i32,
}

/// The rooms they were asked into, newest first, with up to eight of the others.
async fn rooms(ctx: Ctx, query: RoomsQuery) -> Result<Json<Rooms>, Fail> {
    let me = &ctx.me()?.id;
    let mut sql = Sql::new("");
    let mine = sql.arg(me.clone());
    let mut after = String::new();
    let mut skip = 0_i64;
    if let Some(cursor) = query.cursor {
        // From the place of their row in that call on, and one less.
        let cursor = sql.arg(cursor);
        after = format!(
            r#" and exists (select 1 from group_call_participant at where at."callId" = {cursor}
                and at."userId" = {mine} and (p."invitedAt" < at."invitedAt" or (p."invitedAt" = at."invitedAt"
                    and (p."callId" < at."callId" or (p."callId" = at."callId" and p.id >= at.id)))))"#
        );
        skip = 1;
    }
    let (take, skip) = (sql.arg(query.take + 1), sql.arg(skip));
    sql.push(&format!(
        r#"select p.status::text, p."invitedAt", p."joinedAt", p."leftAt", p."durationSec", c.id, c."hostId",
            c.origin::text, c."communityId", c."partyId", c."conversationId", c.status::text, c."createdAt",
            c."startedAt", c."endedAt", c."peakParticipants",
            (select count(*) from group_call_participant o where o."callId" = c.id and o."userId" <> {mine})
        from group_call_participant p join group_call c on c.id = p."callId"
        where p."userId" = {mine}{after}
        order by p."invitedAt" desc, p."callId" desc, p.id limit {take} offset {skip}"#
    ));
    let mut rows = sql.all(&ctx.db, "groupCallParticipant.history").await?;
    let more = rows.len() as i64 > query.take;
    rows.truncate(query.take as usize);
    let ids = rows.iter().map(|row| row.try_get(5)).collect::<Result<Vec<String>, _>>()?;
    let sql = format!(
        r#"select room.id, {} from unnest($1::text[]) room(id)
        cross join lateral (select * from group_call_participant where "callId" = room.id and "userId" <> $2
            order by "invitedAt", id limit 8) o
        join "user" u on u.id = o."userId" left join user_profile up on up."userId" = u.id
        order by o."invitedAt", o.id"#,
        people::COLUMNS
    );
    let args: [&dyn Arg; 2] = [&ids, me];
    let mut others: HashMap<String, Vec<Person>> = HashMap::new();
    for row in ctx.db.all("groupCallParticipant.others", &sql, &args).await? {
        others.entry(row.try_get(0)?).or_default().push(Person::read(&ctx, &row, 1)?);
    }
    let calls = rows.iter().map(|row| {
        let call_id: String = row.try_get(5)?;
        let host_id: String = row.try_get(6)?;
        let origin = match row.try_get::<_, &str>(7)? {
            "COMMUNITY" => "community",
            "PARTY" => "party",
            "PROFILE" => "profile",
            _ => "adhoc",
        };
        let community: Option<String> = row.try_get(8)?;
        let party: Option<String> = row.try_get(9)?;
        Ok(Past {
            origin,
            origin_id: if origin == "profile" { Some(call_id.clone()) } else { community.or(party) },
            conversation_id: row.try_get(10)?,
            hosted: host_id == *me,
            host_id,
            status: row.try_get(11)?,
            created_at: row.try_get(12)?,
            started_at: row.try_get(13)?,
            ended_at: row.try_get(14)?,
            peak_participants: row.try_get(15)?,
            own: Own {
                status: row.try_get(0)?,
                invited_at: row.try_get(1)?,
                joined_at: row.try_get(2)?,
                left_at: row.try_get(3)?,
                duration_sec: row.try_get(4)?,
            },
            participant_count: row.try_get(16)?,
            participants: others.remove(&call_id).unwrap_or_default(),
            call_id,
        })
    });
    let calls = calls.collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = calls.last().filter(|_| more).map(|call| call.call_id.clone());
    Ok(Json(Rooms { calls, next_cursor }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_one_line_of_what_can_be_seen() {
        assert_eq!(busy_note(" a\u{202e}b \n\t c "), "a b c");
        assert_eq!(busy_note(" \u{200b} "), "");
    }
}
