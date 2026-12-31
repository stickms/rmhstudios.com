//! The RSS feeds. Each answers `None` for what it has no feed of, and the request goes on to Node, which says its own
//! 404: Rust never decides that something may be seen which Node's handler would refuse.
//!
//! A feed has no reader, so every predicate here is the strict public one of `lib/feed/rss.server.ts` and its
//! neighbours. Change them together.

use std::sync::LazyLock;

use regex::Regex;
use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::{self, At};
use tokio_postgres::Row;

use crate::xml::{Channel, Item, SITE_URL};

/// `audience: PUBLIC`, not deleted, not for sale. Community posts are left out by the caller.
const PUBLIC: &str =
    r#"p.audience::text = 'PUBLIC' and p."deletedAt" is null and (p."unlockPrice" is null or p."unlockPrice" = 0)"#;

/// JavaScript's `\s`.
const SPACE: &str = r"[\t\n\x0B\x0C\r \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";

fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
            | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

fn trimmed(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `summarize`: one line, at most `most` UTF-16 units.
fn summarize(content: &str, most: usize) -> String {
    let flat = content.split(is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if js::len(&flat) <= most {
        return flat;
    }
    // A character cut in half is sent as U+FFFD, as Node sends a lone surrogate.
    let head: Vec<u16> = flat.encode_utf16().take(most - 1).collect();
    format!("{}…", String::from_utf16_lossy(&head))
}

fn notes_to_text(notes: &str) -> String {
    static MARKS: LazyLock<[(Regex, &str); 4]> = LazyLock::new(|| {
        let of = |pattern: String| Regex::new(&pattern).expect("a fixed pattern");
        [
            (of(r"!\[([^\]]*)\]\([^)]*\)".into()), "$1"),
            (of(r"\[([^\]]+)\]\([^)]*\)".into()), "$1"),
            (of(format!(r"(?m)(^|[\r\x{{2028}}\x{{2029}}]){SPACE}{{0,3}}#{{1,6}}{SPACE}+")), "$1"),
            (of(r"\*\*|__|`".into()), ""),
        ]
    });
    if notes.is_empty() {
        return String::new();
    }
    let text = MARKS.iter().fold(notes.to_owned(), |text, (mark, with)| mark.replace_all(&text, *with).into_owned());
    summarize(&text, 2000)
}

/// The warning's reason, when a post has one.
fn warning(reason: Option<String>) -> Option<String> {
    let reason = trimmed(reason.as_deref()?);
    (!reason.is_empty()).then(|| format!("Content warning: {reason}"))
}

/// A post as an item. A post with a warning carries the warning and none of its text.
fn post(row: &Row, poll: Option<(String, Vec<String>)>) -> Item {
    let (id, content): (String, String) = (row.get("id"), row.get("content"));
    let link = format!("{SITE_URL}/thread/{id}");
    let published = Some(row.get::<_, At>("createdAt"));
    let (title, description) = match warning(row.get("contentWarning")) {
        Some(notice) => (summarize(&notice, 100), notice),
        None => {
            let mut title = summarize(&content, 100);
            let mut description = summarize(&content, 400);
            if let Some((question, options)) = &poll {
                let options = options.iter().map(|option| format!("- {option}")).collect::<Vec<_>>().join("\n");
                description = trimmed(&format!("{description}\n\nPoll: {question}\n{options}")).to_owned();
                if title.is_empty() {
                    title = summarize(question, 100);
                }
            }
            if title.is_empty() && poll.is_none() {
                title = "Post".to_owned();
            }
            (title, description)
        }
    };
    Item { title, guid: link.clone(), link, description, published, ..Item::default() }
}

/// `/tag/{tag}/rss.xml`.
pub async fn tag(db: &Db, tag: &str) -> Result<Option<Channel>, Fail> {
    if !(1..=64).contains(&tag.len()) || !tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Ok(None);
    }
    let sql = format!(
        r#"select p.id, p.content, p."contentWarning", p."createdAt" from rmheet p
        where {PUBLIC} and p."communityId" is null
          and exists (select 1 from post_hashtag t join hashtag h on h.id = t."hashtagId"
                      where t."rmheetId" = p.id and h.tag = $1)
        order by p."createdAt" desc, p.id desc limit 40"#
    );
    let rows = db.all("shares.feed.tag", &sql, &[&tag.to_ascii_lowercase()]).await?;
    Ok(Some(Channel {
        title: format!("#{tag} — RMH Studios"),
        link: format!("{SITE_URL}/tag/{tag}"),
        feed: format!("{SITE_URL}/tag/{tag}/rss.xml"),
        description: format!("Public posts tagged #{tag} on RMH Studios."),
        items: rows.iter().map(|row| post(row, None)).collect(),
    }))
}

/// `/u/{handle}/rss.xml`.
pub async fn user(db: &Db, handle: &str) -> Result<Option<Channel>, Fail> {
    if !(1..=64).contains(&handle.len())
        || !handle.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
    {
        return Ok(None);
    }
    // An account that is being deleted is hidden at once.
    let found = r#"select id, name, handle from "user" where handle = $1 and "deletionScheduledAt" is null
        order by id limit 1"#;
    let Some(member) = db.one("shares.feed.member", found, &[&handle]).await? else { return Ok(None) };
    let name = member.get::<_, Option<String>>("name").or_else(|| member.get("handle"));
    let name = name.unwrap_or_else(|| "RMH Studios user".to_owned());
    let sql = format!(
        r#"select p.id, p.content, p."contentWarning", p."createdAt" from rmheet p
        where {PUBLIC} and p."communityId" is null and p."userId" = $1
        order by p."createdAt" desc, p.id desc limit 40"#
    );
    let rows = db.all("shares.feed.user", &sql, &[&member.get::<_, String>("id")]).await?;
    Ok(Some(Channel {
        title: format!("{name} — RMH Studios"),
        link: format!("{SITE_URL}/u/{handle}"),
        feed: format!("{SITE_URL}/u/{handle}/rss.xml"),
        description: format!("Public posts by {name} on RMH Studios."),
        items: rows.iter().map(|row| post(row, None)).collect(),
    }))
}

/// Lower-case words and dashes.
pub fn is_slug(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len())
        && text.as_bytes()[0].is_ascii_alphanumeric()
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// `/c/{slug}/rss.xml`. A private community has none.
pub async fn community(db: &Db, slug: &str, now: At) -> Result<Option<Channel>, Fail> {
    if !is_slug(slug, 64) {
        return Ok(None);
    }
    let found = r#"select id, slug, name, description from community where slug = $1 and "isPrivate" = false"#;
    let Some(community) = db.one("shares.feed.community", found, &[&slug]).await? else { return Ok(None) };
    let id: String = community.get("id");
    // Left out too: a member banned from the site or from here, and one who is leaving.
    let sql = format!(
        r#"select p.id, p.content, p."contentWarning", p."createdAt" from rmheet p
        join "user" u on u.id = p."userId"
        where {PUBLIC} and p."communityId" = $1 and u."deletionScheduledAt" is null
          and (u."bannedUntil" is null or u."bannedUntil" <= $2)
          and not exists (select 1 from community_ban b where b."userId" = u.id and b."communityId" = $1
                          and b.kind = 'ban' and b."liftedAt" is null and (b."endsAt" is null or b."endsAt" > $2))
        order by p."createdAt" desc, p.id desc limit 30"#
    );
    let rows = db.all("shares.feed.community.posts", &sql, &[&id, &now]).await?;
    let ids: Vec<String> = rows.iter().map(|row| row.get("id")).collect();
    // The poll's stored answer is never selected.
    let polls = r#"select q.id, q."rmheetId", q.question, o.text from rmheet_poll q
        left join rmheet_poll_option o on o."pollId" = q.id
        where q."rmheetId" = any($1) order by q."rmheetId", o.position, o.id"#;
    let polls = db.all("shares.feed.community.polls", polls, &[&ids]).await?;
    let items = rows
        .iter()
        .map(|row| {
            let id: String = row.get("id");
            let mut of = polls.iter().filter(|poll| poll.get::<_, String>("rmheetId") == id).peekable();
            let question = of.peek().map(|poll| poll.get::<_, String>("question"));
            let poll = question.map(|question| (question, of.filter_map(|poll| poll.get("text")).collect()));
            post(row, poll)
        })
        .collect();
    let name: String = community.get("name");
    let slug: String = community.get("slug");
    let about = community.get::<_, Option<String>>("description").map(|text| trimmed(&text).to_owned());
    let about = about.filter(|text| !text.is_empty());
    Ok(Some(Channel {
        title: format!("{name} — RMH Studios"),
        link: format!("{SITE_URL}/c/{slug}"),
        feed: format!("{SITE_URL}/c/{slug}/rss.xml"),
        description: about.unwrap_or_else(|| format!("Posts in the {name} community on RMH Studios.")),
        items,
    }))
}

/// `/builds/{slug}/rss.xml`. Only a public, published build whose owner is neither banned nor leaving.
pub async fn build(db: &Db, slug: &str, now: At) -> Result<Option<Channel>, Fail> {
    if !is_slug(slug, 100) {
        return Ok(None);
    }
    let found = r#"select b.id, b.slug, b.title from user_build b join "user" u on u.id = b."userId"
        where b.slug = $1 and b.visibility::text = 'PUBLIC' and b."publishedAt" is not null
          and u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $2)"#;
    let Some(build) = db.one("shares.feed.build", found, &[&slug, &now]).await? else { return Ok(None) };
    let (id, slug, title): (String, String, String) = (build.get("id"), build.get("slug"), build.get("title"));
    let link = format!("{SITE_URL}/builds/{slug}");
    let versions = r#"select id, version, changelog, "createdAt" from build_version where "buildId" = $1
        order by "createdAt" desc, id desc limit 30"#;
    let versions = db.all("shares.feed.build.versions", versions, &[&id]).await?;
    let items = versions
        .iter()
        .map(|row| {
            let (release, version): (String, String) = (row.get("id"), row.get("version"));
            let notes = notes_to_text(row.get::<_, Option<&str>>("changelog").unwrap_or_default());
            Item {
                title: format!("{title} {version}"),
                link: link.clone(),
                guid: format!("{link}#release-{release}"),
                description: if notes.is_empty() { format!("{title} {version} is out.") } else { notes },
                published: Some(row.get("createdAt")),
                ..Item::default()
            }
        })
        .collect();
    Ok(Some(Channel {
        title: format!("{title} releases — RMH Studios"),
        link: link.clone(),
        feed: format!("{SITE_URL}/builds/{slug}/rss.xml"),
        description: format!("Releases of {title} on RMH Studios."),
        items,
    }))
}

