//! `world/events.ts`: what the simulation tells its host each tick (`SpWorld::drain_events`): sounds,
//! captions, HUD effects, level changes, saves and reloads, visual effects.

use crate::level::transition::TransitionData;
use source_formats::math::Vec3;

/// RGBA, 0 to 255.
pub type Color4 = [f64; 4];

/// `None` is a field the TypeScript leaves undefined: the host's own default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundEvent {
    /// A sound script's name or a raw "path.wav".
    pub name: String,
    pub entity: Option<i32>,
    pub pos: Option<Vec3>,
    pub volume: Option<f64>,
    pub pitch: Option<f64>,
    /// The host keeps it playing until a matching stop.
    pub looped: Option<bool>,
    /// Stops a playing sound of this name on this entity.
    pub stop: Option<bool>,
    /// Audible radius in units.
    pub radius: Option<f64>,
    /// Seconds.
    pub fade: Option<f64>,
    /// The volume of a sound that plays (0 to 10, as ambient_generic's Volume input).
    pub set_volume: Option<f64>,
}

/// An `effect` event's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Spark,
    Impact,
    PhysExplosion,
    Splash,
    Dissolve,
    PortalOpen,
    PortalFizzle,
    PortalFail,
    EnergyBallBounce,
    EnergyBallExplode,
    Break,
}

impl EffectKind {
    pub fn id(self) -> &'static str {
        match self {
            EffectKind::Spark => "spark",
            EffectKind::Impact => "impact",
            EffectKind::PhysExplosion => "physexplosion",
            EffectKind::Splash => "splash",
            EffectKind::Dissolve => "dissolve",
            EffectKind::PortalOpen => "portal_open",
            EffectKind::PortalFizzle => "portal_fizzle",
            EffectKind::PortalFail => "portal_fail",
            EffectKind::EnergyBallBounce => "energy_ball_bounce",
            EffectKind::EnergyBallExplode => "energy_ball_explode",
            EffectKind::Break => "break",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreditsMode {
    Logo,
    Roll,
    Outro,
}

impl CreditsMode {
    pub fn id(self) -> &'static str {
        match self {
            CreditsMode::Logo => "logo",
            CreditsMode::Roll => "roll",
            CreditsMode::Outro => "outro",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameTextEvent {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub color: Color4,
    pub color2: Color4,
    pub effect: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    pub hold: f64,
    pub fx_time: f64,
    pub channel: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpEvent {
    Sound(SoundEvent),
    Caption { token: String, text: String, duration: f64, entity: Option<i32> },
    Fade { color: Color4, duration: f64, hold: f64, fade_in: bool, modulate: bool, stay_out: bool },
    Shake { pos: Vec3, amplitude: f64, frequency: f64, duration: f64, radius: f64, stop: bool, global: bool },
    Message { message: String, entity: i32 },
    GameText(Box<GameTextEvent>),
    HudHint { message: String, show: bool },
    ChangeLevel { map: String, landmark: String, transition: Box<TransitionData> },
    Autosave { dangerous: bool },
    Death,
    Reload { from_checkpoint: bool },
    Zoom { fov: f64, rate: f64 },
    Credits { mode: CreditsMode },
    ClientCommand { command: String },
    Teleport { entity: i32 },
    Pickup { entity: i32, item: &'static str },
    Effect { kind: EffectKind, pos: Vec3, normal: Option<Vec3>, entity: Option<i32>, magnitude: Option<f64> },
}
