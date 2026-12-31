//! The browser side: what the app's [`Cmd`]s do there. Natively nothing runs (a headless test hears nothing).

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
pub fn run(_cmds: Vec<crate::engine::app::Cmd>, _send: std::rc::Rc<dyn Fn(crate::engine::app::Event)>) {}
