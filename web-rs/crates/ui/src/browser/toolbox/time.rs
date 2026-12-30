//! The date and clock tools at work.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use web_sys::Element;

use super::kit::{self, Did, Tool, date, fixed, money, plain, written};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::page_locale;
use crate::calc::html::esc;
use crate::calc::toolbox::time as calc;

const DAY_MS: f64 = 86_400_000.0;

fn or(n: f64, other: f64) -> f64 {
    if n.is_nan() || n == 0.0 { other } else { n }
}

pub fn attach() {
    for (slug, attach) in [
        ("age", age as fn(Tool)),
        ("date-calc", date_calc),
        ("duration", duration),
        ("timecard", timecard),
        ("timestamp", timestamp),
        ("countdown", countdown),
        ("pomodoro", pomodoro),
    ] {
        if let Some(tool) = kit::tool(slug) {
            attach(tool);
        }
    }
}

/// `yyyy-mm-dd`.
fn iso_date(d: calc::Date) -> String {
    let year = plain(d.year as f64);
    let year = "0".repeat(4usize.saturating_sub(year.len())) + &year;
    [&year, "-", &calc::two(d.month as u64), "-", &calc::two(d.day as u64)].concat()
}

/// Today in the reader's own calendar.
fn today() -> calc::Date {
    let now = js_sys::Date::new_0();
    calc::Date {
        year: i64::from(now.get_full_year()),
        month: i64::from(now.get_month()) + 1,
        day: i64::from(now.get_date()),
    }
}

/// A date in full, as the reader writes one.
fn long(d: calc::Date) -> String {
    date(calc::days(d) as f64 * DAY_MS, &[("dateStyle", "full"), ("timeZone", "UTC")])
}

fn count(n: f64) -> String {
    written(n, &[])
}

fn age(tool: Tool) {
    let draw = |tool: &Tool| {
        let (birth, on) = (tool.text("birth"), tool.text("on"));
        let (b, d) = (calc::parse_date(&birth), calc::parse_date(&on));
        tool.invalid("birth", !birth.is_empty() && b.is_none());
        tool.invalid("on", !on.is_empty() && d.is_none());
        let age = b.zip(d).and_then(|(b, d)| calc::age_on(b, d));
        tool.show("error", b.is_some() && d.is_some() && age.is_none());
        tool.show("result", age.is_some());
        let (Some(age), Some(b), Some(d)) = (age, b, d) else { return };
        let ymd = [
            ("years", &*plain(age.years as f64)),
            ("months", &*plain(age.months as f64)),
            ("days", &*plain(age.days as f64)),
        ];
        tool.out("age", &tool.fill("ymd", &ymd));
        tool.out("months", &count(age.total_months as f64));
        tool.out("weeks", &count(age.total_weeks as f64));
        tool.out("days", &count(age.total_days as f64));
        tool.out("hours", &count(age.total_days as f64 * 24.0));
        // 1 January 2023 was a Sunday.
        let weekday = 1_672_531_200_000.0 + age.born_weekday as f64 * DAY_MS;
        tool.out("weekday", &date(weekday, &[("weekday", "long"), ("timeZone", "UTC")]));
        let (next, days, turning) = calc::next_birthday(b, d);
        tool.out("next-date", &long(next));
        let next_in = if days == 0 { tool.say("today") } else { tool.count("days", days as f64, &[]) };
        tool.out("next-in", &next_in);
        tool.out("turning", &plain(turning as f64));
    };
    tool.put("on", &iso_date(today()));
    tool.hear(move |tool, _| draw(tool));
    draw(&tool);
}

fn whole(tool: &Tool, name: &str) -> i64 {
    or(tool.num(name), 0.0).trunc() as i64
}

