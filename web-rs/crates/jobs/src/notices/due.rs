//! The crons that find what has come due, claim each row, and then tell of it.

use site_api::fail::Fail;
use site_api::js::{self, At};
use site_api::notify::{Category, Notice, Preview};

use super::fanouts::texts;
use super::{system, tell};
use crate::Ctx;

const MINUTE: i64 = 60_000;

/// `sweepStudyBuddy` (`lib/calendar/study-buddy.server.ts`).
pub async fn study_buddy(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    let stale = db
        .all(
            "jobs.studyStale",
            r#"select id, "userId", subject, mode from study_buddy_request
               where status = 'waiting' and "expiresAt" <= $1 limit 500"#,
            &[&now],
        )
        .await?;
    for row in stale {
        let (id, user): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (subject, mode): (String, String) = (row.try_get(2)?, row.try_get(3)?);
        let claimed = db
            .all(
                "jobs.studyExpire",
                "update study_buddy_request set status = 'expired' where id = $1 and status = 'waiting' returning 1",
                &[&id],
            )
            .await?;
        if claimed.is_empty() {
            continue;
        }
        let key = if mode == "now" { "study-buddy-nobody-now" } else { "study-buddy-nobody-slot" };
        let preview = Preview::key(key, vec![("subject", subject.into())]);
        tell(ctx, &system(&user, ("study-buddy", &id), preview, "/rmhstudy")).await?;
    }
    let cutoff = At(now.0 - 7 * js::DAY);
    db.all("jobs.studyMatches", r#"delete from study_buddy_match where "endsAt" < $1"#, &[&cutoff]).await?;
    db.all(
        "jobs.studyRequests",
        r#"delete from study_buddy_request where status <> 'waiting' and "expiresAt" < $1"#,
        &[&cutoff],
    )
    .await?;
    Ok(())
}

/// `fireDueReminders` (`lib/reminders/reminders.server.ts`).
pub async fn reminders(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    let due = db
        .all(
            "jobs.remindersDue",
            r#"select id, "userId", label, url, note from reminder
               where "firedAt" is null and "remindAt" <= $1 order by "remindAt" asc limit 500"#,
            &[&now],
        )
        .await?;
    for row in due {
        let (id, user): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (label, url): (String, String) = (row.try_get(2)?, row.try_get(3)?);
        let note: Option<String> = row.try_get(4)?;
        let claimed = db
            .all(
                "jobs.reminderClaim",
                r#"update reminder set "firedAt" = $2 where id = $1 and "firedAt" is null returning 1"#,
                &[&id, &now],
            )
            .await?;
        if claimed.is_empty() {
            continue;
        }
        let preview = match note.as_deref().filter(|note| !note.is_empty()) {
            Some(note) => Preview::key("reminder-note", vec![("label", label.as_str().into()), ("note", note.into())]),
            None => Preview::Text(&label),
        };
        tell(ctx, &system(&user, ("reminder", &id), preview, &url)).await?;
    }
    let old = At(now.0 - 30 * js::DAY);
    if let Err(error) = db.all("jobs.remindersOld", r#"delete from reminder where "firedAt" < $1"#, &[&old]).await {
        eprintln!("[reminders] old rows not deleted: {error:?}");
    }
    Ok(())
}

/// `runPartyReminders` (`lib/rmhtube/parties.server.ts`).
pub async fn party_reminders(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    let expired = At(now.0 - 180 * MINUTE);
    db.all(
        "jobs.partyClose",
        r#"update rmhtube_room r set "closedAt" = $2, "updatedAt" = $2 where "closedAt" is null and "scheduledFor" < $1
             and not exists (select 1 from rmhtube_room_member m where m."roomId" = r.id)"#,
        &[&expired, &now],
    )
    .await?;
    let rooms = db
        .all(
            "jobs.partyRooms",
            r#"select id, name, "scheduledFor" from rmhtube_room
               where "closedAt" is null and "scheduledFor" >= $1 and "scheduledFor" <= $2"#,
            &[&expired, &At(now.0 + 15 * MINUTE)],
        )
        .await?;
    for room in rooms {
        let id: String = room.try_get(0)?;
        let name: Option<String> = room.try_get(1)?;
        let name = name.as_deref().map(js::trim).filter(|name| !name.is_empty()).unwrap_or("Watch party");
        let starts: At = room.try_get(2)?;
        // `reminderPhase`: the earlier reminder is not sent about a party that is under way.
        if now.0 >= starts.0 + 180 * MINUTE {
            continue;
        }
        let (column, key) = if now.0 >= starts.0 {
            (r#""startedNotifiedAt""#, "party-starting-now")
        } else {
            (r#""remindedAt""#, "party-starting-soon")
        };
        let owed = texts(
            ctx,
            "jobs.partyOwed",
            &format!(r#"select "userId" from rmhtube_room_rsvp where "roomId" = $1 and {column} is null"#),
            &[&id],
        )
        .await?;
        let link = format!("/rmhtube/{id}");
        for user in owed {
            let claimed = db
                .all(
                    "jobs.partyClaim",
                    &format!(
                        r#"update rmhtube_room_rsvp set {column} = $3
                           where "roomId" = $1 and "userId" = $2 and {column} is null returning 1"#
                    ),
                    &[&id, &user, &now],
                )
                .await?;
            if claimed.is_empty() {
                continue;
            }
            let preview = Preview::key(key, vec![("name", name.into())]);
            let notice = system(&user, ("rmhtube_party", &id), preview, &link);
            tell(ctx, &Notice { category: Some(Category::Events), ..notice }).await?;
        }
    }
    Ok(())
}

/// `runCheckInNotices` (`lib/tournaments/checkin.server.ts`): at most 100 tournaments a run.
pub async fn check_in(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    let mut claimed_total = 0_i64;
    for minutes in [10_i32, 15, 30, 60] {
        let room = 100 - claimed_total;
        if room <= 0 {
            break;
        }
        let due = db
            .all(
                "jobs.checkInDue",
                r#"select id, name from tournament where status = 'REGISTRATION' and "checkInMinutes" = $1
                     and "checkInNoticeAt" is null and "startsAt" <= $2 order by "startsAt" asc limit $3"#,
                &[&minutes, &At(now.0 + i64::from(minutes) * MINUTE), &room],
            )
            .await?;
        for row in due {
            let (id, name): (String, String) = (row.try_get(0)?, row.try_get(1)?);
            let claimed = db
                .all(
                    "jobs.checkInClaim",
                    r#"update tournament set "checkInNoticeAt" = $3, "updatedAt" = $3 where id = $1
                         and status = 'REGISTRATION' and "checkInMinutes" = $2 and "checkInNoticeAt" is null returning 1"#,
                    &[&id, &minutes, &now],
                )
                .await?;
            if claimed.is_empty() {
                continue;
            }
            claimed_total += 1;
            let entrants = texts(
                ctx,
                "jobs.checkInEntrants",
                r#"select "userId" from tournament_entrant where "tournamentId" = $1"#,
                &[&id],
            )
            .await?;
            let link = format!("/tournaments/{id}");
            for user in entrants {
                let preview = Preview::key("tournament-checkin-open", vec![("name", name.as_str().into())]);
                tell(ctx, &system(&user, ("tournament_checkin", &id), preview, &link)).await?;
            }
        }
    }
    Ok(())
}

/// `runScheduleNotices` (`lib/tournaments/scheduling.server.ts`): the match in an hour, then the deadline in twelve.
pub async fn match_schedule(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    // (column of the time, hours of warning, column claimed, more of the pick, of the claim, entity, notice)
    let kinds = [
        ("scheduledAt", 1, "remindedAt", "", r#"m."scheduledAt" = $3"#, "match-reminder", "tournament-match-in-hour"),
        (
            "deadlineAt",
            12,
            "deadlineNoticeAt",
            r#"and m."claimedAt" is null"#,
            r#"m."claimedAt" is null and $3::timestamp is not null"#,
            "match-deadline",
            "tournament-match-due-soon",
        ),
    ];
    for (time, hours, claim, extra, more, entity, key) in kinds {
        let matches = db
            .all(
                "jobs.matchDue",
                &format!(
                    r#"select m.id, t.id, t.name, a."userId", b."userId", m."{time}" from tournament_match m
                         join tournament t on t.id = m."tournamentId"
                         left join tournament_entrant a on a.id = m."entrantAId"
                         left join tournament_entrant b on b.id = m."entrantBId"
                       where m.state in ('READY', 'LIVE') and t.status = 'LIVE' and m."{claim}" is null {extra}
                         and m."{time}" > $1 and m."{time}" <= $2 order by m."{time}" asc limit 100"#
                ),
                &[&now, &At(now.0 + hours * 60 * MINUTE)],
            )
            .await?;
        for row in matches {
            let (id, tournament, name): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let (a, b): (Option<String>, Option<String>) = (row.try_get(3)?, row.try_get(4)?);
            let at: At = row.try_get(5)?;
            let claimed = db
                .all(
                    "jobs.matchClaim",
                    &format!(
                        r#"update tournament_match m set "{claim}" = $2, "updatedAt" = $2 where m.id = $1
                             and m.state in ('READY', 'LIVE') and m."{claim}" is null and {more} returning 1"#
                    ),
                    &[&id, &now, &at],
                )
                .await?;
            if claimed.is_empty() {
                continue;
            }
            let link = format!("/tournaments/{tournament}");
            let b = b.filter(|b| a.as_ref() != Some(b));
            for user in [a, b].into_iter().flatten() {
                let preview = Preview::key(key, vec![("name", name.as_str().into())]);
                tell(ctx, &system(&user, (entity, &tournament), preview, &link)).await?;
            }
        }
    }
    Ok(())
}
