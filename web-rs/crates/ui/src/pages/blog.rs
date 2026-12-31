//! /blog/$slug (`app/routes/_site/blog/$slug.tsx`, `ArticleContent.tsx`, `ArticleBody.tsx`): one Log, opened as an entry
//! in the studio's log book. The title stands huge on a slab of the page's colour, the words run down one column, and
//! the contents and the AI's summary keep to the margin. `browser/blog.rs` works its tools. A member, a passage link and
//! a Log with glossary links, marked passages, public notes or an ad unit are React's.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, href, segment};
use crate::avatar::UserAvatar;
use crate::calc::html::esc;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::feed::{Images, first_picture};
use crate::ui::markdown;
use crate::ui::{Badges, Post, PostCard, RelativeTime, Size, Variant};

const SITE: &str = "https://rmhstudios.com";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    title: String,
    date: String,
    description: String,
    body: String,
    notes: Vec<Note>,
    outline: Vec<Heading>,
    minutes: u32,
    tags: Vec<String>,
    announcement: bool,
    business_name: Option<String>,
    cover: Option<String>,
    image: Share,
    json_ld: Value,
    react: bool,
}

#[derive(Deserialize)]
struct Note {
    index: u32,
    text: String,
}

#[derive(Deserialize)]
struct Heading {
    id: String,
    text: String,
    level: u8,
}

#[derive(Deserialize)]
struct Share {
    url: String,
    card: bool,
}

#[derive(Deserialize)]
struct Comments {
    comments: Vec<Comment>,
    total: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    content: String,
    created_at: String,
    user: Author,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    username: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
struct Related {
    items: Vec<Post>,
}

#[derive(Deserialize, Default)]
struct Art {
    badges: Badges,
    images: Images,
}

pub fn asks(address: &Address) -> Vec<String> {
    let slug = segment(address.param("slug"));
    ["/page", "/comments", "/related"].map(|rest| ["/api/blog/", &slug, rest].concat()).into()
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A linked passage is marked by React.
    if address.query("p").is_some() {
        return None;
    }
    // A 404 is React's to draw.
    let log: Log = answers.found(0)?;
    if log.react {
        return None;
    }
    let slug = address.param("slug").to_owned();
    let art: Art = answers.found(3).unwrap_or_default();
    // Only an announcement has a discussion, and only the latest has related posts: the others answer 404.
    let talk: Option<Comments> = if log.announcement { Some(answers.found(1)?) } else { None };
    let related: Vec<Post> =
        answers.found::<Related>(2).filter(|_| log.announcement).map(|r| r.items).unwrap_or_default();

    let head = Head {
        title: format!("{} | RMH Studios Devlog", log.title),
        description: log.description.clone(),
        path: format!("/blog/{slug}"),
        kind: "article",
        image: Some(Image {
            url: log.image.url.clone(),
            size: log.image.card.then_some((1200, 630)),
            alt: Some(if log.image.card {
                format!("{} — a devlog post on RMH Studios.", log.title)
            } else {
                log.title.clone()
            }),
        }),
        feed: Some(("RMH Studios — Blog".to_owned(), "/blog/rss.xml".to_owned())),
        json_ld: vec![log.json_ld.clone()],
        ..Head::default()
    };
    let now = Moment::from_ms(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64));
    provide_context(Arc::new(art.badges));
    let related: Vec<Post> = related.into_iter().filter(|post| post.can_draw(None, now)).collect();
    let cover = log.cover.as_deref().map(|src| first_picture(&art.images, src, 1280, 85));
    provide_context(Arc::new(art.images));
    Some(drawn(view(log, slug, cover, talk, related, now))?.with_head(head))
}

/// The article's words: the markdown, its headings named for the contents and its footnote links made into markers.
fn article_html(log: &Log) -> (String, bool) {
    let mut html = markdown::render(&log.body);
    let named = name_headings(&mut html, &log.outline);
    for note in &log.notes {
        footnote_marks(&mut html, note);
    }
    (html, named)
}

