//! Recorded sound: short samples, and tracks that follow one another, each through `<audio>`. A file the browser will not
//! play yet (before the reader has pressed something) is silent, and is asked again the next time.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::HtmlAudioElement;

use super::dom::{document, on};

/// Enough of one sample that a fast hand never cuts itself off.
const VOICES: usize = 5;

/// Where the files are: the CDN when the page names one (`<meta name="play-media">`), else the site's own root.
fn address(path: &str) -> String {
    let base = document().query_selector("meta[name=play-media]").ok().flatten();
    let base = base.and_then(|meta| meta.get_attribute("content")).unwrap_or_default();
    [base.as_str(), path].concat()
}

fn element(path: &str) -> Option<HtmlAudioElement> {
    let audio = HtmlAudioElement::new_with_src(&address(path)).ok()?;
    audio.set_preload("auto");
    Some(audio)
}

/// The promise of `play()` says no before a first press; nobody waits for it.
fn start(audio: &HtmlAudioElement) {
    if let Ok(promise) = audio.play() {
        let quiet = wasm_bindgen::closure::Closure::once_into_js(|_: wasm_bindgen::JsValue| {});
        let _ = js_sys::Reflect::get(&promise, &"catch".into())
            .ok()
            .and_then(|catch| catch.dyn_into::<js_sys::Function>().ok())
            .map(|catch| catch.call1(&promise, &quiet));
    }
}

#[derive(Default)]
struct Track {
    all: Vec<HtmlAudioElement>,
    now: Cell<usize>,
    /// Whether it is to play.
    on: Cell<bool>,
    volume: Cell<f64>,
}

impl Track {
    fn follow(&self) {
        let volume = self.volume.get();
        for audio in &self.all {
            audio.set_volume(volume);
        }
        let Some(audio) = self.all.get(self.now.get()) else { return };
        if !self.on.get() || volume <= 0.0 {
            let _ = audio.pause();
        } else if audio.paused() {
            start(audio);
        }
    }
}

#[derive(Default)]
pub struct Files {
    samples: RefCell<Vec<(&'static str, Vec<HtmlAudioElement>, usize)>>,
    music: RefCell<Option<Rc<Track>>>,
}

impl Files {
    pub fn sample(&self, path: &'static str, volume: f64) {
        let mut all = self.samples.borrow_mut();
        let at = all.iter().position(|(had, ..)| *had == path).unwrap_or_else(|| {
            all.push((path, Vec::new(), 0));
            all.len() - 1
        });
        let Some((_, voices, next)) = all.get_mut(at) else { return };
        if voices.len() < VOICES {
            let Some(audio) = element(path) else { return };
            voices.push(audio);
            *next = voices.len() - 1;
        }
        let Some(audio) = voices.get(*next % voices.len()) else { return };
        *next = (*next + 1) % VOICES;
        audio.set_volume(volume.clamp(0.0, 1.0));
        audio.set_current_time(0.0);
        start(audio);
    }

    /// The tracks of the first call are the page's.
    pub fn music(&self, paths: &[&'static str], volume: f64, playing: bool) {
        let track = self
            .music
            .borrow_mut()
            .get_or_insert_with(|| {
                let track =
                    Rc::new(Track { all: paths.iter().filter_map(|path| element(path)).collect(), ..Track::default() });
                for audio in &track.all {
                    // Weak: the listener must not keep its own element alive for ever.
                    let weak = Rc::downgrade(&track);
                    on(audio, "ended", move |_| {
                        let Some(track) = weak.upgrade() else { return };
                        track.now.set((track.now.get() + 1) % track.all.len().max(1));
                        if let Some(next) = track.all.get(track.now.get()) {
                            next.set_current_time(0.0);
                        }
                        track.follow();
                    });
                }
                track
            })
            .clone();
        track.volume.set(volume.clamp(0.0, 1.0));
        track.on.set(playing);
        track.follow();
    }
}
