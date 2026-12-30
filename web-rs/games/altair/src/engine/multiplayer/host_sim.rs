//! `engine/multiplayer/host-sim.ts`: the co-op simulation the host runs, 60 steps a second. A run is a pure function
//! of (seed, players, the calls made between steps); the server replays the run log with the TypeScript engine and pays
//! from that, so this is bit-exact with it. Players are processed in slot order.
//!
//! In the TypeScript `world.player` is another name for one player's entity. Here the entity is moved there and back
//! ([`HostSim::with_slots`]); between calls every entity is in `world.players`, and the lists are in the `PlayerSim`s.
// NaN goes the way it goes in the TypeScript.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use kit::data::Text;

use super::player_state::{PlayerSim, create_player_sim, swap_in, swap_out};
use super::snapshot::{SnapshotSource, encode_snapshot, quantise};
use super::types::{
    GameEvent, GameEventData, GameEventType, GameStateSnapshot, PLAYER_ALIVE, PLAYER_DEAD, PLAYER_DOWNED,
    PlayerStateSnapshot,
};
use crate::engine::boss_system::enforce_boss_dps_cap;
use crate::engine::camera::create_camera;
use crate::engine::collisions::{CollisionOptions, handle_collisions, process_enemy_deaths, tick_corpses};
use crate::engine::data::{self, CLASSES};
use crate::engine::dmath::jround;
use crate::engine::game_loop::{create_game_world, create_tile_generator};
use crate::engine::input::create_input_state;
use crate::engine::level_up_system::{check_evolution, generate_upgrade_choices};
use crate::engine::rng::Rng;
use crate::engine::run_log::{LogPlayer, RunLog, RunRecorder, quantise_intent};
use crate::engine::sim_runtime::{GameLoopCallbacks, SimRuntime, create_sim_runtime};
use crate::engine::sim_step::{
    drain_tile_pickups, recompute_stats, refresh_inventory_stats, step_enemies_and_boss, step_player_actions,
    step_player_post, step_world_post, step_world_prep,
};
use crate::engine::store::{UpgradeChoice, xp_required};
use crate::engine::tile_generator::TileGenerator;
use crate::engine::types::{
    CatalystState, GameWorld, MultiplayerGameWorld, MultiplayerPlayerEntity, PLAYER_SLOT_COLORS, PassiveState,
    PickupEntity, PlayerEntity, ScalingState, WeaponState,
};

pub const FIXED_DT: f64 = 1.0 / 60.0;
/// Seconds a player lies downed before they are dead.
pub const DOWN_SECONDS: f64 = 25.0;
/// Seconds a teammate must stand beside a downed player.
pub const REVIVE_SECONDS: f64 = 3.0;
pub const REVIVE_RADIUS: f64 = 70.0;
pub const REVIVE_HP_FRACTION: f64 = 0.5;
pub const REVIVE_INVULN: f64 = 2.5;
/// An open level-up overlay is picked (first option) after this many seconds.
pub const LEVEL_UP_TIMEOUT: f64 = 10.0;
/// Share of an XP pickup that goes to each living teammate.
pub const XP_TRICKLE: f64 = 0.25;
/// The spawns aim at one living player, the next one every this many game seconds.
pub const FOCUS_PERIOD: f64 = 2.0;

#[derive(Clone, Debug)]
pub struct HostPlayerInit {
    pub player_id: String,
    pub class_id: Text,
    pub slot: f64,
}

#[derive(Clone, Debug, Default)]
pub struct HostSimOptions {
    pub players: Vec<HostPlayerInit>,
    pub double_time: bool,
    /// The caller draws one when the TypeScript would.
    pub seed: u32,
    pub level_up_timeout: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostStatus {
    #[default]
    Playing,
    Victory,
    Defeat,
}

#[derive(Clone, Debug)]
pub struct PendingLevelUp {
    pub choices: Vec<UpgradeChoice>,
    /// Seconds until the first option is picked.
    pub remaining: f64,
}

#[derive(Clone, Debug)]
pub struct HostPlayerStats {
    pub player_id: String,
    pub class_id: Text,
    pub slot: f64,
    pub level: f64,
    pub kills: f64,
    pub coins: f64,
    pub time_survived: f64,
    pub revives_given: f64,
    pub revives_received: f64,
    pub was_downed: bool,
    pub was_alive_at_end: bool,
}

/// Its entity is in `world.players`, found by `id`.
#[derive(Clone, Debug)]
pub struct HostPlayer {
    pub id: String,
    pub slot: f64,
    pub class_id: Text,
    pub sim: PlayerSim,
    pub intent_x: f64,
    pub intent_y: f64,
    pub xp: f64,
    pub level: f64,
    pub kills: f64,
    pub coins: f64,
    pub revives_given: f64,
    pub revives_received: f64,
    pub was_downed: bool,
    pub level_up_queue: f64,
    pub pending: Option<PendingLevelUp>,
    pub died_at: Option<f64>,
    pub banished: Vec<Text>,
    pub damage_this_step: f64,
}

pub struct HostSim {
    pub world: MultiplayerGameWorld,
    pub rt: SimRuntime,
    pub tile_gen: TileGenerator,
    pub seed: u32,
    pub double_time: bool,
    pub recorder: RunRecorder,
    pub status: HostStatus,
    pub bosses_defeated: Vec<Text>,
    pub tick: u32,
    /// In slot order.
    pub players: Vec<HostPlayer>,
    pub events: Vec<GameEvent>,
    pub level_up_timeout: f64,
    /// Whose lists the single-player slots hold during a shared phase (the last swapped in, as in the TypeScript).
    last_entered: Option<usize>,
    scaled_max_id: u32,
    recording: bool,
}

fn down(e: &MultiplayerPlayerEntity) -> bool {
    e.is_downed || e.is_dead
}

fn index_of(players: &[MultiplayerPlayerEntity], id: &str) -> usize {
    players.iter().position(|e| e.player_id == id).expect("a player has an entity")
}

/// V8's `Math.hypot`.
fn hypot(x: f64, y: f64) -> f64 {
    let max = x.abs().max(y.abs());
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0, 0.0);
    for v in [x, y] {
        let n = v.abs() / max;
        let summand = n * n - lost;
        let next = sum + summand;
        lost = (next - sum) - summand;
        sum = next;
    }
    f64::sqrt(sum) * max
}

