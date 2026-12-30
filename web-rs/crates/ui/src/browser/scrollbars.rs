//! Scrollbars that show while their box scrolls (`lib/scrollbar-reveal.ts`; `app/globals.css` paints them clear unless
//! `data-scrolling`). One capturing listener sees every scroller; the page is written only when one starts and stops.
//! Not on a touch screen: its bars come and go by themselves, and the first frames of a flick are not the time for it.

use std::cell::RefCell;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::listen;
use super::motion::media;

const IDLE: Duration = Duration::from_millis(900);

thread_local!(static PENDING: RefCell<Vec<(Element, TimeoutHandle)>> = const { RefCell::new(Vec::new()) });

pub fn attach() {
    if media("(hover: none)") {
        return;
    }
    listen(&document(), "scroll", true, |event| {
        let Some(target) = event.target() else { return };
        match target.dyn_into::<Element>() {
            Ok(element) => reveal(element),
            // The page's own scroll names the document; `body` is marked too, as Chromium may paint from either.
            Err(_) => {
                if let Some(html) = document().document_element() {
                    reveal(html);
                }
                if let Some(body) = document().body() {
                    reveal(body.into());
                }
            }
        }
    });
}

fn reveal(element: Element) {
    let gone = element.clone();
    let hide = move || {
        let _ = gone.remove_attribute("data-scrolling");
        PENDING.with_borrow_mut(|p| p.retain(|(e, _)| *e != gone));
    };
    let Ok(timer) = set_timeout_with_handle(hide, IDLE) else { return };
    PENDING.with_borrow_mut(|pending| match pending.iter_mut().find(|(e, _)| *e == element) {
        Some((_, old)) => {
            old.clear();
            *old = timer;
        }
        None => {
            let _ = element.set_attribute("data-scrolling", "");
            pending.push((element, timer));
        }
    });
}
