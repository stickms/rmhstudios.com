//! Files, pictures and sounds between the page and the browser.

use std::cell::RefCell;
use std::collections::BTreeMap;

use kit::Live;
use kit::browser::{document, on};
use tf2_hud::project::paths::{ext, most_bytes};
use tf2_ui::page::{Say, download, picked, read_file};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Blob, CanvasRenderingContext2d, HtmlAudioElement, HtmlCanvasElement, ImageData, Url};

use crate::io::{put, take};

thread_local! {
    /// The addresses of the pictures that are shown.
    static PICTURES: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
    /// The sound that plays, and its address.
    static SOUND: RefCell<Option<(HtmlAudioElement, String)>> = const { RefCell::new(None) };
}

fn tell(say: &Say, name: &str, data: &impl serde::Serialize) {
    if let Some(data) = kit::json::write(data) {
        say(Live::Event(name.into(), data));
    }
}

fn forget(url: &str) {
    let _ = Url::revoke_object_url(url);
}

fn address(bytes: &[u8]) -> Option<String> {
    let blob = Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&js_sys::Uint8Array::from(bytes))).ok()?;
    Url::create_object_url_with_blob(&blob).ok()
}

/// Pixels become a PNG, which is told of when it is there.
fn drawn(pixels: &[u8], (wide, high): (u32, u32), then: impl FnOnce(Option<String>) + 'static) -> Option<()> {
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.unchecked_into();
    canvas.set_width(wide);
    canvas.set_height(high);
    let on: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
    let data = ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(pixels), wide, high).ok()?;
    on.put_image_data(&data, 0.0, 0.0).ok()?;
    let made = Closure::once_into_js(move |blob: Option<Blob>| {
        then(blob.and_then(|blob| Url::create_object_url_with_blob(&blob).ok()));
    });
    canvas.to_blob(made.unchecked_ref()).ok()
}

fn quiet() {
    if let Some((sound, url)) = SOUND.take() {
        let _ = sound.pause();
        forget(&url);
    }
}

fn play(path: &str, bytes: &[u8], say: &Say) -> Option<()> {
    quiet();
    let url = address(bytes)?;
    let sound = HtmlAudioElement::new_with_src(&url).ok()?;
    let ended = say.clone();
    let name = path.to_owned();
    for kind in ["ended", "error"] {
        let (ended, name) = (ended.clone(), name.clone());
        on(&sound, kind, move |_| tell(&ended, "assets:quiet", &name));
    }
    let started = sound.play().ok()?;
    SOUND.set(Some((sound, url)));
    let (say, name) = (say.clone(), path.to_owned());
    spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(started).await.is_err() {
            tell(&say, "assets:quiet", &name);
        }
    });
    Some(())
}

/// The commands that are the assets'.
pub fn command(name: &str, data: &str, say: &Say) {
    let say = say.clone();
    let text = || kit::json::read::<String>(data).unwrap_or_default();
    match name {
        // The files that were picked are read, and `<whose>:picked` has their names and sizes.
        "assets:picked" => {
            let whose = text();
            let files = picked();
            spawn_local(async move {
                let mut all = Vec::new();
                for (at, file) in files.iter().enumerate() {
                    // No kind of file may be larger than a picture.
                    if file.size() <= most_bytes("a.png") as f64
                        && let Some(bytes) = read_file(file).await
                    {
                        put(&super::picked(at), bytes);
                    }
                    all.push((file.name(), file.size()));
                }
                tell(&say, &[&whose, ":picked"].concat(), &all);
            });
        }
        "assets:give" => {
            if let Some(bytes) = take("give") {
                let file = text();
                download(
                    &file,
                    if ext(&file) == "zip" { "application/zip" } else { "application/octet-stream" },
                    &bytes,
                );
            }
        }
        "assets:picture" => {
            let Some((key, size)) = kit::json::read::<(String, Option<(u32, u32)>)>(data) else { return };
            let Some(bytes) = take(&["picture:", &key].concat()) else { return };
            let shown = {
                let key = key.clone();
                let say = say.clone();
                move |url: Option<String>| {
                    let old = PICTURES.with_borrow_mut(|all| match &url {
                        Some(url) => all.insert(key.clone(), url.clone()),
                        None => all.remove(&key),
                    });
                    old.iter().for_each(|old| forget(old));
                    tell(&say, "assets:picture", &(&key, url));
                }
            };
            match size {
                Some(size) => {
                    if drawn(&bytes, size, shown).is_none() {
                        tell(&say, "assets:picture", &(&key, None::<String>));
                    }
                }
                None => shown(address(&bytes)),
            }
        }
        "assets:play" => {
            let path = text();
            if take("play").and_then(|bytes| play(&path, &bytes, &say)).is_none() {
                tell(&say, "assets:quiet", &path);
            }
        }
        "assets:stop" => quiet(),
        // A picture of the author's own to stand behind the HUD.
        "assets:shot" => {
            let url = picked().first().and_then(|file| Url::create_object_url_with_blob(file).ok());
            if let Some(url) = url {
                tell(&say, "test:shot", &url);
            }
        }
        "assets:forget" => forget(&text()),
        _ => {}
    }
}