fn event(time: f64, kind: GameEventType, player_id: Option<&str>, data: Option<GameEventData>) -> GameEvent {
    GameEvent { kind, player_id: player_id.map(str::to_owned), data, timestamp: jround(time * 1000.0) }
}

fn finish(status: &mut HostStatus, events: &mut Vec<GameEvent>, time: f64, to: HostStatus) {
    if *status != HostStatus::Playing {
        return;
    }
    *status = to;
    if to == HostStatus::Victory {
        events.push(event(time, GameEventType::Victory, None, None));
    } else if !events.iter().any(|e| e.kind == GameEventType::Tpk) {
        events.push(event(time, GameEventType::Tpk, None, None));
    }
}

/// The engine's callbacks, routed to whoever is swapped in.
struct Callbacks<'a> {
    players: &'a mut Vec<HostPlayer>,
    entities: &'a [MultiplayerPlayerEntity],
    trickle: &'a mut Vec<(String, f64)>,
    shared_kills: &'a mut f64,
    events: &'a mut Vec<GameEvent>,
    bosses_defeated: &'a mut Vec<Text>,
    status: &'a mut HostStatus,
    current: Option<usize>,
}

impl Callbacks<'_> {
    fn grant_xp(&mut self, at: usize, amount: f64, trickle: bool) {
        let p = &mut self.players[at];
        let growth = p.sim.effective_stats.map_or(1.0, |s| s.growth);
        let gain = (amount * growth).floor();
        if !(gain > 0.0) {
            return;
        }
        p.xp += gain;
        while p.xp >= xp_required(p.level) {
            p.xp -= xp_required(p.level);
            p.level += 1.0;
            p.level_up_queue += 1.0;
        }
        if !trickle {
            return;
        }
        for q in 0..self.players.len() {
            let id = &self.players[q].id;
            if q == at || down(&self.entities[index_of(self.entities, id)]) {
                continue;
            }
            let found = self.trickle.iter().position(|(k, _)| k == id);
            let acc = found.map_or(0.0, |i| self.trickle[i].1) + gain * XP_TRICKLE;
            let whole = acc.floor();
            match found {
                Some(i) => self.trickle[i].1 = acc - whole,
                None => self.trickle.push((id.clone(), acc - whole)),
            }
            if whole > 0.0 {
                self.grant_xp(q, whole, false);
            }
        }
    }

    fn boss(&mut self, time: f64, kind: GameEventType, boss_id: Text) {
        let data = GameEventData { boss_id: Some(boss_id.to_string()), ..GameEventData::default() };
        self.events.push(event(time, kind, None, Some(data)));
    }
}

impl GameLoopCallbacks for Callbacks<'_> {
    fn on_player_damage(&mut self, _: &mut GameWorld, _: f64, _: Option<Text>) {}
    fn on_player_heal(&mut self, _: &mut GameWorld, _: f64) {}
    fn on_xp_gain(&mut self, _: &mut GameWorld, amount: f64) {
        if let Some(at) = self.current {
            self.grant_xp(at, amount, true);
        }
    }
    fn on_coin_gain(&mut self, _: &mut GameWorld, amount: f64) {
        if let Some(at) = self.current {
            self.players[at].coins += amount;
        }
    }
    fn on_kill(&mut self, _: &mut GameWorld, _: Text) {
        *self.shared_kills += 1.0;
        if let Some(at) = self.current {
            self.players[at].kills += 1.0;
        }
    }
    fn on_enemy_spawns(&mut self, _: &mut GameWorld, _: &[Text]) {}
    fn on_level_up(&mut self, _: &mut GameWorld) {}
    fn on_boss_spawn(&mut self, world: &mut GameWorld, boss_id: Text) {
        self.boss(world.time, GameEventType::BossSpawn, boss_id);
    }
    fn on_boss_kill(&mut self, world: &mut GameWorld, boss_id: Text) {
        if !self.bosses_defeated.contains(&boss_id) {
            self.bosses_defeated.push(boss_id);
        }
        self.boss(world.time, GameEventType::BossKill, boss_id);
    }
    fn on_victory(&mut self, world: &mut GameWorld) {
        finish(self.status, self.events, world.time, HostStatus::Victory);
    }
    fn on_weapon_disable(&mut self, _: &mut GameWorld, _: f64) {}
}

/// What a phase of the step is lent.
struct Phase<'a> {
    world: &'a mut GameWorld,
    rt: &'a mut SimRuntime,
    tile_gen: &'a mut TileGenerator,
    callbacks: Callbacks<'a>,
}

