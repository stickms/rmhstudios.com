//! Laundry Sort: soft cloth falls into a room, and each piece belongs in the bin of its wash; alone against the clock,
//! or against others on the same laundry. `engine` has the cloth and the rules, `ui` the screens and the room. The
//! React version (`features/laundry-sort/`) has the same rules and the same words, and answers when Rust is turned off.

pub mod engine;
pub mod ui;

kit::page!(ui::Laundry);