/// Gives each section heading its id, in order. False, and nothing done, where the headings and the outline disagree.
fn name_headings(html: &mut String, outline: &[Heading]) -> bool {
    const HEADS: [&str; 2] =
        [r#"<h2 dir="auto" class="spine-station t-label""#, r#"<h3 dir="auto" class="t-heading mt-8 mb-2 first:mt-0""#];
    let mut at: Vec<usize> = HEADS.iter().flat_map(|head| html.match_indices(head).map(|(at, _)| at + 3)).collect();
    at.sort_unstable();
    if at.len() != outline.len() {
        return false;
    }
    for (place, heading) in at.into_iter().zip(outline).rev() {
        html.insert_str(place, &[" id=\"", &esc(&heading.id), "\""].concat());
    }
    true
}

fn footnote_marks(html: &mut String, note: &Note) {
    let n = note.index.to_string();
    let t = use_t("f-reading");
    let label = esc(&t.with("footnote-n", "Footnote {{n}}", &[("n", &n)]));
    let said = note_html(&note.text);
    for occurrence in 1.. {
        let o = occurrence.to_string();
        let link = [
            "<a href=\"#rf-fn-",
            &n,
            "-",
            &o,
            r#"" class="font-medium text-site-text underline underline-offset-4">"#,
            &n,
            "</a>",
        ]
        .concat();
        let Some(at) = html.find(&link) else { break };
        let side = if occurrence == 1 {
            [
                r#"<span class="rf-sn" role="note" id="rf-fn-"#,
                &n,
                r#""><span class="rf-sn__n" aria-hidden="true">"#,
                &n,
                "</span>",
                &said,
                "</span>",
            ]
            .concat()
        } else {
            String::new()
        };
        let marker = [
            r#"<span class="rf-fn" data-rf-skip=""><a id="rf-ref-"#,
            &n,
            "-",
            &o,
            r##"" href="#rf-fnl-"##,
            &n,
            r#"" class="rf-fn__ref" aria-label=""#,
            &label,
            r#"" data-note=""#,
            &n,
            r#"">"#,
            &n,
            "</a>",
            &side,
            "</span>",
        ]
        .concat();
        html.replace_range(at..at + link.len(), &marker);
    }
}

/// A note's words, without the paragraph round them.
fn note_html(text: &str) -> String {
    let html = markdown::render(text);
    html.strip_prefix("<p")
        .and_then(|rest| rest.split_once('>'))
        .and_then(|(_, rest)| rest.strip_suffix("</p>"))
        .map_or(html.clone(), str::to_owned)
}

fn view(
    log: Log,
    slug: String,
    cover: Option<(String, Option<String>)>,
    talk: Option<Comments>,
    related: Vec<Post>,
    now: Moment,
) -> impl IntoView {
    let t = use_t("pages");
    let (html, named) = article_html(&log);
    let size = match log.title.chars().count() {
        0..=32 => "bl-title bl-title--xl",
        33..=64 => "bl-title bl-title--l",
        _ => "bl-title bl-title--m",
    };
    let minutes = (log.minutes > 0)
        .then(|| t.with("blog-reading-time", "{{minutes}} min read", &[("minutes", &log.minutes.to_string())]));
    let link = [SITE, "/blog/", &slug].concat();
    let copy = use_t("c-blog").s("copy-link", "Copy Link");
    let doc = ["blog:", &slug].concat();
    let contents = (named && log.outline.len() >= 3).then(|| contents(&log.outline));
    let notes = (!log.notes.is_empty()).then(|| footnotes(&log.notes));
    let title = log.title.clone();
    view! {
        <div data-slot="site-main-column" class="bl-page w-full min-w-0 pb-dock" data-blog=slug.clone()>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <article class="orbit-article bl pb-12">
                <header class="bl-open">
                    <a class="bl-back" href="/library">
                        {icon(Icon::ArrowLeft, "size-4 rtl:-scale-x-100")}
                        {t.s("back-to-logs", "Back to Logs")}
                    </a>
                    <h1 class=size dir="auto">
                        {title.clone()}
                    </h1>
                    <p class="bl-stand" dir="auto">{log.description}</p>
                    <div class="bl-meta" style=format!("view-transition-name:liquid-blog-{slug}")>
                        {log
                            .business_name
                            .map(|name| {
                                view! {
                                    <span>{name} " · " {t.s("blog-announcement-label", "Announcement")}</span>
                                }
                            })}
                        <span class="bl-date">{log.date}</span>
                        {minutes.map(|words| view! { <span>{words.into_owned()}</span> })}
                        {log.tags.into_iter().map(|tag| view! { <span class="bl-tag">"#" {tag}</span> }).collect_view()}
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="ghost"
                            data-size="icon-sm"
                            class=format!("{} bl-copy ms-auto", Variant::Ghost.class(Size::IconSm))
                            data-copy=link
                            aria-label=copy
                            title=copy
                        >
                            {icon(Icon::Share2, "")}
                            <span class="sr-only" role="status" aria-live="polite"></span>
                        </button>
                    </div>
                </header>
                {cover
                    .map(|(src, srcset)| {
                        view! {
                            <div class="orbit-figure bl-cover">
                                <img
                                    src=src
                                    sizes=srcset.is_some().then_some("100vw")
                                    srcset=srcset
                                    alt=title
                                    fetchpriority="high"
                                    loading="eager"
                                    decoding="sync"
                                />
                            </div>
                        }
                    })}
                <div class="bl-cols">
                    <aside class="bl-side">{takeaways()} {contents}</aside>
                    <div class="bl-read">
                        {toolbar()}
                        <div class="rf-article spine break-words" data-rf-doc=doc data-sidenotes="off">
                            <div class="contents" inner_html=html></div>
                            {notes}
                        </div>
                        {highlights()}
                        <p class="t-meta bl-end">{t.s("end-of-log", "End of Log")}</p>
                        {talk.map(|talk| discussion(talk, &slug))}
                        {related_posts(related, &slug, now)}
                    </div>
                </div>
            </article>
            {notes_popovers(&log.notes)}
            {selection_tools()}
        </div>
    }
}

fn contents(outline: &[Heading]) -> impl IntoView + use<> {
    let title = use_t("f-reading").s("outline-title", "Contents");
    let count = outline.len();
    let items = outline
        .iter()
        .map(|item| {
            view! {
                <li>
                    <a href=["#", &item.id].concat() class:bl-sub={item.level == 3}>
                        {item.text.clone()}
                    </a>
                </li>
            }
        })
        .collect_view();
    view! {
        <details data-rf-skip="" class="bl-contents" open="">
            <summary>
                {icon(Icon::ListTree, "size-4 text-site-text-muted")} {title} <span class="text-site-text-muted">"(" {count} ")"</span>
            </summary>
            <nav aria-label=title>
                <ol>{items}</ol>
            </nav>
        </details>
    }
}

/// The summary's place; the browser fills it, or takes it away.
fn takeaways() -> impl IntoView {
    let t = use_t("c-blog");
    let title = t.s("takeaways-title", "Key takeaways");
    let bar = |width: &'static str| view! { <div class="bl-bar" style=format!("inline-size:{width}")></div> };
    view! {
        <aside class="bl-take" data-takeaways="" aria-label=title aria-busy="true">
            <h2 class="bl-take__title">{icon(Icon::Sparkles, "size-4 text-site-accent")} {title}</h2>
            <ul data-lines>
                <li>{bar("96%")} {bar("70%")}</li>
                <li>{bar("90%")} {bar("55%")}</li>
                <li>{bar("84%")}</li>
            </ul>
            <p class="bl-take__said">{t.s("takeaways-disclaimer", "Summarized by AI from this post.")}</p>
        </aside>
    }
}

/// The reading ruler, Listen and the way to one's highlights.
fn toolbar() -> impl IntoView {
    let t = use_t("f-reading");
    let r = use_t("read-aloud");
    let small = Variant::Ghost.class(Size::Sm);
    let icon_small = Variant::Ghost.class(Size::IconSm);
    let listen = r.s("listen", "Listen");
    let act = move |name: &'static str, glyph: Icon, label: &'static str, class: &'static str| {
        view! {
            <button type="button" data-slot="button" class=class data-listen=name aria-label=label title=label>
                {icon(glyph, class_of(name))}
            </button>
        }
    };
    let rates = ["0.75", "1", "1.25", "1.5", "1.75", "2"]
        .map(|rate| view! { <option value=rate selected={rate == "1"}>{rate} "×"</option> })
        .collect_view();
    view! {
        <div data-rf-skip="" class="bl-tools">
            <span class="bl-tools__run">
                <span class="bl-ruler">
                    <button
                        type="button"
                        role="switch"
                        aria-checked="false"
                        aria-labelledby="bl-ruler-label"
                        aria-describedby="bl-ruler-hint"
                        data-ruler=""
                        data-slot="switch"
                        class=crate::ui::history::switch_class(false)
                    >
                        <span aria-hidden="true" class=crate::ui::history::thumb_class(false)></span>
                    </button>
                    <span id="bl-ruler-label">{t.s("ruler-label", "Reading ruler")}</span>
                    <span id="bl-ruler-hint" class="sr-only">
                        {t.s(
                            "ruler-hint",
                            "Dims everything except a line of text. Move it with the up and down arrow keys.",
                        )}
                    </span>
                </span>
                <button
                    type="button"
                    data-slot="button"
                    class=small
                    data-listen="start"
                    hidden=""
                    data-nothing=r.s("nothing-to-read", "There is no text to read here.")
                    data-code=r.s("code-skipped", "Code block skipped")
                    data-image=r.s("image-alt", "Image: {{alt}}")
                    data-status=r.s("status", "Reading paragraph {{current}} of {{total}}")
                >
                    {icon(Icon::Headphones, "")}
                    {listen}
                </button>
                <span role="group" aria-label=listen class="bl-listen" hidden="">
                    {act("pause", Icon::Pause, r.s("pause", "Pause"), icon_small)}
                    {act("back", Icon::SkipBack, r.s("previous-paragraph", "Previous paragraph"), icon_small)}
                    {act("next", Icon::SkipForward, r.s("next-paragraph", "Next paragraph"), icon_small)}
                    {act("stop", Icon::Square, r.s("stop", "Stop"), icon_small)}
                    <select data-slot="select" data-listen="rate" aria-label=r.s("speed", "Speed")>
                        {rates}
                    </select>
                    <select data-slot="select" data-listen="voice" aria-label=r.s("voice", "Voice")>
                        <option value="">{r.s("voice-default", "System default")}</option>
                    </select>
                    <span role="status" aria-live="polite" class="t-meta" data-listen="status"></span>
                </span>
            </span>
            <a href=href("/library", &[("view", Some("reading")), ("tab", Some("highlights"))]) class="bl-mine">
                {t.s("my-highlights-link", "My highlights")}
            </a>
        </div>
    }
}

