//! A community's handbook: its wiki (`/c/:slug/wiki`, one page of it, and that page's history), the read-along of a
//! book and the invite link. Drawn in the community's own colour. What their controls do is in `browser/handbook.rs`.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::patch;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::markdown;
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    name: String,
    icon: Option<String>,
    is_private: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    slug: String,
    title: String,
    pinned: bool,
    updated_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    community: Community,
    color: Option<String>,
    pages: Vec<Row>,
    can_create: bool,
    signed_in: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    id: String,
    community_id: String,
    title: String,
    body: String,
    edit_policy: String,
    pinned: bool,
    updated_at: String,
    can_edit: bool,
    refusal: Option<String>,
    refusal_ends_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct One {
    community: Community,
    color: Option<String>,
    page: Page,
    can_moderate: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct New {
    community: IdOnly,
}

#[derive(Deserialize)]
struct IdOnly {
    id: String,
}

/// A moment, in words the browser puts into the reader's own hour and language (`data-stamp`).
fn when(at: &str) -> impl IntoView + use<> {
    let day = Moment::read(at).map(|m| m.day(Day::Medium)).unwrap_or_default();
    view! { <time datetime=at.to_owned() data-stamp="">{day}</time> }
}

/// A sentence with one piece in it that the browser rewrites: `sentence` holds a `\u{1}` where it goes.
fn woven(sentence: &str, piece: AnyView) -> AnyView {
    match sentence.split_once('\u{1}') {
        Some((before, after)) => view! { {before.to_owned()} {piece} {after.to_owned()} }.into_any(),
        None => sentence.to_owned().into_any(),
    }
}

fn button(label: impl IntoView, variant: Variant, size: Size, act: &'static str) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            data-size=if matches!(size, Size::Sm) { "sm" } else { "default" }
            class=variant.class(size)
            data-hb=act
        >
            <span data-slot="button-label" class="contents">{label}</span>
        </button>
    }
}

/// The patch band every handbook page opens with: the community's colour, and the way back over it.
fn band(name: &str, mark: Option<&str>, back: String, back_words: String, under: AnyView) -> impl IntoView + use<> {
    let art = patch::svg(name);
    let mark = mark
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| name.trim().chars().next().into_iter().flat_map(char::to_uppercase).collect());
    view! {
        <header class="hb-band">
            <div class="hb-quilt" aria-hidden="true">
                {(0..4).map(|_| view! { <span inner_html=art.clone()></span> }).collect_view()}
                <span class="hb-mark">{mark}</span>
            </div>
            <a class="hb-back" href=back>{icon(Icon::ArrowLeft, "rtl:-scale-x-100")}<bdi>{back_words}</bdi></a>
            {under}
        </header>
    }
}

fn frame<V: IntoView + 'static>(
    kind: &'static str,
    color: Option<&str>,
    name: &str,
    body: V,
) -> impl IntoView + use<V> {
    view! {
        <div data-slot="site-main-column" class="hb-page w-full min-w-0 pb-dock" style=patch::colour(color, name)>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div data-handbook=kind>{body}</div>
        </div>
    }
}

fn policies(chosen: &str) -> impl IntoView + use<> {
    let t = use_t("community-wiki");
    [
        ("mods", t.s("policy-mods", "Moderators")),
        ("members", t.s("policy-members", "Members")),
        ("trusted", t.s("policy-trusted-long", "Members for 30 days with no strikes")),
    ]
    .into_iter()
    .map(|(value, label)| view! { <option value=value selected=value == chosen>{label}</option> })
    .collect_view()
}

/// The title, body and summary of a page being written (`DocEditor.tsx`).
fn editor(title: &str, body: &str, summary: bool, save: &'static str) -> impl IntoView + use<> {
    let t = use_t("c-ui");
    let title_label = t.s("doc-title-label", "Page title");
    view! {
        <form class="hb-editor" data-hb-editor="">
            <input
                class="hb-field"
                name="title"
                dir="auto"
                maxlength="120"
                aria-label=title_label
                placeholder=t.s("doc-title-placeholder", "Page title")
                value=title.to_owned()
            />
            <textarea
                class="hb-field hb-field--body"
                name="body"
                dir="auto"
                rows="18"
                maxlength="100000"
                aria-label=t.s("doc-body-label", "Page content")
                placeholder=t.s("doc-body-placeholder", "Write in Markdown…")
            >
                {body.to_owned()}
            </textarea>
            <div class="hb-prose hb-preview" dir="auto" data-hb-preview="" hidden=""></div>
            <div class="hb-meter" data-hb-meter="" hidden=""></div>
            {summary
                .then(|| {
                    view! {
                        <input
                            class="hb-field"
                            name="summary"
                            maxlength="200"
                            aria-label=t.s("doc-summary-label", "Edit summary")
                            placeholder=t.s("doc-summary-placeholder", "What changed? (shown in the history)")
                        />
                    }
                })}
            <div class="hb-actions hb-actions--end">
                <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) data-hb="preview" aria-pressed="false">
                    <span class="hb-off">{icon(Icon::Eye, "")} " " {t.s("doc-preview", "Preview")}</span>
                    <span class="hb-on">{icon(Icon::PenLine, "")} " " {t.s("doc-write", "Write")}</span>
                </button>
                {button(t.s("doc-cancel", "Cancel"), Variant::Ghost, Size::Sm, "cancel")}
                <button type="submit" data-slot="button" data-variant="primary" data-size="sm" class=Variant::Primary.class(Size::Sm)>
                    <span data-slot="button-label" class="contents">{save}</span>
                </button>
            </div>
        </form>
    }
}

