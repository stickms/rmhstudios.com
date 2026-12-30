//! The sound, in the Web Audio API, as Tone.js made it (`lib/studio/engine/`, `RMHDrums.ts`): [`plan`] says what is
//! heard and when (and is tested natively), the rest builds the nodes.

pub mod plan;

#[cfg(target_arch = "wasm32")]
pub(crate) mod live;
#[cfg(target_arch = "wasm32")]
pub(crate) mod voices;
