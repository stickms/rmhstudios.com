//! Sound (lib/tf2-game/audio): the mixer decides [`Voice`]s after the engine's rules (scripts, attenuation, channels,
//! soundscapes, captions) and an [`AudioBackend`] plays them. Everything but `web` builds and tests natively.

pub mod attenuation;
pub mod buffer_cache;
pub mod captions;
pub mod channels;
pub mod crc32;
pub mod engine;
pub mod index;
pub mod loops;
pub mod scene_image;
pub mod sounds;
mod sounds_data;
pub mod soundscapes;
#[cfg(target_arch = "wasm32")]
pub mod web;

use source_sim::Vec3;

pub use channels::{SoundGroup, VolumeGroup};

/// One playing sound as the mixer wants it now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    /// Volume times distance gain times occlusion.
    pub gain: f64,
    /// Where it is for the panner, in Web Audio's axes and metres ([`engine::to_audio_space`]); `None` is not
    /// spatialised.
    pub position: Option<Vec3>,
    /// Cut of the low-pass in the path of a spatialised sound, Hz.
    pub lowpass: f64,
    /// 1 is as recorded.
    pub rate: f64,
    pub looped: bool,
    /// The loop region in seconds, for a file that has one; no end loops to the end.
    pub loop_region: Option<(f64, Option<f64>)>,
    /// Seconds before it starts.
    pub delay: f64,
    pub group: SoundGroup,
}

/// The camera in Web Audio's axes (x, y up, z), the position in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Listener {
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
}

/// Whether a file can be played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    /// Decoded, and this long.
    Ready {
        seconds: f64,
    },
    Loading,
    /// It does not exist, or fetching or decoding it failed.
    Missing,
}

/// What plays the mixer's voices. Files are named by their content hash. The backend keeps the decoded files under
/// its budget ([`buffer_cache::BufferCache`]) and pins the ones that play.
pub trait AudioBackend {
    /// The audio clock, seconds.
    fn now(&self) -> f64;
    /// A new sound wants `file`: fetches and decodes it if it is not there, trying again after a failure.
    fn request(&mut self, file: &str) -> Load;
    /// Where the load of a file asked for before stands.
    fn poll(&mut self, file: &str) -> Load;
    /// Starts the decoded file; `None` if it cannot.
    fn play(&mut self, file: &str, voice: Voice) -> Option<u32>;
    /// Gain, low-pass and position have changed.
    fn update(&mut self, id: u32, voice: Voice);
    fn stop(&mut self, id: u32);
    /// The voices that reached their end by themselves since the last call.
    fn ended(&mut self, into: &mut Vec<u32>);
    fn set_listener(&mut self, listener: Listener);
    /// A volume group's level, 0 to 1.
    fn set_volume(&mut self, group: VolumeGroup, volume: f64);
    /// The level of the effects group while someone speaks (1 when nobody does).
    fn duck(&mut self, gain: f64);
    /// A backend that fetches nothing: the sound files it has not yet asked for, named from the game's asset folder.
    /// Call it each frame.
    fn wanted(&mut self) -> Vec<String> {
        Vec::new()
    }
    /// The bytes of a file it wanted, `None` when it could not be had; false for one that is not its own.
    fn give(&mut self, _path: &str, _bytes: Option<&[u8]>) -> bool {
        false
    }
    /// Bytes of decoded audio held, and how many files.
    fn cache_use(&self) -> (usize, usize) {
        (0, 0)
    }
}
