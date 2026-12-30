//! The schedule reader and builder, the time-zone board, the locale showcase and the calculator at work. Time zones and
//! locales are the browser's own `Intl`; the rules are `calc/tool/clock/`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::{Array, Object};
use leptos::prelude::window;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Element;

use super::kit::{self, Did, Tool, call, construct, date, get, global, intl, plain, string};
use crate::browser::dom::{all, find, set_attr};
use crate::browser::page_locale;
use crate::calc::tool::clock::{calc as sums, cron, locale as showcase, zones};
use crate::calc::toolbox::time::{Date, days, parse_date};

const DAY_MS: f64 = 86_400_000.0;

pub fn attach() {
    for (slug, attach) in [
        ("cron", schedule as fn(Tool)),
        ("cron-builder", builder),
        ("timezones", timezones),
        ("locale", locales),
        ("calc", calculator),
    ] {
        if let Some(tool) = kit::tool(slug) {
            attach(tool);
        }
    }
}

/// Writes `html` into the place `data-o="name"`, where it differs from what was last written there.
fn fill_in(tool: &Tool, selector: &str, html: &str) {
    if let Some(element) = tool.get::<Element>(selector) {
        element.set_inner_html(html);
    }
}

fn utc_date(year: i64, month: i64, day: i64) -> f64 {
    days(Date { year, month, day }) as f64 * DAY_MS
}

// --- Schedules ----------------------------------------------------------------------------------------------------

/// The reader's own wall clock.
struct Local;

impl cron::Clock for Local {
    fn parts(&self, ms: f64) -> cron::Parts {
        let d = js_sys::Date::new(&ms.into());
        cron::Parts {
            year: i64::from(d.get_full_year()),
            month: d.get_month() + 1,
            day: d.get_date(),
            hour: d.get_hours(),
            minute: d.get_minutes(),
            weekday: d.get_day(),
        }
    }

    fn next_day(&self, p: &cron::Parts) -> f64 {
        js_sys::Date::new_with_year_month_day(p.year as u32, p.month as i32 - 1, p.day as i32 + 1).get_time()
    }
}

/// When a run is, in full.
fn moment(ms: f64, utc: bool) -> String {
    let mut options = vec![("dateStyle", "full"), ("timeStyle", "short")];
    if utc {
        options.push(("timeZone", "UTC"));
    }
    date(ms, &options)
}

/// The names of the months and the days, for the fields that have them.
fn names(field: usize) -> Vec<String> {
    let short = |ms: f64, part: &str| date(ms, &[(part, "short"), ("timeZone", "UTC")]);
    match field {
        cron::MONTH => (1..=12).map(|m| short(utc_date(2024, m, 1), "month")).collect(),
        // 7 January 2024 was a Sunday.
        cron::WEEKDAY => (0..7).map(|d| short(utc_date(2024, 1, 7 + d), "weekday")).collect(),
        _ => Vec::new(),
    }
}

fn fault(tool: &Tool, error: &cron::Error) -> String {
    let field = |f: &usize| tool.say(&["field-", cron::FIELDS[*f]].concat());
    match error {
        cron::Error::FieldCount(n) => tool.count("count", *n as f64, &[]),
        cron::Error::BadValue(f, token) => tool.fill("err-value", &[("field", &field(f)), ("token", token)]),
        cron::Error::OutOfRange(f, token, min, max) => tool.fill(
            "err-range",
            &[("field", &field(f)), ("token", token), ("min", &min.to_string()), ("max", &max.to_string())],
        ),
        cron::Error::BadStep(f, token) => tool.fill("err-step", &[("field", &field(f)), ("token", token)]),
        cron::Error::UnknownMacro(token) => tool.fill("err-macro", &[("token", token)]),
    }
}

