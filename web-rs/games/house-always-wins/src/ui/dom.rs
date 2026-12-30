//! What only a browser has and the kit does not give: taps shorter than a frame, the touch pad's fingers, which button
//! of the menu is under the pointer, and the music. In a test all of it is silent, and `Msg::Tap` and `Msg::Pad` stand
//! in for the hands.

#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
mod none {
    pub fn listen() {}
    pub fn owns(_: bool, _: bool) {}
    pub fn taken() -> (Vec<String>, Vec<String>) {
        (Vec::new(), Vec::new())
    }
    pub fn forget_taps() {}
    pub fn music(_: &str) {}
    pub fn music_volume(_: f64) {}
    pub fn step_focus(_: i8) {}
    pub fn on_button() -> bool {
        false
    }
    pub fn coarse() -> bool {
        false
    }
    pub fn wide() -> bool {
        true
    }
    pub fn ago(at: f64, _now: f64) -> String {
        if at > 0.0 { "recently".to_owned() } else { "unknown".to_owned() }
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use none::*;

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;

    use kit::browser::web_sys::{Element, Event, HtmlAudioElement, HtmlElement, KeyboardEvent, PointerEvent};
    use kit::browser::{document, window};
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    /// The keys the game takes from the page (`input.ts`).
    const OWNED: [&str; 14] = [
        "Space",
        "ArrowLeft",
        "ArrowRight",
        "ArrowUp",
        "ArrowDown",
        "KeyA",
        "KeyD",
        "KeyW",
        "KeyS",
        "KeyE",
        "ShiftLeft",
        "ShiftRight",
        "KeyJ",
        "KeyK",
    ];

    #[derive(Default)]
    struct Hands {
        /// Keys that went down and fingers that touched the pad since the last frame.
        taps: Vec<String>,
        /// What the pad's fingers hold, by pointer.
        pad: Vec<(i32, String)>,
        /// The world has the keyboard; a choice of words has Enter too.
        owns: (bool, bool),
        listening: bool,
    }

    thread_local! {
        static HANDS: RefCell<Hands> = RefCell::default();
        static MUSIC: RefCell<Option<(HtmlAudioElement, String)>> = const { RefCell::new(None) };
    }

    fn on(kind: &str, then: impl FnMut(Event) + 'static) {
        let closure = Closure::<dyn FnMut(Event)>::new(then);
        let _ = window().add_event_listener_with_callback(kind, closure.as_ref().unchecked_ref());
        closure.forget();
    }

    fn element(event: &Event) -> Option<Element> {
        event.target()?.dyn_into().ok()
    }

    pub fn listen() {
        if HANDS.with_borrow_mut(|hands| std::mem::replace(&mut hands.listening, true)) {
            return;
        }
        on("keydown", |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            let typed = element(&event).is_some_and(|el| el.matches("input,select,textarea").unwrap_or(false));
            if typed || key.meta_key() || key.ctrl_key() || key.alt_key() {
                return;
            }
            let code = key.code();
            let (owns, choosing) = HANDS.with_borrow(|hands| hands.owns);
            let enter = choosing && (code == "Enter" || code == "NumpadEnter");
            if owns && OWNED.contains(&code.as_str()) || enter {
                event.prevent_default();
            }
            if !key.repeat() {
                HANDS.with_borrow_mut(|hands| hands.taps.push(code));
            }
        });
        // The pad: a finger each, so that one can run while another jumps.
        on("pointerdown", |event| {
            let finger: &PointerEvent = event.unchecked_ref();
            let pad = element(&event).and_then(|el| el.closest("[data-pad]").ok().flatten());
            let Some((button, code)) = pad.and_then(|el| el.get_attribute("data-pad").map(|c| (el, c))) else { return };
            event.prevent_default();
            let _ = button.set_pointer_capture(finger.pointer_id());
            let _ = button.set_attribute("data-held", "");
            HANDS.with_borrow_mut(|hands| {
                hands.taps.push(code.clone());
                hands.pad.push((finger.pointer_id(), code));
            });
        });
        for kind in ["pointerup", "pointercancel", "lostpointercapture"] {
            on(kind, |event| {
                let id = event.unchecked_ref::<PointerEvent>().pointer_id();
                HANDS.with_borrow_mut(|hands| hands.pad.retain(|(had, _)| *had != id));
                if let Some(button) = element(&event).and_then(|el| el.closest("[data-pad]").ok().flatten()) {
                    let _ = button.remove_attribute("data-held");
                }
            });
        }
        on("contextmenu", |event| {
            if element(&event).is_some_and(|el| el.closest("[data-pad]").ok().flatten().is_some()) {
                event.prevent_default();
            }
        });
        // The Dealer wakes for the button under the pointer or the keyboard; not for the focus a menu opens with.
        for (kind, lit) in [("pointerover", true), ("focusin", true), ("focusout", false)] {
            on(kind, move |event| {
                let Ok(Some(stage)) = document().query_selector(".haw-stage") else { return };
                let button = element(&event).and_then(|el| el.closest("[data-haw-id]").ok().flatten());
                let id = button.and_then(|el| el.get_attribute("data-haw-id"));
                let young = kit::browser::now() - stage_born(&stage) < 400.0;
                match id {
                    Some(id) if lit && !(kind == "focusin" && young) => {
                        let _ = stage.set_attribute("data-active", &id);
                    }
                    Some(_) if lit => {}
                    _ => {
                        let _ = stage.remove_attribute("data-active");
                    }
                }
            });
        }
    }

