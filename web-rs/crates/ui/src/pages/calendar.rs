//! /calendar (`app/routes/_site/calendar.tsx`, `GameNightBoard`): the seven days stand side by side, today's number
//! larger than anything on the page, and under them each game night is a ring of its games.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn, games};
use crate::address::{Address, segment};
use crate::calc::html::{apart, esc, isolated};
use crate::calc::time;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::layout::poster;
use crate::link::localized;
use crate::ui::button::{self, Size, Variant};
use crate::ui::{PageTabs, Tab};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Occurrence {
    title: String,
    #[serde(default)]
    href: Option<String>,
    starts_at: String,
    #[serde(default)]
    all_day: bool,
    #[serde(default)]
    all_day_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    day: String,
    occurrences: Vec<Occurrence>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grid {
    next: Option<Occurrence>,
    by_day: Vec<Bucket>,
}

#[derive(Deserialize)]
struct Nights {
    nights: Vec<Night>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Night {
    id: String,
    title: String,
    minutes_per_game: i64,
    game_ids: Vec<String>,
    state: String,
    starts_at: String,
    ends_at: String,
    now_playing: Option<Now>,
    up_next: Option<Next>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Now {
    game_id: String,
    title: String,
    href: String,
    ends_at: String,
    lobby_code: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Next {
    title: String,
    starts_at: String,
}

fn yours(address: &Address) -> bool {
    address.query("tab") == Some("yours")
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    if yours(address) { Vec::new() } else { vec!["/api/schedule".to_owned(), "/api/game-night".to_owned()] }
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    if yours(address) { vec!["/api/schedule/mine".to_owned()] } else { Vec::new() }
}

pub(super) fn nights_asks(_: &Address) -> Vec<String> {
    vec!["/api/game-night".to_owned()]
}

/// A weekday by its number, 0 Sunday, in the words the game night form has for them.
pub(super) fn weekday_name(at: usize) -> &'static str {
    let t = use_t("f-competitive");
    let (key, english) = [
        ("gn-sun", "Sunday"),
        ("gn-mon", "Monday"),
        ("gn-tue", "Tuesday"),
        ("gn-wed", "Wednesday"),
        ("gn-thu", "Thursday"),
        ("gn-fri", "Friday"),
        ("gn-sat", "Saturday"),
    ][at % 7];
    t.s(key, english)
}

pub(super) fn comma() -> &'static str {
    if Locale::current().dir() == "rtl" { "، " } else { ", " }
}

/// `Sep 5` as the language writes it.
pub(super) fn short(day: i64) -> String {
    Moment::from_ms(day * time::DAY + time::DAY / 2).day(Day::Short)
}

/// A time of day as the server can write it, in UTC; the script writes it again where the reader is.
pub(super) fn clock(iso: &str) -> String {
    let at = Moment::read(iso).map_or(0, |m| m.ms().div_euclid(60_000).rem_euclid(1440));
    if Locale::current().code != "en" {
        return time::clock(at);
    }
    let (h, m) = (at / 60, at % 60);
    [time::two((h + 11) % 12 + 1).as_str(), ":", time::two(m).as_str(), if h < 12 { " AM" } else { " PM" }].concat()
}

/// A `<time>` the script writes again in the reader's zone, the way `form` says.
pub(super) fn stamp(iso: &str, form: &str) -> String {
    let said = match form {
        "time" => clock(iso),
        "day" | "next-day" => {
            let day = Moment::read(iso).map_or(0, |m| m.ms().div_euclid(time::DAY));
            [weekday_name(time::weekday(day)), comma(), &short(day)].concat()
        }
        "week" => {
            let day = Moment::read(iso).map_or(0, |m| m.ms().div_euclid(time::DAY));
            [weekday_name(time::weekday(day)), " ", &clock(iso)].concat()
        }
        _ => {
            let day = Moment::read(iso).map_or(0, |m| m.ms().div_euclid(time::DAY));
            [weekday_name(time::weekday(day)), comma(), &short(day), comma(), &clock(iso)].concat()
        }
    };
    [r#"<time datetime=""#, &esc(iso), r#"" data-say=""#, form, r#""><bdi>"#, &esc(&said), "</bdi></time>"].concat()
}

/// A sentence with a time in it where `\u{1}` stands.
fn with_time(sentence: &str, iso: &str, form: &str) -> String {
    isolated(sentence).replace('\u{1}', &stamp(iso, form))
}

fn linked(o: &Occurrence) -> String {
    match o.href.as_deref().filter(|h| !h.is_empty()) {
        Some(href) => [r#"<a href=""#, &esc(&localized(href)), r#"" dir="auto">"#, &esc(&o.title), "</a>"].concat(),
        None => [r#"<span dir="auto">"#, &esc(&o.title), "</span>"].concat(),
    }
}

fn entry(o: &Occurrence) -> String {
    let when =
        if o.all_day { esc(use_t("ladder-calendar").s("grid.allDay", "All day")) } else { stamp(&o.starts_at, "time") };
    let key = o.all_day_key.as_deref().map(|key| [r#" data-key=""#, &esc(key), "\""].concat()).unwrap_or_default();
    [
        r#"<li data-at=""#,
        &esc(&o.starts_at),
        "\"",
        &key,
        r#"><span class="cal-when">"#,
        &when,
        "</span>",
        &linked(o),
        "</li>",
    ]
    .concat()
}

/// A day of the week's row: its number large, its name, what is on.
fn day(key: i64, list: &str, attrs: &str) -> String {
    let body = if list.is_empty() {
        [r#"<p class="cal-quiet">"#, &esc(use_t("site").s("schedule-quiet", "Nothing scheduled.")), "</p>"].concat()
    } else {
        ["<ul>", list, "</ul>"].concat()
    };
    let month = crate::calc::study::month(&time::key_of(key));
    [
        r#"<li class="cal-day" data-day=""#,
        &time::key_of(key),
        "\"",
        attrs,
        r#"><h2><b>"#,
        &time::date_of(key).to_string(),
        r#"</b><span class="cal-wd">"#,
        &esc(weekday_name(time::weekday(key))),
        r#"</span><span class="cal-mon">"#,
        &esc(&month),
        "</span></h2>",
        &body,
        "</li>",
    ]
    .concat()
}

fn week(grid: &Grid) -> String {
    let t = use_t("site");
    let mut out = String::new();
    if let Some(next) = &grid.next {
        let start = time::day_of(&next.starts_at).unwrap_or(0);
        let key = next.all_day_key.as_deref().and_then(time::day_of).unwrap_or(start);
        // A timed one is said where the reader is, its day with it; an all-day one is its date whatever the zone.
        let when = if next.all_day {
            ["<bdi>", &esc(&[weekday_name(time::weekday(key)), comma(), &short(key)].concat()), "</bdi>"].concat()
        } else {
            [stamp(&next.starts_at, "next-day"), stamp(&next.starts_at, "time")].join(" · ")
        };
        out += &[
            r#"<section class="cal-next"><p>"#,
            &esc(t.s("schedule-next", "Next up")),
            r#"</p><h2>"#,
            &linked(next),
            r#"</h2><p class="cal-next-when">"#,
            &when,
            "</p></section>",
        ]
        .concat();
    }
    out += r#"<ol class="cal-week">"#;
    let days: Vec<i64> = grid.by_day.iter().map(|b| time::day_of(&b.day).unwrap_or(0)).collect();
    // A day before and one after, for a reader whose days fall there: the script shows them.
    if let Some(first) = days.first() {
        out += &day(first - 1, "", " hidden");
    }
    for (at, bucket) in grid.by_day.iter().enumerate() {
        let list: String = bucket.occurrences.iter().map(entry).collect();
        out += &day(days[at], &list, if at == 0 { " data-today" } else { "" });
    }
    if let Some(last) = days.last() {
        out += &day(last + 1, "", " hidden");
    }
    out + "</ol>"
}

/// The night's games as a ring, the one being played lit.
fn ring(night: &Night) -> String {
    let count = night.game_ids.len().max(1);
    let playing = night.now_playing.as_ref().map(|n| n.game_id.as_str());
    let length = 100.0 / count as f64;
    let mut out = r#"<svg class="cal-ring" viewBox="0 0 120 120" aria-hidden="true">"#.to_owned();
    for (at, id) in night.game_ids.iter().enumerate() {
        let on = if playing == Some(id.as_str()) { " data-on" } else { "" };
        let gap = if count > 1 { 1.5 } else { 0.0 };
        out += &[
            r#"<circle cx="60" cy="60" r="50" pathLength="100""#,
            on,
            r#" stroke-dasharray=""#,
            &format!("{:.2} {:.2}", length - gap, 100.0 - length + gap),
            r#"" stroke-dashoffset=""#,
            &format!("{:.2}", 25.0 - length * at as f64),
            "\"/>",
        ]
        .concat();
    }
    out + r#"<text x="60" y="62">"#
        + &night.minutes_per_game.to_string()
        + r#"</text><text class="cal-ring-min" x="60" y="80">min</text></svg>"#
}

fn night(n: &Night, admin: bool) -> String {
    let t = use_t("f-competitive");
    let when = if n.state == "live" {
        let said = t.with("gn-live-until", "Live until {{t}}", &[("t", &"\u{1}")]);
        [r#"<p class="cal-state" data-live>"#, &with_time(&said, &n.ends_at, "time"), "</p>"].concat()
    } else {
        let said = t.with("gn-next-at", "Next: {{d}}", &[("d", &"\u{1}")]);
        [r#"<p class="cal-state">"#, &with_time(&said, &n.starts_at, "week"), "</p>"].concat()
    };
    let playing = n.now_playing.as_ref().map(|now| {
        let code = now.lobby_code.as_deref().filter(|c| time::lobby_code(c));
        let href = localized(&time::join(&now.game_id, &now.href, code));
        let act = if code.is_some() { t.s("gn-join", "Join the lobby") } else { t.s("gn-open", "Open game") };
        let form = if admin {
            [
                r#"<form class="cal-code" data-code data-night=""#,
                &esc(&n.id),
                r#"" data-game=""#,
                &esc(&now.game_id),
                r#""><input name="code" class="cal-field" maxlength="32" autocomplete="off" placeholder=""#,
                &esc(t.s("gn-code-ph", "Lobby code for the live game")),
                r#"" aria-label=""#,
                &esc(t.s("gn-code", "Lobby code")),
                r#""><button type="submit" data-slot="button" class=""#,
                Variant::Default.class(Size::Default),
                r#"">"#,
                &esc(t.s("gn-post-code", "Post code")),
                "</button></form>",
            ]
            .concat()
        } else {
            String::new()
        };
        [
            r#"<div class="cal-now"><p>"#,
            &esc(t.s("gn-now", "Now playing")),
            " · ",
            &stamp(&now.ends_at, "time"),
            r#"</p><p class="cal-game">"#,
            &esc(&now.title),
            r#"</p><a data-slot="button" class=""#,
            button::PRIMARY,
            r#"" href=""#,
            &esc(&href),
            r#"">"#,
            &esc(act),
            "</a>",
            &form,
            "</div>",
        ]
        .concat()
    });
    let next = n.up_next.as_ref().map(|up| {
        let said = t.with("gn-up-next", "Up next: {{game}} at {{t}}", &[("game", &apart(&up.title)), ("t", &"\u{1}")]);
        [r#"<p class="cal-up">"#, &with_time(&said, &up.starts_at, "time"), "</p>"].concat()
    });
    let rotation = n.game_ids.iter().map(|id| games::title_of(id).unwrap_or(id)).collect::<Vec<_>>().join(" → ");
    let rotation = t.with(
        "gn-rotation",
        "Rotation, {{n}} min each: {{games}}",
        &[("n", &n.minutes_per_game), ("games", &apart(rotation))],
    );
    [
        r#"<article class="cal-night">"#,
        &ring(n),
        r#"<div><h3 dir="auto">"#,
        &esc(&n.title),
        "</h3>",
        &when,
        &playing.unwrap_or_default(),
        &next.unwrap_or_default(),
        r#"<p class="cal-rotation">"#,
        &isolated(&rotation),
        "</p></div></article>",
    ]
    .concat()
}

/// The admin's new night: the React form, field for field.
fn add() -> String {
    let t = use_t("f-competitive");
    let field =
        |id: &str, label: &str, input: &str| [r#"<label for=""#, id, r#"">"#, &esc(label), input, "</label>"].concat();
    let number = |id: &str, name: &str, min: &str, max: &str, value: &str| {
        [
            r#"<input class="cal-field" type="number" required id=""#,
            id,
            r#"" name=""#,
            name,
            r#"" min=""#,
            min,
            r#"" max=""#,
            max,
            r#"" value=""#,
            value,
            "\">",
        ]
        .concat()
    };
    let days: String = (0..7)
        .map(|at| {
            let chosen = if at == 5 { " selected" } else { "" };
            ["<option value=\"", &at.to_string(), "\"", chosen, ">", &esc(weekday_name(at)), "</option>"].concat()
        })
        .collect();
    let picks: String = games::made_for()
        .iter()
        .map(|(id, title)| {
            [
                r#"<label class="cal-pick"><input type="checkbox" name="game" value=""#,
                &esc(id),
                r#""><span>"#,
                &esc(title),
                "</span></label>",
            ]
            .concat()
        })
        .collect();
    [
        r#"<form class="cal-add" data-add>"#,
        &field(
            "gn-title",
            t.s("gn-f-title", "Title"),
            r#"<input class="cal-field" id="gn-title" name="title" required value="Game night">"#,
        ),
        &field(
            "gn-day",
            t.s("gn-f-day", "Day (UTC)"),
            &[r#"<select class="cal-field" id="gn-day" name="weekday">"#, &days, "</select>"].concat(),
        ),
        &field(
            "gn-time",
            t.s("gn-f-time", "Start time (UTC)"),
            r#"<input class="cal-field" id="gn-time" name="time" type="time" required value="20:00">"#,
        ),
        &field("gn-dur", t.s("gn-f-duration", "Length (minutes)"), &number("gn-dur", "duration", "20", "360", "120")),
        &field("gn-per", t.s("gn-f-per", "Minutes per game"), &number("gn-per", "per", "5", "120", "20")),
        r#"<fieldset><legend>"#,
        &esc(t.s("gn-f-games", "Games, in order")),
        "</legend>",
        &picks,
        r#"</fieldset><button type="submit" disabled data-slot="button" class=""#,
        button::PRIMARY,
        r#"">"#,
        &esc(t.s("gn-create", "Add game night")),
        "</button></form>",
    ]
    .concat()
}

fn board(nights: &[Night], admin: bool) -> String {
    let t = use_t("f-competitive");
    let mut out = String::new();
    if nights.is_empty() {
        out += &[r#"<p class="cal-none">"#, &esc(t.s("gn-none", "No game night is scheduled yet.")), "</p>"].concat();
    }
    for n in nights {
        out += &night(n, admin);
    }
    if admin {
        out += &add();
    }
    out
}

/// The night board alone, for the script's minute.
pub(super) fn nights_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Nights { nights } = answers.found(0)?;
    let html = board(&nights, use_user().is_some_and(|u| u.is_admin));
    drawn(view! { <div inner_html=html></div> })
}

/// The week before anything is in it, which is what a signed-out reader's own week is.
fn blank() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let today = now.div_euclid(time::DAY);
    let mut out = r#"<ol class="cal-week" aria-hidden="true">"#.to_owned();
    for at in 0..7 {
        out += &day(today + at, "", if at == 0 { " data-today" } else { "" });
    }
    out + "</ol>"
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("site");
    let mine = yours(address);
    let user = use_user();
    let title = t.s("calendar-title", "Calendar");
    let body = if !mine {
        let grid: Grid = answers.found(0)?;
        let nights = answers.found::<Nights>(1).map(|n| n.nights).unwrap_or_default();
        [
            &week(&grid),
            r#"<section id="game-night" class="cal-nights"><h2>"#,
            &esc(t.s("calendar-game-night", "Game night")),
            r#"</h2><div data-nights>"#,
            &board(&nights, user.as_ref().is_some_and(|u| u.is_admin)),
            "</div></section>",
        ]
        .concat()
    } else if user.is_none() {
        let to = localized(&["/login?callbackURL=", &segment("/calendar?tab=yours")].concat());
        [
            r#"<div class="cal-door"><h2>"#,
            &esc(t.s("calendar-sign-in", "Sign in to see what you are coming to")),
            r#"</h2><a data-slot="button" class=""#,
            button::PRIMARY,
            r#"" href=""#,
            &esc(&to),
            r#"">"#,
            &esc(use_t("common").s("sign-in", "Sign in")),
            "</a></div>",
            &blank(),
        ]
        .concat()
    } else {
        let link = |to: &str, key: &str, english: &'static str| {
            [r#"<a href=""#, &esc(&localized(to)), r#"">"#, &esc(t.s(key, english)), "</a>"].concat()
        };
        let grid: Grid = answers.found(0)?;
        [
            &week(&grid),
            r#"<p class="cal-more">"#,
            &esc(t.s(
                "calendar-mine-more",
                "RSVP to events in Communities, find a time with a poll, or book office hours.",
            )),
            " ",
            &link("/communities?tab=events", "calendar-link-events", "Events"),
            " · ",
            &link("/when", "calendar-link-when", "Find a time"),
            " · ",
            &link("/settings/notifications#calendar", "calendar-link-feed", "Calendar feed"),
            "</p>",
        ]
        .concat()
    };
    let tabs = [
        ("/calendar", t.s("calendar-tab-on", "What's on"), !mine),
        ("/calendar?tab=yours", t.s("calendar-tab-yours", "Yours"), mine),
    ]
    .into_iter()
    .map(|(to, label, current)| Tab { label: label.to_owned(), to: localized(to), current })
    .collect();
    let panel = if mine { "calendar-panel-yours" } else { "calendar-panel-on" };
    drawn(view! {
        <div data-slot="site-main-column" class="cal-page w-full min-w-0 pb-dock" data-time="calendar">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="cal-head">
                <h1 style=poster(title)>{title}</h1>
                <p>{t.s("calendar-subtitle", "The next seven days, in your device timezone.")}</p>
            </header>
            <PageTabs label=t.s("calendar-sections", "Calendar sections").to_owned() tabs=tabs />
            <div role="tabpanel" id=panel aria-label=title inner_html=body></div>
        </div>
    })
}
