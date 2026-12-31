use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::{Function, Reflect};
pub use kit::browser::kept;
use kit::browser::{document, on, window};
use tf2_client::Game;
use tf2_client::input::{Pointers, mouse_code};
use tf2_hud::language::{self, Words};
use tf2_hud::project::base::{BUNDLED, Index, LIVE, Want};
use tf2_ui::page::fetch;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, KeyboardEvent, MouseEvent, WheelEvent};

use super::{Device, Send, Wait};
use crate::Msg;
use crate::files::Files;
use crate::hud::Screen;

thread_local! {
    /// Who waits for the next key, and in which row the wait began.
    static WAITS: RefCell<Option<Wait>> = const { RefCell::new(None) };
    /// The keys that the console has something for, beside its own.
    static BOUND: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// A game runs: the tab is not closed by accident.
    static GUARDED: Cell<bool> = const { Cell::new(false) };
}

fn matches(query: &str) -> bool {
    window().match_media(query).ok().flatten().is_some_and(|list| list.matches())
}

/// A property of an object, if it is there and a function.
fn method(of: &JsValue, name: &str) -> Option<Function> {
    Reflect::get(of, &name.into()).ok()?.dyn_into().ok()
}
fn keyboard() -> Option<JsValue> {
    Reflect::get(&window().navigator(), &"keyboard".into()).ok().filter(|keyboard| !keyboard.is_undefined())
}

/// What a notch takes, from the element that stands clear of it.
fn screen() -> Screen {
    let size = |side: Result<JsValue, JsValue>| side.ok().and_then(|side| side.as_f64()).unwrap_or(1.0);
    let (w, h) = (size(window().inner_width()), size(window().inner_height()));
    let mut out = Screen { w, h, top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 };
    if let Ok(Some(probe)) = document().query_selector(".tf2g-safe-probe") {
        let clear = probe.get_bounding_client_rect();
        let px = |v: f64| v.round().max(0.0);
        (out.top, out.right) = (px(clear.top()), px(w - clear.right()));
        (out.bottom, out.left) = (px(h - clear.bottom()), px(clear.left()));
    }
    out
}

pub fn device() -> Device {
    let doc = document();
    let is_full = |name: &str| Reflect::get(&doc, &name.into()).is_ok_and(|el| el.is_truthy());
    let pointers = Pointers {
        coarse: matches("(pointer: coarse)"),
        any_fine: matches("(any-pointer: fine)"),
        no_hover: matches("(hover: none)"),
        most: window().navigator().max_touch_points().max(0) as u32,
    };
    Device {
        screen: screen(),
        touch: pointers.touch_first(),
        upright: matches("(orientation: portrait) and (max-width: 600px)"),
        full: is_full("fullscreenElement") || is_full("webkitFullscreenElement"),
        can_full: is_full("fullscreenEnabled"),
        locks_keys: keyboard().is_some_and(|keyboard| method(&keyboard, "lock").is_some()),
        haptics: kept("rmh:haptics:enabled").is_none_or(|on| on == "1"),
    }
}

