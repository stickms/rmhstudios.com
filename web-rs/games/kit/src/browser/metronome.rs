//! A timer in a worker: a browser slows a page's own timers to one a second in a tab nobody looks at, and a worker's
//! messages not at all. Without a worker it is a timer of the page.

use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Blob, Url, Worker};

use super::dom::{after, window};

struct Metronome {
    worker: Option<Worker>,
    timer: Option<i32>,
    heard: Option<Closure<dyn FnMut()>>,
}

/// Beats until what it answers is dropped.
pub fn start(ms: f64, beat: Box<dyn FnMut()>) -> Box<dyn std::any::Any> {
    Box::new(Metronome::new(ms, beat))
}

impl Metronome {
    fn new(ms: f64, beat: Box<dyn FnMut()>) -> Self {
        let beat = Rc::new(std::cell::RefCell::new(beat));
        let heard = Closure::<dyn FnMut()>::new(move || (beat.borrow_mut())());
        let worker = worker(ms);
        let mut timer = None;
        match &worker {
            Some(worker) => worker.set_onmessage(Some(heard.as_ref().unchecked_ref())),
            None => {
                timer = window()
                    .set_interval_with_callback_and_timeout_and_arguments_0(heard.as_ref().unchecked_ref(), ms as i32)
                    .ok();
            }
        }
        Self { worker, timer, heard: Some(heard) }
    }
}

fn worker(ms: f64) -> Option<Worker> {
    let script = ["setInterval(()=>postMessage(0),", &(ms as i32).to_string(), ")"].concat();
    let parts = js_sys::Array::of1(&script.into());
    let url = Url::create_object_url_with_blob(&Blob::new_with_str_sequence(&parts).ok()?).ok()?;
    let worker = Worker::new(&url).ok();
    let _ = Url::revoke_object_url(&url);
    worker
}

impl Drop for Metronome {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.set_onmessage(None);
            worker.terminate();
        }
        if let Some(timer) = self.timer.take() {
            window().clear_interval_with_handle(timer);
        }
        // It may be the beat that ends itself: its closure is let go once it has returned.
        if let Some(heard) = self.heard.take() {
            after(0.0, move || drop(heard));
        }
    }
}
