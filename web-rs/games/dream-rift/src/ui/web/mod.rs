//! What only a browser can do: the canvas, the sound, the keys and fingers that are held, the clipboard. In a test
//! it only takes note.

#[cfg(target_arch = "wasm32")]
mod art;
#[cfg(target_arch = "wasm32")]
mod audio;
#[cfg(target_arch = "wasm32")]
mod input;
#[cfg(target_arch = "wasm32")]
mod render;

use kit::cx::Hands;

use super::store::Prefs;
use crate::engine::keys::Virtual;

/// The same game, heard and drawn.
#[cfg(target_arch = "wasm32")]
pub struct Fx {
    audio: audio::Audio,
    input: input::Input,
    renderer: render::Renderer,
}

#[cfg(target_arch = "wasm32")]
impl Fx {
    pub fn new() -> Self {
        let audio = audio::Audio::new();
        let input = input::Input::new(audio.waker());
        Self { audio, input, renderer: render::Renderer::new() }
    }

    /// The pictures and tracks the manifest names (`public/dream-rift/manifest.json`).
    pub fn manifest(&mut self, text: &str) {
        let Some(manifest) = super::manifest::read(text) else { return };
        self.audio.tracks(&manifest);
        self.renderer.sheets(&manifest);
    }

    pub fn levels(&mut self, prefs: &Prefs) {
        self.audio.levels(prefs.music_on, prefs.music_vol, prefs.sfx_on, prefs.sfx_vol);
    }
    pub fn music(&mut self, track: &'static str) {
        self.audio.music(track);
    }
    pub fn stop_music(&mut self) {
        self.audio.stop_music();
    }
    pub fn sfx(&mut self, name: &'static str) {
        self.audio.sfx(name);
    }
    /// While a key is being rebound none is held.
    pub fn capture(&mut self, on: bool) {
        self.input.capture(on);
    }
    pub fn held(&self, _: &Hands) -> Vec<String> {
        self.input.held()
    }
    pub fn touch(&self) -> Virtual {
        self.input.touch()
    }
    pub fn knob(&self) -> (f64, f64) {
        self.input.knob()
    }
    pub fn pad(&mut self, held: &[String]) {
        self.input.pad(held);
    }
    pub fn pad_held(&self) -> Vec<String> {
        self.input.pad_held()
    }
    /// Puts an address of this site on the clipboard.
    pub fn copy(&mut self, path: &str) {
        let _ = kit::browser::window().navigator().clipboard().write_text(&absolute(path));
    }
    /// A new run: nothing of the last one stays on the screen.
    pub fn begin(&mut self) {
        self.renderer.begin();
        self.input.release();
    }
    pub fn comment(&mut self, text: String, color: String) {
        self.renderer.comment(text, color);
    }
    pub fn flash(&mut self, color: &'static str, amount: f64) {
        self.renderer.flash(color, amount);
    }
    pub fn stage(&mut self, index: usize, theme: usize) {
        self.renderer.stage(index, theme);
    }
    pub fn boss_sheet(&mut self, key: &'static str) {
        self.renderer.boss_sheet(key);
    }
    pub fn draw(
        &mut self,
        on: &kit::browser::Canvas,
        run: &crate::engine::director::Run,
        alpha: f64,
        ms: f64,
        hitbox: bool,
    ) {
        self.renderer.draw(on, run, alpha, ms, hitbox);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn absolute(path: &str) -> String {
    let origin = kit::browser::window().location().origin().unwrap_or_default();
    [origin.as_str(), path].concat()
}

/// A moment as the page's language writes it, with the date and the time of day.
#[cfg(target_arch = "wasm32")]
pub fn date_time(iso: &str) -> String {
    let date = js_sys::Date::new(&iso.into());
    if date.get_time().is_nan() {
        return String::new();
    }
    let options = js_sys::Object::new();
    for (name, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
    }
    let languages = js_sys::Array::of1(&kit::words::language().into());
    let format = js_sys::Intl::DateTimeFormat::new(&languages, &options).format();
    format.call1(&wasm_bindgen::JsValue::NULL, &date).ok().and_then(|s| s.as_string()).unwrap_or_default()
}

/// What a test reads: the sounds and tracks asked for, in order.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct Fx {
    pub said: Vec<&'static str>,
    pub playing: Option<&'static str>,
    pub copied: Option<String>,
    pad: Vec<String>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Fx {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn manifest(&mut self, _: &str) {}
    pub fn levels(&mut self, _: &Prefs) {}
    pub fn music(&mut self, track: &'static str) {
        self.playing = Some(track);
    }
    pub fn stop_music(&mut self) {
        self.playing = None;
    }
    pub fn sfx(&mut self, name: &'static str) {
        self.said.push(name);
    }
    pub fn capture(&mut self, _: bool) {}
    /// In a test the keys held are named as they are stored.
    pub fn held(&self, hands: &Hands) -> Vec<String> {
        hands.keys.clone()
    }
    pub fn touch(&self) -> Virtual {
        Virtual::default()
    }
    pub fn knob(&self) -> (f64, f64) {
        (0.0, 0.0)
    }
    pub fn pad(&mut self, held: &[String]) {
        self.pad = held.to_vec();
    }
    pub fn pad_held(&self) -> Vec<String> {
        self.pad.clone()
    }
    pub fn copy(&mut self, path: &str) {
        self.copied = Some(absolute(path));
    }
    pub fn begin(&mut self) {}
    pub fn comment(&mut self, _: String, _: String) {}
    pub fn flash(&mut self, _: &'static str, _: f64) {}
    pub fn stage(&mut self, _: usize, _: usize) {}
    pub fn boss_sheet(&mut self, _: &'static str) {}
}

#[cfg(not(target_arch = "wasm32"))]
pub fn absolute(path: &str) -> String {
    ["https://rmhstudios.com", path].concat()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn date_time(iso: &str) -> String {
    iso.to_owned()
}
