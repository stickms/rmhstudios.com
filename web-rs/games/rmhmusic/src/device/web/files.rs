//! Loads `js/files.ts`, once, and hands it what the screens ask.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Function, Reflect, global};
use kit::Live;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::device::files::{Ask, Heard};

/// What the script leaves on the window.
const HOOK: &str = "__rmhmusicFiles";

pub struct Files {
    hear: Rc<dyn Fn(Live)>,
    /// What was asked while the script was still on its way.
    waiting: Rc<RefCell<Vec<Ask>>>,
}

fn get(of: &JsValue, name: &str) -> JsValue {
    Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

fn set(on: &JsValue, name: &str, value: &JsValue) {
    let _ = Reflect::set(on, &JsValue::from_str(name), value);
}

fn call(of: &JsValue, name: &str, args: &[&JsValue]) -> JsValue {
    let Ok(function) = get(of, name).dyn_into::<Function>() else { return JsValue::UNDEFINED };
    let list: Array = args.iter().map(|a| (*a).clone()).collect();
    Reflect::apply(&function, of, &list).unwrap_or(JsValue::UNDEFINED)
}

impl Files {
    pub fn new(hear: Rc<dyn Fn(Live)>) -> Self {
        Self { hear, waiting: Rc::default() }
    }

    pub fn ask(&self, ask: Ask) {
        let hook = get(&global(), HOOK);
        if hook.is_object() {
            run(&hook, &ask, &self.hear);
            return;
        }
        let first = self.waiting.borrow().is_empty();
        self.waiting.borrow_mut().push(ask);
        if first {
            self.load();
        }
    }

    fn load(&self) {
        let document = get(&global(), "document");
        let meta = call(&document, "querySelector", &[&"meta[name=\"play-chunk\"]".into()]);
        let script = call(&document, "createElement", &[&"script".into()]);
        set(&script, "type", &"module".into());
        set(&script, "src", &call(&meta, "getAttribute", &[&"content".into()]));
        let (hear, waiting) = (self.hear.clone(), self.waiting.clone());
        let loaded = Closure::once_into_js(move || {
            let hook = get(&global(), HOOK);
            for ask in waiting.take() {
                run(&hook, &ask, &hear);
            }
        });
        let (hear, waiting, tag) = (self.hear.clone(), self.waiting.clone(), script.clone());
        let failed = Closure::once_into_js(move || {
            // Taken away, so that the next ask tries again.
            call(&tag, "remove", &[]);
            for ask in waiting.take() {
                hear(Heard::Broken { ask }.live());
            }
        });
        set(&script, "onload", &loaded);
        set(&script, "onerror", &failed);
        call(&get(&document, "head"), "appendChild", &[&script]);
    }
}

fn run(hook: &JsValue, ask: &Ask, hear: &Rc<dyn Fn(Live)>) {
    let Some(text) = kit::json::write(ask) else { return };
    let hear = hear.clone();
    // It outlives the call: a run answers for minutes.
    let emit = Closure::<dyn FnMut(String)>::new(move |event: String| {
        hear(Live::Event("files".to_owned(), event));
    })
    .into_js_value();
    call(hook, "run", &[&text.into(), &emit]);
}