fn schedule_draw(tool: &Tool, labels: &[Vec<String>; 5]) {
    let parsed = cron::parse(&tool.text("expr"));
    tool.invalid("expr", parsed.is_err());
    let error = parsed.as_ref().err().map(|e| fault(tool, e));
    tool.error("error", error.as_deref());
    tool.show("ok", parsed.is_ok());
    let Ok(schedule) = parsed else { return };
    for (i, field) in cron::FIELDS.iter().enumerate() {
        let written = if schedule.wildcard[i] {
            tool.say("every")
        } else {
            let one = |v: &u32| {
                let at = (*v - u32::from(i == cron::MONTH)) as usize;
                labels[i].get(at).cloned().unwrap_or_else(|| v.to_string())
            };
            schedule.fields[i].iter().map(one).collect::<Vec<_>>().join(", ")
        };
        tool.out(&["said-", field].concat(), &written);
        let holes = cron::holes(i, Some(&schedule), &labels[i]);
        fill_in(tool, &["[data-field-holes='", field, "']"].concat(), &holes);
    }
    tool.show("or-rule", !schedule.wildcard[cron::DAY] && !schedule.wildcard[cron::WEEKDAY]);
    let utc = tool.text("zone") == "utc";
    let now = js_sys::Date::now();
    let runs = if utc {
        cron::next_runs(&schedule, now, 8, &cron::Utc, 5)
    } else {
        cron::next_runs(&schedule, now, 8, &Local, 5)
    };
    tool.show("never", runs.is_empty());
    let rows: String = runs
        .iter()
        .map(|run| format!(r#"<li class="t-body rule-row">{}</li>"#, crate::calc::html::esc(&moment(*run, utc))))
        .collect();
    fill_in(tool, "[data-o='runs']", &rows);
}

/// The query `name` of this page's address.
fn query(name: &str) -> Option<String> {
    let search = window().location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search).ok()?.get(name)
}

/// An expression that reads is kept in the address, to be sent on.
fn keep(expression: &str) {
    let (Ok(history), Ok(params)) = (window().history(), web_sys::UrlSearchParams::new()) else { return };
    params.set("expr", expression);
    let address = format!("?{}", String::from(params.to_string()));
    let state = history.state().unwrap_or(JsValue::NULL);
    let _ = history.replace_state_with_url(&state, "", Some(&address));
}

fn schedule(tool: Tool) {
    // Only an expression that reads opens the page.
    if let Some(shared) = query("expr").filter(|e| e.encode_utf16().count() <= 200 && cron::parse(e).is_ok()) {
        tool.put("expr", &shared);
    }
    let labels: Rc<[Vec<String>; 5]> = Rc::new(std::array::from_fn(names));
    schedule_draw(&tool, &labels);
    tool.hear(move |tool, did: &Did| {
        if did.field("expr") {
            let typed = tool.text("expr");
            if cron::parse(&typed).is_ok() {
                keep(typed.trim());
            }
        }
        schedule_draw(tool, &labels);
    });
}

// --- The builder --------------------------------------------------------------------------------------------------

fn choose_pick(tool: &Tool, name: &str, value: &str) {
    let Some(trigger) = tool.get::<Element>(&["[data-f='", name, "']"].concat()) else { return };
    let list = trigger.get_attribute("data-options").unwrap_or_default();
    let list: Vec<(String, String)> = serde_json::from_str(&list).unwrap_or_default();
    let label = list.iter().find(|(v, _)| v == value).map(|(_, l)| l.clone()).unwrap_or_default();
    set_attr(&trigger, "data-value", Some(value));
    if let Some(shown) = trigger.first_element_child() {
        shown.set_text_content(Some(&label));
    }
}

fn choices(tool: &Tool) -> [cron::Choice; 5] {
    std::array::from_fn(|i| {
        let name = |part: &str| format!("{}-{part}", cron::FIELDS[i]);
        let step = tool.num(&name("step"));
        cron::Choice {
            mode: cron::Mode::read(&tool.text(&name("mode"))),
            step: if step == 0.0 || step.is_nan() { 1.0 } else { step },
            values: tool
                .text(&name("values"))
                .split(',')
                .filter(|v| !v.trim().is_empty())
                .map(kit::to_number)
                .filter(|v| v.is_finite() && v.fract() == 0.0)
                .map(|v| v as i64)
                .collect(),
            from: tool.num(&name("from")),
            to: tool.num(&name("to")),
        }
    })
}

fn build_draw(tool: &Tool) {
    let chosen = choices(tool);
    for (i, field) in cron::FIELDS.iter().enumerate() {
        for mode in cron::MODES.iter().skip(1) {
            tool.show(&[field, "-", mode].concat(), chosen[i].mode.id() == *mode);
        }
        tool.out(&["token-", field].concat(), &cron::field_text(i, &chosen[i]));
    }
    let expression = cron::build(&chosen);
    tool.out("expression", &expression);
    tool.copies("expression", Some(&expression));
    let runs =
        cron::parse(&expression).map(|c| cron::next_runs(&c, js_sys::Date::now(), 5, &Local, 5)).unwrap_or_default();
    let label = tool.say("next");
    let rows: String = runs
        .iter()
        .enumerate()
        .map(|(i, run)| {
            format!(
                r#"<div class="tl-row"><span class="t-body text-site-text-muted">{}</span><span class="min-w-0 text-end text-sm">{}</span></div>"#,
                if i == 0 { crate::calc::html::esc(&label) } else { String::new() },
                crate::calc::html::esc(&moment(*run, false))
            )
        })
        .collect();
    fill_in(tool, "[data-o='runs']", &rows);
}

fn builder(tool: Tool) {
    build_draw(&tool);
    tool.hear(|tool, did: &Did| {
        if did.field("preset") {
            let id = tool.text("preset");
            if !cron::PRESETS.contains(&id.as_str()) {
                return;
            }
            for (i, c) in cron::preset(&id).iter().enumerate() {
                let name = |part: &str| format!("{}-{part}", cron::FIELDS[i]);
                choose_pick(tool, &name("mode"), c.mode.id());
                tool.put(&name("step"), &plain(c.step));
                let values = c.values.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
                tool.put(&name("values"), &values);
                tool.put(&name("from"), &plain(c.from));
                tool.put(&name("to"), &plain(c.to));
            }
            // It is a place to start from, not a setting: it shows its own words again.
            choose_pick(tool, "preset", "");
        }
        build_draw(tool);
    });
}

// --- Time zones ---------------------------------------------------------------------------------------------------

fn options(pairs: &[(&str, &str)]) -> Object {
    kit::object(pairs).unchecked_into()
}

/// A formatter that reads the wall clock of `zone`; None for no zone.
fn reader(zone: &str) -> Option<JsValue> {
    let ctor = get(&global("Intl")?, "DateTimeFormat");
    let asked = Object::new();
    for (name, value) in [
        ("timeZone", zone),
        ("year", "numeric"),
        ("month", "2-digit"),
        ("day", "2-digit"),
        ("hour", "2-digit"),
        ("minute", "2-digit"),
        ("second", "2-digit"),
    ] {
        kit::set(&asked, name, &value.into());
    }
    kit::set(&asked, "hour12", &false.into());
    construct(&ctor, &["en-US".into(), asked.into()])
}

#[derive(Default)]
struct Readers(RefCell<HashMap<String, Option<JsValue>>>);

impl Readers {
    fn of(&self, zone: &str) -> Option<JsValue> {
        if let Some(known) = self.0.borrow().get(zone) {
            return known.clone();
        }
        let made = reader(zone);
        // What is half typed is not kept.
        if made.is_some() {
            self.0.borrow_mut().insert(zone.to_owned(), made.clone());
        }
        made
    }
}

fn wall(format: &JsValue, ms: f64) -> zones::Wall {
    let parts: Array = call(format, "formatToParts", &[js_sys::Date::new(&ms.into()).into()])
        .and_then(|v| v.dyn_into().ok())
        .unwrap_or_default();
    let mut read: HashMap<String, i64> = HashMap::new();
    for part in parts.iter() {
        if let Ok(value) = string(&part, "value").parse() {
            read.insert(string(&part, "type"), value);
        }
    }
    let of = |name: &str| read.get(name).copied().unwrap_or_default();
    zones::Wall {
        year: of("year"),
        month: of("month"),
        day: of("day"),
        // Some browsers write midnight as 24.
        hour: of("hour") % 24,
        minute: of("minute"),
        second: of("second"),
    }
}

fn all_zones() -> Vec<String> {
    let listed = global("Intl")
        .and_then(|intl| call(&intl, "supportedValuesOf", &["timeZone".into()]))
        .and_then(|list| list.dyn_into::<Array>().ok())
        .map(|list| list.iter().filter_map(|z| z.as_string()).collect::<Vec<_>>());
    let mut list = listed.unwrap_or_else(|| zones::FALLBACK_ZONES.map(str::to_owned).to_vec());
    if !list.iter().any(|z| z == "UTC") {
        list.insert(0, "UTC".to_owned());
    }
    list
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

struct Board {
    readers: Readers,
    listed: RefCell<Vec<String>>,
    all: Vec<String>,
}

/// The zone that what was typed names: one the browser lists, or one it reads under another name (some list
/// `Asia/Calcutta` and read `Asia/Kolkata` too).
fn named(typed: &str, board: &Board) -> Option<String> {
    zones::find(typed, &board.all).cloned().or_else(|| {
        let name = typed.trim().replace(' ', "_");
        let read = board.readers.of(&name).filter(|_| name.contains('/'))?;
        let resolved = call(&read, "resolvedOptions", &[]).map(|o| string(&o, "timeZone")).unwrap_or_default();
        Some(if resolved.eq_ignore_ascii_case(&name) { resolved } else { zones::capitalised(&name) })
    })
}

fn keep_zones(board: &Board) {
    if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(&*board.listed.borrow())) {
        let _ = storage.set_item(zones::STORAGE_KEY, &json);
    }
}

fn set_to_now(tool: &Tool, board: &Board, zone: &str) {
    let Some(format) = board.readers.of(zone) else { return };
    let w = wall(&format, js_sys::Date::now());
    tool.put("date", &format!("{:04}-{:02}-{:02}", w.year, w.month, w.day));
    tool.put("time", &format!("{:02}:{:02}", w.hour, w.minute));
}

fn board_draw(tool: &Tool, board: &Board) {
    let source = tool.text("source");
    let format = board.readers.of(&source);
    tool.invalid("source", format.is_none());
    tool.error("unknown", format.is_none().then_some(""));
    let mut time = tool.text("time");
    time.truncate(5);
    let typed = parse_date(&tool.text("date"))
        .zip(time.split_once(':').and_then(|(h, m)| Some((h.parse::<i64>().ok()?, m.parse::<i64>().ok()?))));
    let listed = board.listed.borrow();
    tool.disable("add", listed.len() >= zones::MAX_ZONES);
    let chosen = format.zip(typed);
    tool.show("board", chosen.is_some());
    let Some((format, (day, (hour, minute)))) = chosen else {
        tool.show("gap", false);
        return;
    };
    let at = zones::Wall { year: day.year, month: day.month, day: day.day, hour, minute, second: 0 };
    let instant = zones::to_utc(at, &|ms| wall(&format, ms));
    let there = wall(&format, instant);
    let skipped = there.hour != hour || there.minute != minute;
    tool.show("gap", skipped);
    if skipped {
        tool.out("gap", &tool.fill("gap", &[("time", &format!("{:02}:{:02}", there.hour, there.minute))]));
    }
    let rows: String = listed
        .iter()
        .filter_map(|zone| {
            let format = board.readers.of(zone)?;
            let read = |ms: f64| wall(&format, ms);
            let here = read(instant);
            let shift = zones::day_difference(&there, &here);
            let part = tool.say(&["part-", zones::day_part(here.hour).id()].concat());
            let offset = zones::format_offset(zones::offset_minutes(instant, &read));
            let mut said = date(
                utc_date(here.year, here.month, here.day),
                &[("weekday", "short"), ("day", "numeric"), ("month", "short"), ("timeZone", "UTC")],
            );
            if shift != 0 {
                let sign = if shift > 0 { '+' } else { '−' };
                said = format!("{said} ({sign}{})", shift.abs());
            }
            let hours = (-12..12)
                .map(|i| {
                    let hour = read(instant + f64::from(i) * 3_600_000.0).hour;
                    (hour, zones::day_part(hour))
                })
                .collect();
            Some(zones::row(&zones::Row {
                zone: zone.clone(),
                meta: format!("{offset} · {part}"),
                time: format!("{:02}:{:02}", here.hour, here.minute),
                day: said,
                hours,
                remove: tool.fill("remove", &[("zone", &zones::label(zone))]),
            }))
        })
        .collect();
    fill_in(tool, "[data-o='board']", &rows);
}

fn timezones(tool: Tool) {
    let all_zones = all_zones();
    if let Some(list) = tool.get::<Element>("[data-o='zones']") {
        let options: String =
            all_zones.iter().map(|z| format!(r#"<option value="{}"></option>"#, crate::calc::html::esc(z))).collect();
        list.set_inner_html(&options);
    }
    let own = intl("DateTimeFormat", "en-US", &[])
        .and_then(|f| call(&f, "resolvedOptions", &[]))
        .map(|o| string(&o, "timeZone"))
        .filter(|z| !z.is_empty())
        .unwrap_or_else(|| "UTC".to_owned());
    let readers = Readers::default();
    let json = storage().and_then(|s| s.get_item(zones::STORAGE_KEY).ok().flatten());
    let listed = zones::saved(json.as_deref(), |zone| readers.of(zone).is_some());
    let board = Rc::new(Board { readers, listed: RefCell::new(listed), all: all_zones });
    tool.put("source", &own);
    set_to_now(&tool, &board, &own);
    board_draw(&tool, &board);
    tool.hear(move |tool, did: &Did| {
        if did.act("now") {
            set_to_now(tool, &board, &tool.text("source"));
        } else if did.act("remove") {
            let zone = did.on.closest("[data-zone]").ok().flatten().and_then(|row| row.get_attribute("data-zone"));
            let Some(zone) = zone else { return };
            let at = board.listed.borrow().iter().position(|z| *z == zone).unwrap_or(0);
            board.listed.borrow_mut().retain(|z| *z != zone);
            keep_zones(&board);
            board_draw(tool, &board);
            // The focus goes on to the next zone's button, or to the field that adds one.
            let left = all::<web_sys::HtmlElement>(&tool.root, "[data-act='remove']");
            let next = left.get(at).or_else(|| left.last()).cloned().or_else(|| tool.get("[data-f='adding']"));
            if let Some(next) = next {
                let _ = next.focus();
            }
            return;
        } else if did.act("submit") {
            if let Some(zone) = named(&tool.text("adding"), &board) {
                let mut listed = board.listed.borrow_mut();
                if !listed.iter().any(|z| z.eq_ignore_ascii_case(&zone)) && listed.len() < zones::MAX_ZONES {
                    listed.push(zone);
                    drop(listed);
                    keep_zones(&board);
                }
            }
            tool.put("adding", "");
        } else if did.field("adding") {
            return;
        }
        board_draw(tool, &board);
    });
}

// --- Locales ------------------------------------------------------------------------------------------------------

/// A locale's name for a language, in `inside`'s words.
fn language(inside: &str, locale: &str) -> String {
    intl("DisplayNames", inside, &[("type", "language")])
        .and_then(|names| call(&names, "of", &[locale.into()]))
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| locale.to_owned())
}

struct Given {
    value: f64,
    currency: String,
    instant: f64,
    items: Vec<String>,
}

/// `value` as `locale` writes it; None where this browser cannot.
fn format_for(locale: &str, kind: &str, given: &Given) -> Option<String> {
    let make = |name: &str, asked: &Object| {
        let ctor = get(&global("Intl")?, name);
        construct(&ctor, &[locale.into(), asked.into()])
    };
    let said = |format: Option<JsValue>, method: &str, args: &[JsValue]| call(&format?, method, args)?.as_string();
    let number = |asked: Object, value: f64| said(make("NumberFormat", &asked), "format", &[value.into()]);
    let when = |name: &str, style: &str| {
        let asked = options(&[(name, style), ("timeZone", "UTC")]);
        said(make("DateTimeFormat", &asked), "format", &[given.instant.into()])
    };
    let v = given.value;
    match kind {
        "number" => number(options(&[("maximumFractionDigits", "6")]), v),
        "currency" => number(options(&[("style", "currency"), ("currency", &given.currency)]), v),
        "percent" => number(options(&[("style", "percent"), ("maximumFractionDigits", "2")]), v / 100.0),
        "compact" => number(options(&[("notation", "compact"), ("maximumFractionDigits", "1")]), v),
        "date-long" => when("dateStyle", "full"),
        "date-short" => when("dateStyle", "short"),
        "time" => when("timeStyle", "short"),
        "relative" => said(
            make("RelativeTimeFormat", &options(&[("numeric", "auto")])),
            "format",
            &[v.trunc().into(), "day".into()],
        ),
        "list" => {
            let list: Array = given.items.iter().map(|i| JsValue::from_str(i)).collect();
            let asked = options(&[("style", "long"), ("type", "conjunction")]);
            said(make("ListFormat", &asked), "format", &[list.into()])
        }
        _ => said(make("PluralRules", &Object::new()), "select", &[v.into()]),
    }
}

fn locale_draw(tool: &Tool) {
    let kind = tool.text("kind");
    let takes = showcase::takes(&kind);
    tool.show("number", takes == showcase::Takes::Number);
    tool.show("code", kind == "currency");
    tool.show("date", takes == showcase::Takes::Date);
    tool.show("items", takes == showcase::Takes::List);
    if let Some(label) = tool.get::<Element>("[data-field='value'] label") {
        label.set_text_content(Some(&tool.say(if kind == "relative" { "days" } else { "number" })));
    }
    let instant = parse_date(&tool.text("date")).map(|d| {
        let time = tool.text("time");
        let mut parts = time.split(':').map(|p| p.parse::<f64>().unwrap_or(0.0));
        let (h, m) = (parts.next().unwrap_or(0.0), parts.next().unwrap_or(0.0));
        days(d) as f64 * DAY_MS + h * 3_600_000.0 + m * 60_000.0
    });
    let currency = tool.text("currency").trim().to_uppercase();
    let items = tool.text("items");
    let given = Given {
        value: tool.num("value"),
        currency: if currency.is_empty() { "USD".to_owned() } else { currency },
        instant: instant.unwrap_or(f64::NAN),
        items: showcase::items(&items).into_iter().map(str::to_owned).collect(),
    };
    let valid = match takes {
        showcase::Takes::Number => given.value.is_finite(),
        showcase::Takes::Date => given.instant.is_finite(),
        showcase::Takes::List => !given.items.is_empty(),
    };
    tool.show("rows", valid);
    if !valid {
        return;
    }
    let mine = page_locale().code;
    let unsupported = tool.say("unsupported");
    let written = |locale: &str| format_for(locale, &kind, &given).unwrap_or_else(|| unsupported.clone());
    tool.out("own", &written(mine));
    tool.out("own-name", &format!("{} · {mine}", language(mine, mine)));
    let rows: String =
        showcase::LOCALES.iter().map(|code| showcase::row(code, &language(mine, code), &written(code))).collect();
    fill_in(tool, "[data-o='rows']", &rows);
}

fn locales(tool: Tool) {
    locale_draw(&tool);
    tool.hear(|tool, _| locale_draw(tool));
}

// --- The calculator -----------------------------------------------------------------------------------------------

/// `value` in the reader's language, ten digits of it.
fn result(value: f64) -> String {
    let asked = options(&[("maximumSignificantDigits", "10")]);
    kit::set(&asked, "useGrouping", &true.into());
    global("Intl")
        .and_then(|i| construct(&get(&i, "NumberFormat"), &[page_locale().code.into(), asked.into()]))
        .and_then(|format| call(&format, "format", &[rounded(value).into()]))
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| sums::plain(value))
}

/// `Number(value.toPrecision(12))`: what a copy takes.
fn rounded(value: f64) -> f64 {
    let written = js_sys::Number::from(value).to_precision(12).map(String::from).unwrap_or_default();
    written.parse().unwrap_or(value)
}

fn said(tool: &Tool, fault: &sums::Fault) -> String {
    match fault {
        sums::Fault::Syntax => tool.say("err-syntax"),
        sums::Fault::UnknownName(name) => tool.fill("err-name", &[("name", name)]),
        sums::Fault::DivideByZero => tool.say("err-zero"),
        sums::Fault::BadArgument(name) => tool.fill("err-args", &[("name", name)]),
        sums::Fault::NotFinite => tool.say("err-finite"),
    }
}

/// Makes the children of `list` the `rows`, touching only those that changed: an error is not said again for a key
/// typed on another line.
fn tape(list: &Element, held: &mut Vec<String>, rows: Vec<String>) {
    let Some(page) = list.owner_document() else { return };
    for (i, row) in rows.iter().enumerate() {
        if held.get(i) == Some(row) {
            continue;
        }
        let Ok(made) = page.create_element("template") else { return };
        made.set_inner_html(row);
        let made = made.unchecked_into::<web_sys::HtmlTemplateElement>().content().first_child();
        let Some(made) = made else { return };
        match list.children().item(i as u32) {
            Some(old) => {
                let _ = list.replace_child(&made, &old);
            }
            None => {
                let _ = list.append_child(&made);
            }
        }
    }
    while list.children().length() > rows.len() as u32 {
        let Some(last) = list.last_element_child() else { break };
        last.remove();
    }
    *held = rows;
}

fn calculator(tool: Tool) {
    let held = Rc::new(RefCell::new(Vec::new()));
    let draw = move |tool: &Tool| {
        let text = tool.text("text");
        tool.copies("text", Some(&text));
        let copy =
            tool.get::<web_sys::HtmlTemplateElement>("[data-tpl='copy']").map(|t| t.inner_html()).unwrap_or_default();
        let mut last = None;
        let rows: Vec<String> = sums::lines(&text)
            .zip(sums::evaluate(&text))
            .filter_map(|(source, line)| {
                let (mut shown, mut fault, mut button) = (String::new(), String::new(), String::new());
                match &line {
                    sums::Line::Value(v) => {
                        shown = result(*v);
                        let value = format!(r#"data-copy="" data-value="{}""#, plain(rounded(*v)));
                        button = copy.replacen(r#"data-copy="""#, &value, 1);
                        last = Some((source.trim().to_owned(), shown.clone()));
                    }
                    sums::Line::Error(e) => fault = said(tool, e),
                    _ => {}
                }
                sums::row(source, &line, &shown, &fault, &button)
            })
            .collect();
        if let Some(list) = tool.get::<Element>("[data-o='tape']") {
            // The server's own rows are replaced once, with the reader's numbers.
            if held.borrow().is_empty() {
                list.set_inner_html("");
            }
            tape(&list, &mut held.borrow_mut(), rows);
        }
        let (line, total) = last.unwrap_or_else(|| (String::new(), "—".to_owned()));
        tool.out("line", &line);
        tool.out("total", &total);
        // A long number is set smaller, so that it stays on one line.
        if let Some(out) = find::<Element>(&tool.root, ".ck-total") {
            set_attr(&out, "data-long", (total.chars().count() > 12).then_some(""));
        }
    };
    draw(&tool);
    tool.hear(move |tool, _| draw(tool));
}
