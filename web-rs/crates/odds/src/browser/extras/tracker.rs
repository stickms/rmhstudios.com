//! The dossier at work: the stream that says something changed (`live.ts`), the counters between, the charts'
//! readouts, the calendar, the copied link and the alert (`AlertToggle.tsx`). What changed is drawn by the server: the
//! page is asked for again and its parts taken.

#[path = "../../pages/extras/fmt.rs"]
mod fmt;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Function, Object, Promise, Reflect, Uint8Array};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, EventSource, HtmlImageElement, HtmlTemplateElement, KeyboardEvent, MouseEvent};

use site_ui::browser::api;
use site_ui::browser::dom::{self, all, find, on, set_attr, set_style};
use site_ui::islands::toast;

/// How often a push may redraw (`LIVE_POLL_MS`).
const REDRAW_MS: f64 = 10_000.0;

fn window() -> web_sys::Window {
    web_sys::window().unwrap_throw()
}

fn document() -> web_sys::Document {
    window().document().unwrap_throw()
}

fn later(ms: f64, run: impl FnOnce() + 'static) -> i32 {
    let run = Closure::once_into_js(run);
    window().set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), ms as i32).unwrap_or(0)
}

/// The open stream and the closures it calls.
type Stream = (EventSource, Vec<Closure<dyn FnMut(Event)>>);

#[derive(Default)]
struct Page {
    root: Option<Element>,
    selected: RefCell<String>,
    month: RefCell<String>,
    metric: RefCell<String>,
    punch: RefCell<String>,
    drawn: Cell<f64>,
    waiting: Cell<bool>,
    source: RefCell<Option<Stream>>,
    attempt: Cell<u32>,
    saving: Cell<bool>,
    subscribed: Cell<bool>,
}

impl Page {
    fn root(&self) -> &Element {
        self.root.as_ref().unwrap_throw()
    }

    fn find(&self, selector: &str) -> Option<Element> {
        find(self.root(), selector)
    }

    fn all(&self, selector: &str) -> Vec<Element> {
        all(self.root(), selector)
    }

    /// What the reader chose, put on the parts the server just drew.
    fn apply(&self) {
        let month = self.month.borrow().clone();
        for panel in self.all("[data-month]") {
            let shown = panel.get_attribute("data-month").as_deref() == Some(month.as_str());
            set_attr(&panel, "hidden", (!shown).then_some(""));
        }
        let metric = self.metric.borrow().clone();
        for panel in self.all("[data-trend-panel]") {
            let shown = panel.get_attribute("data-trend-panel").as_deref() == Some(metric.as_str());
            set_style(&panel, "display", Some(if shown { "contents" } else { "none" }));
        }
        press(&self.all("[data-metric]"), "data-metric", &metric);
        let punch = self.punch.borrow().clone();
        press(&self.all("[data-punch]"), "data-punch", &punch);
        let messages = punch == "messages";
        for cell in self.all(".stk-punch__cell") {
            let level = cell.get_attribute(if messages { "data-lm" } else { "data-lv" });
            set_attr(&cell, "data-level", level.as_deref());
        }
        for cell in self.all("td[data-v]") {
            let words = cell.get_attribute(if messages { "data-m" } else { "data-v" });
            cell.set_text_content(words.as_deref());
        }
        self.avatar();
        localize(self.root());
        self.age();
    }

    /// Discord's CDN drops a hash when the avatar changes: the initial stands in.
    fn avatar(&self) {
        let Some(image) = self.find("img.stk-profile__avatar") else { return };
        let picture: &HtmlImageElement = image.unchecked_ref();
        if picture.complete() && picture.natural_width() == 0 {
            self.fall_back(&image);
        }
    }

    fn fall_back(&self, image: &Element) {
        if let Some(template) = self.find("template[data-fallback]") {
            let template: HtmlTemplateElement = template.unchecked_into();
            if let Some(initial) = template.content().first_element_child() {
                let _ = image.replace_with_with_node_1(&initial);
            }
        }
    }

    /// The counters climb from what the server measured.
    fn age(&self) {
        let Some(body) = self.find("[data-stk-body]") else { return };
        let generated = body.get_attribute("data-generated").map(|at| js_sys::Date::parse(&at));
        let Some(generated) = generated.filter(|at| !at.is_nan()) else { return };
        let since = ((js_sys::Date::now() - generated) / 1000.0).max(0.0);
        for element in all::<Element>(&body, "[data-age]") {
            let measured = element.get_attribute("data-age").map_or(0.0, |v| dom::parsed(&v));
            let seconds = measured + since;
            let words = match element.get_attribute("data-as").as_deref() {
                Some("clock") => fmt::clock(seconds),
                Some("ago") => fmt::ago(seconds),
                _ => fmt::duration(seconds),
            };
            element.set_text_content(Some(&words));
        }
    }

