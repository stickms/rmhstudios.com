//! `sim/pickups.ts`: the health kits and ammo packs a map places, and the ammo pack a dead player drops.

use super::conditions::tf_cond;
use super::entity::*;
use super::physics::MOVECOLLIDE_FLY_BOUNCE;
use super::rules::GameRules;
use super::v::js;
use super::weapons::Kind;
use super::world::{Factory, World};
use crate::Vec3;
use crate::constants::*;
use crate::events::{Recipients, SimEvent, SoundEvent};
use crate::net::schema::NET_PICKUP;
use crate::net::snapshot::NetValue;
use crate::types::WORLD_ENTITY;
use std::any::Any;

/// PackRatios: small, medium, full.
pub const PACK_RATIOS: [f64; 3] = [0.2, 0.5, 1.0];
pub const ITEM_RESPAWN_TIME: f64 = 10.0;
pub const ITEM_PICKUP_BOX_BLOAT: f64 = 24.0;
/// SF_NORESPAWN.
pub const SF_NORESPAWN: u32 = 1 << 30;
pub const TF_AMMO_PACK_LIFETIME: f64 = 30.0;
pub const TF_AMMO_PACK_OWNER_DELAY: f64 = 0.75;

const ITEM_BOUNDS: [(Vec3, Vec3); 3] = [
    (Vec3::new(-9.0, -9.0, 0.0), Vec3::new(9.0, 9.0, 10.0)),
    (Vec3::new(-13.0, -13.0, 0.0), Vec3::new(13.0, 13.0, 16.0)),
    (Vec3::new(-17.0, -17.0, 0.0), Vec3::new(17.0, 17.0, 24.0)),
];

const AMMO_PRIMARY: usize = 1;
const AMMO_SECONDARY: usize = 2;
const AMMO_METAL: usize = 3;
const AMMO_GRENADES1: usize = 4;

macro_rules! any {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    };
}

fn overlaps_bloated(world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
    let Some(e) = world.entity(id) else { return false };
    let b = ITEM_PICKUP_BOX_BLOAT;
    mins.x < e.origin.x + e.maxs.x + b
        && maxs.x > e.origin.x + e.mins.x - b
        && mins.y < e.origin.y + e.maxs.y + b
        && maxs.y > e.origin.y + e.mins.y - b
        && mins.z < e.origin.z + e.maxs.z + b
        && maxs.z > e.origin.z + e.mins.z
}

fn hidden(core: &EntityCore) -> bool {
    core.effects & EF_NODRAW != 0
}

fn sound(world: &mut World, name: &str, entity: i32, to: Option<i32>) {
    world.emit_sound(SoundEvent {
        name: name.into(),
        entity,
        recipients: Recipients { to, ..Recipients::default() },
        ..SoundEvent::default()
    });
}

/// Gives the share `ratio` of the player's maximum of each ammunition; how much was taken.
fn give_share(world: &mut World, player: i32, ratio: f64, metal: Option<f64>) -> i32 {
    let Some(p) = world.tf_player_mut(player) else { return 0 };
    let share = |max: i32| (f64::from(max) * ratio).ceil();
    let mut taken = 0;
    taken += p.give_ammo(share(p.max_ammo[AMMO_PRIMARY]), AMMO_PRIMARY);
    taken += p.give_ammo(share(p.max_ammo[AMMO_SECONDARY]), AMMO_SECONDARY);
    taken += p.give_ammo(metal.unwrap_or_else(|| share(p.max_ammo[AMMO_METAL])), AMMO_METAL);
    if p.cloak_meter < 100.0 {
        p.cloak_meter = js::min(100.0, p.cloak_meter + 100.0 * ratio);
        taken += 1;
    }
    if p.player_class == TF_CLASS_ENGINEER {
        taken += p.give_ammo(share(p.max_ammo[AMMO_GRENADES1]), AMMO_GRENADES1);
    }
    taken
}

