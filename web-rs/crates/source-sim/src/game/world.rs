//! `sim/world.ts`: the entity list, the server's tick and the composite collision world. Entity thinks
//! and parents, toss physics, trigger touches, the round rules and the I/O queue run here in Source's order.

use super::checkpoint::{self, CheckpointError};
use super::damage_info::{DMG_GENERIC, DamageInfo};
use super::entity::*;
use super::io::{EventQueue, MAX_EVENTS_PER_SERVICE, QueuedEvent, Target, parse_add_output, parse_output_action};
use super::lagcomp::LagCompensation;
use super::physics::{is_toss_move_type, physics_toss};
use super::player::{self, Player};
use super::rules::{
    GR_STATE_TEAM_WIN, GameMode, GameRules, LIFE_DEAD, LIFE_DYING, RoundEvent, RulesOptions, RulesPlayer, RulesWorld,
};
use super::text::atoi;
use super::v::js;
use crate::collision::{CollisionWorld, MapWorld, TraceFilter};
use crate::constants::*;
use crate::events::{self, SimEvent};
use crate::net::schema;
use crate::net::snapshot::{
    ALWAYS_CLASSNAMES, CaptureOptions, CapturedFrame, NetValue, Pvs, RULES_KEY, WEAPON_KEY_BASE, capture_record,
    weapon_key,
};
use crate::random::UniformRandomStream;
use crate::types::{NO_ENTITY, TraceResult, UserCmd, WORLD_ENTITY};
use crate::{QAngle, Vec3};
use source_formats::keyvalues::BspEntity;
use std::collections::HashMap;
use std::sync::Arc;

/// Seconds before a freed slot may be used again.
pub const ENTITY_SLOT_REUSE_DELAY: f64 = 1.0;
const DIST_EPSILON: f64 = 0.03125;

/// Classes CleanUpMap never makes again.
const PRESERVED_CLASSNAMES: [&str; 22] = [
    "worldspawn",
    "player",
    "tf_gamerules",
    "tf_team",
    "tf_team_manager",
    "tf_player_manager",
    "tf_objective_resource",
    "keyframe_rope",
    "move_rope",
    "tf_logic_training",
    "tf_logic_training_mode",
    "tf_logic_bonusround",
    "tf_logic_medieval",
    "tf_logic_cp_timer",
    "vote_controller",
    "monster_resource",
    "entity_rocket",
    "entity_carrier",
    "entity_sign",
    "entity_saucer",
    "entity_soldier_statue",
    "tf_viewmodel",
];

/// The map half of collision.
pub enum Map {
    /// No brush entities that move (the box world of the tests).
    Still(Box<dyn CollisionWorld + Send>),
    Brushes(Box<dyn MapWorld + Send>),
}

impl Map {
    fn collision(&self) -> &dyn CollisionWorld {
        match self {
            Map::Still(w) => w.as_ref(),
            Map::Brushes(w) => w.as_ref(),
        }
    }

