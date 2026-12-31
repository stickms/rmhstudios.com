//! The browser's side: fetching, the hands of the player, and what the device is.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::{Function, Object, Reflect, Uint8Array};
use kit::browser::{document, now, window};
use source_client::audio::engine::{AudioEngine, AudioOptions, is_mobile_device};
use source_client::audio::web::{PageAudio, WebAudioBackend, attach};
use source_client::audio::{AudioBackend, Listener, Load, Voice, VolumeGroup};
use tf2_client::Game;
use tf2_client::input::{On, Pad};
use tf2_client::quality::{Device, is_mobile_agent};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, AddEventListenerOptions, AudioContext, Event, EventTarget, HtmlCanvasElement, HtmlElement,
    KeyboardEvent, MouseEvent, ReadableStreamDefaultReader, RequestInit, Response, WebGl2RenderingContext as Gl,
    WheelEvent,
};

use crate::client::ClientEvent;
use crate::files::{Fetch, Fetched, url};
use crate::runtime::Seat;
use crate::stage::{Mixer, Sound};

// ── Files ───────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Default)]
struct Inbox {
    came: Vec<(String, Fetched)>,
    on_the_way: HashMap<String, (f64, f64)>,
}

/// Fetches a game's files from the site.
pub struct Net {
    game: Game,
    inbox: Rc<RefCell<Inbox>>,
    /// Ends every fetch at once.
    end: Option<AbortController>,
}

impl Net {
    pub fn new(game: Game) -> Self {
        Self { game, inbox: Rc::default(), end: AbortController::new().ok() }
    }
}

fn field(of: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(of, &name.into()).ok()
}

/// The body with its progress. One that says it is small is not watched.
async fn read(response: Response, path: &str, inbox: &Rc<RefCell<Inbox>>) -> Result<Vec<u8>, JsValue> {
    const WATCHED: f64 = 1_000_000.0;
    let total = response.headers().get("content-length")?.and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
    let Some(body) = response.body().filter(|_| total > WATCHED) else {
        return Ok(Uint8Array::new(&JsFuture::from(response.array_buffer()?).await?).to_vec());
    };
    let reader: ReadableStreamDefaultReader = body.get_reader().unchecked_into();
    let mut out = Vec::with_capacity(total as usize);
    loop {
        let part = JsFuture::from(reader.read()).await?;
        if field(&part, "done").is_none_or(|done| done.is_truthy()) {
            return Ok(out);
        }
        if let Some(value) = field(&part, "value").and_then(|value| value.dyn_into::<Uint8Array>().ok()) {
            let had = out.len();
            out.resize(had + value.length() as usize, 0);
            value.copy_to(&mut out[had..]);
        }
        inbox.borrow_mut().on_the_way.insert(path.to_owned(), (out.len() as f64, total));
    }
}

fn why(error: &JsValue) -> String {
    let message = field(error, "message").and_then(|message| message.as_string());
    message.or_else(|| error.as_string()).unwrap_or_else(|| "no answer".into())
}

impl Fetch for Net {
    fn fetch(&mut self, path: &str) {
        let (inbox, path) = (self.inbox.clone(), path.to_owned());
        let Some(address) = url(self.game, &path) else {
            // A name that no file of ours has is a file that is not there.
            inbox.borrow_mut().came.push((path, Fetched::Status(404)));
            return;
        };
        let options = RequestInit::new();
        options.set_signal(self.end.as_ref().map(AbortController::signal).as_ref());
        let asked = window().fetch_with_str_and_init(&address, &options);
        let signal = self.end.as_ref().map(AbortController::signal);
        spawn_local(async move {
            let got = match JsFuture::from(asked).await.map(Response::from) {
                Ok(response) if response.ok() => match read(response, &path, &inbox).await {
                    Ok(bytes) => Fetched::Bytes(bytes),
                    Err(error) => Fetched::Lost(why(&error)),
                },
                Ok(response) => Fetched::Status(response.status()),
                Err(error) => Fetched::Lost(why(&error)),
            };
            if signal.is_some_and(|signal| signal.aborted()) {
                return;
            }
            let mut inbox = inbox.borrow_mut();
            inbox.on_the_way.remove(&path);
            inbox.came.push((path, got));
        });
    }
    fn arrived(&mut self) -> Vec<(String, Fetched)> {
        std::mem::take(&mut self.inbox.borrow_mut().came)
    }
    fn arriving(&self) -> Vec<(String, f64, f64)> {
        self.inbox.borrow().on_the_way.iter().map(|(path, (got, total))| (path.clone(), *got, *total)).collect()
    }
    fn cancel(&mut self) {
        if let Some(end) = std::mem::replace(&mut self.end, AbortController::new().ok()) {
            end.abort();
        }
        *self.inbox.borrow_mut() = Inbox::default();
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        if let Some(end) = &self.end {
            end.abort();
        }
    }
}

