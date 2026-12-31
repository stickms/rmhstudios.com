//! The rules: `lib/versecraft` but its server half, and the rules the React screens have in them. Nothing here knows of
//! a page. [`store::Store::after`] is the one door; `tests/traces.rs` holds it to the TypeScript.

pub mod data;
pub mod generate;
pub mod json;
pub mod persistence;
pub mod progress;
pub mod rng;
pub mod rules;
pub mod scoring;
pub mod seed_gallery;
pub mod sprites;
pub mod store;
pub mod tables;
pub mod types;
pub mod words;
