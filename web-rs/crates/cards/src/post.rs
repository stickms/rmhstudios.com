//! The cards of a post, the landscape one and the story (`lib/og/post-image.server.tsx`, `post-story.server.tsx`), who
//! may see what on them (`lib/og/post-visibility.ts`), and the stat card of a moment (`stat-card.server.tsx`).

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use site_api::js::{self, At};

use crate::chrome::*;
use crate::collage;
use crate::draw::Size;
use crate::html::{div, span};
use crate::media;
use crate::theme::*;
use crate::{Env, Undrawn};

const TEN_MINUTES: Duration = Duration::from_secs(10 * 60);

/// What the decision to show a post reads. A post that is not there is `None`, and shows nothing.
#[derive(Clone, Copy, Default)]
pub struct Subject<'a> {
    pub deleted: bool,
    pub audience: Option<&'a str>,
    pub unlock_price: Option<i32>,
    pub sensitive: bool,
    pub warning: Option<&'a str>,
    /// Its community is private.
    pub private: bool,
}

/// `postCardShowsContent`: a card is public, so only a live, public, free, unflagged post outside a private community
/// is drawn with its text, poll and pictures.
pub fn shows_content(post: Option<Subject<'_>>) -> bool {
    post.is_some_and(|post| {
        !post.deleted
            && post.audience == Some("PUBLIC")
            && post.unlock_price.unwrap_or(0) <= 0
            && !post.private
            && !post.sensitive
    })
}

/// `postCardContentWarning`: the reason a card may print in place of a warned post's text.
pub fn warning_shown<'a>(post: Option<Subject<'a>>) -> Option<&'a str> {
    let post = post?;
    let reason = js::trim(post.warning.unwrap_or(""));
    (!reason.is_empty() && shows_content(Some(Subject { sensitive: false, ..post }))).then_some(reason)
}

/// `postCardCommunityName`, of a community's name and whether it is private: a private one's name is members' only.
pub fn community_name(community: Option<(&str, bool)>) -> Option<&str> {
    community.filter(|(_, private)| !private).map(|(name, _)| name)
}

#[derive(Clone, Default)]
pub struct Author {
    pub name: Option<String>,
    pub handle: Option<String>,
    pub image: Option<String>,
    pub verified: bool,
    pub hides_counts: bool,
}

/// The post that is quoted, as stored.
#[derive(Clone, Default)]
pub struct Original {
    pub content: String,
    pub deleted: bool,
    pub audience: String,
    pub unlock_price: Option<i32>,
    pub sensitive: bool,
    pub private: bool,
    pub updated_at: Option<At>,
    pub author: Option<Author>,
}

/// A post as stored: nothing in it has been judged yet.
#[derive(Clone, Default)]
pub struct Stored {
    pub content: String,
    pub gif_url: Option<String>,
    pub image_urls: Vec<String>,
    pub sensitive: bool,
    pub warning: Option<String>,
    pub deleted: bool,
    pub audience: String,
    pub unlock_price: Option<i32>,
    pub created_at: Option<At>,
    pub updated_at: Option<At>,
    /// Likes, replies, reposts.
    pub counts: (i32, i32, i32),
    pub author: Option<Author>,
    pub poll: Option<(String, Vec<String>)>,
    /// Name, and whether it is private.
    pub community: Option<(String, bool)>,
    pub original: Option<Original>,
}

impl Stored {
    fn subject(&self) -> Subject<'_> {
        Subject {
            deleted: self.deleted,
            audience: Some(&self.audience),
            unlock_price: self.unlock_price,
            sensitive: self.sensitive,
            warning: self.warning.as_deref(),
            private: self.community.as_ref().is_some_and(|(_, private)| *private),
        }
    }
}

impl Original {
    fn subject(&self) -> Subject<'_> {
        Subject {
            deleted: self.deleted,
            audience: Some(&self.audience),
            unlock_price: self.unlock_price,
            sensitive: self.sensitive,
            warning: None,
            private: self.private,
        }
    }
}

pub struct Quote {
    pub name: String,
    pub handle: Option<String>,
    pub content: String,
}

