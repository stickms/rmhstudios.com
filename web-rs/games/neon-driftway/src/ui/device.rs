//! What only the browser knows: the motion sensor and its permission, whether this is a headset, whether there is
//! WebGL, fullscreen and the screen's turn (`gyro.ts`, `headset.ts`, `lib/shared/platform`). Asked through script's own
//! objects. In a test there is a device with none of it, unless the test says otherwise ([`Device::default`]).

use crate::engine::look::Sample;

/// `GyroStatus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gyro {
    #[default]
    Unavailable,
    /// Supported, but the browser wants a grant first (iOS).
    NeedsPermission,
    Denied,
    /// Listening, nothing usable yet.
    Waiting,
    Active,
}

/// What the device can do, as the page starts.
#[derive(Clone, Debug)]
pub struct Device {
    pub touch: bool,
    pub webgl: bool,
    /// A motion sensor is worth offering.
    pub motion: bool,
    /// The browser has a share sheet.
    pub shares: bool,
}

/// A picture taken in photo mode.
#[derive(Clone, Debug)]
pub struct Shot {
    pub url: String,
    pub name: String,
    pub shares: bool,
}

impl Default for Device {
    fn default() -> Self {
        Self { touch: false, webgl: true, motion: false, shares: false }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod there {
    use super::*;

    pub fn probe() -> Device {
        Device::default()
    }
    pub fn gyro_start() {}
    pub fn gyro_stop() {}
    pub fn gyro_request() {}
    pub fn gyro_status() -> Gyro {
        Gyro::Unavailable
    }
    pub fn gyro_sample() -> Option<Sample> {
        None
    }
    pub fn headset_ask() {}
    pub fn headset() -> Option<bool> {
        Some(false)
    }
    pub fn viewer(_on: bool) {}
    pub fn origin() -> String {
        "https://rmhstudios.com".into()
    }
    pub fn replace_path(_path: &str) {}
    pub fn focused() -> bool {
        true
    }
    pub fn shot() -> Option<Option<Shot>> {
        None
    }
    pub fn drop_shot() {}
    pub fn share_shot(_title: &str) {}
    pub fn share_link(_title: &str, _text: &str, _url: &str) {}
}

#[cfg(target_arch = "wasm32")]
mod there {
    use std::cell::RefCell;

    use js_sys::{Array, Function, Promise, Reflect};
    use kit::browser::{now, window};
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    use super::*;

    /// Shared with the site's tilt effects: one consent for motion.
    const CONSENT: &str = "rmh-motion-ok";
    /// How long to wait for a reading before the sensor counts as absent.
    const WATCHDOG_MS: f64 = 2500.0;

    type Listener = (&'static str, Closure<dyn FnMut(JsValue)>);

    #[derive(Default)]
    struct State {
        status: Gyro,
        sample: Option<Sample>,
        /// The listeners, while they are on.
        listeners: Vec<Listener>,
        since: f64,
        /// The earth-referenced stream has spoken: the other is ignored.
        absolute: bool,
        headset: Option<bool>,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::default();
    }

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    }

    fn call(of: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
        let function: Function = get(of, name).dyn_into().ok()?;
        let all = Array::new();
        for arg in args {
            all.push(arg);
        }
        function.apply(of, &all).ok()
    }

    /// Runs `then` with what a promise comes to, or `or` when it fails.
    fn settle(promise: JsValue, then: impl FnOnce(JsValue) + 'static, or: impl FnOnce() + 'static) {
        let Ok(promise) = promise.dyn_into::<Promise>() else { return };
        let then = Closure::once(then);
        let or = Closure::once(move |_: JsValue| or());
        let _ = promise.then2(&then, &or);
        // Each is called once or never, and lives as long as the page.
        then.forget();
        or.forget();
    }

    fn all() -> JsValue {
        window().into()
    }
    fn navigator() -> JsValue {
        window().navigator().into()
    }
    fn document() -> JsValue {
        kit::browser::document().into()
    }

    fn storage(method: &str, args: &[JsValue]) -> Option<JsValue> {
        let store = get(&all(), "localStorage");
        call(&store, method, args)
    }

    fn consented() -> bool {
        storage("getItem", &[CONSENT.into()]).and_then(|v| v.as_string()).as_deref() == Some("1")
    }

    fn store_consent(granted: bool) {
        if granted {
            storage("setItem", &[CONSENT.into(), "1".into()]);
        } else {
            storage("removeItem", &[CONSENT.into()]);
        }
    }

    fn event_type() -> JsValue {
        get(&all(), "DeviceOrientationEvent")
    }

    fn gated() -> bool {
        !event_type().is_undefined() && get(&event_type(), "requestPermission").is_function()
    }

    fn matches(query: &str) -> bool {
        call(&all(), "matchMedia", &[query.into()]).is_some_and(|list| get(&list, "matches") == JsValue::TRUE)
    }

    fn webgl() -> bool {
        let Ok(canvas) = kit::browser::document().create_element("canvas") else { return false };
        let canvas: JsValue = canvas.into();
        call(&canvas, "getContext", &["webgl2".into()]).is_some_and(|context| context.is_object())
    }

    pub fn probe() -> Device {
        let fingers = get(&navigator(), "maxTouchPoints").as_f64().unwrap_or(0.0);
        let touch = Reflect::has(&all(), &"ontouchstart".into()).unwrap_or(false) || fingers > 0.0;
        let motion = gated() || matches("(pointer: coarse)") && !event_type().is_undefined();
        let shares = get(&navigator(), "share").is_function();
        Device { touch, webgl: webgl(), motion, shares }
    }

    fn screen_angle() -> f64 {
        let orientation = get(&get(&all(), "screen"), "orientation");
        get(&orientation, "angle").as_f64().or_else(|| get(&all(), "orientation").as_f64()).unwrap_or(0.0)
    }

    fn heard(event: &JsValue, absolute: bool) {
        let number = |name| get(event, name).as_f64();
        // A browser that fires with nulls has no sensor behind it.
        let (Some(alpha), Some(beta), Some(gamma)) = (number("alpha"), number("beta"), number("gamma")) else { return };
        let screen_angle = screen_angle();
        STATE.with_borrow_mut(|state| {
            if absolute {
                state.absolute = true;
            }
            state.sample = Some(Sample { alpha, beta, gamma, screen_angle });
            state.status = Gyro::Active;
        });
    }

    /// Listens. It never prompts: a gated platform without a stored grant waits for [`gyro_request`].
    pub fn gyro_start() {
        if STATE.with_borrow(|state| !state.listeners.is_empty()) {
            return;
        }
        if event_type().is_undefined() {
            STATE.with_borrow_mut(|state| state.status = Gyro::Unavailable);
            return;
        }
        if gated() && !consented() {
            STATE.with_borrow_mut(|state| {
                if state.status != Gyro::Denied {
                    state.status = Gyro::NeedsPermission;
                }
            });
            return;
        }
        let relative = Closure::<dyn FnMut(JsValue)>::new(|event: JsValue| {
            if !STATE.with_borrow(|state| state.absolute) {
                heard(&event, get(&event, "absolute") == JsValue::TRUE);
            }
        });
        let absolute = Closure::<dyn FnMut(JsValue)>::new(|event: JsValue| heard(&event, true));
        let listeners = vec![("deviceorientation", relative), ("deviceorientationabsolute", absolute)];
        for (name, listener) in &listeners {
            call(&all(), "addEventListener", &[(*name).into(), listener.as_ref().clone()]);
        }
        STATE.with_borrow_mut(|state| {
            state.listeners = listeners;
            state.status = Gyro::Waiting;
            state.since = now();
        });
    }

    pub fn gyro_stop() {
        let listeners = STATE.with_borrow_mut(|state| {
            state.sample = None;
            std::mem::take(&mut state.listeners)
        });
        if listeners.is_empty() {
            return;
        }
        for (name, listener) in &listeners {
            call(&all(), "removeEventListener", &[(*name).into(), listener.as_ref().clone()]);
        }
        let waits = gated() && !consented();
        STATE.with_borrow_mut(|state| {
            if matches!(state.status, Gyro::Active | Gyro::Waiting) {
                state.status = if waits { Gyro::NeedsPermission } else { Gyro::Unavailable };
            }
        });
    }

    /// Asks for motion access. **Only from inside a press.**
    pub fn gyro_request() {
        if !gated() {
            gyro_start();
            return;
        }
        let refused = || {
            STATE.with_borrow_mut(|state| state.status = Gyro::Denied);
        };
        let Some(asked) = call(&event_type(), "requestPermission", &[]) else { return refused() };
        settle(
            asked,
            move |result| {
                let granted = result.as_string().as_deref() == Some("granted");
                store_consent(granted);
                if granted {
                    gyro_start();
                } else {
                    refused();
                }
            },
            refused,
        );
    }

    pub fn gyro_status() -> Gyro {
        let time = now();
        STATE.with_borrow_mut(|state| {
            if state.status == Gyro::Waiting && time - state.since > WATCHDOG_MS {
                state.status = Gyro::Unavailable;
            }
            state.status
        })
    }

    pub fn gyro_sample() -> Option<Sample> {
        let angle = screen_angle();
        STATE.with_borrow_mut(|state| {
            if let Some(sample) = &mut state.sample {
                sample.screen_angle = angle;
            }
            state.sample
        })
    }

    fn known(is: bool) {
        STATE.with_borrow_mut(|state| state.headset = Some(is));
    }

    /// Browsers that only ship on a headset.
    fn headset_browser() -> bool {
        let agent = get(&navigator(), "userAgent").as_string().unwrap_or_default().to_ascii_lowercase();
        agent.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|word| {
            matches!(
                word,
                "oculusbrowser" | "quest" | "pico" | "picobrowser" | "picovr" | "vive" | "wolvic" | "magicleap"
            )
        })
    }

    pub fn headset_ask() {
        if headset_browser() {
            return known(true);
        }
        let xr = get(&navigator(), "xr");
        match call(&xr, "isSessionSupported", &["immersive-vr".into()]) {
            Some(asked) => settle(asked, |is| known(is == JsValue::TRUE), || known(false)),
            None => known(false),
        }
    }

    pub fn headset() -> Option<bool> {
        STATE.with_borrow(|state| state.headset)
    }

    /// Into the split screen it takes the whole panel, held sideways; out of it, it gives both back. Every step is best
    /// effort.
    pub fn viewer(on: bool) {
        let orientation = get(&get(&all(), "screen"), "orientation");
        let full =
            !get(&document(), "fullscreenElement").is_null() && !get(&document(), "fullscreenElement").is_undefined();
        if on {
            if !full && let Some(play) = kit::browser::document().get_element_by_id("play") {
                let play: JsValue = play.into();
                if let Some(asked) = call(&play, "requestFullscreen", &[]) {
                    settle(asked, |_| {}, || {});
                }
            }
            if let Some(asked) = call(&orientation, "lock", &["landscape".into()]) {
                settle(asked, |_| {}, || {});
            }
        } else {
            call(&orientation, "unlock", &[]);
            if full && let Some(asked) = call(&document(), "exitFullscreen", &[]) {
                settle(asked, |_| {}, || {});
            }
        }
    }

    pub fn origin() -> String {
        window().location().origin().unwrap_or_default()
    }

    /// Whether the window has the reader: a window that lost it keeps painting, so no other event tells.
    pub fn focused() -> bool {
        call(&document(), "hasFocus", &[]).is_none_or(|has| has != JsValue::FALSE)
    }

    thread_local! {
        /// The picture being written (`Some(None)`: the browser could not), and its bytes for the share sheet.
        static SHOT: RefCell<Option<Option<Shot>>> = const { RefCell::new(None) };
        static KEPT: RefCell<Option<(String, JsValue)>> = const { RefCell::new(None) };
    }

    fn made(of: &str, args: &[JsValue]) -> Option<JsValue> {
        let class: Function = get(&all(), of).dyn_into().ok()?;
        let list = Array::new();
        for arg in args {
            list.push(arg);
        }
        Reflect::construct(&class, &list).ok()
    }

    fn object(fields: &[(&str, JsValue)]) -> JsValue {
        let object: JsValue = js_sys::Object::new().into();
        for (name, value) in fields {
            let _ = Reflect::set(&object, &(*name).into(), value);
        }
        object
    }

    fn shareable(file: &JsValue) -> JsValue {
        object(&[("files", Array::of1(file).into())])
    }

    fn written(blob: JsValue) {
        let url =
            call(&get(&all(), "URL"), "createObjectURL", std::slice::from_ref(&blob)).and_then(|url| url.as_string());
        let shot = url.map(|url| {
            let kind = get(&blob, "type").as_string().unwrap_or_default();
            // A browser that cannot write WebP writes a PNG.
            let ending = if kind == "image/webp" { "webp" } else { "png" };
            let name = format!("neon-driftway-{}.{ending}", js_sys::Date::now() as u64);
            let file = made(
                "File",
                &[Array::of1(&blob).into(), name.as_str().into(), object(&[("type", kind.as_str().into())])],
            );
            let shares = file
                .as_ref()
                .is_some_and(|file| call(&navigator(), "canShare", &[shareable(file)]) == Some(JsValue::TRUE));
            KEPT.with_borrow_mut(|kept| *kept = Some((url.clone(), file.unwrap_or(JsValue::NULL))));
            Shot { url, name, shares }
        });
        SHOT.with_borrow_mut(|slot| *slot = Some(shot));
    }

    /// Copies the drawing as it is now, with `filter` baked in, and writes it as a file. Called in the task that drew
    /// it, so no `preserveDrawingBuffer` is needed. [`shot`] has it later.
    pub fn snapshot(source: &JsValue, filter: &str) {
        let copy = (|| {
            let out: JsValue = kit::browser::document().create_element("canvas").ok()?.into();
            for side in ["width", "height"] {
                Reflect::set(&out, &side.into(), &get(source, side)).ok()?;
            }
            let pen = call(&out, "getContext", &["2d".into()])?;
            Reflect::set(&pen, &"filter".into(), &filter.into()).ok()?;
            call(&pen, "drawImage", &[source.clone(), 0.into(), 0.into()])?;
            let then = Closure::once_into_js(written);
            call(&out, "toBlob", &[then, "image/webp".into(), 0.92.into()])
        })();
        if copy.is_none() {
            SHOT.with_borrow_mut(|slot| *slot = Some(None));
        }
    }

    pub fn shot() -> Option<Option<Shot>> {
        SHOT.with_borrow_mut(Option::take)
    }

    pub fn drop_shot() {
        SHOT.with_borrow_mut(|slot| *slot = None);
        if let Some((url, _)) = KEPT.with_borrow_mut(Option::take) {
            call(&get(&all(), "URL"), "revokeObjectURL", &[url.into()]);
        }
    }

    fn share(data: &JsValue) {
        if let Some(asked) = call(&navigator(), "share", std::slice::from_ref(data)) {
            // Closed without sharing: nothing to say.
            settle(asked, |_| {}, || {});
        }
    }

    pub fn share_shot(title: &str) {
        KEPT.with_borrow(|kept| {
            if let Some((_, file)) = kept {
                share(&object(&[("files", Array::of1(file).into()), ("title", title.into())]));
            }
        });
    }

    pub fn share_link(title: &str, text: &str, url: &str) {
        share(&object(&[("title", title.into()), ("text", text.into()), ("url", url.into())]));
    }

    /// The address without a new entry in the history.
    pub fn replace_path(path: &str) {
        let history = get(&all(), "history");
        call(&history, "replaceState", &[JsValue::NULL, "".into(), path.into()]);
    }
}

pub use there::*;
