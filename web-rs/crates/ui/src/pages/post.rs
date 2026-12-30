//! One post (`/u/:userid/post/:postid`, `components/feed/PostDetail.tsx`), drawn as a letter on the desk: the post is
//! the sheet in front, and its replies are smaller sheets tucked under it.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, Said};
use crate::address::{Address, segment};
use crate::calc::count::count_of;
use crate::calc::gif::{gif_source, tenor};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::post::{action, byline, chips, face, path_of};
use crate::ui::{Badges, Post, PostCard, RelativeTime, User};
use crate::viewer::use_user;

/// `MAX_COMMENT_LENGTH` (`lib/rmhark-limits.ts`).
const MAX: &str = "500";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Reply {
    id: String,
    content: String,
    created_at: String,
    user_id: String,
    user: User,
    like_count: Option<u64>,
    repost_count: Option<u64>,
    view_count: Option<u64>,
    liked: bool,
    reposted: bool,
    replies: Vec<Reply>,
    deleted_at: Option<String>,
    hidden: bool,
    reactions: Vec<crate::ui::post::Reaction>,
    supporter: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    title: String,
    description: String,
    image_alt: String,
    image: String,
    published_time: Option<String>,
    handle: Option<String>,
    embeddable: bool,
    indexable: bool,
}

#[derive(Deserialize)]
struct PostHead {
    head: Option<Meta>,
}

fn id_of(address: &Address) -> String {
    segment(address.param("postid"))
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = id_of(address);
    vec![
        ["/api/rmharks/", &id].concat(),
        ["/api/rmharks/", &id, "/comment"].concat(),
        ["/api/feed/post-head/", &id].concat(),
    ]
}

/// What the list of replies is drawn again from, after one is written, hidden, pinned or removed.
pub fn replies_asks(address: &Address) -> Vec<String> {
    let id = segment(address.query("id").unwrap_or_default());
    vec![["/api/rmharks/", &id].concat(), ["/api/rmharks/", &id, "/comment"].concat()]
}

fn now() -> Moment {
    Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    )
}

/// Web addresses in `text`.
fn links(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''))
        .filter_map(|word| word.find("http").map(|at| &word[at..]))
        .filter(|word| word.starts_with("https://") || word.starts_with("http://"))
}

/// The picture a link in a reply shows (`extractMediaEmbeds`, `lib/unfurl/chat-media.ts`).
fn picture(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next().unwrap_or_default().to_ascii_lowercase();
    let image = [".gif", ".png", ".jpg", ".jpeg", ".webp", ".avif"].iter().any(|end| path.ends_with(end));
    if image { Some(url.to_owned()) } else { gif_source(url) }
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let path = ["/u/", &segment(address.param("userid")), "/post/", &id_of(address)].concat();
    let Said::Found(post) = answers.said::<Post>(0)? else {
        // Its head still names the author of a post this reader may not see, as React's loader does.
        let said = answers.found::<PostHead>(2).and_then(|said| said.head);
        let status = if said.is_some() { 200 } else { 404 };
        return Some(Drawn { view: missing().into_any(), head: Some(head(path, said)), status });
    };
    let replies: Vec<Reply> = answers.found(1)?;
    let said: PostHead = answers.found(2)?;
    let now = now();
    if !post.can_draw() {
        return None;
    }
    let ink = ink(&post);
    let head = Head { ground: ink.as_deref().and_then(crate::calc::hue::of), ..head(path, said.head) };
    let badges: Badges = answers.found(3).unwrap_or_default();
    provide_context(std::sync::Arc::new(badges));
    Some(Drawn { view: view(&post, &replies, now, ink, true).into_any(), head: Some(head), status: 200 })
}

/// The writer's own name's colour, which is the sheet's and the ground's. The site's accent where they wear none.
fn ink(post: &Post) -> Option<String> {
    let paint = post.user.as_ref()?.cosmetics.as_ref()?.name_color.as_ref()?;
    ink_of(paint.color.as_deref(), paint.gradient.as_deref()).map(str::to_owned)
}

