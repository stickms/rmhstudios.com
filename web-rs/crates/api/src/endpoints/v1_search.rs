//! `GET /api/v1/search/posts` and `people` (`lib/api/v1/search.server.ts`, `lib/search`): the site's own keyword
//! search, with the key's owner as the reader. What they blocked, or who blocked them, is not found.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;

use crate::db::{Arg, Sql};
use crate::developer::{Dev, scope, v1};
use crate::developer_input::{b64, buffer, last};
use crate::endpoint::Endpoint;
use crate::endpoints::search::find_people;
use crate::endpoints::v1_content::{Post, public_from, public_post};
use crate::fail::Fail;
use crate::fuzzy::{self, Terms};
use crate::js::{self, At, DAY, Json};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::GET, "/api/v1/search/posts", scope("read:search").cost(3), posts),
        v1(Method::GET, "/api/v1/search/people", scope("read:search").cost(3), people),
    ]
}

/// `q` and `limit` of either search, with its words for what is wrong.
fn asked(dev: &Dev, longest: usize, most: i64, usual: i64) -> Result<(String, i64), String> {
    let q = last(dev, "q").map(js::trim).filter(|q| !q.is_empty()).ok_or("q is required.")?;
    if js::points(q) > longest {
        return Err(format!("q must be at most {longest} characters."));
    }
    let limit = match last(dev, "limit").filter(|limit| !limit.is_empty()) {
        None => usual,
        Some(limit) => {
            let limit = js::number(limit);
            if !limit.is_finite() || limit.fract() != 0.0 {
                return Err("limit must be a whole number.".to_owned());
            }
            if limit < 1.0 || limit > most as f64 {
                return Err(format!("limit must be between 1 and {most}."));
            }
            limit as i64
        }
    };
    Ok((q.to_owned(), limit))
}

/// What `parseQuery` makes of a query: the free words and the operators it knows.
#[derive(Default, Debug, PartialEq)]
struct Parsed {
    text: String,
    from: Option<String>,
    community: Option<String>,
    has_media: bool,
    before: Option<String>,
    after: Option<String>,
    operators: u8,
}

/// Split on spaces, keeping what is between quotes together.
fn words(raw: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut rest = js::trim(raw);
    while !rest.is_empty() {
        if let Some((phrase, after)) = rest.strip_prefix('"').and_then(|quoted| quoted.split_once('"')) {
            words.push(phrase.to_owned());
            rest = after;
        } else {
            let end = rest.find(js::is_space).unwrap_or(rest.len());
            words.push(rest[..end].to_owned());
            rest = &rest[end..];
        }
        rest = rest.trim_start_matches(js::is_space);
    }
    words
}

fn parse(raw: &str) -> Parsed {
    const KINDS: [&str; 17] = [
        "person", "people", "user", "users", "post", "posts", "build", "builds", "blog", "news", "library", "game",
        "games", "app", "apps", "page", "pages",
    ];
    let day = |text: &str| {
        text.len() == 10
            && text.bytes().enumerate().all(|(i, b)| if matches!(i, 4 | 7) { b == b'-' } else { b.is_ascii_digit() })
    };
    let mut parsed = Parsed::default();
    let mut free = Vec::new();
    for word in words(raw) {
        let (key, value) = match word.split_once(':') {
            Some((key, value)) if !key.is_empty() => (key.to_lowercase(), value),
            _ => (String::new(), ""),
        };
        let small = value.to_lowercase();
        let room = parsed.operators < 4;
        match key.as_str() {
            "from" if room && !value.is_empty() => {
                parsed.from = Some(value.strip_prefix('@').unwrap_or(value).to_lowercase());
            }
            "in" if room && !value.is_empty() => parsed.community = Some(small),
            "has" if room && small == "media" => parsed.has_media = true,
            "type" if room && (KINDS.contains(&small.as_str()) || matches!(small.as_str(), "place" | "places")) => {}
            "before" if room && day(value) => parsed.before = Some(value.to_owned()),
            "after" if room && day(value) => parsed.after = Some(value.to_owned()),
            _ => {
                free.push(word);
                continue;
            }
        }
        parsed.operators += 1;
    }
    parsed.text = js::trim(&free.join(" ")).to_owned();
    parsed
}

/// What the search is for: the free words, or the whole query when it has no operator.
fn text_of<'a>(parsed: &'a Parsed, q: &'a str) -> &'a str {
    if !parsed.text.is_empty() {
        &parsed.text
    } else if parsed.operators > 0 {
        ""
    } else {
        q
    }
}

