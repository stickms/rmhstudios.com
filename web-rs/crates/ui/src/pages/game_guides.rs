//! A player guide, its editor and its history (`app/routes/games/_library/$gameId_.guides.*`,
//! `components/games/GuideView.tsx` and `GuideHistory.tsx`), in the games' frame (`pages/steam.rs`).
//! `browser/game_guides.rs` does what they do.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::steam::{SITE, TRADES, shell, waiting};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::button::{Size, Variant};
use crate::ui::markdown;
use crate::viewer::use_user;

/// `DOC_PROSE_CLASS` (`components/communities/DocEditor.tsx`).
const PROSE: &str = "space-y-3 text-body leading-relaxed text-site-text [&_a]:text-site-accent [&_a]:underline \
    [&_code]:font-mono [&_h2]:mt-5 [&_h2]:font-semibold [&_h3]:mt-4 [&_h3]:font-semibold [&_li]:ml-5 \
    [&_li]:list-disc [&_pre]:overflow-x-auto [&_pre]:rounded-site [&_pre]:bg-site-surface [&_pre]:p-3";
/// `Input` and `Textarea` (`components/ui/`).
const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted";
const AREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 sm:text-sm \
    leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] \
    placeholder:text-site-text-muted font-mono text-sm";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    game_id: String,
    guide: Option<Guide>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guide {
    id: String,
    title: String,
    body: String,
    published: bool,
    #[serde(default)]
    removed: bool,
    is_author: bool,
    author: Author,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

pub fn guide_asks(address: &Address) -> Vec<String> {
    let (game, guide) = (segment(address.param("game")), segment(address.param("guide")));
    vec![format!("/api/games/{game}/guides/{guide}")]
}

/// The frame of a pane that brings its own content (`components/steam/SteamPane.tsx`).
fn pane(title: String, back: String, content: AnyView) -> AnyView {
    let t = use_t("games-hub");
    view! {
        <section class="stm-pane-page">
            <a href=back class="stm-back">{icon(Icon::ArrowLeft, "")}{t.s("steam-back", "Back")}</a>
            <h1 class="stm-pane-title">{title}</h1>
            <div class="stm-legacy">{content}</div>
        </section>
    }
    .into_any()
}

/// The body as plain words, for a description.
fn excerpt(body: &str) -> String {
    let mut plain = String::new();
    let mut rest = body;
    while let Some(at) = rest.find("```") {
        let Some(end) = rest[at + 3..].find("```") else { break };
        plain.push_str(&rest[..at]);
        plain.push(' ');
        rest = &rest[at + 3 + end + 3..];
    }
    plain.push_str(rest);
    plain.retain(|c| !"#*_>`[]()".contains(c));
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn head(game: &str, game_name: &str, guide: Option<&Guide>, path: String) -> Head {
    let Some(guide) = guide.filter(|g| g.published && !g.removed) else {
        let title = match guide {
            Some(g) => format!("{} (draft) | RMH Studios", g.title),
            None => "New guide | RMH Studios".to_owned(),
        };
        return Head { title, path, hidden: true, no_canonical: true, ..Head::default() };
    };
    let text = excerpt(&guide.body);
    let description = match text.chars().count() {
        0 => format!("A player guide for {game_name} on RMH Studios."),
        1..=155 => text,
        _ => text.chars().take(154).chain(['…']).collect(),
    };
    let url = format!("{SITE}{path}");
    let organization = json!({"@type": "Organization", "name": "RMH Studios"});
    let crumbs = [("Games", "/games".to_owned()), (game_name, format!("/games/{game}")), (&guide.title, path.clone())];
    let crumbs: Vec<_> = crumbs
        .iter()
        .enumerate()
        .map(|(at, (name, to))| json!({"@type": "ListItem", "position": at + 1, "name": name, "item": format!("{SITE}{to}")}))
        .collect();
    let article = json!({
        "@context": "https://schema.org",
        "@type": "Article",
        "headline": guide.title,
        "description": description,
        "url": url,
        "mainEntityOfPage": url,
        "image": format!("{SITE}/images/og/default.png"),
        "author": organization,
        "publisher": {"@type": "Organization", "name": "RMH Studios", "logo": {"@type": "ImageObject", "url": format!("{SITE}/favicon.svg")}},
        "articleSection": game_name,
    });
    Head {
        title: format!("{} — {game_name} guide | RMH Studios", guide.title),
        description,
        path,
        kind: "article",
        json_ld: vec![
            article,
            json!({"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": crumbs}),
        ],
        ..Head::default()
    }
}

/// A ghost icon button (`components/ui/icon-button.tsx`).
fn icon_button(act: &'static str, glyph: Icon, label: &'static str, extra: &'static str) -> impl IntoView {
    let class = [Variant::Ghost.class(Size::IconSm), extra].join(" ");
    view! {
        <button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class=class data-g=act aria-label=label title=label>
            {icon(glyph, "")}
        </button>
    }
}

/// `DocEditor`, as a guide asks for it: a title of three letters and something under it.
fn editor(guide: Option<&Guide>) -> impl IntoView + use<> {
    let t = use_t("games-hub");
    let ui = use_t("c-ui");
    let title_label = t.s("guide-title", "Guide title");
    let title = guide.map(|g| g.title.clone()).unwrap_or_default();
    let body = guide.map(|g| g.body.clone()).unwrap_or_default();
    let valid = title.trim().chars().count() >= 3 && !body.trim().is_empty();
    let leading = guide.map(|g| {
        let publish = t.s("publish", "Publish");
        let unpublish = t.s("unpublish", "Unpublish");
        view! {
            <div class="mr-auto flex flex-wrap items-center gap-2">
                <button type="button" data-slot="button" data-variant="default" data-size="sm" class=Variant::Default.class(Size::Sm)
                    data-g="publish" data-published=g.published.to_string() data-publish=publish data-unpublish=unpublish>
                    <span data-slot="button-label" class="contents">{if g.published { unpublish } else { publish }}</span>
                </button>
                {icon_button("delete", Icon::Trash2, t.s("delete", "Delete"), "text-site-danger")}
            </div>
        }
    });
    view! {
        <div class="pt-2 pb-12" data-guide-editor="" hidden=guide.is_some()>
            <div class="space-y-3">
                <input data-slot="input" class=INPUT name="title" dir="auto" maxlength="120" aria-label=title_label placeholder=title_label value=title />
                <div class="surface-field rounded-site p-5" data-guide-preview="" hidden="">
                    <div dir="auto" class=PROSE></div>
                </div>
                <textarea
                    data-slot="textarea"
                    class=AREA
                    name="body"
                    dir="auto"
                    rows="18"
                    maxlength="40000"
                    aria-label=t.s("guide-body", "Guide content")
                    placeholder=t.s("guide-body-guide-view", "Write your guide in Markdown…")
                >
                    {body}
                </textarea>
                <section class="space-y-3 rounded-site-sm p-3 text-sm" data-guide-meter="" hidden=""></section>
                {guide
                    .is_some()
                    .then(|| {
                        view! {
                            <input data-slot="input" class=INPUT name="summary" maxlength="120"
                                aria-label=ui.s("doc-summary-label", "Edit summary")
                                placeholder=ui.s("doc-summary-placeholder", "What changed? (shown in the history)") />
                        }
                    })}
                <div class="flex flex-wrap items-center justify-end gap-2">
                    {leading}
                    <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) data-g="preview" aria-pressed="false">
                        <span data-mode="write">{icon(Icon::Eye, "")}</span>
                        <span data-mode="preview" hidden="">{icon(Icon::PenLine, "")}</span>
                        <span data-label="" data-write=ui.s("doc-write", "Write") data-preview=ui.s("doc-preview", "Preview")>
                            {ui.s("doc-preview", "Preview")}
                        </span>
                    </button>
                    {guide
                        .is_some()
                        .then(|| {
                            view! {
                                <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) data-g="cancel">
                                    <span data-slot="button-label" class="contents">{ui.s("doc-cancel", "Cancel")}</span>
                                </button>
                            }
                        })}
                    <button type="button" data-slot="button" data-variant="default" data-size="sm" class=Variant::Default.class(Size::Sm) data-g="save" disabled=!valid>
                        <span data-slot="button-label" class="contents">{t.s("save", "Save")}</span>
                    </button>
                </div>
            </div>
        </div>
    }
}

