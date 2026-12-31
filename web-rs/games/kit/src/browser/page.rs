//! What a game asks of the page around it: the clipboard, the address, what this tab keeps until it is closed, and
//! what the site left in the history's state.

use js_sys::{Function, Object, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use super::dom::{document, window};

fn get(on: &JsValue, name: &str) -> Option<JsValue> {
    let value = Reflect::get(on, &name.into()).ok()?;
    (!value.is_undefined() && !value.is_null()).then_some(value)
}

/// Calls `on.name(a, b)`. None if there is no such thing or it throws.
fn call(on: &JsValue, name: &str, a: &JsValue, b: &JsValue) -> Option<JsValue> {
    let function: Function = get(on, name)?.dyn_into().ok()?;
    function.call2(on, a, b).ok()
}

/// A path of this site as a whole address.
pub fn address_of(path: &str) -> String {
    let origin = window().location().origin().unwrap_or_default();
    [&origin, path].concat()
}

/// `useClipboard`: the clipboard, or a hidden field and `execCommand` where there is none.
pub async fn copy(text: &str) -> bool {
    let navigator: JsValue = window().navigator().into();
    if let Some(clipboard) = get(&navigator, "clipboard")
        && let Some(done) = call(&clipboard, "writeText", &text.into(), &JsValue::UNDEFINED)
        && JsFuture::from(js_sys::Promise::from(done)).await.is_ok()
    {
        return true;
    }
    by_field(text).is_some()
}

fn by_field(text: &str) -> Option<()> {
    let page = document();
    let field = page.create_element("textarea").ok()?;
    field.set_text_content(Some(text));
    field.set_attribute("readonly", "").ok()?;
    field.set_attribute("style", "position:fixed;opacity:0").ok()?;
    let body: JsValue = get(&page, "body")?;
    call(&body, "appendChild", &field, &JsValue::UNDEFINED)?;
    call(&field, "select", &JsValue::UNDEFINED, &JsValue::UNDEFINED)?;
    let done = call(&page, "execCommand", &"copy".into(), &JsValue::UNDEFINED);
    field.remove();
    done?.as_bool().filter(|done| *done).map(|_| ())
}

fn window_path() -> String {
    window().location().pathname().unwrap_or_default()
}

/// Writes the address bar anew, with no entry in the history.
pub fn replace_address(url: &str) {
    let window: JsValue = window().into();
    let Some(history) = get(&window, "history") else { return };
    let Some(replace) = get(&history, "replaceState").and_then(|f| f.dyn_into::<Function>().ok()) else { return };
    let path = window_path();
    let url = if url == "?" { &path } else { url };
    let state = get(&history, "state").unwrap_or(JsValue::NULL);
    let _ = replace.call3(&history, &state, &"".into(), &url.into());
}

/// `history.state.<name>` as JSON.
pub fn history_state(name: &str) -> Option<String> {
    let window: JsValue = window().into();
    let value = get(&get(&get(&window, "history")?, "state")?, name)?;
    let value: Object = value.dyn_into().ok()?;
    js_sys::JSON::stringify(&value).ok()?.as_string()
}

/// Another address for this page, with a step in the history, and its title.
pub fn push_address(url: &str, title: &str) {
    if let Ok(history) = window().history() {
        let _ = history.push_state_with_url(&JsValue::NULL, "", Some(url));
    }
    if !title.is_empty() {
        document().set_title(title);
    }
    window().scroll_to_with_x_and_y(0.0, 0.0);
}

/// What this tab keeps under a name. Forbidden storage is empty.
pub fn session(key: &str) -> Option<String> {
    let window: JsValue = window().into();
    let storage = get(&window, "sessionStorage")?;
    call(&storage, "getItem", &key.into(), &JsValue::UNDEFINED)?.as_string()
}

pub fn keep_session(key: &str, value: Option<&str>) {
    let window: JsValue = window().into();
    let Some(storage) = get(&window, "sessionStorage") else { return };
    match value {
        Some(value) => drop(call(&storage, "setItem", &key.into(), &value.into())),
        None => drop(call(&storage, "removeItem", &key.into(), &JsValue::UNDEFINED)),
    }
}

/// Puts a list that grows at its end.
pub fn to_end(selector: &str) {
    if let Ok(Some(found)) = document().query_selector(selector) {
        found.set_scroll_top(found.scroll_height());
    }
}

/// Scrolls an element into view by the shortest way.
pub fn reveal(selector: &str) {
    let Ok(Some(found)) = document().query_selector(selector) else { return };
    let how = Object::new();
    let _ = Reflect::set(&how, &"block".into(), &"nearest".into());
    let _ = call(&found, "scrollIntoView", &how, &JsValue::UNDEFINED);
}