fn class_of(name: &str) -> &'static str {
    if name == "back" || name == "next" { "rtl:rotate-180" } else { "" }
}

fn footnotes(notes: &[Note]) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    let back = t.s("back-to-text", "Back to the text");
    let items = notes
        .iter()
        .map(|note| {
            let html = [
                &note_html(&note.text),
                " <a href=\"#rf-ref-",
                &note.index.to_string(),
                "-1\" aria-label=\"",
                &esc(back),
                "\">↩</a>",
            ]
            .concat();
            view! { <li id=format!("rf-fnl-{}", note.index) inner_html=html></li> }
        })
        .collect_view();
    view! {
        <section class="rf-footnotes" data-rf-skip="" aria-label=t.s("footnotes", "Footnotes")>
            <ol>{items}</ol>
        </section>
    }
}

/// What a footnote's marker opens where no margin holds the note.
fn notes_popovers(notes: &[Note]) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    notes
        .iter()
        .map(|note| {
            let n = note.index.to_string();
            let label = t.with("footnote-n", "Footnote {{n}}", &[("n", &n)]).into_owned();
            view! {
                <div
                    popover="auto"
                    id=["rf-pop-", &n].concat()
                    class="rf-pop surface-overlay"
                    role="dialog"
                    aria-label=label
                    inner_html=note_html(&note.text)
                ></div>
            }
        })
        .collect_view()
}

