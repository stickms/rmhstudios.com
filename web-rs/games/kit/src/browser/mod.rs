//! The page a game runs on: it starts, hears the reader and shows what the game draws.

mod audio;
mod canvas;
pub(crate) mod db;
mod dom;
mod drag;
pub(crate) mod field;
pub(crate) mod gzip;
pub(crate) mod hub;
pub(crate) mod metronome;
mod net;
pub mod page;
mod report;
mod seen;
mod site;
pub(crate) mod socket;
mod tape;
pub(crate) mod tracks;
mod wake;

pub use canvas::Canvas;
pub use dom::{after, document, kept, now, on, window};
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

use crate::cx::{Cx, Effect, Finger, Hands, Hub, Key, Line, Pointer, Pointing, Start, Touch, Turned, User, Wire};
use crate::{Game, diff, words};
use dom::Real;

/// What the server says about this page and its reader (`crates/server/src/play.rs`).
#[derive(Default, Deserialize)]
#[serde(default)]
struct Seed {
    user: Option<User>,
    /// The catalog's title this page is, for the recents.
    title: Option<site::Title>,
    hub: Option<Hub>,
    assets: Option<crate::asset::Assets>,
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
    /// The key now going round was held back from scrolling the page, and by nothing else.
    held_back: Cell<bool>,
    hub: Option<Hub>,
    line: RefCell<Option<Box<dyn Line>>>,
    device: RefCell<Option<Box<dyn Line>>>,
    metronome: RefCell<Option<Box<dyn std::any::Any>>>,
    wire: RefCell<Option<Box<dyn Wire>>>,
    field: field::Kept,
    seen: RefCell<Option<web_sys::IntersectionObserver>>,
}

fn json<T: serde::de::DeserializeOwned + Default>(id: &str) -> T {
    let text = document().get_element_by_id(id).and_then(|el| el.text_content()).unwrap_or_default();
    crate::json::read(&text).unwrap_or_default()
}