/// item_healthkit_* and item_ammopack_* (CTFPowerup).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Powerup {
    /// An ammo pack, else a health kit.
    pub ammo: bool,
    /// Small, medium or full.
    pub size: usize,
    pub disabled: bool,
    pub respawning: bool,
    auto_materialize: bool,
    /// The materialize think is set.
    waiting: bool,
}

impl Powerup {
    fn new(ammo: bool, size: usize) -> Self {
        Self { ammo, size, disabled: false, respawning: false, auto_materialize: true, waiting: false }
    }

    fn default_model(&self) -> &'static str {
        const HEALTH: [&str; 3] =
            ["models/items/medkit_small.mdl", "models/items/medkit_medium.mdl", "models/items/medkit_large.mdl"];
        const AMMO: [&str; 3] =
            ["models/items/ammopack_small.mdl", "models/items/ammopack_medium.mdl", "models/items/ammopack_large.mdl"];
        if self.ammo { AMMO[self.size] } else { HEALTH[self.size] }
    }

    fn give(&self, world: &mut World, player: i32) -> bool {
        let ratio = PACK_RATIOS[self.size];
        if self.ammo {
            let ok = give_share(world, player, ratio, None) > 0;
            if ok {
                sound(world, "AmmoPack.Touch", player, Some(player));
            }
            return ok;
        }
        let max = world.entity(player).map_or(0.0, |e| e.max_health);
        let Some(p) = world.tf_player(player) else { return false };
        // × mult_health_frompacks (the Back Scratcher).
        let amount = p.hook_player("mult_health_frompacks", (max * ratio).ceil());
        let burning = p.cond.has(tf_cond::BURNING) || p.cond.has(tf_cond::BLEEDING);
        let given = world.take_health(player, amount, false);
        if given <= 0.0 && !burning {
            return false;
        }
        // Health kits put out the fire and stop the bleeding.
        if let Some(p) = world.tf_player_mut(player) {
            p.extinguish();
            p.cond.remove(tf_cond::BLEEDING);
        }
        sound(world, "HealthKit.Touch", player, Some(player));
        world.events.push(SimEvent::Healed { patient: player, healer: 0, amount: given });
        true
    }

    fn set_disabled(&mut self, world: &mut World, id: i32, disabled: bool) {
        self.disabled = disabled;
        let Some(e) = world.entity_mut(id) else { return };
        if disabled {
            e.effects |= EF_NODRAW;
        } else if !self.respawning {
            e.effects &= !EF_NODRAW;
        } else if !self.auto_materialize {
            e.effects &= !EF_NODRAW;
            self.respawning = false;
        }
    }
}

impl Class for Powerup {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let model = self.default_model();
        let (mins, maxs) = ITEM_BOUNDS[self.size];
        let Some(e) = world.entity_mut(id) else { return };
        self.disabled = e.kv_bool("StartDisabled", false);
        self.auto_materialize = e.kv_bool("AutoMaterialize", true);
        e.solid = SOLID_BBOX;
        e.solid_flags = FSOLID_NOT_SOLID | FSOLID_TRIGGER;
        e.collision_group = collision_group::WEAPON;
        e.move_type = MOVETYPE_NONE;
        e.mins = mins;
        e.maxs = maxs;
        if self.disabled {
            e.effects |= EF_NODRAW;
        }
        if e.model.is_empty() {
            e.model = model.into();
        }
        world.register_trigger(id);
    }

    fn wants_toucher(&self, world: &World, _: i32, other: i32) -> bool {
        world.tf_player(other).is_some()
    }

    fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        !self.disabled && !self.respawning && overlaps_bloated(world, id, mins, maxs)
    }

    fn touch_disabled(&self) -> bool {
        self.disabled
    }

    fn touch(&mut self, world: &mut World, _: &mut GameRules, id: i32, other: i32) {
        if self.disabled || self.respawning || world.tf_player(other).is_none() || !world.is_alive(other) {
            return;
        }
        let Some((team, classname, forever)) =
            world.entity(id).map(|e| (e.team, e.classname.clone(), e.has_spawn_flags(SF_NORESPAWN)))
        else {
            return;
        };
        if team != 0 && world.entity(other).map_or(0, |e| e.team) != team {
            return;
        }
        if !self.give(world, other) {
            return;
        }
        let who = world.entity(other).map(EntityCore::handle);
        world.fire_output(id, "OnPlayerTouch", who, "", 0.0);
        world.events.push(SimEvent::Pickup { player: other, item: classname });
        if forever {
            world.remove(id);
            return;
        }
        // Hide and come back.
        self.respawning = true;
        self.waiting = true;
        let at = world.curtime + ITEM_RESPAWN_TIME;
        if let Some(e) = world.entity_mut(id) {
            e.effects |= EF_NODRAW;
            e.next_think = at;
        }
    }

    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        if !std::mem::take(&mut self.waiting) || !self.auto_materialize {
            return;
        }
        if !self.disabled && world.entity(id).is_some_and(hidden) {
            if let Some(e) = world.entity_mut(id) {
                e.effects &= !EF_NODRAW;
            }
            sound(world, "Item.Materialize", id, None);
        }
        self.respawning = false;
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "enable" => self.set_disabled(world, id, false),
            "disable" => self.set_disabled(world, id, true),
            "toggle" => self.set_disabled(world, id, !self.disabled),
            "roundspawn" | "roundactivate" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PICKUP)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "hidden" => NetValue::Bool(hidden(core)),
            _ => base_net_field(core, name),
        }
    }
}

