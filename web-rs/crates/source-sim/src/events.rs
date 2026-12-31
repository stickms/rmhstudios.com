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

/// "player_death" (CTFGameRules::DeathNotice).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeathEvent {
    pub victim: i32,
    /// Killer player, 0 for the world.
    pub attacker: i32,
    pub assister: i32,
    pub inflictor: i32,
    /// Kill-icon name.
    pub weapon: String,
    pub weapon_def_index: i32,
    /// 0 none, 1 mini-crit, 2 crit.
    pub crit: i32,
    pub custom_kill: i32,
    pub damage_type: u32,
    /// TF_DEATH_* bits.
    pub death_flags: u32,
    pub victim_class: i32,
    pub gib: bool,
    pub burning: bool,
}

/// "player_hurt".
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DamageEvent {
    pub recipients: Recipients,
    pub victim: i32,
    pub attacker: i32,
    pub amount: f64,
    pub health: f64,
    pub crit: i32,
    pub custom_kill: i32,
    pub pos: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HudEvent {
    pub recipients: Recipients,
    /// `text`, `announce`, `center`, `alert` or `training`.
    pub kind: &'static str,
    /// Localisation key or literal message.
    pub key: String,
    pub params: Vec<String>,
    pub hold_time: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatEvent {
    pub recipients: Recipients,
    pub from: i32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaptureEvent {
    /// `start`, `progress`, `blocked`, `captured`, `broken`, `locked` or `unlocked`.
    pub kind: &'static str,
    pub point: i32,
    pub point_name: String,
    pub team: i32,
    pub cappers: Vec<i32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlagEvent {
    /// `pickup`, `captured`, `defended`, `dropped` or `returned`.
    pub kind: &'static str,
    pub player: i32,
    /// Team that owns the flag.
    pub team: i32,
    pub flag: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoundEvent {
    /// `state`, `start`, `active`, `setup_finished`, `win`, `stalemate`, `overtime`, `game_over`, `timer`.
    pub kind: &'static str,
    pub state: i32,
    pub team: Option<i32>,
    pub reason: Option<i32>,
    pub full_round: Option<bool>,
    pub time: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectEvent {
    /// `built`, `destroyed`, `sapped`, `upgraded`, `removed` or `detonated`.
    pub kind: &'static str,
    pub object: i32,
    pub object_type: i32,
    pub owner: i32,
    pub attacker: Option<i32>,
    pub assister: Option<i32>,
    pub weapon: Option<String>,
}

/// The answer to a player's loadout command, to that player only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadoutEvent {
    pub recipients: Recipients,
    pub player: i32,
    pub class: i32,
    /// `applied`, `pending` or `refused`.
    pub status: &'static str,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConsoleEvent {
    pub recipients: Recipients,
    pub text: String,
    /// 0 info, 1 warning, 2 error, 3 success.
    pub level: i32,
    pub setang: Option<Vec3>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SimEvent {
    Sound(SoundEvent),
    Effect(EffectEvent),
    Death(DeathEvent),
    Damage(DamageEvent),
    Healed {
        patient: i32,
        healer: i32,
        amount: f64,
    },
    Hud(HudEvent),
    Chat(ChatEvent),
    Capture(CaptureEvent),
    Flag(FlagEvent),
    Round(RoundEvent),
    Voice {
        player: i32,
        line: String,
    },
    Spawn {
        player: i32,
        team: i32,
        class: i32,
    },
    Team {
        player: i32,
        team: i32,
        old_team: i32,
    },
    Object(ObjectEvent),
    Teleport {
        player: i32,
        yaw: Option<f64>,
    },
    Pickup {
        player: i32,
        item: String,
    },
    Loadout(LoadoutEvent),
    Console(ConsoleEvent),
    /// A replicated server cvar's value.
    Cvar {
        name: String,
        value: String,
    },
    /// An event of another game on this engine (Counter-Strike's `cs_*`), as the wire has it.
    Other(Box<crate::net::event_codec::WireEvent>),
}
