//! `discovery.post-created`: keyword alerts (`lib/discovery/alerts.server.ts`, `lib/search/keyword-alerts.ts`) and the
//! watchers of a community (`lib/discovery/watch.server.ts`).

use std::collections::HashSet;

use serde_json::Value;
use site_api::fail::Fail;
use site_api::js;
use site_api::notify::{self, Notice, Preview, Type};
use site_api::visible;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

use super::discovery::{preview_text, snip};
use crate::Ctx;

const MAX_CANDIDATES: i64 = 5000;
const MAX_RECIPIENTS: usize = 200;
const MAX_ALERT_LENGTH: usize = 80;
const MAX_WATCHERS: i64 = 500;

/// Small letters and no accents.
fn fold(text: &str) -> String {
    let bare: String = text.nfd().filter(|c| c.general_category_group() != GeneralCategoryGroup::Mark).collect();
    bare.to_lowercase()
}

fn of_a_word(c: char) -> bool {
    js::is_letter(c) || js::is_number(c)
}

/// The runs of letters and numbers, and where each starts and ends.
fn runs(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices() {
        match (of_a_word(c), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                found.push((from, at));
                start = None;
            }
            _ => {}
        }
    }
    found.extend(start.map(|from| (from, text.len())));
    found
}

struct Term {
    tag: bool,
    words: Vec<String>,
}

impl Term {
    fn read(term: &str) -> Option<Term> {
        let tag = term.starts_with('#');
        let folded = fold(term.strip_prefix('#').unwrap_or(term));
        let words: Vec<String> = runs(&folded).into_iter().map(|(a, b)| folded[a..b].to_owned()).collect();
        (!words.is_empty()).then_some(Term { tag, words })
    }

    /// Whole words, in order, with anything but a letter or a number between them. A tag has its `#` before it.
    fn is_in(&self, text: &str, runs: &[(usize, usize)]) -> bool {
        runs.windows(self.words.len()).any(|window| {
            if !window.iter().zip(&self.words).all(|(&(a, b), word)| &text[a..b] == word) {
                return false;
            }
            if !self.tag {
                return true;
            }
            let joins = |c: char| of_a_word(c) || c == '_';
            let mut before = text[..window[0].0].chars().rev();
            let after = text[window[window.len() - 1].1..].chars().next();
            before.next() == Some('#') && !before.next().is_some_and(joins) && !after.is_some_and(joins)
        })
    }
}

/// `compileAlert` and `matches`, at once: each `word` or `"a phrase"` must be there, and none after a `-`.
fn matches(source: &str, content: &str) -> bool {
    let trimmed = js::head(js::trim(source), MAX_ALERT_LENGTH);
    let text = fold(content);
    let found = runs(&text);
    let mut rest = trimmed;
    let mut wanted = false;
    loop {
        rest = rest.trim_start_matches(js::is_space);
        if rest.is_empty() {
            return wanted;
        }
        let without = rest.strip_prefix('-').filter(|after| after.chars().next().is_some_and(|c| !js::is_space(c)));
        let body = without.unwrap_or(rest);
        let quoted = body.strip_prefix('"').and_then(|after| after.split_once('"')).filter(|(in_, _)| !in_.is_empty());
        let (term, after) = quoted.unwrap_or_else(|| {
            let end = body.find(js::is_space).unwrap_or(body.len());
            body.split_at(end)
        });
        rest = after;
        let Some(term) = Term::read(term) else { continue };
        if term.is_in(&text, &found) == without.is_some() {
            return false;
        }
        wanted |= without.is_none();
    }
}

struct Post {
    id: String,
    author: String,
    content: String,
    warning: Option<String>,
    link: String,
}

impl Post {
    fn preview(&self) -> String {
        snip(&preview_text(self.content.clone(), self.warning.as_deref()), 140)
    }
}

async fn alert(ctx: &Ctx, post: &Post) -> Result<(), Fail> {
    let folded = fold(&post.content);
    let mut seen = HashSet::new();
    let tokens: Vec<String> = runs(&folded)
        .into_iter()
        .map(|(a, b)| folded[a..b].to_owned())
        .filter(|token| seen.insert(token.clone()))
        .take(400)
        .collect();
    if tokens.is_empty() {
        return Ok(());
    }
    let candidates = ctx
        .db
        .all(
            "jobs.alerts.candidates",
            r#"select "ownerId", query from custom_feed where notify and anchor = any($1) and "ownerId" <> $2 limit $3"#,
            &[&tokens, &post.author, &MAX_CANDIDATES],
        )
        .await?;
    let mut hits: Vec<(String, String)> = Vec::new();
    for row in candidates {
        let owner: String = row.try_get(0)?;
        let query: Option<String> = row.try_get(1)?;
        let Some(query) = query.filter(|query| !query.is_empty()) else { continue };
        if hits.len() >= MAX_RECIPIENTS || hits.iter().any(|(known, _)| *known == owner) {
            continue;
        }
        if matches(&query, &post.content) {
            hits.push((owner, query));
        }
    }
    if hits.is_empty() {
        return Ok(());
    }
    let app = ctx.app().await?;
    let mut allowed = Vec::new();
    for (user, _) in &hits {
        let hidden = visible::hidden(app, Some(user)).await;
        let muted = visible::muted_words(app, Some(user)).await?;
        if hidden.contains(&post.author)
            || muted.iter().any(|word| !js::trim(word).is_empty() && folded.contains(&fold(word)))
        {
            continue;
        }
        allowed.push(user.clone());
    }
    // The ledger is what keeps it to once: only who got a row is told.
    let created = ctx
        .db
        .all(
            "jobs.alerts.record",
            r#"insert into keyword_alert_hit ("userId", "rmheetId") select u, $2 from unnest($1::text[]) u
               on conflict do nothing returning "userId""#,
            &[&allowed, &post.id],
        )
        .await?;
    let text = post.preview();
    for row in created {
        let user: String = row.try_get(0)?;
        let keyword = hits.iter().find(|(owner, _)| *owner == user).map(|(_, query)| query.clone()).unwrap_or_default();
        notify::create(
            app,
            &Notice {
                actor: Some(&post.author),
                entity: Some(("keyword-alert", &post.id)),
                preview: Preview::key(
                    "keyword-alert",
                    vec![("keyword", keyword.into()), ("text", text.clone().into())],
                ),
                link: Some(&post.link),
                ..Notice::new(&user, Type::System)
            },
        )
        .await;
    }
    Ok(())
}