fn date_calc(tool: Tool) {
    let now = today();
    tool.put("start", &iso_date(now));
    tool.put("from", &iso_date(now));
    tool.put("end", &[&plain(now.year as f64), "-12-31"].concat());
    let draw = |tool: &Tool| {
        let a = calc::parse_date(&tool.text("start"));
        let b = calc::parse_date(&tool.text("end"));
        let difference = a.zip(b).map(|(a, b)| calc::difference(a, b, tool.on("inclusive")));
        tool.show("difference", difference.is_some());
        if let Some(diff) = difference {
            let sign = if diff.days < 0 { "−" } else { "" };
            tool.out("days", &tool.count("days", diff.days as f64, &[]));
            let (years, months, days) = diff.calendar;
            let ymd =
                [("years", &*plain(years as f64)), ("months", &*plain(months as f64)), ("days", &*plain(days as f64))];
            tool.out("calendar", &[sign, &tool.fill("ymd", &ymd)].concat());
            let wd = [("weeks", &*plain(diff.weeks as f64)), ("days", &*plain(diff.rest as f64))];
            tool.out("weeks-days", &[sign, &tool.fill("wd", &wd)].concat());
            tool.out("weekdays", &count(diff.business as f64));
            tool.out("hours", &count(diff.days as f64 * 24.0));
        }
        let sum = a.and_then(|a| {
            calc::add(a, whole(tool, "years"), whole(tool, "months"), whole(tool, "weeks"), whole(tool, "days-added"))
        });
        tool.show("added", sum.is_some());
        tool.out("sum", &sum.map(long).unwrap_or_default());
        let business = whole(tool, "business").clamp(-10_000, 10_000);
        tool.out("business-sum", &a.map(|a| long(calc::add_business_days(a, business))).unwrap_or_default());
    };
    tool.hear(move |tool, did: &Did| {
        // One start date under both tabs.
        if did.field("start") {
            tool.put("from", &tool.text("start"));
        } else if did.field("from") {
            tool.put("start", &tool.text("from"));
        }
        draw(tool);
    });
    draw(&tool);
}

/// `formatIsoDuration`.
fn iso_duration(p: &calc::Parts) -> String {
    let join = |from: usize, letters: &str| -> String {
        letters
            .chars()
            .enumerate()
            .filter(|(i, _)| p[from + i] != 0.0)
            .map(|(i, letter)| plain(p[from + i]) + &letter.to_string())
            .collect()
    };
    let (date, time) = (join(0, "YMWD"), join(4, "HMS"));
    match (date.is_empty(), time.is_empty()) {
        (true, true) => "PT0S".to_owned(),
        (_, true) => ["P", &date].concat(),
        _ => ["P", &date, "T", &time].concat(),
    }
}

fn duration(tool: Tool) {
    // Which of the two fields was written in last.
    let from_seconds = Rc::new(Cell::new(false));
    let draw = |tool: &Tool, seconds_side: bool| {
        let text = tool.text(if seconds_side { "seconds" } else { "iso" });
        let parts = if seconds_side {
            let n = kit::to_number(&text);
            (!text.trim().is_empty() && n >= 0.0 && n.is_finite()).then(|| calc::from_seconds(n))
        } else {
            calc::parse_duration(&text)
        };
        let seconds = parts.as_ref().map_or(f64::NAN, calc::total_seconds);
        if seconds_side {
            tool.put("iso", &parts.as_ref().map(iso_duration).unwrap_or_default());
        } else {
            let shown = parts.is_some().then(|| plain(kit::to_number(&fixed(seconds, 3))));
            tool.put("seconds", &shown.unwrap_or_default());
        }
        let invalid = !text.trim().is_empty() && parts.is_none();
        tool.invalid("iso", !seconds_side && invalid);
        tool.invalid("seconds", seconds_side && invalid);
        let said = invalid.then(|| tool.say(if seconds_side { "error-seconds" } else { "error-iso" }));
        tool.error("error", said.as_deref());
        tool.show("result", parts.is_some());
        let Some(parts) = parts else { return };
        let num = |n: f64| written(n, &[("maximumFractionDigits", "3")]);
        let names = ["years", "months", "weeks", "days", "hours", "minutes", "secs"];
        for (name, value) in names.into_iter().zip(parts) {
            tool.show(name, value != 0.0);
            tool.out(name, &num(value));
        }
        for (name, value) in [
            ("total-minutes", seconds / 60.0),
            ("total-hours", seconds / 3600.0),
            ("total-days", seconds / 86_400.0),
            ("total-ms", seconds * 1000.0),
        ] {
            tool.out(name, &num(value));
            let copied = if name == "total-ms" { crate::calc::toolbox::money::round(value) } else { value };
            tool.copies(name, Some(&plain(copied)));
        }
        tool.show("approx", parts[0] != 0.0 || parts[1] != 0.0);
    };
    let side = from_seconds.clone();
    tool.hear(move |tool, did: &Did| {
        if did.field("iso") {
            side.set(false);
        } else if did.field("seconds") {
            side.set(true);
        }
        draw(tool, side.get());
    });
    draw(&tool, false);
}