    fn brushes(&mut self) -> Option<&mut (dyn MapWorld + Send + 'static)> {
        match self {
            Map::Still(_) => None,
            Map::Brushes(w) => Some(w.as_mut()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WorldOptions {
    pub seed: i32,
    pub friendly_fire: bool,
    /// tf_weapon_criticals.
    pub random_crits: bool,
    pub preround_push_from_damage: bool,
    /// False for a predicting client: no authoritative damage, spawning or events.
    pub is_server: bool,
    pub lag_compensation: bool,
    /// The tick the world starts on.
    pub start_tick: i64,
}

impl Default for WorldOptions {
    fn default() -> Self {
        Self {
            seed: 1,
            friendly_fire: false,
            random_crits: true,
            preround_push_from_damage: false,
            is_server: true,
            lag_compensation: true,
            start_tick: 0,
        }
    }
}

struct Slot {
    core: EntityCore,
    /// Taken out while one of its methods runs.
    class: Option<Box<dyn Class>>,
}

/// Makes a class for a classname.
pub type Factory = fn() -> Box<dyn Class>;

/// What another game keeps on the world.
pub type GameState = Box<dyn std::any::Any + Send>;

/// What another game on this world does with its players (Counter-Strike). TF2's own are built in.
pub trait PlayerGame: Send + Sync {
    /// One player's tick: the queued commands, then what the player does each tick.
    fn run_player(&self, world: &mut World, rules: &mut GameRules, id: i32);
    /// The rules' spawn; false when it could not.
    fn spawn_player(&self, world: &mut World, rules: &mut GameRules, id: i32) -> bool;
    fn take_damage(&self, world: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64;

    // The game's part of a checkpoint. Its classes have numbers from `checkpoint::GAME_CLASSES` up.
    fn save_class(&self, _class: &dyn Class) -> Result<(u8, Vec<u8>), CheckpointError> {
        Err(CheckpointError::UnknownClass)
    }
    fn load_class(&self, _world: &World, _tag: u8, _bytes: &[u8]) -> Result<Box<dyn Class>, CheckpointError> {
        Err(CheckpointError::UnknownClass)
    }
    /// One of the game's modes, by its name.
    fn mode(&self, _name: &str) -> Option<Arc<dyn GameMode>> {
        None
    }
    /// What the game keeps on the world (`World::game_state`).
    fn save_state(&self, _world: &World) -> Result<Vec<u8>, CheckpointError> {
        Ok(Vec::new())
    }
    fn load_state(&self, _world: &World, _bytes: &[u8]) -> Result<Option<GameState>, CheckpointError> {
        Ok(None)
    }
}

/// What to trace through, besides the map.
#[derive(Clone, Copy, Debug, Default)]
pub struct EntityFilter {
    /// Skipped, with what it owns and its owner.
    pub pass: Option<i32>,
    pub group: i32,
    /// Skip players and buildings of this team; 0 none.
    pub ignore_team: i32,
    pub ignore_players: bool,
}

/// CTFGameRules::ShouldCollide over CGameRules::ShouldCollide: the group pairs.
pub fn should_collide_groups(mut g0: i32, mut g1: i32) -> bool {
    use collision_group as c;
    if g0 > g1 {
        std::mem::swap(&mut g0, &mut g1);
    }
    let rocket = g1 == c::TF_ROCKETS || g1 == c::TF_ROCKET_BUT_NOT_WITH_OTHER_ROCKETS;
    // CTFGameRules
    if g0 == c::PLAYER_MOVEMENT && (g1 == c::WEAPON || g1 == c::PROJECTILE) {
        return false;
    }
    if g0 == c::PLAYER && rocket {
        return true;
    }
    if rocket && matches!(g0, c::PLAYER_MOVEMENT | c::WEAPON | c::TF_GRENADES | c::PROJECTILE) {
        return false;
    }
    if (g0 == c::TF_ROCKETS || g0 == c::TF_ROCKET_BUT_NOT_WITH_OTHER_ROCKETS)
        && g1 == c::TF_ROCKET_BUT_NOT_WITH_OTHER_ROCKETS
    {
        return false;
    }
    if (g0 == c::PLAYER || g0 == c::PLAYER_MOVEMENT) && g1 == c::TF_GRENADES {
        return false;
    }
    if g1 == c::TF_RESPAWNROOMS {
        return g0 == c::PLAYER || g0 == c::PLAYER_MOVEMENT;
    }
    if g0 == c::TF_GRENADES && g1 == c::TF_GRENADES {
        return false;
    }
    if (g0 == c::PLAYER_MOVEMENT || g0 == c::PLAYER) && g1 == c::TF_COMBATOBJECT {
        return false;
    }
    // CGameRules
    if (g0 == c::PLAYER || g0 == c::PLAYER_MOVEMENT) && g1 == c::PUSHAWAY {
        return false;
    }
    if g0 == c::DEBRIS && g1 == c::PUSHAWAY {
        return true;
    }
    if g0 == c::IN_VEHICLE || g1 == c::IN_VEHICLE {
        return false;
    }
    if g1 == c::DOOR_BLOCKER && g0 != c::NPC {
        return false;
    }
    if g0 == c::PLAYER && g1 == c::PASSABLE_DOOR {
        return false;
    }
    if g0 == c::DEBRIS || g0 == c::DEBRIS_TRIGGER {
        return false;
    }
    if (g0 == c::DISSOLVING || g1 == c::DISSOLVING) && g0 != c::NONE {
        return false;
    }
    if g0 == c::INTERACTIVE_DEBRIS && matches!(g1, c::INTERACTIVE_DEBRIS | c::PLAYER_MOVEMENT | c::PLAYER) {
        return false;
    }
    if g0 == c::BREAKABLE_GLASS && g1 == c::BREAKABLE_GLASS {
        return false;
    }
    if g1 == c::INTERACTIVE && g0 != c::NONE {
        return false;
    }
    if g1 == c::PROJECTILE && matches!(g0, c::DEBRIS | c::WEAPON | c::PROJECTILE) {
        return false;
    }
    if g1 == c::WEAPON && matches!(g0, c::VEHICLE | c::PLAYER | c::NPC) {
        return false;
    }
    if g0 == c::VEHICLE_CLIP || g1 == c::VEHICLE_CLIP {
        return g0 == c::VEHICLE;
    }
    true
}

/// CM_ClipBoxToBrush against an entity's box grown by the hull.
fn clip_to_box(e: &EntityCore, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3, out: &mut TraceResult) {
    let bmin = [e.origin.x + e.mins.x - maxs.x, e.origin.y + e.mins.y - maxs.y, e.origin.z + e.mins.z - maxs.z];
    let bmax = [e.origin.x + e.maxs.x - mins.x, e.origin.y + e.maxs.y - mins.y, e.origin.z + e.maxs.z - mins.z];
    let mut enter_frac = -1.0;
    let mut leave_frac = 1.0;
    let (mut start_out, mut get_out) = (false, false);
    let mut hit_axis = 0;
    let mut hit_sign = 0.0;
    for plane in 0..6 {
        let axis = plane >> 1;
        let positive = plane & 1 == 0;
        let (s, en) = (start.get(axis), end.get(axis));
        let (d1, d2) = if positive { (s - bmax[axis], en - bmax[axis]) } else { (bmin[axis] - s, bmin[axis] - en) };
        if d2 > 0.0 {
            get_out = true;
        }
        if d1 > 0.0 {
            start_out = true;
        }
        if d1 > 0.0 && (d2 >= DIST_EPSILON || d2 >= d1) {
            return;
        }
        if d1 <= 0.0 && d2 <= 0.0 {
            continue;
        }
        if d1 > d2 {
            let f = (d1 - DIST_EPSILON) / (d1 - d2);
            if f > enter_frac {
                enter_frac = f;
                hit_axis = axis;
                hit_sign = if positive { 1.0 } else { -1.0 };
            }
        } else {
            let f = (d1 + DIST_EPSILON) / (d1 - d2);
            if f < leave_frac {
                leave_frac = f;
            }
        }
    }
    if !start_out {
        out.start_solid = true;
        if !get_out {
            out.all_solid = true;
        }
        out.fraction = 0.0;
        out.entity = e.id;
        out.contents = e.contents;
        out.end_pos = start;
        return;
    }
    if enter_frac < leave_frac && enter_frac > -1.0 && enter_frac < out.fraction {
        let f = if enter_frac < 0.0 { 0.0 } else { enter_frac };
        out.fraction = f;
        out.end_pos = Vec3::new(
            start.x + (end.x - start.x) * f,
            start.y + (end.y - start.y) * f,
            start.z + (end.z - start.z) * f,
        );
        out.plane.normal = Vec3::ZERO;
        out.plane.normal.set(hit_axis, hit_sign);
        out.plane.dist = if hit_sign > 0.0 { bmax[hit_axis] } else { -bmin[hit_axis] };
        out.entity = e.id;
        out.contents = e.contents;
        out.surface_flags = 0;
        out.surface_name = None;
        out.hit_group = 0;
    }
}

pub struct World {
    /// A client's, whose own player makes sounds and effects before the server says them.
    pub predicts: bool,
    pub options: WorldOptions,
    pub map: Map,
    /// The item schema beyond the stock table (`setItemCatalog`), installed by the host.
    pub catalog: std::sync::Arc<crate::game::items::schema::Catalog>,
    slots: Vec<Option<Slot>>,
    pub events: Vec<SimEvent>,
    pub lagcomp: LagCompensation,
    /// Inside a lag-compensation window.
    pub(super) rewinding: bool,
    /// The spawn point each team used last.
    pub last_spawn: HashMap<i32, i32>,
    pub queue: EventQueue,
    /// Taken out while it runs; code it calls is handed it.
    rules: Option<GameRules>,
    /// The server's random stream.
    pub random: UniformRandomStream,
    pub curtime: f64,
    pub tick_count: i64,
    /// sv_gravity, what tossed entities fall by.
    pub gravity: f64,
    serials: Vec<u32>,
    free_slots: Vec<(i32, f64)>,
    next_id: i32,
    /// The entities traces test boxes of.
    bbox: Vec<i32>,
    map_entities: Vec<BspEntity>,
    factories: HashMap<String, Factory>,
    first_round: bool,
    pub(super) touches: super::touch::Touches,
    /// What the control points, areas, rounds and timers share.
    pub objectives: super::objectives::Objectives,
    /// The rules' state and winner, as their last events said.
    round_state: i32,
    round_winner: i32,
    /// What the paths, trains and watchers share.
    pub trains: super::train::Trains,
    /// The buildings, in the order they were made.
    pub buildings: Vec<i32>,
    initial_model_solid: Vec<bool>,
    /// Another game's players, and what that game keeps on the world.
    pub game: Option<Arc<dyn PlayerGame>>,
    pub game_state: Option<GameState>,
}

impl World {
    /// A world over `map` with the entity lump's entities. `factories` are the classes a game adds.
    pub fn new(
        map: Map,
        entities: Vec<BspEntity>,
        options: WorldOptions,
        rules: RulesOptions,
        factories: &[(&str, Factory)],
    ) -> Self {
        let initial_model_solid = match &map {
            Map::Still(_) => Vec::new(),
            Map::Brushes(b) => (0..b.model_count()).map(|i| i > 0 && b.is_model_solid(i)).collect(),
        };
        let mut all: HashMap<String, Factory> = super::entities::factories().collect();
        all.insert("info_player_teamspawn".into(), || Box::<super::spawn::TeamSpawn>::default());
        all.insert("tf_ammo_pack".into(), || Box::<super::pickups::DroppedAmmoPack>::default());
        all.extend(super::objectives::factories().map(|(n, f)| (n.to_string(), f)));
        all.extend(super::projectiles::factories().map(|(n, f)| (n.to_string(), f)));
        all.extend(super::buildings::factories().map(|(n, f)| (n.to_string(), f)));
        all.extend(super::flags::FACTORIES.map(|(n, f)| (n.to_string(), f)));
        all.extend(super::train::FACTORIES.map(|(n, f)| (n.to_string(), f)));
        all.extend(factories.iter().map(|&(name, f)| (name.to_lowercase(), f)));
        let start = options.start_tick.max(0);
        let mut world = Self {
            predicts: false,
            options,
            catalog: Default::default(),
            map,
            slots: Vec::new(),
            events: Vec::new(),
            lagcomp: LagCompensation::default(),
            rewinding: false,
            last_spawn: HashMap::new(),
            queue: EventQueue::default(),
            rules: Some(GameRules::new(rules)),
            random: UniformRandomStream::new(options.seed),
            curtime: start as f64 * TICK_INTERVAL,
            tick_count: start,
            gravity: SV_GRAVITY,
            serials: Vec::new(),
            free_slots: Vec::new(),
            next_id: MAX_PLAYERS as i32 + 1,
            bbox: Vec::new(),
            map_entities: entities,
            factories: all,
            first_round: true,
            touches: Default::default(),
            objectives: super::objectives::Objectives::new(),
            round_state: 0,
            round_winner: 0,
            buildings: Vec::new(),
            trains: Default::default(),
            initial_model_solid,
            game: None,
            game_state: None,
        };
        world.lagcomp.enabled = options.lag_compensation;
        let mut worldspawn = EntityCore::new("worldspawn");
        worldspawn.preserved = true;
        world.add_at(worldspawn, Box::new(PointEntity), WORLD_ENTITY);
        world.with_rules(|w, rules| w.spawn_map_entities(rules, false));
        world
    }

    /// The round rules; `None` while they are running (their callbacks are handed them).
    pub fn rules(&self) -> Option<&GameRules> {
        self.rules.as_ref()
    }

    /// Runs `f` with the rules taken out of the world.
    pub fn with_rules<T>(&mut self, f: impl FnOnce(&mut World, &mut GameRules) -> T) -> T {
        let mut rules = self.rules.take().expect("the rules are not already out");
        let out = f(self, &mut rules);
        self.rules = Some(rules);
        out
    }

    // ── The entity list ──────────────────────────────────────────────────

    fn slot(&self, id: i32) -> Option<&Slot> {
        self.slots.get(usize::try_from(id).ok()?)?.as_ref()
    }

    fn slot_mut(&mut self, id: i32) -> Option<&mut Slot> {
        self.slots.get_mut(usize::try_from(id).ok()?)?.as_mut()
    }

    /// The live entity in a slot.
    pub fn entity(&self, id: i32) -> Option<&EntityCore> {
        self.slot(id).map(|s| &s.core).filter(|c| !c.removed)
    }

    pub fn entity_mut(&mut self, id: i32) -> Option<&mut EntityCore> {
        self.slot_mut(id).map(|s| &mut s.core).filter(|c| !c.removed)
    }

    /// The entity a handle refers to, while it lives.
    pub fn get(&self, h: Handle) -> Option<&EntityCore> {
        self.entity(h.id).filter(|c| c.serial == h.serial)
    }

    /// The entity's own state, `None` when it is another class or running.
    pub fn class<T: Class>(&self, id: i32) -> Option<&T> {
        self.slot(id)?.class.as_ref()?.as_any().downcast_ref()
    }

    pub fn class_mut<T: Class>(&mut self, id: i32) -> Option<&mut T> {
        self.slot_mut(id)?.class.as_mut()?.as_any_mut().downcast_mut()
    }

    /// Reads an entity's class; `None` when it is gone or running.
    pub fn with_volume<T>(&self, id: i32, f: impl FnOnce(&dyn Class) -> T) -> Option<T> {
        self.slot(id).filter(|s| !s.core.removed)?.class.as_deref().map(f)
    }

    pub(super) fn bbox_entities(&self) -> &[i32] {
        &self.bbox
    }

    pub fn handle_of(&self, id: i32) -> Option<Handle> {
        self.slot(id).map(|s| s.core.handle())
    }

    /// The rules' state and winning team, for what runs without the rules.
    pub(super) fn round_outcome(&self) -> (i32, i32) {
        (self.round_state, self.round_winner)
    }

    pub fn start_touch(&mut self, rules: &mut GameRules, id: i32, other: i32) {
        if self.is_base_object(id) {
            return super::buildings::start_touch(self, id, other);
        }
        self.call(id, |c, w| c.start_touch(w, rules, id, other));
    }

    pub fn touch(&mut self, rules: &mut GameRules, id: i32, other: i32) {
        if self.is_base_object(id) {
            return super::buildings::touch(self, id, other);
        }
        self.call(id, |c, w| c.touch(w, rules, id, other));
    }

    pub fn end_touch(&mut self, rules: Option<&mut GameRules>, id: i32, other: i32) {
        if self.is_base_object(id) {
            return super::buildings::end_touch(self, id, other);
        }
        self.call(id, |c, w| c.end_touch(w, rules, id, other));
    }

    /// TakeHealth on any entity; `over` is DMG_IGNORE_MAXHEALTH.
    pub fn take_health(&mut self, id: i32, amount: f64, over: bool) -> f64 {
        if self.is_player(id) {
            return player::take_health(self, id, amount, over);
        }
        let Some(e) = self.entity_mut(id).filter(|e| e.take_damage != DAMAGE_NO) else { return 0.0 };
        let max = if e.max_health > 0.0 { e.max_health } else { f64::INFINITY };
        let before = e.health;
        e.health = js::min(max, e.health + amount);
        e.health - before
    }

    // ── Players ──────────────────────────────────────────────────────────

    /// The live TF2 player with this id.
    pub fn tf_player(&self, id: i32) -> Option<&Player> {
        self.slot(id).filter(|s| !s.core.removed)?.class.as_ref()?.as_any().downcast_ref()
    }

    pub fn tf_player_mut(&mut self, id: i32) -> Option<&mut Player> {
        self.slot_mut(id).filter(|s| !s.core.removed)?.class.as_mut()?.as_any_mut().downcast_mut()
    }

    pub fn is_base_object(&self, id: i32) -> bool {
        self.slot(id).is_some_and(|s| s.class.as_ref().is_some_and(|c| c.is_base_object()))
    }

    /// Adds a player in the first free player slot; `None` when the server is full.
    pub fn add_player(&mut self, name: &str, bot: bool) -> Option<i32> {
        let id = (1..=MAX_PLAYERS as i32).find(|&i| self.entity(i).is_none())?;
        let mut core = EntityCore::new("player");
        core.preserved = true;
        core.flags |= FL_CLIENT;
        core.contents = CONTENTS_SOLID | CONTENTS_MONSTER;
        core.collision_group = collision_group::PLAYER;
        core.mins = VEC_HULL_MIN;
        core.maxs = VEC_HULL_MAX;
        if bot {
            core.flags |= FL_FAKECLIENT;
        }
        let mut player = Player::new(name);
        player.is_bot = bot;
        self.add_at(core, Box::new(player), id);
        self.lagcomp.reset(id as usize);
        if !self.bbox.contains(&id) {
            self.bbox.push(id);
        }
        Some(id)
    }

    /// Adds another game's player in the first free player slot; its class sets the body (`Class::init`).
    pub fn add_player_class(&mut self, mut class: Box<dyn Class>, bot: bool) -> Option<i32> {
        let id = (1..=MAX_PLAYERS as i32).find(|&i| self.entity(i).is_none())?;
        let mut core = EntityCore::new("player");
        core.preserved = true;
        core.flags |= FL_CLIENT | if bot { FL_FAKECLIENT } else { 0 };
        core.contents = CONTENTS_SOLID | CONTENTS_MONSTER;
        core.collision_group = collision_group::PLAYER;
        class.init(&mut core);
        self.add_at(core, class, id);
        self.lagcomp.reset(id as usize);
        if !self.bbox.contains(&id) {
            self.bbox.push(id);
        }
        Some(id)
    }

    /// Any game's player: its movement and where it looks.
    pub fn player_body(&mut self, id: i32) -> Option<(&mut super::movement::MoveState, &mut QAngle)> {
        self.slot_mut(id).filter(|s| !s.core.removed)?.class.as_mut()?.player_body()
    }

    /// A player leaves (removePlayer): the living die, their projectiles go, the slot is free.
    pub fn remove_player(&mut self, id: i32) {
        if self.tf_player(id).is_none() {
            return;
        }
        if self.is_alive(id) {
            self.with_rules(|w, rules| player::commit_suicide(w, rules, id, false));
        }
        for other in self.ids() {
            if self.building(other).is_some_and(|b| b.o.builder == id) {
                self.with_rules(|w, rules| super::buildings::detonate(w, rules, other));
            } else if self.entity(other).is_some_and(|e| e.owner == id) && self.is_projectile(other) {
                self.remove(other);
            }
        }
        self.remove(id);
        self.lagcomp.reset(id as usize);
    }

    fn is_projectile(&self, id: i32) -> bool {
        self.class::<super::physics::BaseProjectile>(id).is_some()
            || self.class::<super::projectiles::Rocket>(id).is_some()
            || self.class::<super::projectiles::Syringe>(id).is_some()
            || self.class::<super::projectiles::Pipebomb>(id).is_some()
            || self.class::<super::buildings::SentryRocket>(id).is_some()
    }

    /// Queues a command for the player's next tick.
    pub fn queue_command(&mut self, id: i32, cmd: UserCmd) {
        if let Some(p) = self.tf_player_mut(id) {
            p.pending_cmds.push(cmd);
        }
    }

    fn run_players(&mut self, rules: &mut GameRules) {
        for id in 1..=MAX_PLAYERS as i32 {
            if self.tf_player(id).is_none()
                && self.entity(id).is_some()
                && let Some(game) = self.game.clone()
            {
                game.run_player(self, rules, id);
            }
            let Some(p) = self.tf_player_mut(id) else { continue };
            let mut cmds = std::mem::take(&mut p.pending_cmds);
            if cmds.is_empty() {
                let mut repeat = p.last_cmd;
                repeat.weapon_select = 0;
                cmds.push(repeat);
            }
            // The newest, when a burst arrives.
            let start = cmds.len().saturating_sub(player::MAX_CMDS_PER_TICK);
            let frozen = self.tf_player(id).is_some_and(|p| p.frozen);
            for cmd in &cmds[start..] {
                if frozen || self.entity(id).is_none() {
                    break;
                }
                player::run_command(self, rules, id, cmd);
            }
            if let Some(e) = self.entity_mut(id) {
                e.flags &= !FL_BASEVELOCITY;
                e.base_velocity = Vec3::ZERO;
            } else {
                continue;
            }
            player::server_think(self, rules, id);
            let now = self.curtime;
            if let Some(p) = self.tf_player_mut(id)
                && p.life_state == LIFE_DYING
                && now >= p.death_time + player::TF_DEATH_ANIMATION_TIME
            {
                p.life_state = LIFE_DEAD;
            }
        }
    }

    /// A line against the map and brush entities only (a blast's line of sight).
    pub fn trace_line_world_only(&self, start: Vec3, end: Vec3, mask: u32, out: &mut TraceResult) {
        let filter = |id: i32, _: u32| self.entity(id).is_none_or(|_| !self.is_player(id));
        self.map.collision().trace_line(start, end, mask, Some(&filter), out);
    }

    /// What can take damage with a box within `radius` of `center`.
    pub fn entities_in_sphere(&self, center: Vec3, radius: f64) -> Vec<i32> {
        let near = |e: &EntityCore| {
            (0..3).all(|a| {
                let c = center.get(a);
                c >= e.origin.get(a) + e.mins.get(a) - radius && c <= e.origin.get(a) + e.maxs.get(a) + radius
            })
        };
        self.slots
            .iter()
            .flatten()
            .map(|s| &s.core)
            .filter(|e| !e.removed && e.take_damage != DAMAGE_NO && e.id != WORLD_ENTITY)
            .filter(|e| !(self.is_player(e.id) && !self.is_alive(e.id)))
            .filter(|e| near(e))
            .map(|e| e.id)
            .collect()
    }

    /// Whether a living player other than `ignore` overlaps the box.
    pub fn any_player_in_box(&self, mins: Vec3, maxs: Vec3, ignore: i32) -> bool {
        (1..=MAX_PLAYERS as i32).filter(|&i| i != ignore && self.is_alive(i) && self.is_player(i)).any(|i| {
            self.entity(i).is_some_and(|e| {
                (0..3).all(|a| {
                    mins.get(a) < e.origin.get(a) + e.maxs.get(a) && maxs.get(a) > e.origin.get(a) + e.mins.get(a)
                })
            })
        })
    }

    /// The ids of every live entity, ascending.
    pub fn ids(&self) -> Vec<i32> {
        self.slots.iter().flatten().filter(|s| !s.core.removed).map(|s| s.core.id).collect()
    }

    fn add_at(&mut self, mut core: EntityCore, class: Box<dyn Class>, id: i32) -> i32 {
        let at = id as usize;
        if at >= self.serials.len() {
            self.serials.resize(at + 1, 0);
        }
        self.serials[at] += 1;
        core.id = id;
        core.serial = self.serials[at];
        core.spawn_time = self.curtime;
        let solid = core.solid != SOLID_NONE;
        if at >= self.slots.len() {
            self.slots.resize_with(at + 1, || None);
        }
        self.slots[at] = Some(Slot { core, class: Some(class) });
        if solid {
            self.bbox.push(id);
        }
        id
    }

    fn allocate_id(&mut self) -> i32 {
        let now = self.curtime;
        match self.free_slots.iter().position(|s| s.1 <= now) {
            Some(i) => self.free_slots.remove(i).0,
            None => {
                self.next_id += 1;
                self.next_id - 1
            }
        }
    }

    fn create(&self, classname: &str) -> Box<dyn Class> {
        match self.factories.get(classname) {
            Some(f) => f(),
            None => Box::new(PointEntity),
        }
    }

    /// Adds an entity of a classname, not spawned yet.
    pub fn add(&mut self, classname: &str) -> i32 {
        let classname = classname.to_lowercase();
        let class = self.create(&classname);
        self.add_class(&classname, class)
    }

    /// Adds an entity with a class of the caller's.
    pub fn add_class(&mut self, classname: &str, mut class: Box<dyn Class>) -> i32 {
        let mut core = EntityCore::new(classname);
        class.init(&mut core);
        let id = self.allocate_id();
        self.add_at(core, class, id)
    }

    /// Spawns and activates an added entity.
    pub fn dispatch_spawn(&mut self, rules: &mut GameRules, id: i32) {
        self.spawn_call(rules, id);
        if self.entity(id).is_some() {
            self.activate_call(rules, id);
        }
    }

    // ── Physics ──────────────────────────────────────────────────────────

    pub fn solid_mask(&self, id: i32) -> u32 {
        self.slot(id).and_then(|s| Some(s.class.as_ref()?.solid_mask(&s.core))).unwrap_or(MASK_SOLID)
    }

    pub fn is_player(&self, id: i32) -> bool {
        self.player(id).is_some()
    }

    pub fn is_alive(&self, id: i32) -> bool {
        self.slot(id).is_some_and(|s| !s.core.removed && s.class.as_ref().is_none_or(|c| c.alive()))
    }

    pub fn resolve_fly_custom(&mut self, rules: &mut GameRules, id: i32, trace: &TraceResult, dt: f64) {
        self.call(id, |c, w| c.resolve_fly_collision(w, rules, id, trace, dt));
    }

    /// PhysicsImpact: both entities' touch.
    pub fn physics_impact(&mut self, rules: &mut GameRules, mover: i32, other: i32, trace: &TraceResult) {
        let player = self.is_player(other).then_some(other);
        if let Some(slot) = self.slot_mut(mover)
            && let Some(class) = &mut slot.class
        {
            class.impact(trace, player);
        }
        self.call(mover, |c, w| c.touch(w, rules, mover, other));
        if self.entity(other).is_some() && self.entity(mover).is_some() && other != WORLD_ENTITY {
            self.call(other, |c, w| c.touch(w, rules, other, mover));
        }
    }

    pub fn on_player_pushed(&mut self, id: i32) {
        if let Some(slot) = self.slot_mut(id)
            && let Some(class) = &mut slot.class
        {
            class.pushed();
        }
    }

    pub fn box_touches_brush_entity(&self, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        let Some(e) = self.entity(id) else { return false };
        if let Map::Brushes(b) = &self.map
            && e.bsp_model > 0
        {
            return b.box_touches_model(e.bsp_model as usize, mins, maxs);
        }
        mins.x < e.origin.x + e.maxs.x
            && maxs.x > e.origin.x + e.mins.x
            && mins.y < e.origin.y + e.maxs.y
            && maxs.y > e.origin.y + e.mins.y
            && mins.z < e.origin.z + e.maxs.z
            && maxs.z > e.origin.z + e.mins.z
    }

    /// Runs one of an entity's methods with its class taken out. `None` when there is no such class.
    fn call<T>(&mut self, id: i32, f: impl FnOnce(&mut Box<dyn Class>, &mut World) -> T) -> Option<T> {
        let mut class = self.slot_mut(id)?.class.take()?;
        let serial = self.slot(id).map(|s| s.core.serial);
        let out = f(&mut class, self);
        if let Some(slot) = self.slot_mut(id)
            && Some(slot.core.serial) == serial
        {
            slot.class = Some(class);
        }
        Some(out)
    }

    fn spawn_call(&mut self, rules: &mut GameRules, id: i32) {
        if self.is_base_object(id) {
            return super::buildings::spawn(self, rules, id);
        }
        self.call(id, |c, w| c.spawn(w, rules, id));
    }

    fn activate_call(&mut self, rules: &mut GameRules, id: i32) {
        self.call(id, |c, w| c.activate(w, rules, id));
    }

    /// Makes, adds, sets up, spawns and activates an entity.
    pub fn spawn_entity(&mut self, rules: &mut GameRules, classname: &str, init: impl FnOnce(&mut EntityCore)) -> i32 {
        let id = self.add(classname);
        self.finish_spawn(rules, id, init);
        id
    }

    /// `spawn_entity` with a class of the caller's.
    pub fn spawn_entity_class(
        &mut self,
        rules: &mut GameRules,
        classname: &str,
        class: Box<dyn Class>,
        init: impl FnOnce(&mut EntityCore),
    ) -> i32 {
        let id = self.add_class(classname, class);
        self.finish_spawn(rules, id, init);
        id
    }

    fn finish_spawn(&mut self, rules: &mut GameRules, id: i32, init: impl FnOnce(&mut EntityCore)) {
        if let Some(core) = self.entity_mut(id) {
            init(core);
        }
        self.spawn_call(rules, id);
        if self.entity(id).is_some() {
            self.activate_call(rules, id);
        }
        if self.entity(id).is_some_and(|e| e.solid != SOLID_NONE && e.bsp_model <= 0) && !self.bbox.contains(&id) {
            self.bbox.push(id);
        }
    }

    /// Runs `f` on the entity's own class, taken out while it does; `None` when it is not a `T` or is already out.
    pub fn with_class<T: Class, R>(&mut self, id: i32, f: impl FnOnce(&mut T, &mut World) -> R) -> Option<R> {
        self.class::<T>(id)?;
        self.call(id, |c, w| c.as_any_mut().downcast_mut::<T>().map(|c| f(c, w))).flatten()
    }

    /// UTIL_Remove. The slot may be used again after a second.
    pub fn remove(&mut self, id: i32) {
        if id == WORLD_ENTITY || self.entity(id).is_none() {
            return;
        }
        let Some((handle, model)) = self.slot_mut(id).map(|s| {
            s.core.removed = true;
            (s.core.handle(), s.core.bsp_model)
        }) else {
            return;
        };
        let mut rules = self.rules.take();
        self.end_touches_of(handle, rules.as_mut());
        if self.is_trigger_volume(handle) {
            for e in self.take_links(handle) {
                self.end_touch(rules.as_mut(), id, e.id);
            }
            self.unregister_trigger(handle);
        }
        if rules.is_some() {
            self.rules = rules;
        }
        if self.is_base_object(id) {
            super::buildings::on_remove(self, id);
        } else {
            self.call(id, |c, w| c.on_remove(w, id));
        }
        if model > 0
            && let Some(b) = self.map.brushes()
        {
            b.set_model_solid(model as usize, false);
        }
        if id <= MAX_PLAYERS as i32 {
            self.lagcomp.reset(id as usize);
        }
        if id > MAX_PLAYERS as i32 {
            self.free_slots.push((id, self.curtime + ENTITY_SLOT_REUSE_DELAY));
        }
    }

    // ── Map entities ─────────────────────────────────────────────────────

    fn spawn_map_entities(&mut self, rules: &mut GameRules, again: bool) {
        let lump = std::mem::take(&mut self.map_entities);
        let mut created = Vec::new();
        for kv in &lump {
            let cls = kv.classname().to_lowercase();
            if cls == "worldspawn" {
                if let Some(core) = self.entity_mut(WORLD_ENTITY) {
                    core.kv = Some(kv.clone());
                }
                continue;
            }
            if cls == "player" || cls.is_empty() || (again && PRESERVED_CLASSNAMES.contains(&cls.as_str())) {
                continue;
            }
            let id = self.add(&cls);
            self.apply_key_values(id, kv);
            created.push(id);
        }
        self.map_entities = lump;
        for &id in &created {
            if self.entity(id).is_some() {
                self.spawn_call(rules, id);
            }
        }
        for &id in &created {
            if self.entity(id).is_some() {
                self.activate_call(rules, id);
            }
        }
        self.rebuild_bbox();
    }

    fn apply_key_values(&mut self, id: i32, kv: &BspEntity) {
        let Some(slot) = self.slot_mut(id) else { return };
        slot.core.kv = Some(kv.clone());
        slot.core.from_map = true;
        let Some(class) = &mut slot.class else { return };
        for (k, v) in &kv.props {
            if is_output_key(k, v) {
                slot.core.output_mut(k).actions.push(parse_output_action(v));
            } else {
                class.key_value(&mut slot.core, &k.to_lowercase(), v);
            }
        }
    }

    /// CleanUpMap: all but the preserved go, the queue empties and the lump's entities are made again.
    fn clean_up(&mut self, rules: &mut GameRules) {
        if self.first_round {
            self.first_round = false;
            return;
        }
        for id in self.ids() {
            let keep = self.entity(id).is_some_and(|e| {
                e.preserved || id == WORLD_ENTITY || PRESERVED_CLASSNAMES.contains(&e.classname.as_str())
            });
            if !keep && self.entity(id).is_some_and(|e| e.classname != "player") {
                self.remove(id);
            }
        }
        self.queue.clear();
        // Which spawn each team used last is forgotten with the map (SpawnSystem.reset).
        self.last_spawn.clear();
        for s in &mut self.free_slots {
            s.1 = self.curtime;
        }
        self.spawn_map_entities(rules, true);
        self.last_spawn.clear();
    }

    // ── Base behaviour ───────────────────────────────────────────────────

    pub fn base_spawn(&mut self, _rules: &mut GameRules, id: i32) {
        if self.entity(id).is_some_and(|e| e.bsp_model > 0) {
            self.apply_brush_model_bounds(id);
        }
    }

    pub fn base_activate(&mut self, _rules: &mut GameRules, id: i32) {
        let Some(name) = self.entity(id).map(|e| e.parent_name.clone()).filter(|n| !n.is_empty()) else { return };
        if let Some(parent) = self.find_by_name(&name, None, None, None).first().copied() {
            self.set_parent(id, Some(parent));
        }
    }

    pub fn set_parent(&mut self, id: i32, parent: Option<i32>) {
        let parent = parent.and_then(|p| self.entity(p)).map(|p| (p.id, p.origin, p.angles));
        let Some(e) = self.entity_mut(id) else { return };
        match parent {
            None => e.parent = NO_ENTITY,
            Some((pid, origin, angles)) => {
                e.parent = pid;
                e.parent_offset = e.origin - origin;
                e.parent_angles_at_set = angles;
                e.angles_at_set = e.angles;
            }
        }
    }

    /// Queues what is connected to an output of `id`.
    pub fn fire_output(&mut self, id: i32, name: &str, activator: Option<Handle>, value: &str, delay: f64) {
        let now = self.curtime;
        let Some(slot) = self.slots.get_mut(id.max(0) as usize).and_then(Option::as_mut) else { return };
        let caller = Some(slot.core.handle());
        if let Some(o) = slot.core.outputs.iter_mut().find(|o| o.name.eq_ignore_ascii_case(name)) {
            o.fire(&mut self.queue, now, activator, caller, value, delay);
        }
    }

    /// Queues an input for one entity.
    pub fn add_event_to(&mut self, id: i32, input: &str, value: &str, delay: f64, from: Option<Handle>) {
        let Some(target) = self.entity(id).map(EntityCore::handle) else { return };
        self.queue.insert(QueuedEvent {
            fire_time: self.curtime + delay,
            target: Target::Entity(target),
            input: input.to_owned(),
            value: value.to_owned(),
            activator: from,
            caller: from,
        });
    }

    /// Queues an input by name.
    pub fn add_event(&mut self, target: &str, input: &str, value: &str, delay: f64, activator: Option<Handle>) {
        self.queue.insert(QueuedEvent {
            fire_time: self.curtime + delay,
            target: Target::Name(target.to_owned()),
            input: input.to_owned(),
            value: value.to_owned(),
            activator,
            caller: None,
        });
    }

    /// AcceptInput on one entity.
    pub fn accept_input(
        &mut self,
        rules: &mut GameRules,
        id: i32,
        input: &str,
        value: &str,
        activator: Option<Handle>,
        caller: Option<Handle>,
    ) -> bool {
        let name = input.to_lowercase();
        let input = Input { name: &name, value, activator, caller };
        // A player has no inputs of its own, and stays in its slot: SetHealth hurts it.
        if self.tf_player(id).is_some() || (self.game.is_some() && self.is_player(id)) || self.is_base_object(id) {
            return self.base_accept_input(rules, id, input);
        }
        match self.call(id, |c, w| c.accept_input(w, rules, id, input)) {
            Some(handled) => handled,
            // The entity is inside one of its own methods.
            None => self.base_accept_input(rules, id, input),
        }
    }

    pub fn base_accept_input(&mut self, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let value = input.value;
        let Some(e) = self.entity_mut(id) else { return false };
        match input.name {
            "kill" => self.remove(id),
            "killhierarchy" => {
                for child in self.ids() {
                    if self.entity(child).is_some_and(|c| c.parent == id) {
                        self.accept_input(rules, child, "KillHierarchy", "", input.activator, input.caller);
                    }
                }
                self.remove(id);
            }
            "addoutput" => match parse_add_output(value) {
                Some((output, action)) => e.output_mut(output).actions.push(action),
                None => {
                    if let Some(sp) = value.find(' ').filter(|&i| i > 0) {
                        let key = value[..sp].to_lowercase();
                        let v = value[sp + 1..].trim();
                        if let Some(slot) = self.slot_mut(id) {
                            match &mut slot.class {
                                Some(c) => c.key_value(&mut slot.core, &key, v),
                                None => base_key_value(&mut slot.core, &key, v),
                            };
                        }
                    }
                }
            },
            "fireuser1" => self.fire_output(id, "OnUser1", input.activator, "", 0.0),
            "fireuser2" => self.fire_output(id, "OnUser2", input.activator, "", 0.0),
            "fireuser3" => self.fire_output(id, "OnUser3", input.activator, "", 0.0),
            "fireuser4" => self.fire_output(id, "OnUser4", input.activator, "", 0.0),
            "setparent" => {
                let parent = if value.is_empty() {
                    None
                } else {
                    self.find_by_name(value, Some(id), input.activator, input.caller).first().copied()
                };
                self.set_parent(id, parent);
            }
            "clearparent" => self.set_parent(id, None),
            "setteam" | "setteamnum" => e.team = atoi(value) as i32,
            "alpha" => e.render_alpha = atoi(value).clamp(0.0, 255.0),
            "color" => {
                base_key_value(e, "rendercolor", value);
            }
            "disabledraw" => e.effects |= EF_NODRAW,
            "enabledraw" => e.effects &= !EF_NODRAW,
            "skin" => e.skin = atoi(value),
            "sethealth" => {
                let target = atoi(value);
                if e.take_damage == DAMAGE_NO {
                    e.health = target;
                } else if target > e.health {
                    let max = if e.max_health > 0.0 { e.max_health } else { f64::INFINITY };
                    e.health = js::min(max, e.health + (target - e.health));
                } else if target < e.health {
                    let info = DamageInfo {
                        attacker: id,
                        inflictor: id,
                        damage: e.health - target,
                        damage_type: DMG_GENERIC,
                        ..DamageInfo::default()
                    };
                    self.apply_damage(rules, id, &info);
                }
            }
            "addhealth" => e.health += atoi(value),
            "removehealth" => e.health -= atoi(value),
            _ => return false,
        }
        true
    }

    /// TakeDamage. Authoritative only.
    pub fn apply_damage(&mut self, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
        if !self.options.is_server || self.entity(id).is_none() {
            return 0.0;
        }
        if self.tf_player(id).is_some() {
            return player::on_take_damage(self, rules, id, info);
        }
        if self.is_player(id)
            && let Some(game) = self.game.clone()
        {
            return game.take_damage(self, rules, id, info);
        }
        if self.is_base_object(id) {
            return super::buildings::on_take_damage(self, rules, id, info);
        }
        self.call(id, |c, w| c.on_take_damage(w, rules, id, info)).unwrap_or(0.0)
    }

    pub fn base_take_damage(&mut self, _rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
        let Some(e) = self.entity_mut(id) else { return 0.0 };
        if e.take_damage == DAMAGE_NO || e.take_damage == DAMAGE_EVENTS_ONLY {
            return 0.0;
        }
        e.health -= info.damage;
        if e.health <= 0.0 {
            e.take_damage = DAMAGE_NO;
            self.remove(id);
        }
        info.damage
    }

    // ── Names ────────────────────────────────────────────────────────────

    /// FindEntityByName, with `!self`, `!activator`, `!caller`, `!player` and a trailing `*`.
    pub fn find_by_name(
        &self,
        name: &str,
        searching: Option<i32>,
        activator: Option<Handle>,
        caller: Option<Handle>,
    ) -> Vec<i32> {
        if name.is_empty() {
            return Vec::new();
        }
        let lower = name.to_lowercase();
        if name.starts_with('!') {
            let found = match lower.as_str() {
                "!self" => searching,
                "!activator" => activator.and_then(|h| self.get(h)).map(|e| e.id),
                "!caller" => caller.and_then(|h| self.get(h)).map(|e| e.id),
                "!player" | "!pvsplayer" => (1..=MAX_PLAYERS as i32).find(|&i| self.entity(i).is_some()),
                _ => None,
            };
            return found.filter(|&i| self.entity(i).is_some()).into_iter().collect();
        }
        let live = self.slots.iter().flatten().filter(|s| !s.core.removed);
        match lower.strip_suffix('*') {
            Some(prefix) => live
                .filter(|s| !s.core.targetname_lower().is_empty() && s.core.targetname_lower().starts_with(prefix))
                .map(|s| s.core.id)
                .collect(),
            None => live.filter(|s| s.core.targetname_lower() == lower).map(|s| s.core.id).collect(),
        }
    }

    pub fn find_by_classname(&self, classname: &str) -> Vec<i32> {
        let lower = classname.to_lowercase();
        let live = self.slots.iter().flatten().filter(|s| !s.core.removed);
        match lower.strip_suffix('*') {
            Some(prefix) => live.filter(|s| s.core.classname.starts_with(prefix)).map(|s| s.core.id).collect(),
            None => live.filter(|s| s.core.classname == lower).map(|s| s.core.id).collect(),
        }
    }

    fn service_queue(&mut self, rules: &mut GameRules) {
        let now = self.curtime;
        for _ in 0..MAX_EVENTS_PER_SERVICE {
            let Some(ev) = self.queue.pop_due(now) else { break };
            let activator = ev.activator.filter(|&h| self.get(h).is_some());
            let caller = ev.caller.filter(|&h| self.get(h).is_some());
            let targets = match &ev.target {
                Target::Entity(h) => self.get(*h).map(|e| e.id).into_iter().collect(),
                Target::Name(name) if name.is_empty() => Vec::new(),
                Target::Name(name) => {
                    let by_name = self.find_by_name(name, caller.map(|h| h.id), activator, caller);
                    if by_name.is_empty() { self.find_by_classname(name) } else { by_name }
                }
            };
            for id in targets {
                if self.entity(id).is_some() {
                    self.accept_input(rules, id, &ev.input, &ev.value, activator, caller);
                }
            }
        }
    }

    // ── The tick ─────────────────────────────────────────────────────────

    /// One server tick.
    pub fn step(&mut self) {
        self.tick_count += 1;
        self.curtime = self.tick_count as f64 * TICK_INTERVAL;
        self.rebuild_bbox();
        self.with_rules(|w, rules| {
            w.trains.in_overtime = rules.in_overtime;
            w.run_players(rules);
            // Thinks and physics. Entities made on the way think this tick too, as the list grows.
            let mut i = MAX_PLAYERS + 1;
            while i < w.slots.len() {
                let id = i as i32;
                i += 1;
                let Some(e) = w.entity(id) else { continue };
                if e.next_think >= 0.0 && e.next_think <= w.curtime + 1e-9 {
                    if let Some(e) = w.entity_mut(id) {
                        e.next_think = -1.0;
                    }
                    if w.is_base_object(id) {
                        super::buildings::think(w, rules, id);
                    } else {
                        w.call(id, |c, w| c.think(w, rules, id));
                    }
                }
                let Some(e) = w.entity(id) else { continue };
                if e.parent != NO_ENTITY {
                    w.follow_parent(id);
                } else if is_toss_move_type(e.move_type) {
                    if let Some(e) = w.entity_mut(id) {
                        e.flags &= !FL_BASEVELOCITY;
                    }
                    physics_toss(w, rules, id, TICK_INTERVAL);
                    if let Some(e) = w.entity_mut(id) {
                        e.base_velocity = Vec3::ZERO;
                    }
                }
            }
            w.update_touches(rules);
            rules.think(w);
            w.service_queue(rules);
        });
        super::hitscan::record_players(self);
    }

    fn follow_parent(&mut self, id: i32) {
        let Some(e) = self.entity(id) else { return };
        let Some((porigin, pa)) = self.entity(e.parent).map(|p| (p.origin, p.angles)) else {
            if let Some(e) = self.entity_mut(id) {
                e.parent = NO_ENTITY;
            }
            return;
        };
        let pa0 = e.parent_angles_at_set;
        let o = e.parent_offset;
        let at_set = e.angles_at_set;
        let turned = (pa != pa0).then(|| {
            let m0 = angle_matrix(pa0);
            let m1 = angle_matrix(pa);
            // local = M0ᵀ · offset; world = M1 · local.
            let lx = m0[0] * o.x + m0[3] * o.y + m0[6] * o.z;
            let ly = m0[1] * o.x + m0[4] * o.y + m0[7] * o.z;
            let lz = m0[2] * o.x + m0[5] * o.y + m0[8] * o.z;
            let origin = Vec3::new(
                porigin.x + m1[0] * lx + m1[1] * ly + m1[2] * lz,
                porigin.y + m1[3] * lx + m1[4] * ly + m1[5] * lz,
                porigin.z + m1[6] * lx + m1[7] * ly + m1[8] * lz,
            );
            // R = M1 · M0ᵀ · R0.
            let r0 = angle_matrix(at_set);
            let mut local = [0.0; 9];
            for r in 0..3 {
                for c in 0..3 {
                    local[r * 3 + c] = m0[r] * r0[c] + m0[3 + r] * r0[3 + c] + m0[6 + r] * r0[6 + c];
                }
            }
            let mut out = [0.0; 9];
            for r in 0..3 {
                for c in 0..3 {
                    out[r * 3 + c] = m1[r * 3] * local[c] + m1[r * 3 + 1] * local[3 + c] + m1[r * 3 + 2] * local[6 + c];
                }
            }
            (origin, matrix_angles(&out))
        });
        let Some(e) = self.entity_mut(id) else { return };
        match turned {
            Some((origin, angles)) => {
                e.origin = origin;
                e.angles = angles;
            }
            None => e.origin = Vec3::new(porigin.x + o.x, porigin.y + o.y, porigin.z + o.z),
        }
        if e.bsp_model > 0 {
            self.sync_brush_model(id);
        }
    }

    fn rebuild_bbox(&mut self) {
        self.bbox = self
            .slots
            .iter()
            .flatten()
            .filter(|s| {
                !s.core.removed
                    && s.core.id > 0
                    && s.core.bsp_model <= 0
                    && (s.core.solid != SOLID_NONE || s.core.classname == "player")
            })
            .map(|s| s.core.id)
            .collect();
    }

    // ── Events ───────────────────────────────────────────────────────────

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    /// EmitSound. Without a position it goes with the entity's centre, but not a player's.
    pub fn emit_sound(&mut self, mut sound: events::SoundEvent) {
        if !self.options.is_server && !self.predicts {
            return;
        }
        if sound.pos.is_none() && sound.entity != 0 {
            sound.pos = self
                .slot(sound.entity)
                .filter(|s| !s.core.removed && s.class.as_ref().is_none_or(|c| c.rules_player(&s.core).is_none()))
                .map(|s| s.core.world_space_center());
        }
        self.events.push(SimEvent::Sound(sound));
    }

    pub fn emit_effect(&mut self, effect: events::EffectEvent) {
        if self.options.is_server || self.predicts {
            self.events.push(SimEvent::Effect(effect));
        }
    }

    // ── Collision ────────────────────────────────────────────────────────

    /// The standard trace filter, then the collision rules.
    pub fn should_hit(&self, filter: &EntityFilter, id: i32, mask: u32) -> bool {
        if id == WORLD_ENTITY {
            return true;
        }
        let Some(slot) = self.slot(id).filter(|s| !s.core.removed) else { return true };
        let e = &slot.core;
        if let Some(pass) = filter.pass.and_then(|p| self.entity(p))
            && (e.id == pass.id || e.owner == pass.id || pass.owner == e.id)
        {
            return false;
        }
        let is_player = slot.class.as_ref().is_some_and(|c| c.rules_player(e).is_some());
        if filter.ignore_players && is_player {
            return false;
        }
        if filter.ignore_team != 0
            && e.team == filter.ignore_team
            && (is_player || slot.class.as_ref().is_some_and(|c| c.is_base_object()))
        {
            return false;
        }
        // The bonus round opens the spawn walls.
        if self.round_state == GR_STATE_TEAM_WIN && e.classname == "func_respawnroomvisualizer" {
            return false;
        }
        should_collide_groups(filter.group, e.collision_group)
            && slot.class.as_ref().is_none_or(|c| c.should_collide(filter.group, mask))
            && (!is_player || player::should_collide(e.team, filter.group, mask))
            && (!slot.class.as_ref().is_some_and(|c| c.is_base_object())
                || super::buildings::should_collide(e, filter.group, mask))
    }

    // ── Brush entities ───────────────────────────────────────────────────

    pub fn apply_brush_model_bounds(&mut self, id: i32) {
        let Some(e) = self.slots.get_mut(id as usize).and_then(Option::as_mut).map(|s| &mut s.core) else { return };
        let Some(b) = self.map.brushes() else { return };
        let model = e.bsp_model as usize;
        if e.bsp_model <= 0 || model >= b.model_count() {
            return;
        }
        (e.mins, e.maxs) = b.model_bounds(model);
        b.set_model_entity(model, e.id);
        b.set_model_transform(model, e.origin, Vec3::ZERO);
        let solid = self.initial_model_solid.get(model).copied().unwrap_or(false);
        b.set_model_solid(model, solid);
        if e.classname != "func_respawnroomvisualizer" {
            b.set_model_contents(model, None);
        }
        e.solid = SOLID_BSP;
        if !solid {
            e.solid_flags |= FSOLID_NOT_SOLID;
        }
    }

    pub fn sync_brush_model(&mut self, id: i32) {
        let Some((model, origin, angles)) = self.entity(id).map(|e| (e.bsp_model, e.origin, e.angles)) else { return };
        if model > 0
            && let Some(b) = self.map.brushes()
        {
            b.set_model_transform(model as usize, origin, angles);
        }
    }

    // ── Checkpoints ──────────────────────────────────────────────────────

    /// The world as bytes, between ticks. Events not yet drained are not in it.
    pub fn checkpoint(&self) -> Result<Vec<u8>, CheckpointError> {
        let mut entities = Vec::with_capacity(self.slots.len());
        for slot in &self.slots {
            entities.push(match slot {
                Some(Slot { core, class: Some(class) }) => {
                    let (tag, state) = match (checkpoint::save_class(class.as_ref()), &self.game) {
                        (Err(CheckpointError::UnknownClass), Some(game)) => game.save_class(class.as_ref())?,
                        (saved, _) => saved?,
                    };
                    Some((core, tag, state))
                }
                _ => None,
            });
        }
        let rules = self.rules.as_ref().ok_or(CheckpointError::Running)?;
        let mode = rules.mode.as_ref().map(|m| (m.name().to_owned(), m.kept()));
        let brushes = match &self.map {
            Map::Brushes(b) => Some(b.capture_model_state()),
            Map::Still(_) => None,
        };
        let mut bytes = postcard::to_stdvec(&(checkpoint::VERSION, self.tick_count, self.curtime, self.gravity))?;
        let part = postcard::to_stdvec(&(&entities, rules, mode, brushes))?;
        bytes.extend(part);
        bytes.extend(postcard::to_stdvec(&(&self.lagcomp, &self.last_spawn, &self.queue, &self.random))?);
        bytes.extend(postcard::to_stdvec(&(&self.serials, &self.free_slots, self.next_id, &self.bbox))?);
        bytes.extend(postcard::to_stdvec(&(self.round_winner, &self.buildings, &self.trains))?);
        bytes.extend(postcard::to_stdvec(&(
            self.first_round,
            &self.touches,
            &self.objectives,
            self.round_state,
            &self.initial_model_solid,
        ))?);
        if let Some(game) = &self.game {
            bytes.extend(postcard::to_stdvec(&game.save_state(self)?)?);
        }
        Ok(bytes)
    }

    /// Puts a checkpoint onto a world made on the same map with the same options. Nothing changes when the bytes
    /// are refused.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), CheckpointError> {
        let ((version, tick_count, curtime, gravity), rest) = postcard::take_from_bytes::<(u32, i64, f64, f64)>(bytes)?;
        if version != checkpoint::VERSION {
            return Err(CheckpointError::Version);
        }
        type Entities = Vec<Option<(EntityCore, u8, Vec<u8>)>>;
        type Rules = (Entities, GameRules, Option<(String, bool)>, Option<crate::collision::BrushModelState>);
        let ((entities, mut rules, mode, brushes), rest) = postcard::take_from_bytes::<Rules>(rest)?;
        let ((lagcomp, last_spawn, queue, random), rest) = postcard::take_from_bytes(rest)?;
        let ((serials, free_slots, next_id, bbox), rest) = postcard::take_from_bytes(rest)?;
        let ((round_winner, buildings, trains), rest) = postcard::take_from_bytes(rest)?;
        let ((first_round, touches, objectives, round_state, initial_model_solid), rest) =
            postcard::take_from_bytes(rest)?;
        let game = self.game.clone();
        let game_state: Vec<u8> = if game.is_some() { postcard::from_bytes(rest)? } else { Vec::new() };
        let mut slots = Vec::with_capacity(entities.len());
        for entity in entities {
            slots.push(match entity {
                Some((core, tag, state)) => {
                    let class = match &game {
                        Some(game) if tag >= checkpoint::GAME_CLASSES => game.load_class(self, tag, &state)?,
                        _ => checkpoint::load_class(tag, &state)?,
                    };
                    Some(Slot { core, class: Some(class) })
                }
                None => None,
            });
        }
        if let Some((name, kept)) = mode {
            let mode = game.as_ref().and_then(|g| g.mode(&name)).or_else(|| super::modes::restored(&name, kept));
            rules.mode = Some(mode.ok_or(CheckpointError::UnknownClass)?);
        }
        let game_state = match &game {
            Some(game) => game.load_state(self, &game_state)?,
            None => None,
        };
        if let (Some(state), Map::Brushes(b)) = (&brushes, &mut self.map)
            && !b.restore_model_state(state)
        {
            return Err(CheckpointError::OtherMap);
        }
        if game_state.is_some() {
            self.game_state = game_state;
        }
        (self.tick_count, self.curtime, self.gravity) = (tick_count, curtime, gravity);
        self.slots = slots;
        self.rules = Some(rules);
        (self.lagcomp, self.last_spawn, self.queue, self.random) = (lagcomp, last_spawn, queue, random);
        (self.serials, self.free_slots, self.next_id, self.bbox) = (serials, free_slots, next_id, bbox);
        (self.first_round, self.touches, self.objectives) = (first_round, touches, objectives);
        (self.round_state, self.initial_model_solid) = (round_state, initial_model_solid);
        (self.round_winner, self.buildings, self.trains) = (round_winner, buildings, trains);
        self.events.clear();
        Ok(())
    }

    // ── Network ──────────────────────────────────────────────────────────

    /// Every networked entity as the snapshot encoder takes it (WorldCapture).
    pub fn capture(&self, tick: f64, pvs: Option<&dyn Pvs>, previous: &CapturedFrame) -> CapturedFrame {
        let old: HashMap<u64, usize> = previous.list.iter().enumerate().map(|(i, c)| (c.key, i)).collect();
        let prior = |key: u64| old.get(&key).map(|&i| &previous.list[i]);
        let mut list = Vec::new();
        if let (Some(rules), Some(s)) = (&self.rules, schema::by_id(schema::NET_RULES)) {
            let rec: Vec<NetValue> = s.fields.iter().map(|f| rules.net_field(f.name)).collect();
            list.push(capture_record(RULES_KEY, 1.0, &s, &rec, CaptureOptions::default(), prior(RULES_KEY)));
        }
        for slot in self.slots.iter().flatten() {
            let e = &slot.core;
            let key = e.id.max(0) as u64;
            let Some(class) = slot.class.as_ref().filter(|_| !e.removed) else { continue };
            if key == RULES_KEY || key >= WEAPON_KEY_BASE {
                continue;
            }
            let Some(s) = class.net_schema(e).and_then(schema::by_id) else { continue };
            let rec: Vec<NetValue> =
                s.fields.iter().map(|f| class.net_field_in(self, self.rules.as_ref(), e, f.name)).collect();
            let is_player = class.rules_player(e).is_some();
            let owner_id = if is_player {
                e.id
            } else if (1..=MAX_PLAYERS as i32).contains(&e.owner) && self.entity(e.owner).is_some() {
                e.owner
            } else {
                -1
            };
            let always = is_player
                || e.bsp_model > 0
                || (192..256).contains(&s.id)
                || ALWAYS_CLASSNAMES.contains(&e.classname.as_str());
            let pos = e.world_space_center();
            let cluster = match pvs {
                Some(pvs) if !always => pvs.cluster_at(pos),
                _ => -1,
            };
            let hidden: Vec<i32> = (1..=MAX_PLAYERS as i32).filter(|&p| !class.transmits_to(p)).collect();
            let opts = CaptureOptions {
                owner_id,
                owner_only: false,
                transmit: (!hidden.is_empty())
                    .then(|| Arc::new(move |p| !hidden.contains(&p)) as Arc<dyn Fn(i32) -> bool + Send + Sync>),
                pos,
                always,
                cluster,
            };
            list.push(capture_record(key, f64::from(e.serial), &s, &rec, opts, prior(key)));
        }
        // Weapons, only for their owner.
        if let Some(s) = schema::by_id(schema::NET_WEAPON) {
            for id in 1..=MAX_PLAYERS as i32 {
                let (Some(e), Some(p)) = (self.entity(id), self.tf_player(id)) else { continue };
                if !list.iter().any(|c| c.key == id as u64) {
                    continue;
                }
                for (slot, w) in p.weapons.iter().enumerate() {
                    let Some(w) = w else { continue };
                    let rec: Vec<NetValue> = s.fields.iter().map(|f| w.net_field(id, f.name, p)).collect();
                    let key = weapon_key(id as u32, slot as u32);
                    let serial = f64::from(1 + w.stats.defindex.abs() % 0x7fff);
                    let opts = CaptureOptions {
                        owner_id: id,
                        owner_only: true,
                        transmit: None,
                        pos: e.origin,
                        always: true,
                        cluster: -1,
                    };
                    list.push(capture_record(key, serial, &s, &rec, opts, prior(key)));
                }
            }
        }
        list.sort_by_key(|c| c.key);
        CapturedFrame { tick, list }
    }
}

/// True when a key looks like an output connection ("OnX", "OutValue").
fn is_output_key(key: &str, value: &str) -> bool {
    let k = key.to_lowercase();
    (k.starts_with("on") || k.starts_with("out"))
        && (value.contains('\x1b') || value.bytes().filter(|&b| b == b',').count() >= 4)
}

/// AngleMatrix, row-major (columns forward, left, up).
fn angle_matrix(a: QAngle) -> [f64; 9] {
    let d = std::f64::consts::PI / 180.0;
    let (sy, cy) = (js::sin(a.y * d), js::cos(a.y * d));
    let (sp, cp) = (js::sin(a.x * d), js::cos(a.x * d));
    let (sr, cr) = (js::sin(a.z * d), js::cos(a.z * d));
    [
        cp * cy,
        sr * sp * cy + cr * -sy,
        cr * sp * cy + -sr * -sy,
        cp * sy,
        sr * sp * sy + cr * cy,
        cr * sp * sy + -sr * cy,
        -sp,
        sr * cp,
        cr * cp,
    ]
}

/// MatrixAngles.
fn matrix_angles(m: &[f64; 9]) -> QAngle {
    let (fx, fy, fz, lz, uz) = (m[0], m[3], m[6], m[7], m[8]);
    let xy = (fx * fx + fy * fy).sqrt();
    let r2d = 180.0 / std::f64::consts::PI;
    if xy > 0.001 {
        Vec3::new(js::atan2(-fz, xy) * r2d, js::atan2(fy, fx) * r2d, js::atan2(lz, uz) * r2d)
    } else {
        Vec3::new(js::atan2(-fz, xy) * r2d, js::atan2(-m[1], m[4]) * r2d, 0.0)
    }
}

impl CollisionWorld for World {
    fn trace_hull(
        &self,
        start: Vec3,
        end: Vec3,
        mins: Vec3,
        maxs: Vec3,
        mask: u32,
        filter: Option<TraceFilter<'_>>,
        out: &mut TraceResult,
    ) {
        self.map.collision().trace_hull(start, end, mins, maxs, mask, filter, out);
        if out.all_solid {
            return;
        }
        for &id in &self.bbox {
            let Some(e) = self.entity(id) else { continue };
            if !e.is_solid() || e.is_trigger() || e.bsp_model > 0 || e.contents & mask == 0 {
                continue;
            }
            if filter.is_some_and(|f| !f(id, mask)) {
                continue;
            }
            clip_to_box(e, start, end, mins, maxs, out);
            if out.all_solid {
                break;
            }
        }
    }

    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult) {
        self.trace_hull(start, end, Vec3::ZERO, Vec3::ZERO, mask, filter, out);
    }

    fn point_contents(&self, point: Vec3) -> u32 {
        self.map.collision().point_contents(point)
    }
}

impl RulesWorld for World {
    fn game_world(&mut self) -> Option<&mut World> {
        Some(self)
    }

    fn curtime(&self) -> f64 {
        self.curtime
    }

    fn players(&self) -> Vec<RulesPlayer> {
        (1..=MAX_PLAYERS as i32).filter_map(|i| self.player(i)).collect()
    }

    fn player(&self, id: i32) -> Option<RulesPlayer> {
        let slot = self.slot(id).filter(|s| !s.core.removed)?;
        slot.class.as_ref()?.rules_player(&slot.core)
    }

    fn set_life_state(&mut self, id: i32, life_state: i32) {
        if let Some(slot) = self.slot_mut(id)
            && let Some(class) = &mut slot.class
        {
            class.set_life_state(life_state);
        }
    }

    fn spawn_player(&mut self, rules: &mut GameRules, id: i32) -> bool {
        if self.tf_player(id).is_some() {
            return player::spawn_player(self, rules, id);
        }
        if let Some(game) = self.game.clone() {
            return game.spawn_player(self, rules, id);
        }
        // Another player class answers the input the rules' spawn is.
        self.accept_input(rules, id, "ForceRespawn", "", None, None)
    }

    fn clean_up_map(&mut self, rules: &mut GameRules) {
        self.clean_up(rules);
    }

    fn input_all(&mut self, rules: &mut GameRules, name: &str) {
        for id in self.ids() {
            if self.entity(id).is_some() {
                self.accept_input(rules, id, name, "", None, None);
            }
        }
    }

    fn round_event(&mut self, event: RoundEvent) {
        self.round_state = match event {
            RoundEvent::State { state }
            | RoundEvent::Start { state, .. }
            | RoundEvent::Active { state }
            | RoundEvent::GameOver { state }
            | RoundEvent::Win { state, .. }
            | RoundEvent::Stalemate { state, .. }
            | RoundEvent::SetupFinished { state }
            | RoundEvent::Overtime { state } => state,
        };
        if let RoundEvent::Win { team, .. } = event {
            self.round_winner = team;
        }
        let round = |kind, state| events::RoundEvent { kind, state, ..Default::default() };
        self.events.push(SimEvent::Round(match event {
            RoundEvent::State { state } => round("state", state),
            RoundEvent::Start { state, full_round } => {
                events::RoundEvent { full_round: Some(full_round), ..round("start", state) }
            }
            RoundEvent::Active { state } => round("active", state),
            RoundEvent::GameOver { state } => round("game_over", state),
            RoundEvent::Win { state, team, reason, full_round } => events::RoundEvent {
                team: Some(team),
                reason: Some(reason),
                full_round: Some(full_round),
                ..round("win", state)
            },
            RoundEvent::Stalemate { state, reason } => {
                events::RoundEvent { reason: Some(reason), ..round("stalemate", state) }
            }
            RoundEvent::SetupFinished { state } => round("setup_finished", state),
            RoundEvent::Overtime { state } => round("overtime", state),
        }));
    }
}
