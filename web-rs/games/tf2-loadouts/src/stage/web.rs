//! The viewers of the page: each has its own canvas, and is there as long as its place is.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kit::Live;
use kit::browser::{document, now, window};
use tf2_stage::{Event, Stage, Viewer};
use tf2_ui::page::Say;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::HtmlCanvasElement;

/// What draws a frame, and asks for the next.
type Next = RefCell<Option<Closure<dyn FnMut()>>>;

struct Shown {
    id: &'static str,
    canvas: HtmlCanvasElement,
    viewer: Viewer,
    stage: Stage,
    /// It waits for the files of an unusual effect, as the page was last told.
    waits: bool,
}

thread_local! {
    static WANTED: RefCell<Vec<(&'static str, Stage)>> = const { RefCell::new(Vec::new()) };
    static SHOWN: RefCell<Vec<Shown>> = const { RefCell::new(Vec::new()) };
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

pub fn want(stages: &[(&'static str, Box<Stage>)]) {
    WANTED.set(stages.iter().map(|(id, stage)| (*id, (**stage).clone())).collect());
}

pub fn reset(id: &str) {
    SHOWN.with_borrow_mut(|all| all.iter_mut().filter(|one| one.id == id).for_each(|one| one.viewer.reset_view()));
}

/// Draws from the next frame on, for as long as there is anything to show.
pub fn wake(say: &Say) {
    if RUNNING.replace(true) {
        return;
    }
    let next: Rc<Next> = Rc::default();
    let (again, say) = (next.clone(), say.clone());
    *next.borrow_mut() = Some(Closure::new(move || {
        if frame(&say) {
            ask(&again);
        } else {
            RUNNING.set(false);
            // The closure goes with the last frame, once that is over.
            let done = again.clone();
            wasm_bindgen_futures::spawn_local(async move { drop(done.take()) });
        }
    }));
    ask(&next);
}

fn ask(next: &Next) {
    if let Some(next) = &*next.borrow() {
        let _ = window().request_animation_frame(next.as_ref().unchecked_ref());
    }
}

/// The reader's motion setting, or the device's when they have none (tf2.css has the same rule).
fn is_still() -> bool {
    let motion = document().document_element().and_then(|html| html.get_attribute("data-jelly-motion"));
    match motion {
        Some(motion) => motion == "still",
        None => {
            window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|query| query.matches())
        }
    }
}

fn frame(say: &Say) -> bool {
    let wanted = WANTED.with_borrow(Vec::clone);
    let still = is_still();
    let mut said = Vec::new();
    SHOWN.with_borrow_mut(|all| {
        all.retain(|one| one.canvas.is_connected() && wanted.iter().any(|(id, _)| *id == one.id));
        for (id, stage) in &wanted {
            let canvas = document().get_element_by_id(&["stage-", id].concat());
            let Some(canvas) = canvas.and_then(|canvas| canvas.dyn_into::<HtmlCanvasElement>().ok()) else { continue };
            // The page has drawn the place anew: what stood there is gone with its canvas.
            all.retain(|one| one.id != *id || one.canvas.is_same_node(Some(&canvas)));
            match all.iter_mut().find(|one| one.id == *id) {
                Some(one) if one.stage == *stage => {}
                Some(one) => {
                    one.viewer.set(stage);
                    one.stage = stage.clone();
                }
                None => {
                    let mut viewer = Viewer::new(canvas.clone());
                    viewer.set(stage);
                    all.push(Shown { id, canvas, viewer, stage: stage.clone(), waits: false });
                }
            }
        }
        for one in all.iter_mut() {
            one.viewer.draw(now(), still);
            let waits = one.viewer.awaits_effects();
            if std::mem::replace(&mut one.waits, waits) != waits {
                said.push(("effect", kit::json::write(&(one.id, waits)).unwrap_or_default()));
            }
            for event in one.viewer.events() {
                let state = match event {
                    Event::Ready | Event::Back => "ready",
                    Event::Failed => "failed",
                    Event::Loading | Event::Lost => "loading",
                    Event::NoWebGl => {
                        said.push(("draws", "false".to_owned()));
                        continue;
                    }
                    Event::PartFailed(_) => continue,
                };
                said.push(("stage", kit::json::write(&(one.id, state)).unwrap_or_default()));
            }
        }
    });
    for (name, data) in said {
        say(Live::Event(name.into(), data));
    }
    !wanted.is_empty()
}
