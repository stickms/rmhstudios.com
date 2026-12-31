//! RMHCharacters' rules in Rust, function for function with `features/rmhcharacters/engine/`. No page in here.
//!
//! The public API (the TypeScript's names in snake case; the rules data is compiled in, so no `data` argument):
//!
//! - [`types`]: `Character` (`Dnd5e`/`Pf2e`), `Dnd5eCharacter`, `Pf2eCharacter`, `CharacterBase`, `Ability`, `Dict`,
//!   `Scores`, `Env` (clock and dice, which the caller supplies), and the rules-data shapes (`Dnd5eData`, ...).
//! - [`data`]: `data::dnd5e()`, `data::pf2e()`. [`value`]: `Value`, any JSON.
//! - [`dnd5e`] (`d5.` in TS), [`pf2e`] (`p2.`), [`rest`], [`factory`], [`recommend`], [`pending`].
//! - [`dice`], [`rolls`], [`roll_log`], [`summary`] (`advisor_sheet`, `system_label`).
//! - [`store`] (the roster's state), [`advisor`] (the conversations), [`party`] (what the party endpoints answer, table
//!   rolls, limits), [`party_summary`], [`conditions`].
//! - [`formats`]: `export_character`, `roster_bundle`, `import_text`, `dedupe_ids`, `slug`, `match_by_name`.

pub mod tables;
pub mod value;

pub mod advisor;
pub mod conditions;
pub mod data;
pub mod dice;
pub mod dnd5e;
pub mod factory;
pub mod formats;
pub mod party;
pub mod party_summary;
pub mod pending;
pub mod pf2e;
pub mod recommend;
pub mod rest;
pub mod roll_log;
pub mod rolls;
pub mod store;
pub mod summary;
pub mod types;