// ── The device ──────────────────────────────────────────────────────────────────────────────────────────────────────

/// What the browser says of the device (`detectDevice`). It asks a canvas of its own for the graphics card and gives
/// it back at once.
pub fn device() -> Device {
    let navigator = window().navigator();
    let number = |name: &str| field(&navigator, name).and_then(|n| n.as_f64());
    let coarse = "(hover: none) and (pointer: coarse)";
    let mut device = Device {
        memory: number("deviceMemory"),
        cores: number("hardwareConcurrency"),
        touch_first: window().match_media(coarse).ok().flatten().is_some_and(|media| media.matches()),
        mobile_agent: is_mobile_agent(&navigator.user_agent().unwrap_or_default()),
        pixel_ratio: window().device_pixel_ratio(),
        ..Device::default()
    };
    let canvas: Option<HtmlCanvasElement> = document().create_element("canvas").ok().map(JsCast::unchecked_into);
    let gl: Option<Gl> = canvas.and_then(|canvas| canvas.get_context("webgl2").ok()?).map(JsCast::unchecked_into);
    if let Some(gl) = gl {
        device.webgl2 = true;
        let of = |what: u32| gl.get_parameter(what).ok();
        device.max_texture_size = of(Gl::MAX_TEXTURE_SIZE).and_then(|n| n.as_f64()).unwrap_or(0.0);
        // UNMASKED_RENDERER_WEBGL, where a browser has it.
        let named = gl.get_extension("WEBGL_debug_renderer_info").ok().flatten().and_then(|_| of(0x9246));
        device.gpu = named.or_else(|| of(Gl::RENDERER)).and_then(|name| name.as_string()).unwrap_or_default();
        if let Ok(Some(lose)) = gl.get_extension("WEBGL_lose_context")
            && let Some(end) = field(&lose, "loseContext").and_then(|end| end.dyn_into::<Function>().ok())
        {
            let _ = end.call0(&lose);
        }
    }
    device
}

/// The controllers, by their numbers.
pub fn pads() -> Vec<Option<Pad>> {
    let Ok(all) = window().navigator().get_gamepads() else { return Vec::new() };
    all.iter()
        .map(|pad| {
            let pad: web_sys::Gamepad = pad.dyn_into().ok()?;
            let button = |button: JsValue| {
                let button: web_sys::GamepadButton = button.unchecked_into();
                (button.pressed(), button.value())
            };
            Some(Pad {
                connected: pad.connected(),
                standard: pad.mapping() == web_sys::GamepadMappingType::Standard,
                axes: pad.axes().iter().filter_map(|axis| axis.as_f64()).collect(),
                buttons: pad.buttons().iter().map(button).collect(),
            })
        })
        .collect()
}

// ── Mouse and keyboard ──────────────────────────────────────────────────────────────────────────────────────────────

type Then = Box<dyn FnMut(&mut Seat, &Event)>;

struct Heard {
    target: EventTarget,
    kind: &'static str,
    /// Before the page's own listeners.
    first: bool,
    closure: Closure<dyn FnMut(Event)>,
}

impl Drop for Heard {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback_and_bool(
            self.kind,
            self.closure.as_ref().unchecked_ref(),
            self.first,
        );
    }
}

/// The listeners on a canvas and its page (`KeyboardMouseInput`). They go when this is dropped, and the mouse is the
/// page's again.
pub struct Devices {
    canvas: HtmlCanvasElement,
    seat: Rc<RefCell<Seat>>,
    /// Whether a lock is being asked for.
    locking: Rc<Cell<bool>>,
    _heard: Vec<Heard>,
}

fn is_locked(canvas: &HtmlCanvasElement) -> bool {
    document().pointer_lock_element().is_some_and(|had| had == ***canvas)
}

