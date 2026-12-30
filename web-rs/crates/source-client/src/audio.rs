//! Sound (lib/tf2-game/audio). The mixing rules (scripts, attenuation, channels, soundscapes) are to be written here
//! and stay testable; a backend over Web Audio plays what they decide.

/// One playing sound as the mixer wants it now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    pub gain: f32,
    /// -1 left to 1 right.
    pub pan: f32,
    /// 1 is as recorded.
    pub rate: f32,
    pub looped: bool,
}

pub trait AudioBackend {
    /// Starts the decoded file `path`; `None` if it is not loaded.
    fn play(&mut self, path: &str, voice: Voice) -> Option<u32>;
    fn update(&mut self, id: u32, voice: Voice);
    fn stop(&mut self, id: u32);
}
