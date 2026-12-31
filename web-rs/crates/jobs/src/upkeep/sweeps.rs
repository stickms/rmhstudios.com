//! `media.sweep`, `media.clip-sweep` (`lib/media/sweep*.ts`) and `research.pdf-prune` (`pruneStoredPdfs`): the jobs
//! that delete stored files. When in doubt, keep.

use std::collections::HashSet;
use std::sync::Arc;

use site_api::fail::Fail;
use site_api::js::{At, DAY};
use site_api::storage::{self, Storage};
use tokio::task::JoinSet;

use crate::Ctx;

/// `sweep-policy.ts`: `ORPHAN_TTL_MS`, `DELETED_POST_GRACE_MS`.
const ORPHAN_MS: i64 = DAY;
const DELETED_POST_MS: i64 = 90 * DAY;
/// `SWEEP_ROW_CAP`, `SWEEP_BATCH`, `MAX_SCAN_PAGES`, `REFERENCE_CHUNK`.
const ROW_CAP: usize = 2000;
const BATCH: usize = 200;
const SCAN_PAGES: usize = 5;
const CHUNK: usize = 500;
/// `FEED_IMAGE_PREFIX`, `CARD_SOUND_PREFIX`: the only keys of a row that are ever deleted.
const FEED: &str = "rmharks/";
const CARD_SOUND: &str = "card-sound/";
/// `CLIP_MIN_AGE_MS`, `CLIP_LIST_LIMIT`, `PRONUNCIATION_PREFIX`.
const CLIP_AGE_MS: i64 = 7 * DAY;
const CLIP_LIST: usize = 5000;
const CLIPS: &str = "profile-pronunciation/";
/// `PDF_PREFIX`, `PDF_RETENTION_MS`, `PRUNE_LIST_LIMIT`, `PRUNE_DELETE_LIMIT`, `PRUNE_CONCURRENCY`.
const PDFS: &str = "rmh-research/pdf/";
const PDF_MS: i64 = 30 * DAY;
const PDF_LIST: usize = 100_000;
const PDF_DELETES: usize = 30_000;
const PDF_AT_ONCE: usize = 8;

/// The `media-sweep` flag, as `isFeatureEnabled` reads it for nobody: on only when enabled for everybody. Unreadable is
/// off.
async fn flag_on(ctx: &Ctx) -> bool {
    let row = ctx
        .db
        .one(
            "jobs.sweep.flag",
            r#"select enabled and "rolloutPercent" >= 100 from feature_flag where key = 'media-sweep'"#,
            &[],
        )
        .await;
    matches!(row, Ok(Some(row)) if row.try_get::<_, bool>(0).unwrap_or(false))
}

/// What a row may be a target by (`candidateWhere`): `$1` the orphan cutoff, `$2` the deleted post's.
const CANDIDATE: &str = r#"(
    (m.status = 'PENDING' and m."createdAt" < $1)
    or exists (select 1 from rmheet p where p.id = m."postId" and p."deletedAt" is not null and p."deletedAt" < $2)
    or (m.status = 'ATTACHED' and m."postId" is null and m."attachedAt" is not null and m."createdAt" < $2))"#;

/// `referencedUrls`: which of `$1` something still shows.
const REFERENCED: &str = r#"
    select u from unnest($1::text[]) as u where
       exists (select 1 from scheduled_post where "publishedId" is null and "imageUrls" && array[u])
    or exists (select 1 from flashcard where "frontImageUrl" = u or "backImageUrl" = u
                                          or "frontSoundUrl" = u or "backSoundUrl" = u)
    or exists (select 1 from build_screenshot where url = u)
    or exists (select 1 from user_build where "thumbnailUrl" = u)
    or exists (select 1 from rmheet where "deletedAt" is null and "imageUrls" && array[u])
    or exists (select 1 from feed_announcement where "imageUrls" && array[u])
    or exists (select 1 from chat_message where "imageUrls" && array[u])
    or exists (select 1 from scheduled_chat_message where "imageUrls" && array[u])
    or exists (select 1 from email_campaign where "imageUrls" && array[u])
    or exists (select 1 from home_listing where images && array[u])
    or exists (select 1 from site_era where "imageUrl" = u)"#;

struct Target {
    id: String,
    key: String,
    url: String,
    at: At,
}