/// What the landscape card draws. Only `landscape` makes one of a stored post.
#[derive(Default)]
pub struct Card {
    pub id: String,
    pub revision: String,
    pub content: String,
    pub name: String,
    pub handle: Option<String>,
    pub image: Option<String>,
    pub verified: bool,
    pub created_at: Option<At>,
    /// Likes, replies, reposts, or None where the author hides them.
    pub counts: Option<(i32, i32, i32)>,
    pub images: Vec<String>,
    pub gif: Option<String>,
    pub question: Option<String>,
    pub options: Vec<String>,
    pub community: Option<String>,
    pub quote: Option<Quote>,
}

fn notice(post: Option<&Stored>, shown: bool) -> String {
    let subject = post.map(Stored::subject);
    if shown {
        return post.map(|post| post.content.clone()).unwrap_or_default();
    }
    warning_shown(subject).map(|reason| format!("Content warning: {reason}")).unwrap_or_default()
}

/// The route of the landscape card: what of the post may be drawn. `id` is the one asked for.
pub fn landscape(id: &str, post: Option<Stored>) -> Card {
    let shown = shows_content(post.as_ref().map(Stored::subject));
    let warned = warning_shown(post.as_ref().map(Stored::subject)).is_some();
    let content = notice(post.as_ref(), shown);
    let exists = post.is_some();
    let post = post.unwrap_or_default();
    let author = post.author.clone();
    let hides = author.as_ref().is_some_and(|author| author.hides_counts);
    let show_quote = shown && shows_content(post.original.as_ref().map(Original::subject));
    let community =
        community_name(post.community.as_ref().map(|(name, private)| (name.as_str(), *private))).map(str::to_owned);
    let quoted_at = match &post.original {
        Some(original) if show_quote => format!("q{}", original.updated_at.map_or(0, |at| at.0)),
        _ => "n".to_owned(),
    };
    let revision = format!(
        "{}:{}:{}:{}:{quoted_at}",
        post.updated_at.map_or(0, |at| at.0),
        if shown {
            1
        } else if warned {
            2
        } else {
            0
        },
        u8::from(community.as_ref().is_some_and(|name| !name.is_empty())),
        if hides { "q" } else { "c" },
    );
    let author = author.unwrap_or_default();
    Card {
        // A missing post draws the generic card under one key, not one per made-up id.
        id: if exists { id.to_owned() } else { "missing".to_owned() },
        revision,
        content,
        name: author.name.unwrap_or_else(|| "RMH Studios".to_owned()),
        handle: author.handle,
        image: author.image,
        verified: author.verified,
        created_at: post.created_at,
        counts: (!hides).then_some(post.counts),
        images: if shown { post.image_urls } else { Vec::new() },
        gif: post.gif_url.filter(|_| shown),
        question: post.poll.as_ref().filter(|_| shown).map(|(question, _)| question.clone()),
        options: post.poll.filter(|_| shown).map(|(_, options)| options).unwrap_or_default(),
        community,
        quote: post.original.filter(|_| show_quote).map(|original| {
            let author = original.author.unwrap_or_default();
            Quote {
                name: author.name.unwrap_or_else(|| "Someone".to_owned()),
                handle: author.handle,
                content: original.content,
            }
        }),
    }
}

#[derive(Default)]
pub struct Story {
    pub id: String,
    pub content: String,
    pub name: String,
    pub handle: Option<String>,
    pub image: Option<String>,
}

/// The route of the story card, through the same gate.
pub fn story(id: &str, post: Option<Stored>) -> Story {
    let shown = shows_content(post.as_ref().map(Stored::subject));
    let content = notice(post.as_ref(), shown);
    let exists = post.is_some();
    let author = post.and_then(|post| post.author).unwrap_or_default();
    Story {
        id: if exists { id.to_owned() } else { "missing".to_owned() },
        content,
        name: author.name.unwrap_or_else(|| "RMH Studios".to_owned()),
        handle: author.handle,
        image: author.image,
    }
}

