//! `sim/pickups.ts`. So far only the ammo pack a dead player drops, as it falls and goes away; touching
//! it, and every other pickup, is not written.

use super::entity::*;
use super::physics::MOVECOLLIDE_FLY_BOUNCE;
use super::rules::GameRules;
use super::v::js;
use super::world::World;
use crate::Vec3;
use crate::constants::MOVETYPE_FLYGRAVITY;
use std::any::Any;

pub const TF_AMMO_PACK_LIFETIME: f64 = 30.0;
pub const TF_AMMO_PACK_OWNER_DELAY: f64 = 0.75;

#[derive(Debug, Default)]
pub struct DroppedAmmoPack {
    pub metal: f64,
    pub allow_owner_pickup: bool,
}

impl Class for DroppedAmmoPack {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let owner = world.entity(id).map_or(0, |e| e.owner);
        self.metal = world.tf_player(owner).map_or(5.0, |p| js::min(100.0, js::max(5.0, f64::from(p.ammo[3]))));
        // A small random toss.
        let x = world.random.random_float(-0.25, 0.25) * 100.0;
        let y = world.random.random_float(-0.25, 0.25) * 100.0;
        let think = world.curtime + TF_AMMO_PACK_OWNER_DELAY;
        let Some(e) = world.entity_mut(id) else { return };
        e.solid = SOLID_BBOX;
        e.solid_flags = FSOLID_TRIGGER;
        e.collision_group = collision_group::DEBRIS;
        e.move_type = MOVETYPE_FLYGRAVITY;
        e.move_collide = MOVECOLLIDE_FLY_BOUNCE;
        e.elasticity = 0.45;
        e.mins = Vec3::new(-8.0, -8.0, -4.0);
        e.maxs = Vec3::new(8.0, 8.0, 8.0);
        if e.model.is_empty() {
            e.model = "models/items/ammopack_medium.mdl".into();
        }
        e.velocity += Vec3::new(x, y, 100.0);
        e.next_think = think;
    }

    fn think(&mut self, world: &mut World, _rules: &mut GameRules, id: i32) {
        if self.allow_owner_pickup {
            world.remove(id);
            return;
        }
        self.allow_owner_pickup = true;
        if let Some(e) = world.entity_mut(id) {
            e.next_think = e.spawn_time + TF_AMMO_PACK_LIFETIME;
        }
    }
}
