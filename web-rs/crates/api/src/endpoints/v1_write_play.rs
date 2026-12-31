//! The developer API's writes to what a member takes part in that tell nobody: saying one is going to a watch party,
//! checking in to a tournament, taking back one's own report of a match, and discarding a scheduled post
//! (`lib/api/v1/{rmhtube,tournaments,scheduled}.server.ts` and the site functions they call).

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::v1_body::{self as body, said};
use crate::db::{Arg, Tx};
use crate::developer::{Dev, scope, v1};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::PUT, "/api/v1/rmhtube/parties/$id/going", scope("write:rmhtube").idempotent(), going),
        v1(Method::POST, "/api/v1/tournaments/$id/check-in", scope("write:tournaments").idempotent(), check_in),
        v1(
            Method::POST,
            "/api/v1/tournaments/$id/matches/$matchId/claim/withdraw",
            scope("write:tournaments").idempotent(),
            withdraw,
        ),
        v1(Method::DELETE, "/api/v1/me/scheduled/$id", scope("write:scheduled").idempotent(), discard),
    ]
}

// ─── Watch parties ───────────────────────────────────────────────────────

#[derive(Serialize)]
struct Host {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Party {
    id: String,
    name: String,
    description: String,
    starts_at: At,
    is_public: bool,
    max_members: i32,
    host: Host,
    going_count: i64,
    going: bool,
    is_host: bool,
    closed: bool,
}

struct Room {
    scheduled: Option<At>,
    closed: bool,
    moderated: bool,
    /// What the member is shown, when the room is a party.
    party: Option<Party>,
}

/// The room and, if it is a party, the party as the owner of the key sees it.
async fn room(dev: &Dev, room: &str) -> Result<Option<Room>, Fail> {
    let sql = r#"select r.id, r.name, r.description, r."scheduledFor", r."isPublic", r."maxMembers", r."hostId",
            coalesce(up."displayName", u.name),
            (select count(*) from rmhtube_room_rsvp v where v."roomId" = r.id),
            exists (select 1 from rmhtube_room_rsvp v where v."roomId" = r.id and v."userId" = $2),
            r."closedAt" is not null, r."moderatedAt" is not null
        from rmhtube_room r join "user" u on u.id = r."hostId" left join user_profile up on up."userId" = u.id
        where r.id = $1"#;
    let Some(row) = dev.db.one("v1.party", sql, &[&room, &dev.user_id]).await? else { return Ok(None) };
    let read = |row: &Row, at: At| -> Result<Party, Fail> {
        let name: Option<String> = row.try_get(1)?;
        let name = name.map(|name| js::trim(&name).to_owned()).filter(|name| !name.is_empty());
        let host: String = row.try_get(6)?;
        let description: Option<String> = row.try_get(2)?;
        Ok(Party {
            id: row.try_get(0)?,
            name: name.unwrap_or_else(|| "Watch party".to_owned()),
            description: description.unwrap_or_default(),
            starts_at: at,
            is_public: row.try_get(4)?,
            max_members: row.try_get(5)?,
            is_host: host == dev.user_id,
            host: Host { id: host, name: row.try_get::<_, Option<String>>(7)?.unwrap_or_default() },
            going_count: row.try_get(8)?,
            going: row.try_get(9)?,
            closed: row.try_get(10)?,
        })
    };
    let scheduled: Option<At> = row.try_get(3)?;
    Ok(Some(Room {
        scheduled,
        closed: row.try_get(10)?,
        moderated: row.try_get(11)?,
        party: scheduled.map(|at| read(&row, at)).transpose()?,
    }))
}

/// `filterBlocked`, asked of the database and not of what is kept.
async fn blocked_from(dev: &Dev, other: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    Ok(!dev.db.all("v1.party.blocked", sql, &[&dev.user_id, &other]).await?.is_empty())
}

async fn going(dev: Dev) -> Result<Reply, Fail> {
    let value = dev.read_json();
    let Some(going) = value.get("going").and_then(Json::as_bool) else {
        return body::invalid(&dev, "`going` must be true or false.");
    };
    let not_found = |dev: &Dev| Ok(dev.error_as("not_found", "Party not found.", 404));
    let id = dev.param("id").to_uppercase();
    if !(id.len() == 6 && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())) {
        return not_found(&dev);
    }
    // A party the reads hide is not there to join, but whoever is going may always leave.
    let seen = room(&dev, &id).await?.filter(|room| !room.moderated).and_then(|room| room.party);
    let may = match &seen {
        None => false,
        Some(party) if going => {
            (party.is_public || party.going || party.is_host) && !blocked_from(&dev, &party.host.id).await?
        }
        Some(party) => party.going || party.is_host,
    };
    if !may {
        return not_found(&dev);
    }
    let Some(found) = room(&dev, &id).await? else { return not_found(&dev) };
    let Some(start) = found.scheduled.filter(|_| !found.moderated) else { return not_found(&dev) };
    let now = At::now();
    if found.closed || start.0 + 3 * 3_600_000 <= now.0 {
        return Ok(dev.error_as("party_closed", "This party is closed.", 409));
    }
    if going {
        // A reminder whose time is past is marked as sent, so that a late answer is not told "now".
        let reminded = (now.0 >= start.0 - 15 * 60_000).then_some(now);
        let started = (now.0 >= start.0).then_some(now);
        let sql = r#"insert into rmhtube_room_rsvp ("roomId", "userId", "createdAt", "remindedAt", "startedNotifiedAt")
            values ($1, $2, $3, $4, $5) on conflict do nothing"#;
        let args: [&dyn Arg; 5] = [&id, &dev.user_id, &now, &reminded, &started];
        dev.db.all("v1.party.join", sql, &args).await?;
    } else {
        let sql = r#"delete from rmhtube_room_rsvp where "roomId" = $1 and "userId" = $2"#;
        dev.db.all("v1.party.leave", sql, &[&id, &dev.user_id]).await?;
    }
    match room(&dev, &id).await?.and_then(|room| room.party) {
        Some(party) => dev.json(&party),
        None => not_found(&dev),
    }
}

