//! `RmhStudyLanding`: the sliders, the code field, the public rooms, the streak and the study buddy.

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement};

use super::{Status, buddy, connect, emit, heard_trouble, input_of, number_of, open_room, show_status, time_zone};
use crate::browser::dom::{all, find};
use crate::browser::socket::Heard;
use crate::browser::{api, listen, when_idle};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::islands::toast::{Kind, Toast};
use crate::study_icon;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Room {
    room_code: String,
    host_user_name: String,
    member_count: f64,
    max_members: f64,
    timer_phase: String,
    work_duration_ms: f64,
}

thread_local!(static DRAWN: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });

/// The buttons that need the hub: off until it is there, and Join until the code is whole.
fn enable(root: &Element, connected: bool) {
    if let Some(create) = find::<HtmlButtonElement>(root, "[data-do=create]") {
        create.set_disabled(!connected);
    }
    let code = find::<HtmlInputElement>(root, "[data-study-join] input").map_or_else(String::new, |i| i.value());
    if let Some(join) = find::<HtmlButtonElement>(root, "[data-study-join] button") {
        join.set_disabled(!connected || code.trim().chars().count() != 6);
    }
}

fn connected(root: &Element) -> bool {
    root.has_attribute("data-connected")
}

fn status(root: &Element, status: Status) {
    let on = status == Status::Connected;
    crate::browser::dom::set_attr(root, "data-connected", on.then_some(""));
    show_status(root, status);
    enable(root, on);
}