/// A dead player's dropped ammo box (CTFAmmoPack).
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct DroppedAmmoPack {
    pub metal: f64,
    pub allow_owner_pickup: bool,
    /// A destroyed building's gibs: the metal is given, not read from an owner.
    pub from_object: bool,
}

impl Class for DroppedAmmoPack {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let owner = world.entity(id).map_or(0, |e| e.owner);
        if let Some(p) = world.tf_player(owner) {
            self.metal = js::min(100.0, js::max(5.0, f64::from(p.ammo[AMMO_METAL])));
        } else if !self.from_object {
            self.metal = 5.0;
        }
        // A small random toss.
        let x = world.random.random_float(-0.25, 0.25) * 100.0;
        let y = world.random.random_float(-0.25, 0.25) * 100.0;
        let think = world.curtime + TF_AMMO_PACK_OWNER_DELAY;
        let now = world.curtime;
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
        e.spawn_time = now;
        e.next_think = think;
        world.register_trigger(id);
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

    fn wants_toucher(&self, world: &World, _: i32, other: i32) -> bool {
        world.tf_player(other).is_some()
    }

    fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        overlaps_bloated(world, id, mins, maxs)
    }

    fn touch(&mut self, world: &mut World, _: &mut GameRules, id: i32, other: i32) {
        if world.tf_player(other).is_none() {
            if other == WORLD_ENTITY
                && let Some(e) = world.entity_mut(id)
                && e.flags & FL_ONGROUND != 0
            {
                e.velocity = Vec3::ZERO;
            }
            return;
        }
        let owner = world.entity(id).map_or(0, |e| e.owner);
        if !world.is_alive(other) || (other == owner && !self.allow_owner_pickup) {
            return;
        }
        let ratio = if self.from_object { 0.0 } else { 0.5 };
        if give_share(world, other, ratio, Some(self.metal)) > 0 {
            sound(world, "AmmoPack.Touch", other, Some(other));
            world.events.push(SimEvent::Pickup { player: other, item: "tf_ammo_pack".into() });
            world.remove(id);
        }
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PICKUP)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "hidden" => NetValue::Bool(false),
            _ => base_net_field(core, name),
        }
    }
}

/// SecondaryAttack's owner may pick the food back up after this.
pub const LUNCHBOX_OWNER_PICKUP_DELAY: f64 = 0.3;
pub const LUNCHBOX_DROP_LIFETIME: f64 = 30.0;

/// A thrown lunch box (tf_dropped_lunchbox_*): a health kit that falls and never comes back.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct DroppedLunchbox {
    kit: Powerup,
    allow_owner_pickup: bool,
}

impl DroppedLunchbox {
    fn new(size: usize) -> Self {
        Self { kit: Powerup::new(false, size), allow_owner_pickup: false }
    }

