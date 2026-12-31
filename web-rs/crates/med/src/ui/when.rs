//! Times and numbers in the reader's language (`EventTime.tsx`, `event-time.ts`, `LatestStatus.tsx`, `WaveNote.tsx`).
//! The server writes the UTC day; the browser, which draws anew, writes how long ago and the exact local time.

use std::sync::atomic::{AtomicUsize, Ordering};

use leptos::prelude::*;
use site_ui::dates::Day;
use site_ui::dates::Moment;
#[cfg(feature = "hydrate")]
use site_ui::i18n::Locale;
use site_ui::i18n::use_t;

use super::labels;
use super::status::{Status, StatusIcon};
use crate::engine::listing::Latest;

thread_local! {
    /// The clock relative times are read against; the browser moves it each minute.
    static NOW: ArcRwSignal<f64> = ArcRwSignal::new(0.0);
    static TICKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn clock() -> ArcRwSignal<f64> {
    let now = NOW.with(Clone::clone);
    if cfg!(feature = "hydrate") && !TICKING.replace(true) {
        now.set(crate::web::now());
        tick();
    }
    now
}

fn tick() {
    crate::web::later(60_000, || {
        NOW.with(|now| now.set(crate::web::now()));
        tick();
    });
}

/// `Dec 28`, of the UTC day of `iso` (a moment or a bare day).
pub fn utc_day(iso: &str) -> String {
    let full = if iso.len() == 10 { format!("{iso}T00:00:00Z") } else { iso.to_owned() };
    Moment::read(&full).map_or_else(|| iso.to_owned(), |m| written(m, Day::Short))
}

/// The UTC day of `moment` as the page's language writes it: `Intl`'s in the browser, as React asks it.
pub fn written(moment: Moment, form: Day) -> String {
    #[cfg(feature = "hydrate")]
    {
        let pairs: &[(&str, &str)] = match form {
            Day::Short => &[("month", "short"), ("day", "numeric"), ("timeZone", "UTC")],
            Day::Medium => &[("year", "numeric"), ("month", "short"), ("day", "numeric"), ("timeZone", "UTC")],
            Day::Long => &[("year", "numeric"), ("month", "long"), ("day", "numeric"), ("timeZone", "UTC")],
            Day::Month => &[("year", "numeric"), ("month", "long"), ("timeZone", "UTC")],
        };
        let date = js_sys::Date::new(&(moment.ms() as f64).into());
        date.to_locale_date_string(Locale::current().code, &options(pairs)).into()
    }
    #[cfg(not(feature = "hydrate"))]
    moment.day(form)
}

#[cfg(feature = "hydrate")]
fn options(pairs: &[(&str, &str)]) -> wasm_bindgen::JsValue {
    let object = js_sys::Object::new();
    for (name, value) in pairs {
        let _ = js_sys::Reflect::set(&object, &(*name).into(), &(*value).into());
    }
    object.into()
}

/// "3 days ago", as `lib/i18n/relative-time.ts` writes it.
fn relative(iso: &str, now: f64) -> Option<String> {
    #[cfg(feature = "hydrate")]
    {
        const UNITS: [(f64, &str); 5] =
            [(31_536_000.0, "year"), (2_592_000.0, "month"), (86_400.0, "day"), (3_600.0, "hour"), (60.0, "minute")];
        let seconds = ((Moment::read(iso)?.ms() as f64 - now) / 1000.0).round();
        let (size, unit) = UNITS.into_iter().find(|(size, _)| seconds.abs() >= *size).unwrap_or((1.0, "second"));
        let locales = js_sys::Array::of1(&Locale::current().code.into());
        let options = js_sys::Object::from(options(&[("numeric", "auto")]));
        Some(
            js_sys::Intl::RelativeTimeFormat::new(&locales, &options)
                .format((seconds / size + 0.5).floor(), unit)
                .into(),
        )
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (iso, now);
        None
    }
}

/// The tooltip's words: the full calendar date for a day-only event, else the reader's local time with its zone.
/// Empty on the server, which does not know the zone.
fn exact(iso: &str, day_only: bool) -> Option<String> {
    #[cfg(feature = "hydrate")]
    {
        let locale = Locale::current().code;
        if day_only {
            let date = js_sys::Date::new(&format!("{}T00:00:00Z", iso.get(..10)?).into());
            let options = options(&[("dateStyle", "full"), ("timeZone", "UTC")]);
            return Some(date.to_locale_date_string(locale, &options).into());
        }
        let options = options(&[
            ("weekday", "short"),
            ("year", "numeric"),
            ("month", "short"),
            ("day", "numeric"),
            ("hour", "numeric"),
            ("minute", "2-digit"),
            ("timeZoneName", "short"),
        ]);
        Some(js_sys::Date::new(&iso.into()).to_locale_string(locale, &options).into())
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (iso, day_only);
        None
    }
}

/// `Intl.NumberFormat(locale)`.
pub fn number(n: u64) -> String {
    #[cfg(feature = "hydrate")]
    return js_sys::Number::from(n as f64).to_locale_string(Locale::current().code).into();
    #[cfg(not(feature = "hydrate"))]
    {
        let digits = n.to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        out
    }
}

/// Shown or not, and pinned by a press (so the pointer leaving does not hide it).
#[derive(Clone, Copy, Default, PartialEq)]
struct Tip {
    open: bool,
    pinned: bool,
}

#[derive(Clone, Copy)]
enum On {
    Show,
    Leave,
    Press,
    Hide,
}

fn next(s: Tip, on: On) -> Tip {
    match on {
        On::Show if s.open => s,
        On::Show => Tip { open: true, pinned: false },
        On::Leave if s.pinned => s,
        On::Press if !(s.open && s.pinned) => Tip { open: true, pinned: true },
        On::Leave | On::Press | On::Hide => Tip::default(),
    }
}

/// A short event date with the exact time on hover, focus or tap. `nested` (inside another control) has no focus stop
/// of its own and carries the exact time as its title.
#[component]
pub fn EventTime(
    #[prop(into)] iso: String,
    day_only: bool,
    #[prop(default = false)] relative: bool,
    #[prop(default = false)] nested: bool,
    /// The tooltip lines up with the end edge.
    #[prop(default = false)]
    end: bool,
    #[prop(default = "")] class: &'static str,
    /// Instead of the day or the time ago.
    #[prop(optional, into)]
    text: Option<String>,
) -> impl IntoView {
    static IDS: AtomicUsize = AtomicUsize::new(0);
    let day = iso.get(..10).unwrap_or(&iso).to_owned();
    let stamp = if day_only { day.clone() } else { iso.clone() };
    let now = (relative && !day_only && text.is_none()).then(clock);
    let visible = {
        let iso = iso.clone();
        move || {
            text.clone().unwrap_or_else(|| {
                now.as_ref().and_then(|now| self::relative(&iso, now.get())).unwrap_or_else(|| utc_day(&day))
            })
        }
    };
    let exact = exact(&iso, day_only);
    let no_time = use_t("medschools").s("event-time-no-time", "No time reported");
    if nested {
        let title = exact.map(|e| if day_only { format!("{e} · {no_time}") } else { e });
        return view! {
            <time datetime=stamp class=class title=title>
                {visible}
            </time>
        }
        .into_any();
    }
    let id = format!("medapp-when-{}-tip", IDS.fetch_add(1, Ordering::Relaxed));
    let tip = RwSignal::new(Tip::default());
    let on = move |what: On| tip.update(|s| *s = next(*s, what));
    view! {
        <span class=if end { "medapp-when medapp-when--end" } else { "medapp-when" }>
            <time
                datetime=stamp
                tabindex="0"
                aria-describedby=id.clone()
                class=format!("medapp-when__time {class}")
                on:pointerenter=move |e: leptos::ev::PointerEvent| {
                    if e.pointer_type() == "mouse" {
                        on(On::Show);
                    }
                }
                on:pointerleave=move |e: leptos::ev::PointerEvent| {
                    if e.pointer_type() == "mouse" {
                        on(On::Leave);
                    }
                }
                on:focus=move |_| on(On::Show)
                on:blur=move |_| on(On::Hide)
                on:click=move |_| on(On::Press)
                on:keydown=move |e: leptos::ev::KeyboardEvent| {
                    if e.key() == "Escape" && tip.get_untracked().open {
                        e.stop_propagation();
                        on(On::Hide);
                    }
                }
            >
                {visible}
            </time>
            <span id=id role="tooltip" class="medapp-when__tip" hidden=move || !tip.get().open>
                {exact
                    .map(|exact| {
                        view! {
                            <span>{exact}</span>
                            {day_only.then(|| view! { <span class="medapp-when__note">{no_time}</span> })}
                        }
                    })}
            </span>
        </span>
    }
    .into_any()
}

/// A school's newest public status at the end of its row: the words with how long ago under them, then the disc.
#[component]
pub fn LatestStatus(latest: Latest) -> impl IntoView {
    let status = Status::of(&latest.event_type);
    let words = labels::event(&latest.event_type);
    view! {
        <span class="medapp-latest" data-latest=latest.event_type.clone()>
            <span class="medapp-latest__text">
                <span class=format!(
                    "medapp-status-text medapp-status--{} medapp-latest__label",
                    status.map_or("", Status::stem),
                )>{words}</span>
                <EventTime
                    iso=latest.occurred_at
                    day_only=latest.day_only
                    relative=true
                    end=true
                    class="medapp-latest__when"
                />
            </span>
            {status.map(|status| view! { <StatusIcon status=status size="sm" class="medapp-latest__disc" /> })}
        </span>
    }
}

/// "Waves: Nov 4 (41 invites), Oct 28 (37 invites)": the three latest of `(date, count)`, newest first. Nothing when
/// there is none.
#[component]
pub fn WaveNote(waves: Vec<(String, u64)>) -> impl IntoView {
    let t = use_t("medschools");
    let mut waves = waves;
    waves.sort_by(|a, b| b.0.cmp(&a.0));
    let items: Vec<String> = waves
        .into_iter()
        .take(3)
        .map(|(date, count)| {
            t.count("wave-note-item", "{{date}} ({{n}} invite)", "{{date}} ({{n}} invites)", count as usize)
                .replace("{{date}}", &utc_day(&date))
                .replace("{{n}}", &number(count))
        })
        .collect();
    (!items.is_empty())
        .then(|| view! { <p class="medapp-sub">{t.s("wave-note", "Waves: {{list}}").replace("{{list}}", &unit_list(&items))}</p> })
}

/// `Intl.ListFormat(locale, { type: 'unit', style: 'short' })`.
fn unit_list(items: &[String]) -> String {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        let listed = || -> Option<String> {
            let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
            let ctor = js_sys::Reflect::get(&intl, &"ListFormat".into()).ok()?;
            let args =
                js_sys::Array::of2(&Locale::current().code.into(), &options(&[("type", "unit"), ("style", "short")]));
            let format = js_sys::Reflect::construct(ctor.unchecked_ref::<js_sys::Function>(), &args).ok()?;
            let write = js_sys::Reflect::get(&format, &"format".into()).ok()?;
            let array: js_sys::Array = items.iter().map(|i| wasm_bindgen::JsValue::from_str(i)).collect();
            write.unchecked_ref::<js_sys::Function>().call1(&format, &array).ok()?.as_string()
        };
        if let Some(listed) = listed() {
            return listed;
        }
    }
    items.join(", ")
}
