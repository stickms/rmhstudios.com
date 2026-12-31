//! The browser's side: the picture, the thumbs and the mouse, the gamepad, the rumble that lasts, a photo, the
//! clipboard. It is called after every message and before every frame.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gl::{Governor, Quality, Renderer};
use js_sys::{Array, Function, Object, Reflect};
use kit::browser::{Canvas, document, now, window};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AudioContext, AudioContextState, BiquadFilterNode, BiquadFilterType, CanvasRenderingContext2d, Element, Event,
    EventTarget, GainNode, Gamepad, GamepadButton, HtmlCanvasElement, PointerEvent,
};

use super::pads::{self, Pads};
use super::photo::{LOOKS, Photo, Shot};
use super::scene::{Look, World};
use super::sfx::VOLUME;
use super::{Nightrail, Screen};
use crate::engine::game::{Mode, Phase};

/// The frames a second a picture behind a menu is drawn at.
const BACKDROP_FPS: f64 = 60.0;
/// The menu stands this long before the first picture behind it is made.
const FIRST_PICTURE_MS: f64 = 600.0;
/// The largest a captured picture may be on a side.
const PHOTO_EDGE: f64 = 4096.0;

/// What a capture left: the file and how the page names it. `None` inside: it failed.
type Taken = Rc<RefCell<Option<Option<(Shot, JsValue)>>>>;

struct Rumble {
    context: AudioContext,
    gain: GainNode,
    filter: BiquadFilterNode,
}

pub(super) struct Web {
    renderer: Option<Renderer>,
    world: Option<World>,
    governor: Option<Governor>,
    listening: bool,
    began: f64,
    last: Option<f64>,
    screen: Option<Screen>,
    rumble: Option<Rumble>,
    taken: Taken,
    file: Option<JsValue>,
    address: Option<String>,
    missing: Cell<bool>,
    /// When the page last called, whether a picture was made then, and how many calls to let by.
    called: f64,
    made: bool,
    waits: u8,
    /// A picture has been drawn: nothing drawn after that means the graphics were taken away.
    drawn: bool,
    scale: f64,
    low: bool,
}

impl Default for Web {
    fn default() -> Self {
        Self {
            renderer: None,
            world: None,
            governor: None,
            listening: false,
            began: 0.0,
            last: None,
            screen: None,
            rumble: None,
            taken: Taken::default(),
            file: None,
            address: None,
            missing: Cell::new(false),
            called: 0.0,
            made: false,
            waits: 0,
            drawn: false,
            scale: 2.0,
            low: false,
        }
    }
}

fn number(of: &JsValue, name: &str) -> Option<f64> {
    Reflect::get(of, &name.into()).ok()?.as_f64()
}

/// Calls `of.name(with)`, if the browser has it.
fn call(of: &JsValue, name: &str, with: &JsValue) -> Option<JsValue> {
    let found: Function = Reflect::get(of, &name.into()).ok()?.dyn_into().ok()?;
    found.call1(of, with).ok()
}

fn object(fields: &[(&str, JsValue)]) -> JsValue {
    let out = Object::new();
    for (name, value) in fields {
        let _ = Reflect::set(&out, &(*name).into(), value);
    }
    out.into()
}

fn listen(on: &EventTarget, kind: &str, heard: impl FnMut(Event) + 'static) {
    let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
    let _ = on.add_event_listener_with_callback(kind, heard.unchecked_ref());
}

