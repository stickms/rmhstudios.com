//! /sohumtracker and its day, week and month (`app/routes/sohumtracker/`, `components/sohumtracker/`).
//! `browser/extras/tracker.rs` keeps the dossier live: it asks for this page again and takes its new parts.

mod cards;
mod charts;
mod detail;

use leptos::prelude::*;
use serde_json::Value;
use site_ui::Address;
use site_ui::address::href;
use site_ui::calc::html::esc;
use site_ui::i18n::{T, use_t};
use site_ui::icons::Icon;
use site_ui::pages::{Answers, Drawn, Head, Image, drawn};
use site_ui::viewer::Viewer;

use super::fmt;
use super::sized;

pub const TITLE: &str = "What Is Sohum Doing Right Now? | RMH Studios";
pub const DESCRIPTION: &str = "A standing record of one Discord account: hours in voice, messages sent, games played.";
const HISTORY_DAYS: u32 = 120;

fn words() -> T {
    use_t("r-sohumtracker")
}

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or(0.0)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// A string that is there and says something.
fn said<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v[key].as_str().filter(|s| !s.is_empty())
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

fn signed_in(day: &Value) -> f64 {
    num(day, "onlineSec") + num(day, "idleSec") + num(day, "dndSec")
}

fn head(address: &Address, title: String, description: &str, image: String, alt: String) -> Head {
    Head {
        title,
        description: description.into(),
        path: address.path.to_string(),
        noindex: true,
        image: Some(Image { url: image, size: Some((1200, 630)), alt: Some(alt) }),
        ..Head::default()
    }
}

fn frame(shell: String, attrs: Option<String>) -> AnyView {
    match attrs {
        Some(day) => view! {
            <div class="stk" data-odds-tracker=day><div class="stk-shell" inner_html=shell></div></div>
        }
        .into_any(),
        None => view! { <div class="stk"><div class="stk-shell" inner_html=shell></div></div> }.into_any(),
    }
}

