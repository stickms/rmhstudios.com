//! The solver's worker: the one the React build makes of `engine/mjify.worker.ts`, spoken to in its own protocol
//! (`engine/types.ts`). The page runs one job at a time, so the client keeps one.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{MessageEvent, Worker, WorkerOptions, WorkerType};

use super::js;

#[derive(Default)]
struct State {
    worker: Option<Worker>,
    ready: bool,
    job: u32,
    /// The job's request, until the worker is ready for it.
    held: Option<JsValue>,
    /// A drawing's last update made before its request went.
    update: Option<JsValue>,
    /// Keeps the handlers of the worker there is.
    handlers: Vec<Closure<dyn FnMut(JsValue)>>,
}

/// What a job hears: an event of the protocol by its `type`, and `error` with a `message`.
type Heard = Rc<dyn Fn(&str, &JsValue)>;

pub struct Client {
    state: RefCell<State>,
    url: String,
    heard: RefCell<Option<Heard>>,
}

impl Client {
    pub fn new(url: String) -> Rc<Self> {
        Rc::new(Self { state: RefCell::default(), url, heard: RefCell::default() })
    }

    /// Ends the worker; the next job starts another.
    pub fn end(&self) {
        let mut state = self.state.borrow_mut();
        if let Some(worker) = state.worker.take() {
            worker.set_onmessage(None);
            worker.set_onerror(None);
            worker.terminate();
        }
        state.ready = false;
        state.held = None;
        state.update = None;
        // Not dropped here: one of them may be running.
        for handler in state.handlers.drain(..) {
            handler.forget();
        }
    }

    fn start(self: &Rc<Self>, module: &JsValue) -> Option<()> {
        if self.state.borrow().worker.is_some() {
            return Some(());
        }
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let worker = Worker::new_with_options(&self.url, &options).ok()?;
        let client = self.clone();
        let message = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            client.message(event.unchecked_into::<MessageEvent>().data());
        });
        let client = self.clone();
        let error = Closure::<dyn FnMut(JsValue)>::new(move |_| client.lost("the MJify worker failed"));
        worker.set_onmessage(Some(message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(error.as_ref().unchecked_ref()));
        worker.post_message(&js::object(&[("type", "init".into()), ("module", module.clone())])).ok()?;
        let mut state = self.state.borrow_mut();
        state.worker = Some(worker);
        state.handlers = vec![message, error];
        Some(())
    }

    fn lost(&self, message: &str) {
        self.end();
        let heard = self.heard.borrow_mut().take();
        if let Some(heard) = heard {
            heard("error", &js::object(&[("message", message.into())]));
        }
    }

    fn message(&self, data: JsValue) {
        let kind = js::get(&data, "type").as_string().unwrap_or_default();
        if kind == "ready" {
            let mut state = self.state.borrow_mut();
            state.ready = true;
            let (held, update) = (state.held.take(), state.update.take());
            if let Some(worker) = &state.worker {
                for message in [held, update].into_iter().flatten() {
                    let _ = worker.post_message(&message);
                }
            }
            return;
        }
        let job = js::get(&data, "job").as_f64().unwrap_or_default() as u32;
        if kind == "error" && job == 0 {
            return self.lost(&js::get(&data, "message").as_string().unwrap_or_default());
        }
        if job != self.state.borrow().job {
            return;
        }
        let heard = self.heard.borrow().clone();
        if let Some(heard) = heard {
            heard(&kind, &data);
        }
    }

    /// Starts a job: `fields` besides its `type` and number. False where workers cannot be had.
    pub fn run(
        self: &Rc<Self>,
        module: &JsValue,
        kind: &str,
        fields: &[(&str, JsValue)],
        heard: impl Fn(&str, &JsValue) + 'static,
    ) -> bool {
        if self.start(module).is_none() {
            return false;
        }
        *self.heard.borrow_mut() = Some(Rc::new(heard));
        let mut state = self.state.borrow_mut();
        state.job += 1;
        state.update = None;
        let request = js::object(fields);
        js::set(&request, "type", &kind.into());
        js::set(&request, "job", &state.job.into());
        match &state.worker {
            Some(worker) if state.ready => worker.post_message(&request).is_ok(),
            _ => {
                state.held = Some(request);
                true
            }
        }
    }

    /// New colors and stroke ids for the drawing under way.
    pub fn update(&self, colors: &[u8], stroke_ids: &[u32]) {
        let mut state = self.state.borrow_mut();
        let message = js::object(&[
            ("type", "draw-update".into()),
            ("job", state.job.into()),
            ("colors", js::bytes(colors)),
            ("strokeIds", js::words(stroke_ids)),
        ]);
        match &state.worker {
            Some(worker) if state.ready => {
                let _ = worker.post_message(&message);
            }
            _ => state.update = Some(message),
        }
    }

    /// Cancels the job. True when nothing more will be heard of it: it had not gone out, or (an optimal solve, which
    /// cannot be stopped by message) its worker was ended. Otherwise the worker says `cancelled`.
    pub fn cancel(&self, kill: bool) -> bool {
        let gone = self.state.borrow_mut().held.take().is_some() || self.state.borrow().worker.is_none();
        if gone || kill {
            self.heard.borrow_mut().take();
            if !gone {
                self.end();
            }
            return true;
        }
        let state = self.state.borrow();
        if let Some(worker) = &state.worker {
            let message = js::object(&[("type", "cancel".into()), ("job", state.job.into())]);
            let _ = worker.post_message(&message);
        }
        false
    }

    /// The job is over, or no longer of interest.
    pub fn forget(&self) {
        self.cancel(false);
        self.heard.borrow_mut().take();
    }
}