/// The fingers: kept by pointer, so that two thumbs hold two things.
fn listen_to_hands(pads: &Rc<RefCell<Pads>>) {
    let held = pads.clone();
    listen(&window(), "pointerdown", move |event| {
        let finger: &PointerEvent = event.unchecked_ref();
        let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
        let control = target.as_ref().and_then(|el| el.closest("[data-hold]").ok().flatten());
        // A press on a button that is no control of the ride is that button's own.
        if control.is_none()
            && target.is_some_and(|el| el.closest("button,a,input,[role=dialog]").ok().flatten().is_some())
        {
            return;
        }
        let name = control.as_ref().and_then(|el| el.get_attribute("data-hold"));
        if let Some(control) = &control {
            let _ = control.set_pointer_capture(finger.pointer_id());
        }
        let mouse = finger.pointer_type() == "mouse";
        let (x, y) = (f64::from(finger.client_x()), f64::from(finger.client_y()));
        held.borrow_mut().down(finger.pointer_id(), name.as_deref(), mouse, x, y);
    });
    for kind in ["pointermove", "pointerup", "pointercancel"] {
        let held = pads.clone();
        listen(&window(), kind, move |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let (x, y) = (f64::from(finger.client_x()), f64::from(finger.client_y()));
            let mut pads = held.borrow_mut();
            match kind {
                "pointermove" => pads.moved(finger.pointer_id(), x, y),
                "pointerup" => pads.up(finger.pointer_id(), x, y),
                _ => pads.cancel(finger.pointer_id()),
            }
        });
    }
    let held = pads.clone();
    listen(&window(), "blur", move |_| {
        let mut pads = held.borrow_mut();
        pads.clear();
        pads.blurred = true;
    });
}

/// The first gamepad: the left stick and the cross for rails, the right stick for tricks. Asked once a frame.
pub(super) fn gamepad() -> pads::Gamepad {
    let found = window().navigator().get_gamepads().ok();
    let first = found.and_then(|all| all.iter().find_map(|pad| pad.dyn_into::<Gamepad>().ok()));
    let Some(pad) = first else { return pads::Gamepad::default() };
    let axis = |at: u32| pad.axes().get(at).as_f64().unwrap_or(0.0);
    let pressed = |at: u32| pad.buttons().get(at).dyn_into::<GamepadButton>().is_ok_and(|b| b.pressed());
    pads::Gamepad {
        left: axis(0) < -0.5 || pressed(14),
        right: axis(0) > 0.5 || pressed(15),
        jump: pressed(7),
        drift: pressed(6),
        boost: pressed(0),
        stick: pads::direction(axis(2), axis(3), 0.6),
    }
}

/// The rails' roar: brown noise through a low pass, always on once a run has begun.
fn roar(context: AudioContext) -> Option<Rumble> {
    let rate = context.sample_rate();
    let length = (rate * 2.0) as u32;
    let buffer = context.create_buffer(1, length, rate).ok()?;
    let mut last = 0.0_f64;
    let samples: Vec<f32> = (0..length)
        .map(|_| {
            let white = js_sys::Math::random() * 2.0 - 1.0;
            last = (last + 0.02 * white) / 1.02;
            (last * 3.5) as f32
        })
        .collect();
    buffer.copy_to_channel(&samples, 0).ok()?;
    let source = context.create_buffer_source().ok()?;
    source.set_buffer(Some(&buffer));
    source.set_loop(true);
    let filter = context.create_biquad_filter().ok()?;
    filter.set_type(BiquadFilterType::Lowpass);
    filter.frequency().set_value(240.0);
    let gain = context.create_gain().ok()?;
    gain.gain().set_value(0.0);
    source.connect_with_audio_node(&filter).ok()?;
    filter.connect_with_audio_node(&gain).ok()?;
    gain.connect_with_audio_node(&context.destination()).ok()?;
    source.start().ok()?;
    Some(Rumble { context, gain, filter })
}

/// A device with little to draw with (`isLowPowerDevice`).
fn low_power() -> bool {
    let navigator: JsValue = window().navigator().into();
    ["deviceMemory", "hardwareConcurrency"].iter().any(|name| number(&navigator, name).is_some_and(|n| n <= 2.0))
}

fn still() -> bool {
    let html = document().document_element();
    html.and_then(|html| html.get_attribute("data-jelly-motion")).as_deref() == Some("still")
}

impl Web {
    pub(super) fn sharpness(&self) -> f64 {
        self.scale
    }

    /// Before a frame: what the browser did since the last.
    pub(super) fn frame(&mut self, photo: &mut Option<Photo>, no_gl: &mut bool) {
        *no_gl |= self.missing.get();
        let taken = self.taken.borrow_mut().take();
        if let Some(taken) = taken
            && let Some(photo) = photo
        {
            photo.busy = false;
            if let Some((shot, file)) = taken {
                self.forget_shot();
                self.address = Some(shot.url.clone());
                self.file = Some(file);
                photo.shot = Some(shot);
            }
        }
        if photo.as_ref().is_none_or(|photo| photo.shot.is_none()) {
            self.forget_shot();
        }
    }