fn head(path: String, said: Option<Meta>) -> Head {
    let Some(said) = said else {
        return Head {
            title: "Post Not Found | RMH".into(),
            path,
            hidden: true,
            no_canonical: true,
            ..Head::default()
        };
    };
    let id = path.rsplit('/').next().unwrap_or_default();
    let canonical = said.handle.as_deref().map(|handle| ["/u/", &segment(handle), "/post/", id].concat());
    let oembed = said.embeddable.then(|| {
        let url = ["https://rmhstudios.com", &path].concat();
        let to = ["https://rmhstudios.com/api/embed/oembed?url=", &segment(&url), "&format=json"].concat();
        (to, said.title.clone())
    });
    Head {
        title: said.title,
        description: said.description,
        kind: "article",
        image: Some(Image { url: said.image, size: Some((1200, 630)), alt: Some(said.image_alt) }),
        hidden: !said.indexable,
        no_canonical: canonical.is_none(),
        canonical,
        published: said.published_time,
        oembed,
        path,
        ..Head::default()
    }
}

fn missing() -> impl IntoView {
    let t = use_t("feed");
    view! {
        <div data-slot="site-main-column" class="post-gone">
            <h1 class="post-gone__title">{t.s("post-not-found", "Post not found")}</h1>
            <p class="post-gone__detail">{t.s("post-not-found-detail", "This post doesn't exist or was deleted.")}</p>
            <a href=localized("/") data-slot="button" data-variant="default" class=crate::ui::Variant::Default.class(crate::ui::Size::Sm)>
                {t.s("go-home", "Go Home")}
            </a>
        </div>
    }
}

/// A post with its reply box and replies, to stand in another page (/qotd): the post and its replies at `at` and after,
/// then the badges. None where React's page is wanted, as on the post's own.
pub(super) fn letter(answers: &Answers, at: usize) -> Option<AnyView> {
    let user = use_user();
    if user.as_ref().is_some_and(|user| user.is_admin) {
        return None;
    }
    let post: Post = answers.found(at)?;
    let replies: Vec<Reply> = answers.found(at + 1)?;
    let now = now();
    if !post.can_draw() {
        return None;
    }
    let badges: Badges = answers.found(at + 2).unwrap_or_default();
    provide_context(std::sync::Arc::new(badges));
    let ink = ink(&post);
    Some(view(&post, &replies, now, ink, false).into_any())
}

/// `alone` on the post's own page, which has its heading and its way back.
fn view(post: &Post, replies: &[Reply], now: Moment, ink: Option<String>, alone: bool) -> impl IntoView {
    let t = use_t("feed");
    let author = post.user.as_ref();
    let name = author.and_then(|u| u.name.as_deref()).filter(|n| !n.is_empty());
    let title = match name {
        Some(name) => t.with("post-by", "Post by {{name}}", &[("name", &name)]).into_owned(),
        None => t.with("post-by", "Post by {{name}}", &[("name", &t.s("unknown-user", "Unknown"))]).into_owned(),
    };
    let deleted = post.deleted_at.is_some();
    let note = deleted.then(|| {
        let words = if post.deleted_by_admin {
            t.s("removed-by-site-moderation", "This post was removed by site moderation.")
        } else {
            t.s("deleted-by-user", "This RMHark was deleted by the user.")
        };
        view! { <p class="post-slip">{words}</p> }
    });
    let restore = (deleted && post.deleted_by_admin && use_user().is_some_and(|user| user.is_admin)).then(|| {
        view! {
            <div class="px-3 pt-3">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="danger"
                    class=crate::ui::Variant::Danger.class(crate::ui::Size::Sm)
                    data-restore
                >
                    {icon(Icon::ShieldAlert, "")}
                    {use_t("c-moderation").s("moderate-button-restore", "Moderate: restore")}
                </button>
            </div>
        }
    });
    let author_id = author.map(|u| u.id.clone());
    let words = post.content.as_deref().unwrap_or_default();
    // A picture takes the room of the largest sizes.
    let size = match size_of(words) {
        "xl" | "l" if post.gif_url.is_some() || !post.image_urls.is_empty() => "m",
        size => size,
    };
    let ink = ink.map(|colour| ["--post-ink:", &colour].concat());
    view! {
        <div
            data-slot=alone.then_some("site-main-column")
            class="post-desk"
            data-post-page=post.id.clone()
            data-author=author_id
            data-size=size
            style=ink
        >
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            {alone.then(|| view! {
                <h1 class="sr-only">{title}</h1>
                <div class="post-desk__back">
                    <button type="button" class="page-heading__back" data-back>
                        {icon(Icon::ArrowLeft, "")}
                        <span>{t.s("back", "Back")}</span>
                    </button>
                </div>
            })}
            <div class="post-letter">
                {orbit()}
                <PostCard post=post now=now focal=true />
            </div>
            {note}
            {restore}
            <div class="post-below">
                <div class="post-below__talk">
                    {(!deleted).then(|| composer(post))}
                    {(!deleted).then(|| thread(post, replies))}
                </div>
                <div class="post-below__who" data-who></div>
            </div>
            {(!deleted).then(|| view! { <div data-related></div> })}
        </div>
    }
}

