//! The simulation's world, as bots see it. What `source-sim` does not have yet keeps [`BotWorld`]'s answer, that there
//! is none: buildings and the tool to place them, objectives, and who hurt a player last, which it keeps to itself.

use source_formats::math::Vec3;
use source_sim::collision::{CollisionWorld, MapWorld};
use source_sim::constants::*;
use source_sim::events::SimEvent;
use source_sim::game::conditions::tf_cond;
use source_sim::game::entity::{EntityCore, Handle};
use source_sim::game::pickups::Powerup;
use source_sim::game::player::{self, Player};
use source_sim::game::rules::{GR_STATE_RND_RUNNING, GR_STATE_TEAM_WIN};
use source_sim::game::weapon::Weapon;
use source_sim::game::weapons::{self, Kind};
use source_sim::game::world::{Map, World};
use source_sim::types::{NO_ENTITY, TraceResult};

use crate::brain::{Body, BotWorld, Gun, GunKind, Pickup, Shot};
use crate::path::PathWorld;

impl PathWorld for World {
    fn curtime(&self) -> f64 {
        self.curtime
    }
    fn tick_count(&self) -> i64 {
        self.tick_count
    }
    fn map(&self) -> &dyn CollisionWorld {
        match &self.map {
            Map::Still(map) => map.as_ref(),
            Map::Brushes(map) => map.as_ref(),
        }
    }
    fn brushes(&self) -> Option<&dyn MapWorld> {
        match &self.map {
            Map::Still(_) => None,
            Map::Brushes(map) => Some(map.as_ref()),
        }
    }
}

fn gun(weapon: &Weapon, owner: &Player) -> Gun {
    let kind = match weapon.kind {
        Kind::Medigun => GunKind::Medigun(weapon.tf.charge_level),
        Kind::Sniper => {
            let zoomed = owner.cond.has(tf_cond::ZOOMED);
            GunKind::Sniper { zoomed, charged_damage: weapon.tf.charged_damage }
        }
        Kind::Sticky => GunKind::Stickybombs,
        _ => GunKind::Other,
    };
    Gun {
        kind,
        ammo_type: weapon.stats.ammo_type,
        clip: weapon.clip,
        max_clip: weapon.stats.max_clip,
        can_deploy: weapon.can_deploy(),
    }
}

fn things(world: &World) -> impl Iterator<Item = &EntityCore> {
    world.ids().into_iter().filter(|id| *id > MAX_PLAYERS as i32).filter_map(|id| world.entity(id))
}

