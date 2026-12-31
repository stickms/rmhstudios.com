//! A backend that plays nothing and remembers what it was asked.

use std::collections::BTreeMap;

use source_client::audio::{AudioBackend, Listener, Load, Voice, VolumeGroup};

#[derive(Default)]
pub struct Fake {
    pub time: f64,
    /// Files still on their way, and files that do not exist.
    pub loading: Vec<String>,
    pub missing: Vec<String>,
    /// The voices playing, in the order they started.
    pub voices: BTreeMap<u32, (String, Voice)>,
    pub finished: Vec<u32>,
    pub listener: Listener,
    pub ducked: f64,
    next: u32,
}

impl Fake {
    pub fn new() -> Self {
        Fake { ducked: 1.0, ..Default::default() }
    }

    fn state(&self, file: &str) -> Load {
        if self.missing.iter().any(|f| f == file) {
            Load::Missing
        } else if self.loading.iter().any(|f| f == file) {
            Load::Loading
        } else {
            Load::Ready { seconds: 1.0 }
        }
    }
}

impl AudioBackend for Fake {
    fn now(&self) -> f64 {
        self.time
    }
    fn request(&mut self, file: &str) -> Load {
        self.state(file)
    }
    fn poll(&mut self, file: &str) -> Load {
        self.state(file)
    }
    fn play(&mut self, file: &str, voice: Voice) -> Option<u32> {
        self.next += 1;
        self.voices.insert(self.next, (file.to_owned(), voice));
        Some(self.next)
    }
    fn update(&mut self, id: u32, voice: Voice) {
        if let Some(v) = self.voices.get_mut(&id) {
            // What Web Audio keeps of the start: only level, filter and place move.
            (v.1.gain, v.1.lowpass, v.1.position) = (voice.gain, voice.lowpass, voice.position);
        }
    }
    fn stop(&mut self, id: u32) {
        self.voices.remove(&id);
    }
    fn ended(&mut self, into: &mut Vec<u32>) {
        for id in self.finished.drain(..) {
            self.voices.remove(&id);
            into.push(id);
        }
    }
    fn set_listener(&mut self, listener: Listener) {
        self.listener = listener;
    }
    fn set_volume(&mut self, _: VolumeGroup, _: f64) {}
    fn duck(&mut self, gain: f64) {
        self.ducked = gain;
    }
}