fn timecard(tool: Tool) {
    let (Some(template), Some(list)) =
        (tool.get::<web_sys::HtmlTemplateElement>("template[data-t=shift]"), tool.get::<Element>("[data-o=shifts]"))
    else {
        return;
    };
    let add = Rc::new(move |list: &Element| {
        let row = template.content().first_element_child().and_then(|row| row.clone_node_with_deep(true).ok());
        if let Some(row) = row {
            let _ = list.append_child(&row);
        }
    });
    (0..5).for_each(|_| add(&list));
    let draw = |tool: &Tool, list: &Element| {
        let rows = all::<Element>(list, "li");
        let part = |row: &Element, key: &str| find::<Element>(row, &["[data-k='", key, "']"].concat());
        let value = |row: &Element, key: &str| part(row, key).map(|e| kit::value_of(&e)).unwrap_or_default();
        let minutes: Vec<Option<f64>> = rows
            .iter()
            .map(|row| {
                calc::shift_minutes(
                    &value(row, "start"),
                    &value(row, "end"),
                    or(kit::to_number(&value(row, "break")), 0.0),
                )
            })
            .collect();
        for (i, row) in rows.iter().enumerate() {
            let n = plain((i + 1) as f64);
            let n = [("n", n.as_str())];
            if let Some(day) = part(row, "day") {
                day.set_text_content(Some(&tool.fill("day", &n)));
            }
            for key in ["start", "end", "break", "remove"] {
                if let Some(element) = part(row, key) {
                    set_attr(&element, "aria-label", Some(&tool.fill(key, &n)));
                }
            }
            if let Some(hours) = part(row, "hours") {
                hours.set_text_content(Some(&minutes[i].map_or_else(|| "—".to_owned(), calc::hours)));
            }
        }
        let card = calc::timecard(
            &minutes,
            or(tool.num("rate"), 0.0),
            or(tool.num("after"), 0.0),
            or(tool.num("multiplier"), 1.0),
        );
        tool.out("total", &calc::hours(card.total));
        tool.out("regular", &calc::hours(card.regular));
        tool.out("overtime", &calc::hours(card.overtime));
        tool.out("decimal", &fixed(card.total / 60.0, 2));
        tool.out("earned", &money(card.pay));
    };
    let held = list.clone();
    tool.hear(move |tool, did: &Did| {
        if did.act("add") {
            add(&held);
        } else if did.act("remove") {
            if let Some(row) = did.row().and_then(|at| all::<Element>(&held, "li").into_iter().nth(at)) {
                row.remove();
            }
        } else if did.field("break")
            && kit::value_of(&did.on).is_empty()
            && let Some(input) = wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlInputElement>(&did.on)
        {
            input.set_value("0");
        }
        draw(tool, &held);
    });
    draw(&tool, &list);
}

/// An instant read from what was typed: milliseconds, and the unit it was read as (an index, or 4 for a date).
enum Read {
    At(f64, usize),
    Empty,
    Invalid,
    OutOfRange,
}

const UNITS: [&str; 4] = ["seconds", "milliseconds", "microseconds", "nanoseconds"];

fn read(input: &str, unit: &str) -> Read {
    let s = input.trim();
    if s.is_empty() {
        return Read::Empty;
    }
    if calc::is_number(s) {
        let unit = UNITS.iter().position(|u| *u == unit).unwrap_or_else(|| calc::guess_unit(s));
        let ms = kit::to_number(s) / calc::PER_MS[unit];
        if !ms.is_finite() || ms.abs() > calc::MAX_MS {
            return Read::OutOfRange;
        }
        return Read::At(ms.trunc(), unit);
    }
    let ms = js_sys::Date::parse(s);
    if ms.is_nan() { Read::Invalid } else { Read::At(ms, 4) }
}

