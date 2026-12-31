//! The game_sounds entries the stock game plays and the surface properties' sounds (data/sounds.ts). The tables are
//! in `sounds_data.rs`, which `scripts/web-rs/sound-tables.ts` writes from the TypeScript.

pub use super::sounds_data::{SOUNDS, SURFACE_SOUNDS};

/// A number, or a range picked from uniformly per play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundRange {
    One(f64),
    Between(f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundScript {
    pub name: &'static str,
    /// CHAN_*.
    pub channel: i32,
    /// 0..1.
    pub volume: SoundRange,
    /// Percent.
    pub pitch: SoundRange,
    /// dB.
    pub soundlevel: SoundRange,
    /// Relative to `sound/`; one is chosen at random per play.
    pub waves: &'static [&'static str],
    /// The game_sounds file the entry came from.
    pub source: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSounds {
    pub step_left: Option<&'static str>,
    pub step_right: Option<&'static str>,
    pub bullet_impact: Option<&'static str>,
    pub impact_hard: Option<&'static str>,
    pub impact_soft: Option<&'static str>,
    /// gamematerial (CHAR_TEX_*), a letter or number.
    pub game_material: &'static str,
}

/// Looks a sound entry up as the engine does: names are case-insensitive.
pub fn find_sound(name: &str) -> Option<&'static SoundScript> {
    SOUNDS
        .iter()
        .find(|s| s.name == name)
        .or_else(|| SOUNDS.iter().rev().find(|s| s.name.to_lowercase() == name.to_lowercase()))
}

/// The sounds of a surface by its lowercase name.
pub fn surface_sounds(name: &str) -> Option<&'static SurfaceSounds> {
    SURFACE_SOUNDS.iter().find(|(n, _)| *n == name).map(|(_, s)| s)
}
