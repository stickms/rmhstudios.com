//! `world.ts`: the shared world running Counter-Strike. [`CsWorld`] is that world with the match's state on it
//! ([`CsState`]) and Counter-Strike's players in it; what the weapons and the players ask of the map is here too.

use crate::checkpoint;
use crate::constants::*;
use crate::data::WeaponTable;
use crate::entities::{BombTarget, BuyZone, FACTORIES, MapParameters, RulesProxy, team_spawn};
use crate::movement::{CS_MOVE_PARAMS, HULL_MAX, HULL_MIN};
use crate::net_schema::{self, NET_CS_C4, NET_CS_RULES, NET_CS_WEAPON};
use crate::player::{self, CsPlayer, NetExtras, cs_player, cs_player_mut};
use crate::rules::{self, CsSettings, apply_settings};
use crate::weapons::bullets::pose_of;
use crate::weapons::c4::{PlantedBomb, PlantedC4};
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::game::checkpoint::CheckpointError;
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::entity::{Class, EntityCore, Handle, collision_group};
use source_sim::game::movement::MoveParams;
use source_sim::game::rules::{GameMode, GameRules, RulesOptions};
use source_sim::game::v::js;
use source_sim::game::world::{EntityFilter, Factory, GameState, Map, PlayerGame, World, WorldOptions};
use source_sim::net::schema;
use source_sim::net::snapshot::{CaptureOptions, CapturedFrame, NetValue, Pvs, capture_record, weapon_key};
use source_sim::types::{NO_ENTITY, TraceResult, UserCmd};
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CsMode {
    /// Bomb defusal.
    #[default]
    De,
    /// Deathmatch.
    Dm,
}

impl CsMode {
    pub fn name(self) -> &'static str {
        match self {
            CsMode::De => "de",
            CsMode::Dm => "dm",
        }
    }
}

/// What `CsGameRules` keeps beside the shared rules, on the world (`World::game_state`).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct CsState {
    pub mode: CsMode,
    pub settings: CsSettings,
    #[serde(skip, default = "crate::checkpoint::table")]
    pub weapons: Arc<WeaponTable>,
    /// Movement as the server's cvars have it.
    pub move_params: MoveParams,
    pub freeze_ends_at: f64,
    pub buy_ends_at: f64,
    pub round_ends_at: f64,
    /// The bomb planted in this round, also after it went off.
    pub planted: Option<PlantedBomb>,
    pub bomb_planted_this_round: bool,
    pub round_winner: i32,
    pub round_win_reason: i32,
    /// Round starts, warmup's included.
    pub round_serial: i32,
    /// Losses in a row, by team.
    pub loss_streak: [f64; 4],
    pub halftime_pending: bool,
    pub halftime_done: bool,
    /// Deathmatch.
    pub match_ends_at: f64,
    /// The bomb is handed out in the first tick of the freeze time.
    pub c4_pending: bool,
    /// The other players are where a shooter saw them.
    #[serde(skip)]
    pub(crate) rewinding: bool,
    /// The round state's record.
    proxy: Handle,
}

/// The match's state.
pub fn cs(w: &World) -> &CsState {
    w.game_state.as_ref().and_then(|s| s.downcast_ref()).expect("a Counter-Strike world")
}

pub fn cs_mut(w: &mut World) -> &mut CsState {
    w.game_state.as_mut().and_then(|s| s.downcast_mut()).expect("a Counter-Strike world")
}

struct Players;

impl PlayerGame for Players {
    fn run_player(&self, w: &mut World, rules: &mut GameRules, id: i32) {
        player::run_player(w, rules, id);
    }
    fn spawn_player(&self, w: &mut World, rules: &mut GameRules, id: i32) -> bool {
        player::spawn_player(w, rules, id)
    }
    fn take_damage(&self, w: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
        player::on_take_damage(w, rules, id, info)
    }
    fn save_class(&self, class: &dyn Class) -> Result<(u8, Vec<u8>), CheckpointError> {
        checkpoint::save_class(class)
    }
    fn load_class(&self, w: &World, tag: u8, bytes: &[u8]) -> Result<Box<dyn Class>, CheckpointError> {
        checkpoint::load_class(&cs(w).weapons, tag, bytes)
    }
    fn mode(&self, name: &str) -> Option<Arc<dyn GameMode>> {
        [CsMode::De, CsMode::Dm].into_iter().map(rules::game_mode).find(|m| m.name() == name)
    }
    fn save_state(&self, w: &World) -> Result<Vec<u8>, CheckpointError> {
        Ok(postcard::to_stdvec(cs(w))?)
    }
    fn load_state(&self, w: &World, bytes: &[u8]) -> Result<Option<GameState>, CheckpointError> {
        let state: CsState = checkpoint::with_items(&cs(w).weapons, || postcard::from_bytes(bytes))?;
        Ok(Some(Box::new(state)))
    }
}

