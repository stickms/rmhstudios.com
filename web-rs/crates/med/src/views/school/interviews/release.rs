//! "Favourite times" (`ReleaseTimesSection.tsx`, `release-times.ts`): the time of day each kind of result usually
//! arrives. The server writes the school's own clock with its zone named; the browser writes the reader's.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::segment;
use site_ui::i18n::use_t;

use crate::query::use_query;
use crate::ui::labels;
use crate::ui::status::{Status, StatusIcon};
use crate::views::school::facts::fmt;
use crate::web;

/// Times are shown to the nearest 5 minutes, and a window this narrow as one time.
const STEP: u32 = 5;
const AROUND_MAX: u32 = 15;
const DAY_MS: f64 = 86_400_000.0;

pub fn path(slug: &str, program: &str) -> String {
    format!("/api/medschools/schools/{}/release-times?program={program}", segment(slug))
}

#[derive(Deserialize)]
struct Window {
    start: u32,
    end: u32,
    peak: u32,
    days: u32,
    share: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kind {
    event_type: String,
    verdict: String,
    windows: Vec<Window>,
}

#[derive(Deserialize)]
struct Times {
    zone: String,
    cycles: Vec<i32>,
    types: Vec<Kind>,
}

/// The shown window: minutes on the school's clock rounded outward, its length, and its peak.
fn shown(w: &Window) -> (u32, u32, u32) {
    let start = w.start / STEP * STEP;
    let forward = (w.end + 1440 - w.start) % 1440;
    let length = (forward + w.start - start).div_ceil(STEP) * STEP;
    let peak = ((w.peak + STEP / 2) / STEP * STEP) % 1440;
    (start, length, peak)
}

/// Standard offset in hours, whether the zone moves its clocks, and its two short names.
fn zone_of(zone: &str) -> (i64, bool, &'static str, &'static str) {
    match zone {
        "America/Chicago" => (-6, true, "CST", "CDT"),
        "America/Denver" | "America/Boise" => (-7, true, "MST", "MDT"),
        "America/Phoenix" => (-7, false, "MST", "MST"),
        "America/Los_Angeles" => (-8, true, "PST", "PDT"),
        "America/Anchorage" => (-9, true, "AKST", "AKDT"),
        "Pacific/Honolulu" => (-10, false, "HST", "HST"),
        "America/Puerto_Rico" => (-4, false, "AST", "AST"),
        _ => (-5, true, "EST", "EDT"),
    }
}

/// The day since 1970 of the `n`th Sunday of a month of `year`.
fn sunday(year: i64, month: u32, n: i64) -> i64 {
    let text = format!("{year:04}-{month:02}-01T00:00:00Z");
    let first = site_ui::dates::Moment::read(&text).map_or(0, |m| m.ms().div_euclid(86_400_000));
    // 1970-01-01 was a Thursday.
    let weekday = (first + 4).rem_euclid(7);
    first + (7 - weekday) % 7 + 7 * (n - 1)
}

/// The zone's offset in ms at `ms`, and its short name: the US rule, second Sunday of March to first of November.
fn offset(zone: &str, ms: f64) -> (f64, &'static str) {
    let (hours, moves, standard, summer) = zone_of(zone);
    let base = hours as f64 * 3_600_000.0;
    let year: i64 = site_ui::dates::Moment::from_ms(ms as i64).iso()[..4].parse().unwrap_or(2026);
    // Both changes are at 2:00 on the clock in force before them.
    let from = sunday(year, 3, 2) as f64 * DAY_MS + 2.0 * 3_600_000.0 - base;
    let to = sunday(year, 11, 1) as f64 * DAY_MS + 3_600_000.0 - base;
    if moves && ms >= from && ms < to { (base + 3_600_000.0, summer) } else { (base, standard) }
}

/// The instant a minute of the day on `zone`'s clock falls on, on the day `now` is there.
fn instant(minute: u32, zone: &str, now: f64) -> f64 {
    let (at_now, _) = offset(zone, now);
    let day = ((now + at_now) / DAY_MS).floor();
    let wall = day * DAY_MS + f64::from(minute) * 60_000.0;
    let (first, _) = offset(zone, wall - at_now);
    wall - first
}

/// "2:05 PM" for a minute of a day.
fn twelve(minute: u32) -> String {
    let (hour, minute) = (minute / 60 % 24, minute % 60);
    let half = if hour < 12 { "AM" } else { "PM" };
    format!("{}:{minute:02} {half}", (hour + 11) % 12 + 1)
}

fn range(from: u32, to: u32) -> String {
    let (a, b) = (twelve(from % 1440), twelve(to % 1440));
    let same = from / 720 == to / 720 && to < 1440;
    match a.rsplit_once(' ') {
        Some((head, _)) if same => format!("{head} – {b}"),
        _ => format!("{a} – {b}"),
    }
}

#[cfg(feature = "hydrate")]
fn reader(from: f64, to: Option<f64>) -> String {
    use site_ui::i18n::Locale;
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"hour".into(), &"numeric".into());
    let _ = js_sys::Reflect::set(&options, &"minute".into(), &"2-digit".into());
    let locales = js_sys::Array::of1(&Locale::current().code.into());
    let formatter = js_sys::Intl::DateTimeFormat::new(&locales, &options);
    let format = formatter.format();
    let say = |ms: f64| {
        let date = js_sys::Date::new(&ms.into());
        format.call1(&wasm_bindgen::JsValue::NULL, &date).ok().and_then(|v| v.as_string()).unwrap_or_default()
    };
    let Some(to) = to else { return say(from) };
    // `formatRange` says a half of the day once, but prints the dates when the ends fall on different days.
    let (a, b) = (js_sys::Date::new(&from.into()), js_sys::Date::new(&to.into()));
    let ranged = (a.to_date_string() == b.to_date_string())
        .then(|| {
            use wasm_bindgen::JsCast;
            let call = js_sys::Reflect::get(&formatter, &"formatRange".into()).ok()?;
            call.dyn_into::<js_sys::Function>().ok()?.call2(&formatter, &a, &b).ok()?.as_string()
        })
        .flatten();
    ranged.unwrap_or_else(|| format!("{} – {}", say(from), say(to)))
}