/* ── The wiki ────────────────────────────────────────────────────────────── */

pub fn wiki_asks(address: &Address) -> Vec<String> {
    vec![["/api/communities/", &segment(address.param("slug")), "/wiki"].concat()]
}

pub fn wiki(address: &Address, answers: &Answers) -> Option<Drawn> {
    let data: Index = answers.found(0)?;
    let New { community: IdOnly { id } } = answers.found(0)?;
    let t = use_t("community-wiki");
    let slug = address.param("slug").to_owned();
    let base = ["/c/", &segment(&slug)].concat();
    let name = data.community.name.clone();
    let style_name = name.clone();
    let title = t.s("title", "Wiki");
    let under = view! {
        <div class="hb-lede">
            <h1 class="hb-title">{title}</h1>
            {data
                .can_create
                .then(|| button(t.s("new-page", "New page"), Variant::Primary, Size::Default, "new"))}
        </div>
    }
    .into_any();
    let head_band = band(&name, data.community.icon.as_deref(), localized(&base), name.clone(), under);
    let create = data.can_create.then(|| {
        view! {
            <section class="hb-new" data-hb-new="" aria-labelledby="hb-new-heading" hidden="">
                <h2 id="hb-new-heading" class="t-heading">{t.s("new-page-heading", "New page")}</h2>
                <label class="hb-pick">
                    <span>{t.s("policy-label", "Who can edit")}</span>
                    <select class="hb-field" data-hb-policy="">{policies("mods")}</select>
                </label>
                {editor("", "", false, t.s("create-page", "Create page"))}
            </section>
        }
    });
    let empty = data.pages.is_empty();
    let rows = data
        .pages
        .into_iter()
        .enumerate()
        .map(|(n, page)| {
            let to = localized(&[&base, "/wiki/", &segment(&page.slug)].concat());
            let edited = t.with("edited-at", "Last edited {{date}}", &[("date", &"\u{1}")]);
            view! {
                <li>
                    <a class="hb-entry" href=to>
                        <span class="hb-entry__no" aria-hidden="true">{format!("{:02}", n + 1)}</span>
                        <span class="hb-entry__title">
                            <bdi>{page.title}</bdi>
                            {page.pinned.then(|| view! { <em class="hb-pin">{icon(Icon::Pin, "")} {t.s("pinned", "Pinned")}</em> })}
                        </span>
                        <span class="hb-entry__when">{woven(&edited, when(&page.updated_at).into_any())}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let nothing = empty.then(|| {
        let body = if data.can_create {
            t.s("empty-body-mod", "Add a FAQ, a reading list or how the weekly thread works.")
        } else if data.signed_in {
            t.s("empty-body-member", "Moderators add the pages; members can improve them.")
        } else {
            t.s("empty-body-signed-out", "This community has not written any pages yet.")
        };
        view! {
            <div class="hb-none" data-slot="empty-state">
                <p class="t-heading">{t.s("empty-title", "No pages yet")}</p>
                <p>{body}</p>
            </div>
        }
    });
    let view = view! {
        <div data-community=id data-slug=slug data-say-created=t.s("created", "Page created")>
            {head_band}
            {create}
            {nothing}
            <ol class="hb-contents">{rows}</ol>
        </div>
    };
    let private = data.community.is_private;
    let head = Head {
        title: if private {
            ["Wiki — ", &name, " | RMH Studios"].concat()
        } else {
            [name.as_str(), " wiki | RMH Studios"].concat()
        },
        description: ["The pages the ", &name, " community keeps up together."].concat(),
        path: [&base, "/wiki"].concat(),
        hidden: private,
        ground: Some(patch::ground(data.color.as_deref(), &name)),
        ..Head::default()
    };
    Some(drawn(frame("wiki", data.color.as_deref(), &style_name, view))?.with_head(head))
}

/* ── One page of it ──────────────────────────────────────────────────────── */

pub fn wiki_page_asks(address: &Address) -> Vec<String> {
    let of = ["/api/communities/", &segment(address.param("slug")), "/wiki?page="].concat();
    vec![of + &segment(address.param("page"))]
}

fn policy_name(policy: &str) -> &'static str {
    let t = use_t("community-wiki");
    match policy {
        "members" => t.s("policy-members", "Members"),
        "trusted" => t.s("policy-trusted", "Trusted members"),
        _ => t.s("policy-mods", "Moderators"),
    }
}

/// Why the reader cannot edit this page.
fn refusal(page: &Page) -> Option<AnyView> {
    let t = use_t("community-wiki");
    let words = match page.refusal.as_deref()? {
        "SIGNED_OUT" => t.s("refusal-signed-out", "Sign in to edit this page"),
        "NOT_A_MEMBER" => t.s("refusal-not-member", "Join this community to edit its pages"),
        "MODS_ONLY" => t.s("refusal-mods-only", "Only moderators can edit this page"),
        "TOO_NEW" | "HAS_STRIKES" => {
            t.s("refusal-trusted", "Only members who joined 30 days ago with no strikes can edit this page")
        }
        "TIMED_OUT" => match &page.refusal_ends_at {
            Some(end) => {
                let said =
                    t.with("refusal-timed-out-until", "You can edit again after {{date}}", &[("date", &"\u{1}")]);
                return Some(woven(&said, when(end).into_any()));
            }
            None => t.s("refusal-timed-out-open", "You are timed out of this community and cannot edit"),
        },
        "COMMUNITY_BANNED" => t.s("refusal-community-banned", "You are banned from this community and cannot edit"),
        "SITE_BANNED" => t.s("refusal-site-banned", "Your account cannot edit pages right now"),
        _ => return None,
    };
    Some(words.into_any())
}

/// The first 160 characters of a page as one plain line (`lib/communities/wiki-seo.ts`).
fn description(body: &str) -> String {
    let plain: String = body
        .lines()
        .map(|line| line.trim_start_matches(['#', '>', '-', '*', '+', ' ', '\t']))
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`' | '~' | '[' | ']'))
        .collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain.chars().count() <= 160 {
        return plain;
    }
    let cut: String = plain.chars().take(159).collect();
    let at = cut.rfind(' ').filter(|&at| at > 80).unwrap_or(cut.len());
    format!("{}…", cut[..at].trim_end())
}

pub fn wiki_page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let data: One = answers.found(0)?;
    let t = use_t("community-wiki");
    let confirm = use_t("c-ui");
    let slug = address.param("slug").to_owned();
    let base = ["/c/", &segment(&slug)].concat();
    let name = data.community.name.clone();
    let page = data.page;
    let edited = t.with("edited-at", "Last edited {{date}}", &[("date", &"\u{1}")]);
    let by = t.with("editable-by", "Editable by: {{who}}", &[("who", &policy_name(&page.edit_policy))]).into_owned();
    let title = page.title.clone();
    let under = view! {
        <div class="hb-lede hb-lede--page">
            <h1 class="hb-title hb-title--page" dir="auto">{title}</h1>
            <p class="hb-facts">
                {page.pinned.then(|| view! { <span>{icon(Icon::Pin, "")} {t.s("pinned", "Pinned")}</span> })}
                <span>{woven(&edited, when(&page.updated_at).into_any())}</span>
                <span>{by}</span>
            </p>
        </div>
    }
    .into_any();
    let back = t.with("back-to-wiki", "{{name}} wiki", &[("name", &name)]).into_owned();
    let head_band = band(&name, data.community.icon.as_deref(), localized(&[&base, "/wiki"].concat()), back, under);
    let why = refusal(&page);
    let text = markdown::render(&page.body);
    let actions = view! {
        <div class="hb-actions">
            {page
                .can_edit
                .then(|| button(
                    view! { <span data-hb-edit-label="" data-continue=t.s("continue-editing", "Continue your edit")>{t.s("edit-page", "Edit page")}</span> },
                    Variant::Primary,
                    Size::Default,
                    "edit",
                ))}
            {why.map(|why| view! { <p class="hb-why">{why}</p> })}
        </div>
    };
    let edit = page.can_edit.then(|| {
        view! { <div data-hb-editing="" hidden="">{editor(&page.title, &page.body, true, t.s("save-page", "Save page"))}</div> }
    });
    let settings = data.can_moderate.then(|| {
        view! {
            <section class="hb-settings" aria-labelledby="hb-settings" data-hb-settings="">
                <h2 id="hb-settings" class="t-heading">{t.s("settings-heading", "Page settings")}</h2>
                <label class="hb-pick">
                    <span>{t.s("policy-label", "Who can edit")}</span>
                    <select class="hb-field" data-hb-policy="">{policies(&page.edit_policy)}</select>
                </label>
                <div class="hb-pick">
                    <span id="hb-pin-label">{t.s("pin-label", "Pin to the top of the list")}</span>
                    <button
                        type="button"
                        role="switch"
                        class=crate::ui::history::switch_class(page.pinned)
                        aria-checked=page.pinned.to_string()
                        aria-labelledby="hb-pin-label"
                        data-slot="switch"
                        data-hb="pin"
                    >
                        <span aria-hidden="true" class=crate::ui::history::thumb_class(page.pinned)></span>
                    </button>
                </div>
                <div>{button(t.s("delete-page", "Delete page"), Variant::Danger, Size::Default, "delete")}</div>
            </section>
        }
    });
    let tab = |id: &'static str, label: &'static str, on: bool| {
        view! {
            <button type="button" role="tab" class="hb-tab" id=["hb-tab-", id].concat() aria-selected=on.to_string() aria-controls=["hb-panel-", id].concat() data-hb="tab" data-tab=id>
                {label}
            </button>
        }
    };
    let view = view! {
        <div
            data-page=page.id.clone()
            data-community=page.community_id.clone()
            data-slug=slug.clone()
            data-base=page.updated_at.clone()
            data-can-edit=page.can_edit.then_some("")
            data-say-saved=t.s("saved", "Page saved")
            data-say-settings=t.s("settings-saved", "Page settings saved")
            data-say-deleted=t.s("deleted", "Page deleted")
            data-say-restored=t.s("restored", "Version restored")
            data-ask-delete=t.s("delete-confirm-title", "Delete this page?")
            data-ask-delete-body=t.s("delete-confirm-body", "The page and its history are removed for everyone.")
            data-ask-delete-yes=t.s("delete-confirm", "Delete page")
            data-ask-restore=t.s("restore-confirm-title", "Restore this version?")
            data-ask-restore-body=t.s("restore-confirm-body", "The page goes back to this text. The current text stays in the history.")
            data-ask-restore-yes=t.s("restore-confirm", "Restore")
        >
            {head_band}
            <div class="hb-sheet">
                <div class="hb-tabs" role="tablist" aria-label=t.s("tabs-label", "Page sections")>
                    {tab("page", t.s("tab-page", "Page"), true)}
                    {tab("history", t.s("tab-history", "History"), false)}
                </div>
                <div id="hb-panel-page" role="tabpanel" aria-labelledby="hb-tab-page">
                    <div data-hb-reading="">
                        <div class="hb-prose" dir="auto" inner_html=text></div>
                        {actions}
                    </div>
                    {edit}
                    {settings}
                </div>
                <div id="hb-panel-history" role="tabpanel" aria-labelledby="hb-tab-history" hidden="">
                    <div data-hb-history="">
                        <div class="hb-wait" aria-busy="true"><i class="wait"></i><i class="wait"></i><i class="wait"></i></div>
                    </div>
                    <div class="hb-none" data-hb-history-failed="" hidden="">
                        <p class="t-heading">{t.s("history-error-title", "Couldn't load the history")}</p>
                        {button(t.s("retry", "Try again"), Variant::Ghost, Size::Default, "retry")}
                    </div>
                </div>
            </div>
            <span hidden="">{confirm.s("cancel", "Cancel")}</span>
        </div>
    };
    let private = data.community.is_private;
    let path = [&base, "/wiki/", &segment(address.param("page"))].concat();
    let head = if private {
        Head { title: "Wiki | RMH Studios".to_owned(), path, hidden: true, ..Head::default() }
    } else {
        let said = description(&page.body);
        Head {
            title: [&page.title, " — ", &name, " wiki | RMH Studios"].concat(),
            description: if said.is_empty() { [&page.title, " in the ", &name, " wiki."].concat() } else { said },
            path,
            ground: Some(patch::ground(data.color.as_deref(), &name)),
            ..Head::default()
        }
    };
    Some(drawn(frame("page", data.color.as_deref(), &name, view))?.with_head(head))
}

#[derive(Deserialize)]
struct Revisions {
    revisions: Vec<Revision>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    id: String,
    body: String,
    summary: Option<String>,
    created_at: String,
    editor: Option<Editor>,
}

#[derive(Deserialize)]
struct Editor {
    name: Option<String>,
    handle: Option<String>,
}

pub fn history_asks(address: &Address) -> Vec<String> {
    vec![["/api/community-pages/", &segment(address.query("id").unwrap_or_default()), "/revisions"].concat()]
}

/// A page's history, fetched when its tab is first opened. `edit=1` offers to restore; the server still decides.
pub fn history(address: &Address, answers: &Answers) -> Option<Drawn> {
    let Revisions { revisions } = answers.found(0)?;
    let t = use_t("community-wiki");
    if revisions.is_empty() {
        return drawn(view! {
            <div class="hb-none" data-slot="empty-state">
                <p class="t-heading">{t.s("history-empty-title", "No edits yet")}</p>
                <p>{t.s("history-empty-body", "This page is as it was first written.")}</p>
            </div>
        });
    }
    let can_edit = address.query("edit") == Some("1");
    let rows = revisions
        .into_iter()
        .enumerate()
        .map(|(n, rev)| {
            let who = rev
                .editor
                .and_then(|e| e.name.or(e.handle))
                .unwrap_or_else(|| t.s("deleted-user", "Deleted user").to_owned());
            let panel = ["hb-before-", &rev.id].concat();
            view! {
                <li class="hb-rev">
                    <p class="hb-rev__who">
                        <bdi>{who}</bdi>
                        <span>{rev.summary.unwrap_or_else(|| t.s("no-summary", "No summary").to_owned())}</span>
                    </p>
                    <p class="hb-rev__when">{when(&rev.created_at)}</p>
                    {(n == 0).then(|| view! { <p class="hb-rev__now">{t.s("after-current", "After this edit: the page as it reads now")}</p> })}
                    <div class="hb-actions">
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="ghost"
                            data-size="sm"
                            class=Variant::Ghost.class(Size::Sm)
                            aria-expanded="false"
                            aria-controls=panel.clone()
                            data-hb="before"
                        >
                            <span class="hb-off">{t.s("view-before", "Before this edit")}</span>
                            <span class="hb-on">{t.s("hide-before", "Hide")}</span>
                        </button>
                        {can_edit
                            .then(|| {
                                view! {
                                    <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) data-hb="restore" data-revision=rev.id.clone()>
                                        <span data-slot="button-label" class="contents">{t.s("restore", "Restore this version")}</span>
                                    </button>
                                }
                            })}
                    </div>
                    <div class="hb-prose hb-before" id=panel dir="auto" hidden="" inner_html=markdown::render(&rev.body)></div>
                </li>
            }
        })
        .collect_view();
    drawn(view! {
        <p class="hb-note">{t.s("history-note", "Newest first. Each row shows the page as it was before that edit.")}</p>
        <ol class="hb-revs">{rows}</ol>
    })
}

/* ── The read-along ──────────────────────────────────────────────────────── */

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wrapped {
    read_along: ReadAlong,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadAlong {
    community_slug: String,
    community_name: String,
    doc_slug: String,
    book_title: String,
    status: String,
    paused_reason: Option<String>,
    weekday: usize,
    time: String,
    time_zone: String,
    started_by: Option<Reader>,
    parts: Vec<Part>,
    reader_count: usize,
    readers: Option<Vec<Reader>>,
    me: Option<Me>,
    can_manage: bool,
    can_join: bool,
    editable: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reader {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    #[serde(default)]
    last_part_done: usize,
}

impl Reader {
    fn shown(&self) -> String {
        self.name.clone().or_else(|| self.handle.clone()).unwrap_or_else(|| self.id.clone())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    position: usize,
    label: String,
    start_page: usize,
    end_page: usize,
    opens_at: String,
    post_id: Option<String>,
    opened: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Me {
    notify: bool,
    last_part_done: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Coloured {
    color: Option<String>,
    icon: Option<String>,
}

pub fn read_asks(address: &Address) -> Vec<String> {
    let of = ["/api/communities/", &segment(address.param("slug"))].concat();
    vec![[&of, "/read-alongs/", &segment(address.param("id"))].concat(), of]
}

fn pause_text(reason: Option<&str>) -> &'static str {
    let t = use_t("read-alongs");
    match reason {
        Some("author_not_moderator") => t.s(
            "paused-author",
            "The moderator who started it is no longer a moderator here. Resume it to post as you.",
        ),
        Some("author_sanctioned") => {
            t.s("paused-sanctioned", "The moderator who started it cannot post here right now.")
        }
        Some("held_by_automod") => {
            t.s("paused-automod", "AutoMod would have held the next part, so it was not posted.")
        }
        Some("gate_refused") => {
            t.s("paused-refused", "The community rules refused the next part, so it was not posted.")
        }
        Some("community_gone") => t.s("paused-community", "The community is not available."),
        Some("publish_failed") => t.s("paused-failed", "Posting the next part failed several times."),
        _ => t.s("paused-manual", "Paused by a moderator."),
    }
}

/// The edit-the-parts dialog's body, for the browser to open.
fn parts_form(parts: &[Part]) -> impl IntoView + use<> {
    let t = use_t("read-alongs");
    let rows = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let n = i + 1;
            let say = |key, english: &'static str| t.with(key, english, &[("n", &n)]).into_owned();
            let field = |name: &'static str, label: String, value: String, kind: &'static str| {
                view! {
                    <label class="hb-part-field">
                        <span>{label}</span>
                        <input class="hb-field" type=kind name=name dir="auto" min="1" maxlength=(kind == "text").then_some("70") value=value />
                    </label>
                }
            };
            view! {
                <li class="hb-part-row">
                    {field("label", say("part-label", "Part {{n}} label"), p.label.clone(), "text")}
                    <div class="hb-part-pages">
                        {field("start", say("part-start", "Part {{n}} first page"), p.start_page.to_string(), "number")}
                        {field("end", say("part-end", "Part {{n}} last page"), p.end_page.to_string(), "number")}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <template data-hb-parts="">
            <div class="flex flex-col gap-2 pr-11 text-left">
                <h2 data-slot="dialog-title" class="t-heading">{t.s("edit-title", "Edit the parts")}</h2>
                <p data-dialog-description class="text-sm text-site-text-muted">
                    {t.s("edit-hint", "The dates stay where they are. You can change the parts until the first one opens.")}
                </p>
            </div>
            <ol class="hb-part-rows">{rows}</ol>
            <p class="text-sm text-site-danger" role="alert" data-hb-problem="" hidden=""></p>
            <div class="flex justify-end gap-2">
                {button(t.s("dialog-cancel", "Close"), Variant::Ghost, Size::Default, "close")}
                {button(t.s("save", "Save"), Variant::Primary, Size::Default, "save-parts")}
            </div>
        </template>
    }
}

pub fn read_along(address: &Address, answers: &Answers) -> Option<Drawn> {
    let Wrapped { read_along: data } = answers.found(0)?;
    let community: Coloured = answers.found(1).unwrap_or_default();
    let t = use_t("read-alongs");
    let user = use_user();
    let slug = data.community_slug.clone();
    let base = ["/c/", &segment(&slug)].concat();
    let path = [&base, "/read/", &segment(address.param("id"))].concat();
    let ended = matches!(data.status.as_str(), "cancelled" | "done");
    let status = match data.status.as_str() {
        "paused" => t.s("status-paused", "Paused"),
        "cancelled" => t.s("status-cancelled", "Cancelled. The threads already posted stay."),
        "done" => t.s("status-done", "Finished"),
        _ => t.s("status-active", "Running"),
    };
    // English here; the browser says the day in the page's language.
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let day = DAYS.get(data.weekday).copied().unwrap_or_default();
    let schedule = t.with(
        "schedule",
        "A part opens every {{weekday}} at {{time}} ({{zone}})",
        &[("weekday", &"\u{1}"), ("time", &data.time), ("zone", &data.time_zone)],
    );
    let schedule = woven(&schedule, view! { <span data-weekday=data.weekday.to_string()>{day}</span> }.into_any());
    let started = data.started_by.as_ref().map(|by| {
        view! { <span>{t.s("started-by", "Started by")} " " <bdi>{by.shown()}</bdi></span> }
    });
    let under = view! {
        <div class="hb-lede hb-lede--page">
            <h1 class="hb-title hb-title--page" dir="auto">{data.book_title.clone()}</h1>
            <p class="hb-facts">
                <span>{schedule}</span>
                <span>{status}</span>
                {started}
            </p>
        </div>
    }
    .into_any();
    let head_band =
        band(&data.community_name, community.icon.as_deref(), localized(&base), data.community_name.clone(), under);
    let paused = (data.can_manage && data.status == "paused").then(|| {
        view! {
            <div class="hb-paused" role="status">
                <p>{pause_text(data.paused_reason.as_deref())}</p>
                {button(t.s("resume", "Resume"), Variant::Primary, Size::Sm, "resume")}
            </div>
        }
    });
    let library = |page: usize| localized(&format!("/library/{}?page={page}", segment(&data.doc_slug)));
    let current = data.parts.iter().rfind(|p| p.opened).or_else(|| data.parts.first());
    let membership = user.is_some().then(|| {
        if data.me.is_some() {
            Some(button(t.s("leave", "Leave"), Variant::Ghost, Size::Default, "leave").into_any())
        } else {
            data.can_join.then(|| button(t.s("join", "Join"), Variant::Primary, Size::Default, "join").into_any())
        }
    });
    let cannot = (user.is_some() && data.me.is_none() && !data.can_join && !ended).then(|| {
        view! { <p class="hb-note">{t.s("cannot-join", "You can join once you are a member of this community and not timed out.")}</p> }
    });
    let signed_out = user.is_none().then(|| {
        let to = ["/login?callbackURL=", &segment(&path)].concat();
        view! {
            <div class="hb-none" data-slot="empty-state">
                <p class="t-heading">{t.s("signed-out-title", "Sign in to join")}</p>
                <p>{t.s("signed-out-hint", "Members of the community can join and mark the parts they have finished.")}</p>
                <a data-slot="button" data-variant="primary" data-size="default" class=Variant::Primary.class(Size::Default) href=localized(&to)>
                    {use_t("feed").s("sign-in", "Sign in")}
                </a>
            </div>
        }
    });
    let notify = data.me.as_ref().map(|me| {
        view! {
            <label class="hb-pick">
                <span id="read-along-notify-label">{t.s("notify", "Tell me when a part opens")}</span>
                <button
                    type="button"
                    role="switch"
                    class=crate::ui::history::switch_class(me.notify)
                    aria-checked=me.notify.to_string()
                    aria-labelledby="read-along-notify-label"
                    data-slot="switch"
                    data-hb="notify"
                >
                    <span aria-hidden="true" class=crate::ui::history::thumb_class(me.notify)></span>
                </button>
            </label>
        }
    });
    let current_at = current.map(|p| p.position);
    let parts = data
        .parts
        .iter()
        .map(|part| {
            let done = data.me.as_ref().is_some_and(|me| me.last_part_done >= part.position);
            let pages = t.with("pages", "Pages {{start}} to {{end}}", &[("start", &part.start_page), ("end", &part.end_page)]);
            let opening = if part.opened {
                Some(t.with("opened-on", "Opened {{date}}", &[("date", &"\u{1}")]))
            } else if ended {
                None
            } else {
                Some(t.with("opens-on", "Opens {{date}}", &[("date", &"\u{1}")]))
            };
            let opening = match opening {
                Some(said) => woven(&said, when(&part.opens_at).into_any()),
                None => t.s("not-opened", "Not opened").into_any(),
            };
            let thread = part.post_id.as_ref().filter(|_| part.opened).map(|id| {
                view! { <a class="hb-link" href=localized(&["/thread/", &segment(id)].concat())>{t.s("open-thread", "Open the discussion")}</a> }
            });
            let finish = (part.opened && data.me.is_some()).then(|| {
                let to = if done { part.position - 1 } else { part.position };
                let words = if done {
                    t.s("finished-undo", "Finished. Undo")
                } else {
                    t.s("finished", "I've finished this part")
                };
                view! {
                    <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) aria-pressed=done.to_string() data-hb="mark" data-part=to.to_string()>
                        <span data-slot="button-label" class="contents">{words}</span>
                    </button>
                }
            });
            view! {
                <li class="hb-part" data-open=part.opened.then_some("") data-done=done.then_some("") data-current=(current_at == Some(part.position) && part.opened).then_some("")>
                    <span class="hb-part__no" aria-hidden="true">{part.position}</span>
                    <div class="hb-part__body">
                        <p class="hb-part__label" dir="auto">{part.label.clone()}</p>
                        <p class="hb-part__meta">{pages.into_owned()} " · " {opening}</p>
                        {part
                            .opened
                            .then(|| {
                                view! {
                                    <div class="hb-actions">
                                        {thread}
                                        <a class="hb-link" href=library(part.start_page)>{t.s("open-library-part", "Read this part")}</a>
                                        {finish}
                                    </div>
                                }
                            })}
                    </div>
                </li>
            }
        })
        .collect_view();
    let manage = (data.can_manage && !ended).then(|| {
        view! {
            <div class="hb-actions">
                {data.editable.then(|| button(t.s("edit-parts", "Edit the parts"), Variant::Default, Size::Sm, "parts"))}
                {button(t.s("cancel", "Cancel read-along"), Variant::Ghost, Size::Sm, "stop")}
            </div>
            {data.editable.then(|| parts_form(&data.parts))}
        }
    });
    let readers = match &data.readers {
        None => view! { <p class="hb-note">{t.s("readers-members-only", "Members of the community can see who is reading.")}</p> }.into_any(),
        Some(list) if list.is_empty() => view! {
            <div class="hb-none" data-slot="empty-state">
                <p class="t-heading">{t.s("readers-empty", "No readers yet")}</p>
                <p>{t.s("readers-empty-hint", "Join to be the first.")}</p>
            </div>
        }
        .into_any(),
        Some(list) => {
            let rows = list
                .iter()
                .map(|r| {
                    let place = if r.last_part_done > 0 {
                        t.with("through-part", "Finished part {{n}}", &[("n", &r.last_part_done)]).into_owned()
                    } else {
                        t.s("not-started", "Not started").to_owned()
                    };
                    view! { <li><bdi>{r.shown()}</bdi><span>{place}</span></li> }
                })
                .collect_view();
            view! { <ul class="hb-readers">{rows}</ul> }.into_any()
        }
    };
    let heading = t
        .count("readers-heading", "Readers ({{count}})", "Readers ({{count}})", data.reader_count)
        .replace("{{count}}", &data.reader_count.to_string());
    let view = view! {
        <div
            data-api=format!("/api/communities/{}/read-alongs/{}", segment(&slug), segment(address.param("id")))
            data-say-failed=t.s("action-failed", "Could not do that. Try again.")
            data-say-joined=t.s("joined", "You joined this read-along")
            data-say-resumed=t.s("resumed", "The read-along is running again")
            data-ask-leave=t.s("leave-confirm", "Leave this read-along?")
            data-ask-leave-body=t.s("leave-confirm-hint", "Your progress is removed. You can join again later.")
            data-ask-leave-yes=t.s("leave", "Leave")
            data-ask-stop=t.s("cancel-confirm", "Cancel this read-along?")
            data-ask-stop-body=t.s("cancel-confirm-hint", "No more parts are posted. Threads already posted stay. The cancellation is logged.")
            data-ask-stop-yes=t.s("cancel", "Cancel read-along")
            data-problem-count=t.s("problem-count", "A read-along has 2 to 20 parts.")
            data-problem-label=t.s("problem-label", "Every part needs a short label.")
            data-problem-range=t.s("problem-range", "Each part needs a page range inside the book.")
            data-problem-order=t.s("problem-order", "The parts must follow each other without overlapping.")
        >
            {head_band}
            <div class="hb-read">
                <div class="hb-read__main">
                    {paused}
                    <div class="hb-actions">
                        <a data-slot="button" data-variant="default" data-size="default" class=Variant::Default.class(Size::Default) href=library(current.map_or(1, |p| p.start_page))>
                            {icon(Icon::BookOpen, "")} " " {t.s("open-library", "Open in the library")}
                        </a>
                        {membership}
                    </div>
                    {cannot}
                    {signed_out}
                    {notify}
                    <h2 class="t-heading">{t.s("parts-heading", "Parts")}</h2>
                    <ol class="hb-parts">{parts}</ol>
                    {manage}
                </div>
                <aside class="hb-read__side">
                    <h2 class="t-heading">{heading}</h2>
                    {readers}
                </aside>
            </div>
        </div>
    };
    let head = Head {
        title: [&data.book_title, " read-along — ", &data.community_name, " | RMH Studios"].concat(),
        description: ["Reading ", &data.book_title, " together in ", &data.community_name, ", a part at a time."]
            .concat(),
        path,
        ground: Some(patch::ground(community.color.as_deref(), &data.community_name)),
        ..Head::default()
    };
    let color = community.color.clone();
    let name = data.community_name.clone();
    Some(drawn(frame("read", color.as_deref(), &name, view))?.with_head(head))
}

/* ── The invite ──────────────────────────────────────────────────────────── */

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Preview {
    Invalid,
    Member { slug: String },
    Valid { community: Locked },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Locked {
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    member_count: usize,
    request_state: Option<String>,
}

pub fn invite_asks(address: &Address) -> Vec<String> {
    let of = ["/api/communities/", &segment(address.param("slug")), "/invite-preview?code="].concat();
    vec![of + &segment(address.param("code"))]
}

fn invite_head(address: &Address, ground: Option<(f64, f64)>) -> Head {
    Head {
        title: "Community invite | RMH Studios".to_owned(),
        path: ["/c/", &segment(address.param("slug")), "/invite/", &segment(address.param("code"))].concat(),
        noindex: true,
        no_canonical: true,
        no_referrer: true,
        ground,
        ..Head::default()
    }
}

/// One thing to say and one way on.
fn ticket(title: &'static str, body: Option<&'static str>, to: String, label: &'static str) -> impl IntoView {
    view! {
        <div class="hb-ticket" data-slot="empty-state">
            <span class="hb-ticket__mark" aria-hidden="true">{icon(Icon::Lock, "")}</span>
            <h1 class="hb-title hb-title--page">{title}</h1>
            {body.map(|body| view! { <p>{body}</p> })}
            <a data-slot="button" data-variant="default" data-size="default" class=Variant::Default.class(Size::Default) href=localized(&to)>
                {label}
            </a>
        </div>
    }
}

pub fn invite(address: &Address, answers: &Answers) -> Option<Drawn> {
    let preview: Preview = answers.found(0)?;
    let t = use_t("f-communities-plus");
    let code = address.param("code").to_owned();
    let (view, ground) = match preview {
        Preview::Invalid => {
            let view = ticket(
                t.s("invite-invalid-title", "This invite isn't valid"),
                Some(t.s(
                    "invite-invalid-body",
                    "It may have expired, been revoked or reached its limit. Ask for a new link.",
                )),
                "/communities".to_owned(),
                t.s("invite-browse", "Browse communities"),
            );
            (frame("invite", None, "RMH", view).into_any(), None)
        }
        Preview::Member { slug } => {
            let view = ticket(
                t.s("invite-member-title", "You're already in"),
                None,
                ["/c/", &segment(&slug)].concat(),
                t.s("invite-open", "Open the community"),
            );
            (frame("invite", None, &slug, view).into_any(), None)
        }
        Preview::Valid { community: c } => {
            let user = use_user();
            let back = [["/c/", &segment(&c.slug), "/invite/"].concat(), segment(&code)].concat();
            let sign_in = |label: &'static str, to: String, variant: Variant| {
                let href = localized(&["/login?callbackURL=", &segment(&to)].concat());
                view! { <a data-slot="button" data-variant=variant.name() data-size="default" class=variant.class(Size::Default) href=href>{label}</a> }
            };
            let pending = c.request_state.as_deref() == Some("PENDING");
            let denied = c.request_state.as_deref() == Some("DENIED");
            let ways = match user {
                None => view! {
                    {sign_in(t.s("invite-signin", "Sign in to join"), back.clone(), Variant::Primary)}
                    {sign_in(t.s("request-signin", "Sign in to request to join"), ["/c/", &segment(&c.slug)].concat(), Variant::Default)}
                }
                .into_any(),
                Some(_) => view! {
                    {button(t.s("invite-join", "Join"), Variant::Primary, Size::Default, "accept")}
                    <div data-join=c.slug.clone()>
                        <div class="hb-actions" role="status" data-pending="" hidden=!pending>
                            <span class="hb-note">{t.s("request-pending", "Request sent")}</span>
                            <button type="button" data-slot="button" data-variant="ghost" data-size="default" class=Variant::Ghost.class(Size::Default) data-act="withdraw">
                                <span data-slot="button-label" class="contents">{t.s("request-cancel", "Cancel request")}</span>
                            </button>
                        </div>
                        <div class="hb-actions" data-ask="" hidden=pending>
                            {denied.then(|| view! { <span class="hb-note">{t.s("request-denied", "Your last request wasn't approved.")}</span> })}
                            <button type="button" aria-haspopup="dialog" data-slot="button" data-variant="default" data-size="default" class=Variant::Default.class(Size::Default) data-act="ask">
                                <span data-slot="button-label" class="contents">{t.s("request-button", "Request to join")}</span>
                            </button>
                        </div>
                    </div>
                }
                .into_any(),
            };
            let art = patch::svg(&c.name);
            let mark = c.icon.clone().filter(|i| !i.is_empty()).unwrap_or_else(|| "👥".to_owned());
            let members =
                t.count("locked-members", "{{count}} member", "{{count}} members", c.member_count).into_owned();
            let ground = patch::ground(c.color.as_deref(), &c.name);
            let name = c.name.clone();
            let color = c.color.clone();
            let view = view! {
                <div
                    class="hb-invite"
                    data-communities=""
                    data-slug=c.slug.clone()
                    data-code=code
                    data-say-sent=t.s("request-sent-toast", "Request sent. A moderator will review it.")
                    data-say-cooldown=t.s("request-cooldown", "You can ask again in a few days.")
                    data-say-failed=t.s("request-error", "Couldn't send your request")
                    data-say-kept=t.s("request-cancel-error", "Couldn't cancel your request")
                    data-say-welcome=t.s("invite-joined", "Welcome in!")
                    data-say-invalid=t.s("invite-join-error", "This invite isn't valid")
                >
                    <div class="hb-quilt hb-quilt--big" aria-hidden="true">
                        {(0..4).map(|_| view! { <span inner_html=art.clone()></span> }).collect_view()}
                        <span class="hb-mark">{mark}</span>
                    </div>
                    <div class="hb-invite__words">
                        <p class="hb-facts">
                            <span>{icon(Icon::Lock, "")} {t.s("locked-badge", "Private")}</span>
                            <span>{icon(Icon::Users, "")} {members}</span>
                        </p>
                        <h1 class="hb-title hb-title--page" dir="auto">{c.name}</h1>
                        {c.description.filter(|d| !d.is_empty()).map(|d| view! { <p class="hb-about" dir="auto">{d}</p> })}
                        <p class="hb-note">{t.s("locked-explainer", "This is a private community. Its posts, members and events are only visible to members.")}</p>
                        <div class="hb-actions">{ways}</div>
                    </div>
                    {super::communities::request_form(use_t("f-communities-plus"))}
                </div>
            };
            (frame("invite", color.as_deref(), &name, view).into_any(), Some(ground))
        }
    };
    Some(drawn(view)?.with_head(invite_head(address, ground)))
}
