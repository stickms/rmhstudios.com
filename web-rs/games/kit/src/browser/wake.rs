//! While a run is on the screen stays lit, and `<html>` says so to the site's sheets (`lib/shared/platform.ts`,
//! `lib/game-capabilities.ts`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

use super::dom::{document, on, visible, window};

#[derive(Clone, Default)]
pub struct Wake {
    on: Rc<Cell<bool>>,
    heard: Rc<Cell<bool>>,
    lock: Rc<RefCell<Option<JsValue>>>,
}

fn call(of: &JsValue, name: &str, with: &JsValue) -> Option<Promise> {
    let function: Function = Reflect::get(of, &name.into()).ok()?.dyn_into().ok()?;
    function.call1(of, with).ok()?.dyn_into().ok()
}

impl Wake {
    pub fn set(&self, on_now: bool) {
        if self.on.replace(on_now) == on_now {
            return;
        }
        if let Some(html) = document().document_element() {
            let _ = match on_now {
                true => html.set_attribute("data-game-state", "playing"),
                false => html.remove_attribute("data-game-state"),
            };
        }
        if on_now {
            self.take();
            if !self.heard.replace(true) {
                // The browser lets go of the lock when the page is hidden.
                let wake = self.clone();
                on(&document(), "visibilitychange", move |_| wake.take());
            }
        } else if let Some(lock) = self.lock.take() {
            let _ = call(&lock, "release", &JsValue::UNDEFINED);
        }
    }

    fn take(&self) {
        if !self.on.get() || !visible() {
            return;
        }
        let Ok(maker) = Reflect::get(&window().navigator(), &"wakeLock".into()) else { return };
        if maker.is_undefined() {
            return;
        }
        let Some(asked) = call(&maker, "request", &"screen".into()) else { return };
        let wake = self.clone();
        spawn_local(async move {
            // A refusal (a low battery) is an answer.
            let Ok(lock) = JsFuture::from(asked).await else { return };
            if wake.on.get() {
                wake.lock.replace(Some(lock));
            } else {
                let _ = call(&lock, "release", &JsValue::UNDEFINED);
            }
        });
    }
}