/// What a match is made of.
pub struct CsWorldInit<'a> {
    pub map: Map,
    pub entities: Vec<BspEntity>,
    pub mode: CsMode,
    pub weapons: Arc<WeaponTable>,
    /// Changes the mode's default settings.
    pub settings: &'a dyn Fn(&mut CsSettings),
    pub options: WorldOptions,
}

pub struct CsWorld {
    world: World,
}

impl Deref for CsWorld {
    type Target = World;
    fn deref(&self) -> &World {
        &self.world
    }
}

impl DerefMut for CsWorld {
    fn deref_mut(&mut self) -> &mut World {
        &mut self.world
    }
}

impl CsWorld {
    pub fn new(init: CsWorldInit) -> Self {
        net_schema::register();
        let mut world = World::new(init.map, init.entities, init.options, RulesOptions::default(), &factories());
        let mode = init.mode;
        let mut settings = CsSettings::new(mode);
        (init.settings)(&mut settings);
        let state = CsState {
            mode,
            settings,
            weapons: init.weapons,
            move_params: CS_MOVE_PARAMS,
            freeze_ends_at: 0.0,
            buy_ends_at: 0.0,
            round_ends_at: 0.0,
            planted: None,
            bomb_planted_this_round: false,
            round_winner: 0,
            round_win_reason: 0,
            round_serial: 0,
            loss_streak: [0.0; 4],
            halftime_pending: false,
            halftime_done: false,
            match_ends_at: 0.0,
            c4_pending: false,
            rewinding: false,
            proxy: Handle { id: NO_ENTITY, serial: 0 },
        };
        world.with_rules(|w, rules| {
            rules.mode = Some(rules::game_mode(mode));
            apply_settings(&state, rules);
            w.game = Some(Arc::new(Players));
            w.game_state = Some(Box::new(state));
            let id = w.spawn_entity(rules, "cs_gamerules", |_| {});
            if let Some(proxy) = w.entity(id).map(EntityCore::handle) {
                cs_mut(w).proxy = proxy;
            }
        });
        Self { world }
    }

    /// The shared world, for a match host; the functions of this module take it.
    pub fn into_world(self) -> World {
        self.world
    }

    pub fn state(&self) -> &CsState {
        cs(&self.world)
    }

    pub fn state_mut(&mut self) -> &mut CsState {
        cs_mut(&mut self.world)
    }

    /// Changes a setting and tells the round machine.
    pub fn set(&mut self, change: impl FnOnce(&mut CsSettings)) {
        change(&mut self.state_mut().settings);
        self.world.with_rules(|w, rules| apply_settings(cs(w), rules));
    }

    /// `None` when the server is full.
    pub fn add_player(&mut self, name: &str, bot: bool) -> Option<i32> {
        add_player(&mut self.world, name, bot)
    }

    pub fn remove_player(&mut self, id: i32) {
        remove_player(&mut self.world, id);
    }

    pub fn queue_command(&mut self, id: i32, cmd: UserCmd) {
        queue_command(&mut self.world, id, cmd);
    }

    /// One server tick.
    pub fn step(&mut self) {
        step(&mut self.world);
    }

    /// Runs one of a player's own functions, which want the rules.
    pub fn with_player<T>(&mut self, id: i32, f: impl FnOnce(&mut World, &mut GameRules, i32) -> T) -> T {
        self.world.with_rules(|w, rules| f(w, rules, id))
    }

    pub fn request_team(&mut self, id: i32, team: i32) {
        self.with_player(id, |w, rules, id| player::request_team(w, rules, id, team));
    }

    pub fn request_class(&mut self, id: i32) {
        self.with_player(id, player::request_class);
    }

    pub fn buy(&mut self, id: i32, item: &str) -> Result<(), String> {
        self.with_player(id, |w, rules, id| player::buy(w, rules, id, item))
    }

