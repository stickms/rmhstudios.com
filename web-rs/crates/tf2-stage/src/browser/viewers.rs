//! The viewers of a page that has several places for them, or whose places come and go: each is there as long as its
//! canvas is, and all of them are drawn from one place.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kit::browser::{document, now, window};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::HtmlCanvasElement;

use super::Viewer;
use crate::{Event, Stage};

type Hear = Rc<dyn Fn(&str, Event)>;

struct Shown {
    id: String,
    canvas: HtmlCanvasElement,
    viewer: Viewer,
}

thread_local! {
    static WANTED: RefCell<Vec<(String, Stage)>> = const { RefCell::new(Vec::new()) };
    static SHOWN: RefCell<Vec<Shown>> = const { RefCell::new(Vec::new()) };
    static HEAR: RefCell<Option<Hear>> = const { RefCell::new(None) };
    static NEXT: RefCell<Option<Closure<dyn FnMut()>>> = const { RefCell::new(None) };
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

/// These stages are on the page now, and no others: each on the canvas whose id is `stage-` and its own. The canvas may
/// come later, and one that the page puts away takes its viewer along. `hear` is told what happens to each.
pub fn show(stages: Vec<(String, Stage)>, hear: impl Fn(&str, Event) + 'static) {
    WANTED.set(stages);
    HEAR.set(Some(Rc::new(hear)));
    if !RUNNING.replace(true) {
        NEXT.with_borrow_mut(|next| {
            next.get_or_insert_with(|| {
                Closure::new(|| {
                    if frame() {
                        ask();
                    } else {
                        RUNNING.set(false);
                    }
                })
            });
        });
        ask();
    }
}

fn ask() {
    NEXT.with_borrow(|next| {
        if let Some(next) = next {
            let _ = window().request_animation_frame(next.as_ref().unchecked_ref());
        }
    });
}

/// The reader's motion setting, or the device's when there is none.
fn is_still() -> bool {
    let motion = document().document_element().and_then(|html| html.get_attribute("data-jelly-motion"));
    motion.map_or_else(
        || window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|query| query.matches()),
        |motion| motion == "still",
    )
}

/// Whether there is anything left to draw.
fn frame() -> bool {
    let still = is_still();
    let mut said = Vec::new();
    let any = SHOWN.with_borrow_mut(|all| {
        WANTED.with_borrow(|wanted| {
            all.retain(|one| one.canvas.is_connected() && wanted.iter().any(|(id, _)| *id == one.id));
            for (id, stage) in wanted {
                let canvas = document().get_element_by_id(&["stage-", id].concat());
                let Some(canvas) = canvas.and_then(|canvas| canvas.dyn_into::<HtmlCanvasElement>().ok()) else {
                    continue;
                };
                // The page may have made the place anew: what stood there is gone with its canvas.
                all.retain(|one| one.id != *id || one.canvas == canvas);
                let at = all.iter().position(|one| one.id == *id).unwrap_or_else(|| {
                    all.push(Shown { id: id.clone(), viewer: Viewer::new(canvas.clone()), canvas });
                    all.len() - 1
                });
                all[at].viewer.set(stage);
            }
            for one in all.iter_mut() {
                one.viewer.draw(now(), still);
                said.extend(one.viewer.events().into_iter().map(|event| (one.id.clone(), event)));
            }
            !wanted.is_empty()
        })
    });
    // Whoever hears may change what is shown.
    if let Some(hear) = HEAR.with_borrow(Clone::clone) {
        said.into_iter().for_each(|(id, event)| hear(&id, event));
    }
    any
}