// ─── Tournaments ─────────────────────────────────────────────────────────

/// `refusalOf`, with the words its `MESSAGES` has for the refusals met here.
fn refused(dev: &Dev, status: u16, why: &str) -> Result<Reply, Fail> {
    let code = match status {
        404 => "not_found",
        403 => "forbidden",
        _ => "conflict",
    };
    Ok(dev.error_as(code, why, status))
}

async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    let sql = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("v1.tournament.lock", sql, &[&key]).await?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckedIn {
    tournament_id: String,
    checked_in: bool,
}

/// `checkIn`. A refusal rolls back, the touch of the tournament with it.
async fn check_in(dev: Dev) -> Result<Reply, Fail> {
    let id = said!(dev, body::path(&dev, "id", 64)).to_owned();
    let tx = dev.db.begin().await?;
    lock(&tx, &format!("tournament:{id}")).await?;
    let sql = r#"select status::text, "checkInMinutes", "startsAt" from tournament where id = $1"#;
    let Some(row) = tx.one("v1.checkIn.tournament", sql, &[&id]).await? else {
        return refused(&dev, 404, "Not found.");
    };
    if row.try_get::<_, &str>(0)? != "REGISTRATION" {
        return refused(&dev, 409, "Check-in is closed.");
    }
    let now = At::now();
    let sql = r#"update tournament set "updatedAt" = $2 where id = $1 and status::text = 'REGISTRATION' returning 1"#;
    if tx.all("v1.checkIn.claim", sql, &[&id, &now]).await?.is_empty() {
        return refused(&dev, 409, "Check-in is closed.");
    }
    let Some(minutes) = row.try_get::<_, Option<i32>>(1)? else {
        return refused(&dev, 409, "This tournament has no check-in.");
    };
    let opens = row.try_get::<_, Option<At>>(2)?.map(|at| at.plus(-i64::from(minutes) * 60_000));
    if opens.is_none_or(|opens| now.0 < opens.0) {
        return refused(&dev, 409, "Check-in has not opened yet.");
    }
    let sql = r#"update tournament_entrant set "checkedInAt" = $3
        where "tournamentId" = $1 and "userId" = $2 and "checkedInAt" is null returning 1"#;
    if tx.all("v1.checkIn.mark", sql, &[&id, &dev.user_id, &now]).await?.is_empty() {
        let sql = r#"select 1 from tournament_entrant where "tournamentId" = $1 and "userId" = $2"#;
        if tx.all("v1.checkIn.entrant", sql, &[&id, &dev.user_id]).await?.is_empty() {
            return refused(&dev, 404, "You are not registered in this tournament.");
        }
    }
    tx.commit().await?;
    dev.json(&CheckedIn { tournament_id: id, checked_in: true })
}

