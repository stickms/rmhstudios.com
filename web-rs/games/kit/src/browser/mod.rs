//! The page a game runs on: it starts, hears the reader and shows what the game draws.

mod audio;
mod canvas;
mod dom;
mod drag;
pub(crate) mod hub;
mod net;
pub mod page;
pub(crate) mod pictures;
mod report;
mod site;
pub(crate) mod socket;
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

use crate::cx::{Cx, Effect, Finger, Hands, Hub, Key, Line, Point, Pointer, Start, Touch, Turned, User, Wire};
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
    /// And the element it began on.
    touched: RefCell<Vec<(i32, Element)>>,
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
    wire: RefCell<Option<Box<dyn Wire>>>,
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
    let start = Start { user: seed.user, query, hub: seed.hub, assets: seed.assets, path, width: width() };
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
        touched: RefCell::default(),
        wake: wake::Wake::default(),
        running: Cell::new(false),
        held: Cell::new(None),
        dialog: RefCell::default(),
        frame: RefCell::default(),
        canvas: canvas::Place::default(),
        hands: RefCell::default(),
        hub,
        line: RefCell::default(),
        wire: RefCell::default(),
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

/// Where a finger is, from the middle of an element.
fn from_middle(finger: &PointerEvent, el: &Element) -> (f64, f64) {
    let at = el.get_bounding_client_rect();
    let (x, y) = (f64::from(finger.client_x()), f64::from(finger.client_y()));
    (x - at.left() - at.width() / 2.0, y - at.top() - at.height() / 2.0)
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
                Effect::Picture { url, most, blank, then, read } => {
                    let stage = self.clone();
                    read(url, most, blank, Box::new(move |picture| stage.send(then(picture))));
                }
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
                Effect::Call(name, data) => {
                    if let Some(line) = &*self.line.borrow() {
                        line.ask(&name, &data);
                    }
                }
                Effect::Emit(name, data) => {
                    if let Some(line) = &*self.line.borrow() {
                        line.emit(&name, &data);
                    }
                }
                Effect::Leave => self.leave(),
                Effect::Socket(url, hear, dial) => {
                    self.wire.take();
                    let stage = self.clone();
                    let wire = dial(&url, Box::new(move |what| stage.send(hear(what))));
                    self.wire.replace(Some(wire));
                }
                Effect::Write(text) => {
                    if let Some(wire) = &*self.wire.borrow() {
                        wire.write(&text);
                    }
                }
                Effect::Shut => drop(self.wire.take()),
                Effect::Push(url, title) => {
                    if let Ok(history) = window().history() {
                        let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&url));
                    }
                    document().set_title(&title);
                    window().scroll_to_with_x_and_y(0.0, 0.0);
                }
                Effect::Once { method, path, body, headers, then } => {
                    let stage = self.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        let answer = net::once_only(method, &path, body, &headers).await;
                        stage.send(then(answer));
                    });
                }
                Effect::Copy(text, then) => {
                    let stage = self.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        let done = page::copy(&text).await;
                        if let Some(then) = then {
                            stage.send(then(done));
                        }
                    });
                }
                Effect::Address(url) => page::replace_address(&url),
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

    fn draw(&self) {
        if !G::CANVAS {
            return;
        }
        let most = self.game.borrow().sharpness();
        if let Some(mut canvas) = self.canvas.find(&self.root, most) {
            canvas.tape = Some(self.tape.clone());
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
        // A view that is no longer to be turned gives the mouse back.
        if G::CANVAS && !html.contains("data-look") && document().pointer_lock_element().is_some() {
            document().exit_pointer_lock();
        }
        self.html.replace(html);
        self.mind(dialog);
        self.wake.set(playing);
        self.draw();
        if G::PICTURES {
            self.pictures();
        }
        if moving && !self.running.replace(true) {
            self.next_frame();
        }
    }

    fn pictures(self: &Rc<Self>) {
        {
            let game = self.game.borrow();
            pictures::show(&self.root, |name| game.pixels(name));
        }
        for msg in pictures::sizes(&self.root) {
            if let Some(msg) = crate::json::read(&msg) {
                let stage = self.clone();
                after(0.0, move || stage.send(msg));
            }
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
                {
                    let turned = &mut stage.hands.borrow_mut().turned;
                    (turned.x, turned.y) = (0.0, 0.0);
                }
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
        self.mind_look();
        let stage = self.clone();
        on(&window(), "resize", move |_| stage.draw());
    }

    /// Turning a view: a press of the mouse on `data-look` locks it, and a finger turns it by being drawn along.
    fn mind_look(self: &Rc<Self>) {
        let drawn = Rc::new(Cell::new(None::<(i32, f64, f64)>));
        let (stage, from) = (self.clone(), drawn.clone());
        on(&self.root, "pointerdown", move |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let Some(on) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else { return };
            if !on.has_attribute("data-look") {
                return;
            }
            if finger.pointer_type() == "mouse" {
                if document().pointer_lock_element().is_some() {
                    stage.hands.borrow_mut().turned.down |= finger.button() == 0;
                    return;
                }
                // Refused inside some frames: drawing it along still turns.
                on.request_pointer_lock();
            }
            from.set(Some((finger.pointer_id(), f64::from(finger.client_x()), f64::from(finger.client_y()))));
        });
        let (stage, from) = (self.clone(), drawn.clone());
        on(&window(), "pointermove", move |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let locked = document().pointer_lock_element().is_some();
            let (x, y) = (f64::from(finger.client_x()), f64::from(finger.client_y()));
            let way = match from.get() {
                _ if locked && finger.pointer_type() == "mouse" => {
                    (f64::from(finger.movement_x()), f64::from(finger.movement_y()))
                }
                Some((id, ..)) if id != finger.pointer_id() => return,
                Some((id, was_x, was_y)) => {
                    from.set(Some((id, x, y)));
                    (x - was_x, y - was_y)
                }
                None => return,
            };
            let turned = &mut stage.hands.borrow_mut().turned;
            (turned.x, turned.y) = (turned.x + way.0, turned.y + way.1);
            turned.finger = finger.pointer_type() != "mouse";
        });
        for kind in ["pointerup", "pointercancel"] {
            let (stage, from) = (self.clone(), drawn.clone());
            on(&window(), kind, move |event| {
                let id = event.unchecked_ref::<PointerEvent>().pointer_id();
                from.set(from.get().filter(|held| held.0 != id));
                stage.hands.borrow_mut().turned.down = false;
            });
        }
        let stage = self.clone();
        on(&document(), "pointerlockchange", move |_| {
            let turned = &mut stage.hands.borrow_mut().turned;
            *turned = Turned { locked: document().pointer_lock_element().is_some(), ..Turned::default() };
        });
    }

    /// What a window system needs: `data-drag` (see `drag`), `data-context` for the other button or a long press (the
    /// message, with `"$at"` where `[x,y]` goes), and `data-listen="enter ctrl+s"` with `data-keydown`, which hears
    /// those keys on an element, fields included (the message, with `"$key"` where the key's name goes).
    fn mind_desk(self: &Rc<Self>) {
        let stage = self.clone();
        drag::listen(&self.root, move |msg| {
            if let Some(msg) = crate::json::read(&msg) {
                stage.send(msg);
            }
        });
        if G::PICTURES {
            let stage = self.clone();
            pictures::listen(&self.root, move |msg| {
                if let Some(msg) = crate::json::read(&msg) {
                    stage.send(msg);
                }
            });
        }
        let stage = self.clone();
        on(&self.root, "contextmenu", move |event| {
            let mouse: &web_sys::MouseEvent = event.unchecked_ref();
            let Some(from) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else { return };
            let Ok(Some(element)) = from.closest("[data-context]") else { return };
            // A field keeps the browser's own menu, unless it is the one that asks.
            if typed(&from).is_some() && from != element {
                return;
            }
            let Some(template) = element.get_attribute("data-context") else { return };
            event.prevent_default();
            let at = [f64::from(mouse.client_x()), f64::from(mouse.client_y())];
            let Some(at) = crate::json::write(&at[..]) else { return };
            if let Some(msg) = crate::json::read(&template.replace("\"$at\"", &at)) {
                stage.send(msg);
            }
        });
        let stage = self.clone();
        on(&window(), "keydown", move |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            if event.default_prevented() {
                return;
            }
            let mut name = String::new();
            if key.ctrl_key() || key.meta_key() {
                name.push_str("ctrl+");
            }
            if key.alt_key() {
                name.push_str("alt+");
            }
            if key.shift_key() && key.key().len() > 1 {
                name.push_str("shift+");
            }
            match key.key().as_str() {
                " " => name.push_str("space"),
                other => name.push_str(&other.to_lowercase()),
            }
            let mut from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
            // With the keyboard on nothing, the outermost element that listens hears it.
            if from.as_ref().is_none_or(|el| el.closest("[data-listen]").ok().flatten().is_none()) {
                from = stage.root.query_selector("[data-listen]").ok().flatten();
            }
            // What is typed in a field is the field's: only it hears a plain key, though Escape goes up.
            let field = event.target().filter(|target| typed(target).is_some());
            let own = name != "escape" && !name.starts_with("ctrl+") && !name.starts_with("alt+");
            while let Some(element) = from.and_then(|el| el.closest("[data-listen]").ok()?) {
                let at: &JsValue = element.as_ref();
                if own && field.as_ref().is_some_and(|field| AsRef::<JsValue>::as_ref(field) != at) {
                    return;
                }
                let listens = element.get_attribute("data-listen").unwrap_or_default();
                // `ctrl+shift+z` where it is asked for; elsewhere it is heard as `ctrl+z`, as before.
                let shifted = (key.shift_key() && key.key().len() == 1)
                    .then(|| name.strip_prefix("ctrl+").map(|rest| ["ctrl+shift+", rest].concat()))
                    .flatten()
                    .filter(|shifted| listens.split(' ').any(|wanted| wanted == shifted));
                let heard = shifted.as_deref().unwrap_or(&name);
                if listens.split(' ').any(|wanted| wanted == heard) {
                    let Some(template) = element.get_attribute("data-keydown") else { return };
                    let Some(said) = crate::json::write(heard) else { return };
                    if let Some(msg) = crate::json::read(&template.replace("\"$key\"", &said)) {
                        event.prevent_default();
                        stage.send_at(msg, Some(event.time_stamp()));
                    }
                    return;
                }
                from = element.parent_element();
            }
        });
    }

    fn listen(self: &Rc<Self>) {
        // Before the game's own keys: what an element listens for is its own.
        self.mind_desk();
        // First, so that a message knows the press it comes from.
        if G::CANVAS {
            self.mind_hands();
        }
        let presses = [
            ("click", "data-do"),
            ("pointerdown", "data-down"),
            ("pointerover", "data-over"),
            ("pointerout", "data-out"),
            ("dblclick", "data-twice"),
        ];
        for (kind, attribute) in presses {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                if attribute == "data-do" && !stays(&event) {
                    return;
                }
                let Some(msg) = stage.message(&event, attribute, None) else { return };
                // The press that begins a hold, and not a second finger's while it lasts.
                if attribute == "data-down" && stage.waits_for_up().is_none() {
                    stage.held.set(event.dyn_ref().map(PointerEvent::pointer_id));
                }
                stage.send_at(msg, Some(event.time_stamp()));
            });
        }
        let stage = self.clone();
        on(&self.root, "pointerdown", move |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
            let held = from.and_then(|el| el.closest("[data-touch]").ok()?);
            let Some(on) = held.as_ref().and_then(|el| el.get_attribute("data-touch")) else { return };
            stage.touches.borrow_mut().push((finger.pointer_id(), on.clone()));
            if let Some(el) = held {
                let finger_at = Finger { on: on.clone(), id: finger.pointer_id(), at: from_middle(finger, &el) };
                stage.hands.borrow_mut().fingers.push(finger_at);
                stage.touched.borrow_mut().push((finger.pointer_id(), el));
            }
            let touch = Touch { on, id: finger.pointer_id(), up: false };
            let msg = stage.game.borrow().touch(&touch);
            if let Some(msg) = msg {
                event.prevent_default();
                stage.send_at(msg, Some(event.time_stamp()));
            }
        });
        let stage = self.clone();
        on(&window(), "pointermove", move |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let touched = stage.touched.borrow();
            let Some((id, el)) = touched.iter().find(|(id, _)| *id == finger.pointer_id()) else { return };
            let mut hands = stage.hands.borrow_mut();
            if let Some(held) = hands.fingers.iter_mut().find(|held| held.id == *id) {
                held.at = from_middle(finger, el);
            }
        });
        for kind in ["pointerup", "pointercancel"] {
            let stage = self.clone();
            on(&window(), kind, move |event| {
                let id = event.unchecked_ref::<PointerEvent>().pointer_id();
                stage.hands.borrow_mut().fingers.retain(|finger| finger.id != id);
                stage.touched.borrow_mut().retain(|touched| touched.0 != id);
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
        let stage = self.clone();
        on(&window(), "keyup", move |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            if event.target().is_some_and(|target| typed(&target).is_some()) {
                return;
            }
            let dialog = stage.dialog.borrow().is_some();
            let key = Key { key: key.key(), code: key.code(), repeat: false, dialog };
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
                    rewritten(&event);
                }
            });
        }
        // Enter in a field, or its form's button: the page is not sent anywhere.
        let stage = self.clone();
        on(&self.root, "submit", move |event| {
            event.prevent_default();
            if let Some(msg) = stage.message(&event, "data-submit", None) {
                stage.send(msg);
            }
        });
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
        if G::CANVAS {
            self.mind_canvas();
        }
        let stage = self.clone();
        on(&window(), "popstate", move |_| {
            let msg = stage.game.borrow().moved(&window().location().pathname().unwrap_or_default());
            if let Some(msg) = msg {
                stage.send(msg);
            }
        });
        let stage = self.clone();
        on(&window(), "resize", move |_| {
            let msg = stage.game.borrow().resized(width());
            if let Some(msg) = msg {
                stage.send(msg);
            }
        });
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

    /// What is done to the canvas, for [`Game::pointer`].
    fn mind_canvas(self: &Rc<Self>) {
        let kinds = [
            ("pointerdown", Point::Down),
            ("pointermove", Point::Move),
            ("pointerup", Point::Up),
            ("pointercancel", Point::Cancel),
            ("pointerout", Point::Leave),
            ("wheel", Point::Wheel),
        ];
        for (name, kind) in kinds {
            let stage = self.clone();
            on(&self.root, name, move |event| {
                let Some(canvas) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else { return };
                if !canvas.matches("canvas[data-canvas]").unwrap_or(false) {
                    return;
                }
                let at = canvas.get_bounding_client_rect();
                let mouse: &web_sys::MouseEvent = event.unchecked_ref();
                let mut pointer = Pointer {
                    kind,
                    x: f64::from(mouse.client_x()) - at.left(),
                    y: f64::from(mouse.client_y()) - at.top(),
                    button: mouse.button(),
                    ..Pointer::default()
                };
                if let Some(finger) = event.dyn_ref::<PointerEvent>() {
                    pointer.id = finger.pointer_id();
                    pointer.touch = finger.pointer_type() == "touch";
                    pointer.mouse = finger.pointer_type() == "mouse";
                    // What is dragged is heard of past the canvas's edge.
                    if kind == Point::Down {
                        let _ = canvas.set_pointer_capture(pointer.id);
                    }
                }
                if let Some(wheel) = event.dyn_ref::<web_sys::WheelEvent>() {
                    // Lines and pages, as pixels.
                    let unit = match wheel.delta_mode() {
                        1 => 16.0,
                        2 => at.height(),
                        _ => 1.0,
                    };
                    (pointer.dx, pointer.dy) = (wheel.delta_x() * unit, wheel.delta_y() * unit);
                }
                let msg = stage.game.borrow().pointer(&pointer);
                if let Some(msg) = msg {
                    if kind == Point::Wheel {
                        event.prevent_default();
                    }
                    stage.send(msg);
                }
            });
        }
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
        let writing = !ticks && target.as_ref().is_some_and(|el| typed(el).is_some());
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
            self.send_at(msg, Some(event.time_stamp()));
        }
    }
}

fn width() -> f64 {
    window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(0.0)
}

/// False for a press that the browser should follow by itself: a link marked `data-stay`, opened in another tab. A plain
/// press of such a link is kept on the page.
fn stays(event: &Event) -> bool {
    let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
    if target.and_then(|el| el.closest("a[data-stay]").ok().flatten()).is_none() {
        return true;
    }
    let mouse: &web_sys::MouseEvent = event.unchecked_ref();
    if mouse.meta_key() || mouse.ctrl_key() || mouse.shift_key() || mouse.alt_key() || mouse.button() != 0 {
        return false;
    }
    event.prevent_default();
    true
}

/// A field with `data-controlled` shows what the game says, also where the game did not take what was typed: the markup
/// is then the same as before, and nothing else would put it back.
fn rewritten(event: &Event) {
    let Some(field) = event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok()) else { return };
    if field.has_attribute("data-controlled")
        && let Some(value) = field.get_attribute("value")
        && field.value() != value
    {
        field.set_value(&value);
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