/// How large the post is set: the shorter it is, the larger.
fn size_of(words: &str) -> &'static str {
    let (length, lines) = (words.chars().count(), words.lines().count());
    match length {
        0..=60 if lines <= 3 => "xl",
        0..=140 if lines <= 4 => "l",
        0..=280 if lines <= 8 => "m",
        _ => "s",
    }
}

/// A plain colour from a name's paint, safe to put in a style: the colour, or a gradient's first stop.
fn ink_of<'a>(colour: Option<&'a str>, gradient: Option<&'a str>) -> Option<&'a str> {
    let hex = |text: &'a str| {
        let text = &text[text.find('#')?..];
        let end = text[1..].find(|c: char| !c.is_ascii_hexdigit()).map_or(text.len(), |at| at + 1);
        matches!(end, 4 | 7).then(|| &text[..end])
    };
    colour.and_then(hex).or_else(|| gradient.and_then(hex))
}

/// The globe's orbit and dots with the dial's ember point, drawn in the sheet's corner.
fn orbit() -> AnyView {
    view! {
        <svg class="post-orbit" viewBox="0 0 200 200" fill="none" stroke="currentColor" aria-hidden="true">
            <circle cx="100" cy="100" r="62" stroke-width="10" stroke-linecap="round" stroke-dasharray="0 17"></circle>
            <circle cx="100" cy="100" r="40" stroke-width="7" stroke-linecap="round" stroke-dasharray="0 14"></circle>
            <ellipse cx="100" cy="100" rx="96" ry="34" stroke-width="2.5" transform="rotate(-24 100 100)"></ellipse>
            <circle cx="187.7" cy="61" r="7" fill="currentColor" stroke="none"></circle>
        </svg>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_post_is_set_large() {
        assert_eq!(size_of("Hello."), "xl");
        assert_eq!(size_of(&"a ".repeat(60)), "l");
        assert_eq!(size_of(&"a\n".repeat(6)), "m");
        assert_eq!(size_of(&"a ".repeat(200)), "s");
    }

    #[test]
    fn only_a_colour_reaches_the_style() {
        assert_eq!(ink_of(Some("#f80"), None), Some("#f80"));
        assert_eq!(ink_of(None, Some("linear-gradient(90deg,#aa0011,#000)")), Some("#aa0011"));
        assert_eq!(ink_of(Some("red;position:fixed"), None), None);
    }
}

fn composer(post: &Post) -> AnyView {
    let t = use_t("feed");
    let Some(me) = use_user() else {
        return view! {
            <div class="post-write">
                <a href=localized("/login") class="post-write__signin" data-signin>
                    {t.s("sign-in-to-reply", "Sign in to reply")}
                </a>
            </div>
        }
        .into_any();
    };
    let limited = match post.reply_control.as_deref() {
        None | Some("EVERYONE") => None,
        Some("FOLLOWING") => Some(t.s("reply-limited-following", "Accounts the author follows can reply")),
        Some(_) => Some(t.s("reply-limited-mentioned", "Only accounts the author mentioned can reply")),
    };
    let viewer = User { id: me.id, name: me.name, image: me.image, handle: me.handle, ..User::default() };
    view! {
        <section class="post-write" aria-label=t.s("reply", "Reply")>
            {limited.map(|words| view! { <p class="t-meta mb-3">{words}</p> })}
            <div class="post-write__row">
                <span aria-hidden="true" inert>{face(&viewer)}</span>
                <div class="min-w-0 flex-1">
                    <textarea
                        id="post-comment-input"
                        class="post-field field-bare t-post"
                        rows="2"
                        maxlength=MAX
                        aria-label=t.s("field-reply", "Your reply")
                        placeholder=t.s("reply-placeholder", "Post your reply...")
                    ></textarea>
                    <div class="post-write__tools">
                        <span class="post-write__count" data-count>{MAX}</span>
                        <div class="flex items-center gap-2">
                            {generate(t.s("ai-generate-title", "Generate a reply with AI"))}
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="primary"
                                class=crate::ui::Variant::Primary.class(crate::ui::Size::Default)
                                data-send
                                disabled
                                data-busy-label=t.s("posting", "Posting…")
                            >
                                {t.s("reply", "Reply")}
                            </button>
                        </div>
                    </div>
                </div>
            </div>
        </section>
    }
    .into_any()
}

fn generate(title: &'static str) -> AnyView {
    view! {
        <button type="button" class="post-tool" data-generate aria-label=title title=title>
            {icon(Icon::Sparkles, "h-4 w-4")}
        </button>
    }
    .into_any()
}

/// The reply field under a reply, filled in by the script when it is asked for.
fn nested_form() -> Option<AnyView> {
    let t = use_t("feed");
    let me = use_user()?;
    let viewer = User { id: me.id, name: me.name, image: me.image, ..User::default() };
    let tools = use_t("feed");
    Some(
        view! {
            <template data-nested>
                <div class="post-nested">
                    <span aria-hidden="true" inert>{face(&viewer)}</span>
                    <div class="min-w-0 flex-1">
                        <textarea
                            class="post-field field-bare t-body"
                            rows="2"
                            maxlength=MAX
                            aria-label=t.s("field-reply", "Your reply")
                            placeholder=t.s("reply-placeholder", "Post your reply...")
                        ></textarea>
                        <div class="post-write__tools">
                            <span class="post-write__count" data-count>{MAX}</span>
                            <div class="flex flex-wrap items-center justify-end gap-2">
                                <button type="button" class="post-tool post-tool--words" data-cancel>
                                    {tools.s("cancel", "Cancel")}
                                </button>
                                {generate("Generate a reply with AI")}
                                <button
                                    type="button"
                                    class="post-tool"
                                    data-gif
                                    aria-label=t.s("add-gif-aria", "Add a GIF")
                                    title=t.s("add-gif-aria", "Add a GIF")
                                >
                                    {icon(Icon::Image, "h-4 w-4")}
                                </button>
                                <button
                                    type="button"
                                    class="post-tool"
                                    data-emoji-open
                                    aria-label=use_t("feed").s("emoji-picker-open", "Add emoji")
                                    title=use_t("feed").s("emoji-picker-open", "Add emoji")
                                >
                                    {icon(Icon::Smile, "h-4 w-4")}
                                </button>
                                <button
                                    type="button"
                                    data-slot="button"
                                    data-variant="default"
                                    class=crate::ui::Variant::Default.class(crate::ui::Size::Sm)
                                    data-send
                                    disabled
                                    data-busy-label=t.s("posting", "Posting…")
                                >
                                    {t.s("reply", "Reply")}
                                </button>
                            </div>
                        </div>
                    </div>
                </div>
            </template>
        }
        .into_any(),
    )
}

fn thread(post: &Post, replies: &[Reply]) -> AnyView {
    let t = use_t("feed");
    let count = post.comment_count.unwrap_or(replies.len() as u64);
    let said = (count > 0).then(|| {
        let words = t.count("replies-count", "{{n}} reply", "{{n}} replies", count as usize);
        view! { <span class="post-thread__count">{words.replace("{{n}}", &count.to_string())}</span> }
    });
    view! {
        <section class="post-thread" aria-labelledby="post-replies-h" data-thread>
            <div class="post-thread__head">
                <h2 id="post-replies-h" class="post-thread__title">{t.s("replies-heading", "Replies")}</h2>
                {said}
            </div>
            {list(post, replies)}
            {nested_form()}
        </section>
    }
    .into_any()
}

fn list(post: &Post, replies: &[Reply]) -> AnyView {
    let t = use_t("feed");
    let author = post.user.as_ref().map(|u| u.id.as_str());
    let pinned = post.pinned_reply_id.as_deref();
    let is_pinned = |r: &Reply| pinned == Some(r.id.as_str()) && r.deleted_at.is_none() && !r.hidden;
    // The pinned reply first, the hidden ones apart (`orderReplies`).
    let mut shown: Vec<&Reply> = replies.iter().filter(|r| !r.hidden).collect();
    shown.sort_by_key(|r| !is_pinned(r));
    let hidden: Vec<&Reply> = replies.iter().filter(|r| r.hidden).collect();
    if replies.is_empty() {
        return view! {
            <div class="post-replies" data-replies>
                <div class="post-none">
                    {icon(Icon::MessageCircle, "h-5 w-5")}
                    <p class="t-body font-semibold">
                        <bdi>{t.s("no-replies-title", "No replies yet")}</bdi>
                    </p>
                </div>
            </div>
        }
        .into_any();
    }
    let summary = (replies.len() >= 4).then(|| {
        view! {
            <div class="post-summary" aria-live="polite">
                <button
                    type="button"
                    class="post-tool post-tool--words"
                    data-summarize
                    data-busy-label=t.s("summarizing", "Summarizing…")
                    data-short=t.s("not-enough-to-summarize", "Not enough to summarize yet.")
                    data-off=t.s("summaries-unavailable", "Summaries are unavailable right now.")
                    data-failed=t.s("summarize-error", "Could not summarize this thread.")
                >
                    {icon(Icon::Sparkles, "h-4 w-4")}
                    {t.s("summarize-thread", "Summarize this thread")}
                </button>
            </div>
        }
    });
    let one = |reply: &&Reply| sheet(reply, author, is_pinned(reply));
    let group = (!hidden.is_empty()).then(|| {
        let words = use_t("f-feed-plus").with("hidden-replies", "Hidden replies ({{n}})", &[("n", &hidden.len())]);
        view! {
            <button
                type="button"
                class="post-tool post-tool--words post-hidden"
                data-hidden-toggle
                aria-expanded="false"
                aria-controls="post-hidden-replies"
            >
                {words.into_owned()}
                {icon(Icon::ChevronDown, "h-4 w-4")}
            </button>
            <div id="post-hidden-replies" hidden>
                {hidden.iter().map(one).collect_view()}
            </div>
        }
    });
    view! {
        <div class="post-replies" data-replies>
            {summary}
            {shown.iter().map(one).collect_view()}
            {group}
        </div>
    }
    .into_any()
}

/// A reply with everything under it, flattened to one level (`flattenReplies`).
fn sheet(root: &Reply, author: Option<&str>, pinned: bool) -> AnyView {
    fn walk<'a>(node: &'a Reply, to: Option<&'a str>, hidden: bool, out: &mut [Vec<(&'a Reply, Option<&'a str>)>; 2]) {
        for reply in &node.replies {
            let under = hidden || reply.hidden;
            out[usize::from(under)].push((reply, to));
            let name = reply.user.handle.as_deref().or(reply.user.name.as_deref());
            walk(reply, name, under, out);
        }
    }
    let mut under = [Vec::new(), Vec::new()];
    walk(root, None, false, &mut under);
    let [shown, hidden] = under;
    let child = |(reply, to): &(&Reply, Option<&str>)| one(reply, *to, author, false, 1);
    let children = (!shown.is_empty() || !hidden.is_empty()).then(|| {
        let group = (!hidden.is_empty()).then(|| {
            let words = use_t("f-feed-plus").with("hidden-replies", "Hidden replies ({{n}})", &[("n", &hidden.len())]);
            let id = ["post-hidden-", &root.id].concat();
            view! {
                <button
                    type="button"
                    class="post-tool post-tool--words post-hidden"
                    data-hidden-toggle
                    aria-expanded="false"
                    aria-controls=id.clone()
                >
                    {words.into_owned()}
                    {icon(Icon::ChevronDown, "h-4 w-4")}
                </button>
                <div id=id hidden>
                    {hidden.iter().map(child).collect_view()}
                </div>
            }
        });
        view! {
            <div class="post-under">
                {shown.iter().map(child).collect_view()}
                {group}
            </div>
        }
    });
    view! {
        <div class="post-clipped">
            {one(root, None, author, pinned, 0)}
            {children}
        </div>
    }
    .into_any()
}