fn section(id: &str, title: &str, note: Option<&str>, body: &str) -> String {
    let note = note.map(|n| format!(r#"<p class="stk-section__note">{}</p>"#, esc(n))).unwrap_or_default();
    format!(
        r#"<section class="stk-section" aria-labelledby="{id}"><div class="stk-section__head"><h2 class="stk-section__title" id="{id}">{}</h2>{note}</div>{body}</section>"#,
        esc(title)
    )
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let data: Value = answers.found(0)?;
    let state = &data["state"];
    let today = text(state, "todayKey");
    let selected = address.query("day").filter(|d| fmt::day_number(d).is_some()).unwrap_or(today);
    let user = expect_context::<StoredValue<Viewer>>().with_value(|v| v.user.is_some());

    let alert = if user {
        let on = answers.found::<Value>(1).is_some_and(|v| v["enabled"].as_bool() == Some(true));
        cards::alert(on)
    } else {
        let label = esc(t.s("alert-signin", "Sign in to be alerted"));
        format!(
            r#"<a class="stk-btn stk-btn--ghost" href="/login?callbackURL=%2Fsohumtracker" aria-label="{label}">{}<span class="stk-btn__label">{label}</span></a>"#,
            sized(Icon::Bell, 15)
        )
    };
    let header = format!(
        r#"<header class="stk-header"><span class="stk-header__mark" aria-hidden="true">{activity}</span><h1 class="stk-header__title">{title}<span class="stk-header__sub">{sub}</span></h1><div class="stk-header__actions">{alert}<span class="stk-feed-state" data-status="connecting" aria-live="polite" data-live="{live}" data-connecting="{connecting}" data-offline="{offline}"><span class="stk-feed-dot" aria-hidden="true"></span><span data-feed-words="">{connecting}</span></span><button type="button" class="stk-btn stk-btn--ghost stk-btn--icon" data-refresh="" aria-label="{refresh}"><span class="stk-spin" data-spinning="false" style="display:inline-flex">{spin}</span></button></div></header>"#,
        activity = sized(Icon::Activity, 18),
        title = esc(t.s("title", "What Is Sohum Doing Right Now?")),
        sub = esc(t.s("subtitle", "A standing record of the Discord account, kept by rmhbot.")),
        live = esc(t.s("feed-live", "Live")),
        connecting = esc(t.s("feed-connecting", "Connecting…")),
        offline = esc(t.s("feed-offline", "Offline")),
        refresh = esc(t.s("refresh", "Refresh now")),
        spin = sized(Icon::RefreshCw, 15),
    );

    let mut body = cards::profile(&state["live"], text(state, "generatedAt"));
    if state["empty"].as_bool() == Some(true) {
        body += &format!(
            r#"<section class="stk-section"><div class="stk-empty"><p class="stk-empty__title">{}</p><p class="stk-empty__body">{}</p></div></section>"#,
            esc(t.s("empty-title", "Nothing recorded yet")),
            esc(t.s("empty-body", "rmhbot has not logged any activity for this account. Either it has just been switched on, or — and the evidence so far does not rule this out — he has not done anything.")),
        );
    } else {
        body += &filled(&data, selected);
    }
    body += &footer();

    let shell = format!(
        r#"{header}<div data-stk-body="" data-generated="{}" style="display:contents">{body}</div>"#,
        esc(text(state, "generatedAt"))
    );
    let head = head(
        address,
        TITLE.into(),
        text(&data, "description"),
        "/api/og/sohumtracker".into(),
        "Hours signed in to Discord, hours in voice chat and messages sent, as recorded by rmhbot.".into(),
    );
    Some(drawn(frame(shell, Some(selected.to_owned())))?.with_head(head))
}

fn footer() -> String {
    let t = words();
    format!(
        r#"<footer class="stk-footer"><p>{}</p><p>{}</p><p>{} <a href="/sohumbum">{}</a></p><p>{} <a href="/api/sohumtracker/export?format=csv&amp;days={HISTORY_DAYS}" download="">{}</a> · <a href="/api/sohumtracker/export?format=json&amp;days={HISTORY_DAYS}" download="">{}</a></p></footer>"#,
        esc(t.s("colophon", "Every figure on this page is measured by rmhbot from Discord gateway events — voice sessions timed from join to leave, messages counted as they are sent, games timed from rich presence. Nothing is estimated and nothing is self-reported. The written summaries are generated from those same figures and a sample of his own messages; the prose is a machine's, the numbers are not.")),
        esc(t.s("colophon-scope", "One account is tracked, by explicit configuration. Message text is kept only long enough to summarise the day it belongs to and is then deleted; the totals and the write-ups are what remain.")),
        esc(t.s("colophon-sibling", "The four terms he set himself are reviewed separately.")),
        esc(t.s("colophon-link", "Is Sohum Joshi a bum yet?")),
        esc(t.s("colophon-export", "Every figure above is downloadable, so nothing here has to be taken on trust:")),
        esc(t.s("colophon-export-csv", "CSV, one row per day")),
        esc(t.s("colophon-export-json", "JSON, with the write-ups")),
    )
}

/// Everything under the profile card, for a tracker that has written something.
fn filled(data: &Value, selected: &str) -> String {
    let t = words();
    let state = &data["state"];
    let days = list(state, "days");
    let totals = &state["totals"];
    let today = text(state, "todayKey");

    let count = |key: &str| usize::try_from(num(totals, key) as i64).unwrap_or(0);
    let figures_title = t.count("figures-heading", "The last {{count}} day", "The last {{count}} days", count("days"));
    let mut out = section("stk-figures", &figures_title, None, &cards::figures(totals));
    out += &section("stk-charts", t.s("charts-heading", "Shape of it"), None, &charts::activity(days));
    out += &section(
        "stk-patterns",
        t.s("patterns-heading", "The pattern"),
        Some(
            t.s("patterns-note", "The same figures folded by weekday and by night, which is where a routine shows up."),
        ),
        &format!(r#"<div class="stk-grid-2">{}{}</div>"#, charts::punch(&data["punch"]), charts::sleep(&data["sleep"])),
    );

    let day = days.iter().find(|d| text(d, "dateKey") == selected);
    let day = match day {
        Some(day) => detail::day(day, true),
        None => format!(
            r#"<div class="stk-empty"><p class="stk-empty__title">{}</p><p class="stk-empty__body">{}</p></div>"#,
            esc(t.s("pick-a-day-title", "Pick a day")),
            esc(t.s("pick-a-day-body", "Choose a date to see what it consisted of.")),
        ),
    };
    let note = t
        .s("calendar-note", "Days run midnight to midnight, {{zone}}.")
        .replace("{{zone}}", &text(state, "timeZone").replacen('_', " ", 1));
    out += &section(
        "stk-calendar",
        t.s("calendar-heading", "The calendar"),
        Some(&note),
        &format!(
            r#"<div class="stk-grid-2"><div class="stk-card stk-card--pad">{}</div><div data-stk-day="">{day}</div></div>"#,
            detail::calendar(days, today, selected)
        ),
    );

    let week = fmt::iso_week_key(selected);
    let week = list(state, "weeks").iter().find(|w| Some(text(w, "periodKey")) == week.as_deref());
    let month = list(state, "months").iter().find(|m| selected.starts_with(text(m, "periodKey")));
    out += &section(
        "stk-periods",
        t.s("periods-heading", "The wider view"),
        Some(t.s("periods-note", "The week and month containing the selected day.")),
        &detail::wider(week, month),
    );
    out += &section("stk-records", t.s("records-heading", "The record"), None, &cards::records(data, days.len()));
    out += &section(
        "stk-projection",
        t.s("projection-heading", "At this rate"),
        None,
        &cards::projection(&data["projection"]),
    );
    out
}

pub fn day_asks(address: &Address) -> Vec<String> {
    vec![href("/api/sohumtracker/day", &[("date", Some(address.param("date")))])]
}

pub fn week_asks(address: &Address) -> Vec<String> {
    vec![href("/api/sohumtracker/period", &[("kind", Some("week")), ("key", Some(address.param("week")))])]
}

pub fn month_asks(address: &Address) -> Vec<String> {
    vec![href("/api/sohumtracker/period", &[("kind", Some("month")), ("key", Some(address.param("month")))])]
}

fn step(to: Option<&str>, base: &str, icon: Icon, label: &str) -> String {
    to.map(|key| {
        format!(
            r#"<a href="{base}{}" class="stk-btn stk-btn--ghost stk-btn--icon" aria-label="{}">{}</a>"#,
            esc(key),
            esc(label),
            sized(icon, 16)
        )
    })
    .unwrap_or_default()
}

/// The header of the three permalinks.
fn back(prev: String, next: String) -> String {
    let t = words();
    format!(
        r#"<header class="stk-header"><a href="/sohumtracker" class="stk-btn stk-btn--ghost">{}{}</a><div class="stk-header__actions">{prev}{next}</div></header>"#,
        sized(Icon::ChevronLeft, 16),
        esc(t.s("day-back", "Back to the dossier"))
    )
}

fn report_alt(label: &str) -> String {
    format!("Activity report for {label}: time signed in to Discord, time in voice and messages sent.")
}

pub fn day(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = words();
    let data: Value = answers.found(0)?;
    let date = address.param("date");
    let base = "/sohumtracker/";
    let mut shell = back(
        step(said(&data, "prevKey"), base, Icon::ChevronLeft, t.s("day-prev", "Previous day")),
        step(said(&data, "nextKey"), base, Icon::ChevronRight, t.s("day-next", "Next day")),
    );
    shell += &format!(r#"<section class="stk-section stk-column">{}</section>"#, detail::day(&data["day"], false));
    let (week, month) = (data.get("week").filter(|v| !v.is_null()), data.get("month").filter(|v| !v.is_null()));
    if week.is_some() || month.is_some() {
        shell += &format!(
            r#"<section class="stk-section"><div class="stk-section__head"><h2 class="stk-section__title">{}</h2></div>{}</section>"#,
            esc(t.s("periods-heading", "The wider view")),
            detail::wider(week, month)
        );
    }
    let label = fmt::day_long(text(&data["day"], "dateKey"));
    let head = head(
        address,
        format!("{label} — Sohum's day | RMH Studios"),
        text(&data, "description"),
        href("/api/og/sohumtracker", &[("date", Some(date))]),
        report_alt(&label),
    );
    Some(drawn(frame(shell, None))?.with_head(head))
}

fn period(address: &Address, answers: &Answers, week: bool) -> Option<Drawn> {
    let t = words();
    let data: Value = answers.found(0)?;
    let key = text(&data, "periodKey");
    let kind = if week { "week" } else { "month" };
    let base = format!("/sohumtracker/{kind}/");
    let (prev, next) = if week {
        (t.s("week-prev", "Previous week"), t.s("week-next", "Next week"))
    } else {
        (t.s("month-prev", "Previous month"), t.s("month-next", "Next month"))
    };
    let label = if week { format!("Week of {}", fmt::week_range(key)) } else { fmt::month_long(key) };
    let mut shell = back(
        step(said(&data, "prevKey"), &base, Icon::ChevronLeft, prev),
        step(said(&data, "nextKey"), &base, Icon::ChevronRight, next),
    );
    shell += &format!(
        r#"<section class="stk-section stk-column"><h1 class="stk-detail__title">{}</h1>{}</section>"#,
        esc(&label),
        detail::period(week, &data)
    );
    let head = head(
        address,
        format!("{label} — Sohum's {kind} | RMH Studios"),
        text(&data, "description"),
        href("/api/og/sohumtracker", &[(kind, Some(address.param(kind)))]),
        report_alt(&label),
    );
    Some(drawn(frame(shell, None))?.with_head(head))
}

pub fn week(address: &Address, answers: &Answers) -> Option<Drawn> {
    period(address, answers, true)
}

pub fn month(address: &Address, answers: &Answers) -> Option<Drawn> {
    period(address, answers, false)
}
