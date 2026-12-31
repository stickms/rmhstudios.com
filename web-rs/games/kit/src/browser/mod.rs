//! The page a game runs on: it starts, hears the reader and shows what the game draws.

mod audio;
mod canvas;
mod dom;
pub(crate) mod hub;
mod net;
mod report;
mod site;
mod wake;

pub use canvas::Canvas;
pub use dom::{document, kept, now, window};
pub use wasm_bindgen;
pub use web_sys;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::Deserialize;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent, MouseEvent,
    PointerEvent,
};

use crate::cx::{Cx, Effect, Hands, Hub, Key, Line, Start, User};
use crate::{Game, diff, words};
use dom::{Real, after, on};

/// What the server says about this page and its reader (`crates/server/src/play.rs`).
#[derive(Default, Deserialize)]
#[serde(default)]
struct Seed {
    user: Option<User>,
    /// The catalog's title this page is, for the recents.
    title: Option<site::Title>,
    hub: Option<Hub>,
}

struct Stage<G: Game> {
    game: RefCell<G>,
    /// What stands on the page.
    html: RefCell<String>,
    root: Element,
    audio: audio::Audio,
    wake: wake::Wake,
    running: Cell<bool>,
    /// The finger, or the mouse, whose lifting `data-up` waits for.
    held: Cell<Option<i32>>,
    /// The dialogs open, and what had the keyboard before the first.
    dialog: RefCell<Option<Option<HtmlElement>>>,
    frame: RefCell<Option<Closure<dyn FnMut()>>>,
    canvas: canvas::Place,
    hands: RefCell<Hands>,
    hub: Option<Hub>,
    line: RefCell<Option<Box<dyn Line>>>,
}

fn json<T: serde::de::DeserializeOwned + Default>(id: &str) -> T {
    let text = document().get_element_by_id(id).and_then(|el| el.text_content()).unwrap_or_default();
    crate::json::read(&text).unwrap_or_default()
}

/// Starts `G` on the page the server drew for it.
pub fn run<G: Game>() {
    report::install(G::ID, G::NAME);
    let Some(root) = document().get_element_by_id("play") else { return };
    let html = document().document_element();
    let language = html.and_then(|html| html.get_attribute("lang")).unwrap_or_else(|| "en".into());
    words::provide(language, json("play-words"));
    let seed: Seed = json("play-seed");
    let signed_in = seed.user.is_some();
    let query = window().location().search().unwrap_or_default().trim_start_matches('?').to_owned();
    let path = window().location().pathname().unwrap_or_default();
    let start = Start { user: seed.user, query, path, hub: seed.hub };
    let mut cx = cx(Hands::default());
    let game = G::new(&start, &mut cx);
    let hub = start.hub;
    let stage = Rc::new(Stage {
        game: RefCell::new(game),
        // The server put the cover there.
        html: RefCell::new(G::cover().into_string()),
        root,
        audio: audio::Audio::default(),
        wake: wake::Wake::default(),
        running: Cell::new(false),
        held: Cell::new(None),
        dialog: RefCell::default(),
        frame: RefCell::default(),
        canvas: canvas::Place::default(),
        hands: RefCell::default(),
        hub,
        line: RefCell::default(),
    });
    stage.carry(cx);
    stage.show();
    if let Some(wait) = document().get_element_by_id("play-wait") {
        wait.remove();
    }
    stage.listen();
    report::started();
    site::attach(seed.title, G::ID, signed_in);
    // It lives as long as the page.
    std::mem::forget(stage);
}

fn cx<M>(hands: Hands) -> Cx<M> {
    let mut cx = Cx::new(now(), js_sys::Date::now(), (js_sys::Math::random() * 4_294_967_296.0) as u32 as i32);
    cx.hands = hands;
    cx
}

impl<G: Game> Stage<G> {
    fn send(self: &Rc<Self>, msg: G::Msg) {
        let mut cx = cx(self.hands.borrow().clone());
        self.game.borrow_mut().update(msg, &mut cx);
        self.carry(cx);
        self.show();
    }