#[cfg(feature = "hydrate")]
fn reader_zone_name(now: f64) -> String {
    use site_ui::i18n::Locale;
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"timeZoneName".into(), &"short".into());
    let _ = js_sys::Reflect::set(&options, &"hour".into(), &"numeric".into());
    let locales = js_sys::Array::of1(&Locale::current().code.into());
    let formatter = js_sys::Intl::DateTimeFormat::new(&locales, &options);
    let parts = formatter.format_to_parts(&js_sys::Date::new(&now.into()));
    parts
        .iter()
        .find(|p| {
            js_sys::Reflect::get(p, &"type".into()).ok().and_then(|v| v.as_string()).as_deref() == Some("timeZoneName")
        })
        .and_then(|p| js_sys::Reflect::get(&p, &"value".into()).ok()?.as_string())
        .unwrap_or_default()
}

/// A window's words (main, peak, whether it is one time): on the reader's clock once `local`, else on the school's.
fn window_text(w: &Window, zone: &str, now: f64, local: bool) -> (String, String, bool) {
    let (start, length, peak) = shown(w);
    let around = length <= AROUND_MAX;
    #[cfg(feature = "hydrate")]
    if local {
        let from = instant(start, zone, now);
        let peak = reader(instant(peak, zone, now), None);
        let main = if around { peak.clone() } else { reader(from, Some(from + f64::from(length) * 60_000.0)) };
        return (main, peak, around);
    }
    let _ = (zone, now, local, instant);
    let peak = twelve(peak);
    let main = if around { peak.clone() } else { range(start, start + length) };
    (main, peak, around)
}

