//! Finding something to read: Explore's shelves, a tag's posts, posts like this one (`lib/explore.server.ts`,
//! `lib/tags.server.ts`, `lib/feed/api/rmharks.$id.similar.server.ts`).

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::posts::{self, Card};
use crate::reply::{Json, Reply};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/explore", explore).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/tags/$tag", tag).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmharks/$id/similar", similar).for_whom(Who::Anybody).limit(READ),
    ]
}

/// The viewer's id, or nobody's.
pub(super) fn viewer(ctx: &Ctx) -> Option<&str> {
    ctx.member().map(|user| user.id.as_str())
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shelves {
    pub(super) trending_tags: Vec<Tag>,
    pub(super) hot_posts: Vec<Card>,
    pub(super) suggested_users: Vec<Suggested>,
    pub(super) communities: Vec<Community>,
    pub(super) library_docs: Vec<Book>,
}

/// What is the same for every viewer, under Node's key and in Node's form.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Base {
    trending_tags: Vec<Tag>,
    communities: Vec<Community>,
    library_docs: Vec<Book>,
    user_pool: Vec<Suggested>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Tag {
    pub(super) tag: String,
    count: i32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Community {
    pub(super) id: String,
    pub(super) slug: String,
    pub(super) name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    member_count: i32,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Book {
    pub(super) id: String,
    pub(super) slug: String,
    pub(super) title: String,
    description: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Suggested {
    #[serde(flatten)]
    pub(super) person: Person,
    follower_count: i32,
    /// Whom the viewer follows that follows them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mutuals: Option<Mutuals>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Mutuals {
    names: Vec<String>,
    count: i32,
}

#[derive(Serialize, Deserialize)]
struct Hot {
    ids: Vec<String>,
    /// Nothing was liked this week, so these are the newest.
    fallback: bool,
}

async fn explore(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    match shelves(&ctx, viewer(&ctx)).await {
        // One viewer's list leaves out whom they follow, so it is theirs alone, signed in or out.
        Ok(shelves) => Ok(Reply::json(&shelves)?
            .header(header::CACHE_CONTROL, "private, max-age=30")
            .header(header::VARY, "Cookie")),
        Err(error) => {
            eprintln!("[api] explore: {error:?}");
            Reply::json(&Shelves::default())
        }
    }
}

async fn base(app: &App) -> Result<Base, Fail> {
    let tags = r#"select tag, "postCount" from hashtag order by "postCount" desc, id limit 12"#;
    let communities = r#"select id, slug, name, description, icon, color, "memberCount" from community
        where not "isPrivate" and "delistedAt" is null order by "memberCount" desc, id limit 6"#;
    let books = r#"select id, slug, title, description from library_document where not hidden
        order by official desc, "createdAt" desc, id limit 8"#;
    // The site's own accounts and those that were deleted are no people to follow.
    let pool = format!(
        r#"select u."followerCount", {} from {} where not u."isBot"
            and u.id not in ('deleted-user', 'rmh-qotd', 'rmh-news')
            and (u."banReason" is null or u."banReason" <> 'account_deleted')
        order by u."followerCount" desc, u.id limit 50"#,
        people::COLUMNS,
        people::FROM
    );
    let (tags, communities, books, pool) = tokio::try_join!(
        app.db.all("hashtag.trending", tags, &[]),
        app.db.all("community.discover", communities, &[]),
        app.db.all("libraryDocument.discover", books, &[]),
        app.db.all("user.popular", &pool, &[]),
    )?;
    let tag = |row: &tokio_postgres::Row| Ok(Tag { tag: row.try_get(0)?, count: row.try_get(1)? });
    let book = |row: &tokio_postgres::Row| {
        Ok(Book { id: row.try_get(0)?, slug: row.try_get(1)?, title: row.try_get(2)?, description: row.try_get(3)? })
    };
    let community = |row: &tokio_postgres::Row| {
        Ok(Community {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            name: row.try_get(2)?,
            description: row.try_get(3)?,
            icon: row.try_get(4)?,
            color: row.try_get(5)?,
            member_count: row.try_get(6)?,
        })
    };
    let person = |row: &tokio_postgres::Row| {
        Ok(Suggested { follower_count: row.try_get(0)?, person: Person::read(app, row, 1)?, mutuals: None })
    };
    Ok(Base {
        trending_tags: tags.iter().map(tag).collect::<Result<_, Fail>>()?,
        communities: communities.iter().map(community).collect::<Result<_, Fail>>()?,
        library_docs: books.iter().map(book).collect::<Result<_, Fail>>()?,
        user_pool: pool.iter().map(person).collect::<Result<_, Fail>>()?,
    })
}

async fn hot(app: &App) -> Result<Hot, Fail> {
    let find = async |liked: bool| {
        let mut sql = Sql::new(r#"select p.id from rmheet p where p."deletedAt" is null and p.audience = 'PUBLIC'"#);
        visible::discoverable(&mut sql, "p");
        if liked {
            let since = sql.arg(At::now().plus(-7 * DAY));
            sql.push(&format!(r#" and p."createdAt" >= {since} and p."likeCount" > 0 order by p."likeCount" desc,"#));
        } else {
            sql.push(" order by");
        }
        sql.push(r#" p."createdAt" desc, p.id limit 100"#);
        sql.all(&app.db, "rmheet.hot").await?.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<_>, Fail>>()
    };
    let ids = find(true).await?;
    if ids.is_empty() { Ok(Hot { ids: find(false).await?, fallback: true }) } else { Ok(Hot { ids, fallback: false }) }
}

/// `listExplore`.
pub(super) async fn shelves(ctx: &Ctx, viewer: Option<&str>) -> Result<Shelves, Fail> {
    let (base, hot) = tokio::try_join!(
        ctx.cache.get("explore:list", Keep::ms(120_000), async || base(ctx).await),
        ctx.cache.get("explore:hot-candidates", Keep::ms(60_000), async || hot(ctx).await),
    )?;
    let (hidden, muted) = tokio::join!(visible::hidden(ctx, viewer), visible::muted_words(ctx, viewer));
    let muted = muted?;
    let mut found = if hot.ids.is_empty() {
        Vec::new()
    } else {
        posts::rows(ctx, "rmheet.hotCards", viewer, async |sql| {
            let ids = sql.arg(hot.ids.clone());
            sql.push(&format!(r#" and p.id = any({ids}) and p."deletedAt" is null"#));
            visible::not_by(sql, "p", hidden.clone());
            visible::audience(sql, "p", viewer);
            visible::community(sql, "p", viewer);
            visible::discoverable(sql, "p");
            Ok(())
        })
        .await?
    };
    // A post that lost its last like since the list was made is not hot any more.
    found.retain(|post| hot.fallback || post.counts[0] > 0);
    found.sort_by_key(|post| std::cmp::Reverse((post.counts[0], post.created_at)));
    found.truncate(15);
    let hot_posts = visible::without_muted(posts::cards(ctx, &found, viewer).await?, &muted);

    let mut leave_out: HashSet<String> = hidden.iter().cloned().collect();
    if let Some(viewer) = viewer {
        let pool: Vec<String> = base.user_pool.iter().map(|one| one.person.id.clone()).collect();
        let sql = r#"select "followingId" from follow where "followerId" = $1 and "followingId" = any($2)"#;
        for row in &ctx.db.all("follow.ofPool", sql, &[&viewer, &pool]).await? {
            leave_out.insert(row.try_get(0)?);
        }
        leave_out.insert(viewer.to_owned());
    }
    let people = base.user_pool.iter().filter(|one| !leave_out.contains(&one.person.id));
    let mut suggested_users: Vec<Suggested> = people.take(8).cloned().collect();
    if let Some(viewer) = viewer {
        // Why somebody is suggested may be missing. That they are may not.
        let mut mutuals = mutuals(ctx, viewer, &suggested_users, &hidden).await.unwrap_or_default();
        for one in &mut suggested_users {
            one.mutuals = mutuals.remove(&one.person.id).filter(|mutuals| !mutuals.names.is_empty());
        }
    }
    Ok(Shelves {
        trending_tags: base.trending_tags.clone(),
        hot_posts,
        suggested_users,
        communities: base.communities.clone(),
        library_docs: base.library_docs.clone(),
    })
}

/// For each of `people`, how many of those the viewer follows follow them, and two names. Only of those whose list of
/// follows the viewer could read: the line says whom they follow.
async fn mutuals(
    app: &App,
    viewer: &str,
    people: &[Suggested],
    hidden: &[String],
) -> Result<HashMap<String, Mutuals>, Fail> {
    let mut all: HashMap<String, Mutuals> = HashMap::new();
    if people.is_empty() {
        return Ok(all);
    }
    let sql = r#"select m."followingId", m.total, m.name, m.handle from (
            select f."followingId", coalesce(p."displayName", u.name) as name, u.handle,
                count(*) over (partition by f."followingId")::int as total,
                row_number() over (partition by f."followingId" order by u."followerCount" desc, u.id) as rn
            from follow mine
            join follow f on f."followerId" = mine."followingId" and f."followingId" = any($1)
            join "user" u on u.id = f."followerId"
            left join user_profile p on p."userId" = u.id
            where mine."followerId" = $2 and not (f."followerId" = any($3))
                and (coalesce(p."followListVisibility", 'everyone') = 'everyone'
                    or (p."followListVisibility" = 'mutuals' and exists (select 1 from follow back
                        where back."followerId" = u.id and back."followingId" = $2)))
        ) m where m.rn <= 2 order by m."followingId", m.rn"#;
    let ids: Vec<String> = people.iter().map(|one| one.person.id.clone()).collect();
    for row in &app.db.all("follow.mutuals", sql, &[&ids, &viewer, &hidden.to_vec()]).await? {
        let (name, handle): (Option<String>, Option<String>) = (row.try_get(2)?, row.try_get(3)?);
        let entry = all.entry(row.try_get(0)?).or_insert(Mutuals { names: Vec::new(), count: row.try_get(1)? });
        let handle = handle.filter(|handle| !handle.is_empty()).map(|handle| format!("@{handle}"));
        entry.names.extend(name.filter(|name| !name.is_empty()).or(handle));
    }
    Ok(all)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TagPage {
    tag: String,
    items: Vec<Card>,
    next_cursor: Option<String>,
    has_more: bool,
}

async fn tag(ctx: Ctx, query: Query) -> Result<Json<TagPage>, Fail> {
    // As tags are stored: small letters, digits and `_`.
    let tag = ctx.param("tag").trim_start_matches('#').to_lowercase();
    let tag: String = tag.chars().filter(|c| js::is_letter(*c) || c.is_numeric() || *c == '_').collect();
    let tag = js::head(&tag, 64).to_owned();
    if tag.is_empty() {
        return Ok(Json(TagPage { tag, items: Vec::new(), next_cursor: None, has_more: false }));
    }
    let viewer = viewer(&ctx);
    let limit = js::page_size(query.first("limit"), 20, 50);
    let hidden = visible::hidden(&ctx, viewer).await;
    let mut sql = Sql::new(r#"select h."rmheetId" from post_hashtag h join rmheet p on p.id = h."rmheetId""#);
    let name = sql.arg(tag.clone());
    sql.push(&format!(
        r#" where h."hashtagId" = (select id from hashtag where tag = {name}) and p."deletedAt" is null"#
    ));
    visible::audience(&mut sql, "p", viewer);
    visible::community(&mut sql, "p", viewer);
    visible::discoverable(&mut sql, "p");
    visible::not_by(&mut sql, "p", hidden);
    if let Some(cursor) = query.first("cursor").filter(|cursor| !cursor.is_empty()) {
        // The place of the last post in the tag's own order, or, if it lost the tag since, when it was written.
        let cursor = sql.arg(cursor.to_owned());
        sql.push(&format!(
            r#" and (h."createdAt", h."rmheetId") < (select c."createdAt", c.id from (
                select l."createdAt", l."rmheetId" as id, 0 as pri from post_hashtag l
                    where l."hashtagId" = (select id from hashtag where tag = {name}) and l."rmheetId" = {cursor}
                union all select "createdAt", id, 1 from rmheet where id = {cursor}) c order by c.pri limit 1)"#
        ));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by h."createdAt" desc, h."rmheetId" desc limit {most}"#));
    let ids = sql.all(&ctx.db, "postHashtag.page").await?;
    let ids = ids.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let mut found = by_id(&ctx, &ids, viewer).await?;
    let has_more = found.len() as i64 > limit;
    found.truncate(limit as usize);
    Ok(Json(TagPage {
        tag,
        next_cursor: found.last().filter(|_| has_more).map(|post| post.id.clone()),
        items: posts::cards(&ctx, &found, viewer).await?,
        has_more,
    }))
}

/// These posts in this order. Whether the viewer may see them has been asked already.
async fn by_id(app: &App, ids: &[String], viewer: Option<&str>) -> Result<Vec<posts::Post>, Fail> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut found = posts::rows(app, "rmheet.byIds", viewer, async |sql| {
        let ids = sql.arg(ids.to_vec());
        sql.push(&format!(" and p.id = any({ids})"));
        Ok(())
    })
    .await?;
    found.sort_by_key(|post| ids.iter().position(|id| *id == post.id));
    Ok(found)
}

#[derive(Default, Serialize)]
struct Items {
    items: Vec<Card>,
}

async fn similar(ctx: Ctx, (): ()) -> Result<Json<Items>, Fail> {
    let (id, viewer) = (ctx.param("id"), viewer(&ctx));
    let source = posts::rows(&ctx, "rmheet.source", viewer, async |sql| {
        let id = sql.arg(id.to_owned());
        sql.push(&format!(" and p.id = {id}"));
        visible::posts(&ctx, sql, "p", viewer, false).await
    });
    let Some(source) = source.await?.pop() else { return Ok(Json(Items::default())) };
    let is_over = source.expires_at.is_some_and(|end| end <= At::now());
    let words = words(&source.content);
    if is_over || source.is_locked(viewer) || words.is_empty() {
        return Ok(Json(Items::default()));
    }
    let hidden = visible::hidden(&ctx, viewer).await;
    let others = posts::rows(&ctx, "rmheet.alike", viewer, async |sql| {
        let id = sql.arg(id.to_owned());
        sql.push(&format!(
            r#" and p.id <> {id} and p."deletedAt" is null and p.audience = 'PUBLIC' and p."unlockPrice" is null
                and p."communityId" is null"#
        ));
        visible::not_by(sql, "p", hidden);
        let any: Vec<String> =
            words.iter().take(8).map(|word| format!("p.content ilike {}", sql.arg(format!("%{word}%")))).collect();
        sql.push(&format!(r#" and ({}) order by p."createdAt" desc, p.id limit 200"#, any.join(" or ")));
        Ok(())
    })
    .await?;
    let texts: Vec<Vec<String>> = others.iter().map(|post| self::words(&post.content)).collect();
    let best = alike(&words, &texts, 5);
    let ids: Vec<String> = best.into_iter().map(|at| others[at].id.clone()).collect();
    let mut found: Vec<_> = others.into_iter().filter(|post| ids.contains(&post.id)).collect();
    found.sort_by_key(|post| ids.iter().position(|id| *id == post.id));
    Ok(Json(Items { items: posts::cards(&ctx, &found, viewer).await? }))
}

/// Words that say nothing about what a post is about.
const COMMON: [&str; 54] = [
    "the", "and", "for", "are", "but", "not", "you", "all", "any", "can", "her", "was", "one", "our", "out", "his",
    "has", "had", "how", "man", "new", "now", "old", "see", "two", "who", "did", "its", "let", "put", "say", "she",
    "too", "use", "this", "that", "with", "have", "from", "they", "will", "your", "what", "when", "them", "then",
    "than", "just", "like", "been", "were", "into", "over", "",
];

/// `tokenize` (`lib/feed/similarity.ts`).
fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let mut plain = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(c) = rest.chars().next() {
        let link = rest.strip_prefix("https://").or_else(|| rest.strip_prefix("http://"));
        if let Some(link) = link.filter(|link| link.chars().next().is_some_and(|c| !js::is_space(c))) {
            rest = link.trim_start_matches(|c| !js::is_space(c));
            plain.push(' ');
            continue;
        }
        plain.push(if matches!(c, 'a'..='z' | '0'..='9' | '#' | '@') { c } else { ' ' });
        rest = &rest[c.len_utf8()..];
    }
    plain.split(' ').filter(|word| word.len() >= 3 && !COMMON.contains(word)).map(str::to_owned).collect()
}

/// `rankSimilar`: which of `texts` are most like `query`, by the words they share and how rare those are.
fn alike(query: &[String], texts: &[Vec<String>], most: usize) -> Vec<usize> {
    let mut in_texts: HashMap<&str, f64> = HashMap::new();
    for words in std::iter::once(query).chain(texts.iter().map(Vec::as_slice)) {
        for word in words.iter().map(String::as_str).collect::<HashSet<_>>() {
            *in_texts.entry(word).or_default() += 1.0;
        }
    }
    let all = texts.len() as f64 + 2.0;
    let weights = |words: &'_ [String]| {
        let mut weights: Vec<(String, f64)> = Vec::new();
        for word in words {
            match weights.iter_mut().find(|(known, _)| known == word) {
                Some((_, count)) => *count += 1.0,
                None => weights.push((word.clone(), 1.0)),
            }
        }
        for (word, weight) in &mut weights {
            *weight *= libm::log(all / (in_texts.get(word.as_str()).unwrap_or(&0.0) + 1.0)) + 1.0;
        }
        weights
    };
    let norm = |of: &[(String, f64)]| of.iter().map(|(_, weight)| weight * weight).sum::<f64>().sqrt();
    let query = weights(query);
    let mut scores: Vec<(usize, f64)> = texts
        .iter()
        .enumerate()
        .map(|(at, words)| {
            let text = weights(words);
            let shared = query.iter().filter_map(|(word, weight)| {
                text.iter().find(|(known, _)| known == word).map(|(_, other)| weight * other)
            });
            let (shared, size) = (shared.sum::<f64>(), norm(&query) * norm(&text));
            (at, if size > 0.0 { shared / size } else { 0.0 })
        })
        .filter(|(_, score)| *score > 0.01)
        .collect();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    scores.into_iter().take(most).map(|(at, _)| at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_a_post_are_those_that_say_something() {
        assert_eq!(
            words("The CATS & a dog: https://x.y/cats?q #Cats, café http:// it"),
            ["cats", "dog", "#cats", "caf", "http"]
        );
    }

    #[test]
    fn a_rare_word_in_common_counts_for_more() {
        let words = |text: &str| words(text);
        let texts = ["apple pie", "zebra apple", "nothing here", "apple apple"].map(words);
        assert_eq!(alike(&words("zebra apple"), &texts, 2), [1, 3]);
    }
}
