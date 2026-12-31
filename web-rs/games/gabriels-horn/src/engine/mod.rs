//! What the page knows of the rules: what a card does, the house rules a table may set, and the figures of the table
//! read. It is the TypeScript engine (`features/gabriels-horn/engine/`) step for step; `tests/traces.rs` holds the two
//! together. The dice, the deck in play and the bots are the hub's alone.

pub mod data;
pub mod deck;
pub mod play;
pub mod protocol;
pub mod rules;
pub mod table_read;
pub mod tables;
