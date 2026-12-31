//! Neon Driftway (docs/rust-games.md): a first-person 3D road, alone or against others on the site's hub. The road is
//! drawn by `scene`, which stands on `games/gl`.

pub mod engine;
#[cfg(feature = "scene")]
mod scene;
pub mod ui;

pub use ui::Driftway;

kit::page!(Driftway);