/// Asks for the mouse, without the system's acceleration where it can be had and `raw` wants it.
fn lock(canvas: &HtmlCanvasElement, raw: bool, locking: &Rc<Cell<bool>>) {
    if locking.replace(true) {
        return;
    }
    let Some(ask) = field(canvas, "requestPointerLock").and_then(|ask| ask.dyn_into::<Function>().ok()) else { return };
    let options = Object::new();
    let _ = Reflect::set(&options, &"unadjustedMovement".into(), &JsValue::TRUE);
    let first = if raw { ask.call1(canvas, &options) } else { ask.call0(canvas) };
    let (canvas, locking) = (canvas.clone(), locking.clone());
    spawn_local(async move {
        let wait = |asked: Result<JsValue, JsValue>| async move {
            match asked {
                // An older browser answers with nothing, and `pointerlockchange` says how it went.
                Ok(asked) => match asked.dyn_into::<js_sys::Promise>() {
                    Ok(asked) => JsFuture::from(asked).await.is_ok(),
                    Err(_) => true,
                },
                Err(_) => false,
            }
        };
        if !wait(first).await && raw {
            // NotSupportedError: an ordinary lock instead.
            wait(ask.call0(&canvas)).await;
        }
        locking.set(false);
    });
}

fn where_on(event: &Event) -> On {
    let Some(element) = event.target().and_then(|target| target.dyn_into::<HtmlElement>().ok()) else {
        return On::Elsewhere;
    };
    if element.is_content_editable() || matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") {
        On::Field
    } else if element.tag_name() == "BODY" {
        On::Body
    } else {
        On::Game
    }
}

impl Devices {
    pub fn listen(canvas: &HtmlCanvasElement, seat: &Rc<RefCell<Seat>>) -> Self {
        let mut heard = Vec::new();
        let locking: Rc<Cell<bool>> = Rc::default();
        let mut on = |target: &EventTarget, kind: &'static str, mut then: Then| {
            let seat = seat.clone();
            let closure = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
                // The game is not at it: a listener never runs within a frame.
                if let Ok(mut seat) = seat.try_borrow_mut() {
                    then(&mut seat, &event);
                }
            });
            let options = AddEventListenerOptions::new();
            options.set_passive(false);
            let callback = closure.as_ref().unchecked_ref();
            let _ = target.add_event_listener_with_callback_and_add_event_listener_options(kind, callback, &options);
            heard.push(Heard { target: target.clone(), kind, first: false, closure });
        };
        let (page, whole) = (EventTarget::from(window()), EventTarget::from(document()));
        let here: EventTarget = canvas.clone().into();
        on(
            &page,
            "keydown",
            Box::new(|seat, event| {
                let key: &KeyboardEvent = event.unchecked_ref();
                let Seat { input, keyboard, settings, locked, .. } = &mut *seat;
                let press = (key.code(), key.repeat(), where_on(event));
                let heard = keyboard.key_down(input, &settings.keybinds, (&press.0, press.1, press.2), *locked, now());
                if heard.ours {
                    event.prevent_default();
                }
                seat.asked(heard.asked);
            }),
        );
        on(
            &page,
            "keyup",
            Box::new(|seat, event| {
                let key: &KeyboardEvent = event.unchecked_ref();
                seat.keyboard.key_up(&mut seat.input, &seat.settings.keybinds, &key.code());
            }),
        );
        on(&page, "blur", Box::new(|seat, _| seat.keyboard.blur(&mut seat.input)));
        let (place, busy) = (canvas.clone(), locking.clone());
        on(
            &here,
            "mousedown",
            Box::new(move |seat, event| {
                let mouse: &MouseEvent = event.unchecked_ref();
                let Seat { input, keyboard, settings, locked, .. } = &mut *seat;
                let heard = keyboard.mouse_down(input, &settings.keybinds, mouse.button() as u32, *locked);
                if heard.lock {
                    lock(&place, settings.raw_input, &busy);
                }
                if heard.ours {
                    event.prevent_default();
                }
                seat.asked(heard.asked);
            }),
        );
        on(
            &page,
            "mouseup",
            Box::new(|seat, event| {
                let mouse: &MouseEvent = event.unchecked_ref();
                seat.keyboard.mouse_up(&mut seat.input, &seat.settings.keybinds, mouse.button() as u32);
            }),
        );
        on(
            &page,
            "mousemove",
            Box::new(|seat, event| {
                let mouse: &MouseEvent = event.unchecked_ref();
                let (dx, dy) = (f64::from(mouse.movement_x()), f64::from(mouse.movement_y()));
                seat.keyboard.mouse_move(&mut seat.input, dx, dy, seat.locked);
            }),
        );
        on(
            &here,
            "wheel",
            Box::new(|seat, event| {
                let wheel: &WheelEvent = event.unchecked_ref();
                let heard = seat.keyboard.wheel(&mut seat.input, &seat.settings.keybinds, wheel.delta_y(), seat.locked);
                if heard.ours {
                    event.prevent_default();
                }
                seat.asked(heard.asked);
            }),
        );
        on(&here, "contextmenu", Box::new(|_, event| event.prevent_default()));
        let place = canvas.clone();
        on(
            &whole,
            "pointerlockchange",
            Box::new(move |seat, _| {
                let locked = is_locked(&place);
                if std::mem::replace(&mut seat.locked, locked) != locked {
                    seat.events.push(ClientEvent::Lock(locked));
                }
                let focus = document().has_focus().unwrap_or(false);
                let heard = seat.keyboard.lock_changed(&mut seat.input, locked, focus, now());
                seat.asked(heard.asked);
            }),
        );
        on(&whole, "visibilitychange", Box::new(|seat, _| seat.hidden = true));
        Self { canvas: canvas.clone(), seat: seat.clone(), locking, _heard: heard }
    }

    pub fn is_on(&self, canvas: &HtmlCanvasElement) -> bool {
        self.canvas == *canvas
    }

    pub fn lock(&self, wanted: bool) {
        if wanted {
            let raw = self.seat.borrow().settings.raw_input;
            lock(&self.canvas, raw, &self.locking);
        } else if is_locked(&self.canvas) {
            self.seat.borrow_mut().keyboard.releases();
            document().exit_pointer_lock();
        }
    }
}