    pub fn drop_active(&mut self, id: i32) -> bool {
        self.with_player(id, player::drop_active)
    }

    /// Puts what the records need of the world where they can read it.
    pub fn refresh_records(&mut self) {
        refresh_records(&mut self.world);
    }

    pub fn capture(&mut self, tick: f64, pvs: Option<&dyn Pvs>, previous: &CapturedFrame) -> CapturedFrame {
        capture(&mut self.world, tick, pvs, previous)
    }
}

// ── A match's world, by whoever holds it ─────────────────────────────────

/// `None` when the server is full.
pub fn add_player(w: &mut World, name: &str, bot: bool) -> Option<i32> {
    w.add_player_class(Box::new(CsPlayer::new(name, bot)), bot)
}

/// Dies without credit; what they threw goes with them.
pub fn remove_player(w: &mut World, id: i32) {
    w.with_rules(|w, rules| {
        if cs_player(w, id).is_none() {
            return;
        }
        player::commit_suicide(w, rules, id);
        for e in w.ids() {
            let theirs = w.class::<crate::weapons::grenades::GrenadeProjectile>(e).is_some();
            if theirs && w.entity(e).is_some_and(|e| e.owner == id) {
                w.remove(e);
            }
        }
        w.remove(id);
    });
}

/// Queues a command for the player's next tick.
pub fn queue_command(w: &mut World, id: i32, cmd: UserCmd) {
    if let Some(p) = cs_player_mut(w, id) {
        p.pending_cmds.push(cmd);
    }
}

/// One server tick.
pub fn step(w: &mut World) {
    w.step();
    let time = w.curtime;
    for id in 1..=MAX_PLAYERS as i32 {
        if let Some((pose, alive)) = pose_of(w, id) {
            w.lagcomp.record(id as usize, time, pose, alive);
        }
    }
}

/// Puts what the records need of the world where they can read it.
pub fn refresh_records(w: &mut World) {
    let proxy = cs(w).proxy;
    w.with_rules(|w, rules| {
        let record = rules::record(w, rules);
        if w.get(proxy).is_some()
            && let Some(p) = w.class_mut::<RulesProxy>(proxy.id)
        {
            p.record = record;
        }
        for id in 1..=MAX_PLAYERS as i32 {
            let now = w.curtime;
            let defusing = player::defusing(w, id);
            if let Some(p) = cs_player_mut(w, id) {
                p.net = NetExtras { defusing, spawn_protected: now < p.immune_until };
            }
        }
        if let Some(bomb) = cs(w).planted.clone()
            && w.get(bomb.entity).is_some()
            && let Some(c4) = w.class_mut::<PlantedC4>(bomb.entity.id)
        {
            c4.bomb = bomb;
        }
    });
}

/// Every networked entity and, for their owners alone, the weapons (`WorldCapture`).
pub fn capture(w: &mut World, tick: f64, pvs: Option<&dyn Pvs>, previous: &CapturedFrame) -> CapturedFrame {
    refresh_records(w);
    let mut frame = w.capture(tick, pvs, previous);
    for c in &mut frame.list {
        // The round state and the bomb are sent wherever they are.
        if matches!(c.schema.id, NET_CS_RULES | NET_CS_C4) {
            c.always = true;
            c.cluster = -1;
        }
    }
    let Some(s) = schema::by_id(NET_CS_WEAPON) else { return frame };
    let old: HashMap<u64, usize> = previous.list.iter().enumerate().map(|(i, c)| (c.key, i)).collect();
    for id in 1..=MAX_PLAYERS as i32 {
        let (Some(e), Some(p)) = (w.entity(id), cs_player(w, id)) else { continue };
        for (slot, x) in p.weapons.iter().enumerate() {
            let Some(x) = x else { continue };
            let key = weapon_key(id as u32, slot as u32);
            // Another item in the slot is another entity.
            let serial = f64::from(1 + (x.defindex().abs() % 0x7fff));
            let rec: Vec<NetValue> = s.fields.iter().map(|f| x.net_field(id, f.name)).collect();
            let opts = CaptureOptions { owner_id: id, owner_only: true, pos: e.origin, ..Default::default() };
            let prior = old.get(&key).map(|&i| &previous.list[i]);
            frame.list.push(capture_record(key, serial, &s, &rec, opts, prior));
        }
    }
    frame.list.sort_by_key(|c| c.key);
    frame
}