/// The toolbar that comes to a selection, with the words its acts answer with.
fn selection_tools() -> impl IntoView {
    let t = use_t("f-reading");
    let p = use_t("passage-links");
    let button = Variant::Ghost.class(Size::Sm);
    let act = move |name: &'static str, glyph: Icon, label: &'static str| {
        view! {
            <button type="button" data-slot="button" class=button data-passage=name>
                {icon(glyph, "")}
                {label}
            </button>
        }
    };
    view! {
        <div
            class="rf-seltool surface-overlay"
            data-rf-skip=""
            role="toolbar"
            aria-label=t.s("selection-toolbar", "Selection actions")
            hidden=""
            data-sign-in=t.s("sign-in-to-highlight", "Sign in to save highlights and notes.")
            data-copied=p.s("link-copied", "Link copied.")
            data-failed=p.s("link-copy-failed", "Could not copy the link.")
            data-quote=p.s("share-quote", "“{{quote}}” — {{title}}")
        >
            {act("highlight", Icon::Highlighter, t.s("highlight", "Highlight"))}
            {act("note", Icon::StickyNote, t.s("add-note", "Add note"))}
            {act("copy", Icon::Link2, p.s("copy-link", "Copy link to passage"))}
            {act("post", Icon::MessageSquareQuote, p.s("post-passage", "Post this passage"))}
        </div>
    }
}

