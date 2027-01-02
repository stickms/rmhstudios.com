//! The media sweep as the desk runs it (`lib/media/sweep.server.ts`, `clip-sweep.server.ts`, `sweep-jobs.server.ts`):
//! what a run would delete, and the run itself. The scheduled runs are Node's worker's.
//!
//! **This deletes files.** Every rule that keeps one is Node's, and a change there is a change here.

use std::collections::HashSet;
use std::time::Instant;

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::storage;
use crate::valid::{No, object, one_of};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/media-sweep/preview", preview).limit(Limit::new(
            "media-sweep-preview",
            10.0,
            60_000,
        )),
        endpoint(Method::POST, "/api/admin/media-sweep/run", run).limit(Limit::new("media-sweep-run", 3.0, 60_000)),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

struct Kind(&'static str);

impl Input for Kind {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<&'static str, No> { object(given.body)?.must("kind", one_of(&["media", "clips"])) };
        read().map(Kind).map_err(|No| Invalid::Body)
    }
}

const DAY: i64 = 86_400_000;
/// Most rows one run takes.
const ROW_CAP: usize = 2000;
const BATCH: usize = 200;
const MAX_SCAN_PAGES: usize = 5;
/// URLs for each reference query, and ids for each count.
const CHUNK: usize = 500;
const SAMPLE_KEYS: usize = 50;
/// The only places a sweep deletes from (`FEED_IMAGE_PREFIX`, `CARD_SOUND_PREFIX`).
const SWEEPABLE: [&str; 2] = ["rmharks/", "card-sound/"];
/// `variantKeysFor` under `rmharks/`: every width below the largest of the surfaces that store there.
const FEED_VARIANTS: [u32; 1] = [400];
const CLIPS: &str = "profile-pronunciation/";
const CLIP_MIN_AGE: i64 = 7 * DAY;
const CLIP_LIST_LIMIT: usize = 5000;

/// `candidateWhere`, of `m`: `$1` is the orphans' cutoff, `$2` the deleted posts'.
const CANDIDATE: &str = r#"((m.status = 'PENDING' and m."createdAt" < $1)
    or exists (select 1 from rmheet p where p.id = m."postId" and p."deletedAt" < $2)
    or (m.status = 'ATTACHED' and m."postId" is null and m."attachedAt" is not null and m."createdAt" < $2))"#;

/// Every place that keeps an upload by its address (`referencedUrls`): those of `$1` that something still names.
const REFERENCED: &str = r#"
    select u from scheduled_post s, unnest(s."imageUrls") u where s."publishedId" is null and s."imageUrls" && $1
    union all select u from flashcard f,
        unnest(array[f."frontImageUrl", f."backImageUrl", f."frontSoundUrl", f."backSoundUrl"]) u
        where f."frontImageUrl" = any($1) or f."backImageUrl" = any($1)
            or f."frontSoundUrl" = any($1) or f."backSoundUrl" = any($1)
    union all select url::text from build_screenshot where url = any($1)
    union all select "thumbnailUrl"::text from user_build where "thumbnailUrl" = any($1)
    union all select u from rmheet r, unnest(r."imageUrls") u where r."deletedAt" is null and r."imageUrls" && $1
    union all select u from feed_announcement a, unnest(a."imageUrls") u where a."imageUrls" && $1
    union all select u from chat_message c, unnest(c."imageUrls") u where c."imageUrls" && $1
    union all select u from scheduled_chat_message q, unnest(q."imageUrls") u where q."imageUrls" && $1
    union all select u from email_campaign e, unnest(e."imageUrls") u where e."imageUrls" && $1
    union all select u from home_listing h, unnest(h.images) u where h.images && $1
    union all select "imageUrl"::text from site_era where "imageUrl" = any($1)"#;

#[derive(Clone)]
struct Target {
    id: String,
    key: String,
    url: String,
}