    fn forget_shot(&mut self) {
        if let Some(address) = self.address.take() {
            let _ = web_sys::Url::revoke_object_url(&address);
        }
        self.file = None;
    }

    /// Carries out what a press asked of the browser. It runs within the press, which these need.
    fn carry(&mut self, wants: super::Wants) -> (bool, bool) {
        if wants.sound {
            if self.rumble.is_none() {
                self.rumble = AudioContext::new().ok().and_then(roar);
            }
            if let Some(rumble) = &self.rumble
                && rumble.context.state() != AudioContextState::Running
            {
                let _ = rumble.context.resume();
            }
        }
        let navigator: JsValue = window().navigator().into();
        if let Some(text) = wants.copy
            && let Ok(clipboard) = Reflect::get(&navigator, &"clipboard".into())
        {
            call(&clipboard, "writeText", &text.into());
        }
        if let Some(url) = wants.share {
            call(&navigator, "share", &object(&[("title", "Nightrail".into()), ("url", url.into())]));
        }
        if wants.share_photo
            && let Some(file) = &self.file
        {
            let files = Array::of1(file);
            call(&navigator, "share", &object(&[("files", files.into()), ("title", "Nightrail".into())]));
        }
        (wants.photo, wants.sound)
    }

    fn roll(&self, speed: f64, most: f64, airborne: bool) {
        let Some(rumble) = &self.rumble else { return };
        let at = rumble.context.current_time();
        let ratio = if most > 0.0 { (speed / most).min(1.4) } else { 0.0 };
        // Off the rail there is nothing to roar against.
        let level = if airborne { 0.05 } else { 0.06 + ratio * 0.16 };
        let _ = rumble.gain.gain().set_target_at_time((level * VOLUME) as f32, at, 0.08);
        let _ = rumble.filter.frequency().set_target_at_time((180.0 + ratio * 900.0) as f32, at, 0.1);
    }

    /// One frame at up to twice the pixels, with the look baked in through a flat canvas.
    fn capture(&mut self, on: &Canvas, frame: &gl::Frame, filter: &str) -> Option<()> {
        let ratio = (on.scale * 2.0).min(PHOTO_EDGE / on.width.max(on.height).max(1.0)).max(1.0);
        let (width, height) = ((on.width * ratio).round() as u32, (on.height * ratio).round() as u32);
        on.element.set_width(width);
        on.element.set_height(height);
        let large = on.scaled(ratio);
        let (renderer, world) = (self.renderer.as_mut()?, self.world.as_mut()?);
        let drawn = renderer.draw(&large, &mut world.scene, frame);
        let out: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
        out.set_width(width);
        out.set_height(height);
        let pen: CanvasRenderingContext2d = out.get_context("2d").ok()??.dyn_into().ok()?;
        Reflect::set(&pen, &"filter".into(), &filter.into()).ok()?;
        pen.draw_image_with_html_canvas_element(&on.element, 0.0, 0.0).ok()?;
        // Back to the picture that is shown.
        on.element.set_width((on.width * on.scale).round() as u32);
        on.element.set_height((on.height * on.scale).round() as u32);
        renderer.draw(&on.scaled(on.scale), &mut world.scene, frame);
        if !drawn {
            return None;
        }
        let taken = self.taken.clone();
        let done = Closure::once_into_js(move |blob: JsValue| {
            let made = blob.dyn_into::<web_sys::Blob>().ok().and_then(|blob| {
                let name = ["nightrail-", &(js_sys::Date::now() as u64).to_string(), ".webp"].concat();
                let options = web_sys::FilePropertyBag::new();
                options.set_type("image/webp");
                let file =
                    web_sys::File::new_with_blob_sequence_and_options(&Array::of1(&blob), &name, &options).ok()?;
                let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
                let navigator: JsValue = window().navigator().into();
                let asked = object(&[("files", Array::of1(&file).into())]);
                let can_share = call(&navigator, "canShare", &asked).is_some_and(|yes| yes.is_truthy());
                Some((Shot { url, name, can_share }, JsValue::from(file)))
            });
            *taken.borrow_mut() = Some(made);
        });
        out.to_blob_with_type_and_encoder_options(done.unchecked_ref(), "image/webp", &0.92.into()).ok()
    }
}