fn one(reply: &Reply, to: Option<&str>, author: Option<&str>, pinned: bool, depth: u8) -> AnyView {
    let t = use_t("feed");
    let me = use_user().map(|user| user.id);
    let user = &reply.user;
    let name = user.name.as_deref().filter(|n| !n.is_empty()).unwrap_or_else(|| t.s("unknown-user", "Unknown"));
    let called = user.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(name).to_owned();
    let at = Moment::read(&reply.created_at);
    // A link and its picture; none for a GIF's page, whose picture is asked for (`browser/post_page.rs`).
    let mut embeds: Vec<(&str, Option<String>)> = Vec::new();
    for url in links(&reply.content) {
        let found = picture(url);
        if (found.is_some() || tenor(url)) && !embeds.iter().any(|(seen, _)| *seen == url) {
            embeds.push((url, found));
        }
    }
    let words = if embeds.is_empty() {
        reply.content.clone()
    } else {
        let stripped = embeds.iter().fold(reply.content.clone(), |text, (url, _)| text.replace(url, ""));
        stripped.trim().to_owned()
    };
    let gone = reply.deleted_at.is_some();
    let mine = me.as_deref() == Some(reply.user_id.as_str());
    let admin = use_user().is_some_and(|user| user.is_admin);
    let owns = me.is_some() && me.as_deref() == author;
    let label = t.s("more-options", "More options");
    let actions = (!gone).then(|| {
        let views = reply.view_count.unwrap_or(0);
        let seen = count_of(views).filter(|_| views > 0).map(|n| {
            let words = t.count("post-views", "{{n}} view", "{{n}} views", views as usize).replace("{{n}}", &n);
            view! { <bdi class="feed-actions__views">{words}</bdi> }
        });
        view! {
            <div class="feed-actions post-reply__actions">
                {action("c-like", Icon::Heart, t.s("like", "Like"), reply.like_count, Some(reply.liked), reply.liked)}
                {me
                    .is_some()
                    .then(|| {
                        view! {
                            {action(
                                "c-repost",
                                Icon::Repeat2,
                                t.s("action-repost", "Repost"),
                                reply.repost_count,
                                Some(reply.reposted),
                                reply.reposted,
                            )}
                            {action("c-reply", Icon::MessageCircle, t.s("reply", "Reply"), None, None, false)}
                        }
                    })}
                <button
                    type="button"
                    class="feed-action feed-action--icon"
                    data-act="c-more"
                    aria-label=label
                    title=label
                    aria-haspopup="menu"
                    aria-expanded="false"
                >
                    {icon(Icon::Ellipsis, "feed-action__icon")}
                </button>
                {seen}
            </div>
        }
    });
    let can_pin = owns && depth == 0 && !reply.hidden && !gone;
    view! {
        <article
            class="post-reply"
            tabindex="-1"
            data-reply=reply.id.clone()
            data-to=called.clone()
            data-mine=mine.then_some("")
            data-moderate=(!gone && !mine && admin).then(|| reply.content.clone())
            data-can-hide=owns.then_some("")
            data-can-pin=can_pin.then_some("")
            data-hidden=reply.hidden.then_some("")
            data-pinned=pinned.then_some("")
        >
            {pinned
                .then(|| {
                    view! {
                        <p class="post-reply__pin">
                            {icon(Icon::Pin, "h-3 w-3")}
                            {use_t("conversation-controls").s("pinned-label", "Pinned by the author")}
                        </p>
                    }
                })}
            <div class="post-reply__head">
                {face(user)}
                <div class="min-w-0 flex-1">
                    <a href=localized(&path_of(user)) class="post-reply__name">
                        {byline(&User { handle: None, ..user.clone() }, false)}
                    </a>
                    <span class="t-meta post-reply__meta">
                        {user.handle.as_ref().map(|handle| view! { <bdi>"@" {handle.clone()}</bdi> " · " })}
                        {at.map(|at| view! { <RelativeTime at=at /> })}
                        {reply
                            .supporter
                            .then(|| {
                                view! {
                                    <span class="t-meta" data-slot="supporter-mark">
                                        {use_t("supporter-marks").s("supporter", "Supporter")}
                                    </span>
                                }
                            })}
                    </span>
                </div>
            </div>
            {to
                .map(|to| {
                    let words = t.with("replying-to", "Replying to {{handle}}", &[("handle", &to)]).into_owned();
                    view! { <p class="t-meta post-reply__to">{words}</p> }
                })}
            <div class="post-reply__text">{crate::ui::post::content(&words, "t-body break-words whitespace-pre-wrap")}</div>
            {embeds.iter().map(|(url, src)| media(url, src.as_deref())).collect_view()}
            <p class="post-reply__translated" data-translated hidden></p>
            {actions}
            {(!gone).then(|| chips(&reply.reactions))}
        </article>
    }
    .into_any()
}