impl BotWorld for World {
    fn frametime(&self) -> f64 {
        TICK_INTERVAL
    }
    fn gravity(&self) -> f64 {
        self.gravity
    }
    fn brushes_mut(&mut self) -> Option<&mut dyn MapWorld> {
        match &mut self.map {
            Map::Still(_) => None,
            Map::Brushes(map) => Some(map.as_mut()),
        }
    }
    fn is_running(&self) -> bool {
        self.rules().is_some_and(|rules| rules.state == GR_STATE_RND_RUNNING)
    }
    fn winner(&self) -> Option<i32> {
        self.rules().filter(|rules| rules.state == GR_STATE_TEAM_WIN).map(|rules| rules.winning_team)
    }
    fn is_frozen(&self, _player: i32) -> bool {
        self.rules().is_some_and(|rules| !rules.can_player_move())
    }
    fn body(&self, id: i32) -> Option<Body> {
        let (core, player) = (self.entity(id)?, self.tf_player(id)?);
        let has = |cond| player.cond.has(cond);
        Some(Body {
            id,
            alive: self.is_alive(id),
            is_bot: player.is_bot,
            team: core.team,
            class: player.player_class,
            desired_class: player.desired_class,
            origin: core.origin,
            velocity: core.velocity,
            yaw: player.eye_angles.y,
            health: core.health,
            max_health: core.max_health,
            flags: core.flags,
            move_flags: player.mv.flags,
            water_level: player.mv.water_level,
            ducked: player.mv.ducked,
            view_offset: player.mv.view_offset_z,
            buttons: player.buttons,
            aiming: has(tf_cond::AIMING),
            burning: has(tf_cond::BURNING),
            invulnerable: has(tf_cond::INVULNERABLE),
            stealthed: has(tf_cond::STEALTHED),
            stealth_blink: has(tf_cond::STEALTHED_BLINK),
            disguising: has(tf_cond::DISGUISING),
            disguised: has(tf_cond::DISGUISED),
            disguise_team: player.disguise_team,
            cloak_meter: player.cloak_meter,
            has_flag: player.carried_flag != NO_ENTITY,
            last_damage_time: player.last_damage_time,
            is_healed: !player.healers.is_empty(),
            heal_target: player.heal_target,
            active_slot: player.active_slot,
            in_respawn_room: player.own_respawn_room_count > 0,
        })
    }
    fn gun(&self, player: i32, slot: usize) -> Option<Gun> {
        let owner = self.tf_player(player)?;
        Some(gun(owner.weapons.get(slot)?.as_ref()?, owner))
    }
    fn active_gun(&self, player: i32) -> Option<Gun> {
        let owner = self.tf_player(player)?;
        Some(gun(owner.active_weapon()?, owner))
    }
    fn ammo(&self, player: i32, kind: usize) -> (i32, i32) {
        let Some(owner) = self.tf_player(player) else { return (0, 0) };
        let of = |all: &[i32]| all.get(kind).copied().unwrap_or(0);
        (of(&owner.ammo), of(&owner.max_ammo))
    }
    fn medics_on(&self, player: i32, but: i32) -> usize {
        let Some(who) = self.tf_player(player) else { return 0 };
        who.healers.iter().filter(|healer| healer.id != but && !healer.dispenser).count()
    }
    fn stickies(&self, player: i32) -> Option<Vec<Vec3>> {
        let launcher = self.tf_player(player)?.weapons.get(1)?.as_ref().filter(|gun| gun.kind == Kind::Sticky)?;
        Some(launcher.tf.pipebombs.iter().filter_map(|id| self.entity(*id)).map(|bomb| bomb.origin).collect())
    }
    fn trace_world(&self, from: Vec3, to: Vec3, mask: u32, out: &mut TraceResult) {
        self.trace_line_world_only(from, to, mask, out);
    }
    fn place_of(&self, thing: Handle) -> Option<Vec3> {
        self.get(thing).map(|it| it.origin)
    }
    fn is_inside(&self, brush_entity: i32, p: Vec3) -> bool {
        self.point_in_brush_entity(brush_entity, p)
    }
    fn shots(&self) -> Vec<Shot> {
        let flies = |it: &&EntityCore| {
            it.classname.starts_with("tf_projectile")
                && (it.classname.contains("rocket") || it.classname.contains("pipe"))
        };
        let read = |it: &EntityCore| Shot { id: it.id, team: it.team, origin: it.origin, velocity: it.velocity };
        things(self).filter(flies).map(read).collect()
    }
    fn pickups(&self) -> Vec<Pickup> {
        let read = |it: &EntityCore| {
            let kit = self.class::<Powerup>(it.id).filter(|kit| !kit.disabled && !kit.respawning)?;
            Some(Pickup { id: it.handle(), origin: it.origin, health: !kit.ammo, ammo: kit.ammo })
        };
        things(self).filter_map(read).collect()
    }
    fn request_class(&mut self, id: i32, class: i32) {
        self.with_rules(|world, rules| player::request_class(world, rules, id, class));
    }
    fn say(&mut self, player: i32, line: &'static str) {
        self.events.push(SimEvent::Voice { player, line: line.into() });
    }
    fn disguise(&mut self, player: i32, class: i32, team: i32) {
        self.with_rules(|world, rules| weapons::request_disguise(world, rules, player, class, team));
    }
}