pub fn guide(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A guide that is not there, or not the reader's to see, is React's "not found".
    let page: Page = answers.found(0)?;
    let user = use_user();
    if page.guide.is_none() && user.is_none() {
        return None;
    }
    let t = use_t("games-hub");
    let game = page.game_id.as_str();
    let game_name = super::games::title_of(game).unwrap_or(game);
    let path = format!("/games/{game}/guides/{}", address.param("guide"));
    let head = head(game, game_name, page.guide.as_ref(), path.clone());
    let title = page.guide.as_ref().map_or_else(|| t.s("guide-new-title", "New guide").to_owned(), |g| g.title.clone());
    let content = match &page.guide {
        None => view! { <div data-guide="" data-game=game.to_owned()>{editor(None)}</div> }.into_any(),
        Some(g) => {
            let name = g.author.name.clone().filter(|n| !n.is_empty());
            let shown = name.clone().or_else(|| g.author.handle.clone()).unwrap_or_default();
            let reports = use_t("game-reports");
            let own = g.is_author && !g.removed;
            let tools = if g.removed {
                None
            } else if g.is_author {
                let history = use_t("guide-history").s("history-link", "History");
                Some(
                    view! {
                        <span class="flex items-center gap-1">
                            <a href=format!("{path}/history") data-slot="button" data-variant="ghost" data-size="icon-sm"
                                class=Variant::Ghost.class(Size::IconSm) aria-label=history title=history>
                                {icon(Icon::History, "")}
                            </a>
                            {icon_button("edit", Icon::Edit, t.s("edit", "Edit"), "")}
                        </span>
                    }
                    .into_any(),
                )
            } else {
                (user.is_some() && g.published).then(|| {
                    view! {
                        <button type="button" class="text-sm text-site-text-muted underline" data-g="report" data-id=g.id.clone()>
                            {icon(Icon::Flag, "size-3.5")}
                            {reports.s("report", "Report")}
                        </button>
                    }
                    .into_any()
                })
            };
            let removed = g.removed.then(|| {
                view! { <p class="text-sm text-site-text-muted" role="status">{reports.s("removed-by-moderator", "Removed by a moderator")}</p> }
            });
            view! {
                <div data-guide="" data-game=game.to_owned() data-id=g.id.clone()>
                    <article class="pt-4 pb-12" data-guide-read="">
                        <header class="mb-4">
                            <div class="flex items-center justify-between gap-2">
                                <span class="flex items-center gap-2">
                                    <UserAvatar src=g.author.image.clone() alt=name.clone().unwrap_or_else(|| "User".to_owned()) size=28 fallback_name=name.unwrap_or_default() />
                                    <span class="text-sm text-site-text-muted">{shown}</span>
                                </span>
                                {tools}
                            </div>
                            {removed}
                        </header>
                        <div dir="auto" class=PROSE data-guide-shown="" inner_html=markdown::render(&g.body)></div>
                    </article>
                    {own.then(|| editor(Some(g)))}
                </div>
            }
            .into_any()
        }
    };
    let body = pane(title, format!("/games/{game}"), content);
    drawn(shell(&path, "library", waiting(answers, 1), body)).map(|d| d.with_head(head))
}

