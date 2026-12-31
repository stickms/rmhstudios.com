//! `sim/buildings`, `sim/building-api.ts`: the Engineer's buildings and the Spy's sapper.
//!
//! Like a player, a building is never taken out of its slot: the world calls the functions here with its id (spawn,
//! think, damage, touches, removal), so buildings reach each other, and themselves, at any depth. What is common is
//! [`Obj`]; what each kind keeps is [`Kind`].

mod base;
mod dispenser;
mod player;
mod sapper;
mod sentry;
mod teleporter;

pub use base::*;
pub use dispenser::Dispenser;
pub use player::*;
pub use sapper::{Sapper, attach_and_build, update_attachment_placement};
pub use sentry::{Sentry, SentryRocket};
pub(crate) use sentry::{
    clear_target, fire_next_frame, fire_rocket_next_frame, sentry_of, set_auto_aim_target, shield_level,
};
pub use teleporter::Teleporter;
pub use teleporter::matching as matching_teleporter;

pub const OBJ_DISPENSER: i32 = 0;
pub const OBJ_TELEPORTER: i32 = 1;
pub const OBJ_SENTRYGUN: i32 = 2;
pub const OBJ_ATTACHMENT_SAPPER: i32 = 3;
pub const OBJ_LAST: i32 = 4;

pub const MODE_TELEPORTER_ENTRANCE: i32 = 0;
pub const MODE_TELEPORTER_EXIT: i32 = 1;

/// The classnames, by OBJ_*.
pub const CLASSNAMES: [&str; 4] = ["obj_dispenser", "obj_teleporter", "obj_sentrygun", "obj_attachment_sapper"];

pub fn factories() -> impl Iterator<Item = (&'static str, super::world::Factory)> {
    let list: [(&str, super::world::Factory); 5] = [
        ("obj_dispenser", || Box::new(Building::new(OBJ_DISPENSER))),
        ("obj_teleporter", || Box::new(Building::new(OBJ_TELEPORTER))),
        ("obj_sentrygun", || Box::new(Building::new(OBJ_SENTRYGUN))),
        ("obj_attachment_sapper", || Box::new(Building::new(OBJ_ATTACHMENT_SAPPER))),
        ("tf_projectile_sentryrocket", || Box::<SentryRocket>::default()),
    ];
    list.into_iter()
}
