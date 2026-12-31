//! Hearthworks: a small town on an island. `engine` has the rules and the save format, `play` what stands between them
//! and a player (the store, the tools, the walking, the camera), `ui` the screens. The 3D scene, playing together and
//! members' saves in their account are not in Rust, so the game has no `page.json` and the React version
//! (`features/hearthworks/`) answers.

pub mod engine;
pub mod play;
pub mod scene;
pub mod ui;

kit::page!(ui::Town);
