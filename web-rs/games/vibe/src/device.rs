//! The way to `js/host.ts`, which runs before this (`window.rmhVibe`).

use js_sys::{Function, Reflect};
use kit::Live;
use kit::cx::Line;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

struct Host(Option<Function>);

impl Line for Host {
    fn emit(&self, name: &str, data: &str) {
        if let Some(command) = &self.0 {
            let _ = command.call2(&JsValue::NULL, &name.into(), &data.into());
        }
    }
    fn leave(&self) {}
}

pub fn open(hear: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    let connect = || -> Option<Function> {
        let host = Reflect::get(&js_sys::global(), &"rmhVibe".into()).ok()?;
        let connect: Function = Reflect::get(&host, &"connect".into()).ok()?.dyn_into().ok()?;
        // It lives as long as the page.
        let told = Closure::<dyn Fn(String, String)>::new(move |name, data| hear(Live::Event(name, data)));
        connect.call1(&host, &told.into_js_value()).ok()?.dyn_into().ok()
    };
    Box::new(Host(connect()))
}
