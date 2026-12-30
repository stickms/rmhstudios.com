//! The sound, in the Web Audio API, as Tone.js made it (`lib/studio/engine/`, `RMHDrums.ts`): [`plan`] says what is
//! heard and when (and is tested natively), the rest builds the nodes.

pub mod plan;

#[cfg(target_arch = "wasm32")]
pub(crate) mod live;
#[cfg(target_arch = "wasm32")]
pub(crate) mod render;
#[cfg(target_arch = "wasm32")]
pub(crate) mod voices;

/// `crypto.randomUUID()`; None outside a secure context.
#[cfg(target_arch = "wasm32")]
pub(crate) fn random_uuid() -> Option<String> {
    web_sys::window()?.crypto().ok().map(|crypto| crypto.random_uuid())
}
