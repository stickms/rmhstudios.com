//! The gyroscope and the two room views, which are `js/device.ts`: it loads it, tells it what the page asks, and hands
//! back what it says.

use js_sys::{Function, Reflect, global};
use kit::Live;
use kit::cx::Line;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

fn get(of: &JsValue, name: &str) -> JsValue {
    Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

fn set(on: &JsValue, name: &str, value: &JsValue) {
    let _ = Reflect::set(on, &JsValue::from_str(name), value);
}

fn call(of: &JsValue, name: &str, args: &[&str]) -> JsValue {
    let Ok(function) = get(of, name).dyn_into::<Function>() else { return JsValue::UNDEFINED };
    let list = args.iter().map(|a| JsValue::from_str(a)).collect();
    Reflect::apply(&function, of, &list).unwrap_or(JsValue::UNDEFINED)
}

struct Device;

impl Line for Device {
    // Nothing is asked before the script has said what the device can do, so none is lost.
    fn emit(&self, name: &str, data: &str) {
        call(&global(), "__gsRun", &[name, data]);
    }

    fn leave(&self) {
        self.emit("close", "null");
        self.emit("ar-end", "null");
    }
}

pub fn open(hear: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    let emit = Closure::<dyn FnMut(String)>::new(move |said: String| hear(Live::Event("device".to_owned(), said)));
    set(&global(), "__gsEmit", &emit.into_js_value());
    let document = get(&global(), "document");
    let meta = call(&document, "querySelector", &["meta[name=\"play-chunk\"]"]);
    let script = call(&document, "createElement", &["script"]);
    set(&script, "type", &"module".into());
    set(&script, "src", &call(&meta, "getAttribute", &["content"]));
    if let Ok(append) = get(&get(&document, "head"), "appendChild").dyn_into::<Function>() {
        let _ = append.call1(&get(&document, "head"), &script);
    }
    Box::new(Device)
}