/// The shell hears of the window for as long as the page is there.
pub fn listen(send: Send) {
    console_keys(send.clone());
    let say = send.clone();
    on(&window(), "resize", move |_| say(Msg::Sized));
    on(&document(), "fullscreenchange", move |_| {
        lock_keys();
        send(Msg::Sized);
    });
    on(&window(), "beforeunload", |event| {
        if GUARDED.get() {
            event.prevent_default();
            if let Some(event) = event.dyn_ref::<web_sys::BeforeUnloadEvent>() {
                event.set_return_value("");
            }
        }
    });
    first("keydown", |event| {
        let key: &KeyboardEvent = event.unchecked_ref();
        let code = key.code();
        if WAITS.with_borrow(Option::is_some) {
            event.prevent_default();
            event.stop_immediate_propagation();
            came((code != "Escape").then_some(code));
            return;
        }
        // Crouching and walking on is what closes a tab.
        let closes = matches!(code.as_str(), "KeyW" | "KeyT" | "KeyN" | "KeyQ" | "KeyR");
        if GUARDED.get() && closes && (key.ctrl_key() || key.meta_key()) {
            event.prevent_default();
        }
    });
    first("mousedown", |event| {
        let Some(row) = WAITS.with_borrow(|waits| waits.as_ref().map(|(row, ..)| row.clone())) else { return };
        let mouse: &MouseEvent = event.unchecked_ref();
        // The press that began the wait is no key.
        let from = event.target().and_then(|target| target.dyn_into::<Element>().ok());
        let from = from.and_then(|el| el.closest("[data-bind-row]").ok().flatten());
        let same = from.and_then(|el| el.get_attribute("data-bind-row")).is_some_and(|had| had == row);
        if same && mouse.button() == 0 {
            return;
        }
        event.prevent_default();
        event.stop_immediate_propagation();
        came(Some(mouse_code(mouse.button().max(0) as u32)));
    });
    first("wheel", |event| {
        if WAITS.with_borrow(Option::is_some) {
            event.prevent_default();
            let up = event.unchecked_ref::<WheelEvent>().delta_y() < 0.0;
            came(Some(if up { "MWheelUp" } else { "MWheelDown" }.to_owned()));
        }
    });
}

/// The keys of the console's binds.
pub fn bound(codes: Vec<String>) {
    BOUND.set(codes);
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}
/// False when it is full or forbidden.
pub fn keep(key: &str, value: &str) -> bool {
    storage().is_some_and(|kept| kept.set_item(key, value).is_ok())
}
pub fn forget(key: &str) {
    let _ = storage().map(|kept| kept.remove_item(key));
}

/// A field that text is typed into has its keys to itself.
fn is_field(event: &Event) -> bool {
    let at = event.target().and_then(|target| target.dyn_into::<Element>().ok());
    at.is_some_and(|el| el.closest("input, textarea, select, [contenteditable]").ok().flatten().is_some())
}

/// The console's own key and those it has a bind for, down and up.
fn console_keys(send: Send) {
    let is_ours = |code: &str| code == "Backquote" || BOUND.with_borrow(|codes| codes.iter().any(|had| had == code));
    let hear = move |event: Event, code: String, down: bool, repeat: bool| {
        if GUARDED.get() && is_ours(&code) && !(down && is_field(&event)) {
            if down {
                event.prevent_default();
            }
            send(Msg::Key { code, down, repeat });
        }
    };
    let hear = Rc::new(hear);
    for (kind, down) in [("keydown", true), ("keyup", false)] {
        let hear = hear.clone();
        on(&window(), kind, move |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            if !(key.ctrl_key() || key.alt_key() || key.meta_key()) || !down {
                let (code, repeat) = (key.code(), key.repeat());
                hear(event, code, down, repeat);
            }
        });
    }
    let locked = || document().pointer_lock_element().is_some();
    for (kind, down) in [("mousedown", true), ("mouseup", false)] {
        let hear = hear.clone();
        on(&window(), kind, move |event| {
            let code = mouse_code(event.unchecked_ref::<MouseEvent>().button().max(0) as u32);
            if locked() || !down {
                hear(event, code, down, false);
            }
        });
    }
    on(&window(), "wheel", move |event| {
        let by = event.unchecked_ref::<WheelEvent>().delta_y();
        if locked() && by != 0.0 {
            let code = if by < 0.0 { "MWheelUp" } else { "MWheelDown" };
            hear(event.clone(), code.to_owned(), true, false);
            hear(event, code.to_owned(), false, false);
        }
    });
}

/// Hears an event before anybody else on the page.
fn first(kind: &str, hear: fn(&Event)) {
    let hear = Closure::<dyn FnMut(Event)>::new(move |event: Event| hear(&event)).into_js_value();
    let options = web_sys::AddEventListenerOptions::new();
    options.set_capture(true);
    options.set_passive(false);
    let _ =
        window().add_event_listener_with_callback_and_add_event_listener_options(kind, hear.unchecked_ref(), &options);
}

