//! RMH Music, the piano, guitar and singing programme. `engine` has the rules (no page in them), `device` the
//! microphone, MIDI, keyboard and sound of the browser, `ui` the screens. The React version (`lib/rmhmusic/`,
//! `components/rmhmusic/`) has the same rules and the same words, and answers every address this one does not list in
//! `page.json`, and all of them when Rust is turned off.

pub mod device;
pub mod engine;
pub mod ui;

kit::page!(ui::App);
