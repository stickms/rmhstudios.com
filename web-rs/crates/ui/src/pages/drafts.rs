//! /drafts (`drafts.tsx`, `DraftsColumn.tsx`, `TimeCapsuleList.tsx`): the shooting schedule. What goes out by itself is
//! listed by when, loose drafts wait under it, and time capsules are sealed cans. Each entry is edited where it lies.

use leptos::prelude::*;
use serde::Deserialize;

use super::office::{door, frame, signed_in};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::earnings::countdown;
use crate::calc::html::esc;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
struct Rows {
    drafts: Vec<Row>,
    scheduled: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    content: String,
    gif_url: Option<String>,
    content_warning: Option<String>,
    #[serde(default)]
    image_urls: Vec<String>,
    #[serde(default)]
    image_alts: Vec<String>,
    audience: String,
    unlock_price: Option<i64>,
    poll: Option<Poll>,
    scheduled_at: Option<String>,
    blocked_reason: Option<String>,
}

#[derive(Deserialize)]
struct Poll {
    question: Option<String>,
}

#[derive(Deserialize)]
struct Capsules {
    sealed: Vec<Capsule>,
    opened: Vec<Capsule>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Capsule {
    id: String,
    content: String,
    image_count: i64,
    has_gif: bool,
    has_poll: bool,
    open_at: String,
    post_id: Option<String>,
    post_handle: Option<String>,
}

pub(super) fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/scheduled".to_owned(), "/api/scheduled/capsules".to_owned()]
}

/// A moment the browser rewrites where the reader is; drawn here as UTC's day.
fn when(at: &str) -> impl IntoView + use<> {
    let said = Moment::read(at).map_or_else(String::new, |m| m.day(Day::Medium));
    view! { <time datetime=at.to_owned() data-local><bdi>{said}</bdi></time> }
}

fn editor(row: &Row) -> impl IntoView + use<> {
    let t = use_t("draft-edit");
    let id = |what: &str| ["de-", what, "-", &row.id].concat();
    let option = |value: &'static str, words: &'static str| {
        view! { <option value=value selected={value == row.audience}>{words}</option> }
    };
    let alts = row
        .image_urls
        .iter()
        .enumerate()
        .map(|(at, url)| {
            let label = t
                .with("field-image-alt", "Description of image {{number}}", &[("number", &(at + 1).to_string())])
                .into_owned();
            view! {
                <label class="de-alt">
                    <img src=url.clone() alt="" loading="lazy" decoding="async" width="72" height="72"/>
                    <span>{label}</span>
                    <input
                        data-slot="input"
                        name="alt"
                        maxlength="1000"
                        dir="auto"
                        value=row.image_alts.get(at).cloned().unwrap_or_default()
                    />
                </label>
            }
        })
        .collect_view();
    let mut kept = vec![];
    if row.gif_url.is_some() {
        kept.push(t.s("read-only-gif", "GIF"));
    }
    if row.poll.is_some() {
        kept.push(t.s("read-only-poll", "Poll"));
    }
    if row.unlock_price.unwrap_or(0) > 0 {
        kept.push(t.s("read-only-price", "Unlock price"));
    }
    let note = (!row.image_urls.is_empty() || !kept.is_empty()).then(|| {
        let listed = if kept.is_empty() { String::new() } else { [" (", &kept.join(", "), ")"].concat() };
        let words = t.s(
            "read-only-note",
            "Images, GIF, poll and price stay as they are. To change them, discard the draft and write it again.",
        );
        view! { <p class="of-note">{words} {listed}</p> }
    });
    view! {
        <form class="de" id=id("form") hidden data-past=t.s("error-past", "Pick a time in the future")>
            <label class="de-wide">
                <span>{t.s("field-text", "Text")}</span>
                <textarea name="content" rows="4" maxlength="280" dir="auto" inner_html=esc(&row.content)></textarea>
            </label>
            <label>
                <span>{t.s("field-time", "Publish at")}</span>
                <input type="datetime-local" name="time" data-at=row.scheduled_at.clone().unwrap_or_default()/>
                <small>{t.s("draft-note", "No time set: this stays a draft.")}</small>
            </label>
            <label>
                <span>{t.s("field-audience", "Audience")}</span>
                <select data-slot="select" name="audience">
                    {option("PUBLIC", t.s("audience-public", "Public"))}
                    {option("FOLLOWERS", t.s("audience-followers", "Followers"))}
                    {option("PRIVATE", t.s("audience-private", "Private"))}
                </select>
            </label>
            <label class="de-wide">
                <span>{t.s("field-warning", "Content warning")}</span>
                <input
                    data-slot="input"
                    name="warning"
                    maxlength="80"
                    dir="auto"
                    value=row.content_warning.clone().unwrap_or_default()
                    placeholder=t.s("warning-placeholder", "Optional reason")
                />
            </label>
            {alts}
            {note}
            <p class="of-said de-wide" role="alert" data-said></p>
            <span class="de-run de-wide">
                <button
                    type="submit"
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                >
                    {t.s("save", "Save")}
                </button>
                <button type="button" data-slot="button" class=Variant::Default.class(Size::Default) data-cancel>
                    {t.s("cancel", "Cancel")}
                </button>
            </span>
        </form>
    }
}

