//! `sim/spawn.ts`: info_player_teamspawn and how a player's spawn point is chosen.

use super::entity::*;
use super::rules::GameRules;
use super::world::{EntityFilter, World};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::types::{NO_ENTITY, TraceResult};
use std::any::Any;

pub const PLAYER_TEAM_SPAWN_MODE_NORMAL: f64 = 0.0;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct TeamSpawn {
    pub disabled: bool,
    pub control_point_name: String,
    pub round_blue_spawn: String,
    pub round_red_spawn: String,
    pub spawn_mode: f64,
    pub match_summary: f64,
}

impl Class for TeamSpawn {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let Some(e) = world.entity(id) else { return };
        self.disabled = e.kv_bool("StartDisabled", false);
        self.control_point_name = e.kv_string("controlpoint", "").to_string();
        self.round_blue_spawn = e.kv_string("round_bluespawn", "").to_string();
        self.round_red_spawn = e.kv_string("round_redspawn", "").to_string();
        self.spawn_mode = e.kv_number("SpawnMode", 0.0);
        self.match_summary = e.kv_number("MatchSummary", 0.0);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "enable" => self.disabled = false,
            "disable" => self.disabled = true,
            "roundspawn" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

/// CTFGameRules::IsSpawnPointValid.
fn is_valid(w: &World, spot: i32, player: i32, ignore_players: bool) -> bool {
    let (Some(s), Some(e), Some(c)) = (w.entity(spot), w.entity(player), w.class::<TeamSpawn>(spot)) else {
        return false;
    };
    if s.team != e.team
        || c.disabled
        || (c.spawn_mode != 0.0 && c.spawn_mode != PLAYER_TEAM_SPAWN_MODE_NORMAL)
        || c.match_summary != 0.0
    {
        return false;
    }
    let (min, max) = (VEC_HULL_MIN, VEC_HULL_MAX);
    if !ignore_players && w.any_player_in_box(s.origin + min, s.origin + max, player) {
        return false;
    }
    let filter = EntityFilter { pass: Some(player), group: collision_group::PLAYER_MOVEMENT, ..Default::default() };
    let f = |id: i32, mask: u32| w.should_hit(&filter, id, mask);
    let mut tr = TraceResult::default();
    w.trace_hull(s.origin, s.origin, min, max, MASK_PLAYERSOLID, Some(&f), &mut tr);
    tr.fraction == 1.0 && !tr.all_solid && !tr.start_solid
}

/// SelectSpawnSpotByType: round-robin from the team's last spot; first a clear spot that allows the
/// class, then any clear spot, then ignoring players.
pub fn select_spawn_point(w: &mut World, player: i32) -> Option<i32> {
    let spots: Vec<i32> = w.ids().into_iter().filter(|&i| w.class::<TeamSpawn>(i).is_some()).collect();
    if spots.is_empty() {
        return None;
    }
    let team = w.entity(player)?.team;
    let class = w.tf_player(player)?.player_class;
    let last = w.last_spawn.get(&team).copied().unwrap_or(NO_ENTITY);
    let start = spots.iter().position(|&s| s == last).map_or(0, |i| (i + 1) % spots.len());
    let class_bit: u32 = if class > 0 { 1 << (class - 1) } else { 0 };
    for pass in 0..3 {
        for n in 0..spots.len() {
            let spot = spots[(start + n) % spots.len()];
            let Some(s) = w.entity(spot) else { continue };
            if s.origin == Vec3::ZERO {
                continue;
            }
            if pass == 0 && s.spawnflags != 0 && s.spawnflags & class_bit == 0 {
                continue;
            }
            if !is_valid(w, spot, player, pass == 2) {
                continue;
            }
            w.last_spawn.insert(team, spot);
            if let Some(p) = w.tf_player_mut(player) {
                p.last_spawn_point = spot;
            }
            return Some(spot);
        }
    }
    None
}

/// DropToGround, then 1 above it.
pub fn drop_to_ground(w: &mut World, player: i32) {
    let Some(e) = w.entity(player) else { return };
    let (o, mins, maxs) = (e.origin, e.mins, e.maxs);
    let end = Vec3::new(o.x, o.y, o.z - 256.0);
    let filter = EntityFilter { pass: Some(player), group: collision_group::PLAYER_MOVEMENT, ..Default::default() };
    let mut tr = TraceResult::default();
    let f = |id: i32, mask: u32| w.should_hit(&filter, id, mask);
    w.trace_hull(o, end, mins, maxs, MASK_PLAYERSOLID, Some(&f), &mut tr);
    let Some(e) = w.entity_mut(player) else { return };
    if !tr.all_solid && !tr.start_solid && tr.fraction < 1.0 {
        e.origin.z = tr.end_pos.z + 1.0;
    } else if !tr.start_solid {
        e.origin.z += 1.0;
    }
}
