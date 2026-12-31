//! Slice It!'s chart editor. `engine` is the play crate's rules (compiled here again, not depended on), `editor` the
//! editor's own logic (`features/slice-it/engine/editor/`) and `ui` the screen.

// The analyser's files are in `engine` and again in `editor::analysis`, where the generator can reach them.
#![allow(clippy::duplicate_mod)]

pub mod editor;
#[path = "../../slice-it/src/engine/mod.rs"]
pub mod engine;
pub mod ui;
kit::page!(ui::Editor);
