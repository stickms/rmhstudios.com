//! Slice It!: a rhythm game on songs its players upload. `engine` has the rules, `ui` the screens. The React version
//! (`features/slice-it/`) has the same rules and the same words, and answers when Rust is turned off, and for what is
//! not here: the chart editor, the artist and player pages.

pub mod engine;
pub mod ui;
kit::page!(ui::SliceIt);
