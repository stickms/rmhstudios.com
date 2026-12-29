//! Whether play-money surfaces are hidden for this member (`GET /api/settings/play-limits/surfaces`), asked once a
//! page for everything that wants to know.

use std::cell::RefCell;

use js_sys::Promise;
use serde_json::Value;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{JsFuture, future_to_promise};

use super::api;

thread_local!(static ASKED: RefCell<Option<Promise>> = const { RefCell::new(None) });

pub async fn hidden() -> bool {
    let asked = ASKED.with_borrow_mut(|asked| {
        asked
            .get_or_insert_with(|| {
                future_to_promise(async {
                    let said = api::get::<Value>("/api/settings/play-limits/surfaces").await;
                    Ok(JsValue::from_bool(said.is_ok_and(|said| said["hidden"] == true)))
                })
            })
            .clone()
    });
    JsFuture::from(asked).await.is_ok_and(|hidden| hidden == JsValue::TRUE)
}

/// Another tab changed it.
pub fn told(hidden: bool) {
    ASKED.with_borrow_mut(|asked| *asked = Some(Promise::resolve(&JsValue::from_bool(hidden))));
}