fn timestamp(tool: Tool) {
    let draw = |tool: &Tool| {
        let parsed = read(&tool.text("text"), &tool.text("unit"));
        let said = match parsed {
            Read::Invalid => Some(tool.say("invalid")),
            Read::OutOfRange => Some(tool.say("out-of-range")),
            _ => None,
        };
        tool.invalid("text", said.is_some());
        tool.error("error", said.as_deref());
        let Read::At(ms, unit) = parsed else {
            tool.show("result", false);
            return;
        };
        tool.show("result", true);
        // The list's own words for the unit, or "a date".
        let name = UNITS.get(unit).map_or_else(
            || tool.say("date"),
            |unit| {
                let list = tool.get::<Element>("[data-f=unit]").and_then(|e| e.get_attribute("data-options"));
                let list: Vec<(String, String)> =
                    list.and_then(|list| serde_json::from_str(&list).ok()).unwrap_or_default();
                list.into_iter().find(|(value, _)| value == unit).map(|(_, label)| label).unwrap_or_default()
            },
        );
        tool.out("read", &tool.fill("read", &[("unit", &name.to_lowercase())]));
        let when = js_sys::Date::new(&ms.into());
        let iso: String = when.to_iso_string().into();
        tool.out("iso", &iso);
        tool.copies("iso", Some(&iso));
        tool.out("local", &date(ms, &[("dateStyle", "full"), ("timeStyle", "long")]));
        let (n, at) = calc::relative(ms, js_sys::Date::now());
        let unit = ["year", "month", "week", "day", "hour", "minute", "second"][at];
        let relative = kit::intl("RelativeTimeFormat", page_locale().code, &[("numeric", "auto")])
            .and_then(|format| kit::call(&format, "format", &[n.into(), unit.into()]))
            .and_then(|v| v.as_string());
        tool.out("relative", &relative.unwrap_or_default());
        let seconds = plain((ms / 1000.0).floor());
        tool.out("unix", &seconds);
        tool.copies("unix", Some(&seconds));
        tool.out("unix-ms", &plain(ms));
        tool.copies("unix-ms", Some(&plain(ms)));
        let (of_year, year, week) = calc::year_and_week(ms);
        tool.out("day-of-year", &plain(of_year as f64));
        tool.out("iso-week", &[&plain(year as f64), "-W", &calc::two(week as u64)].concat());
    };
    tool.hear(move |tool, did: &Did| {
        if did.act("now") {
            tool.put("text", &plain((js_sys::Date::now() / 1000.0).floor()));
            if let Some(unit) = tool.get::<Element>("[data-f=unit]") {
                set_attr(&unit, "data-value", Some("auto"));
                let list = unit.get_attribute("data-options").unwrap_or_default();
                let list: Vec<(String, String)> = serde_json::from_str(&list).unwrap_or_default();
                if let (Some(shown), Some((_, label))) = (unit.first_element_child(), list.first()) {
                    shown.set_text_content(Some(label));
                }
            }
        }
        draw(tool);
    });
    draw(&tool);
    // "Relative to now" keeps counting.
    let held = tool.clone();
    kit::every(1000, move || draw(&held));
}

/// The countdown's three clocks. Changing the tab starts the one left behind again, as React's remount did.
#[derive(Default)]
struct Clocks {
    end: Option<f64>,
    paused: Option<f64>,
    finished: bool,
    started: Option<f64>,
    banked: f64,
    laps: Vec<f64>,
}