async fn referenced(ctx: &Ctx, rows: &[Target]) -> Result<HashSet<String>, Fail> {
    let urls: Vec<String> = rows.iter().map(|row| row.url.clone()).collect::<HashSet<_>>().into_iter().collect();
    let mut kept = HashSet::new();
    for chunk in urls.chunks(CHUNK) {
        for row in ctx.db.all("jobs.sweep.referenced", REFERENCED, &[&chunk.to_vec()]).await? {
            kept.insert(row.try_get(0)?);
        }
    }
    Ok(kept)
}

fn sweepable(key: &str) -> bool {
    !key.contains("..") && [FEED, CARD_SOUND].iter().any(|prefix| key.starts_with(prefix) && key.len() > prefix.len())
}

/// `variantKeysFor` for the keys that are swept: of the surfaces stored under `rmharks/`, only the flashcard's has a
/// smaller size (400) beside the one a row names. A new size in `lib/media/ingest.server.ts` is a change here.
fn variants(key: &str) -> Vec<String> {
    if !key.starts_with(FEED) {
        return Vec::new();
    }
    let slash = key.rfind('/').unwrap_or(0);
    let at = key.rfind('.').filter(|dot| *dot > slash).unwrap_or(key.len());
    vec![format!("{}-400{}", &key[..at], &key[at..])]
}