    fn feed(&self, status: &str) {
        let Some(feed) = self.find(".stk-feed-state") else { return };
        set_attr(&feed, "data-status", Some(status));
        if let Some(words) = find::<Element>(&feed, "[data-feed-words]") {
            words.set_text_content(feed.get_attribute(&["data-", status].concat()).as_deref());
        }
    }
}

fn press(buttons: &[Element], attribute: &str, chosen: &str) {
    for button in buttons {
        let yes = button.get_attribute(attribute).as_deref() == Some(chosen);
        set_attr(button, "aria-pressed", Some(if yes { "true" } else { "false" }));
    }
}

/// Weekday names in the page's language, as `Intl` writes them.
fn localize(root: &Element) {
    let lang = document().document_element().and_then(|d| d.get_attribute("lang")).unwrap_or_default();
    if lang.is_empty() || lang == "en" {
        return;
    }
    for element in all::<Element>(root, "[data-wd]") {
        let day = element.get_attribute("data-wd").map_or(0.0, |v| dom::parsed(&v));
        let options = Object::new();
        let form = element.get_attribute("data-form").unwrap_or_default();
        let _ = Reflect::set(&options, &"weekday".into(), &form.into());
        let _ = Reflect::set(&options, &"timeZone".into(), &"UTC".into());
        // 2024-01-01 was a Monday.
        let date = js_sys::Date::new(&JsValue::from_f64(1_704_067_200_000.0 + day * 86_400_000.0));
        element.set_text_content(Some(&String::from(date.to_locale_date_string(&lang, &options))));
    }
}

/// Asks for the page again and takes its body.
fn redraw(page: Rc<Page>) {
    page.drawn.set(js_sys::Date::now());
    spawn_local(async move {
        let day = page.selected.borrow().clone();
        let fresh = dom::served(&["/sohumtracker?day=", &day].concat()).await;
        if let Some(spin) = page.find(".stk-spin") {
            set_attr(&spin, "data-spinning", Some("false"));
        }
        if let Some(button) = page.find("[data-refresh]") {
            set_attr(&button, "disabled", None);
        }
        // A later choice has its own redraw on the way; a failed one leaves what is there.
        if *page.selected.borrow() != day {
            return;
        }
        let Some(new) = fresh.and_then(|f| f.query_selector("[data-stk-body]").ok().flatten()) else { return };
        let Some(old) = page.find("[data-stk-body]") else { return };
        let held =
            document().active_element().filter(|e| old.contains(Some(e))).and_then(|e| e.get_attribute("data-k"));
        old.set_inner_html(&new.inner_html());
        set_attr(&old, "data-generated", new.get_attribute("data-generated").as_deref());
        page.apply();
        if let Some(key) = held {
            let selector = format!("[data-k='{key}']");
            let again =
                all::<Element>(&old, &selector).into_iter().find(|e| e.closest("[hidden]").ok().flatten().is_none());
            if let Some(again) = again {
                dom::focus(&again);
            }
        }
    });
}

/// A push arrived: redraw now, or when the last drawing is old enough.
fn changed(page: &Rc<Page>) {
    if page.waiting.replace(true) {
        return;
    }
    let wait = (page.drawn.get() + REDRAW_MS - js_sys::Date::now()).max(0.0);
    let page = page.clone();
    later(wait, move || {
        page.waiting.set(false);
        redraw(page);
    });
}

fn disconnect(page: &Page) {
    if let Some((source, _)) = page.source.borrow().as_ref() {
        source.close();
    }
    page.source.borrow_mut().take();
}

fn connect(page: Rc<Page>) {
    if page.source.borrow().is_some() {
        return;
    }
    let Ok(source) = EventSource::new("/api/sohumtracker/stream") else { return };
    let held = page.clone();
    let tick = Closure::<dyn FnMut(Event)>::new(move |_| {
        held.feed("live");
        changed(&held);
    });
    let held = page.clone();
    let open = Closure::<dyn FnMut(Event)>::new(move |_| {
        held.attempt.set(0);
        held.feed("live");
    });
    let held = page.clone();
    let failed = Closure::<dyn FnMut(Event)>::new(move |_| {
        let closed = held.source.borrow().as_ref().is_some_and(|(s, _)| s.ready_state() == EventSource::CLOSED);
        if !closed {
            // The browser is trying again by itself.
            held.feed("connecting");
            return;
        }
        held.feed("offline");
        let ceiling = (2000.0 * f64::from(1_u32 << held.attempt.get().min(5))).min(60_000.0);
        held.attempt.set(held.attempt.get() + 1);
        let page = held.clone();
        later(ceiling / 2.0 + js_sys::Math::random() * (ceiling / 2.0), move || {
            // The closed one's closures are no longer running here.
            disconnect(&page);
            connect(page);
        });
    });
    let _ = source.add_event_listener_with_callback("tick", tick.as_ref().unchecked_ref());
    source.set_onopen(Some(open.as_ref().unchecked_ref()));
    source.set_onerror(Some(failed.as_ref().unchecked_ref()));
    *page.source.borrow_mut() = Some((source, vec![tick, open, failed]));
}

