//! What the comparisons that build scenes share with `compare/files.ts`.
#![allow(dead_code)]

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::{Value, json};
use tf2_hud::cond::PC;
use tf2_hud::layout::Screen;
use tf2_hud::scene::Scene;
use tf2_hud::scheme::Scheme;

use crate::common::base;

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}
pub fn num(value: &Value) -> f64 {
    value.as_f64().unwrap()
}
pub fn yes(value: &Value) -> bool {
    value.as_bool().unwrap()
}
pub fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}
pub fn pairs(value: &Value) -> impl Iterator<Item = (&str, &str)> {
    value.as_object().into_iter().flatten().map(|(key, value)| (key.as_str(), text(value)))
}
pub fn words(value: &Value) -> HashMap<String, String> {
    pairs(value).map(|(key, says)| (key.to_owned(), says.to_owned())).collect()
}
pub fn screen(value: &Value) -> Screen {
    Screen { w: num(&value["w"]), h: num(&value["h"]) }
}

/// The game's own files, each read from the disk once.
pub fn file(path: &str) -> Option<&'static str> {
    thread_local!(static HAD: RefCell<HashMap<String, Option<&'static str>>> = RefCell::default());
    HAD.with_borrow_mut(|had| {
        *had.entry(path.to_owned()).or_insert_with(|| base(path).map(|text| &*Box::leak(text.into_boxed_str())))
    })
}

/// The files a case has of its own, and then the game's.
pub fn read<'a>(files: &'a Value, path: &str) -> Option<Cow<'a, str>> {
    match files.get(path) {
        Some(own) => own.as_str(),
        None => file(path),
    }
    .map(Cow::Borrowed)
}

pub fn scheme() -> &'static Scheme {
    thread_local!(static HAD: &'static Scheme = Box::leak(Box::new(Scheme::read(file("resource/clientscheme.res").unwrap(), PC))));
    HAD.with(|scheme| *scheme)
}

pub fn plain(scene: &Scene, places: impl serde::Serialize) -> Value {
    let mut scene = json!(scene);
    for node in scene["nodes"].as_array_mut().unwrap() {
        node.as_object_mut().unwrap().remove("source");
    }
    scene["places"] = json!(places);
    scene
}