/// `sweepMedia`: the oldest rows that are targets, a batch at a time, each batch looked at again just before its first
/// delete. A row's objects go before the row, and a row whose delete failed stays for the next run.
pub async fn media(ctx: &Ctx) -> Result<(), Fail> {
    if !flag_on(ctx).await {
        return Ok(());
    }
    let orphan = ctx.now.plus(-ORPHAN_MS);
    let gone = ctx.now.plus(-DELETED_POST_MS);
    let page = format!(
        r#"select m.id, m.key, m.url, m."createdAt" from "Media" m
           where {CANDIDATE} and ($3::timestamp is null or (m."createdAt", m.id) > ($3, $4))
           order by m."createdAt", m.id limit $5"#
    );
    let again =
        format!(r#"select m.id, m.key, m.url, m."createdAt" from "Media" m where m.id = any($3) and {CANDIDATE}"#);

    let mut targets: Vec<Target> = Vec::new();
    let mut after: (Option<At>, String) = (None, String::new());
    let mut capped = false;
    for number in 0..SCAN_PAGES {
        if capped || ctx.stopping.borrow().to_owned() {
            break;
        }
        let found =
            ctx.db.all("jobs.sweep.page", &page, &[&orphan, &gone, &after.0, &after.1, &(ROW_CAP as i64)]).await?;
        let rows = found
            .iter()
            .map(|row| {
                let (id, key, url, at) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
                Ok(Target { id, key, url, at })
            })
            .collect::<Result<Vec<_>, Fail>>()?;
        let Some(last) = rows.last() else { break };
        after = (Some(last.at), last.id.clone());
        let full = rows.len() == ROW_CAP;
        let kept = referenced(ctx, &rows).await?;
        for row in rows {
            if !sweepable(&row.key) || kept.contains(&row.url) {
                continue;
            }
            if targets.len() >= ROW_CAP {
                capped = true;
                break;
            }
            targets.push(row);
        }
        if !full {
            break;
        }
        capped |= number == SCAN_PAGES - 1;
    }

    let store = Storage::from_env();
    let (mut deleted, mut failed) = (0, 0);
    for planned in targets.chunks(BATCH) {
        if *ctx.stopping.borrow() {
            break;
        }
        let ids: Vec<String> = planned.iter().map(|row| row.id.clone()).collect();
        let fresh = ctx.db.all("jobs.sweep.again", &again, &[&orphan, &gone, &ids]).await?;
        let still = fresh.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
        let kept = referenced(ctx, planned).await?;
        let mut done: Vec<String> = Vec::new();
        for row in planned.iter().filter(|row| still.contains(&row.id) && !kept.contains(&row.url)) {
            let mut keys = variants(&row.key);
            keys.push(row.key.clone());
            let mut all = Ok(());
            for key in &keys {
                all = store.delete(key).await;
                if all.is_err() {
                    break;
                }
            }
            match all {
                Ok(()) => {
                    for key in &keys {
                        storage::purge(key).await;
                    }
                    done.push(row.id.clone());
                }
                Err(error) => {
                    failed += 1;
                    eprintln!("[jobs] media-sweep: an object could not be deleted: {error:?}");
                }
            }
        }
        if done.is_empty() {
            continue;
        }
        match ctx.db.all("jobs.sweep.rows", r#"delete from "Media" where id = any($1)"#, &[&done]).await {
            Ok(_) => deleted += done.len(),
            Err(error) => {
                failed += done.len();
                eprintln!("[jobs] media-sweep: a batch's rows could not be removed: {error:?}");
            }
        }
    }
    // Counts only: never a key or a member.
    eprintln!("[jobs] media-sweep: targets={} deleted={deleted} failed={failed} capped={capped}", targets.len());
    Ok(())
}

/// `sweepPronunciationClips`: clips that no profile names and that were written more than a week ago.
pub async fn clips(ctx: &Ctx) -> Result<(), Fail> {
    if !flag_on(ctx).await {
        return Ok(());
    }
    let store = Storage::from_env();
    let entries = store.list(CLIPS, CLIP_LIST).await?;
    let old: Vec<String> = entries
        .into_iter()
        .filter(|(key, at)| {
            key.starts_with(CLIPS) && key.len() > CLIPS.len() && at.is_some_and(|at| ctx.now.0 - at.0 > CLIP_AGE_MS)
        })
        .map(|(key, _)| key)
        .collect();
    let mut named: HashSet<String> = HashSet::new();
    for chunk in old.chunks(CHUNK) {
        let sql = r#"select "pronunciationKey" from profile_plus where "pronunciationKey" = any($1)"#;
        for row in ctx.db.all("jobs.sweep.clips", sql, &[&chunk.to_vec()]).await? {
            named.insert(row.try_get(0)?);
        }
    }
    let (mut deleted, mut failed) = (0, 0);
    for key in old.iter().filter(|key| !named.contains(*key)) {
        match store.delete(key).await {
            Ok(()) => {
                storage::purge(key).await;
                deleted += 1;
            }
            Err(error) => {
                failed += 1;
                eprintln!("[jobs] clip-sweep: a clip could not be deleted: {error:?}");
            }
        }
    }
    eprintln!("[jobs] clip-sweep: deleted={deleted} failed={failed}");
    Ok(())
}

/// The reader's stored PDFs and their notes older than 30 days, oldest first. One storage gave no time for is kept.
pub async fn pdfs(ctx: &Ctx) -> Result<(), Fail> {
    let store = Arc::new(Storage::from_env());
    let entries = store.list(PDFS, PDF_LIST).await?;
    let listed = entries.len();
    let mut old: Vec<(String, i64)> = entries
        .into_iter()
        .filter(|(key, _)| key.starts_with(PDFS))
        .filter_map(|(key, at)| at.filter(|at| ctx.now.0 - at.0 > PDF_MS).map(|at| (key, at.0)))
        .collect();
    old.sort_by_key(|(_, at)| *at);
    let expired = old.len();
    old.truncate(PDF_DELETES);
    let (mut deleted, mut failed) = (0, 0);
    for batch in old.chunks(PDF_AT_ONCE) {
        if *ctx.stopping.borrow() {
            break;
        }
        let mut deleting = JoinSet::new();
        for (key, _) in batch {
            let (store, key) = (store.clone(), key.clone());
            deleting.spawn(async move { store.delete(&key).await });
        }
        while let Some(done) = deleting.join_next().await {
            match done {
                Ok(Ok(())) => deleted += 1,
                _ => failed += 1,
            }
        }
    }
    let capped = listed >= PDF_LIST;
    eprintln!(
        "[jobs] research-pdf-prune: listed={listed} expired={expired} deleted={deleted} failed={failed} capped={capped}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_feed_keys_have_a_smaller_size() {
        assert_eq!(variants("rmharks/a.b.webp"), ["rmharks/a.b-400.webp"]);
        assert_eq!(variants("rmharks/x.y/a"), ["rmharks/x.y/a-400"]);
        assert!(variants("card-sound/a.mp3").is_empty());
        assert!(!sweepable("rmharks/../x") && !sweepable("rmharks/") && !sweepable("user-avatars/a"));
    }
}
