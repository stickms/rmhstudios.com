//! What is drawn on the canvas: every model, the sand, the sky and the camera.

mod build;
mod dust;
mod keelback;
mod models;
mod palette;
mod sand;
mod sky;
mod stage;

pub use palette::SAILS;
pub use sand::Bake;
pub use stage::{Between, Exhibit, Mine, Stage};
