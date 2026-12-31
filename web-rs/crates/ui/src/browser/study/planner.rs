//! `StudyPlanner`: the saved exam plans, the form, the day-by-day plan worked out from it, and a block begun in a room.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::document;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event};

use super::{connect, emit, heard_trouble, input_of, number_of, open_room, written};
use crate::browser::api::{self, ApiError};
use crate::browser::dom::{find, focus, number, set_attr};
use crate::browser::listen;
use crate::browser::socket::Heard;
use crate::calc::study::{self as calc, Draft, Topic};
use crate::i18n::use_t;
use crate::islands::toast;

#[derive(Deserialize)]
struct Saved {
    plans: Vec<Draft>,
}

struct State {
    element: Element,
    draft: Draft,
    saved: Vec<Draft>,
    busy: bool,
}

type Shared = Rc<RefCell<State>>;

thread_local! {
    /// A block waiting for the hub, and the room it opened.
    static BLOCK: RefCell<(Option<u64>, Option<String>)> = RefCell::default();
}

fn today() -> String {
    let now = js_sys::Date::new_0();
    format!("{}-{:02}-{:02}", now.get_full_year(), now.get_month() + 1, now.get_date())
}

/// Eight letters and digits, for a topic's id.
fn topic_id() -> String {
    let text: String =
        js_sys::Number::from(js_sys::Math::random()).to_string_with_radix(36).map(String::from).unwrap_or_default();
    text.chars().skip(2).take(8).collect()
}

/// A day's heading, the day itself wherever the reader is.
fn heading(date: &str) -> String {
    let day = js_sys::Date::new(&[date, "T00:00:00"].concat().into());
    written(&day, &json!({ "weekday": "long", "month": "short", "day": "numeric" }))
}

fn draw_plan(state: &Shared) {
    let s = state.borrow();
    if let Some(at) = find::<Element>(&s.element, "[data-plan]") {
        at.set_inner_html(&calc::plan(&s.draft, &today(), &heading, &number));
    }
    if let Some(save) = find::<Element>(&s.element, "[data-do=save]") {
        set_attr(&save, "disabled", (!s.draft.can_save(s.busy)).then_some(""));
    }
}

fn draw(state: &Shared) {
    {
        let s = state.borrow();
        let saved: Vec<(String, String)> =
            s.saved.iter().filter_map(|plan| Some((plan.id.clone()?, plan.title.clone()))).collect();
        // The control that was pressed is drawn anew: the keyboard goes back to it.
        let active = document().active_element().filter(|at| s.element.contains(Some(at)));
        let held = active.and_then(|at| {
            let by = ["data-do", "data-field"].into_iter().find(|name| at.has_attribute(name))?;
            Some(["[", by, "=", &at.get_attribute(by)?, "]"].concat())
        });
        s.element.set_inner_html(&calc::planner(&s.draft, &saved, &today(), &number));
        if let Some(again) = held.and_then(|selector| find::<Element>(&s.element, &selector)) {
            focus(&again);
        }
    }
    draw_plan(state);
}

/// `toolsApi`'s words for a failure: the server's, or the status.
fn words(error: ApiError, otherwise: &str) -> String {
    match error.message.filter(|_| error.status != 0) {
        Some(message) => message,
        None if error.status != 0 => format!("Request failed ({})", error.status),
        None => otherwise.to_owned(),
    }
}

async fn save(state: Shared) {
    let t = use_t("f-tools");
    let (id, payload) = {
        let mut s = state.borrow_mut();
        s.busy = true;
        let mut payload = s.draft.clone();
        payload.title = payload.title.trim().to_owned();
        if payload.title.is_empty() {
            payload.title = t.s("plan-untitled", "Exam plan").to_owned();
        }
        (s.draft.id.clone(), payload)
    };
    draw_plan(&state);
    let answer = match &id {
        Some(id) => {
            let path = ["/api/study-plans/", &crate::address::segment(id)].concat();
            api::send::<Value>("PUT", &path, &payload).await.map(|_| id.clone())
        }
        None => api::send::<Value>("POST", "/api/study-plans", &payload)
            .await
            .map(|said| said["id"].as_str().unwrap_or_default().to_owned()),
    };
    state.borrow_mut().busy = false;
    match answer {
        Ok(saved_id) => {
            let kept = Draft { id: Some(saved_id.clone()), ..payload };
            {
                let mut s = state.borrow_mut();
                match s.saved.iter_mut().find(|plan| plan.id.as_deref() == Some(saved_id.as_str())) {
                    Some(plan) => *plan = kept,
                    None => s.saved.insert(0, kept),
                }
                if id.is_none() {
                    s.draft.id = Some(saved_id);
                }
            }
            draw(&state);
            toast::success(t.s("plan-saved", "Plan saved"));
        }
        Err(error) => {
            draw_plan(&state);
            toast::error(words(error, t.s("plan-save-failed", "Check the exam date and topics, then try again")));
        }
    }
}

async fn remove(state: Shared) {
    let Some(id) = state.borrow().draft.id.clone() else { return };
    let path = ["/api/study-plans/", &crate::address::segment(&id)].concat();
    if api::act::<IgnoredAny>("DELETE", &path).await.is_err() {
        toast::error(use_t("f-tools").s("plan-delete-failed", "Could not delete"));
        return;
    }
    {
        let mut s = state.borrow_mut();
        s.saved.retain(|plan| plan.id.as_deref() != Some(id.as_str()));
        s.draft = s.saved.first().cloned().unwrap_or_else(|| Draft::blank(topic_id()));
    }
    draw(&state);
}