/// [`Start::asset`], for a game's own browser code, which has no `Start`.
pub fn asset(path: &str) -> String {
    json::<Seed>("play-seed").assets.unwrap_or_default().of(path)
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
    let start =
        Start { user: seed.user, path, query, hub: seed.hub, assets: seed.assets.unwrap_or_default(), width: width() };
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
        held_back: Cell::new(false),
        hub,
        line: RefCell::default(),
        device: RefCell::default(),
        metronome: RefCell::default(),
        wire: RefCell::default(),
        field: field::Kept::default(),
        seen: RefCell::default(),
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

fn cx<M: 'static>(hands: Hands) -> Cx<M> {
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
                Effect::Call(name, data) => {
                    if let Some(line) = &*self.line.borrow() {
                        line.ask(&name, &data);
                    }
                }
                Effect::Bytes { name, bytes, lossy } => {
                    if let Some(line) = &*self.line.borrow() {
                        line.emit_bytes(&name, &bytes, lossy);
                    }
                }
                Effect::Emit(name, data) => {
                    if let Some(line) = &*self.line.borrow() {
                        line.emit(&name, &data);
                    }
                }
                Effect::Leave => self.leave(),
                Effect::Db(at, query, run) => {
                    let stage = self.clone();
                    run(at, query, Box::new(move |msg| stage.send(msg)));
                }
                Effect::Attach(hear, device) => {
                    if let Some(old) = self.device.take() {
                        old.leave();
                    }
                    let stage = self.clone();
                    // What it says while it is being made or commanded waits its turn: the game is not borrowed twice.
                    let hear = Rc::new(hear);
                    let line = device(Box::new(move |what| {
                        let (stage, msg) = (stage.clone(), hear(what));
                        after(0.0, move || stage.send(msg));
                    }));
                    self.device.replace(Some(line));
                }
                Effect::Command(name, data) => {
                    if let Some(device) = &*self.device.borrow() {
                        device.emit(&name, &data);
                    }
                }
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
                Effect::Once { method, path, body, headers, then } => {
                    let stage = self.clone();
                    wasm_bindgen_futures::spawn_local(async move {
                        let answer = net::once_only(method, &path, body, &headers).await;
                        stage.send(then(answer));
                    });
                }
                Effect::Run(job) => {
                    let stage = self.clone();
                    // A message sent from inside the job waits for the one that began it.
                    job(Rc::new(move |msg| {
                        let stage = stage.clone();
                        after(0.0, move || stage.send(msg));
                    }));
                }
                Effect::Metronome(timer) => {
                    let beat = timer.map(|(ms, start)| {
                        let stage = self.clone();
                        start(ms, Box::new(move || stage.beat()))
                    });
                    self.metronome.replace(beat);
                }
                // Desktop Firefox and Safari have none, and a call would throw.
                Effect::Vibrate(ms) => {
                    let navigator = window().navigator();
                    if js_sys::Reflect::has(&navigator, &"vibrate".into()).unwrap_or(false) {
                        let _ = navigator.vibrate_with_duration(ms);
                    }
                }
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

    fn beat(self: &Rc<Self>) {
        let mut cx = self.cx();
        self.game.borrow_mut().beat(&mut cx);
        self.carry(cx);
    }

    fn leave(&self) {
        if let Some(line) = self.line.take() {
            line.leave();
        }
    }

    fn draw(self: &Rc<Self>) {
        if !G::CANVAS {
            return;
        }
        let most = self.game.borrow().sharpness();
        if let Some(mut canvas) = self.canvas.find(&self.root, most) {
            let msg = canvas.fresh.then(|| self.game.borrow().resized(canvas.width, canvas.height)).flatten();
            if let Some(msg) = msg {
                // After this drawing is done: the message draws again.
                let stage = self.clone();
                after(0.0, move || stage.send(msg));
            }
            canvas.tape = Some(self.tape.clone());
            self.game.borrow_mut().draw(&canvas);
        }
    }

    fn show(self: &Rc<Self>) {
        let (html, moving, playing) = {
            let game = self.game.borrow();
            (game.view().into_string(), game.moving(), game.playing())
        };
        let stuck = field::stuck(&self.root);
        diff::update(&Real, &self.root, &self.html.borrow(), &html);
        field::stick(&stuck);
        field::measure(self);
        if html.contains("data-seen=") {
            let stage = self.clone();
            seen::watch(&self.root, &self.seen, move |msg| {
                if let Some(msg) = crate::json::read(&msg) {
                    stage.send(msg);
                }
            });
        }
        let dialog = html.contains("aria-modal=\"true\"");
        // A view that is no longer to be turned gives the mouse back.
        if G::CANVAS && !html.contains("data-look") && document().pointer_lock_element().is_some() {
            document().exit_pointer_lock();
        }
        self.html.replace(html);
        self.mind(dialog);
        self.wake.set(playing);
        self.game.borrow_mut().shown(&self.root);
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
            let field = event.target().is_some_and(|target| is_field(&target));
            if field || key.meta_key() || key.ctrl_key() || key.alt_key() || stage.dialog.borrow().is_some() {
                return;
            }
            let code = key.code();
            // The page would scroll.
            if stage.game.borrow().playing() && (code.starts_with("Arrow") || code == "Space" && !on_control(&event)) {
                stage.held_back.set(!event.default_prevented());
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

    fn listen(self: &Rc<Self>) {
        // First, so that a message knows the press it comes from.
        if G::CANVAS {
            self.mind_hands();
        }
        for kind in ["touchend", "click", "keydown"] {
            let stage = self.clone();
            on(&window(), kind, move |_| stage.audio.wake());
        }
        field::listen(self);
        self.follow_pointers();
        let stage = self.clone();
        drag::listen(&self.root, move |msg| {
            if let Some(msg) = crate::json::read(&msg) {
                stage.send(msg);
            }
        });
        // The browser asks before it leaves work that is not saved.
        let stage = self.clone();
        on(&window(), "beforeunload", move |event| {
            if stage.game.borrow().unsaved() {
                event.prevent_default();
            }
        });
        let stage = self.clone();
        on(&window(), "resize", move |_| {
            let msg = stage.game.borrow().window(width());
            if let Some(msg) = msg {
                stage.send(msg);
            }
        });
        for (kind, attribute) in [("click", "data-do"), ("pointerdown", "data-down"), ("pointerover", "data-over")] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                // A link that the game follows itself; with a modifier the browser opens it as it does any other.
                let link = attribute == "data-do" && on_link(&event);
                if link && event.dyn_ref::<MouseEvent>().is_some_and(elsewhere) {
                    return;
                }
                // A form's default button, which Enter in its field presses, sends the message and not the form.
                let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                if kind == "click"
                    && from.is_some_and(|el| el.closest("button[type=submit][data-do]").ok().flatten().is_some())
                {
                    event.prevent_default();
                }
                let Some(msg) = stage.message(&event, attribute, None) else { return };
                if link {
                    event.prevent_default();
                }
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
            if event.target().is_some_and(|target| is_field(&target)) {
                return;
            }
            let dialog = stage.dialog.borrow().is_some();
            let key = Key { key: key.key(), code: key.code(), dialog, at: at(&event), ..Key::default() };
            let msg = stage.game.borrow().key_up(&key);
            if let Some(msg) = msg {
                stage.send_at(msg, Some(event.time_stamp()));
            }
        });
        for kind in ["input", "change"] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                let attribute = ["data-", kind].concat();
                // A field that the game's own device reads may hold a whole file.
                let from = event.target().filter(|target| {
                    let from = target.dyn_ref::<Element>();
                    from.is_some_and(|el| el.closest(&["[", &attribute, "]"].concat()).is_ok_and(|on| on.is_some()))
                });
                let Some(value) = from.and_then(|target| typed(&target)) else { return };
                if let Some(msg) = stage.message(&event, &attribute, Some(&value)) {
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
        on(&window(), "popstate", move |_| {
            let location = window().location();
            let path = location.pathname().unwrap_or_default();
            let query = location.search().unwrap_or_default();
            let msg = stage.game.borrow().address(&path, query.trim_start_matches('?'));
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

    /// `data-pointer`: what is dragged on, and what the wheel turns over.
    fn follow_pointers(self: &Rc<Self>) {
        for (kind, what) in [
            ("pointerdown", Pointing::Down),
            ("pointermove", Pointing::Move),
            ("pointerup", Pointing::Up),
            ("pointercancel", Pointing::Cancel),
            ("pointerout", Pointing::Leave),
            ("wheel", Pointing::Wheel),
        ] {
            let stage = self.clone();
            on(&self.root, kind, move |event| {
                let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                let Some(on) = from.and_then(|el| el.closest("[data-pointer]").ok().flatten()) else { return };
                let mouse: &MouseEvent = event.unchecked_ref();
                // Into an element of its own is no leaving.
                if what == Pointing::Leave && mouse.related_target().is_some_and(|to| on.contains(to.dyn_ref())) {
                    return;
                }
                let at = on.get_bounding_client_rect();
                let mut pointer = Pointer {
                    on: on.get_attribute("data-pointer").unwrap_or_default(),
                    what,
                    primary: true,
                    x: f64::from(mouse.client_x()) - at.left(),
                    y: f64::from(mouse.client_y()) - at.top(),
                    width: at.width(),
                    height: at.height(),
                    button: mouse.button(),
                    shift: mouse.shift_key(),
                    ctrl: mouse.ctrl_key() || mouse.meta_key(),
                    ..Pointer::default()
                };
                if let Some(finger) = event.dyn_ref::<PointerEvent>() {
                    (pointer.id, pointer.primary) = (finger.pointer_id(), finger.is_primary());
                    pointer.touch = finger.pointer_type() == "touch";
                    pointer.mouse = finger.pointer_type() == "mouse";
                    // The rest of the gesture is heard here, wherever the pointer goes.
                    if what == Pointing::Down {
                        let _ = on.set_pointer_capture(finger.pointer_id());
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

    /// A key that `data-keys` around the pressed place names (`Enter Alt+ArrowUp`, or `*` for any that types): `data-onkey`
    /// is sent, with the key's name for `"$value"`. Says whether it was one.
    fn asked_for(self: &Rc<Self>, event: &KeyboardEvent) -> bool {
        if event.default_prevented() || event.meta_key() || event.is_composing() {
            return false;
        }
        let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
        let Some(el) = target.and_then(|el| el.closest("[data-keys]").ok()?) else { return false };
        let mut key = event.key();
        // It begins a new line.
        if key == "Enter" && event.shift_key() {
            return false;
        }
        let types = key.chars().count() == 1 && key != " ";
        for (held, name) in [(event.ctrl_key(), "Ctrl+"), (event.alt_key(), "Alt+")] {
            if held {
                key.insert_str(0, name);
            }
        }
        let asked = el.get_attribute("data-keys").unwrap_or_default();
        if !asked.split(' ').any(|one| one == key || one == "*" && types) {
            return false;
        }
        let Some(msg) = self.message(event, "data-onkey", Some(&key)) else { return false };
        event.prevent_default();
        self.send(msg);
        true
    }

    fn pressed(self: &Rc<Self>, event: &KeyboardEvent) {
        if self.asked_for(event) {
            return;
        }
        // Held back above only so as not to scroll, it is still the game's to hear.
        let handled = event.default_prevented() && !self.held_back.replace(false);
        // With one held, a key is the browser's. One of them by itself is a key like any other: a game may bind it.
        let held = !G::KEYBOARD && (event.meta_key() || event.ctrl_key() || event.alt_key());
        if handled || held && !matches!(event.key().as_str(), "Control" | "Alt" | "Meta") {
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
        // A field that only listens for keys (`data-typing`) hands every one to the game.
        let listens = target.as_ref().is_some_and(|el| el.has_attribute("data-typing"));
        let writing = (!ticks || G::KEYBOARD) && !listens && target.as_ref().is_some_and(|el| is_field(el));
        if writing && key != "Escape" {
            return;
        }
        // Enter and Space press what has the keyboard, as they do everywhere.
        let on_control = ticks || target.and_then(|el| el.closest("button,a[href]").ok().flatten()).is_some();
        if on_control && (key == "Enter" || key == " " && (!G::KEYBOARD || dialog)) {
            return;
        }
        let key = Key {
            key,
            code: event.code(),
            repeat: event.repeat(),
            dialog,
            shift: event.shift_key(),
            ctrl: event.ctrl_key() || event.meta_key(),
            alt: event.alt_key(),
            at: at(event),
        };
        let msg = self.game.borrow().key(&key);
        if let Some(msg) = msg {
            event.prevent_default();
            self.send_at(msg, Some(event.time_stamp()));
        }
    }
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

fn width() -> f64 {
    window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(0.0)
}

/// The `data-at` of what an event is for, or of what it stands in.
fn at(event: &Event) -> String {
    let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
    let at = target.and_then(|el| el.closest("[data-at]").ok().flatten());
    at.and_then(|el| el.get_attribute("data-at")).unwrap_or_default()
}

/// Whether what carries the message is a link.
fn on_link(event: &Event) -> bool {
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

fn is_field(target: &JsValue) -> bool {
    target.has_type::<HtmlInputElement>()
        || target.has_type::<HtmlTextAreaElement>()
        || target.has_type::<HtmlSelectElement>()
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
