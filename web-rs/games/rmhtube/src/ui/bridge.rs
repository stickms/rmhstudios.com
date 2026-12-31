//! The page's own side of the room (`shim/room.ts`): the players of others, and what only the browser can say. All
//! of it is one call by name with texts, so a test gives the answers itself.

#[cfg(target_arch = "wasm32")]
pub fn call(name: &str, args: &[&str]) -> String {
    use js_sys::{Array, Function, Reflect, global};
    let Ok(shim) = Reflect::get(&global(), &"rmhTube".into()) else { return String::new() };
    let Ok(function) = Reflect::get(&shim, &name.into()) else { return String::new() };
    let Ok(function) = function.dyn_into::<Function>() else { return String::new() };
    let list = Array::new();
    for arg in args {
        list.push(&(*arg).into());
    }
    function.apply(&shim, &list).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
use kit::browser::wasm_bindgen::JsCast;

#[cfg(not(target_arch = "wasm32"))]
pub mod fake {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    thread_local! {
        /// Every call, with its arguments joined by `|`.
        pub static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// What a call by this name answers.
        pub static ANSWERS: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
    }

    pub fn answer(name: &str, with: &str) {
        ANSWERS.with_borrow_mut(|a| a.insert(name.into(), with.into()));
    }

    pub fn calls() -> Vec<String> {
        CALLS.take()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn call(name: &str, args: &[&str]) -> String {
    let line = [&[name], args].concat().join("|");
    fake::CALLS.with_borrow_mut(|c| c.push(line));
    fake::ANSWERS.with_borrow(|a| a.get(name).cloned().unwrap_or_default())
}

/// The language's own list of names, "a, b, and c".
pub fn list(names: &[String]) -> String {
    let written = kit::json::write(names).unwrap_or_default();
    let answer = call("list", &[&written]);
    if answer.is_empty() { names.join(", ") } else { answer }
}
