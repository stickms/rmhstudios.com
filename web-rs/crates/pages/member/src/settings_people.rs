//! /settings/blocked, /settings/feedback, /settings/game-assists and /settings/replays (`components/settings/`,
//! `components/feedback/MyFeedbackList.tsx`, `components/replays/ReplayLibrary.tsx`).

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
use crate::titles;
use crate::viewer::use_user;

fn day(at: &str) -> String {
    Moment::read(at).map(|m| m.day(Day::Medium)).unwrap_or_default()
}

/* ── Blocked and muted ───────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Person {
    user_id: String,
    deleted: bool,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    since: String,
    expires_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Counts {
    blocked: usize,
    muted: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct People {
    items: Vec<Person>,
    next_cursor: Option<String>,
    counts: Counts,
}

fn tab(address: &Address) -> &'static str {
    if address.query("tab") == Some("muted") { "muted" } else { "blocked" }
}

pub fn blocked_asks(address: &Address) -> Vec<String> {
    let query = [("tab", Some(tab(address))), ("q", address.query("q")), ("after", address.query("after"))];
    vec![href("/api/settings/blocked", &query)]
}

fn person(row: Person, muted: bool) -> impl IntoView {
    let t = use_t("blocked-muted");
    let timed = use_t("timed-mutes");
    let name = if row.deleted {
        t.s("deleted-account", "Deleted account").to_owned()
    } else {
        row.name.clone().or_else(|| row.handle.clone()).unwrap_or_default()
    };
    let handle = row.handle.clone().filter(|h| !h.is_empty() && !row.deleted);
    let to = ["/u/", handle.as_deref().unwrap_or(&row.user_id)].concat();
    let date = day(&row.since);
    let since = if muted {
        t.with("muted-since", "Muted {{date}}", &[("date", &date)])
    } else {
        t.with("blocked-since", "Blocked {{date}}", &[("date", &date)])
    };
    let until = muted.then(|| match &row.expires_at {
        Some(at) => timed.with("until", "until {{date}}", &[("date", &day(at))]).into_owned(),
        None => timed.s("until-unmute", "until you unmute").to_owned(),
    });
    let face = row.image.clone().filter(|_| !row.deleted);
    let initial: String = name.chars().take(1).collect::<String>().to_uppercase();
    let who = view! {
        <span class="desk-face" aria-hidden="true">
            {match face {
                Some(src) => view! { <img src=src alt="" width="40" height="40" loading="lazy" decoding="async" /> }.into_any(),
                None => initial.into_any(),
            }}
        </span>
        <span class="desk-row__text">
            <span class="desk-row__name"><bdi>{name.clone()}</bdi></span>
            {handle.map(|h| view! { <span class="desk-row__hint"><bdi dir="ltr">{format!("@{h}")}</bdi></span> })}
        </span>
    };
    let extend = (muted && !row.deleted).then(|| {
        let label = timed.with("extend-aria", "Change how long {{name}} is muted", &[("name", &name)]).into_owned();
        let choices = [
            ("day", timed.s("mute-day", "Mute for 24 hours")),
            ("week", timed.s("mute-week", "Mute for 7 days")),
            ("month", timed.s("mute-month", "Mute for 30 days")),
            ("forever", timed.s("mute-forever", "Mute until I unmute")),
        ];
        let body = json!({ "targetUserId": row.user_id, "mute": true }).to_string();
        view! {
            <select
                class="desk-select"
                aria-label=label
                data-save="POST /api/moderation/mute"
                data-field="duration"
                data-body=body
                data-redraw=""
                data-key=["extend-", &row.user_id].concat()
                data-fail=timed.s("extend-failed", "Couldn't change the mute. Try again.")
            >
                <option value="">{timed.s("extend", "Extend")}</option>
                {choices.map(|(value, label)| view! { <option value=value>{label}</option> })}
            </select>
        }
    });
    let act = if muted {
        Act {
            at: "POST /api/moderation/mute".to_owned(),
            body: Some(json!({ "targetUserId": row.user_id, "mute": false })),
            label: t.s("unmute", "Unmute"),
            aria: Some(t.with("unmute-aria", "Unmute {{name}}", &[("name", &name)]).into_owned()),
            done: Some(t.with("unmuted", "{{name}} unmuted.", &[("name", &name)]).into_owned()),
            fail: Some(t.s("unmute-failed", "Couldn't unmute. Try again.")),
            undo: Some((
                "POST /api/moderation/mute",
                json!({ "targetUserId": row.user_id, "mute": true }),
                t.s("undo-failed", "Couldn't undo. Mute them again from a post."),
            )),
            key: ["act-", &row.user_id].concat(),
            ..Act::default()
        }
    } else {
        Act {
            at: "POST /api/moderation/block".to_owned(),
            body: Some(json!({ "targetUserId": row.user_id, "block": false })),
            label: t.s("unblock", "Unblock"),
            aria: Some(t.with("unblock-aria", "Unblock {{name}}", &[("name", &name)]).into_owned()),
            ask: Some((
                t.with("unblock-title", "Unblock {{name}}?", &[("name", &name)]).into_owned(),
                Some(t.s("unblock-description", "They will be able to follow and message you again.").to_owned()),
                t.s("unblock", "Unblock"),
            )),
            done: Some(t.with("unblocked", "{{name}} unblocked.", &[("name", &name)]).into_owned()),
            fail: Some(t.s("unblock-failed", "Couldn't unblock. Try again.")),
            key: ["act-", &row.user_id].concat(),
            ..Act::default()
        }
    };
    view! {
        <li class="desk-item">
            {if row.deleted {
                view! { <div class="desk-who">{who}</div> }.into_any()
            } else {
                view! { <a class="desk-who" href=localized(&to)>{who}</a> }.into_any()
            }}
            <span class="desk-item__meta">{since}{until.map(|until| view! { " · " {until} })}</span>
            <span class="desk-item__do">
                {extend}
                {act.view()}
                <span class="desk-row__said" role="status" data-said=""></span>
            </span>
        </li>
    }
}

fn people(address: &Address, answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("blocked-muted");
    let tab = tab(address);
    let muted = tab == "muted";
    let q = address.query("q").map(str::to_owned);
    let after = address.query("after").is_some();
    let found = answers.found::<People>(0);
    let counts = found.as_ref().map(|p| (p.counts.blocked, p.counts.muted));
    let tabs = [("blocked", t.s("tab-blocked", "Blocked")), ("muted", t.s("tab-muted", "Muted"))].map(|(id, label)| {
        let count = counts.map(|(blocked, muted)| if id == "muted" { muted } else { blocked });
        let to = if id == "muted" { "/settings/blocked?tab=muted" } else { "/settings/blocked" };
        view! {
            <a class="desk-tab" href=localized(to) aria-current=(id == tab).then_some("page")>
                {label}
                {count.map(|n| view! { <span class="desk-tab__count">{n}</span> })}
            </a>
        }
    });
    let live = counts.map(|(blocked, mutes)| {
        let n = if muted { mutes } else { blocked };
        t.count("count-live", "{{count}} person in this list", "{{count}} people in this list", n)
    });
    let search_label = t.s("search-label", "Search by name or handle");
    let list = match found {
        None => view! { {unread(t.s("error-title", "Could not load the list."))} }.into_any(),
        Some(page) if page.items.is_empty() => {
            let (title, words) = if q.is_some() {
                (
                    t.s("no-match-title", "No one matches."),
                    t.s("no-match-description", "Try a different name or handle."),
                )
            } else if muted {
                (
                    t.s("empty-muted-title", "You have not muted anyone."),
                    t.s(
                        "empty-muted-description",
                        "To mute someone, open the menu on one of their posts and choose Mute.",
                    ),
                )
            } else {
                (
                    t.s("empty-blocked-title", "You have not blocked anyone."),
                    t.s(
                        "empty-blocked-description",
                        "To block someone, open the menu on one of their posts and choose Block.",
                    ),
                )
            };
            view! { {empty(title, Some(words))} }.into_any()
        }
        Some(page) => {
            let next = page.next_cursor.map(|cursor| {
                let query = [("tab", Some(tab)), ("q", q.as_deref()), ("after", Some(cursor.as_str()))];
                more(href("/api/rs/desk-blocked", &query), use_t("settings-content").s("trash-load-more", "Load more"))
            });
            view! {
                <ul class="desk-list">{page.items.into_iter().map(|row| person(row, muted)).collect_view()}</ul>
                {next}
            }
            .into_any()
        }
    };
    if after {
        return view! { <div data-pages="">{list}</div> }.into_any();
    }
    view! {
        <nav class="desk-tabs" aria-label=t.s("tabs-label", "Blocked and muted accounts")>{tabs}</nav>
        <form class="desk-find" data-part-form="" method="get" role="search">
            {muted.then(|| view! { <input type="hidden" name="tab" value="muted" data-keep="tab=muted" /> })}
            <input
                class="desk-input desk-input--plain"
                type="search"
                name="q"
                maxlength="100"
                value=q.clone().unwrap_or_default()
                aria-label=search_label
                placeholder=search_label
                data-look=""
                data-key="q"
                autocomplete="off"
            />
        </form>
        <p class="sr-only" role="status">{live}</p>
        <div class="desk-module" data-pages="">{list}</div>
    }
    .into_any()
}

fn blocked_body(address: &Address, answers: &Answers) -> impl IntoView + use<> {
    match use_user() {
        None => view! {
            {signed_out(use_t("blocked-muted").s("signed-out", "Sign in to see who you blocked or muted."), "/settings/blocked")}
        }
        .into_any(),
        Some(_) => view! { {acts("/api/rs/desk-blocked", people(address, answers))} }.into_any(),
    }
}

pub fn blocked(address: &Address, answers: &Answers) -> Option<Drawn> {
    let title = use_t("blocked-muted").s("page-title", "Blocked and muted");
    let body = blocked_body(address, answers);
    settings::private("/settings/blocked", settings::page("blocked", title, body))
}

pub fn blocked_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    drawn(people(address, answers))
}

/* ── Your feedback ───────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Report {
    category: String,
    message: String,
    status: String,
    outcome: Option<String>,
    reply: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
struct Reports {
    rows: Vec<Report>,
}

pub fn feedback_asks(_: &Address) -> Vec<String> {
    vec!["/api/feedback/mine".to_owned()]
}

fn category(id: &str) -> String {
    let t = use_t("feedback-inbox");
    match id {
        "bug" => t.s("category-bug", "Bug"),
        "accessibility" => t.s("category-accessibility", "Accessibility"),
        "feature" => t.s("category-feature", "Idea"),
        "general" => t.s("category-general", "General"),
        "other" => t.s("category-other", "Other"),
        _ => return id.to_owned(),
    }
    .to_owned()
}

fn status(id: &str) -> String {
    let t = use_t("feedback-inbox");
    match id {
        "new" => t.s("status-new", "New"),
        "in_progress" => t.s("status-in-progress", "In progress"),
        "closed" => t.s("status-closed", "Closed"),
        _ => return id.to_owned(),
    }
    .to_owned()
}

fn outcome(id: &str) -> String {
    let t = use_t("feedback-inbox");
    match id {
        "fixed" => t.s("outcome-fixed", "Fixed"),
        "wont_fix" => t.s("outcome-wont-fix", "Will not fix"),
        "duplicate" => t.s("outcome-duplicate", "Duplicate"),
        "not_reproducible" => t.s("outcome-not-reproducible", "Could not reproduce"),
        "answered" => t.s("outcome-answered", "Answered"),
        _ => return id.to_owned(),
    }
    .to_owned()
}

fn reports(answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("feedback-inbox");
    let send = view! {
        <button type="button" class=crate::ui::button::DEFAULT data-desk-feedback="">
            {t.s("send-feedback", "Send feedback")}
        </button>
    };
    let list = match answers.found::<Reports>(0) {
        None => {
            view! { {unread(t.s("mine-error", "Could not load your feedback. Try again in a moment."))} }.into_any()
        }
        Some(found) if found.rows.is_empty() => {
            let title = t.s("mine-empty-title", "You have not sent any feedback");
            let words = t.s("mine-empty-description", "Found a bug or hit a barrier? Tell us and we will answer here.");
            view! { <div class="desk-module">{empty(title, Some(words))}</div> }.into_any()
        }
        Some(found) => {
            let rows = found
                .rows
                .into_iter()
                .map(|r| {
                    let closed = r.status == "closed";
                    let how = r.outcome.as_deref().filter(|_| closed).map(outcome);
                    view! {
                        <li class="desk-item">
                            <span class="desk-item__meta">{category(&r.category)}" · "{day(&r.created_at)}</span>
                            <span class="desk-item__text" dir="auto">{r.message}</span>
                            <span class="desk-item__meta">
                                <b>{status(&r.status)}</b>
                                {how.map(|how| view! { " · " {how} })}
                            </span>
                            {r.reply.filter(|reply| !reply.is_empty()).map(|reply| {
                                view! {
                                    <span class="desk-item__reply">
                                        <b>{t.s("mine-reply", "Our reply")}</b>
                                        <span dir="auto">{reply}</span>
                                    </span>
                                }
                            })}
                        </li>
                    }
                })
                .collect_view();
            view! { <div class="desk-module"><ul class="desk-list">{rows}</ul></div> }.into_any()
        }
    };
    view! { {list}<p class="desk-after">{send}</p> }
}

pub fn feedback(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feedback-inbox");
    let body = match use_user() {
        None => view! { {signed_out(t.s("mine-signed-out", "Sign in to see your feedback."), "/settings/feedback")} }
            .into_any(),
        Some(_) => view! { {reports(answers)} }.into_any(),
    };
    settings::private("/settings/feedback", settings::page("feedback", t.s("mine-title", "Your feedback"), body))
}

/* ── Game assists ────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Assists {
    hold_to_press: bool,
    speed_floor: Option<f64>,
    calm_visuals: bool,
    color_safe: bool,
    no_timed_input: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssistView {
    assists: Assists,
    honoured_by: Vec<String>,
}

pub fn assists_asks(_: &Address) -> Vec<String> {
    vec!["/api/settings/game-assists".to_owned()]
}

const ASSISTS: &str = "POST /api/settings/game-assists";

fn assist_row(field: &'static str, name: &'static str, hint: &'static str, on: bool) -> impl IntoView {
    let (named, told) = (["desk-n-", field].concat(), ["desk-h-", field].concat());
    let mut toggle = Toggle::new(field, ASSISTS, field, on);
    toggle.labelled = Some(named.clone());
    toggle.described = Some(told.clone());
    view! {
        <div class="desk-row">
            <div class="desk-row__text">
                <span class="desk-row__name" id=named>{name}</span>
                <span class="desk-row__hint" id=told>{hint}</span>
                <span class="desk-row__said" role="status" data-said=""></span>
            </div>
            <div class="desk-row__control">{toggle.view()}</div>
        </div>
    }
}

fn assists_of(found: AssistView) -> impl IntoView {
    let t = use_t("game-assists");
    let a = found.assists;
    // Whole steps of five, from half speed.
    let percent = ((a.speed_floor.unwrap_or(1.0) * 100.0).round() as i64).clamp(50, 100).to_string();
    let was = a.speed_floor.unwrap_or(1.0).to_string();
    let titles: Vec<String> =
        found.honoured_by.iter().map(|id| titles::title_of(id).map_or_else(|| id.clone(), str::to_owned)).collect();
    let lede = t.s(
        "lede",
        "Assisted runs are kept off the public boards but still count for progress, quests and coins. A run is assisted from the moment it starts, so switching these off mid-run does not put it on a board.",
    );
    let rows = view! {
        <p class="desk-note">{lede}</p>
        {assist_row(
            "calmVisuals",
            t.s("calm-name", "Calm visuals"),
            t.s("calm-hint", "No flashing, strobing or screen shake. Full-screen colour changes stay steady."),
            a.calm_visuals,
        )}
        {assist_row(
            "colorSafe",
            t.s("color-name", "Colour-safe markers"),
            t.s("color-hint", "Adds an outline, a shape or a letter wherever a game uses colour alone to tell things apart."),
            a.color_safe,
        )}
        {assist_row(
            "holdToPress",
            t.s("hold-name", "Hold to press"),
            t.s("hold-hint", "Holding a key or button repeats the action, so you do not have to press it again and again."),
            a.hold_to_press,
        )}
        {assist_row(
            "noTimedInput",
            t.s("untimed-name", "No timed input"),
            t.s("untimed-hint", "Removes or extends reaction-time windows and timers. You decide when to go on."),
            a.no_timed_input,
        )}
        <div class="desk-row">
            <div class="desk-row__text">
                <label class="desk-row__name" for="desk-speed">{t.s("speed-name", "Slowest game speed")}</label>
                <span class="desk-row__hint" id="desk-h-speed">
                    {t.s("speed-hint", "Slows the game clock. 100% is normal speed; 50% is half speed.")}
                </span>
                <span class="desk-row__said" role="status" data-said=""></span>
            </div>
            <div class="desk-row__control">
                <input
                    class="desk-range"
                    id="desk-speed"
                    type="range"
                    min="50"
                    max="100"
                    step="5"
                    value=percent.clone()
                    aria-describedby="desk-h-speed"
                    data-save=ASSISTS
                    data-field="speedFloor"
                    data-type="percent"
                    data-was=was
                    data-key="speedFloor"
                />
                <output class="desk-state" for="desk-speed">{format!("{percent}%")}</output>
            </div>
        </div>
    };
    view! {
        {module("assists", t.s("section-title", "Assists"), rows)}
        <section class="desk-module" aria-labelledby="desk-m-honoured">
            <h2 id="desk-m-honoured" class="desk-module__name">{t.s("games-title", "Games that honour these")}</h2>
            {if titles.is_empty() {
                view! { <p class="desk-note">{t.s("games-none", "No game honours these settings yet.")}</p> }.into_any()
            } else {
                view! {
                    <ul class="desk-chips">{titles.into_iter().map(|title| view! { <li><bdi>{title}</bdi></li> }).collect_view()}</ul>
                }
                .into_any()
            }}
            <p class="desk-note">{t.s("games-note", "Other games play as usual and their runs stay ranked.")}</p>
        </section>
    }
}

pub fn assists(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("game-assists");
    let body = match use_user() {
        None => {
            view! { {signed_out(t.s("signed-out", "Sign in to set your game assists."), "/settings/game-assists")} }
                .into_any()
        }
        Some(_) => match answers.found::<AssistView>(0) {
            None => {
                view! { {unread(t.s("load-failed", "Could not load your assists. Reload the page to try again."))} }
                    .into_any()
            }
            Some(found) => view! { {acts("", assists_of(found))} }.into_any(),
        },
    };
    settings::private("/settings/game-assists", settings::page("game-assists", t.s("page-title", "Game assists"), body))
}

/* ── Replays ─────────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Replay {
    id: String,
    game: String,
    score: Option<f64>,
    duration_ms: f64,
    visibility: String,
    kind: String,
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replays {
    items: Vec<Replay>,
    next_cursor: Option<String>,
    #[serde(default)]
    games: Vec<String>,
}

pub fn replays_asks(address: &Address) -> Vec<String> {
    vec![href("/api/replays/mine", &[("game", address.query("game")), ("cursor", address.query("cursor"))])]
}

/// The few replayable games the catalog does not list (`REPLAY_GAME_TITLES`).
fn game_title(id: &str) -> String {
    let own = match id {
        "lights-out" => Some("Lights Out"),
        "slice-it" => Some("Slice It!"),
        "daily-puzzle" => Some("Daily Puzzles"),
        "neon-driftway" => Some("Neon Driftway"),
        _ => None,
    };
    titles::title_of(id).or(own).map_or_else(|| id.to_owned(), str::to_owned)
}

/// `formatDurationMs`.
fn length(ms: f64) -> String {
    let total = (ms / 1000.0).round() as i64;
    let (m, s) = (total / 60, total % 60);
    if m > 0 { format!("{m}m {s}s") } else { format!("{s}s") }
}

fn replay(row: Replay) -> impl IntoView {
    let t = use_t("replay-library");
    let game = game_title(&row.game);
    let score = row.score.map(|n| crate::calc::store::coins(crate::i18n::Locale::current().code, n as i64));
    let name = match &score {
        None => t.with("row-name-unscored", "{{game}}, unscored", &[("game", &game)]),
        Some(score) => t.with("row-name", "{{game}}, score {{score}}", &[("game", &game), ("score", score)]),
    }
    .into_owned();
    let mut facts = vec![match &score {
        None => t.s("unscored", "Unscored").to_owned(),
        Some(score) => t.with("score", "Score {{score}}", &[("score", score)]).into_owned(),
    }];
    facts.push(length(row.duration_ms));
    facts.push(day(&row.created_at));
    if row.visibility == "unlisted" {
        facts.push(t.s("unlisted", "Unlisted").to_owned());
    }
    match row.kind.as_str() {
        "ghost" => facts.push(t.s("marker-ghost", "Ghost").to_owned()),
        "speedrun" => facts.push(t.s("marker-speedrun", "Speedrun proof").to_owned()),
        _ => {}
    }
    let id = encoded(&row.id);
    let at = ["/api/replays/", &id].concat();
    // What a kind allows (`allowedActions`): a speedrun's proof neither, a ghost only deleting.
    let may_show = row.kind == "run";
    let may_delete = row.kind != "speedrun";
    let mut toggle =
        Toggle::new(["public-", &id].concat(), ["PATCH ", &at].concat(), "visibility", row.visibility == "public");
    toggle.as_words = Some(("public", "unlisted"));
    toggle.label = Some(t.with("visibility-aria", "Public: replay of {{name}}", &[("name", &name)]).into_owned());
    let delete = Act {
        at: ["DELETE ", &at].concat(),
        label: t.s("delete", "Delete"),
        aria: Some(t.with("delete-aria", "Delete replay of {{name}}", &[("name", &name)]).into_owned()),
        ask: Some((
            t.s("delete-title", "Delete this replay?").to_owned(),
            Some(
                t.s(
                    "delete-description",
                    "The replay is removed for good. Anyone with its link will no longer be able to watch it.",
                )
                .to_owned(),
            ),
            t.s("delete", "Delete"),
        )),
        fail: Some(t.s("delete-failed", "Could not delete the replay.")),
        key: ["delete-", &id].concat(),
        disabled: !may_delete,
        ..Act::default()
    };
    let view_label = t.with("view-aria", "Watch replay of {{name}}", &[("name", &name)]).into_owned();
    let public = t.s("public", "Public");
    view! {
        <li class="desk-item">
            <a class="desk-item__name" href=localized(&["/replays/", &id].concat()) aria-label=view_label><bdi>{game}</bdi></a>
            <span class="desk-item__meta">{facts.join(" · ")}</span>
            <span class="desk-item__do">
                <span class="desk-item__word" aria-hidden="true">{public}</span>
                {if may_show {
                    toggle
                        .view()
                        .into_any()
                } else {
                    let off = use_t("feed").s("settings-switch-off", "Off");
                    view! { <span class="desk-state">{off}</span> }.into_any()
                }}
                {delete.view()}
                <span class="desk-row__said" role="status" data-said=""></span>
            </span>
            {match row.kind.as_str() {
                "speedrun" => Some(view! {
                    <span class="desk-item__meta">
                        {t.s("lock-speedrun", "This replay is the proof for a speedrun entry, so it cannot be deleted or unlisted.")}
                        " "
                        <a href=localized("/compete?tab=speedruns")>{t.s("lock-speedrun-link", "See speedruns")}</a>
                    </span>
                }.into_any()),
                "ghost" => Some(view! {
                    <span class="desk-item__meta">{t.s("lock-ghost", "A race ghost is always unlisted.")}</span>
                }.into_any()),
                _ => None,
            }}
        </li>
    }
}

fn replays_of(address: &Address, answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("replay-library");
    let game = address.query("game").map(str::to_owned);
    let after = address.query("cursor").is_some();
    let found = answers.found::<Replays>(0);
    let filter = found.as_ref().filter(|f| f.games.len() > 1 || game.is_some()).map(|f| {
        let options = f
            .games
            .iter()
            .map(|id| {
                let chosen = game.as_deref() == Some(id.as_str());
                view! { <option value=id.clone() selected=chosen>{game_title(id)}</option> }
            })
            .collect_view();
        view! {
            <form class="desk-find" data-part-form="" method="get">
                <select class="desk-select" name="game" aria-label=t.s("filter-aria", "Show replays of") data-look="" data-key="game">
                    <option value="">{t.s("filter-all", "All games")}</option>
                    {options}
                </select>
            </form>
        }
    });
    let list = match found {
        None => view! { {unread(t.s("error-title", "Could not load your replays."))} }.into_any(),
        Some(page) if page.items.is_empty() => {
            let words = t.s("empty-description", "Finish a run in a game that records replays and choose Save replay.");
            view! { {empty(t.s("empty-title", "No saved replays yet."), Some(words))} }.into_any()
        }
        Some(page) => {
            let next = page.next_cursor.map(|cursor| {
                let query = [("game", game.as_deref()), ("cursor", Some(cursor.as_str()))];
                more(href("/api/rs/desk-replays", &query), t.s("load-more", "Load more"))
            });
            view! { <ul class="desk-list">{page.items.into_iter().map(replay).collect_view()}</ul>{next} }.into_any()
        }
    };
    if after {
        return view! { <div data-pages="">{list}</div> }.into_any();
    }
    let note = t.s("description", "Public replays appear on their game’s page. An unlisted replay opens only for you.");
    view! {
        {filter}
        <section class="desk-module" aria-labelledby="desk-m-replays" data-pages="">
            <h2 id="desk-m-replays" class="desk-module__name">{t.s("title", "Your replays")}</h2>
            <p class="desk-note">{note}</p>
            {list}
        </section>
    }
    .into_any()
}

pub fn replays(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("replay-library");
    let body = match use_user() {
        None => {
            view! { {signed_out(t.s("signed-out", "Sign in to manage your replays."), "/settings/replays")} }.into_any()
        }
        Some(_) => view! { {acts("/api/rs/desk-replays", replays_of(address, answers))} }.into_any(),
    };
    settings::private("/settings/replays", settings::page("replays", t.s("page-title", "Replays"), body))
}

pub fn replays_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    drawn(replays_of(address, answers))
}
