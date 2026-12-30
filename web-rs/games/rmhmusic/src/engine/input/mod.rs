//! Ported from the folder of the same name under `lib/rmhmusic/`: the rules of every way of playing. `hub.ts`,
//! `fan-out.ts` and `screen.ts` have no counterpart: the device (`crate::device`) is the one hub, has one listener, and
//! the page's keys are `Command::Press` and `Release`.

pub mod away_watch;
pub mod chord_window;
pub mod echo_window;
pub mod event_time;
pub mod events;
pub mod key_repeat;
pub mod keyboard_map;
pub mod lifecycle;
pub mod mic_auto;
pub mod mic_gain;
pub mod mic_segmenter;
pub mod midi_parse;
pub mod pad_guard;