    /// When this menu was first seen.
    fn stage_born(stage: &Element) -> f64 {
        if let Some(born) = stage.get_attribute("data-born").and_then(|born| born.parse().ok()) {
            return born;
        }
        let now = kit::browser::now();
        let _ = stage.set_attribute("data-born", &kit::js::short(now));
        now
    }

    pub fn owns(world: bool, choosing: bool) {
        HANDS.with_borrow_mut(|hands| hands.owns = (world, choosing));
    }

    /// The taps since the last frame, and what the pad holds.
    pub fn taken() -> (Vec<String>, Vec<String>) {
        HANDS.with_borrow_mut(|hands| {
            (std::mem::take(&mut hands.taps), hands.pad.iter().map(|(_, code)| code.clone()).collect())
        })
    }

    pub fn forget_taps() {
        HANDS.with_borrow_mut(|hands| hands.taps.clear());
    }

    /// Where the server says a file is (the CDN's address, where the site has one).
    fn address(path: &str) -> String {
        let meta = document().query_selector(&["meta[data-path=\"", path, "\"]"].concat()).ok().flatten();
        meta.and_then(|meta| meta.get_attribute("content")).unwrap_or_else(|| path.to_owned())
    }

    /// `MusicManager.play`, by the name of a scene. The same track goes on.
    pub fn music(name: &str) {
        let file = match name {
            "intro" => "/music/HAW/loginscreen.mp3",
            "lobby" => "/music/HAW/lobby.mp3",
            "tense" | "vault" => "/music/HAW/haw_ost2.mp3",
            _ => return,
        };
        MUSIC.with_borrow_mut(|music| {
            if music.as_ref().is_some_and(|(audio, had)| had == file && !audio.paused()) {
                return;
            }
            if let Some((audio, _)) = music.take() {
                let _ = audio.pause();
                audio.set_src("");
            }
            let Ok(audio) = HtmlAudioElement::new_with_src(&address(file)) else { return };
            audio.set_loop(true);
            audio.set_volume(volume());
            // Refused until the player has pressed something: the next room asks again.
            if let Ok(playing) = audio.play() {
                let quiet = Closure::<dyn FnMut(JsValue)>::new(|_| {});
                let _ = playing.catch(&quiet);
                quiet.forget();
            }
            *music = Some((audio, file.to_owned()));
        });
    }

    thread_local! {
        static VOLUME: std::cell::Cell<f64> = const { std::cell::Cell::new(0.35) };
    }

    fn volume() -> f64 {
        VOLUME.get().clamp(0.0, 1.0)
    }

    pub fn music_volume(to: f64) {
        VOLUME.set(to);
        MUSIC.with_borrow(|music| {
            if let Some((audio, _)) = music {
                audio.set_volume(volume());
            }
        });
    }

    /// The arrows of the main menu.
    pub fn step_focus(way: i8) {
        let Ok(found) = document().query_selector_all("[data-haw-item]") else { return };
        let all: Vec<HtmlElement> = (0..found.length()).filter_map(|i| found.item(i)?.dyn_into().ok()).collect();
        let here = document().active_element();
        let at = all.iter().position(|el| here.as_ref().is_some_and(|h| h.is_same_node(Some(el))));
        let count = all.len();
        let next = match (way, at) {
            _ if count == 0 => return,
            (i8::MIN, _) => 0,
            (i8::MAX, _) => count - 1,
            (1, None) => 0,
            (_, None) => count - 1,
            (1, Some(at)) => (at + 1) % count,
            (_, Some(at)) => (at + count - 1) % count,
        };
        let _ = all[next].focus();
    }

    /// Whether a button of the menu has the keyboard.
    pub fn on_button() -> bool {
        document().active_element().is_some_and(|el| el.matches("button,a[href]").unwrap_or(false))
    }

    fn matches(query: &str) -> bool {
        window().match_media(query).ok().flatten().is_some_and(|found| found.matches())
    }

    pub fn coarse() -> bool {
        matches("(pointer: coarse)") || window().navigator().max_touch_points() > 0
    }

    /// Room for two cards side by side (`SaveConflictDialog`).
    pub fn wide() -> bool {
        matches("(min-width: 26rem) and (min-height: 30rem)")
    }

    /// "3 days ago", in the player's language.
    pub fn ago(at: f64, now: f64) -> String {
        if at <= 0.0 {
            return kit::use_t("shared").s("save-conflict-unknown", "unknown").to_owned();
        }
        let seconds = ((at - now) / 1000.0).round();
        let units =
            [("year", 31_536_000.0), ("month", 2_592_000.0), ("day", 86_400.0), ("hour", 3_600.0), ("minute", 60.0)];
        let (unit, size) = units.into_iter().find(|(_, size)| seconds.abs() >= *size).unwrap_or(("second", 1.0));
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"numeric".into(), &"auto".into());
        let languages = js_sys::Array::of1(&kit::words::language().into());
        let format = js_sys::Intl::RelativeTimeFormat::new(&languages, &options);
        format.format((seconds / size).round(), unit).into()
    }
}