impl Drop for Devices {
    fn drop(&mut self) {
        self.lock(false);
        if let Ok(mut seat) = self.seat.try_borrow_mut() {
            seat.input.release_all();
        }
    }
}

// ── Sound ───────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Web Audio, with the listeners that a page needs for it.
struct Speakers {
    web: WebAudioBackend,
    context: AudioContext,
    _page: Option<PageAudio>,
}

impl AudioBackend for Speakers {
    fn now(&self) -> f64 {
        self.web.now()
    }
    fn request(&mut self, file: &str) -> Load {
        self.web.request(file)
    }
    fn poll(&mut self, file: &str) -> Load {
        self.web.poll(file)
    }
    fn play(&mut self, file: &str, voice: Voice) -> Option<u32> {
        self.web.play(file, voice)
    }
    fn update(&mut self, id: u32, voice: Voice) {
        self.web.update(id, voice);
    }
    fn stop(&mut self, id: u32) {
        self.web.stop(id);
    }
    fn ended(&mut self, into: &mut Vec<u32>) {
        self.web.ended(into);
    }
    fn set_listener(&mut self, listener: Listener) {
        self.web.set_listener(listener);
    }
    fn set_volume(&mut self, group: VolumeGroup, volume: f64) {
        self.web.set_volume(group, volume);
    }
    fn duck(&mut self, gain: f64) {
        self.web.duck(gain);
    }
    fn wanted(&mut self) -> Vec<String> {
        self.web.wanted()
    }
    fn give(&mut self, path: &str, bytes: Option<&[u8]>) -> bool {
        self.web.give(path, bytes)
    }
    fn cache_use(&self) -> (usize, usize) {
        self.web.cache_use()
    }
}

impl Drop for Speakers {
    fn drop(&mut self) {
        let _ = self.context.close();
    }
}

/// The sound of a game. None where a browser has none.
pub fn sound(game: Game) -> Option<Box<dyn Sound>> {
    let context = AudioContext::new().ok()?;
    let navigator = window().navigator();
    let mobile = is_mobile_device(&navigator.user_agent().unwrap_or_default(), navigator.max_touch_points());
    let address = Box::new(move |sha: &str| {
        let file = if sha.ends_with(".mp3") { sha.to_owned() } else { [sha, ".mp3"].concat() };
        url(game, &["snd/", &file].concat()).unwrap_or_default()
    });
    let web = WebAudioBackend::new(context.clone(), mobile, address).ok()?;
    let page = attach(&context);
    let options = AudioOptions { mobile, ..AudioOptions::new(game.word(), js_sys::Math::random) };
    Some(Box::new(Mixer::new(AudioEngine::new(Speakers { web, context, _page: page }, options))))
}