impl HostSim {
    /// Err where the TypeScript throws.
    pub fn new(opts: HostSimOptions) -> Result<Self, &'static str> {
        if opts.players.is_empty() || opts.players.len() > 4 {
            return Err("HostSim needs 1-4 players");
        }
        let seed = opts.seed;
        let recorder = RunRecorder::new(
            opts.players
                .iter()
                .map(|p| LogPlayer { id: p.player_id.clone(), class_id: p.class_id, slot: p.slot })
                .collect(),
        );
        let first = &opts.players[0];
        let mut base = create_game_world(1280.0, 720.0, first.class_id, opts.double_time, seed);
        base.rng = Rng::new(seed);
        base.camera = create_camera(1280.0, 720.0);
        let scaling = ScalingState {
            target_player_count: 1.0,
            current_player_count: 1.0,
            hp_multiplier: 1.0,
            damage_multiplier: 1.0,
            spawn_budget_multiplier: 1.0,
            boss_hp_multiplier: 1.0,
            coin_drop_rate: 1.0,
            ..ScalingState::default()
        };
        let world = MultiplayerGameWorld {
            host_player_id: first.player_id.clone(),
            base,
            scaling_state: scaling,
            ..MultiplayerGameWorld::default()
        };
        let rt = create_sim_runtime(&world.base);
        let mut sim = Self {
            world,
            rt,
            tile_gen: create_tile_generator(),
            seed,
            double_time: opts.double_time,
            recorder,
            status: HostStatus::Playing,
            bosses_defeated: Vec::new(),
            tick: 0,
            players: Vec::new(),
            events: Vec::new(),
            level_up_timeout: opts.level_up_timeout.unwrap_or(LEVEL_UP_TIMEOUT),
            last_entered: None,
            scaled_max_id: 0,
            recording: false,
        };
        for init in opts.players {
            sim.add_player(init);
        }
        sim.scaled_max_id = sim.world.base.next_id;
        sim.recording = true;
        Ok(sim)
    }

    // ---- Players -------------------------------------------------------------

    fn index_by_id(&self, id: &str) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    /// The entity of `players[at]`.
    fn entity(&self, at: usize) -> &MultiplayerPlayerEntity {
        &self.world.players[index_of(&self.world.players, &self.players[at].id)]
    }

    fn entity_mut(&mut self, at: usize) -> &mut MultiplayerPlayerEntity {
        let i = index_of(&self.world.players, &self.players[at].id);
        &mut self.world.players[i]
    }

    /// Add a player (match start or drop-in). Drop-ins appear beside the nearest living player.
    pub fn add_player(&mut self, init: HostPlayerInit) {
        if self.index_by_id(&init.player_id).is_some() || self.players.len() >= 4 {
            return;
        }
        let def = CLASSES.0.iter().find(|c| c.id == init.class_id).unwrap_or(&CLASSES.0[0]);
        let max_hp = match def.base_stats.0.iter().find(|(k, _)| k.0 == "maxHp") {
            Some(&(_, v)) if v != 0.0 => v,
            _ => 100.0,
        };
        let slot = init.slot.clamp(0.0, 3.0);
        let drop_in = !self.players.is_empty();

        let mut x = (slot - 1.5) * 48.0;
        let mut y = 0.0;
        let mut level = 1.0;
        if drop_in {
            if let Some(anchor) = self.nearest_active(0.0, 0.0) {
                let e = self.entity(anchor);
                x = e.base.x + 40.0;
                y = e.base.y;
            }
            let (mut sum, mut n) = (0.0, 0.0);
            for at in 0..self.players.len() {
                if !self.entity(at).is_dead {
                    sum += self.players[at].level;
                    n += 1.0;
                }
            }
            if n > 0.0 {
                level = jround(sum / n).max(1.0);
            }
        }

        let weapons = vec![WeaponState {
            weapon_id: def.starting_weapon_id,
            level: 1.0,
            evolved: false,
            cooldown_timer: 0.0,
            ..WeaponState::default()
        }];
        let time = self.world.base.time;
        let entity = MultiplayerPlayerEntity {
            base: PlayerEntity {
                id: self.world.base.create_id(),
                x,
                y,
                radius: 12.0,
                facing_x: 1.0,
                facing_y: 0.0,
                hp: max_hp,
                max_hp,
                i_frames: if drop_in { REVIVE_INVULN } else { 0.0 },
                ..PlayerEntity::default()
            },
            player_id: init.player_id.clone(),
            class_id: init.class_id,
            color: Text(PLAYER_SLOT_COLORS[slot as usize]),
            slot,
            weapons: weapons.clone(),
            input_state: create_input_state(),
            camera: create_camera(1280.0, 720.0),
            last_input_time: time,
            join_time: time,
            ..MultiplayerPlayerEntity::default()
        };
        let player = HostPlayer {
            id: init.player_id.clone(),
            slot,
            class_id: init.class_id,
            sim: create_player_sim(init.class_id, weapons, create_input_state()),
            intent_x: 0.0,
            intent_y: 0.0,
            xp: 0.0,
            level,
            kills: 0.0,
            coins: 0.0,
            revives_given: 0.0,
            revives_received: 0.0,
            was_downed: false,
            level_up_queue: 0.0,
            pending: None,
            died_at: None,
            banished: Vec::new(),
            damage_this_step: 0.0,
        };
        self.players.push(player);
        self.players.sort_by(|a, b| a.slot.total_cmp(&b.slot));
        self.world.players.push(entity);
        self.last_entered = None;
        self.refresh_counts();
        if self.recording && self.status == HostStatus::Playing {
            self.recorder.join(self.tick, LogPlayer { id: init.player_id, class_id: init.class_id, slot });
        }
    }

    /// Remove a player for good (left past the reconnect grace).
    pub fn remove_player(&mut self, player_id: &str) {
        let Some(at) = self.index_by_id(player_id) else { return };
        if self.recording && self.status == HostStatus::Playing {
            self.recorder.leave(self.tick, player_id);
        }
        self.players.remove(at);
        self.world.players.retain(|e| e.player_id != player_id);
        self.last_entered = None;
        self.refresh_counts();
    }

    /// Movement intent from a guest (untrusted): finite, within the unit circle.
    pub fn set_input(&mut self, player_id: &str, mut dx: f64, mut dy: f64) {
        let Some(at) = self.index_by_id(player_id) else { return };
        if !dx.is_finite() || !dy.is_finite() {
            dx = 0.0;
            dy = 0.0;
        }
        let m = hypot(dx, dy);
        if m > 1.0 {
            dx /= m;
            dy /= m;
        }
        self.apply_intent(at, quantise_intent(dx), quantise_intent(dy));
    }

    /// Replay entry point: the run log's hundredths, applied as they are.
    pub fn set_quantised_input(&mut self, player_id: &str, qx: f64, qy: f64) {
        let Some(at) = self.index_by_id(player_id) else { return };
        self.apply_intent(at, qx.trunc().clamp(-100.0, 100.0), qy.trunc().clamp(-100.0, 100.0));
    }

    fn apply_intent(&mut self, at: usize, qx: f64, qy: f64) {
        // Never -0: the log is JSON, so the server's replay reads +0, and the two point a shot to different sides of
        // straight left. The TypeScript host keeps the -0 that `Math.round` gives; its server does not.
        let (qx, qy) = (qx + 0.0, qy + 0.0);
        let p = &mut self.players[at];
        p.intent_x = qx / 100.0;
        p.intent_y = qy / 100.0;
        if self.recording && self.status == HostStatus::Playing {
            self.recorder.input(self.tick, &p.id, qx, qy);
        }
        let time = self.world.base.time;
        self.entity_mut(at).last_input_time = time;
    }

    // ---- Level-ups -------------------------------------------------------------

    pub fn get_pending_level_up(&self, player_id: &str) -> Option<&PendingLevelUp> {
        self.players[self.index_by_id(player_id)?].pending.as_ref()
    }

    /// Players whose overlay is open.
    pub fn pending_level_up_players(&self) -> Vec<String> {
        self.players.iter().filter(|p| p.pending.is_some()).map(|p| p.id.clone()).collect()
    }

    /// Apply the player's pick. False if nothing is pending or the index is wrong.
    pub fn choose_upgrade(&mut self, player_id: &str, index: usize) -> bool {
        let Some(at) = self.index_by_id(player_id) else { return false };
        let Some(choice) = self.players[at].pending.as_ref().and_then(|p| p.choices.get(index)).cloned() else {
            return false;
        };
        self.apply_upgrade(at, choice);
        self.players[at].pending = None;
        if self.recording && self.status == HostStatus::Playing {
            self.recorder.pick(self.tick, player_id, index);
        }
        true
    }

    /// The replayable record of the run so far (to submit only when `recorder.overflow` is false).
    pub fn get_run_log(&self) -> RunLog {
        self.recorder.to_log(self.tick, self.seed, self.double_time)
    }

    // ---- Queries --------------------------------------------------------------

    pub fn player_ids(&self) -> Vec<String> {
        self.players.iter().map(|p| p.id.clone()).collect()
    }

    pub fn get_player(&self, player_id: &str) -> Option<&MultiplayerPlayerEntity> {
        self.index_by_id(player_id).map(|at| self.entity(at))
    }

    /// (level, xp, kills, coins)
    pub fn get_player_progress(&self, player_id: &str) -> Option<(f64, f64, f64, f64)> {
        let p = &self.players[self.index_by_id(player_id)?];
        Some((p.level, p.xp, p.kills, p.coins))
    }

    /// The loadout: the sim's `weapons`, `passives` and `catalysts`.
    pub fn get_loadout(&self, player_id: &str) -> Option<&PlayerSim> {
        self.index_by_id(player_id).map(|at| &self.players[at].sim)
    }

    pub fn get_player_stats(&self) -> Vec<HostPlayerStats> {
        (0..self.players.len())
            .map(|at| {
                let p = &self.players[at];
                let e = self.entity(at);
                HostPlayerStats {
                    player_id: p.id.clone(),
                    class_id: p.class_id,
                    slot: p.slot,
                    level: p.level,
                    kills: p.kills,
                    coins: p.coins,
                    time_survived: p.died_at.unwrap_or(self.world.base.time) - e.join_time,
                    revives_given: p.revives_given,
                    revives_received: p.revives_received,
                    was_downed: p.was_downed,
                    was_alive_at_end: !down(e),
                }
            })
            .collect()
    }

    /// Take the events raised since the last call.
    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    // ---- Step -----------------------------------------------------------------

    /// One fixed 60 Hz step. Nothing once the run is over.
    pub fn step(&mut self) {
        if self.status != HostStatus::Playing {
            return;
        }
        let scaled_dt = FIXED_DT * self.world.base.time_scale;
        self.tick += 1;
        self.world.base.time += scaled_dt;

        self.update_level_ups();
        self.update_downed_and_revive(scaled_dt);
        let act = self.collect_active();
        if act.is_empty() {
            let time = self.world.base.time;
            finish(&mut self.status, &mut self.events, time, HostStatus::Defeat);
            return;
        }

        let focus = act[((self.world.base.time / FOCUS_PERIOD).floor() as usize) % act.len()];
        self.world.base.class_id = self.players[focus].class_id;

        // Terrain around the team.
        let (mut cx, mut cy) = (0.0, 0.0);
        for &at in &act {
            let e = self.entity(at);
            cx += e.base.x;
            cy += e.base.y;
        }
        let world = &mut self.world.base;
        world.camera.x = cx / act.len() as f64;
        world.camera.y = cy / act.len() as f64;
        self.tile_gen.update(&world.camera);
        drain_tile_pickups(world, &mut self.tile_gen);

        self.apply_scaling(act.len() as f64);

        step_world_prep(&mut self.world.base, &mut self.rt, &mut self.tile_gen, scaled_dt);

        // ---- per player: movement, abilities, catalysts, weapons ----
        for &at in &act {
            self.with_player(at, |ph, p, entity_at| {
                refresh_inventory_stats(ph.world, ph.rt);
                if p == "berserker" {
                    ph.rt.effective_stats = Some(recompute_stats(ph.world, ph.rt));
                }
                let me = &ph.callbacks.players[entity_at];
                let (dx, dy) = if me.pending.is_some() { (0.0, 0.0) } else { (me.intent_x, me.intent_y) };
                ph.world.input_state.dx = dx;
                ph.world.input_state.dy = dy;
                let stats = ph.rt.effective_stats.expect("stats were refreshed");
                step_player_actions(ph.world, ph.rt, stats, scaled_dt);
            });
        }

        // ---- shared: enemy AI, boss ----
        // Sees what the last player's pass left in the single-player slots, as in the TypeScript.
        let standing = |e: &&MultiplayerPlayerEntity| !down(e) && !e.is_spectating;
        self.world.base.target_positions =
            self.world.players.iter().filter(standing).map(|e| (e.base.x, e.base.y)).collect();
        let last = self.last_entered.expect("someone acted");
        self.with_slots(last, last, false, |ph| {
            step_enemies_and_boss(ph.world, ph.rt, &mut ph.callbacks, scaled_dt);
        });

        // ---- per player: combat (each pass owns its player's projectiles) ----
        let step_id = f64::from(self.tick);
        for (i, &at) in act.iter().enumerate() {
            if self.entity(at).is_downed {
                continue;
            }
            let owner_id = self.players[at].id.clone();
            let mut damage = 0.0;
            self.with_player(at, |ph, _, _| {
                let stats = ph.rt.effective_stats.expect("stats were refreshed");
                let opts = CollisionOptions {
                    owner_id: Some(owner_id),
                    advance_shared: Some(i == 0),
                    step_id: Some(step_id),
                    skip_deaths: true,
                };
                damage = handle_collisions(
                    ph.world,
                    stats,
                    scaled_dt,
                    &mut ph.rt.ability_state,
                    &mut ph.callbacks,
                    ph.tile_gen,
                    &ph.rt.prop_hash,
                    &ph.rt.damageable_prop_hash,
                    &mut ph.rt.catalyst_states,
                    &opts,
                );
            });
            let e = self.entity_mut(at);
            e.damage_dealt += damage;
            e.threat_score = e.threat_score * 0.995 + damage;
            self.players[at].damage_this_step = damage;
        }
        if let Some(boss) = self.rt.boss_state.as_mut() {
            enforce_boss_dps_cap(boss, &mut self.world.base, scaled_dt);
        }

        // ---- deaths: credit each kill to its killer, run their on-kill hooks ----
        self.process_deaths(&act, focus);
        tick_corpses(&mut self.world.base, scaled_dt);

        // ---- per player: lifesteal and pickups (each pickup is its nearest player's) ----
        let mut buckets = self.bucket_pickups(&act);
        for (i, &at) in act.iter().enumerate() {
            if self.entity(at).is_downed {
                continue;
            }
            let damage = self.players[at].damage_this_step;
            let bucket = &mut buckets[i];
            self.with_player(at, |ph, _, _| {
                ph.world.pickups = std::mem::take(bucket);
                let stats = ph.rt.effective_stats.expect("stats were refreshed");
                step_player_post(ph.world, ph.rt, stats, &mut ph.callbacks, scaled_dt, damage);
                *bucket = std::mem::take(&mut ph.world.pickups);
            });
        }
        self.world.base.pickups = buckets.concat();

        // ---- shared: particles, wave director (team-scaled), animation ----
        let wave_delta = scaled_dt * self.world.scaling_state.spawn_budget_multiplier;
        let last = self.last_entered.expect("someone acted");
        self.with_slots(focus, last, false, |ph| {
            ph.world.class_id = ph.callbacks.players[focus].class_id;
            step_world_post(ph.world, ph.rt, &mut ph.callbacks, scaled_dt, false, wave_delta);
        });
        self.scale_new_enemies();

        self.check_team_wipe();
    }

    // ---- Snapshots ---------------------------------------------------------------

    pub fn get_snapshot(&mut self) -> GameStateSnapshot {
        let mut players = Vec::with_capacity(self.players.len());
        let mut near = Vec::with_capacity(self.players.len());
        for (at, p) in self.players.iter().enumerate() {
            let e = self.entity(at);
            let state = if e.is_dead {
                PLAYER_DEAD
            } else if e.is_downed {
                PLAYER_DOWNED
            } else {
                PLAYER_ALIVE
            };
            let b = &e.base;
            if state != PLAYER_DEAD {
                near.push((b.x, b.y));
            }
            players.push(PlayerStateSnapshot {
                player_id: p.id.clone(),
                x: quantise(b.x),
                y: quantise(b.y),
                hp: b.hp.ceil().max(0.0),
                max_hp: jround(b.max_hp),
                fx: jround(b.facing_x * 100.0),
                fy: jround(b.facing_y * 100.0),
                state,
                down_timer: e.down_timer.max(0.0).ceil(),
                revive: jround(e.revival_progress.clamp(0.0, 1.0) * 100.0),
                invuln: b.i_frames > 0.0,
                class_id: p.class_id.to_string(),
                slot: p.slot,
                level: p.level,
                kills: p.kills,
                coins: p.coins,
                level_up_pending: p.pending.is_some(),
            });
        }
        // With everyone dead there is still terrain to see.
        if near.is_empty() {
            near.extend((0..self.players.len()).map(|at| {
                let e = &self.entity(at).base;
                (e.x, e.y)
            }));
        }
        let world = &self.world.base;
        let src = SnapshotSource {
            tick: f64::from(self.tick),
            time: world.time,
            shared_kills: self.world.shared_kills,
            boss_active: world.boss_active,
            boss_warning: world.boss_warning.as_ref(),
            players,
            enemies: &world.enemies,
            projectiles: &world.projectiles,
            pickups: &world.pickups,
        };
        encode_snapshot(&src, &near)
    }

    // ---- internals ---------------------------------------------------------------

    fn refresh_counts(&mut self) {
        self.world.player_count = self.players.len() as f64;
        self.world.alive_player_count = self.world.players.iter().filter(|e| !down(e)).count() as f64;
    }

    /// Indices into `players` of those standing, in slot order.
    fn collect_active(&mut self) -> Vec<usize> {
        let act = (0..self.players.len()).filter(|&at| !down(self.entity(at))).collect();
        self.refresh_counts();
        act
    }

    fn nearest_active(&self, x: f64, y: f64) -> Option<usize> {
        let mut best = None;
        let mut best_d = f64::INFINITY;
        for at in 0..self.players.len() {
            let e = self.entity(at);
            if down(e) {
                continue;
            }
            let (dx, dy) = (e.base.x - x, e.base.y - y);
            let d = dx * dx + dy * dy;
            if d < best_d {
                best_d = d;
                best = Some(at);
            }
        }
        best
    }

    /// Run `f` with the entity of `players[who]` as `world.player` and the lists of `players[slots]` in the
    /// single-player slots. `current` says whether callbacks are that player's.
    fn with_slots(&mut self, who: usize, slots: usize, current: bool, f: impl FnOnce(&mut Phase<'_>)) {
        let entity_at = index_of(&self.world.players, &self.players[who].id);
        let mut entity = std::mem::take(&mut self.world.players[entity_at].base);
        let base = &mut self.world.base;
        swap_in(base, &mut self.rt, &mut entity, &mut self.players[slots].sim);
        let mut phase = Phase {
            world: base,
            rt: &mut self.rt,
            tile_gen: &mut self.tile_gen,
            callbacks: Callbacks {
                players: &mut self.players,
                entities: &self.world.players,
                trickle: &mut self.world.xp_trickle_accum,
                shared_kills: &mut self.world.shared_kills,
                events: &mut self.events,
                bosses_defeated: &mut self.bosses_defeated,
                status: &mut self.status,
                current: current.then_some(who),
            },
        };
        f(&mut phase);
        swap_out(&mut self.world.base, &mut self.rt, &mut entity, &mut self.players[slots].sim);
        self.world.players[entity_at].base = entity;
    }

    /// A player-owned phase: `f` is given the class and the index into `players`; what follows every phase is done.
    fn with_player(&mut self, at: usize, f: impl FnOnce(&mut Phase<'_>, &str, usize)) {
        self.last_entered = Some(at);
        let class_id = self.players[at].class_id;
        let id = self.players[at].id.clone();
        self.with_slots(at, at, true, |ph| {
            f(ph, &class_id, at);
            after_phase(ph.world, &id);
        });
        self.check_downed(at);
    }

    fn check_downed(&mut self, at: usize) {
        let e = self.entity_mut(at);
        if down(e) || !(e.base.hp <= 0.0) {
            return;
        }
        e.base.hp = 0.0;
        e.is_downed = true;
        e.down_timer = DOWN_SECONDS;
        e.revival_progress = 0.0;
        e.reviver_id = None;
        e.base.i_frames = 0.0;
        let time = self.world.base.time;
        let p = &mut self.players[at];
        p.was_downed = true;
        self.events.push(event(time, GameEventType::PlayerDowned, Some(&p.id), None));
    }

    fn process_deaths(&mut self, act: &[usize], focus: usize) {
        // A kill of someone who is no longer standing, or of nobody, falls to the focus player.
        let standing: Vec<String> =
            self.world.players.iter().filter(|e| !down(e)).map(|e| e.player_id.clone()).collect();
        let focus_id = self.players[focus].id.clone();
        for e in &mut self.world.base.enemies {
            if e.hp <= 0.0 && !e.is_dead && !e.last_hit_by.as_ref().is_some_and(|k| standing.contains(k)) {
                e.last_hit_by = Some(focus_id.clone());
            }
        }
        for &at in act {
            if self.entity(at).is_downed {
                continue;
            }
            let id = self.players[at].id.clone();
            self.with_player(at, |ph, _, _| {
                let stats = ph.rt.effective_stats.expect("stats were refreshed");
                process_enemy_deaths(
                    ph.world,
                    stats,
                    &mut ph.rt.ability_state,
                    &mut ph.callbacks,
                    &mut ph.rt.catalyst_states,
                    Some(&|e| e.last_hit_by.as_deref() == Some(id.as_str())),
                );
            });
        }
    }

    /// The pickups, shared out: one list for each of `act`.
    fn bucket_pickups(&mut self, act: &[usize]) -> Vec<Vec<PickupEntity>> {
        let at_of: Vec<(f64, f64)> = act
            .iter()
            .map(|&at| {
                let e = &self.entity(at).base;
                (e.x, e.y)
            })
            .collect();
        let mut buckets: Vec<Vec<PickupEntity>> = vec![Vec::new(); act.len()];
        for pk in std::mem::take(&mut self.world.base.pickups) {
            let mut best = 0;
            let mut best_d = f64::INFINITY;
            for (i, &(x, y)) in at_of.iter().enumerate() {
                let (dx, dy) = (x - pk.x, y - pk.y);
                let d = dx * dx + dy * dy;
                if d < best_d {
                    best_d = d;
                    best = i;
                }
            }
            buckets[best].push(pk);
        }
        buckets
    }

    // ---- downed / revive / level-up timers ------------------------------------------

    fn update_downed_and_revive(&mut self, dt: f64) {
        for at in 0..self.players.len() {
            let e = self.entity(at);
            if !e.is_downed || e.is_dead {
                continue;
            }
            let (ex, ey) = (e.base.x, e.base.y);
            self.entity_mut(at).down_timer -= dt;

            // The nearest standing teammate within reach fills the revive bar.
            let mut reviver = None;
            let mut best_d = REVIVE_RADIUS * REVIVE_RADIUS;
            for q in 0..self.players.len() {
                let other = self.entity(q);
                if q == at || down(other) {
                    continue;
                }
                let (dx, dy) = (other.base.x - ex, other.base.y - ey);
                let d = dx * dx + dy * dy;
                if d <= best_d {
                    best_d = d;
                    reviver = Some(q);
                }
            }
            let by = reviver.map(|q| self.players[q].id.clone());
            let time = self.world.base.time;
            let e = self.entity_mut(at);
            if let Some(by) = &by {
                e.reviver_id = Some(by.clone());
                e.revival_progress += dt / REVIVE_SECONDS;
            } else {
                e.reviver_id = None;
                e.revival_progress = (e.revival_progress - dt / REVIVE_SECONDS).max(0.0);
            }

            if let Some(q) = reviver.filter(|_| e.revival_progress >= 1.0) {
                e.is_downed = false;
                e.down_timer = 0.0;
                e.revival_progress = 0.0;
                e.reviver_id = None;
                e.base.hp = (e.base.max_hp * REVIVE_HP_FRACTION).ceil().max(1.0);
                e.base.i_frames = REVIVE_INVULN;
                self.players[q].revives_given += 1.0;
                self.players[at].revives_received += 1.0;
                let data = GameEventData { by, ..GameEventData::default() };
                let id = &self.players[at].id;
                self.events.push(event(time, GameEventType::PlayerRevived, Some(id), Some(data)));
            } else if e.down_timer <= 0.0 {
                e.is_downed = false;
                e.is_dead = true;
                e.is_spectating = true;
                e.base.hp = 0.0;
                e.revival_progress = 0.0;
                e.reviver_id = None;
                let p = &mut self.players[at];
                p.died_at = Some(time);
                p.pending = None;
                p.level_up_queue = 0.0;
                self.events.push(event(time, GameEventType::PlayerDead, Some(&p.id), None));
            }
        }
    }

    fn update_level_ups(&mut self) {
        for at in 0..self.players.len() {
            let e = self.entity(at);
            if e.is_dead {
                continue;
            }
            let downed = e.is_downed;
            let time = self.world.base.time;
            let p = &mut self.players[at];
            if p.pending.is_none() && p.level_up_queue > 0.0 && !downed {
                p.level_up_queue -= 1.0;
                let choices = generate_upgrade_choices(
                    &mut self.world.base.rng,
                    &p.sim.weapons,
                    &p.sim.passives,
                    &p.sim.catalysts,
                    &p.banished,
                    false,
                    0.0,
                );
                if !choices.is_empty() {
                    p.pending = Some(PendingLevelUp { choices, remaining: self.level_up_timeout });
                    let data = GameEventData { level: Some(p.level), ..GameEventData::default() };
                    self.events.push(event(time, GameEventType::PlayerLevelUp, Some(&p.id), Some(data)));
                }
            }
            if self.players[at].pending.is_none() {
                continue;
            }
            // The overlay never stops the world; the player cannot be hurt while it is open.
            let e = self.entity_mut(at);
            e.base.i_frames = e.base.i_frames.max(0.1);
            let Some(pending) = self.players[at].pending.as_mut() else { continue };
            pending.remaining -= FIXED_DT;
            if pending.remaining <= 0.0 {
                if let Some(choice) = pending.choices.first().cloned() {
                    self.apply_upgrade(at, choice);
                }
                self.players[at].pending = None;
            }
        }
    }

    /// Changes the loadout in place (a weapon's swing count stays with it).
    fn apply_upgrade(&mut self, at: usize, choice: UpgradeChoice) {
        let p = &mut self.players[at];
        let sim = &mut p.sim;
        let room = sim.passives.len() + sim.catalysts.len() < 6;
        match choice {
            UpgradeChoice::NewWeapon { weapon_id } => {
                if sim.weapons.len() < 6 && !sim.weapons.iter().any(|w| w.weapon_id == weapon_id) {
                    sim.weapons.push(WeaponState {
                        weapon_id,
                        level: 1.0,
                        evolved: false,
                        cooldown_timer: 0.0,
                        ..WeaponState::default()
                    });
                }
            }
            UpgradeChoice::UpgradeWeapon { weapon_id, .. } => {
                if let Some(w) = sim.weapons.iter_mut().find(|w| w.weapon_id == weapon_id)
                    && w.level < 8.0
                {
                    w.level += 1.0;
                }
            }
            UpgradeChoice::NewPassive { passive_id } => {
                if room && !sim.passives.iter().any(|x| x.passive_id == passive_id) {
                    sim.passives.push(PassiveState { passive_id, level: 1.0 });
                }
            }
            UpgradeChoice::UpgradePassive { passive_id, .. } => {
                if let Some(x) = sim.passives.iter_mut().find(|x| x.passive_id == passive_id)
                    && x.level < 5.0
                {
                    x.level += 1.0;
                }
            }
            UpgradeChoice::NewCatalyst { catalyst_id } => {
                if room && !sim.catalysts.iter().any(|x| x.catalyst_id == catalyst_id) {
                    sim.catalysts.push(CatalystState { catalyst_id, level: 1.0 });
                }
            }
            UpgradeChoice::UpgradeCatalyst { catalyst_id, .. } => {
                if let Some(x) = sim.catalysts.iter_mut().find(|x| x.catalyst_id == catalyst_id)
                    && x.level < 3.0
                {
                    x.level += 1.0;
                }
            }
            UpgradeChoice::Gold { amount } => p.coins += amount,
        }
        if let Some(evo) = check_evolution(&sim.weapons, &sim.catalysts) {
            if let Some(w) = sim.weapons.iter_mut().find(|w| w.weapon_id == evo.weapon_id) {
                w.weapon_id = evo.evolved_id;
                w.evolved = true;
            }
            if let Some(i) = sim.catalysts.iter().position(|x| x.catalyst_id == evo.consumed_catalyst_id) {
                sim.catalysts.remove(i);
            }
        }
        // Stats are kept until the loadout's size changes; a level must refresh them too.
        sim.effective_stats = None;
    }

    // ---- scaling --------------------------------------------------------------------

    fn apply_scaling(&mut self, alive: f64) {
        let s = &mut self.world.scaling_state;
        let extra = (alive - 1.0).max(0.0);
        s.target_player_count = alive;
        s.current_player_count = alive;
        s.hp_multiplier = 1.0 + 0.5 * extra;
        s.damage_multiplier = 1.0 + 0.15 * extra;
        s.spawn_budget_multiplier = 1.0 + 0.6 * extra;
        s.boss_hp_multiplier = 1.0 + 0.8 * extra;
        s.coin_drop_rate = 1.0;
    }

    /// Enemies made since the last step take the team's multipliers once.
    fn scale_new_enemies(&mut self) {
        let s = &self.world.scaling_state;
        let from = self.scaled_max_id;
        if self.world.base.next_id == from {
            return;
        }
        self.scaled_max_id = self.world.base.next_id;
        if s.hp_multiplier == 1.0 && s.damage_multiplier == 1.0 && s.boss_hp_multiplier == 1.0 {
            return;
        }
        for e in &mut self.world.base.enemies {
            if e.id <= from {
                continue;
            }
            let hp_mul = if e.is_boss { s.boss_hp_multiplier } else { s.hp_multiplier };
            e.hp *= hp_mul;
            e.max_hp *= hp_mul;
            e.damage *= s.damage_multiplier;
        }
    }

    // ---- end of run -----------------------------------------------------------------

    fn check_team_wipe(&mut self) {
        if self.status != HostStatus::Playing || self.world.players.iter().any(|e| !down(e)) {
            return;
        }
        let time = self.world.base.time;
        self.events.push(event(time, GameEventType::Tpk, None, None));
        finish(&mut self.status, &mut self.events, time, HostStatus::Defeat);
    }
}

/// After any phase of a player: stamp what they spawned, credit what they killed. (Then `check_downed`.)
fn after_phase(w: &mut GameWorld, id: &str) {
    let mine = |owner: &mut Option<String>| {
        if owner.is_none() {
            *owner = Some(id.to_owned());
        }
    };
    w.projectiles.iter_mut().filter(|p| !p.is_enemy).for_each(|p| mine(&mut p.owner_id));
    w.melee_hitboxes.iter_mut().for_each(|h| mine(&mut h.owner_id));
    w.auras.iter_mut().for_each(|a| mine(&mut a.owner_id));
    w.summons.iter_mut().for_each(|s| mine(&mut s.owner_id));
    w.enemies.iter_mut().filter(|e| e.hp <= 0.0 && !e.is_dead).for_each(|e| mine(&mut e.last_hit_by));
}

pub fn create_host_sim(opts: HostSimOptions) -> Result<HostSim, &'static str> {
    HostSim::new(opts)
}
