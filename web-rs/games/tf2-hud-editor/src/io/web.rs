//! The commands, done.

use std::cell::RefCell;
use std::rc::Rc;

use kit::Live;
use kit::browser::window;
use tf2_hud::project::base::{BUNDLED, LIVE};
use tf2_hud::project::{File, Index, Overlay};
use tf2_hud::zip;
use tf2_ui::page::{Say, assets, fetch, load, picked, read_file, save};
use wasm_bindgen_futures::spawn_local;

use super::{ASSETS, DRAFT, INDEX, OVERLAY, Wanted, ZIP, put};

/// Files that are fetched at once.
const LINES: usize = 6;
/// Those of the base are small, and often in the browser's own store.
const MANY: usize = 40;

thread_local! {
    /// Whether the list of files is of the game's own, or of those that ship with the site.
    static IS_LIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn tell(say: &Say, name: &str, data: &impl serde::Serialize) {
    if let Some(data) = kit::json::write(data) {
        say(Live::Event(name.into(), data));
    }
}

async fn index() -> Option<Index> {
    let read = |bytes: Vec<u8>| Index::read(&String::from_utf8(bytes).ok()?);
    if let Some(live) = fetch(&[LIVE, "/manifest.json"].concat()).await.and_then(read) {
        IS_LIVE.set(true);
        return Some(live);
    }
    fetch(&[BUNDLED, "/manifest.json"].concat()).await.and_then(read)
}

/// The files of a HUD, a few at a time.
async fn hud(wanted: Wanted, say: Say) -> Option<Overlay> {
    let total = wanted.files.len();
    let from = match &wanted.link {
        Some(link) => ["/api/tf2-hud/share/", &tf2_ui::encode(link), "/file"].concat(),
        None => ["/api/tf2-hud/huds/", &tf2_ui::encode(&wanted.id), "/file"].concat(),
    };
    let version = wanted.version.to_string();
    // In the order of the list, however they come.
    let came: Rc<RefCell<Vec<Option<Option<File>>>>> = Rc::new(RefCell::new(vec![None; total]));
    let next = Rc::new(std::cell::Cell::new(0));
    let done = Rc::new(std::cell::Cell::new(0));
    let files = Rc::new(wanted.files);
    let line = || {
        let (came, next, done, files) = (came.clone(), next.clone(), done.clone(), files.clone());
        let (say, from, version) = (say.clone(), from.clone(), version.clone());
        async move {
            while let Some(entry) = files.get(next.replace(next.get() + 1)) {
                let at = next.get() - 1;
                let file = if entry.deleted {
                    None
                } else {
                    let Some(bytes) = fetch(&tf2_ui::asking(&from, &[("path", &entry.path), ("v", &version)])).await
                    else {
                        // One that lacks is all of it: no more is asked for.
                        next.set(files.len());
                        return;
                    };
                    Some(File::read(&entry.path, &bytes))
                };
                came.borrow_mut()[at] = Some(file);
                done.set(done.get() + 1);
                tell(&say, "progress", &(done.get(), total));
            }
        }
    };
    let lines: js_sys::Array = (0..LINES.min(total))
        .map(|_| {
            wasm_bindgen_futures::future_to_promise({
                let line = line();
                async move {
                    line.await;
                    Ok(wasm_bindgen::JsValue::UNDEFINED)
                }
            })
        })
        .collect();
    wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all(&lines)).await.ok()?;
    let mut overlay = Overlay::default();
    for (entry, file) in files.iter().zip(came.take()) {
        overlay.set(&entry.path, file?);
    }
    Some(overlay)
}

/// Hundreds or thousands of files, many at a time.
async fn many(batch: u32, files: Vec<(String, String, String)>, say: Say) {
    let total = files.len();
    let files = Rc::new(files);
    let next = Rc::new(std::cell::Cell::new(0));
    let done = Rc::new(std::cell::Cell::new(0));
    let lines: js_sys::Array = (0..MANY.min(total))
        .map(|_| {
            let (files, next, done, say) = (files.clone(), next.clone(), done.clone(), say.clone());
            wasm_bindgen_futures::future_to_promise(async move {
                while let Some((path, bundled, live)) = files.get(next.replace(next.get() + 1)) {
                    if let Some(bytes) = fetch(if IS_LIVE.get() { live } else { bundled }).await {
                        put(path, bytes);
                    }
                    done.set(done.get() + 1);
                    // The page is drawn anew for each.
                    if done.get() % MANY == 0 {
                        tell(&say, "export:progress", &(done.get(), total));
                    }
                }
                Ok(wasm_bindgen::JsValue::UNDEFINED)
            })
        })
        .collect();
    let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all(&lines)).await;
    tell(&say, "many", &batch);
}