/// `/games/{gameId}/updates/rss.xml`, for the game of this `title`.
pub async fn updates(db: &Db, game: &str, title: &str) -> Result<Option<Channel>, Fail> {
    let notes = r#"select id, version, title, body, "createdAt" from game_patch_note where "gameId" = $1
        order by "createdAt" desc, id desc limit 30"#;
    let notes = db.all("shares.feed.updates", notes, &[&game]).await?;
    let link = format!("{SITE_URL}/games/{game}/updates");
    let items = notes
        .iter()
        .map(|row| {
            let (id, version, name): (String, String, String) = (row.get("id"), row.get("version"), row.get("title"));
            Item {
                title: format!("{version}: {name}"),
                link: link.clone(),
                guid: format!("{link}#{id}"),
                description: row.get("body"),
                published: Some(row.get("createdAt")),
                ..Item::default()
            }
        })
        .collect();
    Ok(Some(Channel {
        title: format!("{title} updates — RMH Studios"),
        feed: format!("{link}/rss.xml"),
        link,
        description: format!("Patch notes for {title} on RMH Studios."),
        items,
    }))
}

/// A picture's address, whole.
fn picture(image: Option<String>) -> Option<String> {
    let image = image.filter(|image| !image.is_empty())?;
    Some(if image.starts_with("http") { image } else { format!("{SITE_URL}{image}") })
}

