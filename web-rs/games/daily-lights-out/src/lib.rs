//! The daily Lights Out: a board of lights to put out. `engine` has the shapes and the rules (`lib/lights-out/`),
//! `ui` the page (`components/lights-out/LightsOutGame.tsx`).

pub mod engine;
pub mod ui;

kit::page!(ui::LightsOut);