// ── What the game asks of the match and the map ──────────────────────────

pub fn teammates_are_enemies(w: &World) -> bool {
    let s = cs(w);
    s.mode == CsMode::Dm && s.settings.teammates_are_enemies
}

/// Whether bullets, knives and grenades hurt one's own.
pub fn bullets_hit_teammates(w: &World) -> bool {
    w.options.friendly_fire || teammates_are_enemies(w)
}

pub fn is_enemy(w: &World, p: i32, other: i32) -> bool {
    let team = |i: i32| w.entity(i).map(|e| e.team);
    p != other && (team(p) != team(other) || teammates_are_enemies(w))
}

/// `info_map_parameters`' bombradius.
pub fn bomb_radius(w: &World) -> f64 {
    let mut params = w.ids().into_iter().rev().filter_map(|i| w.class::<MapParameters>(i));
    params.next().map_or(DEFAULT_BOMB_RADIUS, |p| p.bomb_radius)
}

pub fn bomb_targets(w: &World) -> Vec<i32> {
    w.ids().into_iter().filter(|&i| w.class::<BombTarget>(i).is_some_and(|t| !t.base.disabled)).collect()
}

pub fn in_bomb_target(w: &World, id: i32) -> bool {
    let Some(e) = w.entity(id) else { return false };
    bomb_targets(w).into_iter().any(|t| w.box_touches_brush_entity(t, e.origin + e.mins, e.origin + e.maxs))
}

/// Whether a target's name ends in, or has, a site's letter.
fn is_site(name: &str, letter: char) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if let Some(rest) = name.strip_suffix(letter)
        && rest.chars().last().is_none_or(|c| c == '_' || c.is_whitespace())
    {
        return true;
    }
    if name.contains(&format!("bombsite{letter}")) || name.contains(&format!("bombsite_{letter}")) {
        return true;
    }
    [format!("site{letter}"), format!("site_{letter}")]
        .iter()
        .any(|s| name.match_indices(s.as_str()).any(|(i, m)| !name[i + m.len()..].chars().next().is_some_and(word)))
}

/// 'A' or 'B' for a point in a bomb target, by its name or else by the targets' order; '' outside.
pub fn bomb_site_at(w: &World, p: Vec3) -> &'static str {
    let one = Vec3::new(p.x + 1.0, p.y + 1.0, p.z + 1.0);
    for (i, t) in bomb_targets(w).into_iter().enumerate() {
        if !w.box_touches_brush_entity(t, p, one) {
            continue;
        }
        let name = w.entity(t).map_or("", |e| e.targetname_lower());
        return if is_site(name, 'a') {
            "A"
        } else if is_site(name, 'b') || i > 0 {
            "B"
        } else {
            "A"
        };
    }
    ""
}

/// In a zone that serves the team; on a map without any, near its spawns.
pub fn in_buy_zone(w: &World, team: i32, mins: Vec3, maxs: Vec3, origin: Vec3) -> bool {
    if team != CS_TEAM_T && team != CS_TEAM_CT {
        return false;
    }
    let ids = w.ids();
    let mut zones = ids.iter().filter(|&&i| w.class::<BuyZone>(i).is_some_and(|z| !z.base.disabled)).peekable();
    if zones.peek().is_some() {
        return zones.any(|&i| {
            w.entity(i).is_some_and(|e| e.team == 0 || e.team == team) && w.box_touches_brush_entity(i, mins, maxs)
        });
    }
    ids.iter().filter(|&&i| team_spawn(w, i).is_some()).filter_map(|&i| w.entity(i)).any(|e| {
        e.team == team
            && js::hypot(&[e.origin.x - origin.x, e.origin.y - origin.y]) <= SPAWN_BUY_RADIUS
            && (e.origin.z - origin.z).abs() < 128.0
    })
}

/// The side with fewer players.
pub fn smaller_team(w: &World) -> i32 {
    let count = |team: i32| {
        (1..=MAX_PLAYERS as i32).filter(|&i| w.is_player(i) && w.entity(i).is_some_and(|e| e.team == team)).count()
    };
    if count(CS_TEAM_T) <= count(CS_TEAM_CT) { CS_TEAM_T } else { CS_TEAM_CT }
}

// ── Spawn points ─────────────────────────────────────────────────────────