/// What a signed-out reader has of "Highlights and notes": the two acts of a selection, and why they wait.
fn highlights() -> impl IntoView {
    let t = use_t("f-reading");
    let button = Variant::Default.class(Size::Sm);
    view! {
        <section data-rf-skip="" aria-label=t.s("highlights-section", "Highlights and notes") class="bl-marks">
            <div class="bl-marks__head">
                <h2>
                    {icon(Icon::Highlighter, "size-4 text-site-accent")}
                    {t.s("highlights-heading", "Highlights and notes")}
                </h2>
                <span>
                    <button type="button" data-slot="button" class=button data-passage="highlight" disabled="">
                        {t.s("highlight-selection", "Highlight selection")}
                    </button>
                    <button type="button" data-slot="button" class=button data-passage="note" disabled="">
                        {t.s("note-selection", "Add note")}
                    </button>
                </span>
            </div>
            <p class="text-site-text-muted">
                {t.s("highlights-signed-out", "Sign in to highlight passages and keep notes.")}
            </p>
        </section>
    }
}

fn discussion(talk: Comments, slug: &str) -> impl IntoView + use<> {
    let t = use_t("feed");
    let id = ["discussion-", slug].concat();
    let labelled = id.clone();
    let login = href("/login", &[("callbackURL", Some(&["/blog/", slug].concat()))]);
    let empty = talk.comments.is_empty();
    let rows = talk
        .comments
        .into_iter()
        .map(|comment| {
            let name = comment.user.name.or(comment.user.username).unwrap_or_default();
            let at = Moment::read(&comment.created_at);
            view! {
                <li class="bl-comment">
                    <UserAvatar src=comment.user.image fallback_name=name.clone() />
                    <div class="min-w-0 flex-1">
                        <p class="bl-comment__who">
                            <span class="t-label truncate text-site-text">{name}</span>
                            {at.map(|at| view! { <span class="t-meta"><RelativeTime at=at /></span> })}
                        </p>
                        <p dir="auto" class="t-post mt-1 break-words whitespace-pre-wrap">{comment.content}</p>
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <section aria-labelledby=labelled class="bl-talk">
            <h2 id=id class="t-heading">
                {t.s("discussion-heading", "Discussion")}
                <span class="t-meta ms-2">{talk.total}</span>
            </h2>
            {if empty {
                view! { <p class="t-body py-4 text-site-text-muted">{t.s("discussion-empty", "No comments yet.")}</p> }
                    .into_any()
            } else {
                view! { <ul class="mt-2">{rows}</ul> }.into_any()
            }}
            <div class="pt-4">
                <a href=login class="t-body font-medium text-site-text underline underline-offset-4">
                    {t.s("discussion-sign-in", "Sign in to join the discussion")}
                </a>
            </div>
        </section>
    }
}

fn related_posts(items: Vec<Post>, slug: &str, now: Moment) -> Option<impl IntoView + use<>> {
    let title = use_t("feed").s("related-posts", "Related posts");
    let id = ["related-", slug].concat();
    let labelled = id.clone();
    let count = items.len();
    (count > 0).then(|| {
        let cards = items.iter().map(|post| view! { <PostCard post=post now=now /> }).collect_view();
        view! {
            <section aria-labelledby=labelled class="bl-talk">
                <h2 id=id class="t-heading">
                    {title}
                    <span class="t-meta ms-2">{count}</span>
                </h2>
                <div class="spine mt-2">{cards}</div>
            </section>
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_take_the_outlines_ids() {
        let outline = [
            Heading { id: "one".into(), text: "One".into(), level: 2 },
            Heading { id: "two".into(), text: "Two".into(), level: 3 },
            Heading { id: "three".into(), text: "Three".into(), level: 2 },
        ];
        let mut html = markdown::render("## One\n\nwords\n\n### Two\n\n## Three");
        assert!(name_headings(&mut html, &outline));
        assert!(html.contains(r#"<h2 id="one" dir="auto""#) && html.contains(r#"<h3 id="two""#), "{html}");
        assert!(!name_headings(&mut markdown::render("## One"), &outline));
    }
}