/// Draws the run: the chase while it is ridden, a slow cruise behind the menus.
pub(super) fn draw(game: &mut Nightrail, on: &Canvas) {
    if !game.web.listening {
        game.web.listening = true;
        game.web.low = low_power();
        listen_to_hands(&game.pads);
        game.web.began = now();
    }
    // Building the shaders holds the page for seconds where there is no graphics card: the menu is shown, and answers,
    // before the first picture is made behind it.
    if game.web.renderer.is_none() && game.screen != Screen::Playing && now() - game.web.began < FIRST_PICTURE_MS {
        return;
    }
    let wants = std::mem::take(&mut game.wants);
    let (photograph, _) = game.web.carry(wants);

    let screen = game.screen;
    let playing = screen == Screen::Playing;
    if playing {
        let train = &game.run.train;
        game.web.roll(train.speed, game.run.level.max_speed, train.mode == Mode::Airborne);
    }

    let time = now();
    let low = game.web.low;
    let reduced = still();
    let riding = playing && game.run.phase != Phase::Paused;
    let changed = on.fresh || photograph || game.web.screen != Some(screen) || game.photo.is_some();
    // Under a still page the cruise stands: it is drawn only when the picture changes.
    if reduced && !playing && !changed {
        return;
    }
    // A device for which one picture of the cruise holds up the page lets frames by between two, so that the menu
    // still answers.
    let held = std::mem::take(&mut game.web.made) && time - game.web.called > 40.0;
    game.web.called = time;
    if held && !riding {
        game.web.waits = 8;
    }
    if !riding && !changed && game.web.waits > 0 {
        game.web.waits -= 1;
        return;
    }
    let since = game.web.last.map_or(0.0, |last| time - last);
    if !riding && !changed && since < 1000.0 / BACKDROP_FPS - 4.0 {
        return;
    }
    let mut dt = (since / 1000.0).clamp(0.0, 0.1);
    game.web.last = Some(time);
    game.web.screen = Some(screen);
    if !playing {
        dt = if reduced { 0.0 } else { dt * 0.35 };
    }

    let governor = game.web.governor.get_or_insert_with(Governor::for_device);
    if game.fixed {
        *governor = Governor::new(Quality::HIGH);
    } else if riding {
        governor.tick(time);
    } else {
        governor.rest();
    }
    let mut quality = governor.quality();
    quality.samples = 0;
    quality.shadows = false;
    quality.scale = quality.scale.min(if low { 1.5 } else { 2.0 });
    game.web.scale = quality.scale;
    let renderer = game.web.renderer.get_or_insert_with(|| Renderer::new(Quality::HIGH));
    renderer.quality = quality;

    let world = game.web.world.get_or_insert_with(World::new);
    let train = if riding { game.run.drawn_train(game.pending) } else { game.run.train.clone() };
    let mut frame = world.frame(&Look {
        run: &game.run,
        train,
        dt,
        aspect: on.width / on.height.max(1.0),
        reduced,
        calm: game.flags.calm,
        color_safe: game.flags.color_safe,
        photo: game.photo.as_ref().map(|photo| photo.camera),
    });
    if low || reduced {
        frame.post.bloom = None;
    }

    if photograph {
        let filter = game.photo.as_ref().and_then(|photo| LOOKS.get(photo.look)).copied().unwrap_or("none");
        if game.web.capture(on, &frame, filter).is_none() {
            *game.web.taken.borrow_mut() = Some(None);
        }
        return;
    }
    game.web.made = true;
    if renderer.draw(on, &mut world.scene, &frame) {
        game.web.drawn = true;
        game.pads.borrow_mut().lost = false;
    } else if renderer.missing() {
        game.web.missing.set(true);
    } else if game.web.drawn {
        // It was there and is gone: the run waits until it is back.
        game.pads.borrow_mut().lost = true;
    }
}
