//! `BodyDoublePanel`: pick a subject, a length and a time, and be paired with someone who asked for the same.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement, HtmlSelectElement};

use super::{input_of, number_of, written};
use crate::browser::dom::{all, find, number, set_attr};
use crate::browser::{api, listen, visible};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::islands::toast;
use crate::study_icon;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Person {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Found {
    id: String,
    room_code: String,
    subject: String,
    length_min: u32,
    starts_at: String,
    ends_at: String,
    partner: Person,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Waiting {
    request_id: String,
    subject: String,
    length_min: u32,
    starts_at: String,
    mode: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    waiting: Vec<Waiting>,
    matches: Vec<Found>,
}

struct Panel {
    element: Element,
    preset: Option<String>,
    length: u32,
    busy: bool,
    status: Answer,
    /// The matches seen, once the first answer is in: a new one is announced.
    known: Option<HashSet<String>>,
    drawn: String,
}

type Shared = Rc<RefCell<Panel>>;

fn presets() -> [(&'static str, &'static str); 8] {
    let t = use_t("f-calendar");
    [
        ("math", t.s("subject-math", "Math")),
        ("science", t.s("subject-science", "Science")),
        ("programming", t.s("subject-programming", "Programming")),
        ("languages", t.s("subject-languages", "Languages")),
        ("writing", t.s("subject-writing", "Writing")),
        ("humanities", t.s("subject-humanities", "Humanities")),
        ("exam-prep", t.s("subject-exam-prep", "Exam prep")),
        ("reading", t.s("subject-reading", "Reading")),
    ]
}

const CHIP: &str = "rounded-full border px-3 py-1.5 text-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-app-accent";

fn chip(on: bool) -> String {
    let tone = if on {
        "border-app-accent bg-app-accent text-app-accent-fg"
    } else {
        "border-app-border hover:border-app-accent"
    };
    [CHIP, " ", tone].concat()
}

fn moment(ms: f64) -> String {
    written(&js_sys::Date::new(&ms.into()), &json!({ "weekday": "short", "hour": "numeric", "minute": "2-digit" }))
}

fn moment_of(iso: &str) -> String {
    moment(js_sys::Date::parse(iso))
}

fn minutes(count: u32) -> String {
    use_t("f-calendar").count("bd-minutes", "{{count}} min", "{{count}} min", count as usize).into_owned()
}

/// The next two days of half hours, from half an hour from now (`studySlotOptions`).
fn slots() -> impl Iterator<Item = f64> {
    let first = ((js_sys::Date::now() + 30.0 * 60_000.0) / (30.0 * 60_000.0)).ceil() * 30.0 * 60_000.0;
    (0..96).map(move |at| first + f64::from(at) * 30.0 * 60_000.0)
}

fn form() -> String {
    let t = use_t("f-calendar");
    let mut chips = String::new();
    for (id, label) in presets() {
        let on = id == "math";
        chips.push_str(&format!(
            r#"<button type="button" data-preset="{id}" aria-pressed="{on}" class="{}">{}</button>"#,
            chip(on),
            esc(label)
        ));
    }
    let mut lengths = String::new();
    for length in [25_u32, 50] {
        let on = length == 25;
        lengths.push_str(&format!(
            r#"<button type="button" data-length="{length}" aria-pressed="{on}" class="{}">{}</button>"#,
            chip(on),
            esc(&minutes(length))
        ));
    }
    let mut times = format!(r#"<option value="now">{}</option>"#, esc(t.s("bd-now", "Right now")));
    for slot in slots() {
        times.push_str(&format!(r#"<option value="{}">{}</option>"#, number(slot), esc(&moment(slot))));
    }
    let subject = esc(t.s("bd-subject", "Subject"));
    let length = esc(t.s("bd-length", "Length"));
    [
        r#"<h2 id="body-double-title" class="mb-1 flex items-center gap-2 text-xl font-semibold">"#,
        &study_icon!(Icon::Users, "h-5 w-5 text-app-accent"),
        &esc(t.s("bd-title", "Study with a buddy")),
        r#"</h2><p class="mb-4 text-sm text-app-text-muted">"#,
        &esc(t.s(
            "bd-subtitle",
            "Get matched with someone studying the same subject at the same time. You each work on your own thing, together.",
        )),
        r#"</p><div class="space-y-4"><div><p class="mb-2 text-xs font-medium text-app-text-muted">"#,
        &subject,
        r#"</p><div class="flex flex-wrap gap-2" role="group" aria-label=""#,
        &subject,
        r#"">"#,
        &chips,
        r#"</div><label class="mt-3 block text-xs font-medium text-app-text-muted" for="bd-custom">"#,
        &esc(t.s("bd-custom", "Or something else")),
        r#"</label><input id="bd-custom" maxlength="60" placeholder=""#,
        &esc(t.s("bd-custom-ph", "Organic chemistry")),
        r#"" class="mt-1 w-full rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm"></div><div class="grid gap-4 sm:grid-cols-2"><div><p class="mb-2 text-xs font-medium text-app-text-muted">"#,
        &length,
        r#"</p><div class="flex gap-2" role="group" aria-label=""#,
        &length,
        r#"">"#,
        &lengths,
        r#"</div></div><div><label class="mb-2 block text-xs font-medium text-app-text-muted" for="bd-when">"#,
        &esc(t.s("bd-when", "When")),
        r#"</label><select id="bd-when" class="w-full rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm">"#,
        &times,
        r#"</select></div></div><button type="button" data-find-buddy class="w-full rounded-app-sm bg-app-accent py-3 font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover disabled:cursor-not-allowed disabled:opacity-50">"#,
        &esc(t.s("bd-find", "Find a study buddy")),
        r#"</button></div><div data-buddy-status aria-live="polite"></div>"#,
    ]
    .concat()
}

/// The requests waiting and the matches made.
fn listed(status: &Answer) -> String {
    let t = use_t("f-calendar");
    if status.waiting.is_empty() && status.matches.is_empty() {
        return String::new();
    }
    let mut out = String::from(r#"<div class="mt-6 space-y-3">"#);
    let now = js_sys::Date::now();
    for found in &status.matches {
        let name = found.partner.name.as_ref().or(found.partner.handle.as_ref()).map_or("", String::as_str);
        // The room opens five minutes before (`roomOpenFor`).
        let open =
            now >= js_sys::Date::parse(&found.starts_at) - 5.0 * 60_000.0 && now <= js_sys::Date::parse(&found.ends_at);
        let door = if open {
            [
                r#"<a href="/rmhstudy/"#,
                &crate::address::segment(&found.room_code),
                "?bd=",
                &crate::address::segment(&found.id),
                r#"" class="rounded-app-sm bg-app-accent px-4 py-2 text-sm font-semibold text-app-accent-fg hover:bg-app-accent-hover">"#,
                &esc(t.s("bd-open-room", "Open the room")),
                "</a>",
            ]
            .concat()
        } else {
            format!(
                r#"<span class="text-sm text-app-text-muted">{}</span>"#,
                esc(t.s("bd-opens-soon", "Opens 5 minutes before"))
            )
        };
        out.push_str(
            &[
                r#"<div class="flex flex-wrap items-center justify-between gap-3 rounded-app-sm border border-app-accent p-3"><div class="min-w-0"><p class="font-semibold">"#,
                &esc(&found.subject),
                " · ",
                &esc(&minutes(found.length_min)),
                r#"</p><p class="text-sm text-app-text-muted">"#,
                &esc(&t.with("bd-with", "With {{name}}", &[("name", &name)])),
                " · ",
                &esc(&moment_of(&found.starts_at)),
                "</p></div>",
                &door,
                "</div>",
            ]
            .concat(),
        );
    }
    for waiting in &status.waiting {
        let count = waiting.length_min as usize;
        let words = if waiting.mode == "now" {
            t.count(
                "bd-waiting-now",
                "Looking for a {{subject}} partner ({{count}} min)…",
                "Looking for a {{subject}} partner ({{count}} min)…",
                count,
            )
            .replace("{{subject}}", &waiting.subject)
        } else {
            t.count(
                "bd-waiting-slot",
                "{{subject}}, {{count}} min, {{time}}: waiting for someone to join the slot",
                "{{subject}}, {{count}} min, {{time}}: waiting for someone to join the slot",
                count,
            )
            .replace("{{time}}", &moment_of(&waiting.starts_at))
            .replace("{{subject}}", &waiting.subject)
        };
        out.push_str(
            &[
                r#"<div class="flex flex-wrap items-center justify-between gap-3 rounded-app-sm border border-app-border p-3"><p class="text-sm">"#,
                &esc(&words),
                r#"</p><button type="button" data-cancel=""#,
                &esc(&waiting.request_id),
                r#"" class="rounded-app-sm border border-app-border px-3 py-1.5 text-sm hover:border-app-accent">"#,
                &esc(t.s("bd-cancel", "Cancel")),
                "</button></div>",
            ]
            .concat(),
        );
    }
    out.push_str("</div>");
    out
}

fn draw(panel: &Shared) {
    let mut held = panel.borrow_mut();
    let html = listed(&held.status);
    // Redrawn only when it differs, so that the keyboard keeps its place.
    if html != held.drawn {
        if let Some(status) = find::<Element>(&held.element, "[data-buddy-status]") {
            status.set_inner_html(&html);
        }
        held.drawn = html;
    }
}

async fn refresh(panel: Shared) {
    let Ok(next) = api::get::<Answer>("/api/study-buddy").await else { return };
    let new: Vec<String> = {
        let held = panel.borrow();
        next.matches
            .iter()
            .filter(|found| held.known.as_ref().is_some_and(|known| !known.contains(&found.id)))
            .map(|found| found.partner.name.clone().or_else(|| found.partner.handle.clone()).unwrap_or_default())
            .collect()
    };
    for name in new {
        let t = use_t("f-calendar");
        toast::success(t.with("matched-toast", "Study buddy found: {{name}}", &[("name", &name)]));
    }
    {
        let mut held = panel.borrow_mut();
        held.known = Some(next.matches.iter().map(|found| found.id.clone()).collect());
        held.status = next;
    }
    draw(&panel);
}

/// The preset's name, or what was typed.
fn subject(panel: &Panel) -> String {
    match &panel.preset {
        Some(preset) => presets().iter().find(|(id, _)| id == preset).map_or("", |(_, label)| label).to_owned(),
        None => find::<HtmlInputElement>(&panel.element, "#bd-custom")
            .map_or_else(String::new, |input| input.value().trim().to_owned()),
    }
}

/// The chips and the button, as what is picked has them.
fn mark(panel: &Shared) {
    let held = panel.borrow();
    for button in all::<Element>(&held.element, "[data-preset], [data-length]") {
        let on = match button.get_attribute("data-preset") {
            Some(preset) => held.preset.as_deref() == Some(preset.as_str()),
            None => button.get_attribute("data-length").is_some_and(|length| length == held.length.to_string()),
        };
        set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
        set_attr(&button, "class", Some(&chip(on)));
    }
    if let Some(find_one) = find::<HtmlButtonElement>(&held.element, "[data-find-buddy]") {
        find_one.set_disabled(held.busy || subject(&held).chars().count() < 2);
    }
}

async fn submit(panel: Shared) {
    let (body, now) = {
        let held = panel.borrow();
        let when = find::<HtmlSelectElement>(&held.element, "#bd-when").map_or_else(String::new, |s| s.value());
        let starts = (when != "now").then(|| String::from(js_sys::Date::new(&number_of(&when).into()).to_iso_string()));
        let mut body = json!({ "subject": subject(&held), "lengthMin": held.length, "startsAt": starts });
        if let Some(preset) = &held.preset {
            body["preset"] = preset.as_str().into();
        }
        (body, when == "now")
    };
    panel.borrow_mut().busy = true;
    mark(&panel);
    let answer = api::send::<Value>("POST", "/api/study-buddy", &body).await;
    panel.borrow_mut().busy = false;
    mark(&panel);
    let t = use_t("f-calendar");
    match answer {
        Ok(said) => {
            toast::success(if said["matched"].as_bool() == Some(true) {
                t.s("request-matched", "Matched! Your study room link is below.")
            } else if now {
                t.s("request-waiting-now", "Looking for a partner. Stay on this page.")
            } else {
                t.s("request-waiting-slot", "Slot booked. We will tell you when someone joins it.")
            });
            refresh(panel).await;
        }
        Err(error) => {
            let words = error.message.filter(|_| error.status != 0);
            toast::error(words.unwrap_or_else(|| t.s("request-error", "Could not send your request.").to_owned()));
        }
    }
}

fn click(panel: &Shared, event: &Event) {
    let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(button)) = at.closest("button") else { return };
    if let Some(preset) = button.get_attribute("data-preset") {
        panel.borrow_mut().preset = Some(preset);
    } else if let Some(length) = button.get_attribute("data-length") {
        panel.borrow_mut().length = if length == "50" { 50 } else { 25 };
    } else if let Some(id) = button.get_attribute("data-cancel") {
        let panel = panel.clone();
        spawn_local(async move {
            let path = ["/api/study-buddy?requestId=", &crate::address::segment(&id)].concat();
            let _ = api::act::<IgnoredAny>("DELETE", &path).await;
            refresh(panel).await;
        });
    } else if button.has_attribute("data-find-buddy") {
        spawn_local(submit(panel.clone()));
    }
    mark(panel);
}

pub fn attach(root: &Element) {
    let Some(slot) = find::<Element>(root, "[data-study-buddy]") else { return };
    slot.set_inner_html(&format!(
        r#"<section aria-labelledby="body-double-title" class="rounded-app app-glass p-6 arrive">{}</section>"#,
        form()
    ));
    let panel: Shared = Rc::new(RefCell::new(Panel {
        element: slot.clone(),
        preset: Some("math".to_owned()),
        length: 25,
        busy: false,
        status: Answer::default(),
        known: None,
        drawn: String::new(),
    }));
    let held = panel.clone();
    listen(&slot, "click", false, move |event| click(&held, &event));
    let held = panel.clone();
    listen(&slot, "input", false, move |event| {
        let Some((at, value)) = input_of(&event) else { return };
        if at.id() == "bd-custom" {
            held.borrow_mut().preset = value.trim().is_empty().then(|| "math".to_owned());
            mark(&held);
        }
    });
    spawn_local(refresh(panel.clone()));
    // Asked again only while something waits; the redraw keeps the room buttons honest.
    let _ = set_interval_with_handle(
        move || {
            if !panel.borrow().status.waiting.is_empty() && visible() {
                spawn_local(refresh(panel.clone()));
            }
            draw(&panel);
        },
        Duration::from_secs(5),
    );
}
