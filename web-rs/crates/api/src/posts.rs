//! A post as a card draws it (`lib/feed/map-feed-item.server.ts`, `quoted-original.ts`, `quiet-counts.ts`, `quiz-poll.ts`,
//! `ranked-poll.ts`, `poll-lifecycle.ts`). What a viewer has not paid for, may not read or has not earned is taken out
//! here, for every endpoint alike. A feed's cards are those of `lib/feed/timeline.ts`, which differ in a few fields.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::App;
use crate::db::{Arg, Sql};
use crate::fail::Fail;
use crate::js::{At, DAY, Json};
use crate::people::{self, Person};
use crate::visible;

/// `"type":"rmhark"`, which nothing else that a feed holds is.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "rmhark")]
    Post,
}

/// `FeedItem` of a post. The order of the fields is that of `mapRmharkToFeedItem`, and of `mapOwn` and `mapRepost`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub created_at: At,
    /// The post, where the card is of somebody's repost of it and has that one's id and time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_id: Option<String>,
    pub content: String,
    pub user: Arc<Person>,
    #[serde(flatten)]
    pub counts: Counts,
    pub liked: bool,
    pub reposted: bool,
    pub bookmarked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reposted_by: Option<Arc<Person>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<Quote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poll: Option<Poll>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif_alt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_urls: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_alts: Option<Vec<String>>,
    pub is_sensitive: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_warning: Option<String>,
    pub reply_control: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_take: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_note: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_embed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_vibe: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_trade: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<At>,
    pub reactions: Vec<Reaction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_reply_count: Option<i32>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub deleted: Option<Deleted>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unlock_price: Option<i32>,
}

impl Card {
    /// The id of the post itself.
    pub fn post(&self) -> &str {
        self.actual_id.as_deref().unwrap_or(&self.id)
    }
}

/// What a feed says of every post, though it shows none that was deleted.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deleted {
    pub deleted_at: Option<At>,
    pub deleted_by_admin: bool,
}

/// `null` where the author hides them.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub like_count: Option<i32>,
    pub comment_count: Option<i32>,
    pub repost_count: Option<i32>,
    pub view_count: Option<i32>,
}