    fn carry(self: &Rc<Self>, cx: Cx<G::Msg>) {
        for effect in cx.effects {
            match effect {
                Effect::Later(ms, msg) => {
                    let stage = self.clone();
                    after(ms, move || stage.send(msg));
                }
                Effect::Ask { method, path, body, then } => {
                    let stage = self.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        let answer = net::ask(method, &path, body).await;
                        if let Some(then) = then {
                            stage.send(then(answer));
                        }
                    });
                }
                Effect::Store(key, value) => dom::keep(&key, value.as_deref()),
                Effect::Sound(sounds) => self.audio.play(&sounds),
                Effect::Go(url) => drop(window().location().assign(&url)),
                Effect::Push(url, title) => {
                    if let Ok(history) = window().history() {
                        let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&url));
                    }
                    document().set_title(&title);
                    window().scroll_to_with_x_and_y(0.0, 0.0);
                }
                Effect::Copy(text, then) => {
                    let stage = self.clone();
                    let wrote = window().navigator().clipboard().write_text(&text);
                    wasm_bindgen_futures::spawn_local(async move {
                        let done = wasm_bindgen_futures::JsFuture::from(wrote).await.is_ok();
                        stage.send(then(done));
                    });
                }
                // Once the page shows it.
                Effect::Focus(selector) => after(0.0, move || {
                    if let Ok(Some(found)) = document().query_selector(selector) {
                        let _ = found.unchecked_into::<HtmlElement>().focus();
                    }
                }),
                Effect::Join(path, hear, open) => {
                    self.leave();
                    let Some(hub) = &self.hub else { continue };
                    let stage = self.clone();
                    let line = open(hub, &path, Box::new(move |what| stage.send(hear(what))));
                    self.line.replace(Some(line));
                }
                Effect::Emit(name, data) => {
                    if let Some(line) = &*self.line.borrow() {
                        line.emit(&name, &data);
                    }
                }
                Effect::Leave => self.leave(),
                Effect::Vibrate(ms) => drop(window().navigator().vibrate_with_duration(ms)),
            }
        }
    }

    fn leave(&self) {
        if let Some(line) = self.line.take() {
            line.leave();
        }
    }

    fn draw(&self) {
        if G::CANVAS
            && let Some(canvas) = self.canvas.find(&self.root)
        {
            self.game.borrow_mut().draw(&canvas);
        }
    }

    fn show(self: &Rc<Self>) {
        let (html, moving, playing) = {
            let game = self.game.borrow();
            (game.view().into_string(), game.moving(), game.playing())
        };
        diff::update(&Real, &self.root, &self.html.borrow(), &html);
        let dialog = html.contains("aria-modal=\"true\"");
        self.html.replace(html);
        self.mind(dialog);
        self.wake.set(playing);
        self.draw();
        self.game.borrow_mut().shown(&self.root);
        if moving && !self.running.replace(true) {
            self.next_frame();
        }
    }

    /// The keyboard goes into a dialog as it opens and back to where it was as it closes.
    fn mind(&self, open: bool) {
        let was = self.dialog.borrow().is_some();
        if open && !was {
            let before = document().active_element().and_then(|el| el.dyn_into::<HtmlElement>().ok());
            self.dialog.replace(Some(before));
            if let Some(first) = self.in_dialog().into_iter().next() {
                let _ = first.focus();
            }
        } else if was && !open {
            let before = self.dialog.borrow_mut().take().flatten();
            if let Some(before) = before.filter(|el| el.is_connected()) {
                let _ = before.focus();
            }
        }
    }

    /// What the keyboard can stand on in the dialog on top.
    fn in_dialog(&self) -> Vec<HtmlElement> {
        let Ok(dialogs) = self.root.query_selector_all("[aria-modal=true]") else { return Vec::new() };
        let Some(top) = dialogs.length().checked_sub(1).and_then(|last| dialogs.item(last)) else { return Vec::new() };
        let what = "button:not([disabled]),a[href],input,select,textarea,[tabindex=\"0\"]";
        let Ok(found) = top.unchecked_ref::<Element>().query_selector_all(what) else { return Vec::new() };
        (0..found.length()).filter_map(|i| found.item(i)?.dyn_into().ok()).collect()
    }

    fn next_frame(self: &Rc<Self>) {
        if self.frame.borrow().is_none() {
            let stage = self.clone();
            let frame = move || {
                if !stage.game.borrow().moving() {
                    stage.running.set(false);
                    return;
                }
                let mut cx = cx(stage.hands.borrow().clone());
                stage.game.borrow_mut().frame(&mut cx);
                stage.carry(cx);
                stage.show();
                stage.next_frame();
            };
            self.frame.replace(Some(Closure::new(frame)));
        }
        if let Some(frame) = &*self.frame.borrow() {
            let _ = window().request_animation_frame(frame.as_ref().unchecked_ref());
        }
    }

    /// The message an element's attribute holds, from the pressed one upwards.
    fn message(&self, event: &Event, attribute: &str, value: Option<&str>) -> Option<G::Msg> {
        let from: Element = event.target()?.dyn_into().ok()?;
        let on = from.closest(&["[", attribute, "]"].concat()).ok()??;
        if on.has_attribute("disabled") || on.get_attribute("aria-disabled").as_deref() == Some("true") {
            return None;
        }
        let mut msg = on.get_attribute(attribute)?;
        if let Some(value) = value {
            msg = msg.replace("\"$value\"", &crate::json::write(value)?);
        }
        crate::json::read(&msg)
    }

    /// What the page does when what is held is let go.
    fn waits_for_up(&self) -> Option<G::Msg> {
        crate::json::read(&self.root.query_selector("[data-up]").ok()??.get_attribute("data-up")?)
    }

    /// Keeps what the hands hold, for a game with a canvas.
    fn mind_hands(self: &Rc<Self>) {
        let stage = self.clone();
        on(&window(), "keydown", move |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            let field = event.target().is_some_and(|target| typed(&target).is_some());
            if field || key.meta_key() || key.ctrl_key() || key.alt_key() || stage.dialog.borrow().is_some() {
                return;
            }
            let code = key.code();
            // The page would scroll.
            if stage.game.borrow().playing() && (code.starts_with("Arrow") || code == "Space" && !on_control(&event)) {
                event.prevent_default();
            }
            let mut hands = stage.hands.borrow_mut();
            if !hands.holds(&code) {
                hands.keys.push(code);
            }
        });
        let stage = self.clone();
        on(&window(), "keyup", move |event| {
            let code = event.unchecked_ref::<KeyboardEvent>().code();
            stage.hands.borrow_mut().keys.retain(|held| *held != code);
        });
        // A key let go in another window is never heard of.
        let stage = self.clone();
        on(&window(), "blur", move |_| *stage.hands.borrow_mut() = Hands::default());
        for kind in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
            let stage = self.clone();
            on(&window(), kind, move |event| {
                let finger: &PointerEvent = event.unchecked_ref();
                if !finger.is_primary() {
                    return;
                }
                let Some((left, top)) = stage.canvas.corner(&stage.root) else { return };
                let mut hands = stage.hands.borrow_mut();
                hands.at = Some((f64::from(finger.client_x()) - left, f64::from(finger.client_y()) - top));
                match kind {
                    "pointerdown" => hands.down = true,
                    "pointermove" => {}
                    _ => hands.down = false,
                }
            });
        }
        let stage = self.clone();
        on(&window(), "resize", move |_| stage.draw());
    }

    fn listen(self: &Rc<Self>) {
        // First, so that a message knows the press it comes from.
        if G::CANVAS {
            self.mind_hands();
        }
        for (kind, attribute) in [("click", "data-do"), ("pointerdown", "data-down"), ("pointerover", "data-over")] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                // A link that the game follows itself; with a modifier or another button the browser does.
                let link = attribute == "data-do" && linked(&event);
                if link && event.dyn_ref::<MouseEvent>().is_some_and(elsewhere) {
                    return;
                }
                let Some(msg) = stage.message(&event, attribute, None) else { return };
                if link {
                    event.prevent_default();
                }
                // The press that begins a hold, and not a second finger's while it lasts.
                if attribute == "data-down" && stage.waits_for_up().is_none() {
                    stage.held.set(event.dyn_ref().map(PointerEvent::pointer_id));
                }
                stage.send(msg);
            });
        }
        for kind in ["input", "change"] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                let Some(value) = event.target().and_then(|target| typed(&target)) else { return };
                if let Some(msg) = stage.message(&event, &["data-", kind].concat(), Some(&value)) {
                    stage.send(msg);
                }
            });
        }
        let stage = self.clone();
        on(&self.root, "submit", move |event| {
            event.prevent_default();
            if let Some(msg) = stage.message(&event, "data-submit", None) {
                stage.send(msg);
            }
        });
        // A field whose text has to be typed: nothing is put into it or taken out.
        for kind in ["paste", "copy", "cut"] {
            on(&self.root, kind, |event| {
                let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                if target.is_some_and(|el| el.has_attribute("data-nopaste")) {
                    event.prevent_default();
                }
            });
        }
        // A picture that does not load shows what `data-fallback` names. The news of it does not rise, so it is heard
        // on its way down.
        let swap = Closure::<dyn FnMut(Event)>::new(|event: Event| {
            let Some(picture) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else { return };
            if let Some(to) = picture.get_attribute("data-fallback") {
                let _ = picture.remove_attribute("data-fallback");
                let _ = picture.remove_attribute("srcset");
                let _ = picture.set_attribute("src", &to);
            }
        });
        let _ =
            self.root.add_event_listener_with_callback_and_bool("error", swap.into_js_value().unchecked_ref(), true);
        let stage = self.clone();
        on(&window(), "popstate", move |_| {
            let location = window().location();
            let path = location.pathname().unwrap_or_default();
            let query = location.search().unwrap_or_default();
            let msg = stage.game.borrow().address(&path, query.trim_start_matches('?'));
            if let Some(msg) = msg {
                stage.send(msg);
            }
        });
        // A finger that is lifted anywhere, and one the browser took away.
        for kind in ["pointerup", "pointercancel"] {
            let stage = self.clone();
            on(&window(), kind, move |event| {
                let Some(msg) = stage.waits_for_up() else { return };
                if stage.held.get().is_none() || stage.held.get() == event.dyn_ref().map(PointerEvent::pointer_id) {
                    stage.send(msg);
                }
            });
        }
        let stage = self.clone();
        on(&window(), "keydown", move |event| stage.pressed(event.unchecked_ref()));
        let stage = self.clone();
        let away = move || {
            let msg = stage.game.borrow().away();
            if let Some(msg) = msg {
                stage.send(msg);
            }
        };
        let gone = away.clone();
        on(&document(), "visibilitychange", move |_| {
            if !dom::visible() {
                away();
            }
        });
        // Leaving on iOS does not always say so by itself.
        on(&window(), "pagehide", move |_| gone());
    }

    fn pressed(self: &Rc<Self>, event: &KeyboardEvent) {
        if event.default_prevented() || event.meta_key() || event.ctrl_key() || event.alt_key() {
            return;
        }
        let dialog = self.dialog.borrow().is_some();
        let key = event.key();
        if dialog && key == "Tab" {
            let all = self.in_dialog();
            let here = document().active_element();
            let at = all.iter().position(|el| here.as_ref().is_some_and(|h| h.is_same_node(Some(el))));
            let to = match (at, event.shift_key()) {
                (Some(0) | None, true) => all.last(),
                (Some(at), false) if at + 1 < all.len() => return,
                (_, false) => all.first(),
                (Some(_), true) => return,
            };
            if let Some(to) = to {
                event.prevent_default();
                let _ = to.focus();
            }
            return;
        }
        let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
        if let Some(tab) = target.as_ref().filter(|el| el.get_attribute("role").as_deref() == Some("tab"))
            && arrowed(tab, &key)
        {
            event.prevent_default();
            return;
        }
        let ticks = target.as_ref().is_some_and(|el| el.matches("[type=checkbox],[type=radio]").unwrap_or(false));
        // A field that only listens for keys (`data-keys`) hands every one to the game.
        let keys = target.as_ref().is_some_and(|el| el.has_attribute("data-keys"));
        let writing = !ticks && !keys && target.as_ref().is_some_and(|el| typed(el).is_some());
        if writing && key != "Escape" {
            return;
        }
        // Enter and Space press what has the keyboard, as they do everywhere.
        let on_control = ticks || target.and_then(|el| el.closest("button,a[href]").ok().flatten()).is_some();
        if on_control && matches!(key.as_str(), "Enter" | " ") {
            return;
        }
        let key = Key { key, code: event.code(), repeat: event.repeat(), dialog };
        let msg = self.game.borrow().key(&key);
        if let Some(msg) = msg {
            event.prevent_default();
            self.send(msg);
        }
    }
}

