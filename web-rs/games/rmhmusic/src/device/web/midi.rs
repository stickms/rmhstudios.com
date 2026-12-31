//! Web MIDI (`input/midi.ts`): every keyboard plugged in, also later. No system-exclusive, which keeps the permission
//! question light.

use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{MidiAccess, MidiInput, MidiMessageEvent, MidiOptions};

use super::super::{Event, Failure, Source};
use super::Dev;
use super::dom::{self, Listener};
use crate::engine::input::event_time::event_time;
use crate::engine::input::events::NoteEvent;
use crate::engine::input::midi_parse::parse_midi_message;

pub struct Midi {
    access: MidiAccess,
    on_message: Closure<dyn FnMut(MidiMessageEvent)>,
    bound: Vec<MidiInput>,
    /// Notes down, so that stopping can let them go.
    held: Vec<i32>,
    _state: Listener,
}

impl Drop for Midi {
    fn drop(&mut self) {
        for input in &self.bound {
            input.set_onmidimessage(None);
        }
    }
}

fn inputs(access: &MidiAccess) -> Vec<MidiInput> {
    let mut found = Vec::new();
    // A `MIDIInputMap` is read as the `Map` it behaves like.
    access.inputs().unchecked_into::<js_sys::Map>().for_each(&mut |input, _| {
        if dom::get(&input, "state").as_string().as_deref() != Some("disconnected") {
            found.push(input.unchecked_into());
        }
    });
    found
}

impl Dev {
    pub fn open_midi(self: &Rc<Self>, run: u32) {
        let navigator = dom::window().navigator();
        if dom::get(&navigator, "requestMIDIAccess").is_undefined() {
            return self.answered(Source::Midi, run, Err(Failure::Unsupported));
        }
        let options = MidiOptions::new();
        options.set_sysex(false);
        let Ok(asked) = navigator.request_midi_access_with_options(&options) else {
            return self.answered(Source::Midi, run, Err(Failure::Unsupported));
        };
        let dev = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let access: MidiAccess = match JsFuture::from(asked).await {
                Ok(access) => access.unchecked_into(),
                Err(error) => {
                    let denied = matches!(
                        dom::get(&error, "name").as_string().as_deref(),
                        Some("NotAllowedError" | "SecurityError")
                    );
                    let why = if denied { Failure::Denied } else { Failure::Broken };
                    return dev.answered(Source::Midi, run, Err(why));
                }
            };
            // A stop arrived while the question was open: bind nothing.
            if dev.wanted(Source::Midi, run) {
                dev.bind_midi(access);
            }
            dev.answered(Source::Midi, run, Ok(()));
        });
    }

    fn bind_midi(self: &Rc<Self>, access: MidiAccess) {
        let me = self.me.clone();
        let on_message = Closure::<dyn FnMut(MidiMessageEvent)>::new(move |e: MidiMessageEvent| {
            let (Some(dev), Ok(data)) = (me.upgrade(), e.data()) else { return };
            let Some(note) = parse_midi_message(&data, event_time(e.time_stamp(), dom::now())) else { return };
            if let Some(midi) = dev.midi.borrow_mut().as_mut() {
                midi.held.retain(|&m| m != note.midi);
                if note.on {
                    midi.held.push(note.midi);
                }
            }
            dev.note(note);
        });
        let me = self.me.clone();
        let state = Listener::new(&access, "statechange", move |_| {
            if let Some(dev) = me.upgrade() {
                dev.plugged();
            }
        });
        *self.midi.borrow_mut() = Some(Midi { access, on_message, bound: Vec::new(), held: Vec::new(), _state: state });
        self.plugged();
    }

    /// Points every input there is at the handler, lets go of the vanished, and says their names.
    fn plugged(&self) {
        let names = {
            let mut midi = self.midi.borrow_mut();
            let Some(midi) = midi.as_mut() else { return };
            let current = inputs(&midi.access);
            for input in &midi.bound {
                if !current.iter().any(|c| c.id() == input.id()) {
                    input.set_onmidimessage(None);
                }
            }
            for input in &current {
                input.set_onmidimessage(Some(midi.on_message.as_ref().unchecked_ref()));
            }
            midi.bound = current;
            midi.bound.iter().map(|i| i.name().unwrap_or_else(|| "MIDI device".to_owned())).collect()
        };
        self.say(Event::Midi(names));
    }

    pub fn close_midi(&self) {
        let Some(mut midi) = self.midi.borrow_mut().take() else { return };
        let time = dom::now();
        for note in std::mem::take(&mut midi.held) {
            self.note(NoteEvent { on: false, midi: note, velocity: 0.0, time, source: Source::Midi, cents: None });
        }
        self.say(Event::Midi(Vec::new()));
    }
}
