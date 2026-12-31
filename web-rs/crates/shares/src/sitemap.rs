//! The sitemap's sections (`lib/sitemap.server.ts`). Every predicate is that file's public one: change them together.
//! The `pages` section is the build's, written by `scripts/web-rs/bridge.ts` from the TypeScript lists themselves.

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;

use crate::xml;

/// `SITEMAP_CHUNK_SIZE`.
pub const CHUNK: usize = 40_000;

/// In the order the index lists them.
pub const SECTIONS: [&str; 9] =
    ["builds", "community", "content", "homes", "jobs", "medschools", "pages", "posts", "users"];

/// The most rows a section lists.
fn cap(section: &str) -> usize {
    match section {
        "users" | "posts" => 200_000,
        "builds" | "content" => 100_000,
        "medschools" => 1_000,
        "pages" => 10_000,
        _ => 50_000,
    }
}

const USERS: &str = r#"from "user" where handle is not null and "postCount" > 0 and "isBot" = false
    and ("bannedUntil" is null or "bannedUntil" < $1)"#;
const POSTS: &str = r#"from rmheet p join "user" u on u.id = p."userId"
    where p.audience::text = 'PUBLIC' and p."deletedAt" is null and p."communityId" is null
      and (p."unlockPrice" is null or p."unlockPrice" = 0) and p."originalId" is null
      and u.handle is not null and u."isBot" = false"#;
const JOBS: &str = r#"from ladder_job j join ladder_company c on c.id = j."companyId"
    where j."ownerId" is null and j.status::text = 'active'
      and j."earlyCareerClassification"::text in ('yes', 'probable') and c.enabled = true"#;

/// The tables of the sections that are several in one list, each with how its rows are written.
struct Part {
    from: &'static str,
    /// The path, then the moment, as `path` and `changed`.
    select: &'static str,
    order: &'static str,
    often: &'static str,
    priority: &'static str,
}

const fn part(
    select: &'static str,
    from: &'static str,
    order: &'static str,
    often: &'static str,
    priority: &'static str,
) -> Part {
    Part { from, select, order, often, priority }
}

/// `$1` is now, in every one that asks.
const CONTENT: [Part; 6] = [
    part(
        r#"'/blog/' || slug as path, "updatedAt" as changed"#,
        r#"from blog_post where status = 'published' and "publishedAt" <= $1 and "newsroomOnly" = false"#,
        r#""updatedAt" desc, id desc"#,
        "monthly",
        "0.6",
    ),
    part(
        r#"'/news/' || slug as path, "updatedAt" as changed"#,
        "from news_article where status::text = 'PUBLISHED' and origin::text = 'EDITORIAL'",
        r#""updatedAt" desc, id desc"#,
        "monthly",
        "0.5",
    ),
    part(
        r#"'/library/' || slug as path, "createdAt" as changed"#,
        "from library_document where hidden = false and reported = false",
        r#""createdAt" desc, id desc"#,
        "monthly",
        "0.6",
    ),
    part(
        r#"'/library/albums/' || slug as path, "updatedAt" as changed"#,
        "from album",
        r#""updatedAt" desc, id desc"#,
        "monthly",
        "0.4",
    ),
    part(
        r#"'/games/' || "gameId" || '/guides/' || id as path, "updatedAt" as changed"#,
        r#"from game_guide where published = true and "moderatedAt" is null"#,
        r#""updatedAt" desc, id desc"#,
        "monthly",
        "0.5",
    ),
    part(
        r#"'/c/' || c.slug || '/wiki/' || w.slug as path, w."updatedAt" as changed"#,
        r#"from community_page w join community c on c.id = w."communityId"
           where c."isPrivate" = false and c."delistedAt" is null"#,
        r#"w."updatedAt" desc, w.id desc"#,
        "weekly",
        "0.4",
    ),
];

const BUILDS: [Part; 2] = [
    part(
        r#"'/builds/' || slug as path, "updatedAt" as changed"#,
        "from user_build where visibility::text = 'PUBLIC'",
        r#""updatedAt" desc, id desc"#,
        "weekly",
        "0.5",
    ),
    part(
        r#"'/v/' || slug as path, "updatedAt" as changed"#,
        "from vibe_page where status = 'ready'",
        r#""updatedAt" desc, id desc"#,
        "weekly",
        "0.5",
    ),
];

