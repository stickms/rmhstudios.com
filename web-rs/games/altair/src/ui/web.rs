//! What only the browser can do, and the kit has no name for: the music, a save with headers of its own, the page
//! being left, a shared picture. Outside the browser each does nothing, and what would have been sent is kept for a
//! test ([`sent`]).

/// A save of the meta progress, as it went out.
#[derive(Clone, Debug)]
pub struct SentSave {
    pub body: String,
    pub fallback_run: Option<String>,
    pub keepalive: bool,
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static SENT: std::cell::RefCell<Vec<SentSave>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The saves sent by this thread's games since it was last asked.
#[cfg(not(target_arch = "wasm32"))]
pub fn sent() -> Vec<SentSave> {
    SENT.with(std::cell::RefCell::take)
}

pub const META_PATH: &str = "/api/altair/meta";

/// `POST /api/altair/meta`, saying that this page's runs are replayed by the server (`x-altair-verified-runs`).
pub fn save_meta<M: 'static>(cx: &mut kit::Cx<M>, save: SentSave, then: impl FnOnce(bool) -> M + 'static) {
    #[cfg(target_arch = "wasm32")]
    cx.run(move |send| browser::save_meta(save, move |ok| send(then(ok))));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (cx, then);
        SENT.with(|sent| sent.borrow_mut().push(save));
    }
}

/// Whether the reader is leaving the page, and not only looking away.
pub fn leaving() -> bool {
    #[cfg(target_arch = "wasm32")]
    return browser::LEAVING.get();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// A touch screen with nothing that hovers.
pub fn coarse() -> bool {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::window()
        .match_media("(hover: none) and (pointer: coarse)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches());
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// The middle of the thumbstick in the window, and half its width.
pub fn stick_centre(right: bool, window: (f64, f64)) -> (f64, f64, f64) {
    #[cfg(target_arch = "wasm32")]
    if let Ok(Some(pad)) = kit::browser::document().query_selector("[data-stick]") {
        let at = pad.get_bounding_client_rect();
        return (at.left() + at.width() / 2.0, at.top() + at.height() / 2.0, (at.width() / 2.0).max(1.0));
    }
    let x = if right { window.0 - 96.0 } else { 96.0 };
    (x, window.1 - 96.0, 64.0)
}

/// Watches for the page being left and for the first press, after which music may play.
pub fn watch<M: 'static>(cx: &mut kit::Cx<M>) {
    #[cfg(target_arch = "wasm32")]
    cx.run(|_| browser::watch());
    #[cfg(not(target_arch = "wasm32"))]
    let _ = cx;
}

/// `altairMusic`: the four tracks in a shuffled round, from the first press on.
pub fn music_volume(volume: f64) {
    #[cfg(target_arch = "wasm32")]
    browser::music_volume(volume);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = volume;
}

/// Draws a codex entry as a card of 1200 by 630 and hands it to the share sheet, or downloads it.
pub fn share_card<M: 'static>(cx: &mut kit::Cx<M>, id: &'static str, footer: String) {
    #[cfg(target_arch = "wasm32")]
    cx.run(move |_| browser::share_card(id, &footer));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (cx, id, footer);
}

/// A time of the server's, as the reader's language writes a date and a time.
pub fn date_time(iso: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"medium".into());
        let _ = js_sys::Reflect::set(&options, &"timeStyle".into(), &"short".into());
        let date = js_sys::Date::new(&iso.into());
        String::from(date.to_locale_string(kit::words::language(), &options))
    }
    #[cfg(not(target_arch = "wasm32"))]
    iso.to_owned()
}

