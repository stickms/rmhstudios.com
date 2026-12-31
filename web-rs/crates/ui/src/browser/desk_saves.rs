//! A cloud save to and from a file (`lib/game-saves/backup.ts`, `components/settings/CloudSaves.tsx`), and the moments of
//! a settings list in the reader's own clock.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, HtmlAnchorElement, HtmlInputElement};

use super::api;
use super::dom::{all, set_attr};
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;

const FORMAT: &str = "rmh-cloud-save";
/// `MAX_SAVE_BYTES`, and the envelope around it.
const LARGEST: usize = 500_000;
const AROUND: usize = 2_000;

/// A moment as the reader's clock and language write it: the date and the time.
pub(super) fn said(at: &str) -> String {
    let date = js_sys::Date::new(&JsValue::from_str(at));
    if !date.get_time().is_finite() {
        return at.to_owned();
    }
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"medium".into());
    let _ = js_sys::Reflect::set(&options, &"timeStyle".into(), &"short".into());
    let locales = js_sys::Array::of1(&super::page_locale().code.into());
    let format = js_sys::Intl::DateTimeFormat::new(&locales, &options).format();
    format.call1(&JsValue::NULL, &date).ok().and_then(|text| text.as_string()).unwrap_or_else(|| at.to_owned())
}

/// Puts the reader's clock in every moment of the list, and in the questions and names that have one: `%s` is the row's
/// moment and `%t` the current save's.
pub fn times(root: &Element) {
    for time in all::<Element>(root, "time[data-when]") {
        if let Some(at) = time.get_attribute("datetime") {
            time.set_text_content(Some(&said(&at)));
        }
    }
    for row in all::<Element>(root, "[data-at]") {
        let at = said(&row.get_attribute("data-at").unwrap_or_default());
        let now = row.get_attribute("data-now").map(|now| said(&now)).unwrap_or_default();
        for control in all::<Element>(&row, "button[data-do]") {
            for name in ["data-ask", "data-ask-body", "aria-label"] {
                if let Some(text) = control.get_attribute(name) {
                    set_attr(&control, name, Some(&text.replace("%s", &at).replace("%t", &now)));
                }
            }
        }
    }
}

/// Saves the game's live save as a file.
pub fn download(button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        let game = button.get_attribute("data-backup").unwrap_or_default();
        let found = api::get::<Value>(&["/api/game-saves/", &game].concat()).await;
        set_attr(&button, "disabled", None);
        let word = |name: &str| button.get_attribute(name).unwrap_or_default();
        let found = match found {
            Ok(found) => found,
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| word("data-fail")));
                return;
            }
        };
        let (data, at) = (&found["saveData"], found["updatedAt"].as_str());
        let Some(at) = at.filter(|_| data.is_object()) else {
            toast::error(word("data-none"));
            return;
        };
        let file = json!({ "format": FORMAT, "version": 1, "gameId": game, "savedAt": at, "saveData": data });
        let name = [&game, "-", at.get(..10).unwrap_or_default(), ".json"].concat();
        if write(&name, &serde_json::to_string_pretty(&file).unwrap_or_default()).is_none() {
            toast::error(word("data-fail"));
        }
    });
}

fn write(name: &str, text: &str) -> Option<()> {
    let kind = web_sys::BlobPropertyBag::new();
    kind.set_type("application/json");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&text.into()), &kind).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let link: HtmlAnchorElement = document().create_element("a").ok()?.unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    document().body()?.append_child(&link).ok()?;
    link.click();
    link.remove();
    web_sys::Url::revoke_object_url(&url).ok()
}

/// The reason a file is no backup of this game (`validateBackup`): the name of the words for it.
fn check(text: &str, game: &str) -> Result<Value, &'static str> {
    if text.len() > LARGEST + AROUND {
        return Err("data-too-large");
    }
    let file: Value = serde_json::from_str(text).map_err(|_| "data-not-json")?;
    if file["format"] != FORMAT {
        return Err("data-wrong-format");
    }
    if file["version"] != 1 {
        return Err("data-wrong-version");
    }
    if file["gameId"] != game {
        return Err("data-wrong-game");
    }
    let at = file["savedAt"].as_str().filter(|at| js_sys::Date::parse(at).is_finite()).ok_or("data-bad-date")?;
    let data = file["saveData"].as_object().ok_or("data-bad-save")?;
    if serde_json::to_string(data).map_or(0, |text| text.len()) > LARGEST {
        return Err("data-too-large");
    }
    Ok(json!({ "format": FORMAT, "version": 1, "gameId": game, "savedAt": at, "saveData": data }))
}

/// A file was picked: read it, say what is wrong with it or ask, and restore. `after` draws the list again.
pub fn restore(input: HtmlInputElement, after: impl Future<Output = ()> + 'static) {
    let Some(file) = input.files().and_then(|files| files.get(0)) else { return };
    // The same file picked again is a change too.
    input.set_value("");
    spawn_local(async move {
        let word = |name: &str| input.get_attribute(name).unwrap_or_default();
        let game = word("data-restore");
        let text = JsFuture::from(file.text()).await.ok().and_then(|text| text.as_string());
        let Some(text) = text else {
            toast::error(word("data-unreadable"));
            return;
        };
        let backup = match check(&text, &game) {
            Ok(backup) => backup,
            Err(reason) => {
                toast::error(word(reason));
                return;
            }
        };
        let at = said(backup["savedAt"].as_str().unwrap_or_default());
        let now = input.get_attribute("data-now").map(|now| said(&now)).unwrap_or_default();
        let agreed = confirm(Confirm {
            title: word("data-ask"),
            description: Some(word("data-ask-body").replace("%s", &at).replace("%t", &now)),
            confirm_label: Some(word("data-ask-ok")),
            cancel_label: None,
            danger: true,
        })
        .await;
        if !agreed {
            return;
        }
        let path = ["/api/game-saves/", &game, "/restore"].concat();
        match api::send::<Value>("POST", &path, &json!({ "backup": backup })).await {
            Ok(_) => {
                toast::success(word("data-done"));
                after.await;
            }
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| word("data-fail")));
            }
        }
    });
}