fn came(code: Option<String>) {
    if let Some((_, then, send)) = WAITS.take() {
        send(then(code));
    }
}

/// The next key, button or turn of the wheel goes to `then`. None waits no longer.
pub fn key(wait: Option<Wait>) {
    WAITS.set(wait);
}

/// While a game runs the browser asks before the tab is closed; on the whole screen, where it can, Ctrl+W is the game's.
pub fn guard(on: bool) {
    GUARDED.set(on);
    lock_keys();
}

fn lock_keys() {
    let Some(keyboard) = keyboard() else { return };
    let whole = document().fullscreen_element().is_some();
    let name = if GUARDED.get() && whole { "lock" } else { "unlock" };
    if let Some(call) = method(&keyboard, name)
        && let Ok(done) = call.call0(&keyboard)
    {
        settle(done);
    }
}

/// A promise nobody waits for: that it was refused is no error of the page.
fn settle(done: JsValue) {
    if let Ok(done) = done.dyn_into::<js_sys::Promise>() {
        spawn_local(async move { drop(wasm_bindgen_futures::JsFuture::from(done).await) });
    }
}

/// The game on the whole screen, or the page from the options; and back. Within a press.
pub fn full(whole_page: bool) {
    let doc = document();
    let (of, names): (JsValue, [&str; 2]) = if device().full {
        (doc.into(), ["exitFullscreen", "webkitExitFullscreen"])
    } else {
        let stage = if whole_page { None } else { doc.query_selector(".tf2g-stage").ok().flatten() };
        let Some(of) = stage.or_else(|| doc.document_element()) else { return };
        (of.into(), ["requestFullscreen", "webkitRequestFullscreen"])
    };
    if let Some(call) = names.iter().find_map(|name| method(&of, name))
        && let Ok(done) = call.call0(&of)
    {
        settle(done);
    }
}

/// Fetches the game's words, and says so when all that there are have come.
pub fn files(game: Game, send: Send) {
    spawn_local(async move {
        let mut live = true;
        let mut list = fetch(&[LIVE, "/manifest.json"].concat()).await;
        if list.is_none() {
            live = false;
            list = fetch(&[BUNDLED, "/manifest.json"].concat()).await;
        }
        let Some(index) = list.and_then(|list| Index::read(&String::from_utf8_lossy(&list))) else { return };
        let spoken = language::for_site(kit::words::language(), |path| index.has(path));
        let mut words: Vec<String> = language::game_files(language::ENGLISH).into();
        if spoken != language::ENGLISH {
            words.extend(language::game_files(spoken));
        }
        let own = Files::wanted(game).into_iter().map(str::to_owned);
        let wanted: Vec<_> = own.chain(words.iter().cloned()).filter(|path| index.has(path)).collect();
        let came: Rc<RefCell<HashMap<String, Vec<u8>>>> = Rc::default();
        let left = Rc::new(Cell::new(wanted.len()));
        for path in wanted {
            let (came, left, send, words) = (came.clone(), left.clone(), send.clone(), words.clone());
            let url = Want { path: path.clone(), sha1: index.sha1(&path), bundled: false }.url(live);
            // All at once.
            spawn_local(async move {
                if let Some(bytes) = fetch(&url).await {
                    came.borrow_mut().insert(path, bytes);
                }
                left.set(left.get() - 1);
                if left.get() == 0 {
                    send(Msg::Files(Box::new(read(came.take(), &words))));
                }
            });
        }
    });
}

fn read(mut came: HashMap<String, Vec<u8>>, words: &[String]) -> Files {
    let mut out = Files::default();
    // In their order: the page's language is over English.
    for path in words {
        if let Some(bytes) = came.remove(path) {
            out.tokens.extend(Words::read(&bytes).tokens);
        }
    }
    let text = |(path, bytes): (String, Vec<u8>)| (path, String::from_utf8_lossy(&bytes).into_owned());
    out.texts = came.into_iter().map(text).collect();
    out
}