/// `ChatMediaEmbed`: a picture a reply links to, itself a link to it.
fn media(url: &str, src: Option<&str>) -> AnyView {
    let failed = use_t("shared").s("failed-to-load-media", "Failed to load media");
    match src {
        Some(src) => view! {
            <a href=url.to_owned() target="_blank" rel="noopener noreferrer" class="post-reply__link" data-failed=failed>
                <img class="post-reply__media" src=src.to_owned() alt="" loading="lazy" decoding="async" />
            </a>
        }
        .into_any(),
        None => view! { <div class="post-reply__gif" data-tenor=url.to_owned() data-failed=failed></div> }.into_any(),
    }
}

/// The posts like this one, asked for after the page.
pub fn unlocked_asks(address: &Address) -> Vec<String> {
    vec![["/api/rmharks/", &segment(address.query("id").unwrap_or_default())].concat()]
}

/// What a paid-for post holds, to stand where its lock stood.
pub fn unlocked(address: &Address, answers: &Answers) -> Option<Drawn> {
    let post: Post = answers.found(0)?;
    let now = now();
    if !post.can_draw() {
        return None;
    }
    let focal = address.query("focal").is_some();
    super::drawn(crate::ui::post::unlocked(&post, now, focal)?)
}

pub fn related_asks(address: &Address) -> Vec<String> {
    vec![["/api/rmharks/", &segment(address.query("id").unwrap_or_default()), "/similar"].concat()]
}

