//! The 3D stage of the TF2 loadout previewer: a class with what it wears and does, or one item, in the light of a
//! studio, turned with a finger, the mouse or the keys.
//!
//! [`Stage`] says what is to be seen and is plain data. [`World`] makes it from the site's files and moves it, and needs
//! no browser. In a browser a `Viewer` holds one canvas and draws its world there; a page may have several.
//!
//! ```ignore
//! let mut viewer = Viewer::new(canvas);
//! viewer.set(&Stage::player(&ids, &anims, class, &worn, None, None).unwrap());
//! // In each frame of the page:
//! let more = viewer.draw(now, still);
//! for event in viewer.events() { … }
//! ```

mod dress;
mod effect;
mod light;
mod model;
mod orbit;
mod paint;
mod space;
mod stage;
mod world;

#[cfg(target_arch = "wasm32")]
mod browser;

#[cfg(target_arch = "wasm32")]
pub use browser::{Viewer, show, supported};
pub use orbit::{Orbit, Press};
pub use stage::{Item, Part, Player, Show, Stage};
pub use world::{Event, World};
