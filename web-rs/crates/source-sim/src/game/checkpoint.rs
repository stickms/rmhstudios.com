//! `sim/checkpoint/`: the whole world written down, for a match to go on in another process (host migration, a
//! restarted server). What it restores onto is a world made on the same map; the bytes are this crate's own
//! (postcard), not the TypeScript's object graph, so only a Rust host restores a Rust host's.

use super::entity::Class;

/// The format's version: a change to any state written here moves it.
pub const VERSION: u32 = 3;
/// The first number of a class that is another game's (`PlayerGame::save_class`).
pub const GAME_CLASSES: u8 = 128;

#[derive(Debug)]
pub enum CheckpointError {
    /// An entity of a class the checkpoint has no number for (one a game added with its own factory).
    UnknownClass,
    /// Bytes that are not a checkpoint of this version.
    Malformed(postcard::Error),
    /// Another version of the format.
    Version,
    /// It is of another map.
    OtherMap,
    /// Asked for while the world is stepping.
    Running,
}

impl From<postcard::Error> for CheckpointError {
    fn from(e: postcard::Error) -> Self {
        CheckpointError::Malformed(e)
    }
}

impl std::fmt::Display for CheckpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CheckpointError::UnknownClass => f.write_str("an entity class a checkpoint cannot carry"),
            CheckpointError::Malformed(e) => write!(f, "not a checkpoint: {e}"),
            CheckpointError::Version => f.write_str("a checkpoint of another version"),
            CheckpointError::OtherMap => f.write_str("a checkpoint of another map"),
            CheckpointError::Running => f.write_str("a checkpoint in the middle of a tick"),
        }
    }
}

/// Arrays too long for serde's own impls.
pub(crate) mod array {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, T: Serialize, const N: usize>(a: &[T; N], s: S) -> Result<S::Ok, S::Error> {
        a.as_slice().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>, const N: usize>(
        d: D,
    ) -> Result<[T; N], D::Error> {
        Vec::<T>::deserialize(d)?.try_into().map_err(|_| D::Error::custom("an array of another length"))
    }
}

/// A weapon script by its name.
pub(crate) mod script {
    use crate::game::data::{UNLOCK_WEAPON_SCRIPTS, WEAPON_SCRIPTS, WeaponScript};
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<&'static WeaponScript>, s: S) -> Result<S::Ok, S::Error> {
        let mut all = WEAPON_SCRIPTS.iter().chain(UNLOCK_WEAPON_SCRIPTS.iter());
        v.and_then(|v| all.find(|e| std::ptr::eq(e.1, v)).map(|e| e.0)).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<&'static WeaponScript>, D::Error> {
        Option::<String>::deserialize(d)?
            .map(|name| {
                crate::game::weapons::weapon_script(&name).ok_or_else(|| D::Error::custom("no such weapon script"))
            })
            .transpose()
    }
}

/// The objectives' game type.
pub(crate) mod game_type {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    const ALL: [&str; 7] = ["", "ctf", "cp", "cp_ad", "koth", "pl", "arena"];

    pub fn serialize<S: Serializer>(v: &str, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(v)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
        let v = String::deserialize(d)?;
        ALL.into_iter().find(|&m| m == v).ok_or_else(|| D::Error::custom("no such game type"))
    }
}

/// A minigun's sound category.
pub(crate) mod category {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    const ALL: [&str; 7] = ["", "special1", "special2", "special3", "double_shot", "burst", "empty"];

    pub fn serialize<S: Serializer>(v: &str, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(v)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
        let v = String::deserialize(d)?;
        ALL.into_iter().find(|&c| c == v).ok_or_else(|| D::Error::custom("no such sound category"))
    }
}

/// Every class of entity there is, by the number a checkpoint writes for it.
macro_rules! classes {
    ($($n:literal => $class:path,)*) => {
        pub(super) fn save_class(class: &dyn Class) -> Result<(u8, Vec<u8>), CheckpointError> {
            let any = class.as_any();
            $(
                if let Some(c) = any.downcast_ref::<$class>() {
                    return Ok(($n, postcard::to_stdvec(c)?));
                }
            )*
            Err(CheckpointError::UnknownClass)
        }

        pub(super) fn load_class(tag: u8, bytes: &[u8]) -> Result<Box<dyn Class>, CheckpointError> {
            Ok(match tag {
                $($n => Box::new(postcard::from_bytes::<$class>(bytes)?),)*
                _ => return Err(CheckpointError::UnknownClass),
            })
        }
    };
}

