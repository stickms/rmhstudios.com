//! The game's own particle effects: a bundle of its systems and materials ([`bundle`]), played ([`sim`]) by the
//! operators the game has ([`acts`]), held to a player's model ([`stage`]) and made into what is drawn ([`draw`]).
//!
//! The simulation is in the game's own units with Z up; only [`stage`] and [`draw`] know the scene, which is glTF's,
//! metres and Y up. A system plays the same for the same id and the same steps.

pub mod acts;
pub mod bundle;
pub mod draw;
pub mod sheet;
pub mod sim;
pub mod stage;

pub use bundle::{Bundle, Manifest};
pub use draw::{Eye, Layer};
pub use sim::{ControlPoint, Simulation};
pub use stage::{Anchor, Nothing, Stage};

use crate::math::{Quat, V3, quat, v3};

/// Metres in one of the game's units, as the converter has it.
pub const SOURCE_UNIT: f64 = 0.01905;

/// The turn from the scene's axes to the game's.
const TO_SOURCE: Quat = quat(0.5, 0.5, 0.5, 0.5);

/// The game's axes as the scene has them, the length left as it is.
pub fn to_gl(p: V3) -> V3 {
    v3(p.y, p.z, p.x)
}
pub fn source_to_gl(p: V3) -> V3 {
    to_gl(p) * SOURCE_UNIT
}
pub fn gl_to_source(p: V3) -> V3 {
    let part = |v: f64| v / SOURCE_UNIT;
    v3(part(p.z), part(p.x), part(p.y))
}