const COMMUNITY: [Part; 4] = [
    part(
        r#"'/c/' || slug as path, "createdAt" as changed"#,
        r#"from community where "isPrivate" = false and "delistedAt" is null"#,
        r#""createdAt" desc, id desc"#,
        "daily",
        "0.6",
    ),
    part(
        r#"'/personas/' || id as path, "updatedAt" as changed"#,
        r#"from ai_persona where "isPublic" = true"#,
        r#""chatCount" desc, id desc"#,
        "weekly",
        "0.4",
    ),
    part(
        r#"'/study/' || id as path, "updatedAt" as changed"#,
        r#"from flashcard_deck where "isPublic" = true"#,
        r#""updatedAt" desc, id desc"#,
        "weekly",
        "0.4",
    ),
    part(
        r#"'/tournaments/' || id as path, "updatedAt" as changed"#,
        "from tournament where visibility = 'public'",
        r#""updatedAt" desc, id desc"#,
        "daily",
        "0.3",
    ),
];

const HOMES: [Part; 1] = [part(
    r#"'/homes/listing/' || id as path, "updatedAt" as changed"#,
    "from home_listing where status::text = 'ACTIVE'",
    r#""updatedAt" desc, id desc"#,
    "daily",
    "0.5",
)];

const SCHOOLS: [Part; 1] = [part(
    r#"'/med/' || slug as path, "updatedAt" as changed"#,
    "from med_school where active = true",
    "slug asc, id asc",
    "daily",
    "0.5",
)];

fn parts(section: &str) -> &'static [Part] {
    match section {
        "content" => &CONTENT,
        "builds" => &BUILDS,
        "community" => &COMMUNITY,
        "homes" => &HOMES,
        "medschools" => &SCHOOLS,
        _ => &[],
    }
}

/// `count(*)` of `from`, which may ask what time it is.
async fn count_of(db: &Db, from: &str, now: At) -> Result<usize, Fail> {
    let sql = format!("select count(*) {from}");
    let row = if from.contains("$1") {
        db.one("shares.sitemap.count", &sql, &[&now]).await?
    } else {
        db.one("shares.sitemap.count", &sql, &[]).await?
    };
    Ok(row.map_or(0, |row| row.get::<_, i64>(0) as usize))
}

/// How many URLs a section of the database has.
async fn count(db: &Db, section: &str, now: At) -> Result<usize, Fail> {
    Ok(match section {
        "users" => count_of(db, USERS, now).await?,
        "posts" => count_of(db, POSTS, now).await?,
        "jobs" => count_of(db, JOBS, now).await?,
        section => {
            let mut all = 0;
            for part in parts(section) {
                all += count_of(db, part.from, now).await?;
            }
            all
        }
    })
}

/// The paths of the child sitemaps, `pages` being as many as the build wrote.
pub async fn index(db: &Db, pages: usize, now: At) -> Result<Vec<String>, Fail> {
    let mut paths = Vec::new();
    for section in SECTIONS {
        let total = if section == "pages" { pages } else { count(db, section, now).await? };
        for chunk in 1..=total.min(cap(section)).div_ceil(CHUNK).max(1) {
            let after = if chunk > 1 { format!("-{chunk}") } else { String::new() };
            paths.push(format!("/sitemaps/{section}{after}.xml"));
        }
    }
    Ok(paths)
}

/// `^([a-z]+)(?:-(\d+))?\.xml$`, of a section there is.
pub fn chunk_of(name: &str) -> Option<(&'static str, usize)> {
    let name = name.strip_suffix(".xml")?;
    let (name, chunk) = match name.split_once('-') {
        Some((name, chunk)) if !chunk.is_empty() && chunk.bytes().all(|b| b.is_ascii_digit()) => {
            (name, chunk.parse().ok()?)
        }
        Some(_) => return None,
        None => (name, 1),
    };
    let section = SECTIONS.into_iter().find(|section| *section == name)?;
    (1..=1000).contains(&chunk).then_some((section, chunk))
}