async fn zip_file() -> (String, Result<zip::Import, Option<String>>) {
    let Some(file) = picked().into_iter().next() else { return (String::new(), Err(None)) };
    let name = file.name();
    let short = if name.to_lowercase().ends_with(".zip") { &name[..name.len() - 4] } else { &name };
    let Some(bytes) = read_file(&file).await else { return (short.to_owned(), Err(None)) };
    let base = index().await;
    (short.to_owned(), zip::import(&bytes, base.as_ref(), zip::LIMITS).map_err(|no| Some(no.message)))
}

pub fn command(name: &str, data: &str, say: &Say) {
    if crate::code::web::command(name, data, say) {
        return;
    }
    if let Some(name) = name.strip_prefix("preview:") {
        return crate::preview::web::command(name, data, say);
    }
    let say = say.clone();
    match name {
        "index" => spawn_local(async move {
            let own = assets().await;
            if !own.is_empty() {
                ASSETS.set(Some(own));
                tell(&say, "assets", &());
            }
            INDEX.set(index().await);
            tell(&say, "index", &());
        }),
        "base" => {
            let Some((path, bundled, live)) = kit::json::read::<(String, String, String)>(data) else { return };
            spawn_local(async move {
                let url = if IS_LIVE.get() { live } else { bundled };
                if let Some(bytes) = fetch(&url).await {
                    put(&path, bytes);
                }
                tell(&say, "base", &path);
            });
        }
        "hud" => {
            let Some(wanted) = kit::json::read::<Wanted>(data) else { return };
            spawn_local(async move {
                let found = hud(wanted, say.clone()).await;
                let there = found.is_some();
                OVERLAY.set(found);
                tell(&say, "hud", &there);
            });
        }
        "draft" => {
            let Some(id) = kit::json::read::<String>(data) else { return };
            spawn_local(async move {
                DRAFT.set(load(&id).await);
                tell(&say, "draft", &());
            });
        }
        "keep" => {
            let Some(draft) = DRAFT.take() else { return };
            spawn_local(async move {
                if save(&draft).await {
                    announce(&draft.id);
                    tell(&say, "kept", &draft.updated_at);
                }
            });
        }
        "try" => {
            let Some(to) = kit::json::read::<String>(data) else { return };
            // Opened while the press still counts, or the browser holds the tab back.
            let tab = window().open_with_url_and_target("", "_blank").ok().flatten();
            spawn_local(async move {
                if let Some(draft) = DRAFT.take()
                    && save(&draft).await
                {
                    announce(&draft.id);
                }
                let went = tab.is_some_and(|tab| {
                    let _ = tab.set_opener(&wasm_bindgen::JsValue::NULL);
                    tab.location().set_href(&to).is_ok()
                });
                if !went {
                    let _ = window().location().assign(&to);
                }
            });
        }
        "zip" => spawn_local(async move {
            ZIP.set(Some(zip_file().await));
            tell(&say, "zip", &());
        }),
        "many" => {
            if let Some((batch, files)) = kit::json::read(data) {
                spawn_local(many(batch, files, say));
            }
        }
        _ if name.starts_with("assets:") => crate::assets::web::command(name, data, &say),
        _ if name.starts_with("picker") => crate::picker::web::command(name, data, &say),
        "upload" | "ask" | "chat-end" => crate::save::web::command(name, data, &say),
        _ => {}
    }
}

/// A tab with the game that uses this draft reads it again.
fn announce(id: &str) {
    let Ok(channel) = web_sys::BroadcastChannel::new(tf2_hud::drafts::CHANNEL) else { return };
    if let Some(text) = kit::json::write(&Saved { r#type: "draft-saved", id })
        && let Ok(message) = js_sys::JSON::parse(&text)
    {
        let _ = channel.post_message(&message);
    }
    channel.close();
}

#[derive(serde::Serialize)]
struct Saved<'a> {
    r#type: &'static str,
    id: &'a str,
}