// ─── History ─────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistoryPage {
    game_id: String,
    guide: Earlier,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Earlier {
    id: String,
    title: String,
    body: String,
    can_restore: bool,
}

#[derive(Deserialize)]
struct Revisions {
    revisions: Vec<Revision>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    id: String,
    note: Option<String>,
    created_at: String,
    delta: i64,
}

pub fn history_asks(address: &Address) -> Vec<String> {
    let (game, guide) = (segment(address.param("game")), segment(address.param("guide")));
    vec![
        format!("/api/games/{game}/guides/{guide}/history"),
        format!("/api/guides/{guide}/revisions"),
        TRADES.to_owned(),
    ]
}

const TAB: &str = "relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 \
    after:-bottom-px after:h-0.5 after:bg-site-text after:content-['']";
const TAB_BUTTON: &str = "flex min-h-11 flex-1 items-center justify-center gap-1.5 px-4 py-2.5 text-sm font-medium \
    whitespace-nowrap transition-colors duration-(--m8)";

pub fn history(address: &Address, answers: &Answers) -> Option<Drawn> {
    // React sends a visitor to sign in, and answers anyone but the author and admins with "not found".
    use_user()?;
    let page: HistoryPage = answers.found(0)?;
    let found: Revisions = answers.found(1)?;
    let t = use_t("guide-history");
    let guide = page.guide;
    let path = format!("/games/{}/guides/{}/history", page.game_id, address.param("guide"));
    let content = if found.revisions.is_empty() {
        view! {
            <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
                <p class="t-heading text-site-text">{t.s("empty-title", "No earlier versions")}</p>
                <p class="t-body max-w-prose text-site-text-muted">
                    {t.s("empty-body", "A version is kept each time the text of this guide changes.")}
                </p>
            </div>
        }
        .into_any()
    } else {
        let rows = found
            .revisions
            .iter()
            .map(|r| {
                let change = match r.delta {
                    0 => "0".to_owned(),
                    n if n > 0 => format!("+{n}"),
                    n => format!("−{}", n.unsigned_abs()),
                };
                let date = Moment::read(&r.created_at).map(|at| at.day(Day::Medium));
                let tab = |mode: &'static str, label: &'static str, on: bool| {
                    view! {
                        <div data-tab-active=on.to_string() class=format!("{TAB} {}", if on { "after:opacity-100" } else { "after:opacity-0" })>
                            <button type="button" role="tab" aria-selected=on.to_string() class=TAB_BUTTON data-g="mode" data-mode=mode>
                                {label}
                            </button>
                        </div>
                    }
                };
                let restore = guide.can_restore.then(|| {
                    view! {
                        <button type="button" data-slot="button" data-variant="default" data-size="sm" class=Variant::Default.class(Size::Sm) data-g="restore">
                            <span data-slot="button-label" class="contents">{t.s("restore", "Restore this version")}</span>
                        </button>
                    }
                });
                view! {
                    <li class="border-b border-site-border" data-rev=r.id.clone()>
                        <button type="button" aria-pressed="false" data-g="open"
                            class="flex min-h-11 w-full flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-3 text-start">
                            <span class="min-w-0">
                                <span class="t-body block font-medium" data-note="">
                                    {r.note.clone().unwrap_or_else(|| t.s("no-note", "No note").to_owned())}
                                </span>
                                <span class="t-meta block">
                                    <time datetime=r.created_at.clone() data-when="">{date}</time>
                                </span>
                            </span>
                            <span class="t-meta">{t.s("size-change", "{{change}} characters").replace("{{change}}", &change)}</span>
                        </button>
                        <div class="pb-4" data-panel="" hidden="">
                            <div class="flex flex-wrap items-center justify-between gap-3 pb-3">
                                <div role="tablist" aria-label=t.s("compare-label", "Compare with") class="flex">
                                    {tab("current", t.s("compare-current", "Against the current text"), true)}
                                    {tab("next", t.s("compare-next", "Against the next version"), false)}
                                </div>
                                {restore}
                            </div>
                            <div data-diff=""></div>
                        </div>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div>
                <p class="t-body py-3 text-site-text-muted">
                    {t.s("intro", "Each row is an edit. Open one to see the text as it was before that edit.")}
                </p>
                <ul class="border-t border-site-border">{rows}</ul>
            </div>
        }
        .into_any()
    };
    let title = t.s("page-title", "History of {{title}}").replace("{{title}}", &guide.title);
    let back = format!("/games/{}/guides/{}", page.game_id, guide.id);
    let content = view! {
        <div class="px-4 pb-12" data-guide-history="" data-id=guide.id.clone()>
            // What the rows are compared with: the text as it stands.
            <textarea hidden="" readonly="" data-current="">{guide.body.clone()}</textarea>
            {content}
        </div>
    };
    let head = Head {
        title: "Guide history | RMH Studios".to_owned(),
        path: path.clone(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(shell(&path, "library", waiting(answers, 2), pane(title, back, content.into_any())))
        .map(|d| d.with_head(head))
}
