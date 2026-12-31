//! What only a browser has: the address, files, the clipboard, printing, and the listeners the kit has no name for.

use kit::browser::wasm_bindgen::prelude::Closure;
use kit::browser::wasm_bindgen::{JsCast, JsValue};
use kit::browser::web_sys::{self, Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent};
use kit::browser::{document, window};
use kit::cx::Send;

use super::{ImportMsg, Msg, Route, Tab, editor};

/// As large as an import may be.
const MAX_BYTES: f64 = 8.0 * 1024.0 * 1024.0;

fn listen(target: &web_sys::EventTarget, kind: &str, heard: impl FnMut(Event) + 'static) {
    let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
    let _ = target.add_event_listener_with_callback(kind, heard.unchecked_ref());
}

fn after(ms: i32, then: impl FnOnce() + 'static) {
    let then = Closure::once_into_js(then);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(then.unchecked_ref(), ms);
}

pub fn kept(key: &str) -> Option<String> {
    kit::browser::kept(key)
}

fn route() -> Route {
    let location = window().location();
    Route::read(&location.search().unwrap_or_default(), &location.hash().unwrap_or_default())
}

pub fn push(url: &str) {
    let path = window().location().pathname().unwrap_or_default();
    if let Ok(history) = window().history() {
        let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&[&path, url].concat()));
    }
}

pub fn top() {
    window().scroll_to_with_x_and_y(0.0, 0.0);
}

pub fn print() {
    // Once the sheet is on the page.
    after(50, || {
        let _ = window().print();
    });
}

pub fn click(selector: &'static str) {
    if let Ok(Some(found)) = document().query_selector(selector) {
        found.unchecked_into::<HtmlElement>().click();
    }
}

/// Saves a text file through a temporary object URL.
pub fn download(filename: &str, mime: &str, body: &str) {
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(&format!("{mime};charset=utf-8"));
    let parts = js_sys::Array::of1(&body.into());
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag) else { return };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
    let Ok(link) = document().create_element("a") else { return };
    let link: web_sys::HtmlAnchorElement = link.unchecked_into();
    link.set_href(&url);
    link.set_download(filename);
    let Some(body) = document().body() else { return };
    let _ = body.append_child(&link);
    link.click();
    link.remove();
    after(1000, move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
}

pub fn copy(text: &str, key: String, send: Send<Msg>) {
    let promise = window().navigator().clipboard().write_text(text);
    wasm_bindgen_futures::spawn_local(async move {
        let ok = wasm_bindgen_futures::JsFuture::from(promise).await.is_ok();
        send(Msg::Copied(key, ok));
    });
}

fn read_file(file: web_sys::File, send: Send<Msg>) {
    if file.size() > MAX_BYTES {
        return send(Msg::Import(ImportMsg::TooBig));
    }
    let text = file.text();
    wasm_bindgen_futures::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(text).await.ok().and_then(|t| t.as_string()) {
            Some(text) => send(Msg::Import(ImportMsg::File(text))),
            None => send(Msg::Import(ImportMsg::Unread)),
        }
    });
}

/// Shrinks an image to fit 384px, as WebP, or JPEG where a canvas cannot write WebP.
async fn portrait(file: web_sys::File) -> Result<String, JsValue> {
    let bitmap: web_sys::ImageBitmap =
        wasm_bindgen_futures::JsFuture::from(window().create_image_bitmap_with_blob(&file)?).await?.unchecked_into();
    let (w, h) = (f64::from(bitmap.width()), f64::from(bitmap.height()));
    let scale = (384.0 / w.max(h)).min(1.0);
    let canvas: web_sys::HtmlCanvasElement = document().create_element("canvas")?.unchecked_into();
    let (width, height) = ((w * scale).round(), (h * scale).round());
    canvas.set_width(width as u32);
    canvas.set_height(height as u32);
    if let Some(context) = canvas.get_context("2d")? {
        context
            .unchecked_into::<web_sys::CanvasRenderingContext2d>()
            .draw_image_with_image_bitmap_and_dw_and_dh(&bitmap, 0.0, 0.0, width, height)?;
    }
    bitmap.close();
    let webp = canvas.to_data_url_with_type_and_encoder_options("image/webp", &0.8.into())?;
    if webp.starts_with("data:image/webp") {
        Ok(webp)
    } else {
        canvas.to_data_url_with_type_and_encoder_options("image/jpeg", &0.82.into())
    }
}

