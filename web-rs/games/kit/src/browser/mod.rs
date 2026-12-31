//! The page a game runs on: it starts, hears the reader and shows what the game draws.

mod audio;
mod canvas;
mod dom;
pub(crate) mod hub;
mod net;
mod report;
mod site;
mod tape;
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
    Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent, PointerEvent,
};

use crate::cx::{Cx, Effect, Hands, Hub, Key, Line, Pointer, Pointing, Start, Touch, User};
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
    assets: String,
}

struct Stage<G: Game> {
    game: RefCell<G>,
    /// What stands on the page.
    html: RefCell<String>,
    root: Element,
    audio: audio::Audio,
    tape: tape::Tape,
    /// The fingers on `data-touch`, and what each is on.
    touches: RefCell<Vec<(i32, String)>>,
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
    let start = Start { user: seed.user, path, query, hub: seed.hub, assets: seed.assets };
    let mut cx = cx(Hands::default());
    let game = G::new(&start, &mut cx);
    let hub = start.hub;
    let stage = Rc::new(Stage {
        game: RefCell::new(game),
        // The server put the cover there.
        html: RefCell::new(G::cover().into_string()),
        root,
        audio: audio::Audio::default(),
        tape: tape::Tape::default(),
        touches: RefCell::default(),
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
    fn cx(&self) -> Cx<G::Msg> {
        let mut cx = cx(self.hands.borrow().clone());
        cx.music = self.tape.music(&self.audio);
        let tape = self.tape.clone();
        cx.samples = Some(Box::new(move || tape.samples()));
        cx
    }

    fn send(self: &Rc<Self>, msg: G::Msg) {
        self.send_at(msg, None);
    }

    /// A message from a press or a release, which says when it happened.
    fn send_at(self: &Rc<Self>, msg: G::Msg, pressed: Option<f64>) {
        let mut cx = self.cx();
        cx.pressed = pressed;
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
                Effect::Tape(command) => {
                    let stage = self.clone();
                    // The view may say what became of a load, and nothing else would redraw it.
                    self.tape.carry(&self.audio, command, move || stage.woke());
                }
                Effect::Submit { method, path, form, then } => {
                    let stage = self.clone();
                    let data = document()
                        .query_selector(form)
                        .ok()
                        .flatten()
                        .and_then(|form| web_sys::FormData::new_with_form(form.dyn_ref()?).ok());
                    wasm_bindgen_futures::spawn_local(async move {
                        let answer = match data {
                            Some(data) => net::submit(method, &path, &data).await,
                            None => net::nobody(),
                        };
                        stage.send(then(answer));
                    });
                }
                Effect::Go(url) => drop(window().location().assign(&url)),
                // Once the page shows it.
                Effect::Focus(selector) => after(0.0, move || {
                    if let Ok(Some(found)) = document().query_selector(&selector) {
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
                Effect::Address(query) => {
                    let path = window().location().pathname().unwrap_or_default();
                    let mark = if query.is_empty() { "" } else { "?" };
                    if let Ok(history) = window().history() {
                        let url = [&path, mark, &query].concat();
                        // The state another script put there is left as it is.
                        let state = history.state().unwrap_or(JsValue::NULL);
                        let _ = history.replace_state_with_url(&state, "", Some(&url));
                    }
                }
                Effect::Media(selector, volume) => after(0.0, move || {
                    let found = document().query_selector(selector).ok().flatten();
                    let Some(media) = found.and_then(|el| el.dyn_into::<web_sys::HtmlMediaElement>().ok()) else {
                        return;
                    };
                    match volume {
                        Some(volume) => {
                            media.set_volume(volume.clamp(0.0, 1.0));
                            // A browser that wants a gesture first refuses; nothing is heard.
                            drop(media.play());
                        }
                        None => drop(media.pause()),
                    }
                }),
                Effect::Copy(query) => {
                    let place = window().location();
                    let origin = place.origin().unwrap_or_default();
                    let path = place.pathname().unwrap_or_default();
                    // Refused where the page may not write to it; there is nothing else to do then.
                    drop(window().navigator().clipboard().write_text(&[&origin, &path, "?", &query].concat()));
                }
                Effect::Vibrate(ms) => drop(window().navigator().vibrate_with_duration(ms)),
            }
        }
    }

    /// A track was decoded, or could not be: the game hears it through a frame.
    fn woke(self: &Rc<Self>) {
        let stage = self.clone();
        after(0.0, move || {
            let mut cx = stage.cx();
            stage.game.borrow_mut().loaded(&mut cx);
            stage.carry(cx);
            stage.show();
        });
    }

    fn leave(&self) {
        if let Some(line) = self.line.take() {
            line.leave();
        }
    }

    fn draw(self: &Rc<Self>) {
        if G::CANVAS
            && let Some(mut canvas) = self.canvas.find(&self.root)
        {
            canvas.tape = Some(self.tape.clone());
            self.game.borrow_mut().draw(&canvas);
            let msg = canvas.fresh.then(|| self.game.borrow().resized(canvas.width, canvas.height)).flatten();
            if let Some(msg) = msg {
                // After this drawing is done: the message draws again.
                let stage = self.clone();
                after(0.0, move || stage.send(msg));
            }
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

    /// What is held on the controllers, for a game with a canvas: they send no events.
    fn read_pads(&self) {
        if !G::CANVAS {
            return;
        }
        let Ok(pads) = window().navigator().get_gamepads() else { return };
        self.hands.borrow_mut().pads = pads
            .iter()
            .filter_map(|pad| pad.dyn_into::<web_sys::Gamepad>().ok())
            .map(|pad| {
                let buttons = pad.buttons();
                (0..buttons.length())
                    .filter(|&i| buttons.get(i).unchecked_into::<web_sys::GamepadButton>().pressed())
                    .collect()
            })
            .collect();
    }

    fn next_frame(self: &Rc<Self>) {
        if self.frame.borrow().is_none() {
            let stage = self.clone();
            let frame = move || {
                if !stage.game.borrow().moving() {
                    stage.running.set(false);
                    return;
                }
                stage.read_pads();
                let mut cx = stage.cx();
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
            // The page would scroll. A key the game answers is left alone: `pressed` passes over one whose default is
            // already prevented, and keeps the page still itself.
            let game = stage.game.borrow();
            if game.playing() && (code.starts_with("Arrow") || code == "Space" && !on_control(&event)) {
                let asked = Key { key: key.key(), code: code.clone(), repeat: key.repeat(), ..Key::default() };
                if game.key(&asked).is_none() {
                    event.prevent_default();
                }
            }
            drop(game);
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
        for kind in ["touchend", "click", "keydown"] {
            let stage = self.clone();
            on(&window(), kind, move |_| stage.audio.wake());
        }
        // First, so that a message knows the press it comes from.
        if G::CANVAS {
            self.mind_hands();
        }
        for (kind, attribute) in [("click", "data-do"), ("pointerdown", "data-down"), ("pointerover", "data-over")] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                let Some(msg) = stage.message(&event, attribute, None) else { return };
                // The press that begins a hold, and not a second finger's while it lasts.
                if attribute == "data-down" && stage.waits_for_up().is_none() {
                    stage.held.set(event.dyn_ref().map(PointerEvent::pointer_id));
                }
                // A form's default button, which Enter in its field presses, sends the message and not the form.
                let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                if from.is_some_and(|el| el.closest("button[type=submit][data-do]").ok().flatten().is_some()) {
                    event.prevent_default();
                }
                stage.send_at(msg, Some(event.time_stamp()));
            });
        }
        let stage = self.clone();
        on(&self.root, "pointerdown", move |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
            let Some(on) = from.and_then(|el| el.closest("[data-touch]").ok()??.get_attribute("data-touch")) else {
                return;
            };
            stage.touches.borrow_mut().push((finger.pointer_id(), on.clone()));
            let touch = Touch { on, id: finger.pointer_id(), up: false };
            let msg = stage.game.borrow().touch(&touch);
            if let Some(msg) = msg {
                event.prevent_default();
                stage.send_at(msg, Some(event.time_stamp()));
            }
        });
        for kind in ["pointerup", "pointercancel"] {
            let stage = self.clone();
            on(&window(), kind, move |event| {
                let id = event.unchecked_ref::<PointerEvent>().pointer_id();
                let held = {
                    let mut touches = stage.touches.borrow_mut();
                    touches.iter().position(|(held, _)| *held == id).map(|i| touches.remove(i))
                };
                let Some((id, on)) = held else { return };
                let msg = stage.game.borrow().touch(&Touch { on, id, up: true });
                if let Some(msg) = msg {
                    stage.send_at(msg, Some(event.time_stamp()));
                }
            });
        }
        self.follow_pointers();
        // The browser asks before it leaves work that is not saved.
        let stage = self.clone();
        on(&window(), "beforeunload", move |event| {
            if stage.game.borrow().unsaved() {
                event.prevent_default();
            }
        });
        let stage = self.clone();
        on(&window(), "keyup", move |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            if event.target().is_some_and(|target| typed(&target).is_some()) {
                return;
            }
            let dialog = stage.dialog.borrow().is_some();
            let key = Key { key: key.key(), code: key.code(), dialog, ..Key::default() };
            let msg = stage.game.borrow().key_up(&key);
            if let Some(msg) = msg {
                stage.send_at(msg, Some(event.time_stamp()));
            }
        });
        for kind in ["input", "change"] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                let Some(value) = event.target().and_then(|target| typed(&target)) else { return };
                if let Some(msg) = stage.message(&event, &["data-", kind].concat(), Some(&value)) {
                    stage.send(msg);
                }
            });
        }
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