#[derive(Deserialize)]
struct Similar {
    #[serde(default)]
    items: Vec<Post>,
}

pub fn related(_: &Address, answers: &Answers) -> Option<Drawn> {
    let similar: Similar = answers.found(0)?;
    let t = use_t("feed");
    let now = now();
    let badges: Badges = answers.found(1).unwrap_or_default();
    provide_context(std::sync::Arc::new(badges));
    let cards: Vec<_> = similar
        .items
        .iter()
        .filter(|post| post.can_draw())
        .map(|post| view! { <PostCard post=post now=now /> })
        .collect();
    let view = (!cards.is_empty()).then(|| {
        view! {
            <section class="post-related" aria-labelledby="post-related-h">
                <h2 id="post-related-h" class="post-thread__title">{t.s("related-posts", "Related posts")}</h2>
                {cards}
            </section>
        }
    });
    super::drawn(view)
}

fn remove(replies: &mut Vec<Reply>, id: &str) {
    replies.retain(|reply| reply.id != id);
    for reply in replies {
        remove(&mut reply.replies, id);
    }
}

/// The list of replies and the count, drawn again after something in it changes.
pub fn replies(address: &Address, answers: &Answers) -> Option<Drawn> {
    let post: Post = answers.found(0)?;
    let mut replies: Vec<Reply> = answers.found(1)?;
    // One just deleted leaves the list with what was under it, as React's does (`removeCommentDeep`).
    if let Some(gone) = address.query("gone") {
        remove(&mut replies, gone);
    }
    provide_context(std::sync::Arc::new(Badges::default()));
    super::drawn(thread(&post, &replies))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    bio: Option<String>,
    follower_count: u64,
    following_count: u64,
    #[serde(default)]
    is_following: bool,
    #[serde(default)]
    is_own_profile: bool,
}

