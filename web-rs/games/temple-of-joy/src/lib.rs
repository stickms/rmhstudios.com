//! Temple of Joy: an idle temple. `engine` has the rules, `lane` the bowling alley, `ui` the screens. The React version
//! (`components/temple-of-joy/`, `lib/temple-of-joy/`) has the same rules, words and saves, and answers when Rust is
//! turned off.

pub mod engine;
pub mod lane;
pub mod ui;

kit::page!(ui::Temple);