fn rooms(root: &Element, rooms: &[Room]) {
    let Some(list) = find::<Element>(root, "[data-study-rooms]") else { return };
    let t = use_t("c-rmhstudy");
    if rooms.is_empty() {
        DRAWN.set(String::new());
        let none = t.s("no-public-rooms", "No public rooms available. Create one!");
        return list
            .set_inner_html(&format!(r#"<p class="text-sm text-app-text-muted text-center py-4">{}</p>"#, esc(none)));
    }
    let mut out = String::from(r#"<div class="space-y-2">"#);
    for room in rooms {
        let phase = match room.timer_phase.as_str() {
            "idle" => t.s("phase-waiting", "Waiting"),
            "working" => t.s("phase-focusing", "Focusing"),
            "short_break" => t.s("phase-short-break-rmh-study-landing", "Short break"),
            _ => t.s("phase-long-break-rmh-study-landing", "Long break"),
        };
        let minutes = crate::browser::dom::number((room.work_duration_ms / 60_000.0).round());
        out.push_str(
            &[
                r#"<button type="button" data-room=""#,
                &esc(&room.room_code),
                r#"" class="w-full flex items-center justify-between p-3 rounded-app-sm bg-app-bg border border-app-border hover:border-app-accent transition-colors text-left"><div><div class="font-medium text-sm">"#,
                &esc(&t.with("hosts-room", "{{host}}'s room", &[("host", &room.host_user_name)])),
                r#"</div><div class="text-xs text-app-text-muted mt-0.5">"#,
                &esc(&t.with("min-focus", "{{minutes}} min focus", &[("minutes", &minutes)])),
                " · ",
                &esc(phase),
                r#"</div></div><div class="text-xs font-mono text-app-text-muted">"#,
                &crate::browser::dom::number(room.member_count),
                "/",
                &crate::browser::dom::number(room.max_members),
                "</div></button>",
            ]
            .concat(),
        );
    }
    out.push_str("</div>");
    // Asked every ten seconds: redrawn only when it differs, so that the keyboard keeps its place.
    if DRAWN.with_borrow(|drawn| *drawn != out) {
        list.set_inner_html(&out);
        DRAWN.set(out);
    }
}

fn hear(root: &Element, heard: Heard) {
    match heard {
        Heard::Connected { .. } => {
            status(root, Status::Connected);
            emit("rmhstudy:room:browse", json!({}));
        }
        Heard::Lost => status(root, Status::Reconnecting),
        Heard::Event(name, data) => match name.as_str() {
            "rmhstudy:room:state" => {
                if let Some(code) = data["roomCode"].as_str().filter(|code| !code.is_empty()) {
                    open_room(code);
                }
            }
            "rmhstudy:room:browse_result" => {
                let found: Vec<Room> = Vec::deserialize(&data["rooms"]).unwrap_or_default();
                rooms(root, &found);
            }
            name => heard_trouble(name, &data),
        },
    }
}

fn minutes(root: &Element, id: &str) -> f64 {
    find::<HtmlInputElement>(root, &["#", id].concat()).map_or(0.0, |input| number_of(&input.value()))
}

/// The label over a slider that has moved.
fn label(root: &Element, id: &str, value: &str) {
    let t = use_t("c-rmhstudy");
    let words = match id {
        "study-work-duration" => t.with("work-duration", "Work Duration: {{minutes}} min", &[("minutes", &value)]),
        "study-short-break" => {
            t.with("short-break-rmh-study-landing", "Short Break: {{minutes}} min", &[("minutes", &value)])
        }
        "study-long-break" => {
            t.with("long-break-rmh-study-landing", "Long Break: {{minutes}} min", &[("minutes", &value)])
        }
        "study-sessions" => t.with(
            "sessions-before-long-break-rmh-study-landing",
            "Sessions before long break: {{sessions}}",
            &[("sessions", &value)],
        ),
        _ => return,
    };
    if let Some(label) = find::<Element>(root, &["label[for=", id, "]"].concat()) {
        label.set_text_content(Some(&words));
    }
}

fn typed(root: &Element, event: &Event) {
    let Some((at, value)) = input_of(event) else { return };
    if let Some(input) = at.dyn_ref::<HtmlInputElement>()
        && input.name() == "code"
    {
        let upper = String::from(js_sys::JsString::from(value.as_str()).to_upper_case());
        if upper != value {
            input.set_value(&upper);
        }
        return enable(root, connected(root));
    }
    label(root, &at.id(), &value);
}

fn click(root: &Element, event: &Event) {
    let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(button)) = at.closest("button[data-do], button[data-room]") else { return };
    if let Some(code) = button.get_attribute("data-room") {
        emit("rmhstudy:room:join", json!({ "roomCode": code }));
        return;
    }
    match button.get_attribute("data-do").as_deref() {
        Some("refresh") => {
            emit("rmhstudy:room:browse", json!({}));
        }
        Some("create") => {
            // Whole milliseconds, written as whole numbers.
            let ms = |id| (minutes(root, id) * 60_000.0) as u64;
            emit(
                "rmhstudy:room:create",
                json!({ "settings": {
                    "workDurationMs": ms("study-work-duration"),
                    "shortBreakMs": ms("study-short-break"),
                    "longBreakMs": ms("study-long-break"),
                    "sessionsBeforeLongBreak": minutes(root, "study-sessions") as u64,
                    "autoStartBreaks": true,
                    "autoStartWork": false,
                } }),
            );
        }
        _ => {}
    }
}

fn join(root: &Element) {
    let Some(input) = find::<HtmlInputElement>(root, "[data-study-join] input") else { return };
    let code = String::from(js_sys::JsString::from(input.value().trim()).to_upper_case());
    if code.chars().count() != 6 {
        let t = use_t("c-rmhstudy");
        Toast::new(Kind::Warning, t.s("room-code-length", "Room code must be 6 characters")).show();
        return;
    }
    emit("rmhstudy:room:join", json!({ "roomCode": code }));
}

/// "Study today to keep your streak", when yesterday kept one and today has nothing yet. Any failure says nothing.
async fn streak(root: Element) {
    let mut path = "/api/rmhstudy/history".to_owned();
    if let Some(zone) = time_zone() {
        path = [&path, "?tz=", &String::from(js_sys::encode_uri_component(&zone))].concat();
    }
    let Ok(history) = api::get::<Value>(&path).await else { return };
    let current = history["streak"]["current"].as_u64().unwrap_or(0);
    if current == 0 || history["streak"]["studiedToday"].as_bool() != Some(false) {
        return;
    }
    let Some(slot) = find::<Element>(&root, "[data-study-streak]") else { return };
    let words = use_t("rmhstudy-streaks").count(
        "study-today",
        "Study today to keep your {{count}}-day streak",
        "Study today to keep your {{count}}-day streak",
        current as usize,
    );
    slot.set_inner_html(
        &[
            r#"<p class="flex items-center gap-3 rounded-app surface-card p-4 text-sm arrive">"#,
            &study_icon!(Icon::Flame, "h-5 w-5 shrink-0 text-app-accent"),
            &esc(&words),
            "</p>",
        ]
        .concat(),
    );
}

pub fn attach(root: Element) {
    let heard = root.clone();
    listen(&root, "input", false, move |event| typed(&heard, &event));
    let heard = root.clone();
    listen(&root, "click", false, move |event| click(&heard, &event));
    let heard = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        join(&heard);
    });
    // A browser may put the sliders back where they were.
    for input in all::<HtmlInputElement>(&root, "input[type=range]") {
        label(&root, &input.id(), &input.value());
    }

    status(&root, Status::Connecting);
    let heard = root.clone();
    if !connect(move |_, what| hear(&heard, what)) {
        let t = use_t("c-rmhstudy");
        crate::islands::toast::error(t.s("connection-failed", "Connection failed"));
    }
    let _ = set_interval_with_handle(
        || {
            emit("rmhstudy:room:browse", json!({}));
        },
        Duration::from_secs(10),
    );
    spawn_local(streak(root.clone()));
    when_idle(move || buddy::attach(&root));
}
