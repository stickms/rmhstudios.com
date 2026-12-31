//! `live-input.ts` (the parsing) and `live-store.ts` (what the screen shows of the keyboard connection).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveNote {
    pub on: bool,
    pub pitch: u8,
    pub velocity: u8,
    /// 0 to 15; every channel is recorded.
    pub channel: u8,
}

/// Raw MIDI bytes as note events. `running` carries the running status between calls for one input.
pub fn parse_midi_messages(data: &[u8], running: &mut u8) -> Vec<LiveNote> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let byte = data[i];
        let status = if byte & 0x80 != 0 {
            if byte >= 0xf8 {
                i += 1;
                continue;
            }
            if byte >= 0xf0 {
                *running = 0;
                i += 1;
                while i < data.len() && data[i] & 0x80 == 0 {
                    i += 1;
                }
                continue;
            }
            *running = byte;
            i += 1;
            byte
        } else if *running == 0 {
            i += 1;
            continue;
        } else {
            *running
        };
        let kind = status & 0xf0;
        let channel = status & 0x0f;
        let length = if kind == 0xc0 || kind == 0xd0 { 1 } else { 2 };
        if i + length > data.len() {
            break;
        }
        let pitch = data[i] & 0x7f;
        let velocity = if length == 2 { data[i + 1] & 0x7f } else { 0 };
        i += length;
        if kind == 0x90 {
            out.push(LiveNote { on: velocity != 0, pitch, velocity, channel });
        } else if kind == 0x80 {
            out.push(LiveNote { on: false, pitch, velocity, channel });
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MidiStatus {
    #[default]
    Off,
    Requesting,
    Ready,
    Denied,
    Unsupported,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MidiInput {
    pub id: String,
    pub name: String,
}

/// The member's MIDI keyboard. Nothing runs until `App::enable_midi`.
#[derive(Clone, Debug, Default)]
pub struct LiveMidi {
    pub status: MidiStatus,
    pub inputs: Vec<MidiInput>,
}
