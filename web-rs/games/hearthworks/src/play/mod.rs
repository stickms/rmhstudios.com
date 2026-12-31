//! What stands between the screens and the rules, with no page in it: the store, the tools, the input, the avatar and
//! the camera (`store.ts`, `tools.ts`, `city-input.ts`, `combat-input.ts`, `runtime.ts`, `avatar/`, `camera.ts`,
//! `ui/scene/CameraRig.tsx`). `tests/play.rs` holds its sums to the TypeScript's.

pub mod avatar;
pub mod camera;
pub mod city_input;
pub mod combat_input;
pub mod rig;
pub mod runtime;
pub mod store;
pub mod tools;
