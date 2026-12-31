//! `sim/items`: what equipped items change: the attribute hooks ([`attributes`]), the item schema and
//! loadouts ([`schema`]), the player state items need ([`effects`]) and what they do to a hit ([`rules`]).

pub mod attributes;
pub mod effects;
pub mod public;
pub mod rules;
pub mod schema;
