//! What a tick produces that is not entity state (sim/events.ts): sounds, effects, the kill feed. Renderer, sound and
//! HUD read these. The sound and effect events are whole; the game adds the fields of the others as it is written.

use source_formats::math::{QAngle, Vec3};

/// Who gets an event; all `None` is everyone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Recipients {
    pub to: Option<i32>,
    pub not_to: Option<i32>,
    pub team: Option<i32>,
}

// Sound channels (CHAN_*).
pub const CHAN_AUTO: i32 = 0;
pub const CHAN_WEAPON: i32 = 1;
pub const CHAN_VOICE: i32 = 2;
pub const CHAN_ITEM: i32 = 3;
pub const CHAN_BODY: i32 = 4;
pub const CHAN_STATIC: i32 = 6;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundEvent {
    pub recipients: Recipients,
    /// A game_sounds entry ("Weapon_RocketLauncher.Single") or a raw path.
    pub name: String,
    /// The entity the sound follows; 0 for none.
    pub entity: i32,
    pub pos: Option<Vec3>,
    pub volume: Option<f64>,
    pub pitch: Option<f64>,
    pub channel: i32,
    pub stop: bool,
    pub soundlevel: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EffectKind {
    #[default]
    Particle,
    Tracer,
    Explosion,
    Impact,
    Blood,
    Decal,
    MuzzleFlash,
    Ragdoll,
    Gibs,
    CritText,
    Beam,
    /// `value` amplitude; `force` is frequency, duration, radius.
    Shake,
    Spark,
    /// `value` duration, `normal` the colour, `angles.x` the hold.
    Fade,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectEvent {
    pub recipients: Recipients,
    pub kind: EffectKind,
    /// The particle system, for `Particle`.
    pub system: Option<String>,
    pub pos: Vec3,
    pub normal: Option<Vec3>,
    pub start: Option<Vec3>,
    pub end: Option<Vec3>,
    pub angles: Option<QAngle>,
    pub entity: Option<i32>,
    pub attachment: Option<String>,
    pub team: Option<i32>,
    pub value: Option<f64>,
    pub material: Option<String>,
    pub force: Option<Vec3>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SimEvent {
    Sound(SoundEvent),
    Effect(EffectEvent),
}