/// `SpawnSystem.isSpawnPointValid` for Counter-Strike's hull, taking the spot as `team`'s.
fn is_valid(w: &World, spot: i32, team: i32, player: i32, ignore_players: bool) -> bool {
    let (Some(s), Some(e), Some(c)) = (w.entity(spot), w.entity(player), team_spawn(w, spot)) else { return false };
    if team != e.team || c.disabled || c.spawn_mode != 0.0 || c.match_summary != 0.0 {
        return false;
    }
    if !ignore_players && w.any_player_in_box(s.origin + HULL_MIN, s.origin + HULL_MAX, player) {
        return false;
    }
    let filter = EntityFilter { pass: Some(player), group: collision_group::PLAYER_MOVEMENT, ..Default::default() };
    let f = |id: i32, mask: u32| w.should_hit(&filter, id, mask);
    let mut tr = TraceResult::default();
    w.trace_hull(s.origin, s.origin, HULL_MIN, HULL_MAX, MASK_PLAYERSOLID, Some(&f), &mut tr);
    tr.fraction == 1.0 && !tr.all_solid && !tr.start_solid
}

/// The team's next free spot; in deathmatch a random free one, away from enemies when there is one.
pub fn select_spawn_point(w: &mut World, player: i32) -> Option<i32> {
    let spots: Vec<i32> = w.ids().into_iter().filter(|&i| team_spawn(w, i).is_some()).collect();
    let spot = match cs(w).mode {
        CsMode::De => team_spot(w, player, &spots),
        CsMode::Dm => deathmatch_spot(w, player, spots),
    }?;
    if let Some(p) = cs_player_mut(w, player) {
        p.last_spawn_point = spot;
    }
    Some(spot)
}

/// `SpawnSystem.selectSpawnPoint`: round from the team's last one; first with the class's flag, then any clear one,
/// then whoever stands there.
fn team_spot(w: &mut World, player: i32, spots: &[i32]) -> Option<i32> {
    let team = w.entity(player)?.team;
    let class = cs_player(w, player)?.player_class;
    let last = w.last_spawn.get(&team).copied().unwrap_or(NO_ENTITY);
    let start = spots.iter().position(|&s| s == last).map_or(0, |i| i + 1);
    let class_bit: u32 = if class > 0 { 1 << (class - 1) } else { 0 };
    for pass in 0..3 {
        for n in 0..spots.len() {
            let spot = spots[(start + n) % spots.len()];
            let Some(s) = w.entity(spot) else { continue };
            if s.origin == Vec3::ZERO || (pass == 0 && s.spawnflags != 0 && s.spawnflags & class_bit == 0) {
                continue;
            }
            if is_valid(w, spot, s.team, player, pass == 2) {
                w.last_spawn.insert(team, spot);
                return Some(spot);
            }
        }
    }
    None
}

fn deathmatch_spot(w: &mut World, player: i32, all: Vec<i32>) -> Option<i32> {
    let own = |i: &i32| w.entity(*i).is_some_and(|e| e.classname == "info_deathmatch_spawn");
    let dm: Vec<i32> = all.iter().copied().filter(|i| own(i)).collect();
    let pool = if dm.is_empty() { all } else { dm };
    let team = w.entity(player)?.team;
    let enemies: Vec<Vec3> = (1..=MAX_PLAYERS as i32)
        .filter(|&i| w.is_player(i) && w.is_alive(i) && is_enemy(w, player, i))
        .filter_map(|i| w.entity(i).map(|e| e.origin))
        .collect();
    let free: Vec<i32> = pool.iter().copied().filter(|&s| is_valid(w, s, team, player, false)).collect();
    let far = |s: &i32| {
        let Some(o) = w.entity(*s).map(|e| e.origin) else { return false };
        enemies.iter().all(|e| js::hypot(&[e.x - o.x, e.y - o.y, e.z - o.z]) >= DM_SPAWN_SAFE_DISTANCE)
    };
    let safe: Vec<i32> = free.iter().copied().filter(|s| far(s)).collect();
    let choice = [safe, free, pool].into_iter().find(|c| !c.is_empty())?;
    let at = w.random.random_int(0, choice.len() as i32 - 1);
    choice.get(at as usize).copied()
}

/// The classes Counter-Strike adds to the engine's.
fn factories() -> Vec<(&'static str, Factory)> {
    [FACTORIES.as_slice(), &crate::props::FACTORIES].concat()
}
