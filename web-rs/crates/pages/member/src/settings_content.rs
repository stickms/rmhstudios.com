//! /settings/content (`RequireAltTextSetting.tsx`, `AutoDeleteSetting.tsx`, `QuietCountsSection.tsx`,
//! `FeedControlsSettings.tsx`, `ContentWarningsSection.tsx`, `RepostMutesSection.tsx`, `MissingAltTextSection.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::settings::{self, module};
use super::settings_acts::{Act, Toggle, acts, empty, encoded, more, signed_out, unread};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AltRequired {
    require_alt_text: bool,
}

#[derive(Deserialize)]
struct AutoDelete {
    months: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quiet {
    hide_counts_on_mine: bool,
    hide_counts_in_feed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Signals {
    muted_tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Warnings {
    show_content_warnings: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Reposter {
    user_id: String,
    name: Option<String>,
    handle: Option<String>,
    since: String,
    unavailable: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reposters {
    rows: Vec<Reposter>,
    #[serde(default)]
    total: usize,
    next_cursor: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Undescribed {
    id: String,
    first_line: Option<String>,
    created_at: String,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    missing: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Described {
    rows: Vec<Undescribed>,
    total: Option<usize>,
    #[serde(default)]
    capped: bool,
    next_cursor: Option<String>,
}

/// `REPOST_MUTE_SEARCH_THRESHOLD`: a short list is read, not searched.
const SEARCHED_FROM: usize = 20;

fn reposts_path(q: Option<&str>, cursor: Option<&str>) -> String {
    href("/api/feed/repost-mutes", &[("q", q), ("cursor", cursor)])
}

pub fn asks(address: &Address) -> Vec<String> {
    // A further page of one of the two lists asks only for itself.
    if let Some(cursor) = address.query("reposts") {
        return vec![reposts_path(address.query("q"), Some(cursor))];
    }
    if let Some(after) = address.query("alts") {
        return vec![href("/api/settings/missing-alt-text", &[("after", Some(after))])];
    }
    vec![
        "/api/settings/alt-text".to_owned(),
        "/api/settings/auto-delete".to_owned(),
        "/api/settings/quiet-counts".to_owned(),
        "/api/feed/signal".to_owned(),
        "/api/settings/content-warnings".to_owned(),
        reposts_path(address.query("q"), None),
        "/api/settings/missing-alt-text".to_owned(),
    ]
}

/// A module of one setting: its name heads it, and the row says what it does and holds the control.
fn one(id: &'static str, title: &'static str, hint: impl IntoView + 'static, control: impl IntoView) -> impl IntoView {
    let told = ["desk-h-", id].concat();
    module(
        id,
        title,
        view! {
            <div class="desk-row">
                <div class="desk-row__text">
                    <span class="desk-row__hint desk-row__hint--lead" id=told>{hint}</span>
                    <span class="desk-row__said" role="status" data-said=""></span>
                </div>
                <div class="desk-row__control">{control}</div>
            </div>
        },
    )
}

fn toggled(mut toggle: Toggle, id: &str) -> impl IntoView {
    toggle.labelled = Some(["desk-m-", id].concat());
    toggle.described = Some(["desk-h-", id].concat());
    toggle.view()
}

fn alt_required(found: Option<AltRequired>) -> impl IntoView {
    let t = use_t("f-feed-plus");
    let hint = t.s(
        "alt-setting-hint",
        "Block your own posts that have an image without a description, so everything you share can be read with a screen reader.",
    );
    found.map(|f| {
        let toggle = Toggle::new("alt", "POST /api/settings/alt-text", "requireAltText", f.require_alt_text);
        one("alt", t.s("alt-setting-title", "Require alt text"), hint, toggled(toggle, "alt"))
    })
}

fn auto_delete(found: Option<AutoDelete>) -> impl IntoView {
    let t = use_t("f-posts-plus");
    found.map(|f| {
        let months = f.months;
        let options = [3usize, 6, 12, 24].map(|m| {
            let label = t.count("autodelete-option", "Older than {{n}} month", "Older than {{n}} months", m);
            let ask = t.count(
                "autodelete-confirm-title",
                "Auto-delete posts older than {{n}} month?",
                "Auto-delete posts older than {{n}} months?",
                m,
            );
            let fill = |text: &str| text.replace("{{n}}", &m.to_string());
            view! {
                <option value=m.to_string() data-ask=fill(&ask) selected=months == Some(m as u32)>{fill(&label)}</option>
            }
        });
        let some = t.with(
            "autodelete-confirm-count",
            "{{n}} of your posts are older than that. They move to your recycle bin tonight; pinned and bookmarked posts stay.",
            &[("n", &"%n")],
        );
        let none = t.s(
            "autodelete-confirm-none",
            "None of your posts are that old yet. From now on older posts move to your recycle bin; pinned and bookmarked posts stay.",
        );
        let select = view! {
            <select
                class="desk-select"
                aria-labelledby="desk-m-auto"
                aria-describedby="desk-h-auto"
                data-save="PUT /api/settings/auto-delete"
                data-field="months"
                data-type="number"
                data-was=months.map_or_else(|| "null".to_owned(), |m| m.to_string())
                data-ask-count="/api/settings/auto-delete?preview="
                data-ask-some=some.into_owned()
                data-ask-none=none
                data-ask-ok=t.s("autodelete-confirm", "Turn on")
                data-fail=t.s("autodelete-failed", "Could not save that setting")
                data-key="auto"
            >
                <option value="" selected=months.is_none()>{t.s("autodelete-off", "Off")}</option>
                {options}
            </select>
        };
        let hint = t.s(
            "autodelete-hint",
            "Move your posts to the recycle bin once they are older than the window you pick. Pinned posts, posts you bookmarked, and posts you restore are always kept.",
        );
        let hint = view! { {hint}" "<a href=localized("/trash")>{t.s("autodelete-trash", "Open recycle bin")}</a> };
        one("auto", t.s("autodelete-title", "Auto-delete old posts"), hint, select)
    })
}

fn quiet_counts(found: Option<Quiet>) -> impl IntoView {
    let t = use_t("quiet-counts");
    let Some(f) = found else {
        let words = t.s("load-failed", "Could not load this setting. Reload the page to try again.");
        return view! { {unread(words)} }.into_any();
    };
    const SAVE: &str = "PUT /api/settings/quiet-counts";
    let mine = Toggle::new("mine", SAVE, "hideCountsOnMine", f.hide_counts_on_mine);
    let feed = Toggle::new("feed", SAVE, "hideCountsInFeed", f.hide_counts_in_feed);
    view! {
        {one(
            "mine",
            t.s("hide-on-mine-title", "Hide counts on my posts"),
            t.s("hide-on-mine-hint", "Other people see your posts without like, repost, reply or view numbers. You still see them, and your insights."),
            toggled(mine, "mine"),
        )}
        {one(
            "feed",
            t.s("hide-in-feed-title", "Hide counts while browsing"),
            t.s("hide-in-feed-hint", "Leave out the numbers beside the like, repost, reply and view buttons on every post, including yours."),
            toggled(feed, "feed"),
        )}
    }
    .into_any()
}

fn tags(found: Option<Signals>) -> impl IntoView {
    let t = use_t("settings-content");
    found.map(|f| {
        let add = t.s("add-tag", "Add a hashtag");
        let chips = f
            .muted_tags
            .iter()
            .map(|tag| {
                let remove = Act {
                    at: "DELETE /api/feed/signal".to_owned(),
                    body: Some(json!({ "kind": "mute_tag", "targetId": tag })),
                    label: "\u{2715}",
                    aria: Some([t.s("remove-tag", "Remove"), " #", tag].concat()),
                    key: ["tag-", tag].concat(),
                    class: "desk-chip__x",
                    ..Act::default()
                };
                view! { <li><bdi>{["#", tag].concat()}</bdi>{remove.view()}</li> }
            })
            .collect_view();
        let body = view! {
            <form class="desk-add" data-send="POST /api/feed/signal" data-body=r#"{"kind":"mute_tag"}"# data-fail=t.s("error", "Something went wrong")>
                <input
                    class="desk-input desk-input--plain"
                    name="targetId"
                    maxlength="64"
                    aria-label=add
                    placeholder=add
                    data-tag=""
                    data-key="tag-new"
                    autocomplete="off"
                    dir="auto"
                />
                <button type="submit" class=crate::ui::button::DEFAULT>{add}</button>
                <span class="desk-row__said" role="status" data-said=""></span>
            </form>
            {if f.muted_tags.is_empty() {
                view! { <p class="desk-note">{t.s("none", "None")}</p> }.into_any()
            } else {
                view! { <ul class="desk-chips">{chips}</ul> }.into_any()
            }}
        };
        module("tags", t.s("muted-tags", "Muted hashtags"), body)
    })
}

fn warnings(found: Option<Warnings>) -> impl IntoView {
    let t = use_t("content-warnings");
    let title = t.s("setting-title", "Posts with content warnings");
    let Some(f) = found else {
        let words = t.s("load-failed", "Could not load this setting. Reload the page to try again.");
        return view! { {one("warnings", title, words, ())} }.into_any();
    };
    let showing = f.show_content_warnings;
    let select = view! {
        <select
            class="desk-select"
            aria-label=t.s("setting-label", "Content warnings")
            data-save="POST /api/settings/content-warnings"
            data-field="showContentWarnings"
            data-type="bool"
            data-was=showing.to_string()
            data-fail=t.s("save-failed", "Could not save that setting")
            data-key="warnings"
        >
            <option value="cover" selected=!showing>{t.s("option-cover", "Cover them")}</option>
            <option value="show" selected=showing>{t.s("option-show", "Show them")}</option>
        </select>
    };
    let hint = t.s(
        "setting-hint",
        "Cover them to see the reason first and choose to show each post. Show them to see every post, with the reason as a label.",
    );
    view! { {one("warnings", title, hint, select)} }.into_any()
}

fn reposts(address: &Address, found: Option<Reposters>, after: bool) -> impl IntoView + use<> {
    let t = use_t("repost-mutes");
    let q = address.query("q").map(str::to_owned);
    let total = found.as_ref().map_or(0, |f| f.total);
    let body = match found {
        None => view! { {unread(t.s("load-failed", "Could not load this list."))} }.into_any(),
        Some(found) if found.rows.is_empty() => {
            let (title, words) = if q.is_some() {
                (
                    t.s("no-matches-title", "No one matches"),
                    t.s("no-matches", "Nobody on this list matches that search."),
                )
            } else {
                (
                    t.s("empty-title", "No reposts turned off"),
                    t.s(
                        "empty",
                        "Choose \"Turn off reposts\" on a post to leave one person's reposts out of your timelines.",
                    ),
                )
            };
            view! { {empty(title, Some(words))} }.into_any()
        }
        Some(found) => {
            let next = found.next_cursor.map(|cursor| {
                let path = href("/api/rs/desk-content", &[("q", q.as_deref()), ("reposts", Some(&cursor))]);
                more(path, t.s("load-more", "Load more"))
            });
            let rows = found
                .rows
                .into_iter()
                .map(|row| {
                    let name = row
                        .name
                        .clone()
                        .filter(|n| !n.is_empty())
                        .or_else(|| row.handle.clone())
                        .unwrap_or_else(|| t.s("someone", "this member").to_owned());
                    let shown = if row.unavailable { t.s("unavailable", "Unavailable").to_owned() } else { name.clone() };
                    let date = Moment::read(&row.since).map(|m| m.day(Day::Medium)).unwrap_or_default();
                    let since = t.with("since", "Since {{date}}", &[("date", &date)]).into_owned();
                    let on = Act {
                        at: "POST /api/feed/repost-mutes".to_owned(),
                        body: Some(json!({ "targetUserId": row.user_id, "off": false })),
                        label: t.s("turn-on-action", "Turn on"),
                        aria: Some(t.with("turn-on", "Turn on reposts from {{name}}", &[("name", &shown)]).into_owned()),
                        done: Some(t.with("turned-on", "Reposts from {{name}} are back on", &[("name", &name)]).into_owned()),
                        fail: Some(t.s("error", "Could not change reposts for this member")),
                        key: ["reposts-", &row.user_id].concat(),
                        ..Act::default()
                    };
                    let to = ["/u/", row.handle.as_deref().unwrap_or(&row.user_id)].concat();
                    view! {
                        <li class="desk-item">
                            {if row.unavailable {
                                view! { <span class="desk-row__name">{shown}</span> }.into_any()
                            } else {
                                view! { <a class="desk-item__name" href=localized(&to)><bdi>{shown}</bdi></a> }.into_any()
                            }}
                            <span class="desk-item__meta">{since}</span>
                            <span class="desk-item__do">
                                {on.view()}
                                <span class="desk-row__said" role="status" data-said=""></span>
                            </span>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="desk-list">{rows}</ul>{next} }.into_any()
        }
    };
    if after {
        return view! { <div data-pages="">{body}</div> }.into_any();
    }
    let search = (total > SEARCHED_FROM || q.is_some()).then(|| {
        let label = t.s("search", "Search this list");
        view! {
            <form class="desk-add" data-part-form="" role="search">
                <input
                    class="desk-input desk-input--plain"
                    type="search"
                    name="q"
                    value=q.clone().unwrap_or_default()
                    aria-label=label
                    placeholder=t.s("search-placeholder", "Search by name or handle")
                    data-look=""
                    data-key="q"
                    autocomplete="off"
                />
            </form>
        }
    });
    let lede = t.s(
        "description",
        "Their reposts are left out of your Following and For You timelines. Their own posts, quotes and replies stay, and the reposts stay on their profile.",
    );
    view! {
        <section class="desk-module" aria-labelledby="desk-m-reposts" data-pages="">
            <h2 id="desk-m-reposts" class="desk-module__name">{t.s("title", "Reposts turned off")}</h2>
            <p class="desk-note">{lede}</p>
            {search}
            {body}
        </section>
    }
    .into_any()
}

fn undescribed(found: Option<Described>, after: bool) -> impl IntoView {
    let t = use_t("alt-text-editing");
    let found = found?;
    if found.rows.is_empty() && found.next_cursor.is_none() {
        return None;
    }
    let count = if found.capped { "99+".to_owned() } else { found.total.unwrap_or(found.rows.len()).to_string() };
    let count = t.with("count", "Posts to describe: {{n}}", &[("n", &count)]).into_owned();
    let next = found
        .next_cursor
        .map(|cursor| more(href("/api/rs/desk-content", &[("alts", Some(&cursor))]), t.s("load-more", "Load more")));
    let rows = found
        .rows
        .into_iter()
        .map(|row| {
            let line = row
                .first_line
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| t.s("untitled", "Post with images").to_owned());
            let images = row.image_urls.len();
            let date = Moment::read(&row.created_at).map(|m| m.day(Day::Medium)).unwrap_or_default();
            let missing = t
                .count("missing", "{{missing}} of {{total}} image without a description", "{{missing}} of {{total}} images without a description", images)
                .replace("{{missing}}", &row.missing.to_string())
                .replace("{{total}}", &images.to_string());
            let at = ["PUT /api/rmharks/", &encoded(&row.id), "/alt-text"].concat();
            let fields = row
                .image_urls
                .iter()
                .enumerate()
                .map(|(i, url)| {
                    let label = t
                        .with("field-label", "Description of image {{n}} of {{total}}", &[("n", &(i + 1)), ("total", &images)])
                        .into_owned();
                    view! {
                        <label class="desk-alt">
                            <img src=url.clone() alt="" width="72" height="72" loading="lazy" decoding="async" />
                            <span>{label}</span>
                            <textarea
                                class="desk-input desk-input--plain"
                                name="alt"
                                rows="2"
                                maxlength="1000"
                                placeholder=t.s("placeholder", "A golden retriever running on a beach at sunset")
                                dir="auto"
                            >
                                {row.image_alts.get(i).cloned().unwrap_or_default()}
                            </textarea>
                        </label>
                    }
                })
                .collect_view();
            view! {
                <li class="desk-item">
                    <span class="desk-row__text">
                        <span class="desk-row__name" dir="auto">{line.clone()}</span>
                        <span class="desk-item__meta">{date}" · "{missing}</span>
                    </span>
                    <details class="desk-item__more">
                        <summary
                            class="desk-summary"
                            aria-label=t.with("describe-aria", "Describe the images in: {{post}}", &[("post", &line)]).into_owned()
                        >
                            {t.s("describe", "Describe")}
                        </summary>
                        <form data-alts=at data-fail=t.s("save-failed", "Could not save the descriptions. Try again.")>
                            <p class="desk-note">
                                {t.s("help", "A description lets people who use screen readers understand the image. Say what's in it.")}
                            </p>
                            {fields}
                            <p class="desk-item__do">
                                <button type="submit" class=crate::ui::button::PRIMARY_SM>{t.s("save", "Save")}</button>
                                <span class="desk-row__said" role="status" data-said=""></span>
                            </p>
                        </form>
                    </details>
                </li>
            }
        })
        .collect_view();
    if after {
        return Some(view! { <div data-pages=""><ul class="desk-list">{rows}</ul>{next}</div> }.into_any());
    }
    let lede =
        t.s("section-description", "People who use screen readers rely on descriptions to follow your pictures.");
    Some(
        view! {
            <section class="desk-module" aria-labelledby="desk-m-alts" data-pages="">
                <h2 id="desk-m-alts" class="desk-module__name">{t.s("section-title", "Images without descriptions")}</h2>
                <p class="desk-note">{lede}</p>
                <p class="desk-note">{count}</p>
                <ul class="desk-list">{rows}</ul>
                {next}
            </section>
        }
        .into_any(),
    )
}

fn all(address: &Address, answers: &Answers) -> impl IntoView + use<> {
    if address.query("reposts").is_some() {
        return view! { {reposts(address, answers.found(0), true)} }.into_any();
    }
    if address.query("alts").is_some() {
        return view! { {undescribed(answers.found(0), true)} }.into_any();
    }
    view! {
        {alt_required(answers.found(0))}
        {auto_delete(answers.found(1))}
        {quiet_counts(answers.found(2))}
        {tags(answers.found(3))}
        {warnings(answers.found(4))}
        {reposts(address, answers.found(5), false)}
        {undescribed(answers.found(6), false)}
    }
    .into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let title = t.s("settings-content-title", "Content preferences");
    let body = match use_user() {
        None => {
            let words = t.s("settings-sign-in-rest", "to manage this section.");
            view! { {signed_out(words, "/settings/content")} }.into_any()
        }
        Some(_) => view! { {acts("/api/rs/desk-content", all(address, answers))} }.into_any(),
    };
    settings::private("/settings/content", settings::page("content", title, body))
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    drawn(all(address, answers))
}