    /// `data-pointer`: what is dragged on.
    fn follow_pointers(self: &Rc<Self>) {
        for (kind, what) in [
            ("pointerdown", Pointing::Down),
            ("pointermove", Pointing::Move),
            ("pointerup", Pointing::Up),
            ("pointercancel", Pointing::Up),
            ("pointerout", Pointing::Leave),
            ("wheel", Pointing::Wheel),
        ] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                let Some(on) = from.and_then(|el| el.closest("[data-pointer]").ok().flatten()) else { return };
                let mouse: &web_sys::MouseEvent = event.unchecked_ref();
                let finger = event.dyn_ref::<PointerEvent>();
                if finger.is_some_and(|finger| !finger.is_primary()) {
                    return;
                }
                // Into an element of its own is no leaving.
                if what == Pointing::Leave && mouse.related_target().is_some_and(|to| on.contains(to.dyn_ref())) {
                    return;
                }
                if what == Pointing::Down
                    && let Some(finger) = finger
                {
                    // The rest of the gesture is heard here, wherever the pointer goes.
                    let _ = on.set_pointer_capture(finger.pointer_id());
                }
                let at = on.get_bounding_client_rect();
                let pointer = Pointer {
                    on: on.get_attribute("data-pointer").unwrap_or_default(),
                    what,
                    x: f64::from(mouse.client_x()) - at.left(),
                    y: f64::from(mouse.client_y()) - at.top(),
                    width: at.width(),
                    height: at.height(),
                    button: mouse.button(),
                    shift: mouse.shift_key(),
                    ctrl: mouse.ctrl_key() || mouse.meta_key(),
                    wheel: event.dyn_ref::<web_sys::WheelEvent>().map_or(0.0, web_sys::WheelEvent::delta_y),
                };
                let msg = stage.game.borrow().pointer(&pointer);
                if let Some(msg) = msg {
                    if what == Pointing::Wheel {
                        event.prevent_default();
                    }
                    stage.send_at(msg, Some(event.time_stamp()));
                }
            });
        }
        on(&self.root, "contextmenu", move |event| {
            let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
            if from.is_some_and(|el| el.closest("[data-pointer]").ok().flatten().is_some()) {
                event.prevent_default();
            }
        });
    }

    fn pressed(self: &Rc<Self>, event: &KeyboardEvent) {
        // With one held, a key is the browser's. One of them by itself is a key like any other: a game may bind it.
        let held = !G::KEYBOARD && (event.meta_key() || event.ctrl_key() || event.alt_key());
        if event.default_prevented() || held && !matches!(event.key().as_str(), "Control" | "Alt" | "Meta") {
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
        let ticks = target.as_ref().is_some_and(|el| el.matches("[type=checkbox],[type=radio]").unwrap_or(false));
        let writing = (!ticks || G::KEYBOARD) && target.as_ref().is_some_and(|el| typed(el).is_some());
        if writing && key != "Escape" {
            return;
        }
        // Enter and Space press what has the keyboard, as they do everywhere.
        let pressable = target.as_ref().and_then(|el| el.closest("button,a[href]").ok().flatten()).is_some();
        let on_control = ticks || pressable;
        if on_control && (key == "Enter" || key == " " && (!G::KEYBOARD || dialog)) {
            return;
        }
        let at = target.and_then(|el| el.closest("[data-keys]").ok().flatten()?.get_attribute("data-keys"));
        let key = Key {
            key,
            code: event.code(),
            repeat: event.repeat(),
            dialog,
            shift: event.shift_key(),
            ctrl: event.ctrl_key() || event.meta_key(),
            alt: event.alt_key(),
            at: at.unwrap_or_default(),
        };
        let msg = self.game.borrow().key(&key);
        if let Some(msg) = msg {
            event.prevent_default();
            self.send_at(msg, Some(event.time_stamp()));
        }
    }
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
            // One line for each file chosen: its size in bytes, a space, its name.
            "file" => field.files().map_or_else(String::new, |files| {
                let line = |i| files.get(i).map(|file| format!("{} {}", file.size() as u64, file.name()));
                (0..files.length()).filter_map(line).collect::<Vec<_>>().join("\n")
            }),
            _ => field.value(),
        });
    }
    if let Some(field) = target.dyn_ref::<HtmlTextAreaElement>() {
        return Some(field.value());
    }
    target.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value)
}