/// Where a page ended: a ranked hit's score, or a newest one's time, and its id.
enum Cursor {
    Ranked(f64, String),
    Newest(String),
}

fn cursor_of(raw: &str) -> Option<Cursor> {
    let value = Json::parse(buffer(raw).as_bytes())?;
    let id = value.get("id")?.as_str().filter(|id| !id.is_empty() && js::len(id) <= 64)?.to_owned();
    if let Some(score) = value.get("s").and_then(Json::as_f64).filter(|score| score.is_finite()) {
        return Some(Cursor::Ranked(score, id));
    }
    let time = value.get("t")?.as_str()?;
    At::parse(time)?;
    Some(Cursor::Newest(time.to_owned()))
}

struct Hit {
    id: String,
    score: f64,
    created: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Found<T> {
    data: Vec<T>,
    next_cursor: Option<String>,
}

fn invalid(dev: &Dev, why: &str) -> Result<Reply, Fail> {
    Ok(dev.error_as("invalid_request", why, 400))
}

fn date(text: &str) -> Result<At, Fail> {
    At::parse(text).ok_or_else(|| Fail::broke("no date"))
}

/// `searchPostsScored` with `lexicalOnly`: the candidates Postgres finds, scored as `lib/search/score.ts` scores.
#[allow(clippy::too_many_arguments)]
async fn scored(
    dev: &Dev,
    terms: &Terms,
    limit: i64,
    hidden: &[String],
    author: Option<String>,
    community: Option<String>,
    before: Option<At>,
    after: Option<At>,
    has_media: bool,
) -> Result<Vec<Hit>, Fail> {
    let text = !terms.q.is_empty();
    let marks = &dev.build.diacritics;
    let mut sql = Sql::new(
        r#"select id from rmheet where "deletedAt" is null and audience = 'PUBLIC' and "unlockPrice" is null"#,
    );
    let content = fuzzy::norm(r#""content""#);
    let query = if text {
        let bound = terms.bind(&mut sql);
        let q = bound.query().to_owned();
        sql.push(&format!(
            " and (content_tsv @@ websearch_to_tsquery('simple', {q}) or {})",
            bound.recall_whole(&content)
        ));
        Some(q)
    } else {
        None
    };
    if let Some(author) = author {
        let author = sql.arg(author);
        sql.push(&format!(r#" and "userId" = {author}"#));
    }
    if let Some(community) = community.clone() {
        let community = sql.arg(community);
        sql.push(&format!(r#" and "communityId" = {community}"#));
    } else {
        sql.push(
            r#" and ("communityId" is null or "communityId" not in (select id from community where "isPrivate"))"#,
        );
        visible::discoverable(&mut sql, "rmheet");
    }
    if let Some(before) = before {
        let before = sql.arg(before);
        sql.push(&format!(r#" and "createdAt" < {before}"#));
    }
    if let Some(after) = after {
        let after = sql.arg(after);
        sql.push(&format!(r#" and "createdAt" >= {after}"#));
    }
    if has_media {
        sql.push(r#" and array_length("imageUrls", 1) > 0"#);
    }
    visible::not_by(&mut sql, "rmheet", hidden.to_vec());
    let order = match &query {
        Some(q) => format!(
            r#"greatest(ts_rank(content_tsv, websearch_to_tsquery('simple', {q})),
            coalesce(word_similarity({q}, {content}), 0)) desc, "likeCount" desc"#
        ),
        None => r#""createdAt" desc"#.to_owned(),
    };
    let most = sql.arg(if text { 120 } else { limit });
    sql.push(&format!(r#" order by {order}, "createdAt" desc, id asc limit {most}"#));
    let ids = sql
        .all(&dev.ctx.app.read, "v1.search.candidates")
        .await?
        .iter()
        .map(|row| row.try_get(0))
        .collect::<Result<Vec<String>, _>>()?;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    // On the primary, and the visibility said again: a post hidden a moment ago is not listed.
    let mut sql = Sql::new(
        r#"select p.id, p.content, p."createdAt", p."likeCount", coalesce(up."displayName", u.name), u.handle
        from rmheet p join "user" u on u.id = p."userId" left join user_profile up on up."userId" = u.id"#,
    );
    let wanted = sql.arg(ids.clone());
    sql.push(&format!(
        r#" where p.id = any({wanted}) and p."deletedAt" is null and p.audience = 'PUBLIC' and p."unlockPrice" is null"#
    ));
    match community {
        Some(community) => {
            let community = sql.arg(community);
            sql.push(&format!(r#" and p."communityId" = {community}"#));
        }
        None => visible::community(&mut sql, "p", None),
    }
    visible::not_by(&mut sql, "p", hidden.to_vec());
    let mut found: HashMap<String, Hit> = HashMap::new();
    let now = At::now();
    for row in sql.all(&dev.db, "v1.search.posts").await? {
        let id: String = row.try_get(0)?;
        let created: At = row.try_get(2)?;
        let score = if text {
            let fields = [
                (row.try_get::<_, Option<&str>>(1)?, 0.92),
                (row.try_get::<_, Option<&str>>(4)?, 0.5),
                (row.try_get::<_, Option<&str>>(5)?, 0.5),
            ];
            let score = fuzzy::with_popularity(fuzzy::score(&terms.q, &fields, marks), row.try_get(3)?);
            // `withRecency`: a few hundredths for what is new, none left after a year.
            let days = (now.0 - created.0) as f64 / DAY as f64;
            if score > 0.0 && days >= 0.0 { (score + 0.04 * (1.0 - days / 365.0).max(0.0)).min(1.0) } else { score }
        } else {
            0.5
        };
        if !text || score >= fuzzy::FLOOR {
            found.insert(id.clone(), Hit { id, score, created });
        }
    }
    let mut hits: Vec<Hit> = ids.iter().filter_map(|id| found.remove(id)).collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    hits.truncate(limit as usize);
    Ok(hits)
}

async fn posts(dev: Dev) -> Result<Reply, Fail> {
    let (q, limit) = match asked(&dev, 200, 50, 20) {
        Ok(asked) => asked,
        Err(why) => return invalid(&dev, &why),
    };
    let cursor = last(&dev, "cursor").filter(|cursor| !cursor.is_empty());
    if cursor.is_some_and(|cursor| js::points(cursor) > 300) {
        return invalid(&dev, "cursor is not valid.");
    }
    let cursor = match cursor.map(cursor_of) {
        Some(None) => return invalid(&dev, "cursor is not valid."),
        cursor => cursor.flatten(),
    };
    let parsed = parse(&q);
    let terms = Terms::new(text_of(&parsed, &q), &dev.build.diacritics);
    let text = !terms.q.is_empty();
    if matches!((&cursor, text), (Some(Cursor::Newest(..)), true) | (Some(Cursor::Ranked(..)), false)) {
        return invalid(&dev, "cursor is not valid.");
    }
    let hidden = visible::hidden(&dev, Some(&dev.user_id)).await;
    let one = async |name: &'static str, sql: &str, value: &str| -> Result<String, Fail> {
        let row = dev.ctx.app.read.one(name, sql, &[&value]).await?;
        Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or_else(|| "__none__".to_owned()))
    };
    let author = match &parsed.from {
        Some(from) => Some(one("v1.search.from", r#"select id from "user" where handle = $1 limit 1"#, from).await?),
        None => None,
    };
    let community = match &parsed.community {
        Some(slug) => {
            let sql = r#"select id from community where slug = $1 and not "isPrivate" limit 1"#;
            Some(one("v1.search.in", sql, slug).await?)
        }
        None => None,
    };
    let mut before = parsed.before.as_deref().map(date).transpose()?;
    // Without free text the newest come first, so a page's end is a moment.
    if let Some(Cursor::Newest(time)) = &cursor {
        let time = date(time)?;
        before = Some(before.map_or(time, |before| before.min(time)));
    }
    let after = parsed.after.as_deref().map(date).transpose()?;
    let most = if text { 120 } else { limit + 1 };
    let mut hits = scored(&dev, &terms, most, &hidden, author, community, before, after, parsed.has_media).await?;
    if text {
        // By score and then id, high first: a total order, so a cursor holds.
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| b.id.cmp(&a.id)));
        if let Some(Cursor::Ranked(score, id)) = &cursor {
            hits.retain(|hit| hit.score < *score || (hit.score == *score && hit.id < *id));
        }
    }
    let more = hits.len() as i64 > limit;
    hits.truncate(limit as usize);
    let next_cursor = match hits.last() {
        Some(last) if more => {
            let end =
                if text { ("s", Json::Number(last.score)) } else { ("t", Json::String(last.created.to_string())) };
            let token = Json::Object(vec![(end.0.to_owned(), end.1), ("id".to_owned(), Json::String(last.id.clone()))]);
            let bytes = js::stringify(&token)?;
            Some(b64(&bytes.iter().map(|b| char::from(*b)).collect::<String>()))
        }
        _ => None,
    };
    let mut data: Vec<Post> = Vec::new();
    if !hits.is_empty() {
        let mut sql = Sql::new(&public_from());
        let ids: Vec<String> = hits.iter().map(|hit| hit.id.clone()).collect();
        let wanted = sql.arg(ids.clone());
        sql.push(&format!(
            r#" and p.id = any({wanted}) and p.audience = 'PUBLIC' and p."unlockPrice" is null
            and (p."communityId" is null or exists (select 1 from community c where c.id = p."communityId"
                and not c."isPrivate" and c."delistedAt" is null))
            and u."banReason" is distinct from 'account_deleted' and u.id <> 'deleted-user'
            and u."deletionScheduledAt" is null"#
        ));
        let now = sql.arg(At::now());
        sql.push(&format!(r#" and (u."bannedUntil" is null or u."bannedUntil" <= {now})"#));
        visible::not_by(&mut sql, "p", hidden.clone());
        let mut posts: HashMap<String, Post> = HashMap::new();
        for row in sql.all(&dev.db, "v1.search.hydrate").await? {
            let post = public_post(&row, &dev.user_id)?;
            posts.insert(post.id.clone(), post);
        }
        data = ids.iter().filter_map(|id| posts.remove(id)).collect();
    }
    dev.json(&Found { data, next_cursor })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    bio: Option<String>,
    location: Option<String>,
    website: Option<String>,
    created_at: At,
}

async fn people(dev: Dev) -> Result<Reply, Fail> {
    let (q, limit) = match asked(&dev, 100, 25, 10) {
        Ok(asked) => asked,
        Err(why) => return invalid(&dev, &why),
    };
    let parsed = parse(&q);
    let text = text_of(&parsed, &q);
    let none = || dev.json(&Found::<Person> { data: Vec::new(), next_cursor: None });
    if Terms::new(text, &dev.build.diacritics).q.is_empty() {
        return none();
    }
    let blocked = visible::blocked(&dev, Some(&dev.user_id)).await?;
    // More than asked for, since banned and leaving accounts are dropped here.
    let found = find_people(&dev, text, None, (limit * 2).min(50) as usize).await?;
    let candidates: Vec<_> = found.into_iter().filter(|person| !blocked.contains(&person.id)).collect();
    if candidates.is_empty() {
        return none();
    }
    let ids: Vec<String> = candidates.iter().map(|person| person.id.clone()).collect();
    let sql = r#"select u.id, up.bio, up.location, up.website, u."createdAt" from "user" u
        left join user_profile up on up."userId" = u.id where u.id = any($1)
        and u."banReason" is distinct from 'account_deleted' and u.id <> 'deleted-user'
        and u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $2)"#;
    let args: [&dyn Arg; 2] = [&ids, &At::now()];
    let mut seen = HashMap::new();
    for row in dev.db.all("v1.search.people", sql, &args).await? {
        seen.insert(row.try_get::<_, String>(0)?, row);
    }
    let mut data = Vec::new();
    for person in candidates {
        let Some(row) = seen.get(&person.id) else { continue };
        data.push(Person {
            bio: row.try_get(1)?,
            location: row.try_get(2)?,
            website: row.try_get(3)?,
            created_at: row.try_get(4)?,
            id: person.id,
            name: person.name,
            handle: person.handle,
            image: person.image,
        });
        if data.len() as i64 == limit {
            break;
        }
    }
    dev.json(&Found { data, next_cursor: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `lib/search/__tests__/parse.test.ts`.
    #[test]
    fn a_query_is_read_as_node_reads_it() {
        let parsed = parse(r#"  from:@Ada has:media "two words" type:post in:Club extra "open "#);
        assert_eq!(parsed.text, r#"two words extra "open"#);
        assert_eq!(
            (parsed.from.as_deref(), parsed.community.as_deref(), parsed.has_media),
            (Some("ada"), Some("club"), true)
        );
        assert_eq!(parsed.operators, 4);
        let parsed = parse("before:2026-01-02 after:x type:nothing");
        assert_eq!((parsed.before.as_deref(), parsed.after, parsed.operators), (Some("2026-01-02"), None, 1));
        assert_eq!(parsed.text, "after:x type:nothing");
    }
}
