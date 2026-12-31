//! Recorded sound that needs no exact time, through `<audio>`: short samples, and music that goes round. A file the
//! browser will not play yet (before the reader has pressed something) is silent, and is asked again the next time. A
//! rhythm that has to be met is [`crate::tape`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{HtmlAudioElement, HtmlMediaElement};

use super::dom::on;

/// Enough of one sample that a fast hand never cuts itself off.
const VOICES: usize = 5;

struct Sample {
    url: String,
    voices: Vec<HtmlAudioElement>,
    next: usize,
}

struct Track {
    urls: Vec<String>,
    all: Vec<HtmlAudioElement>,
    now: Cell<usize>,
    volume: Cell<f64>,
}

thread_local! {
    static SAMPLES: RefCell<Vec<Sample>> = const { RefCell::new(Vec::new()) };
    static TRACK: RefCell<Option<Rc<Track>>> = const { RefCell::new(None) };
}

/// A path of `public/` is fetched from where the build has it (`asset`).
fn element(url: &str) -> Option<HtmlAudioElement> {
    let url = if url.starts_with('/') { super::asset(url) } else { url.to_owned() };
    let audio = HtmlAudioElement::new_with_src(&url).ok()?;
    audio.set_preload("auto");
    Some(audio)
}

/// The promise of `play()` says no before a first press, and would go unheard.
fn start(audio: &HtmlMediaElement) {
    if let Ok(asked) = audio.play() {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(asked).await;
        });
    }
}

/// Plays the `audio` or `video` a selector finds at a volume, or pauses it.
pub fn media(selector: &str, volume: Option<f64>) {
    let found = super::document().query_selector(selector).ok().flatten();
    let Some(media) = found.and_then(|el| el.dyn_into::<HtmlMediaElement>().ok()) else { return };
    match volume {
        Some(volume) => {
            media.set_volume(volume.clamp(0.0, 1.0));
            start(&media);
        }
        None => drop(media.pause()),
    }
}

pub fn sample(url: &str, volume: f64) {
    SAMPLES.with_borrow_mut(|all| {
        let at = all.iter().position(|had| had.url == url).unwrap_or_else(|| {
            all.push(Sample { url: url.to_owned(), voices: Vec::new(), next: 0 });
            all.len() - 1
        });
        let Some(sample) = all.get_mut(at) else { return };
        // A voice that is through is taken before another is made.
        let free = sample.voices.iter().position(|voice| voice.paused() || voice.ended());
        let voice = match free {
            Some(free) => free,
            None if sample.voices.len() < VOICES => {
                let Some(audio) = element(url) else { return };
                sample.voices.push(audio);
                sample.voices.len() - 1
            }
            None => sample.next % VOICES,
        };
        sample.next = voice + 1;
        let Some(audio) = sample.voices.get(voice) else { return };
        audio.set_volume(volume.clamp(0.0, 1.0));
        audio.set_current_time(0.0);
        start(audio);
    });
}

impl Track {
    fn follow(&self) {
        let volume = self.volume.get();
        let Some(audio) = self.all.get(self.now.get()) else { return };
        audio.set_volume(volume);
        if volume <= 0.0 {
            let _ = audio.pause();
        } else if audio.paused() {
            start(audio);
        }
    }
}

/// The music is `urls`, in turn. Others than before take its place.
pub fn play(urls: &[String], volume: f64) {
    let volume = volume.clamp(0.0, 1.0);
    let track = TRACK.with_borrow_mut(|kept| {
        if let Some(track) = kept.as_ref().filter(|track| track.urls == urls) {
            return Some(track.clone());
        }
        if let Some(old) = kept.take() {
            old.all.iter().for_each(|audio| drop(audio.pause()));
        }
        // Nothing is fetched for who wants no music.
        if volume <= 0.0 || urls.is_empty() {
            return None;
        }
        let all: Vec<_> = urls.iter().filter_map(|url| element(url)).collect();
        let track = Rc::new(Track { urls: urls.to_vec(), all, now: Cell::new(0), volume: Cell::new(0.0) });
        for audio in &track.all {
            audio.set_loop(track.all.len() == 1);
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
        *kept = Some(track.clone());
        Some(track)
    });
    if let Some(track) = track {
        track.volume.set(volume);
        track.follow();
    }
}
