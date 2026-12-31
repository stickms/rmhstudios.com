//! `account.after-erasure` (`handleAfterErasureJob`, lib/account/after-erasure-jobs.server.ts): what follows the
//! erasure transaction, which stays Node's. The same six steps in the same order: two drop caches, four take the
//! member's name out of match records. One that fails does not stop the rest, the job then fails naming them, and the
//! queue retries it. Each step changes nothing when run again.

use std::time::Duration;

use serde_json::Value;
use site_api::db::Arg;
use site_api::fail::Fail;
use site_api::js::{self, DAY, Json};

use crate::Ctx;

const DELETED: &str = "Deleted user";
/// The fields that hold a person's name in a match snapshot.
const NAMES: [&str; 4] = ["name", "userName", "displayName", "handle"];
const BATCH: usize = 50;
/// `GENERATION_TTL_MS` of the RMH Music Daily board's cache.
const GENERATION: Duration = Duration::from_millis(3 * DAY as u64);

pub async fn after(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let Some(user) = data.get("userId").and_then(Value::as_str) else {
        return Err(Fail::broke("account.after-erasure was sent no userId"));
    };
    let user = user.to_owned();
    let mut failed: Vec<&str> = Vec::new();
    let mut step = |name: &'static str, done: Result<(), Fail>| {
        if done.is_err() {
            failed.push(name);
        }
    };
    step("learner-board-caches", learner_boards(ctx, &user).await);
    step("game-board-caches", game_boards(ctx, &user).await);
    step("match-snapshots", snapshots(ctx, &user).await);
    step(
        "match-game-logs",
        scrub_rows(
            ctx,
            &user,
            r#"select p."matchId" from "rmhbox_match_player" p where p."userId" = $1"#,
            r#"select m."id", m."gameLog"::text from "rmhbox_match" m
               where m."id" = any($1) and m."gameLog" is not null"#,
            r#"update "rmhbox_match" set "gameLog" = $1::text::jsonb where "id" = $2"#,
        )
        .await,
    );
    step(
        "type-match-results",
        scrub_rows(
            ctx,
            &user,
            r#"select p."matchId" from "rmhtype_match_player" p where p."userId" = $1"#,
            r#"select m."id", m."results"::text from "rmhtype_match" m where m."id" = any($1)"#,
            r#"update "rmhtype_match" set "results" = $1::text::jsonb where "id" = $2"#,
        )
        .await,
    );
    step(
        "altair-match-results",
        scrub_rows(
            ctx,
            &user,
            r#"select p."matchId" from "altair_match_player" p where p."userId" = $1"#,
            r#"select m."id", m."results"::text from "altair_match" m
               where m."id" = any($1) and m."results" is not null"#,
            r#"update "altair_match" set "results" = $1::text::jsonb where "id" = $2"#,
        )
        .await,
    );
    if failed.is_empty() {
        return Ok(());
    }
    // Step names only: nothing of the member goes into the log.
    Err(Fail::broke(format_args!("after-erasure steps failed: {}", failed.join(", "))))
}