/// `/blog/rss.xml`. Only live Logs that are not a newsroom's alone.
pub async fn blog(db: &Db, now: At) -> Result<Option<Channel>, Fail> {
    let posts = r#"select slug, title, date, description, image, tags from blog_post
        where status = 'published' and "publishedAt" <= $1 and "newsroomOnly" = false order by date desc, id desc"#;
    let mut items = Vec::new();
    for row in db.all("shares.feed.blog", posts, &[&now]).await? {
        let date: String = row.get("date");
        // JavaScript reads dates that Rust does not: such a feed is Node's.
        let published = match date.as_str() {
            "" => None,
            date => match At::parse(date) {
                Some(at) => Some(at),
                None => return Ok(None),
            },
        };
        let link = format!("{SITE_URL}/blog/{}", row.get::<_, String>("slug"));
        items.push(Item {
            title: row.get("title"),
            guid: link.clone(),
            link,
            description: row.get("description"),
            published,
            categories: row.get::<_, Option<Vec<String>>>("tags").unwrap_or_default(),
            image: picture(row.get("image")),
        });
    }
    Ok(Some(Channel {
        title: "RMH Studios — Blog".to_owned(),
        link: format!("{SITE_URL}/blog"),
        feed: format!("{SITE_URL}/blog/rss.xml"),
        description: "Developer logs, updates, and stories from RMH Studios.".to_owned(),
        items,
    }))
}