/// Puts the fields the diff cannot move (a choice, a longer text) where the markup says they are.
fn sync_fields() {
    let Ok(fields) = document().query_selector_all("#play select[data-value], #play textarea[data-value]") else {
        return;
    };
    for i in 0..fields.length() {
        let Some(node) = fields.item(i) else { continue };
        let el: &Element = node.unchecked_ref();
        let value = el.get_attribute("data-value").unwrap_or_default();
        if let Some(select) = el.dyn_ref::<web_sys::HtmlSelectElement>() {
            if select.value() != value {
                select.set_value(&value);
            }
        } else if let Some(area) = el.dyn_ref::<web_sys::HtmlTextAreaElement>()
            && area.value() != value
        {
            area.set_value(&value);
        }
    }
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn closest(event: &Event, selector: &str) -> Option<Element> {
    target(event)?.closest(selector).ok()?
}

/// Once, as the page begins.
pub fn install(send: Send<Msg>) {
    let window = window();
    let document = document();

    send(Msg::Address(route()));
    send(Msg::Party(super::party::Msg::Origin(window.location().origin().unwrap_or_default())));
    if let Ok(Some(dark)) = window.match_media("(prefers-color-scheme: dark)") {
        send(Msg::Dark(dark.matches()));
        let (send, query) = (send.clone(), dark.clone());
        listen(&dark, "change", move |_| send(Msg::Dark(query.matches())));
    }

    // After every change of the page: the kit's diff sets attributes, which a touched field does not follow.
    let observer = Closure::<dyn FnMut()>::new(sync_fields).into_js_value();
    if let (Ok(observer), Some(root)) =
        (web_sys::MutationObserver::new(observer.unchecked_ref()), document.get_element_by_id("play"))
    {
        let options = web_sys::MutationObserverInit::new();
        options.set_child_list(true);
        options.set_subtree(true);
        options.set_attributes(true);
        let _ = observer.observe_with_options(&root, &options);
        std::mem::forget(observer);
    }

    for kind in ["hashchange", "popstate"] {
        let send = send.clone();
        listen(&window, kind, move |_| send(Msg::Address(route())));
    }
    {
        let send = send.clone();
        let shown = move || send(Msg::Visible(window_visible()));
        let focus = shown.clone();
        listen(&document, "visibilitychange", move |_| shown());
        listen(&window, "focus", move |_| focus());
    }
    // A form's button says what it sends; the page is not to be loaded again for it.
    listen(&document, "submit", |event| event.prevent_default());

    listen(&document, "keydown", {
        let send = send.clone();
        move |event| {
            let key: &KeyboardEvent = event.unchecked_ref();
            let Some(el) = target(&event) else { return };
            // Enter sends the advisor's question; with Shift it is a new line.
            if key.key() == "Enter" && !key.shift_key() && el.has_attribute("data-enter") {
                event.prevent_default();
                return send(Msg::Advice(super::AdviceMsg::Send));
            }
            if el.get_attribute("role").as_deref() != Some("tab") {
                return;
            }
            let Some(here) = Tab::ALL.into_iter().find(|t| el.id() == ["rmhc-tab-", t.id()].concat()) else { return };
            let rtl = kit::browser::document().document_element().and_then(|d| d.get_attribute("dir")).as_deref()
                == Some("rtl");
            let to = match key.key().as_str() {
                "ArrowRight" => editor::step(here, if rtl { -1 } else { 1 }),
                "ArrowLeft" => editor::step(here, if rtl { 1 } else { -1 }),
                "Home" => Tab::Build,
                "End" => Tab::Advisor,
                _ => return,
            };
            event.prevent_default();
            send(Msg::Tab(to));
            after(30, move || {
                if let Some(tab) = kit::browser::document().get_element_by_id(&["rmhc-tab-", to.id()].concat()) {
                    let _ = tab.unchecked_into::<HtmlElement>().focus();
                }
            });
        }
    });

    listen(&document, "change", {
        let send = send.clone();
        move |event| {
            let Some(el) = closest(&event, "input[type=file][data-file]") else { return };
            let input: HtmlInputElement = el.clone().unchecked_into();
            let Some(file) = input.files().and_then(|f| f.item(0)) else { return };
            input.set_value("");
            match el.get_attribute("data-file").as_deref() {
                Some("import") => read_file(file, send.clone()),
                Some("portrait") => {
                    let (send, id) = (send.clone(), el.get_attribute("data-for").unwrap_or_default());
                    wasm_bindgen_futures::spawn_local(async move {
                        let read = portrait(file).await.ok();
                        send(Msg::Editor(editor::Msg::Portrait((id, read))));
                    });
                }
                _ => {}
            }
        }
    });

    for kind in ["dragover", "dragleave", "drop"] {
        let send = send.clone();
        listen(&document, kind, move |event| {
            if closest(&event, "[data-drop]").is_none() {
                // A file let go beside the area is not to replace the page.
                if kind != "dragleave" && closest(&event, "[aria-modal=true]").is_some() {
                    event.prevent_default();
                }
                return;
            }
            event.prevent_default();
            match kind {
                "dragover" => send(Msg::Import(ImportMsg::Over(true))),
                "dragleave" => send(Msg::Import(ImportMsg::Over(false))),
                _ => {
                    send(Msg::Import(ImportMsg::Over(false)));
                    let drag: &web_sys::DragEvent = event.unchecked_ref();
                    if let Some(file) = drag.data_transfer().and_then(|d| d.files()).and_then(|f| f.item(0)) {
                        read_file(file, send.clone());
                    }
                }
            }
        });
    }
}

fn window_visible() -> bool {
    !document().hidden()
}