#[derive(Default, Serialize)]
struct ByRule {
    #[serde(rename = "orphan-pending")]
    orphan: usize,
    #[serde(rename = "soft-deleted-post")]
    soft: usize,
    #[serde(rename = "hard-deleted-post")]
    hard: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Media {
    dry_run: bool,
    scanned: usize,
    kept: usize,
    targets: usize,
    deleted: usize,
    failed: usize,
    by_rule: ByRule,
    capped: bool,
    /// None only for the audit row, which carries no key.
    #[serde(skip_serializing_if = "Option::is_none")]
    sample_keys: Option<Vec<String>>,
    duration_ms: u128,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Clips {
    dry_run: bool,
    listed: usize,
    too_new: usize,
    no_time: usize,
    referenced: usize,
    targets: usize,
    deleted: usize,
    failed: usize,
    capped: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    sample_keys: Option<Vec<String>>,
    duration_ms: u128,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Summary {
    Media(Media),
    Clips(Clips),
}

impl Summary {
    fn samples(&mut self) -> &mut Option<Vec<String>> {
        match self {
            Summary::Media(media) => &mut media.sample_keys,
            Summary::Clips(clips) => &mut clips.sample_keys,
        }
    }
}

#[derive(Serialize)]
struct Answer {
    kind: &'static str,
    summary: Summary,
}

fn sweepable(key: &str) -> bool {
    !key.contains("..") && SWEEPABLE.iter().any(|prefix| key.starts_with(prefix) && key.len() > prefix.len())
}

/// `variantKey`: `-<width>` before the extension.
fn variant_key(key: &str, width: u32) -> String {
    let at = match (key.rfind('.'), key.rfind('/')) {
        (Some(dot), slash) if slash.is_none_or(|slash| dot > slash) => dot,
        _ => key.len(),
    };
    format!("{}-{width}{}", &key[..at], &key[at..])
}

async fn referenced(ctx: &Ctx, targets: &[Target]) -> Result<HashSet<String>, Fail> {
    let mut urls: Vec<&str> = targets.iter().map(|target| target.url.as_str()).collect();
    urls.sort_unstable();
    urls.dedup();
    let mut kept = HashSet::new();
    for chunk in urls.chunks(CHUNK) {
        for row in &ctx.db.all("media.referenced", REFERENCED, &[&chunk]).await? {
            kept.extend(row.try_get::<_, Option<String>>(0)?);
        }
    }
    Ok(kept)
}

fn target(row: &tokio_postgres::Row) -> Result<Target, Fail> {
    Ok(Target { id: row.try_get(0)?, key: row.try_get(1)?, url: row.try_get(2)? })
}

async fn sweep_media(ctx: &Ctx, dry_run: bool) -> Result<Media, Fail> {
    let started = Instant::now();
    let now = At::now();
    let (orphan, deleted_post) = (now.plus(-DAY), now.plus(-90 * DAY));

    // `collectTargets`: rows that something keeps do not count, and more pages are read for them.
    let page_sql = format!(
        r#"select m.id, m.key, m.url from "Media" m where {CANDIDATE}
            and ($3::text is null or (m."createdAt", m.id) > (select "createdAt", id from "Media" where id = $3))
            order by m."createdAt", m.id limit 2000"#
    );
    let (mut targets, mut scanned, mut kept, mut capped) = (Vec::<Target>::new(), 0, 0, false);
    let mut after: Option<String> = None;
    for page in 0..MAX_SCAN_PAGES {
        if capped {
            break;
        }
        let rows = ctx.db.all("media.sweepPage", &page_sql, &[&orphan, &deleted_post, &after]).await?;
        if rows.is_empty() {
            break;
        }
        scanned += rows.len();
        let rows = rows.iter().map(target).collect::<Result<Vec<_>, _>>()?;
        let named = referenced(ctx, &rows).await?;
        let full = rows.len() >= ROW_CAP;
        after = rows.last().map(|last| last.id.clone());
        for row in rows {
            if !sweepable(&row.key) || named.contains(&row.url) {
                kept += 1;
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
        if page == MAX_SCAN_PAGES - 1 {
            capped = true;
        }
    }

    let mut by_rule = ByRule::default();
    for chunk in targets.chunks(CHUNK) {
        let ids: Vec<&str> = chunk.iter().map(|target| target.id.as_str()).collect();
        let sql = r#"select status::text, "postId" is null from "Media" where id = any($1)"#;
        for row in &ctx.db.all("media.sweepRules", sql, &[&ids]).await? {
            if row.try_get::<_, &str>(0)? == "PENDING" {
                by_rule.orphan += 1;
            } else if row.try_get(1)? {
                by_rule.hard += 1;
            } else {
                by_rule.soft += 1;
            }
        }
    }

    let sample = if dry_run { targets.iter().take(SAMPLE_KEYS).map(|t| t.key.clone()).collect() } else { Vec::new() };
    let mut summary = Media {
        dry_run,
        scanned,
        kept,
        targets: targets.len(),
        deleted: 0,
        failed: 0,
        by_rule,
        capped,
        sample_keys: Some(sample),
        duration_ms: 0,
    };

    if !dry_run {
        let still_sql = format!(r#"select m.id from "Media" m where m.id = any($3) and {CANDIDATE}"#);
        for planned in targets.chunks(BATCH) {
            // Checked again just before the first delete: an upload attached or named meanwhile stays.
            let ids: Vec<&str> = planned.iter().map(|target| target.id.as_str()).collect();
            let mut still = HashSet::new();
            for row in &ctx.db.all("media.stillTargets", &still_sql, &[&orphan, &deleted_post, &ids]).await? {
                still.insert(row.try_get::<_, String>(0)?);
            }
            let named = referenced(ctx, planned).await?;
            let batch: Vec<&Target> =
                planned.iter().filter(|t| still.contains(&t.id) && !named.contains(&t.url)).collect();
            summary.kept += planned.len() - batch.len();
            let mut gone = Vec::new();
            for target in batch {
                match remove_media(ctx, &target.key).await {
                    Ok(()) => gone.push(target.id.as_str()),
                    Err(error) => {
                        summary.failed += 1;
                        eprintln!("[sweep] failed to delete an object: {error:?}");
                    }
                }
            }
            if gone.is_empty() {
                continue;
            }
            let sql = r#"delete from "Media" where id = any($1)"#;
            match ctx.db.all("media.sweepRows", sql, &[&gone]).await {
                Ok(_) => summary.deleted += gone.len(),
                Err(error) => {
                    summary.failed += gone.len();
                    eprintln!("[sweep] failed to remove the rows of a batch: {error:?}");
                }
            }
        }
    }
    summary.duration_ms = started.elapsed().as_millis();
    Ok(summary)
}

/// A row's object, its smaller variants first: if one stays, so does the row, and the next run tries again.
async fn remove_media(ctx: &Ctx, key: &str) -> Result<(), Fail> {
    let mut keys: Vec<String> = Vec::new();
    if key.starts_with(SWEEPABLE[0]) {
        keys.extend(FEED_VARIANTS.iter().map(|width| variant_key(key, *width)));
    }
    keys.push(key.to_owned());
    for key in &keys {
        ctx.storage.delete(key).await?;
    }
    for key in &keys {
        storage::purge(key).await;
    }
    Ok(())
}

async fn sweep_clips(ctx: &Ctx, dry_run: bool) -> Result<Clips, Fail> {
    let started = Instant::now();
    let now = At::now();
    let entries = ctx.storage.list(CLIPS, CLIP_LIST_LIMIT).await?;
    let (mut no_time, mut too_new, mut old) = (0, 0, Vec::new());
    for (key, written) in &entries {
        if !key.starts_with(CLIPS) || key.len() == CLIPS.len() {
            continue;
        }
        match written {
            None => no_time += 1,
            Some(written) if now.0 - written.0 <= CLIP_MIN_AGE => too_new += 1,
            Some(_) => old.push(key.clone()),
        }
    }
    let mut named = HashSet::new();
    for chunk in old.chunks(CHUNK) {
        let sql = r#"select "pronunciationKey"::text from profile_plus where "pronunciationKey" = any($1)"#;
        for row in &ctx.db.all("profilePlus.clips", sql, &[&chunk]).await? {
            named.extend(row.try_get::<_, Option<String>>(0)?);
        }
    }
    let targets: Vec<&String> = old.iter().filter(|key| !named.contains(*key)).collect();
    let sample =
        if dry_run { targets.iter().take(SAMPLE_KEYS).map(|key| (*key).clone()).collect() } else { Vec::new() };
    let mut summary = Clips {
        dry_run,
        listed: entries.len(),
        too_new,
        no_time,
        referenced: old.len() - targets.len(),
        targets: targets.len(),
        deleted: 0,
        failed: 0,
        capped: entries.len() >= CLIP_LIST_LIMIT,
        sample_keys: Some(sample),
        duration_ms: 0,
    };
    if !dry_run {
        for key in targets {
            match ctx.storage.delete(key).await {
                Ok(()) => {
                    storage::purge(key).await;
                    summary.deleted += 1;
                }
                Err(error) => {
                    summary.failed += 1;
                    eprintln!("[clip-sweep] failed to delete a clip: {error:?}");
                }
            }
        }
    }
    summary.duration_ms = started.elapsed().as_millis();
    Ok(summary)
}

async fn sweep(ctx: &Ctx, kind: &str, dry_run: bool) -> Result<Summary, Fail> {
    Ok(if kind == "media" {
        Summary::Media(sweep_media(ctx, dry_run).await?)
    } else {
        Summary::Clips(sweep_clips(ctx, dry_run).await?)
    })
}

async fn preview(ctx: Ctx, Kind(kind): Kind) -> Result<Reply, Fail> {
    Reply::json(&Answer { kind, summary: sweep(&ctx, kind, true).await? })
}

/// Works with the flag off. One audit row when the run is done, of counts only; one that cannot be written is a 500.
async fn run(ctx: Ctx, Kind(kind): Kind) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let mut summary = sweep(&ctx, kind, false).await?;
    let samples = summary.samples().take();
    let detail = String::from_utf8(js::stringify(&summary).map_err(Fail::broke)?).map_err(Fail::broke)?;
    *summary.samples() = samples;
    eprintln!("[media-sweep] {kind} {detail}");
    let action = if kind == "media" { "media_sweep_run" } else { "media_clip_sweep_run" };
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, 'media-sweep', null, $4)"#;
    let detail = js::stored(&detail, 500);
    ctx.db.all("adminAuditLog.create", sql, &[&id::cuid(), &me, &action, &detail]).await?;
    Reply::json(&Answer { kind, summary })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_feed_pictures_and_card_sounds_go() {
        assert!(sweepable("rmharks/a.webp") && sweepable("card-sound/a"));
        assert!(!sweepable("rmharks/") && !sweepable("rmharks/../x") && !sweepable("albums/a.webp") && !sweepable(""));
        assert_eq!(variant_key("rmharks/a-1x2.webp", 400), "rmharks/a-1x2-400.webp");
        assert_eq!(variant_key("rmharks.d/a", 400), "rmharks.d/a-400");
    }
}
