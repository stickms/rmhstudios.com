//! The referee (`mp/referee`): what decides a match. Pure: time comes from the inputs, chance from the checkpoint.

pub mod checkpoint;
pub mod manhunt;
pub mod pairing;
pub mod pending;
pub mod places;
#[allow(clippy::module_inception)]
pub mod referee;
pub mod royale;
pub mod score;
pub mod teams;

pub use checkpoint::*;
pub use referee::*;