fn section(data: &Times, local: bool) -> Option<AnyView> {
    let t = use_t("medschools");
    let shown: Vec<&Kind> = data.types.iter().filter(|x| x.verdict != "thin").collect();
    if shown.is_empty() {
        return None;
    }
    let now = web::now();
    let school_zone = || offset(&data.zone, now).1.to_owned();
    #[cfg(feature = "hydrate")]
    let zone_name = if local { reader_zone_name(now) } else { school_zone() };
    #[cfg(not(feature = "hydrate"))]
    let zone_name = school_zone();
    let intro = if local {
        t.s("release-intro-local", "When results usually arrive, in your time ({{zone}}).")
    } else {
        t.s("release-intro-school", "When results usually arrive, on the school's clock ({{zone}}).")
    }
    .replace("{{zone}}", &zone_name);
    let method = t
        .s(
            "release-method",
            "Found from the times members reported them, so they run a little after the email. Last {{n}} cycles; Admit.org and Student Doctor Network.",
        )
        .replace("{{n}}", &fmt::number(data.cycles.len() as f64));
    let rows = shown
        .into_iter()
        .map(|x| {
            let status = Status::of(&x.event_type);
            let words = status.map(|s| format!("medapp-status-text medapp-status--{}", s.stem()));
            let body = if x.verdict == "spread" {
                view! {
                    <p class="medapp-meta medapp-release__spread">
                        {t.s("release-spread", "No favorite time: reports are spread through the day")}
                    </p>
                }
                .into_any()
            } else {
                view! {
                    <ul class="medapp-release__windows">
                        {x
                            .windows
                            .iter()
                            .map(|w| {
                                let (main, peak, around) = window_text(w, &data.zone, now, local);
                                let main = if around {
                                    t.s("release-around", "Around {{time}}").replace("{{time}}", &main)
                                } else {
                                    main
                                };
                                let days = t
                                    .count(
                                        "release-days",
                                        "seen on {{n}} day",
                                        "seen on {{n}} days",
                                        w.days as usize,
                                    )
                                    .replace("{{n}}", &fmt::number(f64::from(w.days)));
                                let meta = [
                                    (!around)
                                        .then(|| {
                                            t.s("release-peak", "most around {{time}}").replace("{{time}}", &peak)
                                        }),
                                    Some(
                                        t.s("release-share", "{{pct}} of reports")
                                            .replace("{{pct}}", &fmt::percent(w.share, 0)),
                                    ),
                                    Some(days),
                                ]
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>()
                                    .join(" · ");
                                view! {
                                    <li>
                                        <span class="medapp-release__time" dir="auto">
                                            {main}
                                        </span>
                                        <span class="medapp-meta">{meta}</span>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                .into_any()
            };
            view! {
                <li class="medapp-release__row">
                    <span class="medapp-release__type">
                        {status.map(|status| view! { <StatusIcon status=status size="sm" /> })}
                        <span class=words>{labels::event(&x.event_type)}</span>
                    </span>
                    {body}
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <section aria-labelledby="medschools-release" class="medapp-section medapp-section--panel">
                <h2 id="medschools-release" class="medapp-h2">
                    {t.s("release-heading", "Favorite times")}
                </h2>
                <p class="medapp-meta">{intro} " " {method}</p>
                <ul class="medapp-list medapp-release">{rows}</ul>
            </section>
        }
        .into_any(),
    )
}

/// Nothing while loading, on an error, and when no type has enough timed reports.
#[component]
pub fn ReleaseTimesSection(slug: String, program: Signal<&'static str>) -> impl IntoView {
    let query = use_query::<Times>(move || Some(path(&slug, program.get())));
    let local = RwSignal::new(false);
    Effect::new(move || local.set(true));
    move || query.data.get().and_then(|data| section(&data, local.get()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_round_outward() {
        let w = Window { start: 1438, end: 12, peak: 3, days: 2, share: 0.5 };
        assert_eq!(shown(&w), (1435, 20, 5));
        assert_eq!(range(840, 880), "2:00 – 2:40 PM");
        assert_eq!(range(1435, 1455), "11:55 PM – 12:15 AM");
    }

    #[test]
    fn us_clocks_move_on_their_sundays() {
        let at = |text: &str| site_ui::dates::Moment::read(text).unwrap().ms() as f64;
        assert_eq!(offset("America/New_York", at("2026-03-08T06:59:00Z")).1, "EST");
        assert_eq!(offset("America/New_York", at("2026-03-08T07:00:00Z")).1, "EDT");
        assert_eq!(offset("America/Chicago", at("2026-11-01T07:00:00Z")).1, "CST");
        assert_eq!(offset("America/Phoenix", at("2026-07-01T00:00:00Z")).1, "MST");
        assert_eq!(instant(14 * 60, "America/New_York", at("2026-12-30T12:00:00Z")), at("2026-12-30T19:00:00Z"));
    }
}