/// Those who watch the community: at "important" for a post by a moderator alone, never across a block or a mute, never
/// under a ban, and in a private community only its members of today.
async fn watchers(ctx: &Ctx, post: &Post, community: &str, paid: bool) -> Result<(), Fail> {
    let rows = ctx
        .db
        .all(
            "jobs.watch.community",
            r#"select w."userId" from (select "userId", level from watch
                 where kind = 'community' and "targetId" = $1 and "userId" <> $2 limit $3) w
               where (w.level = 'all' or (w.level = 'important' and exists (select 1 from community_member m
                   where m."communityId" = $1 and m."userId" = $2 and m.role in ('MOD', 'ADMIN'))))
                 and not exists (select 1 from user_block b where (b."blockerId" = w."userId" and b."blockedId" = $2)
                   or (b."blockerId" = $2 and b."blockedId" = w."userId"))
                 and not exists (select 1 from user_mute um where um."muterId" = w."userId" and um."mutedId" = $2
                   and (um."expiresAt" is null or um."expiresAt" > $4))
                 and not exists (select 1 from community_ban cb where cb."communityId" = $1 and cb."userId" = w."userId"
                   and cb.kind = 'ban' and cb."liftedAt" is null and (cb."endsAt" is null or cb."endsAt" > $4))
                 and (exists (select 1 from community c where c.id = $1 and not c."isPrivate")
                   or (exists (select 1 from community c where c.id = $1)
                     and exists (select 1 from community_member m where m."communityId" = $1 and m."userId" = w."userId")))"#,
            &[&community, &post.author, &MAX_WATCHERS, &ctx.now],
        )
        .await?;
    if rows.is_empty() {
        return Ok(());
    }
    // A paid post's words are what its readers pay for.
    let text = Some(if paid { String::new() } else { post.preview() }).filter(|text| !text.is_empty());
    let text = text.unwrap_or_else(|| "New post".to_owned());
    let app = ctx.app().await?;
    for row in rows {
        let user: String = row.try_get(0)?;
        notify::create(
            app,
            &Notice {
                actor: Some(&post.author),
                entity: Some(("watch-community", community)),
                preview: Preview::Text(&text),
                link: Some(&post.link),
                dedupe_unread: true,
                ..Notice::new(&user, Type::System)
            },
        )
        .await;
    }
    Ok(())
}

pub async fn post_created(ctx: &Ctx, data: &Value) -> Result<(), Fail> {
    let id = data["postId"].as_str().ok_or_else(|| Fail::broke("no postId"))?;
    let row = ctx
        .db
        .one(
            "jobs.alerts.post",
            r#"select p."userId", p.content, p."contentWarning", p.audience::text, p."deletedAt" is not null,
                 p."communityId", p."unlockPrice", coalesce(c."isPrivate", false), u.handle
               from rmheet p join "user" u on u.id = p."userId" left join community c on c.id = p."communityId"
               where p.id = $1"#,
            &[&id],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    if row.try_get(4)? || row.try_get::<_, String>(3)? != "PUBLIC" {
        return Ok(());
    }
    let author: String = row.try_get(0)?;
    let handle: Option<String> = row.try_get(8)?;
    let community: Option<String> = row.try_get(5)?;
    let paid = row.try_get::<_, Option<i32>>(6)?.unwrap_or(0) > 0;
    let private: bool = row.try_get(7)?;
    let post = Post {
        link: format!("/u/{}/post/{id}", handle.as_deref().unwrap_or(&author)),
        id: id.to_owned(),
        content: row.try_get(1)?,
        warning: row.try_get(2)?,
        author,
    };
    // A paid post is never matched: a match would be a probe of the locked words.
    if !paid && !js::trim(&post.content).is_empty() && !private {
        alert(ctx, &post).await?;
    }
    if let Some(community) = community {
        watchers(ctx, &post, &community, paid).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_match_whole_words_and_phrases() {
        assert!(matches("café", "A CAFE."));
        assert!(!matches("art", "start"));
        assert!(matches("\"slice it\"", "Slice-it, again"));
        assert!(!matches("slice -leak", "slice leak"));
        assert!(matches("#tag", "a #tag."));
        assert!(!matches("#tag", "tag x#tag #tag_2"));
        assert!(!matches("-only", "anything"));
    }
}