fn entry(row: Row) -> impl IntoView + use<> {
    let t = use_t("feed");
    let audience = use_t("draft-edit");
    let seen_by = match row.audience.as_str() {
        "FOLLOWERS" => audience.s("audience-followers", "Followers"),
        "PRIVATE" => audience.s("audience-private", "Private"),
        _ => audience.s("audience-public", "Public"),
    };
    let question = row.poll.as_ref().and_then(|p| p.question.clone()).filter(|q| !q.is_empty());
    let form = editor(&row);
    let controls = ["de-form-", &row.id].concat();
    let images = row.image_urls.len();
    view! {
        <li class="sc-entry" data-id=row.id>
            <p class="sc-when">
                {match &row.scheduled_at {
                    Some(at) => when(at).into_any(),
                    None => view! { <span>{use_t("draft-edit").s("no-time", "No time set")}</span> }.into_any(),
                }}
            </p>
            <div class="sc-what">
                <p class="sc-text" dir="auto">
                    {if row.content.is_empty() {
                        view! { <em>{t.s("no-text", "(no text)")}</em> }.into_any()
                    } else {
                        row.content.into_any()
                    }}
                </p>
                <p class="sc-meta">
                    <span>{seen_by}</span>
                    {question.map(|q| view! { <span dir="auto">{use_t("draft-edit").s("read-only-poll", "Poll")} ": " {q}</span> })}
                    {(images > 0)
                        .then(|| {
                            let n = images.to_string();
                            view! {
                                <span dir="auto">
                                    {use_t("f-posts-plus")
                                        .with("capsule-images", "{{n}} image(s)", &[("n", &n)])
                                        .into_owned()}
                                </span>
                            }
                        })}
                    {row.gif_url.is_some().then(|| view! { <span>"GIF"</span> })}
                    {row
                        .unlock_price
                        .filter(|p| *p > 0)
                        .map(|p| {
                            view! {
                                <span>
                                    {use_t("draft-edit").s("read-only-price", "Unlock price")} ": "
                                    <bdi>{p}</bdi>
                                </span>
                            }
                        })}
                </p>
                {row.blocked_reason.map(|why| view! { <p class="sc-blocked" dir="auto">{why}</p> })}
            </div>
            <span class="sc-do">
                <button
                    type="button"
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    data-publish
                >
                    {t.s("post-now", "Post now")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    class=Variant::Default.class(Size::Default)
                    data-edit
                    aria-expanded="false"
                    aria-controls=controls
                >
                    {use_t("draft-edit").s("edit", "Edit")}
                </button>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="danger"
                    class=Variant::Danger.class(Size::Default)
                    data-discard
                >
                    {t.s("discard", "Discard")}
                </button>
            </span>
            {form}
        </li>
    }
}

fn section(id: &'static str, title: &'static str, rows: Vec<Row>) -> Option<impl IntoView + use<>> {
    (!rows.is_empty()).then(|| {
        view! {
            <section class="sc-part" aria-labelledby=id>
                <h2 id=id>{title}</h2>
                <ol>{rows.into_iter().map(entry).collect_view()}</ol>
            </section>
        }
    })
}

fn cans(capsules: Capsules, now: i64) -> Option<impl IntoView + use<>> {
    let t = use_t("f-posts-plus");
    let any = !capsules.sealed.is_empty() || !capsules.opened.is_empty();
    let said = |c: &Capsule| {
        if !c.content.is_empty() {
            return c.content.clone();
        }
        let mut extras = vec![];
        if c.image_count > 0 {
            let n = c.image_count.to_string();
            extras.push(t.with("capsule-images", "{{n}} image(s)", &[("n", &n)]).into_owned());
        }
        if c.has_gif {
            extras.push(t.s("capsule-gif", "GIF").to_owned());
        }
        if c.has_poll {
            extras.push(t.s("capsule-poll", "Poll").to_owned());
        }
        extras.join(" · ")
    };
    let sealed = capsules
        .sealed
        .iter()
        .map(|c| {
            let at = Moment::read(&c.open_at).map_or(now, |m| m.ms());
            // The browser writes the date in the reader's zone into the same line.
            let line = t.s("capsule-opens", "Opens {{date}} · in {{countdown}}").to_owned();
            let drawn = line
                .replace("{{date}}", &Moment::from_ms(at).day(Day::Medium))
                .replace("{{countdown}}", &countdown(at - now));
            view! {
                <li class="sc-can" data-id=c.id.clone()>
                    <p dir="auto">{said(c)}</p>
                    <p class="sc-meta" data-opens=c.open_at.clone() data-line=line dir="auto">{drawn}</p>
                    <button
                        type="button"
                        data-slot="button"
                        class=Variant::Default.class(Size::Default)
                        data-unseal
                    >
                        {t.s("capsule-cancel", "Cancel capsule")}
                    </button>
                </li>
            }
        })
        .collect_view();
    let opened = capsules
        .opened
        .iter()
        .map(|c| {
            let line = t.s("capsule-opened", "Opened {{date}}");
            let date = Moment::read(&c.open_at).map_or_else(String::new, |m| m.day(Day::Medium));
            let post = c
                .post_id
                .as_ref()
                .zip(c.post_handle.as_ref())
                .map(|(post, who)| localized(&["/u/", &segment(who), "/post/", &segment(post)].concat()));
            view! {
                <li class="sc-can" data-opened>
                    <p dir="auto">{said(c)}</p>
                    <p class="sc-meta">
                        <span dir="auto">{line.replace("{{date}}", &date)}</span>
                        {post.map(|href| view! { <a href=href>{t.s("capsule-view-post", "View post")}</a> })}
                    </p>
                </li>
            }
        })
        .collect_view();
    any.then(|| {
        view! {
            <section
                class="sc-part sc-cans"
                aria-labelledby="sc-capsules"
                data-ask=t.s("capsule-cancel-title", "Cancel this time capsule?")
                data-ask-said=t.s("capsule-cancel-desc", "It will be discarded and will not post.")
                data-ask-yes=t.s("capsule-cancel-confirm", "Discard capsule")
            >
                <h2 id="sc-capsules">{t.s("capsules-title", "Time capsules")}</h2>
                <ul>{sealed} {opened}</ul>
            </section>
        }
    })
}

fn schedule(rows: Rows, capsules: Capsules) -> AnyView {
    let t = use_t("feed");
    let empty = rows.drafts.is_empty() && rows.scheduled.is_empty();
    view! {
        {empty
            .then(|| {
                view! {
                    <div class="of-none sc-none">
                        <h2>{t.s("drafts-empty-title", "No drafts yet")}</h2>
                        <p>
                            {t.s(
                                "drafts-empty-line",
                                "Choose “Save as draft” or “Schedule” in the composer, and the post waits here.",
                            )}
                        </p>
                        {super::office::button(localized("/"), Variant::Primary, t.s("drafts-empty-write", "Write a post"))}
                    </div>
                }
            })}
        {section("sc-scheduled", t.s("section-scheduled", "Scheduled"), rows.scheduled)}
        {section("sc-drafts", t.s("section-drafts", "Drafts"), rows.drafts)}
        {cans(capsules, super::create::now_ms())}
    }
    .into_any()
}

fn lists(answers: &Answers) -> Option<AnyView> {
    Some(schedule(answers.found(0)?, answers.found(1)?))
}

pub(super) fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(lists(answers)?)
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let title = use_t("feed").s("drafts-and-scheduled", "Drafts & Scheduled");
    let body = if !signed_in() {
        door(
            "/drafts",
            use_t("site").s("sign-in-to-manage-drafts", "Sign in to manage drafts"),
            None,
            use_t("common").s("sign-in", "Sign in"),
        )
    } else {
        let inside = if early() {
            view! { <Waiting count=3 class="sc-part" height="8rem"/> }.into_any()
        } else {
            lists(answers)?
        };
        view! {
            <div data-office="/api/rs/drafts">
                <div class="sc-board">{inside}</div>
                <p class="of-said" role="status" data-board-said></p>
            </div>
        }
        .into_any()
    };
    let head = Head {
        title: "Drafts | RMH Studios".to_owned(),
        description: "Drafts, scheduled posts and time capsules you have written and not published yet.".to_owned(),
        path: "/drafts".to_owned(),
        ..Head::default()
    };
    Some(drawn(frame("sc-page", title, None, None, body))?.with_head(head))
}