/// The readout under a chart: the mark's parts, or what stood there first.
fn read(chart: &Element, mark: Option<&Element>) {
    let Some(holder) = chart
        .closest(".stk-chart__plot")
        .ok()
        .flatten()
        .and_then(|p| p.parent_element())
        .or_else(|| chart.parent_element())
    else {
        return;
    };
    let Some(readout) = find::<Element>(&holder, ".stk-chart__readout") else { return };
    if !readout.has_attribute("data-hint") {
        set_attr(&readout, "data-hint", Some(&readout.inner_html()));
    }
    let chosen = mark.and_then(|m| m.get_attribute("data-i"));
    for bar in all::<Element>(chart, "[data-bar], .stk-punch__cell") {
        let at = bar.get_attribute("data-bar").or_else(|| bar.get_attribute("data-i"));
        let yes = chosen.is_some() && at == chosen;
        set_attr(&bar, "data-active", Some(if yes { "true" } else { "false" }));
    }
    set_attr(chart, "data-at", chosen.as_deref());
    let Some(mark) = mark else {
        readout.set_inner_html(&readout.get_attribute("data-hint").unwrap_or_default());
        return;
    };
    let said = mark.get_attribute("data-r").unwrap_or_default();
    let mut parts = said.split('|');
    let mut title = dom::esc(parts.next().unwrap_or_default());
    if mark.class_list().contains("stk-punch__cell") {
        let day = chosen.as_deref().map_or(0, |i| dom::parsed(i) as usize / 24);
        let name = find::<Element>(chart.parent_element().as_ref().unwrap_or(chart), &format!("th [data-wd='{day}']"));
        let name = name.and_then(|n| n.text_content()).unwrap_or_default();
        title = [&dom::esc(&name), " ", &title].concat();
    }
    let rest: String = parts.map(|part| ["<span>", &dom::esc(part), "</span>"].concat()).collect();
    readout.set_inner_html(&["<strong>", &title, "</strong>", &rest].concat());
}

/// The chart an event happened in, and the mark of it.
fn chart(event: &Event) -> Option<(Element, Option<Element>)> {
    let target: Element = event.target()?.dyn_into().ok()?;
    let chart = target.closest("[data-plot], .stk-punch").ok()??;
    let mark = target.closest(".stk-chart__hit, .stk-punch__cell").ok().flatten();
    Some((chart, mark))
}

fn arrow(event: &KeyboardEvent) {
    let Some((chart, _)) = chart(event) else { return };
    let grid = chart.class_list().contains("stk-punch");
    let count: i64 = match grid {
        true => 168,
        false => chart.get_attribute("data-plot").and_then(|c| c.parse().ok()).unwrap_or(0),
    };
    let step: i64 = match event.key().as_str() {
        "ArrowRight" => 1,
        "ArrowLeft" => -1,
        "ArrowDown" if grid => 24,
        "ArrowUp" if grid => -24,
        "Escape" => return read(&chart, None),
        _ => return,
    };
    if count == 0 {
        return;
    }
    event.prevent_default();
    let at = chart.get_attribute("data-at").and_then(|a| a.parse::<i64>().ok());
    let from = at.unwrap_or(match (step > 0, grid) {
        (true, true) => -step,
        (true, false) => -1,
        (false, _) => count,
    });
    let to = (from + step).clamp(0, count - 1);
    let selector = format!("[data-i='{to}']");
    read(&chart, find::<Element>(&chart, &selector).as_ref());
}

fn copy(page: &Rc<Page>, button: Element) {
    let Some(key) = button.get_attribute("data-copy") else { return };
    let origin = window().location().origin().unwrap_or_default();
    let written = window().navigator().clipboard().write_text(&[&origin, "/sohumtracker/", &key].concat());
    let template = page.find("template[data-check]");
    spawn_local(async move {
        // A refused copy just does not flip: the permalink beside it works.
        if JsFuture::from(written).await.is_err() {
            return;
        }
        let before = button.inner_html();
        let check = template.map(|t| t.unchecked_into::<HtmlTemplateElement>().inner_html()).unwrap_or_default();
        let words = button.get_attribute("data-copied").unwrap_or_default();
        button.set_inner_html(&[&check, "<span>", &dom::esc(&words), "</span>"].concat());
        later(2000.0, move || button.set_inner_html(&before));
    });
}