#[derive(Serialize)]
struct Withdrawn {
    withdrawn: bool,
}

/// `withdrawClaim`: only whoever reported, and only before the report is answered.
async fn withdraw(dev: Dev) -> Result<Reply, Fail> {
    let id = said!(dev, body::path(&dev, "id", 64)).to_owned();
    let match_id = said!(dev, body::path(&dev, "matchId", 64)).to_owned();
    let tx = dev.db.begin().await?;
    lock(&tx, &format!("tournament-match:{match_id}")).await?;
    let sql = r#"select "tournamentId", state::text, "entrantAId", "entrantBId", "claimedAt", "claimedById",
            "disputedAt" from tournament_match where id = $1"#;
    let row = tx.one("v1.withdraw.match", sql, &[&match_id]).await?;
    let Some(row) = row.filter(|row| row.try_get::<_, &str>(0).is_ok_and(|of| of == id)) else {
        return refused(&dev, 404, "Not found.");
    };
    let sql = r#"select status::text from tournament where id = $1"#;
    let Some(tournament) = tx.one("v1.withdraw.tournament", sql, &[&id]).await? else {
        return refused(&dev, 404, "Not found.");
    };
    let state: &str = row.try_get(1)?;
    if state == "CANCELLED" {
        return refused(&dev, 409, "This match was cancelled with its tournament.");
    }
    if tournament.try_get::<_, &str>(0)? != "LIVE" {
        return refused(&dev, 409, "The tournament is not live.");
    }
    let (a, b): (Option<String>, Option<String>) = (row.try_get(2)?, row.try_get(3)?);
    if !matches!(state, "READY" | "LIVE") || a.is_none() || b.is_none() {
        return refused(&dev, 409, "The match is not ready.");
    }
    let Some(claimed) = row.try_get::<_, Option<At>>(4)? else {
        return refused(&dev, 409, "There is no reported result.");
    };
    let by: Option<String> = row.try_get(5)?;
    if row.try_get::<_, Option<At>>(6)?.is_some() || by.as_deref() != Some(dev.user_id.as_str()) {
        return refused(&dev, 403, "You cannot do this.");
    }
    let sql = r#"update tournament_match set "claimedWinnerId" = null, "claimedById" = null, "claimedAt" = null,
            "disputedAt" = null, "disputedById" = null, "disputeNote" = null, "updatedAt" = $3
        where id = $1 and "claimedAt" = $2 and "disputedAt" is null returning 1"#;
    if tx.all("v1.withdraw.clear", sql, &[&match_id, &claimed, &At::now()]).await?.is_empty() {
        return refused(&dev, 409, "This result was already answered.");
    }
    tx.commit().await?;
    dev.json(&Withdrawn { withdrawn: true })
}

// ─── Scheduled posts ─────────────────────────────────────────────────────

async fn discard(dev: Dev) -> Result<Reply, Fail> {
    let Ok(id) = body::path(&dev, "id", 64) else { return body::invalid(&dev, "Invalid id.") };
    let id = id.to_owned();
    let sql = r#"select "userId", "isCapsule", "publishedId" from scheduled_post where id = $1"#;
    let row = dev.db.one("v1.scheduled.own", sql, &[&id]).await?;
    let Some(row) = row.filter(|row| row.try_get::<_, &str>(0).is_ok_and(|of| of == dev.user_id)) else {
        return Ok(dev.error_as("not_found", "Scheduled post not found.", 404));
    };
    if row.try_get(1)? {
        return Ok(dev.error_as("conflict", "A time capsule is sealed; cancel it on the site.", 409));
    }
    if row.try_get::<_, Option<String>>(2)?.is_some_and(|post| !post.is_empty()) {
        return Ok(dev.error_as("conflict", "Already published", 409));
    }
    let sql = r#"delete from scheduled_post
        where id = $1 and "userId" = $2 and "publishedId" is null and not "isCapsule""#;
    dev.db.all("v1.scheduled.discard", sql, &[&id, &dev.user_id]).await?;
    Ok(dev.no_content())
}
