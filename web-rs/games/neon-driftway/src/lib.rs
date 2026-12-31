//! Neon Driftway (docs/rust-games.md): a first-person 3D road, alone or against others on the site's hub.
//!
//! The road itself is drawn by `scene`, which stands on `games/gl`. That crate is not in this tree yet, so the module is
//! behind the `scene` feature, the game has no `page.json`, and React keeps the page. When `games/gl` is here:
//!
//! 1. `Cargo.toml`: `gl = { path = "../gl", optional = true }`, `scene = ["dep:gl"]`, and turn the feature on by default.
//! 2. `ui`: give `Game::sharpness` the renderer's `quality.scale`, where the kit has it.
//! 3. Write `page.json` and `e2e.mjs`, and look at it beside React's in both browsers.

pub mod engine;
#[cfg(feature = "scene")]
mod scene;
pub mod ui;

pub use ui::Driftway;

kit::page!(Driftway);
