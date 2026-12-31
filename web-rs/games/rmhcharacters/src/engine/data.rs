//! The rules data, compiled in (`tables.ts` writes it, `build.rs` turns it into Rust).

#![allow(clippy::all)]

use kit::data::{List, Text};

use super::tables::*;

pub static DND5E: Dnd5eData = kit::table!("dnd5e");
pub static PF2E: Pf2eData = kit::table!("pf2e");

pub fn dnd5e() -> &'static Dnd5eData {
    &DND5E
}

pub fn pf2e() -> &'static Pf2eData {
    &PF2E
}