/// `ordinalCategory`: `one`, `two`, `few` or `other`.
pub fn ordinal(place: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"type".into(), &"ordinal".into());
        let languages = js_sys::Array::of1(&kit::words::language().into());
        String::from(js_sys::Intl::PluralRules::new(&languages, &options).select(place))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let n = place as i64;
        match (n % 10, n % 100) {
            (1, not) if not != 11 => "one",
            (2, not) if not != 12 => "two",
            (3, not) if not != 13 => "few",
            _ => "other",
        }
        .to_owned()
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::{Cell, RefCell};

    use js_sys::{Array, Function, Object, Reflect};
    use kit::browser::{document, window};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{CanvasRenderingContext2d, HtmlAudioElement, HtmlCanvasElement};

    use super::{META_PATH, SentSave};
    use crate::engine::data::CODEX;

    thread_local! {
        pub static LEAVING: Cell<bool> = const { Cell::new(false) };
        static MUSIC: RefCell<Music> = RefCell::default();
    }

    fn set(on: &JsValue, name: &str, value: &JsValue) {
        let _ = Reflect::set(on, &name.into(), value);
    }

    fn call(of: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
        let method: Function = Reflect::get(of, &name.into()).ok()?.dyn_into().ok()?;
        Reflect::apply(&method, of, &args.iter().collect::<Array>()).ok()
    }

    fn listen(on: &JsValue, kind: &str, capture: bool, heard: impl FnMut(JsValue) + 'static) {
        let heard = Closure::<dyn FnMut(JsValue)>::new(heard).into_js_value();
        let options = Object::new();
        set(&options, "capture", &capture.into());
        set(&options, "passive", &true.into());
        call(on, "addEventListener", &[kind.into(), heard, options.into()]);
    }

    pub fn save_meta(save: SentSave, then: impl FnOnce(bool) + 'static) {
        let headers = Object::new();
        set(&headers, "content-type", &"application/json".into());
        set(&headers, "x-altair-verified-runs", &"1".into());
        if let Some(run) = &save.fallback_run {
            set(&headers, "x-altair-fallback-run", &run.into());
        }
        let init = Object::new();
        set(&init, "method", &"POST".into());
        set(&init, "headers", &headers);
        set(&init, "body", &(&save.body).into());
        set(&init, "keepalive", &(save.keepalive || save.body.len() < 60_000).into());
        let Some(promise) = call(&window(), "fetch", &[META_PATH.into(), init.into()]) else {
            return then(false);
        };
        let then = std::rc::Rc::new(RefCell::new(Some(then)));
        let other = then.clone();
        let heard = Closure::once_into_js(move |answer: JsValue| {
            let ok = Reflect::get(&answer, &"ok".into()).is_ok_and(|ok| ok.is_truthy());
            if let Some(then) = then.borrow_mut().take() {
                then(ok);
            }
        });
        let failed = Closure::once_into_js(move |_: JsValue| {
            if let Some(then) = other.borrow_mut().take() {
                then(false);
            }
        });
        call(&promise, "then", &[heard, failed]);
    }

    pub fn watch() {
        listen(&window(), "pagehide", false, |_| LEAVING.set(true));
        listen(&window(), "pageshow", false, |_| LEAVING.set(false));
        for kind in ["pointerdown", "keydown", "touchstart"] {
            listen(&document(), kind, true, |_| {
                MUSIC.with_borrow_mut(|music| {
                    if !music.heard {
                        music.heard = true;
                        music.next();
                    }
                });
            });
        }
    }

    const TRACKS: usize = 4;

    #[derive(Default)]
    struct Music {
        heard: bool,
        volume: f64,
        player: Option<HtmlAudioElement>,
        queue: Vec<usize>,
        last: Option<usize>,
    }

    impl Music {
        fn next(&mut self) {
            if self.queue.is_empty() {
                self.queue = (0..TRACKS).collect();
                for i in (1..TRACKS).rev() {
                    self.queue.swap(i, (js_sys::Math::random() * (i + 1) as f64) as usize);
                }
                if self.queue.first() == self.last.as_ref() {
                    self.queue.swap(0, 1);
                }
            }
            let track = self.queue.remove(0);
            self.last = Some(track);
            let src = format!("/music/altair/{}.mp3", track + 1);
            // One element for the whole visit: what a press has started once may go on to the next track.
            let player = match &self.player {
                Some(player) => {
                    player.set_src(&src);
                    player.clone()
                }
                None => {
                    let Ok(player) = HtmlAudioElement::new_with_src(&src) else { return };
                    listen(&player, "ended", false, |_| {
                        // After this event is done with the element.
                        kit::browser::window()
                            .set_timeout_with_callback(
                                Closure::once_into_js(|| MUSIC.with_borrow_mut(Music::next)).unchecked_ref(),
                            )
                            .ok();
                    });
                    self.player = Some(player.clone());
                    player
                }
            };
            player.set_volume(self.volume.clamp(0.0, 1.0));
            if let Ok(playing) = player.play() {
                // A browser that will not play it says so here; the game goes on without music.
                call(&playing, "catch", &[Closure::once_into_js(|_: JsValue| {})]);
            }
        }
    }

    pub fn music_volume(volume: f64) {
        MUSIC.with_borrow_mut(|music| {
            music.volume = volume;
            if let Some(player) = &music.player {
                player.set_volume(volume.clamp(0.0, 1.0));
            }
        });
    }

    pub fn share_card(id: &str, footer: &str) {
        let Some(entry) = CODEX.iter().find(|entry| entry.id.0 == id) else { return };
        let Ok(element) = document().create_element("canvas") else { return };
        let canvas: HtmlCanvasElement = element.unchecked_into();
        canvas.set_width(1200);
        canvas.set_height(630);
        let Some(ctx) = canvas.get_context("2d").ok().flatten() else { return };
        let ctx: CanvasRenderingContext2d = ctx.unchecked_into();
        let fill = |color: &str| set(&ctx, "fillStyle", &color.into());
        let text = |font: &str, words: &str, y: f64| {
            set(&ctx, "font", &font.into());
            let _ = ctx.fill_text(words, 70.0, y);
        };
        fill("#17131f");
        ctx.fill_rect(0.0, 0.0, 1200.0, 630.0);
        fill(&entry.color);
        ctx.fill_rect(0.0, 0.0, 14.0, 630.0);
        fill("#e8e2d0");
        text("bold 64px Georgia, serif", &entry.name, 140.0);
        fill(&entry.color);
        text("28px Georgia, serif", if &*entry.kind == "boss" { "BOSS" } else { "CREATURE" }, 190.0);
        fill("#cfc7b0");
        set(&ctx, "font", &"italic 38px Georgia, serif".into());
        let (mut line, mut y) = (String::new(), 290.0);
        for word in entry.lore.split(' ') {
            let next = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if !line.is_empty() && ctx.measure_text(&next).is_ok_and(|width| width.width() > 1050.0) {
                let _ = ctx.fill_text(&line, 70.0, y);
                (line, y) = (word.to_owned(), y + 54.0);
            } else {
                line = next;
            }
        }
        let _ = ctx.fill_text(&line, 70.0, y);
        fill("#8a8470");
        text("26px Georgia, serif", footer, 575.0);
        hand_over(&canvas, ["altair-", id, ".png"].concat(), entry.name.to_string());
    }

    fn hand_over(canvas: &HtmlCanvasElement, file_name: String, title: String) {
        let made = Closure::once_into_js(move |blob: JsValue| {
            if blob.is_null() {
                return;
            }
            let window = window();
            let navigator: JsValue = window.navigator().into();
            let data = Object::new();
            let file = Reflect::get(&window, &"File".into()).ok().and_then(|file| {
                let kind = Object::new();
                set(&kind, "type", &"image/png".into());
                let args = Array::of3(&Array::of1(&blob), &(&file_name).into(), &kind);
                Reflect::construct(file.unchecked_ref::<Function>(), &args).ok()
            });
            if let Some(file) = file {
                set(&data, "files", &Array::of1(&file));
                if call(&navigator, "canShare", &[data.clone().into()]).is_some_and(|can| can.is_truthy()) {
                    set(&data, "title", &title.into());
                    if let Some(promise) = call(&navigator, "share", &[data.into()]) {
                        // A share the reader closes is no error.
                        call(&promise, "catch", &[Closure::once_into_js(|_: JsValue| {})]);
                    }
                    return;
                }
            }
            let Ok(urls) = Reflect::get(&window, &"URL".into()) else { return };
            let Some(url) = call(&urls, "createObjectURL", &[blob]) else { return };
            let Ok(link) = document().create_element("a") else { return };
            let _ = link.set_attribute("href", &url.as_string().unwrap_or_default());
            let _ = link.set_attribute("download", &file_name);
            call(&link, "click", &[]);
            call(&urls, "revokeObjectURL", &[url]);
        });
        call(canvas, "toBlob", &[made, "image/png".into()]);
    }
}
