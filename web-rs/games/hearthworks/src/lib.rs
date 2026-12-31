//! Hearthworks: a small town on an island. `engine` has the rules and the save format, `play` what stands between them
//! and a player (the store, the tools, the walking, the camera), `scene` the town in three dimensions on `gl`, `ui` the
//! screens. Playing together, members' saves in their account, the skinned models, the wardrobe's turntable and the
//! thumb stick are not in Rust, so the game has no `page.json` and the React version (`features/hearthworks/`) answers.

pub mod engine;
pub mod play;
pub mod scene;
pub mod ui;

kit::page!(ui::Town);
