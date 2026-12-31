//! F, R and the fire button (`combat-input.ts`). The rules hold the fire interval; this also holds it here, so that a
//! held key sends one command a shot.

use super::runtime::Runtime;
use super::store::{PLAYER, Store, me};
use crate::engine::ids::WeaponId;
use crate::engine::types::{Command, TICK_MS};

/// How far ahead a shot "where I face" aims, in tiles.
pub const AIM_DISTANCE: f64 = 10.0;

pub fn aim_point(x: f64, z: f64, yaw: f64) -> (f64, f64) {
    (x + libm::sin(yaw) * AIM_DISTANCE, z + libm::cos(yaw) * AIM_DISTANCE)
}

#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    /// When the last shot was sent.
    last: f64,
}

impl Default for Trigger {
    fn default() -> Self {
        Self { last: f64::NEG_INFINITY }
    }
}

pub fn equipped(store: &Store) -> Option<WeaponId> {
    store.world.players.get(PLAYER)?.arms.equipped
}

impl Trigger {
    /// True when a shot was sent.
    pub fn fire(&mut self, store: &mut Store, runtime: &Runtime, now: f64) -> bool {
        let Some(player) = store.world.players.get(PLAYER) else { return false };
        let Some(gun) = player.arms.equipped else { return false };
        if now - self.last < gun.def().fire_ticks as f64 * TICK_MS {
            return false;
        }
        self.last = now;
        let avatar = runtime.avatar;
        // The rules shoot from where the world thinks you stand, which trails the avatar.
        if crate::engine::math::hypot(player.x - avatar.x, player.z - avatar.z) > 0.05 {
            store.dispatch(Command::Move { player_id: me(), x: avatar.x, z: avatar.z });
        }
        let (x, z) = aim_point(avatar.x, avatar.z, avatar.yaw);
        store.dispatch(Command::Shoot { player_id: me(), x, z });
        true
    }
}

pub fn reload(store: &mut Store) -> bool {
    if equipped(store).is_none() {
        return false;
    }
    store.dispatch(Command::Reload { player_id: me() });
    true
}