impl Counts {
    pub const NOTHING: Counts =
        Counts { like_count: Some(0), comment_count: Some(0), repost_count: Some(0), view_count: Some(0) };
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reaction {
    pub emoji: String,
    pub count: i32,
    pub reacted_by_me: bool,
}

/// The post that another one quotes.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub created_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<Arc<Person>>,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_sensitive: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_warning: Option<String>,
    #[serde(flatten)]
    pub counts: Counts,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif_alt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_urls: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_alts: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_by_admin: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Poll {
    id: String,
    question: String,
    multi_select: bool,
    closes_at: Option<At>,
    ended: bool,
    extended: bool,
    extend_days: Vec<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    ranked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    my_ranking: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Json>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    quiz: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    correct_option_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    explanation: Option<String>,
    total_votes: i64,
    options: Vec<Choice>,
    my_votes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Choice {
    id: String,
    text: String,
    vote_count: i64,
}

impl Poll {
    /// `restampQuizReveal`: a kept card tells the answer only to who has earned it by now.
    pub fn told_to(&mut self, viewer: Option<&str>, author: &str) {
        let earned = viewer == Some(author) || !self.my_votes.is_empty() || self.ended;
        if self.quiz && self.correct_option_id.is_some() && !earned {
            (self.correct_option_id, self.explanation) = (None, None);
        }
    }
}

impl Quote {
    /// `withholdQuotedOriginal`: names neither who wrote it nor when.
    pub fn withhold(&mut self, deleted: bool) {
        self.user = None;
        self.created_at = At(0);
        self.content = if deleted { DELETED } else { UNAVAILABLE }.to_owned();
        self.counts = Counts::NOTHING;
        (self.gif_url, self.gif_alt, self.image_urls, self.image_alts) = (None, None, None, None);
        if deleted {
            self.deleted_at = self.deleted_at.or(Some(At::now()));
        }
    }
}

pub const DELETED: &str = "[This RMHark was deleted by the user]";
pub const REMOVED: &str = "[This post was removed by site moderation]";
const UNAVAILABLE: &str = "[This RMHark is not available]";

/// A row of `rmheet`, with what the viewer has done to it.
pub struct Post {
    pub id: String,
    pub user_id: String,
    pub content: String,
    pub gif_url: Option<String>,
    pub gif_alt: Option<String>,
    pub created_at: At,
    pub deleted_at: Option<At>,
    pub deleted_by_admin: bool,
    pub counts: [i32; 4],
    pub image_urls: Vec<String>,
    pub image_alts: Vec<String>,
    pub audience: String,
    pub unlock_price: Option<i32>,
    pub community_id: Option<String>,
    pub is_sensitive: bool,
    pub content_warning: Option<String>,
    pub original_id: Option<String>,
    pub edited: bool,
    pub reply_control: String,
    /// Take, note, code, vibe page, trade.
    has: [bool; 5],
    pub series_id: Option<String>,
    pub expires_at: Option<At>,
    pub thread_reply_count: i32,
    liked: bool,
    reposted: bool,
    unlocked: bool,
    in_private_community: Option<bool>,
}

/// The columns `Post::read` wants of `rmheet p`, for one viewer.
pub fn columns(sql: &mut Sql, viewer: Option<&str>) {
    sql.push(
        r#"p.id, p."userId", p.content, p."gifUrl", p."gifAlt", p."createdAt", p."deletedAt", p."deletedByAdmin",
        p."likeCount", p."commentCount", p."repostCount", p."viewCount", p."imageUrls", p."imageAlts",
        p.audience::text, p."unlockPrice", p."communityId", p."isSensitive", p."contentWarning", p."originalId",
        p."editedAt" is not null, p."replyControl"::text, p."isTake", p."hasNote", p."hasEmbed", p."hasVibe",
        p."hasTrade", p."seriesId", p."expiresAt", p."threadReplyCount",
        (select c."isPrivate" from community c where c.id = p."communityId")"#,
    );
    match viewer {
        Some(viewer) => {
            let viewer = sql.arg(viewer.to_owned());
            for table in ["rmheet_like", "rmheet_repost", "post_unlock"] {
                sql.push(&format!(
                    r#", exists (select 1 from {table} m where m."rmheetId" = p.id and m."userId" = {viewer})"#
                ));
            }
        }
        None => drop(sql.push(", false, false, false")),
    }
}

/// How many columns that is.
pub const WIDTH: usize = 34;

impl Post {
    pub fn read(row: &Row) -> Result<Post, Fail> {
        Ok(Post {
            id: row.try_get(0)?,
            user_id: row.try_get(1)?,
            content: row.try_get(2)?,
            gif_url: row.try_get(3)?,
            gif_alt: row.try_get(4)?,
            created_at: row.try_get(5)?,
            deleted_at: row.try_get(6)?,
            deleted_by_admin: row.try_get(7)?,
            counts: [row.try_get(8)?, row.try_get(9)?, row.try_get(10)?, row.try_get(11)?],
            image_urls: row.try_get(12)?,
            image_alts: row.try_get(13)?,
            audience: row.try_get(14)?,
            unlock_price: row.try_get(15)?,
            community_id: row.try_get(16)?,
            is_sensitive: row.try_get(17)?,
            content_warning: row.try_get(18)?,
            original_id: row.try_get(19)?,
            edited: row.try_get(20)?,
            reply_control: row.try_get(21)?,
            has: [row.try_get(22)?, row.try_get(23)?, row.try_get(24)?, row.try_get(25)?, row.try_get(26)?],
            series_id: row.try_get(27)?,
            expires_at: row.try_get(28)?,
            thread_reply_count: row.try_get(29)?,
            in_private_community: row.try_get(30)?,
            liked: row.try_get(31)?,
            reposted: row.try_get(32)?,
            unlocked: row.try_get(33)?,
        })
    }

    /// `isLocked`.
    pub fn is_locked(&self, viewer: Option<&str>) -> bool {
        self.unlock_price.is_some_and(|price| price > 0) && viewer != Some(&self.user_id) && !self.unlocked
    }

    /// A community that could not be read counts as private.
    fn is_public(&self) -> bool {
        let is_private = self.community_id.is_some() && self.in_private_community != Some(false);
        self.audience == "PUBLIC" && !is_private
    }

    pub fn is_in_private_community(&self) -> bool {
        self.in_private_community == Some(true)
    }

    /// `quotedOriginalVisibleTo`: whether a post that quotes it may show it to the viewer.
    pub fn is_quotable(&self, viewer: Option<&str>, blocked: &[String]) -> bool {
        let is_free = self.unlock_price.unwrap_or(0) <= 0;
        let is_open = self.is_public() && is_free && !self.is_sensitive;
        self.deleted_at.is_none() && (viewer == Some(&self.user_id) || !blocked.contains(&self.user_id) && is_open)
    }

    fn counts_for(&self, author: &Person, viewer: Option<&str>) -> Counts {
        if author.hides_counts_from(viewer) {
            return Counts::default();
        }
        let [like, comment, repost, view] = self.counts.map(Some);
        Counts { like_count: like, comment_count: comment, repost_count: repost, view_count: view }
    }
}

/// The rows of `rmheet p` that `rest` finds. `rest` is all that follows `from rmheet p where true`, and its first words
/// come from `visible`, or say why they need not.
pub async fn rows(
    app: &App,
    name: &'static str,
    viewer: Option<&str>,
    rest: impl AsyncFnOnce(&mut Sql) -> Result<(), Fail>,
) -> Result<Vec<Post>, Fail> {
    let mut sql = Sql::new("select ");
    columns(&mut sql, viewer);
    sql.push(" from rmheet p where true");
    rest(&mut sql).await?;
    sql.all(&app.db, name).await?.iter().map(Post::read).collect()
}

fn distinct<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut seen = HashSet::new();
    ids.filter(|id| seen.insert(id.as_str())).cloned().collect()
}

/// `mapRmharksWithBoundedReactions`: the cards of these posts, in their order.
pub async fn cards(app: &App, posts: &[Post], viewer: Option<&str>) -> Result<Vec<Card>, Fail> {
    drawn(app, &posts.iter().collect::<Vec<_>>(), viewer, false).await
}

/// The same as a feed has them (`mapOwn`): of authors as they were a minute ago at most, with the counts a poll keeps of
/// itself, and without how a poll was ranked. A post may be there twice.
pub async fn feed_cards(app: &App, posts: &[&Post], viewer: Option<&str>) -> Result<Vec<Card>, Fail> {
    drawn(app, posts, viewer, true).await
}

async fn drawn(app: &App, posts: &[&Post], viewer: Option<&str>, feed: bool) -> Result<Vec<Card>, Fail> {
    if posts.is_empty() {
        return Ok(Vec::new());
    }
    let ids = distinct(posts.iter().map(|post| &post.id));
    let quoted = distinct(posts.iter().filter_map(|post| post.original_id.as_ref()));
    let originals = async {
        if quoted.is_empty() {
            return Ok(HashMap::new());
        }
        // Whether the viewer may see it is decided on the card, which says so when they may not.
        let found = rows(app, "rmheet.quoted", None, async |sql| {
            let ids = sql.arg(quoted);
            sql.push(&format!(" and p.id = any({ids})"));
            Ok(())
        });
        Ok(found.await?.into_iter().map(|post| (post.id.clone(), post)).collect::<HashMap<_, _>>())
    };
    let (originals, reactions, bookmarked, polls, blocked) = tokio::try_join!(
        originals,
        reactions(app, &ids, viewer),
        bookmarked(app, &ids, viewer),
        polls(app, &ids, viewer, feed),
        visible::blocked(app, viewer),
    )?;
    let authors = distinct(posts.iter().copied().chain(originals.values()).map(|post| &post.user_id));
    let people = if feed { people::known(app, &authors).await? } else { people::fresh(app, &authors).await? };
    let person = |id: &String| match people.get(id) {
        Some(person) => Ok(person.clone()),
        None if feed => Ok(Arc::new(Person::nameless(id))),
        None => Err(Fail::broke(format_args!("a post's author {id} is not there"))),
    };
    posts
        .iter()
        .map(|post| {
            let author = person(&post.user_id)?;
            let original = post.original_id.as_ref().and_then(|id| originals.get(id));
            let quote = original.map(|post| Ok::<_, Fail>(quote(post, person(&post.user_id)?, viewer, &blocked)));
            let poll = polls.get(&post.id).cloned().map(|poll| poll.shown(&author, viewer));
            let mut card = card(
                post,
                author,
                viewer,
                quote.transpose()?,
                poll,
                reactions.get(&post.id).cloned().unwrap_or_default(),
                bookmarked.contains(&post.id),
            );
            card.deleted = feed.then_some(Deleted { deleted_at: None, deleted_by_admin: post.deleted_by_admin });
            Ok(card)
        })
        .collect()
}

fn card(
    post: &Post,
    author: Arc<Person>,
    viewer: Option<&str>,
    original: Option<Quote>,
    poll: Option<Poll>,
    reactions: Vec<Reaction>,
    bookmarked: bool,
) -> Card {
    // What is locked keeps only what makes one want it.
    let locked = post.is_locked(viewer);
    let open = |text: &Option<String>| text.clone().filter(|_| !locked);
    let list = |list: &Vec<String>| (!locked).then(|| list.clone());
    let [is_take, has_note, has_embed, has_vibe, has_trade] = post.has;
    Card {
        id: post.id.clone(),
        kind: Kind::Post,
        created_at: post.created_at,
        actual_id: None,
        reposted_by: None,
        deleted: None,
        content: if locked { String::new() } else { post.content.clone() },
        counts: post.counts_for(&author, viewer),
        user: author,
        liked: post.liked,
        reposted: post.reposted,
        bookmarked,
        edited: Some(post.edited),
        original,
        poll: poll.filter(|_| !locked),
        gif_url: open(&post.gif_url),
        gif_alt: open(&post.gif_alt),
        image_urls: list(&post.image_urls),
        image_alts: list(&post.image_alts),
        is_sensitive: post.is_sensitive,
        content_warning: post.content_warning.clone(),
        reply_control: post.reply_control.clone(),
        is_take,
        has_note,
        has_embed,
        has_vibe,
        has_trade,
        series_id: post.series_id.clone(),
        expires_at: post.expires_at,
        reactions,
        thread_reply_count: Some(post.thread_reply_count),
        locked,
        unlock_price: post.unlock_price.filter(|_| locked),
    }
}

/// `mapQuotedOriginal`. A card that may not be shown says neither who wrote it nor when.
fn quote(post: &Post, author: Arc<Person>, viewer: Option<&str>, blocked: &[String]) -> Quote {
    let empty = |known: bool, content: &str| Quote {
        id: post.id.clone(),
        kind: Kind::Post,
        created_at: if known { post.created_at } else { At(0) },
        user: known.then(|| author.clone()),
        content: content.to_owned(),
        is_sensitive: None,
        content_warning: None,
        counts: Counts::NOTHING,
        gif_url: None,
        gif_alt: None,
        image_urls: None,
        image_alts: None,
        deleted_at: None,
        deleted_by_admin: None,
    };
    if post.deleted_at.is_some() {
        let why = if post.deleted_by_admin { REMOVED } else { DELETED };
        return Quote {
            deleted_at: post.deleted_at,
            deleted_by_admin: Some(post.deleted_by_admin),
            ..empty(post.is_public(), why)
        };
    }
    if !post.is_quotable(viewer, blocked) {
        return empty(false, UNAVAILABLE);
    }
    let with_media = post.unlock_price.unwrap_or(0) == 0 && post.audience == "PUBLIC";
    Quote {
        is_sensitive: Some(post.is_sensitive),
        content_warning: post.content_warning.clone(),
        counts: post.counts_for(&author, viewer),
        gif_url: post.gif_url.clone().filter(|_| with_media),
        gif_alt: post.gif_alt.clone().filter(|_| with_media),
        image_urls: with_media.then(|| post.image_urls.clone()),
        image_alts: with_media.then(|| post.image_alts.clone()),
        ..empty(true, &post.content)
    }
}

/// `loadBoundedReactionSummaries`: how often each emoji, the most used first.
async fn reactions(app: &App, ids: &Vec<String>, viewer: Option<&str>) -> Result<HashMap<String, Vec<Reaction>>, Fail> {
    // As Node asks it, so that two emoji of one count come in one order.
    let counts = r#"select "rmheetId", emoji, count(*)::int from rmheet_reaction where "rmheetId" = any($1)
        group by "rmheetId", emoji"#;
    let own = r#"select "rmheetId", emoji from rmheet_reaction where "rmheetId" = any($1) and "userId" = $2"#;
    let own = async {
        match viewer {
            Some(viewer) => app.db.all("rmheetReaction.own", own, &[ids, &viewer]).await,
            None => Ok(Vec::new()),
        }
    };
    let args: [&dyn Arg; 1] = [ids];
    let (counts, own) = tokio::try_join!(app.db.all("rmheetReaction.counts", counts, &args), own)?;
    let own = own
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<HashSet<(String, String)>, Fail>>()?;
    let mut all: HashMap<String, Vec<Reaction>> = HashMap::new();
    for row in &counts {
        let key: (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let reaction = Reaction { reacted_by_me: own.contains(&key), emoji: key.1, count: row.try_get(2)? };
        all.entry(key.0).or_default().push(reaction);
    }
    for reactions in all.values_mut() {
        reactions.sort_by_key(|reaction| std::cmp::Reverse(reaction.count));
    }
    Ok(all)
}

/// `loadBookmarkedPostIds`.
async fn bookmarked(app: &App, ids: &Vec<String>, viewer: Option<&str>) -> Result<HashSet<String>, Fail> {
    let Some(viewer) = viewer else { return Ok(HashSet::new()) };
    let sql = r#"select "entityId" from saved_item
        where "userId" = $1 and "entityType" = 'rmhark' and "entityId" = any($2)"#;
    app.db.all("savedItem.posts", sql, &[&viewer, ids]).await?.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

#[derive(Clone)]
struct PollRow {
    id: String,
    question: String,
    multi_select: bool,
    created_at: At,
    closes_at: Option<At>,
    closed_at: Option<At>,
    extended: bool,
    ranked: bool,
    result: Option<Json>,
    correct: Option<String>,
    explanation: Option<String>,
    options: Vec<OptionRow>,
}

#[derive(Clone)]
struct OptionRow {
    choice: Choice,
    /// The viewer's own votes for it, by rank.
    own: Vec<i32>,
}

/// `kept`: with the counts the options keep, and as if none was ranked.
async fn polls(
    app: &App,
    ids: &Vec<String>,
    viewer: Option<&str>,
    kept: bool,
) -> Result<HashMap<String, PollRow>, Fail> {
    let sql = r#"select l."rmheetId", l.id, l.question, l."multiSelect", l."createdAt", l."closesAt", l."closedAt",
            l."extendedAt" is not null, l.ranked, l."resultJson", l."correctOptionId", l.explanation, o.id, o.text,
            case when l.ranked or $3 then o."voteCount"
                else (select count(*) from rmheet_poll_vote v where v."optionId" = o.id)::int end,
            array(select coalesce(v.rank, 1) from rmheet_poll_vote v where v."optionId" = o.id and v."userId" = $2)
        from rmheet_poll l left join rmheet_poll_option o on o."pollId" = l.id
        where l."rmheetId" = any($1) order by l.id, o.position"#;
    let mut all: HashMap<String, PollRow> = HashMap::new();
    for row in &app.db.all("rmheetPoll.ofPosts", sql, &[ids, &viewer.map(str::to_owned), &kept]).await? {
        let post: String = row.try_get(0)?;
        if !all.contains_key(&post) {
            let poll = PollRow {
                id: row.try_get(1)?,
                question: row.try_get(2)?,
                multi_select: row.try_get(3)?,
                created_at: row.try_get(4)?,
                closes_at: row.try_get(5)?,
                closed_at: row.try_get(6)?,
                extended: row.try_get(7)?,
                ranked: row.try_get::<_, bool>(8)? && !kept,
                result: row.try_get(9)?,
                correct: row.try_get::<_, Option<String>>(10)?.filter(|id| !id.is_empty()),
                explanation: row.try_get::<_, Option<String>>(11)?.filter(|text| !text.is_empty()),
                options: Vec::new(),
            };
            all.insert(post.clone(), poll);
        }
        if let (Some(poll), Some(id)) = (all.get_mut(&post), row.try_get::<_, Option<String>>(12)?) {
            let choice = Choice { id, text: row.try_get(13)?, vote_count: row.try_get::<_, i32>(14)?.into() };
            poll.options.push(OptionRow { choice, own: row.try_get(15)? });
        }
    }
    Ok(all)
}

impl PollRow {
    fn shown(self, author: &Person, viewer: Option<&str>) -> Poll {
        let now = At::now();
        let end = self.closed_at.or(self.closes_at);
        let ended = end.is_some_and(|end| end <= now);
        // An author can move the end, up to thirty days from the start.
        let extend_days = match self.closes_at.filter(|_| !ended) {
            Some(closes) => {
                [1, 3, 7].into_iter().filter(|days| closes.0 + days * DAY <= self.created_at.0 + 30 * DAY).collect()
            }
            None => Vec::new(),
        };
        let voted = self.options.iter().any(|option| !option.own.is_empty());
        let mut ranking: Vec<(i32, &str)> = self
            .options
            .iter()
            .flat_map(|option| option.own.iter().map(|rank| (*rank, option.choice.id.as_str())))
            .collect();
        ranking.sort_by_key(|(rank, _)| *rank);
        // The answer of a quiz is for who made it, who voted, and everybody once it is over.
        let quiz = self.correct.is_some();
        let earned = viewer == Some(&author.id) || voted || ended;
        let result = self.result.as_ref().filter(|_| self.ranked && ended);
        Poll {
            my_ranking: if self.ranked { ranking.iter().map(|(_, id)| (*id).to_owned()).collect() } else { Vec::new() },
            result: result.and_then(|result| ranked_result(result, author.hides_counts_from(viewer))),
            id: self.id,
            question: self.question,
            multi_select: self.multi_select,
            closes_at: end,
            ended,
            extended: self.extended,
            extend_days,
            ranked: self.ranked,
            quiz,
            correct_option_id: self.correct.filter(|_| earned),
            explanation: self.explanation.filter(|_| quiz && earned),
            total_votes: self.options.iter().map(|option| option.choice.vote_count).sum(),
            my_votes: self
                .options
                .iter()
                .filter(|option| !option.own.is_empty())
                .map(|option| option.choice.id.clone())
                .collect(),
            options: self.options.into_iter().map(|option| option.choice).collect(),
        }
    }
}

/// `parseStoredResult` and `viewRankedResult`. With the counts hidden, a round says only shares.
fn ranked_result(stored: &Json, hidden: bool) -> Option<Json> {
    let rounds = stored.get("rounds")?.as_array()?;
    let ballots = stored.get("ballots")?.as_f64()?;
    let exhausted = stored.get("exhausted")?.as_f64()?;
    let winner = match stored.get("winnerOptionId") {
        Some(winner @ (Json::Null | Json::String(_))) => winner.clone(),
        _ => return None,
    };
    let number = |value: f64| if hidden { Json::Null } else { Json::Number(value) };
    let shares = |round: &Json| {
        let tally = round.get("tally").and_then(Json::as_object).unwrap_or_default();
        let total: f64 = tally.iter().filter_map(|(_, count)| count.as_f64()).sum();
        let share = |count: &Json| {
            let share = if total > 0.0 { count.as_f64().unwrap_or(0.0) / total * 100.0 } else { 0.0 };
            Json::Number((share + 0.5).floor())
        };
        let tally = tally.iter().map(|(id, count)| (id.clone(), share(count))).collect();
        let mut fields = vec![("tally".to_owned(), Json::Object(tally))];
        fields.extend(round.get("eliminatedOptionId").map(|id| ("eliminatedOptionId".to_owned(), id.clone())));
        Json::Object(fields)
    };
    let rounds = if hidden { rounds.iter().map(shares).collect() } else { rounds.to_vec() };
    Some(Json::Object(
        [
            ("winnerOptionId", winner),
            ("rounds", Json::Array(rounds)),
            ("exhausted", number(exhausted)),
            ("ballots", number(ballots)),
            ("percentOnly", Json::Bool(hidden)),
        ]
        .map(|(name, value)| (name.to_owned(), value))
        .into(),
    ))
}