/// The `<url>` elements of one child sitemap. `pages` are the build's, already written.
pub async fn entries(db: &Db, section: &str, chunk: usize, pages: &[String], now: At) -> Result<Vec<String>, Fail> {
    let skip = (chunk - 1) * CHUNK;
    let take = CHUNK.min(cap(section).saturating_sub(skip));
    if take == 0 {
        return Ok(Vec::new());
    }
    let (skip_rows, take_rows) = (skip as i64, take as i64);
    Ok(match section {
        "pages" => pages.iter().skip(skip).take(take).cloned().collect(),
        "users" => {
            let sql = format!(
                r#"select handle, "updatedAt", "followerCount" {USERS}
                order by "followerCount" desc, id asc offset $2 limit $3"#
            );
            let rows = db.all("shares.sitemap.users", &sql, &[&now, &skip_rows, &take_rows]).await?;
            rows.iter()
                .map(|row| {
                    let priority = if row.get::<_, i32>(2) >= 10 { "0.6" } else { "0.4" };
                    xml::url(&format!("/u/{}", row.get::<_, String>(0)), row.get(1), "daily", priority)
                })
                .collect()
        }
        "posts" => {
            let sql = format!(
                r#"select u.handle, p.id, p."updatedAt" {POSTS}
                order by p."createdAt" desc, p.id desc offset $1 limit $2"#
            );
            let rows = db.all("shares.sitemap.posts", &sql, &[&skip_rows, &take_rows]).await?;
            rows.iter()
                .map(|row| {
                    let path = format!("/u/{}/post/{}", row.get::<_, String>(0), row.get::<_, String>(1));
                    xml::url(&path, row.get(2), "weekly", "0.4")
                })
                .collect()
        }
        "jobs" => {
            // The page is cut before the unverified are left out, as in TypeScript.
            let sql = format!(
                r#"select id, changed from (
                  select j.id, coalesce(j."lastVerifiedAt", j."lastCheckedAt", j."discoveredAt") as changed,
                    (select v.status::text from ladder_verification v where v."jobId" = j.id
                     order by v."checkedAt" desc, v.id desc limit 1) as verified,
                    j."lastVerifiedAt" as ordered
                  {JOBS} order by j."lastVerifiedAt" desc, j.id asc offset $1 limit $2
                ) page where verified in ('verified_active', 'verified_probable') order by ordered desc, id asc"#
            );
            let rows = db.all("shares.sitemap.jobs", &sql, &[&skip_rows, &take_rows]).await?;
            rows.iter()
                .map(|row| {
                    xml::url(&format!("/rmhladder/jobs/{}", row.get::<_, String>(0)), row.get(1), "daily", "0.6")
                })
                .collect()
        }
        section => {
            let mut entries = Vec::new();
            let mut skip = skip;
            for part in parts(section) {
                if entries.len() >= take {
                    break;
                }
                let total = count_of(db, part.from, now).await?;
                if skip >= total {
                    skip -= total;
                    continue;
                }
                let asks_time = part.from.contains("$1");
                let (offset, limit) = if asks_time { ("$2", "$3") } else { ("$1", "$2") };
                let sql = format!(
                    "select {} {} order by {} offset {offset} limit {limit}",
                    part.select, part.from, part.order
                );
                let (from, most) = (skip as i64, (take - entries.len()) as i64);
                let rows = if asks_time {
                    db.all("shares.sitemap.part", &sql, &[&now, &from, &most]).await?
                } else {
                    db.all("shares.sitemap.part", &sql, &[&from, &most]).await?
                };
                entries
                    .extend(rows.iter().map(|row| {
                        xml::url(row.get::<_, &str>("path"), row.get("changed"), part.often, part.priority)
                    }));
                skip = 0;
            }
            entries
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_is_named_as_typescript_names_it() {
        assert_eq!(chunk_of("users.xml"), Some(("users", 1)));
        assert_eq!(chunk_of("posts-2.xml"), Some(("posts", 2)));
        for other in ["users", "users-0.xml", "users-1001.xml", "users-.xml", "users-a.xml", "nope.xml", "Users.xml"] {
            assert_eq!(chunk_of(other), None, "{other}");
        }
    }
}