// Push to this device (`hooks/usePushSubscription.ts`).

fn get(of: &JsValue, name: &str) -> JsValue {
    Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

async fn call(of: &JsValue, name: &str, argument: &JsValue) -> Option<JsValue> {
    let function: Function = get(of, name).dyn_into().ok()?;
    let promise: Promise = function.call1(of, argument).ok()?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

fn some(value: Option<JsValue>) -> Option<JsValue> {
    value.filter(|v| !v.is_null() && !v.is_undefined())
}

async fn manager() -> Option<JsValue> {
    let window: JsValue = window().into();
    if get(&window, "PushManager").is_undefined() || get(&window, "Notification").is_undefined() {
        return None;
    }
    let workers = some(Some(get(&get(&window, "navigator"), "serviceWorker")))?;
    let registration = some(call(&workers, "getRegistration", &JsValue::UNDEFINED).await)?;
    some(Some(get(&registration, "pushManager")))
}

async fn public_key() -> Option<String> {
    let key = api::get::<Value>("/api/push/public-key").await.ok()?;
    key["key"].as_str().filter(|k| !k.is_empty()).map(str::to_owned)
}

async fn subscribe() -> Option<()> {
    let notification = get(&window(), "Notification");
    let allowed = call(&notification, "requestPermission", &JsValue::UNDEFINED).await?;
    if allowed.as_string().as_deref() != Some("granted") {
        return None;
    }
    let mut text = public_key().await?.replace('-', "+").replace('_', "/");
    text += &"=".repeat((4 - text.len() % 4) % 4);
    let bytes: Vec<u8> = window().atob(&text).ok()?.chars().map(|c| c as u8).collect();
    let options = Object::new();
    Reflect::set(&options, &"userVisibleOnly".into(), &true.into()).ok()?;
    Reflect::set(&options, &"applicationServerKey".into(), &Uint8Array::from(bytes.as_slice())).ok()?;
    let subscription = call(&manager().await?, "subscribe", &options).await?;
    let text = js_sys::JSON::stringify(&subscription).ok()?.as_string()?;
    let whole: Value = serde_json::from_str(&text).ok()?;
    let body = json!({ "endpoint": whole["endpoint"], "keys": whole["keys"] });
    if api::send::<Value>("POST", "/api/push/subscribe", &body).await.is_err() {
        let _ = call(&subscription, "unsubscribe", &JsValue::UNDEFINED).await;
        return None;
    }
    Some(())
}

/// The button where this browser can push; what says it cannot, where not.
fn push_ready(page: Rc<Page>) {
    let Some(button) = page.find("[data-alert]") else { return };
    spawn_local(async move {
        let manager = manager().await;
        match (manager, public_key().await) {
            (Some(manager), Some(_)) => {
                let now = some(call(&manager, "getSubscription", &JsValue::UNDEFINED).await);
                page.subscribed.set(now.is_some());
            }
            _ => {
                set_style(&button, "display", Some("none"));
                if let Some(note) = page.find("[data-unsupported]") {
                    set_style(&note, "display", None);
                }
            }
        }
    });
}

fn alert(page: Rc<Page>, button: Element) {
    if page.saving.replace(true) {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    let word = move |b: &Element, name: &str| b.get_attribute(name).unwrap_or_default();
    spawn_local(async move {
        let next = button.get_attribute("aria-pressed").as_deref() != Some("true");
        // Permission first, and only when turning it on.
        if next && !page.subscribed.get() {
            if subscribe().await.is_none() {
                toast::error(word(&button, "data-denied"));
                page.saving.set(false);
                set_attr(&button, "disabled", None);
                return;
            }
            page.subscribed.set(true);
        }
        let body = json!({ "enabled": next });
        if api::send::<Value>("POST", "/api/sohumtracker/alert", &body).await.is_ok() {
            set_attr(&button, "aria-pressed", Some(if next { "true" } else { "false" }));
            let label = word(&button, if next { "data-enabled" } else { "data-enable" });
            set_attr(&button, "aria-label", Some(&label));
            if let Some(words) = find::<Element>(&button, ".stk-btn__label") {
                words.set_text_content(Some(&label));
            }
            let icon = page.find(if next { "template[data-ring]" } else { "template[data-bell]" });
            if let (Some(icon), Some(slot)) = (icon, find::<Element>(&button, "[data-alert-icon]")) {
                slot.set_inner_html(&icon.unchecked_into::<HtmlTemplateElement>().inner_html());
            }
            toast::success(word(&button, if next { "data-on" } else { "data-off" }));
        } else {
            toast::error(word(&button, "data-failed"));
        }
        page.saving.set(false);
        set_attr(&button, "disabled", None);
    });
}

fn refresh(page: Rc<Page>) {
    if let Some(spin) = page.find(".stk-spin") {
        set_attr(&spin, "data-spinning", Some("true"));
    }
    if let Some(button) = page.find("[data-refresh]") {
        set_attr(&button, "disabled", Some(""));
    }
    redraw(page);
}

fn click(page: &Rc<Page>, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(button) = target.closest("button").ok().flatten() else { return };
    let of = |name: &str| button.get_attribute(name);
    if button.has_attribute("data-refresh") {
        refresh(page.clone());
    } else if button.has_attribute("data-alert") {
        alert(page.clone(), button.clone());
    } else if let Some(metric) = of("data-metric") {
        *page.metric.borrow_mut() = metric;
        page.apply();
    } else if let Some(punch) = of("data-punch") {
        *page.punch.borrow_mut() = punch;
        page.apply();
    } else if let Some(month) = of("data-go") {
        let forward = of("data-k").unwrap_or_default();
        *page.month.borrow_mut() = month.clone();
        page.apply();
        let selector = format!("[data-month='{month}'] [data-k='{forward}']:not([disabled])");
        if let Some(same) = page.find(&selector) {
            dom::focus(&same);
        }
    } else if let Some(date) = of("data-date") {
        *page.month.borrow_mut() = date.chars().take(7).collect();
        for day in page.all("[data-date]") {
            let yes = if day.get_attribute("data-date").as_deref() == Some(date.as_str()) { "true" } else { "false" };
            set_attr(&day, "data-selected", Some(yes));
            set_attr(&day, "aria-pressed", Some(yes));
        }
        *page.selected.borrow_mut() = date;
        redraw(page.clone());
    } else if button.has_attribute("data-copy") {
        copy(page, button.clone());
    }
}

pub fn attach(root: Element) {
    let selected = root.get_attribute("data-odds-tracker").unwrap_or_default();
    let page = Rc::new(Page {
        month: RefCell::new(selected.chars().take(7).collect()),
        selected: RefCell::new(selected),
        metric: RefCell::new("online".into()),
        punch: RefCell::new("voice".into()),
        drawn: Cell::new(js_sys::Date::now()),
        root: Some(root.clone()),
        ..Page::default()
    });
    let held = page.clone();
    let mut kept = vec![on(&root, "click", move |event| click(&held, &event))];
    for name in ["pointerover", "pointerdown"] {
        kept.push(on(&root, name, |event| {
            if let Some((chart, Some(mark))) = chart(&event) {
                read(&chart, Some(&mark));
            }
        }));
    }
    for name in ["pointerout", "focusout"] {
        kept.push(on(&root, name, |event| {
            let Some((chart, _)) = chart(&event) else { return };
            let to = event
                .dyn_ref::<MouseEvent>()
                .and_then(MouseEvent::related_target)
                .and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            // A finger lifted is not a pointer gone elsewhere.
            if !chart.contains(to.as_ref()) && (event.type_() == "focusout" || to.is_some()) {
                read(&chart, None);
            }
        }));
    }
    kept.push(on(&root, "keydown", |event| {
        if let Some(event) = event.dyn_ref::<KeyboardEvent>() {
            arrow(event);
        }
    }));
    let held = page.clone();
    kept.push(dom::capture(&root, "error", move |event| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if let Some(image) = target.filter(|t| t.class_list().contains("stk-profile__avatar")) {
            held.fall_back(&image);
        }
    }));
    let held = page.clone();
    kept.push(on(&window(), "pagehide", move |_| disconnect(&held)));
    let held = page.clone();
    kept.push(on(&window(), "pageshow", move |_| {
        held.attempt.set(0);
        connect(held.clone());
    }));
    let held = page.clone();
    kept.push(on(&document(), "visibilitychange", move |_| {
        if document().visibility_state() == web_sys::VisibilityState::Visible {
            held.attempt.set(0);
            connect(held.clone());
            refresh(held.clone());
        }
    }));
    kept.into_iter().for_each(std::mem::forget);

    let held = page.clone();
    let tick = Closure::<dyn Fn()>::new(move || held.age());
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 1000);
    tick.forget();
    page.apply();
    connect(page.clone());
    push_ready(page);
}
