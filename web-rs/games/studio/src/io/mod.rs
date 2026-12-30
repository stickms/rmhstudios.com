//! The browser side: what the app's [`Cmd`]s do there. Natively nothing runs (a headless test hears nothing).

use std::rc::Rc;

use crate::engine::app::{Cmd, Event};

#[cfg(target_arch = "wasm32")]
mod db;
#[cfg(target_arch = "wasm32")]
mod host;
#[cfg(target_arch = "wasm32")]
mod socket;

#[cfg(target_arch = "wasm32")]
pub use host::run;

/// Carries the commands out, and keeps `send` for what the browser says later.
#[cfg(not(target_arch = "wasm32"))]
pub fn run(_cmds: Vec<Cmd>, _send: Rc<dyn Fn(Event)>) {}
