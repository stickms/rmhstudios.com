//! `lib/studio/midi/`: Standard MIDI Files and live input.

mod convert;
mod input;
mod smf;

pub use convert::*;
pub use input::*;
pub use smf::*;
