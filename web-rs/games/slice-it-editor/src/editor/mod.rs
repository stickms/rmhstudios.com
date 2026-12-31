//! The editor's logic (`features/slice-it/engine/editor/`), function for function, with nothing of a page in it: the
//! document and its undo stack, what each edit does, the linter, the generator, a playtest and the API's requests.
//! `tests/editor.rs` holds it to what the TypeScript did (`trace.ts`).

pub mod analysis;
pub mod api_client;
pub mod api_schemas;
pub mod artefacts;
pub mod chart_lint;
pub mod clipboard;
pub mod commands;
pub mod generate;
pub mod lint;
pub mod lint_runner;
pub mod nesting;
pub mod overview;
pub mod playtest;
pub mod restore;
pub mod snap;
pub mod store;
pub mod sv;
pub mod types;
pub mod uuid;
