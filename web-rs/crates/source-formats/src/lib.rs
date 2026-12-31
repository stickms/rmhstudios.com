//! Valve file formats (lib/tf2-game/formats), the data types they give, and the math every `source-*` crate shares.
//! Nothing here needs a browser. See docs/rust-source.md.

pub mod binary;
pub mod bsp;
pub mod displacement;
pub mod fs;
pub mod keyvalues;
pub mod lzma;
pub mod math;
pub mod mdl;
pub mod model;
pub mod phy;
pub mod vmt;
pub mod vpk;
pub mod vtf;
pub mod zip;

pub use math::{QAngle, Vec3};