classes! {
    0 => crate::game::entities::FuncBrush,
    1 => crate::game::entities::FuncWallToggle,
    2 => crate::game::entities::FuncIllusionary,
    3 => crate::game::entities::AreaPortal,
    4 => crate::game::entities::FuncRenderVolume,
    5 => crate::game::entities::LogicRelay,
    6 => crate::game::entities::LogicAuto,
    7 => crate::game::entities::GameRulesProxy,
    8 => crate::game::entities::LogicCase,
    9 => crate::game::entities::LogicCompare,
    10 => crate::game::entities::LogicBranch,
    11 => crate::game::entities::LogicMultiCompare,
    12 => crate::game::entities::MathCounter,
    13 => crate::game::entities::MathRemap,
    14 => crate::game::entities::LogicTimer,
    15 => crate::game::entities::GameEnd,
    16 => crate::game::entities::GameText,
    17 => crate::game::entities::GameTextTf,
    18 => crate::game::entities::Mover,
    19 => crate::game::entity::PointEntity,
    20 => crate::game::objectives::area::CaptureArea,
    21 => crate::game::objectives::logic::RoundWin,
    22 => crate::game::objectives::logic::RulesProxy,
    23 => crate::game::objectives::logic::KothLogic,
    24 => crate::game::objectives::logic::ArenaLogic,
    25 => crate::game::objectives::ObjectiveResource,
    26 => crate::game::objectives::point::PointClass,
    27 => crate::game::objectives::point::RoundClass,
    28 => crate::game::objectives::point::MasterClass,
    29 => crate::game::objectives::timer::TimerClass,
    30 => crate::game::physics::BaseProjectile,
    31 => crate::game::pickups::Powerup,
    32 => crate::game::pickups::DroppedAmmoPack,
    33 => crate::game::player::Player,
    34 => crate::game::projectiles::Rocket,
    35 => crate::game::projectiles::Syringe,
    36 => crate::game::projectiles::Pipebomb,
    37 => crate::game::spawn::TeamSpawn,
    38 => crate::game::triggers::Filter,
    39 => crate::game::triggers::TriggerMultiple,
    40 => crate::game::triggers::TriggerHurt,
    41 => crate::game::triggers::TriggerPush,
    42 => crate::game::triggers::TriggerTeleport,
    43 => crate::game::triggers::FuncRespawnRoom,
    44 => crate::game::triggers::RespawnRoomVisualizer,
    45 => crate::game::triggers::FuncRegenerate,
    46 => crate::game::triggers::FuncNoBuild,
    47 => crate::game::weapons::flamethrower::FlameManager,
    48 => crate::game::weapons::sniper::SniperDot,
    49 => crate::game::buildings::Building,
    50 => crate::game::buildings::SentryRocket,
    51 => crate::game::flags::CaptureFlag,
    52 => crate::game::flags::CaptureZone,
    53 => crate::game::train::PathTrack,
    54 => crate::game::train::TrackTrain,
    55 => crate::game::train::TrainWatcher,
    56 => crate::game::train::CartDispenser,
    57 => crate::game::train::DispenserTrigger,
    58 => crate::game::projectiles_unlock::Jar,
    59 => crate::game::projectiles_unlock::GasManager,
    60 => crate::game::projectiles_unlock::Flare,
    61 => crate::game::pickups::DroppedLunchbox,
    62 => crate::game::projectiles_arrow::Arrow,
    63 => crate::game::projectiles_energy::EnergyRing,
    64 => crate::game::projectiles_energy::EnergyBall,
    65 => crate::game::projectiles_fireball::Fireball,
    66 => crate::game::projectiles_orb::Orb,
    67 => crate::game::weapons::engineer::LaserDot,
    // 100 to 119: the map's effects and props.
    100 => crate::game::entities::AmbientGeneric,
    101 => crate::game::entities::PointEffect,
    102 => crate::game::entities::EnvShake,
    103 => crate::game::entities::EnvFade,
    104 => crate::game::entities::ObserverPoint,
    105 => crate::game::entities::FogController,
    106 => crate::game::entities::Inert,
    107 => crate::game::entities::InfoNull,
    108 => crate::game::entities::Prop,
}