    /// The owner, a Heavy with a lunch box, only gets the ammunition back; anyone else is healed.
    fn my_touch(&self, world: &mut World, id: i32, other: i32) -> bool {
        let owner = world.entity(id).map_or(0, |e| e.owner);
        let ammo_type = world
            .tf_player(other)
            .filter(|p| other == owner && p.player_class == TF_CLASS_HEAVYWEAPONS)
            .and_then(|p| p.weapons.iter().flatten().find(|x| x.kind == Kind::Lunchbox))
            .map(|x| x.stats.ammo_type);
        if let Some(ammo_type) = ammo_type {
            let Some(p) = world.tf_player_mut(other) else { return false };
            if p.give_ammo(1.0, ammo_type) <= 0 {
                return false;
            }
            p.meters[3] = 100.0;
            sound(world, "HealthKit.Touch", other, Some(other));
            return true;
        }
        let given = self.kit.give(world, other);
        // The owner earns 10 bonus points healing a teammate.
        if given && owner != other {
            let team = world.entity(other).map(|e| e.team);
            if world.entity(owner).map(|e| e.team) == team
                && let Some(p) = world.tf_player_mut(owner)
            {
                p.stats.bonus_points += 10.0;
            }
        }
        given
    }
}

impl Class for DroppedLunchbox {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.kit.spawn(world, rules, id);
        let now = world.curtime;
        let Some(e) = world.entity_mut(id) else { return };
        e.spawnflags |= SF_NORESPAWN;
        e.move_type = MOVETYPE_FLYGRAVITY;
        e.move_collide = MOVECOLLIDE_FLY_BOUNCE;
        e.elasticity = 0.3;
        e.spawn_time = now;
        e.next_think = now + LUNCHBOX_OWNER_PICKUP_DELAY;
    }

    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        if self.allow_owner_pickup {
            world.remove(id);
            return;
        }
        self.allow_owner_pickup = true;
        if let Some(e) = world.entity_mut(id) {
            e.next_think = e.spawn_time + LUNCHBOX_DROP_LIFETIME;
        }
    }

    fn wants_toucher(&self, world: &World, _: i32, other: i32) -> bool {
        world.tf_player(other).is_some()
    }

    fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        self.kit.touches_box(world, id, mins, maxs)
    }

    fn touch_disabled(&self) -> bool {
        self.kit.disabled
    }

    fn touch(&mut self, world: &mut World, _: &mut GameRules, id: i32, other: i32) {
        if self.kit.disabled || world.tf_player(other).is_none() || !world.is_alive(other) {
            return;
        }
        let Some((team, classname, owner)) = world.entity(id).map(|e| (e.team, e.classname.clone(), e.owner)) else {
            return;
        };
        if other == owner && !self.allow_owner_pickup {
            return;
        }
        if team != 0 && world.entity(other).map_or(0, |e| e.team) != team {
            return;
        }
        if !self.my_touch(world, id, other) {
            return;
        }
        let who = world.entity(other).map(EntityCore::handle);
        world.fire_output(id, "OnPlayerTouch", who, "", 0.0);
        world.events.push(SimEvent::Pickup { player: other, item: classname });
        world.remove(id);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.kit.accept_input(world, rules, id, input)
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PICKUP)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.kit.net_field(core, name)
    }
}

pub const FACTORIES: [(&str, Factory); 8] = [
    ("tf_dropped_lunchbox_small", || Box::new(DroppedLunchbox::new(0))),
    ("tf_dropped_lunchbox_medium", || Box::new(DroppedLunchbox::new(1))),
    ("item_healthkit_small", || Box::new(Powerup::new(false, 0))),
    ("item_healthkit_medium", || Box::new(Powerup::new(false, 1))),
    ("item_healthkit_full", || Box::new(Powerup::new(false, 2))),
    ("item_ammopack_small", || Box::new(Powerup::new(true, 0))),
    ("item_ammopack_medium", || Box::new(Powerup::new(true, 1))),
    ("item_ammopack_full", || Box::new(Powerup::new(true, 2))),
];