/// Makes the room of the waiting block, one work session of its length.
fn create() {
    let Some(minutes) = BLOCK.with_borrow_mut(|block| block.0.take()) else { return };
    emit(
        "rmhstudy:room:create",
        json!({ "settings": {
            "workDurationMs": minutes * 60_000,
            "sessionsBeforeLongBreak": 1,
            "autoStartBreaks": true,
            "autoStartWork": false,
        } }),
    );
}

/// Opens the room already made from here, or makes one with this block's length.
fn start(minutes: f64) {
    if let Some(code) = BLOCK.with_borrow(|block| block.1.clone()) {
        return open_room(&code);
    }
    BLOCK.with_borrow_mut(|block| block.0 = Some(minutes.clamp(1.0, 120.0) as u64));
    if super::SOCKET.with_borrow(Option::is_some) {
        // Connected: now. Not yet: when it is.
        if JOINED.get() {
            create();
        }
        return;
    }
    let joining = connect(|_, heard| match heard {
        Heard::Connected { .. } => {
            JOINED.set(true);
            create();
        }
        Heard::Lost => JOINED.set(false),
        Heard::Event(name, data) => match name.as_str() {
            "rmhstudy:room:state" => {
                if let Some(code) = data["roomCode"].as_str().filter(|code| !code.is_empty()) {
                    BLOCK.with_borrow_mut(|block| block.1 = Some(code.to_owned()));
                    open_room(code);
                }
            }
            name => heard_trouble(name, &data),
        },
    });
    if !joining {
        toast::error(use_t("f-tools").s("plan-start-failed", "Could not open a study room"));
    }
}

thread_local!(static JOINED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn click(state: &Shared, event: &Event) {
    let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(button)) = at.closest("button[data-do]") else { return };
    match button.get_attribute("data-do").as_deref() {
        Some("new") => {
            state.borrow_mut().draft = Draft::blank(topic_id());
            draw(state);
        }
        Some("delete") => spawn_local(remove(state.clone())),
        Some("add-topic") => {
            state.borrow_mut().draft.topics.push(Topic::new(topic_id()));
            draw(state);
        }
        Some("remove-topic") => {
            let id = button.closest("[data-topic]").ok().flatten().and_then(|row| row.get_attribute("data-topic"));
            state.borrow_mut().draft.topics.retain(|topic| Some(&topic.id) != id.as_ref());
            draw(state);
        }
        Some("save") => spawn_local(save(state.clone())),
        Some("start") => {
            start(button.get_attribute("data-minutes").map_or(0.0, |minutes| number_of(&minutes)));
        }
        _ => {}
    }
}

fn typed(state: &Shared, event: &Event) {
    let Some((at, value)) = input_of(event) else { return };
    if let Some(day) = at.get_attribute("data-day") {
        let day = number_of(&day) as usize;
        if let Some(hours) = state.borrow_mut().draft.hours_by_weekday.get_mut(day) {
            *hours = number_of(&value);
        }
        return draw_plan(state);
    }
    let Some(field) = at.get_attribute("data-field") else { return };
    let id = at.closest("[data-topic]").ok().flatten().and_then(|row| row.get_attribute("data-topic"));
    {
        let mut s = state.borrow_mut();
        let topic = |s: &mut State, change: &dyn Fn(&mut Topic)| {
            if let Some(topic) = s.draft.topics.iter_mut().find(|topic| Some(&topic.id) == id.as_ref()) {
                change(topic);
            }
        };
        match field.as_str() {
            "title" => s.draft.title = value,
            "examDate" => s.draft.exam_date = value,
            "name" => topic(&mut s, &|topic| topic.name.clone_from(&value)),
            "hours" => topic(&mut s, &|topic| topic.hours = number_of(&value)),
            "confidence" => topic(&mut s, &|topic| topic.confidence = number_of(&value) / 100.0),
            _ => return,
        }
    }
    draw_plan(state);
}

/// Another saved plan is picked.
fn picked(state: &Shared, event: &Event) {
    let Some((at, value)) = input_of(event) else { return };
    if at.get_attribute("data-field").as_deref() != Some("pick") {
        return;
    }
    let plan = state.borrow().saved.iter().find(|plan| plan.id.as_deref() == Some(value.as_str())).cloned();
    if let Some(plan) = plan {
        state.borrow_mut().draft = plan;
        draw(state);
    }
}

pub fn attach(root: Element) {
    let Some(element) = find::<Element>(&root, "[data-study-planner]") else { return };
    let state: Shared =
        Rc::new(RefCell::new(State { element, draft: Draft::blank(topic_id()), saved: Vec::new(), busy: false }));
    draw(&state);
    let held = state.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    let held = state.clone();
    listen(&root, "input", false, move |event| typed(&held, &event));
    let held = state.clone();
    listen(&root, "change", false, move |event| picked(&held, &event));
    spawn_local(async move {
        match api::get::<Saved>("/api/study-plans").await {
            Ok(saved) => {
                {
                    let mut s = state.borrow_mut();
                    s.saved = saved.plans;
                    if let Some(first) = s.saved.first().cloned() {
                        s.draft = first;
                    }
                }
                draw(&state);
            }
            Err(_) => {
                toast::error(use_t("f-tools").s("plan-load-failed", "Could not load your plans"));
            }
        }
    });
}