/// The cache, once Redis answers. A process that has only just made it is not connected yet, and a command sent then
/// is dropped without a word. A step that cannot reach Redis fails, and is tried again.
async fn connected(ctx: &Ctx) -> Result<&std::sync::Arc<site_api::App>, Fail> {
    let app = ctx.app().await?;
    if let Some(redis) = &app.redis {
        let mut tries = 0;
        while !redis.sent("jobs:ping", b"").await {
            tries += 1;
            if tries > 100 {
                return Err(Fail::broke("Redis does not answer"));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    Ok(app)
}

/// `dropLearnerBoardCaches`: the boards of today and yesterday, by their generation, and the member's friends list.
async fn learner_boards(ctx: &Ctx, user: &str) -> Result<(), Fail> {
    let app = connected(ctx).await?;
    for moment in [ctx.now, ctx.now.plus(-DAY)] {
        let iso = moment.to_string();
        let board = format!("rmhmusic:board:{}", iso.get(..10).unwrap_or(&iso));
        if let Some(redis) = &app.redis {
            // The state Redis may be another, and connect later. Adding twice does no harm to a generation.
            let key = format!("{board}:gen");
            let mut tries = 0;
            while redis.incr_by(&key, 1, GENERATION).await.is_none() {
                tries += 1;
                if tries > 100 {
                    return Err(Fail::broke("Redis does not answer"));
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
        app.cache.drop_key(&board).await;
    }
    app.cache.drop_key(&format!("rmhmusic:friends:{user}")).await;
    Ok(())
}

/// `dropGameBoardCaches`.
async fn game_boards(ctx: &Ctx, user: &str) -> Result<(), Fail> {
    connected(ctx).await?.cache.drop_key(&format!("daily-puzzles:stats:{user}")).await;
    Ok(())
}

/// `scrubMatchSnapshots`, its statement as it stands.
async fn snapshots(ctx: &Ctx, user: &String) -> Result<(), Fail> {
    ctx.db
        .all(
            "jobs.erased.snapshots",
            r#"UPDATE "rmhbox_match" m
               SET "results" = (
                 SELECT COALESCE(jsonb_agg(
                   CASE WHEN e.value->>'userId' = $1
                     THEN CASE WHEN e.value->'avatarUrl' IS NOT NULL AND e.value->'avatarUrl' <> 'null'::jsonb
                         THEN jsonb_set(jsonb_set(e.value, '{userName}', to_jsonb($2::text)), '{avatarUrl}', 'null'::jsonb)
                         ELSE jsonb_set(e.value, '{userName}', to_jsonb($2::text)) END
                     ELSE e.value END ORDER BY e.ord), '[]'::jsonb)
                 FROM jsonb_array_elements(m."results") WITH ORDINALITY AS e(value, ord))
               WHERE jsonb_typeof(m."results") = 'array'
                 AND m."id" IN (SELECT p."matchId" FROM "rmhbox_match_player" p WHERE p."userId" = $1)"#,
            &[user, &DELETED],
        )
        .await?;
    Ok(())
}

/// `scrubRows`: a batch of the member's matches at a time, and only a document that changed is written back.
async fn scrub_rows(ctx: &Ctx, user: &String, ids: &str, read: &str, write: &str) -> Result<(), Fail> {
    let ids = ctx.db.all("jobs.erased.ids", ids, &[user]).await?;
    let ids = ids.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    for batch in ids.chunks(BATCH) {
        let batch = batch.to_vec();
        for row in ctx.db.all("jobs.erased.read", read, &[&batch]).await? {
            let id: String = row.try_get(0)?;
            let Some(text) = row.try_get::<_, Option<String>>(1)? else { continue };
            // What cannot be read fails the step: a name must not be left in it without a word.
            let mut doc = Json::parse(text.as_bytes()).ok_or_else(|| Fail::broke("a match record is not readable"))?;
            if scrub(&mut doc, user) {
                let next = js::stringify(&doc).map_err(Fail::broke)?;
                let next = String::from_utf8(next).map_err(Fail::broke)?;
                let args: [&dyn Arg; 2] = [&next, &id];
                ctx.db.all("jobs.erased.write", write, &args).await?;
            }
        }
    }
    Ok(())
}

/// `scrubNamesInJson`: in every object, at any depth, whose `userId` is the member, the name fields read
/// "Deleted user" and `avatarUrl` is null. Whether anything changed.
fn scrub(value: &mut Json, user: &str) -> bool {
    match value {
        Json::Array(items) => items.iter_mut().fold(false, |changed, item| scrub(item, user) | changed),
        Json::Object(fields) => {
            let own = fields.iter().any(|(key, value)| key == "userId" && value.as_str() == Some(user));
            let mut changed = false;
            for (key, value) in fields.iter_mut() {
                // A name is a text and an avatar is replaced whole, so what is inside them comes to the same.
                let name = own && NAMES.contains(&key.as_str()) && value.as_str().is_some_and(|v| v != DELETED);
                if name {
                    *value = Json::String(DELETED.to_owned());
                    changed = true;
                } else if own && key == "avatarUrl" && !value.is_null() {
                    *value = Json::Null;
                    changed = true;
                } else {
                    changed |= scrub(value, user);
                }
            }
            changed
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrubbed(text: &str) -> (bool, String) {
        let mut doc = Json::parse(text.as_bytes()).expect("json");
        let changed = scrub(&mut doc, "me");
        (changed, String::from_utf8(js::stringify(&doc).expect("json")).expect("utf-8"))
    }

    #[test]
    fn only_the_members_objects_change() {
        let (changed, next) = scrubbed(
            r#"{"a":[{"userId":"me","name":"M","handle":7,"avatarUrl":"u","score":1.50,"in":{"name":"kept"}}],
                "b":{"userId":"you","name":"Y","avatarUrl":"v"}}"#,
        );
        assert!(changed);
        assert_eq!(
            next,
            r#"{"a":[{"userId":"me","name":"Deleted user","handle":7,"avatarUrl":null,"score":1.5,"in":{"name":"kept"}}],"b":{"userId":"you","name":"Y","avatarUrl":"v"}}"#
        );
        assert!(!scrubbed(&next).0, "a second run changes nothing");
    }
}