fn article(row: &Row, published: Option<At>) -> Item {
    let link = format!("{SITE_URL}/news/{}", row.get::<_, String>("slug"));
    Item {
        title: row.get("title"),
        guid: link.clone(),
        link,
        description: row.get("description"),
        published,
        categories: vec![row.get("category")],
        image: picture(row.get("image")),
    }
}

/// `/news/rss.xml`.
pub async fn news(db: &Db) -> Result<Option<Channel>, Fail> {
    let articles = r#"select slug, title, description, category, image, "publishedAt" from news_article
        where status::text = 'PUBLISHED' order by "publishedAt" desc, id desc limit 60"#;
    let rows = db.all("shares.feed.news", articles, &[]).await?;
    Ok(Some(Channel {
        title: "RMH News".to_owned(),
        link: format!("{SITE_URL}/news"),
        feed: format!("{SITE_URL}/news/rss.xml"),
        description: "Headlines from public news feeds, sorted by topic, with AI summaries on RMH Studios.".to_owned(),
        items: rows.iter().map(|row| article(row, Some(row.get("publishedAt")))).collect(),
    }))
}

/// `/news/stories/{slug}/rss.xml`.
pub async fn story(db: &Db, slug: &str) -> Result<Option<Channel>, Fail> {
    if !is_slug(slug, 200) {
        return Ok(None);
    }
    let found = "select id, slug, title, summary from news_story where slug = $1";
    let Some(story) = db.one("shares.feed.story", found, &[&slug]).await? else { return Ok(None) };
    // Newest first: the TypeScript sorts by day, then title as `localeCompare` does, and reverses.
    let articles = r#"select slug, title, date, description, category, image from news_article
        where status::text = 'PUBLISHED' and slug in
          (select "articleSlug" from news_story_article where "storyId" = $1 order by id limit 200)
        order by date collate "und-x-icu" desc, title collate "und-x-icu" desc, id desc"#;
    let rows = db.all("shares.feed.story.articles", articles, &[&story.get::<_, String>("id")]).await?;
    let (slug, title, summary): (String, String, String) =
        (story.get("slug"), story.get("title"), story.get("summary"));
    let items = rows.iter().map(|row| {
        let date: String = row.get("date");
        // `new Date(`${date}T00:00:00Z`)`, which is no date for anything but a day.
        article(row, (date.len() == 10).then(|| At::parse(&format!("{date}T00:00:00Z"))).flatten())
    });
    Ok(Some(Channel {
        title: format!("{title} | RMH News"),
        link: format!("{SITE_URL}/news/stories/{slug}"),
        feed: format!("{SITE_URL}/news/stories/{slug}/rss.xml"),
        description: if summary.is_empty() { format!("Articles in the story {title}, newest first.") } else { summary },
        items: items.collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_is_one_line_counted_as_javascript_counts() {
        assert_eq!(summarize("  a\n\t b\u{a0}c ", 100), "a b c");
        assert_eq!(summarize("abcdef", 4), "abc…");
        assert_eq!(summarize("ab😀cdef", 4), "ab\u{fffd}…");
    }

    #[test]
    fn release_notes_lose_their_marks() {
        assert_eq!(
            notes_to_text("## New\n![shot](/a.png) [link](http://x) **bold** `code`"),
            "New shot link bold code"
        );
    }

    #[test]
    fn a_blank_reason_is_no_warning() {
        assert_eq!(warning(Some("  ".into())), None);
        assert_eq!(warning(Some(" Spoilers ".into())).as_deref(), Some("Content warning: Spoilers"));
    }
}