fn countdown(tool: Tool) {
    let state = Rc::new(RefCell::new(Clocks::default()));
    let next_year = js_sys::Date::new_0().get_full_year() + 1;
    let target = [&plain(f64::from(next_year)), "-01-01T00:00"].concat();
    tool.put("target", &target);

    let chosen = |tool: &Tool| {
        let part = |name| or(tool.num(name), 0.0);
        ((part("hours") * 60.0 + part("minutes")) * 60.0 + part("seconds")) * 1000.0
    };
    let until = |tool: &Tool| {
        let value = tool.text("target");
        let target = if value.is_empty() { f64::NAN } else { js_sys::Date::new(&value.into()).get_time() };
        tool.show("until", target.is_finite());
        if !target.is_finite() {
            return;
        }
        let (done, [d, h, m, s]) = calc::remaining(target, js_sys::Date::now());
        tool.out("until-title", &tool.say(if done { "passed" } else { "left" }));
        let days = if d > 0 { plain(d as f64) + "d " } else { String::new() };
        tool.out("until", &[&days, &calc::two(h), ":", &calc::two(m), ":", &calc::two(s)].concat());
        tool.show("ago", done);
    };
    let timer = move |tool: &Tool, state: &mut Clocks| {
        let now = js_sys::Date::now();
        if state.end.is_some_and(|end| now >= end) {
            (state.end, state.paused, state.finished) = (None, None, true);
            kit::beep();
        }
        let left = state.end.map_or_else(|| state.paused.unwrap_or_else(|| chosen(tool)), |end| (end - now).max(0.0));
        tool.out("clock", &calc::clock(left));
        tool.show("done", state.finished);
        toggle(tool, "start", "pause", state.end.is_some());
        tool.disable("start", state.paused.unwrap_or_else(|| chosen(tool)) <= 0.0);
        label(tool, "start", &tool.say(if state.paused.is_some() { "resume" } else { "start" }));
    };
    let watch = |tool: &Tool, state: &Clocks| {
        let elapsed = state.banked + state.started.map_or(0.0, |from| (js_sys::Date::now() - from).max(0.0));
        tool.out("watch", &calc::stopwatch(elapsed));
        toggle(tool, "sw-start", "sw-stop", state.started.is_some());
        label(tool, "sw-start", &tool.say(if state.banked > 0.0 { "sw-resume" } else { "sw-start" }));
        tool.disable("sw-lap", state.started.is_none());
    };
    let laps = |tool: &Tool, state: &Clocks| {
        tool.show("laps", !state.laps.is_empty());
        let splits: Vec<f64> = state
            .laps
            .iter()
            .enumerate()
            .map(|(i, total)| total - i.checked_sub(1).map_or(0.0, |j| state.laps[j]))
            .collect();
        // The fastest and slowest mean something from three laps on.
        let extreme = |better: fn(f64, f64) -> bool| {
            (splits.len() >= 3)
                .then(|| (1..splits.len()).fold(0, |at, i| if better(splits[i], splits[at]) { i } else { at }))
        };
        let (fastest, slowest) = (extreme(|a, b| a < b), extreme(|a, b| a > b));
        let Some(list) = tool.get::<Element>("[data-o=laps]") else { return };
        let rows: String = state
            .laps
            .iter()
            .zip(&splits)
            .enumerate()
            .map(|(i, (total, split))| {
                let mut name = tool.fill("lap", &[("n", &plain((i + 1) as f64))]);
                for (which, at) in [("fastest", fastest), ("slowest", slowest)] {
                    if at == Some(i) {
                        name = [&name, " · ", &tool.say(which)].concat();
                    }
                }
                let value = [&calc::stopwatch(*split), "  (", &calc::stopwatch(*total), ")"].concat();
                [
                    r#"<li class="tl-row"><span class="t-body text-site-text-muted">"#,
                    &esc(&name),
                    r#"</span><span class="font-mono text-sm whitespace-pre-wrap" dir="ltr">"#,
                    &esc(&value),
                    "</span></li>",
                ]
                .concat()
            })
            .collect();
        list.set_inner_html(&rows);
    };

    let held = state.clone();
    tool.hear(move |tool, did: &Did| {
        let mut state = held.borrow_mut();
        let now = js_sys::Date::now();
        if did.field("mode") {
            *state = Clocks::default();
            for (name, value) in [("hours", "0"), ("minutes", "5"), ("seconds", "0")] {
                tool.put(name, value);
            }
            tool.put("target", &target);
            laps(tool, &state);
        } else if did.act("start") {
            state.finished = false;
            state.end = Some(now + state.paused.take().unwrap_or_else(|| chosen(tool)));
        } else if did.act("pause") {
            if let Some(end) = state.end.take() {
                state.paused = Some((end - now).max(0.0));
            }
        } else if did.act("reset") {
            (state.end, state.paused, state.finished) = (None, None, false);
        } else if did.act("sw-start") {
            state.started = Some(now);
        } else if did.act("sw-stop") {
            if let Some(from) = state.started.take() {
                state.banked += now - from;
            }
        } else if did.act("sw-lap") {
            if let Some(from) = state.started {
                let lap = state.banked + (now - from).max(0.0);
                state.laps.push(lap);
                laps(tool, &state);
            }
        } else if did.act("sw-reset") {
            (state.started, state.banked) = (None, 0.0);
            state.laps.clear();
            laps(tool, &state);
        }
        until(tool);
        timer(tool, &mut state);
        watch(tool, &state);
    });
    until(&tool);
    timer(&tool, &mut state.borrow_mut());
    watch(&tool, &state.borrow());
    let held = tool.clone();
    kit::every(50, move || {
        let Ok(mut state) = state.try_borrow_mut() else { return };
        match held.text("mode").as_str() {
            "date" => until(&held),
            "timer" => timer(&held, &mut state),
            _ => watch(&held, &state),
        }
    });
}