/// `toFixed(1)` without a last `.0`: a half that is exact goes up, as JavaScript has it.
fn tenths(value: f64) -> String {
    let exact_half = (value * 4.0).fract() == 0.0 && (value * 10.0).fract() == 0.5;
    let value = if exact_half { (value * 10.0).ceil() / 10.0 } else { value };
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}

fn compact(n: i32) -> String {
    if n >= 1_000_000 {
        format!("{}M", tenths(f64::from(n) / 1_000_000.0))
    } else if n >= 1_000 {
        format!("{}K", tenths(f64::from(n) / 1_000.0))
    } else {
        n.to_string()
    }
}

/// "Aug 13, 2026", in UTC, always with the year.
fn date(at: At) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (year, month, day) = at.date();
    let month = usize::try_from(month - 1).ok().and_then(|month| MONTHS.get(month)).unwrap_or(&"");
    format!("{month} {day}, {year}")
}

fn plural(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// What the post carries, for when the pictures themselves can't be drawn.
fn attachments(photos: usize, gif: bool, options: usize) -> Option<String> {
    let mut parts = Vec::new();
    if photos > 0 {
        parts.push(format!("{photos} {}", plural(photos, "photo", "photos")));
    }
    if gif {
        parts.push("GIF".to_owned());
    }
    if options > 0 {
        parts.push(format!("Poll · {options} options"));
    }
    (!parts.is_empty()).then(|| parts.join("  ·  "))
}

const PANE_PAD: f64 = 24.0 * SCALE;
const AVATAR: f64 = 44.0 * SCALE;
const NAME_SIZE: f64 = 23.0 * SCALE;
const BYLINE_SIZE: f64 = 13.0 * SCALE;
const BODY_LINE: f64 = 1.28;
const GAP: f64 = 12.0 * SCALE;
const CHIP_ROW: f64 = 34.0 * SCALE;
const POLL_ROW: f64 = 24.0 * SCALE;
const POLL_GAP: f64 = 6.0 * SCALE;
const QUOTE_BAND: f64 = 52.0 * SCALE;
const MEDIA_SHARE: f64 = 0.44;
/// When the pictures are the whole post.
const MEDIA_ONLY_SHARE: f64 = 0.58;

/// The poll's options two to a row, as on the post.
fn poll_grid(options: &[&str], width: f64) -> String {
    let cell = ((width - POLL_GAP) / 2.0).floor();
    let most = ((cell / 14.0).floor() as usize).max(8);
    let style = format!(
        "width:{cell}px;height:{POLL_ROW}px;justify-content:center;padding-top:0;padding-bottom:0;padding-left:{}px;padding-right:{}px",
        10.0 * SCALE,
        10.0 * SCALE
    );
    let rows: String = options
        .chunks(2)
        .map(|row| {
            let cells: String = row
                .iter()
                .map(|option| {
                    let text = span(
                        &format!("font-size:{}px;font-weight:500;color:{INK}", 12.0 * SCALE),
                        &truncate(&card_text(option), most),
                    );
                    div("display:flex", &inset(&style, &text))
                })
                .collect();
            div(&format!("display:flex;gap:{POLL_GAP}px"), &cells)
        })
        .collect();
    div(&format!("display:flex;flex-direction:column;gap:{POLL_GAP}px"), &rows)
}

/// The quoted post, as the recessed block it is on the site.
fn quote_block(quote: &Quote, width: f64) -> String {
    let name = if quote.name.is_empty() { "Someone" } else { &quote.name };
    let mut who =
        span(&format!("font-size:{}px;font-weight:600;color:{INK}", 12.0 * SCALE), &truncate(&card_text(name), 24));
    if let Some(handle) = quote.handle.as_deref().filter(|handle| !handle.is_empty()) {
        who += &span(&format!("font-size:{}px;color:{DIM}", 11.0 * SCALE), &format!("@{handle}"));
    }
    let mut inner = div(&format!("display:flex;align-items:baseline;gap:{}px", 6.0 * SCALE), &who);
    let said = truncate(&card_text(&quote.content), ((width / 9.0).floor() as usize).max(20));
    if !said.is_empty() {
        inner += &span(&format!("font-size:{}px;color:{MUTED};margin-top:{}px", 12.0 * SCALE, 3.0 * SCALE), &said);
    }
    inset(
        &format!(
            "width:{width}px;height:{QUOTE_BAND}px;justify-content:center;padding-top:0;padding-bottom:0;padding-left:{}px;padding-right:{}px",
            12.0 * SCALE,
            12.0 * SCALE
        ),
        &inner,
    )
}

/// The first letter or digit, so a name that opens with a star or an emoji still gets a letter in the disc.
fn first_letter(name: &str, handle: Option<&str>) -> String {
    format!("{name} {}", handle.unwrap_or(""))
        .chars()
        .find(|c| js::is_letter(*c) || js::is_number(*c))
        .map_or_else(|| "R".to_owned(), |c| c.to_uppercase().collect())
}

async fn landscape_html(env: &Env, card: &Card) -> String {
    let avatar = media::avatar(env, card.image.as_deref()).await;
    let letter = first_letter(&card.name, card.handle.as_deref());
    let text = card_text(&card.content);
    let text = js::trim(&text);
    let question = card.question.as_deref().map(card_text).unwrap_or_default();
    let question = js::trim(&question);
    let options: Vec<&str> =
        card.options.iter().map(String::as_str).filter(|option| !option.is_empty()).take(4).collect();

    let frame = frame_metrics(LANDSCAPE, false);

    // The pictures first: "the post claims four" and "four could be read" are different facts.
    let photos: Vec<String> = card.images.iter().take(collage::MOST_TILES).cloned().collect();
    let gif = card.gif.clone().filter(|gif| !gif.is_empty());
    let gif_only = photos.is_empty() && gif.is_some();
    let sources: Vec<String> = if photos.is_empty() { gif.iter().cloned().collect() } else { photos.clone() };
    let picture_is_post = !sources.is_empty() && text.is_empty() && question.is_empty();
    let beside = pane_box(frame, PANE_PAD, if picture_is_post { MEDIA_ONLY_SHARE } else { MEDIA_SHARE }, false);
    let tiles = if sources.is_empty() { None } else { collage::read(env, &sources, beside.media).await };
    let has_media = tiles.is_some();
    let media_only = has_media && picture_is_post;
    let room = if has_media { beside } else { pane_box(frame, PANE_PAD, 0.0, false) };
    let (width, height) = (room.width, room.height);

    // One thing sits under the body: the poll grid or the quote block.
    let show_grid = !has_media && !options.is_empty();
    let quote = card.quote.as_ref().filter(|_| !show_grid);
    let chips = if has_media {
        attachments(0, false, options.len())
    } else {
        attachments(photos.len(), gif.is_some(), if show_grid { 0 } else { options.len() })
    };
    let chips = chips.filter(|_| !show_grid && quote.is_none());
    let rows = options.len().div_ceil(2) as f64;
    let extra = if show_grid {
        rows * POLL_ROW + (rows - 1.0) * POLL_GAP + 8.0 * SCALE
    } else if quote.is_some() {
        QUOTE_BAND + 8.0 * SCALE
    } else if chips.is_some() {
        CHIP_ROW
    } else {
        0.0
    };

    let most = if has_media {
        if quote.is_some() { 120 } else { 190 }
    } else if show_grid {
        150
    } else {
        260
    };
    let body = truncate(if text.is_empty() { question } else { text }, most);
    let steps: &[f64] = if has_media { &[40.0, 36.0, 32.0, 28.0, 24.0] } else { &[48.0, 42.0, 38.0, 34.0, 30.0] };
    let body_room = height - AVATAR - GAP - extra;
    let body_size = fit_text(&body, width, body_room, steps, BODY_LINE, AVG_ADVANCE);
    let body_lines = (body_room / (body_size * BODY_LINE)).floor().max(1.0);

    // A withheld count is not zero: the card is drawn without the figures.
    let stats: Vec<Stat> = card.counts.map_or_else(Vec::new, |(likes, replies, reposts)| {
        let stat = |n: i32, one, many| Stat::new(compact(n), if n == 1 { one } else { many });
        vec![
            Stat { lead: true, ..stat(likes, "like", "likes") },
            stat(reposts, "repost", "reposts"),
            stat(replies, "reply", "replies"),
        ]
    });

    let name_room =
        width - if media_only { 0.0 } else { AVATAR + 14.0 * SCALE } - if card.verified { 26.0 * SCALE } else { 0.0 };
    let name_chars = (name_room / (NAME_SIZE * 0.56)).floor().clamp(8.0, 32.0) as usize;
    let shared = match &tiles {
        Some(tiles) if !photos.is_empty() => match tiles.len() {
            1 => "Shared a photo".to_owned(),
            n => format!("Shared {n} photos"),
        },
        _ => "Shared a GIF".to_owned(),
    };
    let byline: Vec<String> = [
        card.handle.as_deref().filter(|handle| !handle.is_empty()).map(|handle| format!("@{handle}")),
        card.created_at.map(date),
    ]
    .into_iter()
    .flatten()
    .collect();
    let byline = byline.join("  ·  ");

    let mut name = span(
        &format!("font-size:{NAME_SIZE}px;font-weight:600;letter-spacing:-0.022em;color:{INK}"),
        &truncate(&card_text(&card.name), name_chars),
    );
    if card.verified {
        name += &verified_badge(20.0 * SCALE);
    }
    let mut who = div(&format!("display:flex;align-items:center;gap:{}px", 6.0 * SCALE), &name);
    if !byline.is_empty() {
        who += &span(&format!("font-family:{};font-size:{BYLINE_SIZE}px;color:{MUTED}", *MONO), &byline);
    }
    // Beside a picture-only post the column is narrow: the disc goes above the name.
    let mut column = div(
        &format!(
            "display:flex;flex-direction:{};align-items:{};gap:{}px",
            if media_only { "column" } else { "row" },
            if media_only { "flex-start" } else { "center" },
            14.0 * SCALE
        ),
        &(avatar_disc(avatar.as_deref(), &letter, AVATAR)
            + &div(&format!("display:flex;flex-direction:column;min-width:0;flex:1;gap:{}px", 2.0 * SCALE), &who)),
    );
    if media_only {
        column += &div(
            "display:flex;flex:1;align-items:flex-end",
            &span(&format!("font-size:{}px;font-weight:500;color:{MUTED}", 20.0 * SCALE), &shared),
        );
    }
    column += &div(
        &format!("display:{};flex:1;align-items:center;margin-top:{GAP}px", if media_only { "none" } else { "flex" }),
        &span(
            &format!(
                "display:block;line-clamp:{body_lines};width:{width}px;font-size:{body_size}px;line-height:{BODY_LINE};letter-spacing:{TRACKING};font-weight:{};color:{}",
                if body.is_empty() { 400 } else { 500 },
                if body.is_empty() { MUTED } else { INK },
            ),
            if body.is_empty() { "View this post on RMH Studios" } else { &body },
        ),
    );
    let below = format!("display:flex;margin-top:{}px", 8.0 * SCALE);
    if show_grid {
        column += &div(&below, &poll_grid(&options, width));
    }
    if let Some(quote) = quote {
        column += &div(&below, &quote_block(quote, width));
    }
    if let Some(chips) = chips {
        let style = format!(
            "padding-top:{}px;padding-bottom:{}px;padding-left:{}px;padding-right:{}px",
            7.0 * SCALE,
            7.0 * SCALE,
            12.0 * SCALE,
            12.0 * SCALE
        );
        let text = span(&format!("font-size:{}px;font-weight:500;color:{MUTED}", 13.0 * SCALE), &chips);
        column += &div(&below, &inset(&style, &text));
    }
    let column =
        div(&format!("display:flex;flex-direction:column;flex-shrink:0;width:{width}px;height:{height}px"), &column);

    let eyebrow = match card.community.as_deref().filter(|name| !name.is_empty()) {
        Some(community) => format!("Post · {}", truncate(&card_text(community), 24)),
        None => "Post".to_owned(),
    };
    card_frame(CardFrame {
        size: LANDSCAPE,
        mark: &env.mark,
        eyebrow: &eyebrow,
        children: pane(Pane {
            pad: PANE_PAD,
            media: tiles.as_ref().map(|tiles| collage::draw(tiles, beside.media, gif_only)),
            children: column,
            ..Pane::default()
        }),
        footer_left: stat_chips(&stats, 0.86),
        footer_right: Some(meta("rmhstudios.com", 11.0 * SCALE)),
        ..CardFrame::default()
    })
}

pub async fn draw_landscape(env: &Arc<Env>, card: Card) -> Result<Bytes, Undrawn> {
    // Counts are kept by tens, so a like does not draw the card anew. The revision holds what must show at once.
    let buckets = card.counts.map_or_else(
        || "q:q:q".to_owned(),
        |(likes, replies, reposts)| format!("{}:{}:{}", likes / 10, replies / 10, reposts / 10),
    );
    let key = format!("post:{}:{}:{buckets}", card.id, card.revision);
    let again = env.clone();
    env.kept(key, TEN_MINUTES, async move {
        let html = landscape_html(&again, &card).await;
        again.draw(html, Size::new(LANDSCAPE.0, LANDSCAPE.1)).await
    })
    .await
}

const STORY_PAD: f64 = 44.0 * SCALE;
const STORY_AVATAR: f64 = 56.0 * SCALE;
const STORY_MARK: f64 = 100.0 * SCALE;

/// The name and the text the story card draws.
fn story_text(story: &Story) -> (String, String) {
    let first =
        |texts: [&str; 2], last: &str| texts.into_iter().find(|text| !text.is_empty()).unwrap_or(last).to_owned();
    let name = first([&story.name, story.handle.as_deref().unwrap_or("")], "RMH Studios");
    let body = first([&story.content, ""], "View this post on RMH Studios");
    (truncate(&card_text(&name), 24), truncate(&card_text(&body), 320))
}

/// Everything drawn is in the key.
fn story_key(story: &Story) -> String {
    let (name, body) = story_text(story);
    let handle = story.handle.as_deref().unwrap_or("");
    let image = story.image.as_deref().unwrap_or("");
    format!("story:{}\0{name}\0{handle}\0{image}\0{body}", story.id)
}

async fn story_html(env: &Env, story: &Story) -> String {
    let avatar = media::avatar(env, story.image.as_deref()).await;
    let (name, body) = story_text(story);
    let frame = frame_metrics(STORY, true);
    let inner = frame.width - STORY_PAD * 2.0;
    let room = frame.height - STORY_MARK - 60.0 * SCALE - STORY_PAD * 2.0 - STORY_AVATAR - 30.0 * SCALE;
    let size = fit_text(&body, inner, room, &[88.0, 76.0, 64.0, 54.0, 46.0, 38.0], 1.24, AVG_ADVANCE);

    let mut who = span(&format!("font-size:{}px;font-weight:600;color:{INK}", 24.0 * SCALE), &name);
    if let Some(handle) = story.handle.as_deref().filter(|handle| !handle.is_empty()) {
        who += &span(&format!("font-size:{}px;color:{MUTED}", 18.0 * SCALE), &format!("@{handle}"));
    }
    let author = div(
        &format!("display:flex;align-items:center;gap:{}px", 20.0 * SCALE),
        &(avatar_disc(avatar.as_deref(), &initial(&name), STORY_AVATAR)
            + &div("display:flex;flex-direction:column", &who)),
    );
    let said = div(
        &format!("display:flex;margin-top:{}px", 30.0 * SCALE),
        &span(
            &format!("font-size:{size}px;line-height:1.24;letter-spacing:{TRACKING};font-weight:500;color:{INK}"),
            &body,
        ),
    );
    let mut children = pane(Pane { pad: STORY_PAD, hug: true, children: author + &said, ..Pane::default() });
    children += &div(
        &format!("display:flex;justify-content:center;margin-top:{}px", 60.0 * SCALE),
        &brand_mark(&env.mark, STORY_MARK, STORY_MARK),
    );
    card_frame(CardFrame {
        size: STORY,
        mark: &env.mark,
        eyebrow: "Post",
        centred: true,
        children,
        ..CardFrame::default()
    })
}

pub async fn draw_story(env: &Arc<Env>, story: Story) -> Result<Bytes, Undrawn> {
    let again = env.clone();
    env.kept(story_key(&story), TEN_MINUTES, async move {
        let html = story_html(&again, &story).await;
        again.draw(html, Size::new(STORY.0, STORY.1)).await
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Subject<'static> {
        Subject { audience: Some("PUBLIC"), unlock_price: Some(0), ..Subject::default() }
    }

    #[test]
    fn shows_a_public_free_live_unflagged_post() {
        assert!(shows_content(Some(open())));
        assert!(shows_content(Some(Subject { unlock_price: None, ..open() })));
    }

    #[test]
    fn hides_everything_the_card_must_not_leak() {
        for post in [
            Subject { deleted: true, ..open() },
            Subject { audience: Some("FOLLOWERS"), ..open() },
            Subject { audience: Some("PRIVATE"), ..open() },
            Subject { unlock_price: Some(25), ..open() },
            Subject { sensitive: true, ..open() },
            Subject { private: true, ..open() },
        ] {
            assert!(!shows_content(Some(post)));
        }
        assert!(!shows_content(None));
        assert!(!shows_content(Some(Subject::default())));
    }

    #[test]
    fn a_reason_is_printed_only_where_nothing_else_hides_the_post() {
        let warned = Subject { sensitive: true, warning: Some(" Spoilers: Dune Part Two "), ..open() };
        assert!(!shows_content(Some(warned)));
        assert_eq!(warning_shown(Some(warned)), Some("Spoilers: Dune Part Two"));
        assert_eq!(warning_shown(Some(Subject { sensitive: true, ..open() })), None);
        assert_eq!(warning_shown(Some(Subject { warning: Some(""), ..open() })), None);
        for post in [
            Subject { audience: Some("FOLLOWERS"), ..warned },
            Subject { unlock_price: Some(5), ..warned },
            Subject { deleted: true, ..warned },
            Subject { private: true, ..warned },
        ] {
            assert_eq!(warning_shown(Some(post)), None);
        }
        assert_eq!(warning_shown(None), None);
    }

    #[test]
    fn a_private_community_has_no_name_on_a_card() {
        assert_eq!(community_name(Some(("Secret", true))), None);
        assert_eq!(community_name(None), None);
        assert_eq!(community_name(Some(("Open", false))), Some("Open"));
    }

    fn post(community: (&str, bool)) -> Stored {
        Stored {
            content: "hello".into(),
            audience: "PUBLIC".into(),
            image_urls: vec!["/a.png".into()],
            poll: Some(("why".into(), vec!["a".into()])),
            counts: (1, 2, 3),
            community: Some((community.0.into(), community.1)),
            author: Some(Author { name: Some("Ada".into()), ..Author::default() }),
            original: Some(Original { content: "said".into(), audience: "PUBLIC".into(), ..Original::default() }),
            ..Stored::default()
        }
    }

    #[test]
    fn the_route_hands_on_nothing_of_a_hidden_post() {
        assert_eq!(landscape("p1", Some(post(("Open", false)))).community.as_deref(), Some("Open"));
        let card = landscape("p1", Some(post(("Secret", true))));
        assert_eq!((card.community, card.content.as_str(), card.question), (None, "", None));
        assert!(card.images.is_empty() && card.options.is_empty() && card.quote.is_none() && card.gif.is_none());
        assert_eq!(story("p1", Some(post(("Secret", true)))).content, "");
        assert_eq!(landscape("made-up", None).id, "missing");
    }

    #[test]
    fn a_quoted_post_has_its_own_gate() {
        let mut quoting = post(("Open", false));
        if let Some(original) = &mut quoting.original {
            original.audience = "FOLLOWERS".into();
        }
        assert!(landscape("p1", Some(quoting)).quote.is_none());
    }

    #[test]
    fn counts_and_dates_read_as_in_the_browser() {
        assert_eq!([compact(999), compact(1000), compact(1250), compact(2_000_000)], ["999", "1K", "1.3K", "2M"]);
        assert_eq!(date(At(0)), "Jan 1, 1970");
    }
}
