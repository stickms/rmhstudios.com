//! `checkpoint-catalog.ts`: what of Counter-Strike a checkpoint of the shared world carries
//! (`source_sim::game::checkpoint`): its classes, by numbers of their own, and `CsState`. An item is written by its name
//! and read back out of the table of the world that is restored onto.

use crate::data::{WeaponInfo, WeaponTable};
use source_sim::game::checkpoint::{CheckpointError, GAME_CLASSES};
use source_sim::game::entity::Class;
use std::cell::RefCell;
use std::sync::Arc;

thread_local! {
    /// The table of the world being restored, while something is read.
    static ITEMS: RefCell<Arc<WeaponTable>> = RefCell::default();
}

/// Reads something with a world's items at hand.
pub(crate) fn with_items<T>(items: &Arc<WeaponTable>, read: impl FnOnce() -> T) -> T {
    let before = ITEMS.replace(items.clone());
    let out = read();
    ITEMS.replace(before);
    out
}

pub(crate) fn table() -> Arc<WeaponTable> {
    ITEMS.with_borrow(Arc::clone)
}

fn found<E: serde::de::Error>(name: &str) -> Result<Arc<WeaponInfo>, E> {
    table().get(name).cloned().ok_or_else(|| E::custom("no such item"))
}

pub(crate) mod item {
    use super::*;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Arc<WeaponInfo>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.name)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<WeaponInfo>, D::Error> {
        found(&String::deserialize(d)?)
    }
}

pub(crate) mod optional_item {
    use super::*;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<Arc<WeaponInfo>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|v| &v.name).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Arc<WeaponInfo>>, D::Error> {
        Option::<String>::deserialize(d)?.map(|name| found(&name)).transpose()
    }
}

/// Every class of Counter-Strike's, by its number after `GAME_CLASSES`.
macro_rules! classes {
    ($($n:literal => $class:path,)*) => {
        pub(crate) fn save_class(class: &dyn Class) -> Result<(u8, Vec<u8>), CheckpointError> {
            let any = class.as_any();
            $(
                if let Some(c) = any.downcast_ref::<$class>() {
                    return Ok((GAME_CLASSES + $n, postcard::to_stdvec(c)?));
                }
            )*
            Err(CheckpointError::UnknownClass)
        }

        pub(crate) fn load_class(
            items: &Arc<WeaponTable>,
            tag: u8,
            bytes: &[u8],
        ) -> Result<Box<dyn Class>, CheckpointError> {
            with_items(items, || {
                Ok(match tag.checked_sub(GAME_CLASSES) {
                    $(Some($n) => Box::new(postcard::from_bytes::<$class>(bytes)?) as Box<dyn Class>,)*
                    _ => return Err(CheckpointError::UnknownClass),
                })
            })
        }
    };
}

classes! {
    0 => crate::player::CsPlayer,
    1 => crate::entities::CsTeamSpawn,
    2 => crate::entities::BombTarget,
    3 => crate::entities::BuyZone,
    4 => crate::entities::MapParameters,
    5 => crate::entities::RulesProxy,
    6 => crate::entities::DroppedWeapon,
    7 => crate::weapons::grenades::GrenadeProjectile,
    8 => crate::weapons::grenades::CsArea,
    9 => crate::weapons::c4::PlantedC4,
    10 => crate::props::Prop,
}