/// The author, for the margin (`AuthorRail`).
pub fn author_asks(address: &Address) -> Vec<String> {
    vec![["/api/profile/", &segment(address.query("id").unwrap_or_default())].concat()]
}

pub fn author(_: &Address, answers: &Answers) -> Option<Drawn> {
    let who: Profile = answers.found(0)?;
    let t = use_t("feed");
    let user = User { id: who.id, name: who.name, handle: who.handle, image: who.image, ..User::default() };
    let name = user.name.clone().unwrap_or_else(|| t.s("unknown-user", "Unknown").to_owned());
    let followers = who.follower_count;
    let counts = t
        .count(
            "author-rail-follower-counts",
            "{{followers}} follower · {{following}} following",
            "{{followers}} followers · {{following}} following",
            followers as usize,
        )
        .replace("{{followers}}", &followers.to_string())
        .replace("{{following}}", &who.following_count.to_string());
    let follow = (!who.is_own_profile).then(|| {
        let (on, off) = (t.s("following", "Following"), t.s("follow", "Follow"));
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                class=crate::ui::Variant::Default.class(crate::ui::Size::Sm)
                data-follow=user.id.clone()
                aria-pressed=if who.is_following { "true" } else { "false" }
                data-other=if who.is_following { off } else { on }
            >
                {if who.is_following { on } else { off }}
            </button>
        }
    });
    let view = view! {
        <section class="post-author" aria-label=name.clone()>
            <div class="post-author__row">
                <a href=localized(&path_of(&user)) class="post-author__who">
                    <span class="post-author__face" aria-hidden="true"></span>
                    <span class="min-w-0">
                        <span class="block truncate font-semibold">{name.clone()}</span>
                        {user.handle.as_ref().map(|h| view! { <span class="t-meta block truncate"><bdi>"@" {h.clone()}</bdi></span> })}
                    </span>
                </a>
                {follow}
            </div>
            {who.bio.filter(|b| !b.is_empty()).map(|bio| view! { <p class="post-author__bio"><bdi>{bio}</bdi></p> })}
            <p class="t-meta">
                <bdi data-followers=followers.to_string()>{counts}</bdi>
            </p>
        </section>
    };
    super::drawn(view)
}
