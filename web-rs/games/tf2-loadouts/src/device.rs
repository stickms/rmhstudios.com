//! What the builder asks of the browser besides what all TF2 pages do.

use kit::Live;
use kit::cx::Line;
use tf2_ui::page::{Say, attach};

pub fn open(say: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    attach(say, command)
}

/// What is in the browser's storage now: another tab may have written since this page began. None outside of one.
pub fn kept(_key: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::kept(_key);
    #[cfg(not(target_arch = "wasm32"))]
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn command(_name: &str, _data: &str, _say: &Say) {}

#[cfg(target_arch = "wasm32")]
fn command(name: &str, data: &str, say: &Say) {
    use kit::browser::{document, window};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    let tell = {
        let say = say.clone();
        move |name: &str, data: String| say(Live::Event(name.into(), data))
    };
    match name {
        "draws" => tell("draws", tf2_stage::supported().to_string()),
        "stages" => crate::stage::web::wake(say),
        "stage-reset" => {
            if let Some(id) = kit::json::read::<String>(data) {
                crate::stage::web::reset(&id);
            }
        }
        // The whole address of a page of the site.
        "share" => {
            let Some(path) = kit::json::read::<String>(data) else { return };
            let address = window().location().origin().unwrap_or_default() + &path;
            spawn_local(async move {
                let done = JsFuture::from(window().navigator().clipboard().write_text(&address)).await;
                tell("copied", done.is_ok().to_string());
            });
        }
        "fetch" => {
            let Some(url) = kit::json::read::<String>(data) else { return };
            spawn_local(async move {
                let came = may_fetch() && tf2_ui::page::fetch(&url).await.is_some();
                tell("fetched", kit::json::write(&(url, came)).unwrap_or_default());
            });
        }
        // The newest message of the assistant is seen, once it is on the page.
        "chat-end" => {
            let look = wasm_bindgen::prelude::Closure::once_into_js(|| {
                if let Ok(Some(end)) = document().query_selector("[data-chat-end]") {
                    end.scroll_into_view_with_bool(false);
                }
            });
            let _ = window().set_timeout_with_callback(wasm_bindgen::JsCast::unchecked_ref(&look));
        }
        _ => {}
    }
}

#[cfg(target_arch = "wasm32")]
fn may_fetch() -> bool {
    use kit::browser::{document, window};
    let of = |from: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(from, &name.into()).unwrap_or_default();
    let line = of(&window().navigator(), "connection");
    let (saves, kind) = if line.is_object() {
        (of(&line, "saveData").is_truthy(), of(&line, "effectiveType").as_string().unwrap_or_default())
    } else {
        (false, String::new())
    };
    tf2_loadout::prefetch::may_prefetch(document().hidden(), saves, &kind)
}
