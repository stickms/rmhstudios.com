//! Altair: a survivors game. `engine` has the rules (a port of `features/altair/engine`), `render` draws the world on
//! the canvas, `ui` has the screens.

// The engine's functions keep the TypeScript's arguments.
#![allow(clippy::too_many_arguments)]

pub mod engine;
pub mod render;
pub mod ui;

kit::page!(ui::Altair);