/// One button of the pair shows: `on` while running, `off` while not. Focus goes with the press.
fn toggle(tool: &Tool, off: &str, on: &str, running: bool) {
    let part = |act: &str| tool.get::<Element>(&["[data-act='", act, "']"].concat());
    let (Some(off), Some(on)) = (part(off), part(on)) else { return };
    let (hide, show) = if running { (off, on) } else { (on, off) };
    if hide.has_attribute("hidden") && !show.has_attribute("hidden") {
        return;
    }
    let held = document().active_element().is_some_and(|e| e.is_same_node(Some(&hide)));
    set_attr(&hide, "hidden", Some(""));
    set_attr(&show, "hidden", None);
    if held {
        crate::browser::dom::focus(&show);
    }
}

fn label(tool: &Tool, act: &str, text: &str) {
    if let Some(span) = tool.get::<Element>(&["[data-act='", act, "'] span"].concat())
        && span.text_content().as_deref() != Some(text)
    {
        span.set_text_content(Some(text));
    }
}

const NAMES: [&str; 3] = ["focus", "short", "long"];

#[derive(Default)]
struct Timer {
    state: calc::Pomodoro,
    end: Option<f64>,
    paused: Option<f64>,
    /// The page's own title, while a countdown is in its place.
    title: Option<String>,
    /// Focus, short and long break in minutes, and the focus blocks before a long one.
    settings: [f64; 4],
}

impl Timer {
    fn length(&self) -> f64 {
        self.settings[self.state.phase] * 60_000.0
    }

    fn skip(&mut self) {
        self.state = calc::next_block(self.state, self.settings[3] as u32);
    }
}

fn pomodoro(tool: Tool) {
    let timer = Rc::new(RefCell::new(Timer { settings: [25.0, 5.0, 15.0, 4.0], ..Timer::default() }));
    let draw = |tool: &Tool, timer: &mut Timer| {
        let now = js_sys::Date::now();
        if timer.end.is_some_and(|end| now >= end) {
            kit::beep();
            timer.skip();
            timer.end = Some(now + timer.length());
        }
        let left = timer.end.map_or_else(|| timer.paused.unwrap_or_else(|| timer.length()), |end| (end - now).max(0.0));
        let clock = calc::clock(left);
        let phase = tool.say(NAMES[timer.state.phase]);
        tool.out("clock", &clock);
        tool.out("phase", &phase);
        let rounds = timer.settings[3];
        let progress = tool.fill(
            "progress",
            &[
                ("n", &plain((f64::from(timer.state.completed) + 1.0).min(rounds))),
                ("rounds", &plain(rounds)),
                ("done", &plain(f64::from(timer.state.total))),
            ],
        );
        tool.out("progress", &progress);
        toggle(tool, "start", "pause", timer.end.is_some());
        label(tool, "start", &tool.say(if timer.paused.is_some() { "resume" } else { "start" }));
        // The countdown in the tab's title, to be read from another tab.
        if timer.end.is_some() {
            timer.title.get_or_insert_with(|| document().title());
            let title = [&clock, " · ", &phase].concat();
            if document().title() != title {
                document().set_title(&title);
            }
        } else if let Some(title) = timer.title.take() {
            document().set_title(&title);
        }
    };
    let held = timer.clone();
    tool.hear(move |tool, did: &Did| {
        let mut timer = held.borrow_mut();
        let now = js_sys::Date::now();
        if let Some(at) = ["focus", "short", "long", "rounds"].iter().position(|name| did.field(name)) {
            let n = or(tool.num(["focus", "short", "long", "rounds"][at]), 1.0).floor().clamp(1.0, 180.0);
            timer.settings[at] = n;
            tool.put(["focus", "short", "long", "rounds"][at], &plain(n));
            timer.paused = None;
        } else if did.act("start") {
            timer.end = Some(now + timer.paused.take().unwrap_or_else(|| timer.length()));
        } else if did.act("pause") {
            if let Some(end) = timer.end.take() {
                timer.paused = Some((end - now).max(0.0));
            }
        } else if did.act("skip") {
            let running = timer.end.is_some();
            timer.skip();
            timer.paused = None;
            timer.end = running.then(|| now + timer.length());
        } else if did.act("reset") {
            (timer.state, timer.end, timer.paused) = (calc::Pomodoro::default(), None, None);
        }
        draw(tool, &mut timer);
    });
    draw(&tool, &mut timer.borrow_mut());
    let held = tool.clone();
    kit::every(250, move || {
        if let Ok(mut timer) = timer.try_borrow_mut() {
            draw(&held, &mut timer);
        }
    });
}