/// A tab strip's own keys (WAI-ARIA): the arrows go round, Home and End to the ends, and the tab arrived at is pressed.
/// Says whether `key` was one of them. React's strip reads Left and Right the same way in every script.
fn arrowed(tab: &Element, key: &str) -> bool {
    let step = match key {
        "ArrowRight" | "ArrowDown" => 1,
        "ArrowLeft" | "ArrowUp" => -1,
        "Home" | "End" => 0,
        _ => return false,
    };
    let Ok(Some(list)) = tab.closest("[role=tablist]") else { return false };
    let Ok(found) = list.query_selector_all("[role=tab]:not([disabled])") else { return false };
    let tabs: Vec<HtmlElement> = (0..found.length()).filter_map(|i| found.item(i)?.dyn_into().ok()).collect();
    let Some(at) = tabs.iter().position(|other| other.is_same_node(Some(tab))) else { return false };
    let to = match key {
        "Home" => 0,
        "End" => tabs.len() - 1,
        _ => (at as isize + step).rem_euclid(tabs.len() as isize) as usize,
    };
    if to != at {
        let _ = tabs[to].focus();
        tabs[to].click();
    }
    true
}

/// Whether the pressed thing is a link.
fn linked(event: &Event) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
    target.and_then(|el| el.closest("[data-do]").ok().flatten()).is_some_and(|el| el.tag_name() == "A")
}

/// A press that asks for a new tab or window.
fn elsewhere(press: &MouseEvent) -> bool {
    press.button() != 0 || press.meta_key() || press.ctrl_key() || press.shift_key() || press.alt_key()
}

/// Whether a press of the space bar here is a control's own.
fn on_control(event: &Event) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
    target.is_some_and(|el| el.closest("button,a[href],input").ok().flatten().is_some())
}

/// What a field holds. None for what is no field.
fn typed(target: &JsValue) -> Option<String> {
    if let Some(field) = target.dyn_ref::<HtmlInputElement>() {
        return Some(match field.type_().as_str() {
            "checkbox" | "radio" => field.checked().to_string(),
            _ => field.value(),
        });
    }
    if let Some(field) = target.dyn_ref::<HtmlTextAreaElement>() {
        return Some(field.value());
    }
    target.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value)
}
