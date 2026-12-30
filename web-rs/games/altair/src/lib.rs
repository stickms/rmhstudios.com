//! Altair: a survivors game. `engine` has the rules (a port of `features/altair/engine`), `render` draws the world on
//! the canvas, `ui` has the screens. No `page.json` yet, so React serves the game.

// The foundation is stubs; the allows go when the parts are written.
#![allow(dead_code, unused_variables, unused_imports, clippy::too_many_arguments)]

pub mod engine;
pub mod render;
pub mod ui;

kit::page!(ui::Altair);
