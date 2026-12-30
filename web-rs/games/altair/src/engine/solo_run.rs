//! `solo/solo-run.ts`. The run store is a field (not process-wide). `SoloHooks` are a queue the screens drain: they
//! never touch the sim. The callbacks are a struct of `store`, the loadout and `hooks`, borrowed beside world and rt.

use kit::data::Text;

use super::camera::create_camera;
use super::data;
use super::game_loop::{create_game_world, create_tile_generator};
use super::level_up_system::{check_evolution, generate_upgrade_choices};
use super::loadout::final_coins_for;
use super::particle_system::{spawn_evolution, spawn_level_up};
use super::sim_runtime::{GameLoopCallbacks, SimRuntime, create_sim_runtime};
use super::sim_step::{drain_tile_pickups, refresh_inventory_stats, step_simulation};
use super::sim_version::sim_version;
use super::solo_log::{
    KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_UP, SOLO_LOG_VERSION, SoloEnd, SoloEvent, SoloEventKind, SoloLoadout, SoloLog,
    SoloRecorder, clamp_viewport, quantise_stick,
};
use super::store::{CoinBreakdown, CoinSource, GamePhase, RunStore, StartRun, UpgradeChoice};
use super::tile_generator::TileGenerator;
use super::types::{Camera, CatalystState, GameWorld, InputState, PassiveState, WeaponState};

pub const FIXED_DT: f64 = 1.0 / 60.0;

#[derive(Clone, Debug)]
pub struct SoloSetup {
    pub seed: u32,
    pub class_id: Text,
    pub double_time: bool,
    pub loadout: SoloLoadout,
}

#[derive(Clone, Copy, Debug)]
pub enum SoloHook {
    PlayerHit,
    Heal,
    Xp(f64),
    LevelUp,
    Coin(f64),
    Kill(Text),
    /// One for each.
    EnemySpawn(Text),
    BossSpawn(Text),
    BossKill(Text),
    WeaponDisable(f64),
    Revive,
    Death(Option<Text>),
    Picked,
    Rerolled,
    Evolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoloStatus {
    Victory,
    Dead,
    Incomplete,
}

#[derive(Clone, Debug)]
pub struct SoloResult {
    pub status: SoloStatus,
    pub steps: u32,
    pub game_time: f64,
    pub kills: f64,
    pub level: f64,
    pub xp: f64,
    pub run_coins: f64,
    pub final_coins: f64,
    pub coin_breakdown: CoinBreakdown,
    pub bosses_defeated: Vec<Text>,
}

/// Its stream is `world.rng`, seeded from `setup.seed`.
pub struct SoloRun {
    pub world: GameWorld,
    pub tile_gen: TileGenerator,
    pub rt: SimRuntime,
    pub store: RunStore,
    pub setup: SoloSetup,
    pub recorder: SoloRecorder,
    pub tick: u32,
    pub ended: Option<SoloEnd>,
    pub hooks: Vec<SoloHook>,
    pub sim_cam: Camera,
    pub vw: f64,
    pub vh: f64,
    pub initial_vw: f64,
    pub initial_vh: f64,
}

/// `syncStoreToWorld`: the world's lists made anew from the store's, keeping a weapon's timers by its place.
pub fn sync_store_to_world(store: &RunStore, world: &mut GameWorld) {
    world.weapons = store
        .weapons
        .iter()
        .enumerate()
        .map(|(i, slot)| {
            let had = world.weapons.get(i);
            WeaponState {
                weapon_id: slot.weapon_id,
                level: slot.level,
                evolved: slot.evolved,
                cooldown_timer: had.map_or(0.0, |w| w.cooldown_timer),
                active_timer: had.and_then(|w| w.active_timer),
                orbit_angle: had.and_then(|w| w.orbit_angle),
                windup_timer: None,
                block_timer: None,
                swing_count: 0,
            }
        })
        .collect();
    world.passives =
        store.passives.iter().map(|p| PassiveState { passive_id: p.passive_id, level: p.level }).collect();
    world.catalysts =
        store.catalysts.iter().map(|c| CatalystState { catalyst_id: c.catalyst_id, level: c.level }).collect();
}

fn roll_choices(world: &mut GameWorld, store: &RunStore, loadout: &SoloLoadout) -> Vec<UpgradeChoice> {
    generate_upgrade_choices(
        &mut world.rng,
        &world.weapons,
        &world.passives,
        &world.catalysts,
        &store.banished_ids,
        loadout.extra_choice,
        loadout.catalyst_affinity * 15.0,
    )
}

/// The rules that used to be `GameScreen`'s callbacks.
struct Rules<'a> {
    store: &'a mut RunStore,
    loadout: &'a SoloLoadout,
    hooks: &'a mut Vec<SoloHook>,
}

impl GameLoopCallbacks for Rules<'_> {
    fn on_player_damage(&mut self, world: &mut GameWorld, _amount: f64, source_def_id: Option<Text>) {
        self.hooks.push(SoloHook::PlayerHit);
        self.store.hp = world.player.hp;
        if world.player.hp > 0.0 {
            return;
        }
        if self.store.revivals_remaining > 0.0 {
            self.store.revive();
            world.player.hp = world.player.max_hp;
            world.player.i_frames = 2.0;
            // Nearby enemy shots go, so that the player does not fall again at once.
            let (x, y) = (world.player.x, world.player.y);
            world.projectiles.retain(|p| {
                let (dx, dy) = (p.x - x, p.y - y);
                !(p.is_enemy && dx * dx + dy * dy <= 150.0 * 150.0)
            });
            self.hooks.push(SoloHook::Revive);
        } else {
            self.hooks.push(SoloHook::Death(source_def_id));
            self.store.time_survived = world.time;
            self.store.die();
        }
    }

    fn on_player_heal(&mut self, world: &mut GameWorld, _amount: f64) {
        self.hooks.push(SoloHook::Heal);
        self.store.hp = world.player.hp;
    }

    fn on_xp_gain(&mut self, world: &mut GameWorld, amount: f64) {
        self.hooks.push(SoloHook::Xp(amount));
        if self.store.add_xp(amount) {
            self.hooks.push(SoloHook::LevelUp);
            let choices = roll_choices(world, self.store, self.loadout);
            self.store.set_upgrade_choices(choices);
            spawn_level_up(world, world.player.x, world.player.y);
        }
    }

    fn on_coin_gain(&mut self, _world: &mut GameWorld, amount: f64) {
        self.hooks.push(SoloHook::Coin(amount));
        self.store.add_coins(amount, CoinSource::EnemyDrops);
    }

    fn on_kill(&mut self, _world: &mut GameWorld, def_id: Text) {
        self.hooks.push(SoloHook::Kill(def_id));
        self.store.add_kill();
    }

    fn on_enemy_spawns(&mut self, _world: &mut GameWorld, def_ids: &[Text]) {
        self.hooks.extend(def_ids.iter().map(|id| SoloHook::EnemySpawn(*id)));
    }

    fn on_level_up(&mut self, _world: &mut GameWorld) {}

    fn on_boss_spawn(&mut self, _world: &mut GameWorld, boss_id: Text) {
        self.hooks.push(SoloHook::BossSpawn(boss_id));
        self.store.set_boss_active(true);
    }

    fn on_boss_kill(&mut self, _world: &mut GameWorld, boss_id: Text) {
        self.hooks.push(SoloHook::BossKill(boss_id));
        self.store.set_boss_active(false);
        self.store.record_boss_kill(boss_id);
        self.store.add_coins(25.0, CoinSource::BossKills);
    }

    fn on_victory(&mut self, world: &mut GameWorld) {
        self.store.time_survived = world.time;
        self.store.victory();
    }

    fn on_weapon_disable(&mut self, _world: &mut GameWorld, duration: f64) {
        self.hooks.push(SoloHook::WeaponDisable(duration));
    }
}

impl SoloRun {
    pub fn new(setup: SoloSetup, viewport_w: f64, viewport_h: f64) -> Self {
        let vw = clamp_viewport(viewport_w);
        let vh = clamp_viewport(viewport_h);
        let loadout = &setup.loadout;

        let mut world = create_game_world(vw, vh, setup.class_id, setup.double_time, setup.seed);
        // The sim reads a camera of its own: the drawn one follows the player by the frame, which no replay can.
        let mut sim_cam = create_camera(vw, vh);
        let mut tile_gen = create_tile_generator();
        let mut rt = create_sim_runtime(&world);
        if let Some(stats) = &loadout.stats {
            rt.meta_bonuses = stats.clone();
        }
        let heat = data::clamp_heat(loadout.heat.unwrap_or(0.0));
        if heat > 0.0 {
            world.heat = Some(heat);
        }

        let mut store = RunStore::default();
        store.start_run(StartRun {
            class_id: setup.class_id,
            double_time: setup.double_time,
            meta_rerolls: loadout.rerolls,
            meta_banishes: loadout.banishes,
            meta_revival: loadout.revival,
            extra_choice: loadout.extra_choice,
            heat,
        });
        if let Some(first) = world.weapons.first() {
            store.add_weapon(first.weapon_id);
        }
        store.hp = world.player.hp;
        store.max_hp = world.player.max_hp;

        // The terrain is there before the first frame.
        sim_cam.x = world.player.x;
        sim_cam.y = world.player.y;
        tile_gen.update(&sim_cam);

        Self {
            world,
            tile_gen,
            rt,
            store,
            setup,
            recorder: SoloRecorder::new(vw, vh),
            tick: 0,
            ended: None,
            hooks: Vec::new(),
            sim_cam,
            vw,
            vh,
            initial_vw: vw,
            initial_vh: vh,
        }
    }

    /// `keys` are the `KEY_*` bits. The TypeScript's sim input is `world.input_state`.
    pub fn set_input(&mut self, mdx: f64, mdy: f64, keys: u32) {
        self.recorder.input(self.tick, mdx, mdy, keys);
        let input = &mut self.world.input_state;
        input.dx = mdx / 100.0;
        input.dy = mdy / 100.0;
        input.keys.clear();
        for (bit, name) in [(KEY_UP, "w"), (KEY_DOWN, "s"), (KEY_LEFT, "a"), (KEY_RIGHT, "d")] {
            if keys & bit != 0 {
                input.keys.push(name.into());
            }
        }
    }

    /// The canvas was resized: recorded, because the terrain window decides which props there are.
    pub fn set_viewport(&mut self, w: f64, h: f64) {
        let (w, h) = (clamp_viewport(w), clamp_viewport(h));
        if w == self.vw && h == self.vh {
            return;
        }
        self.vw = w;
        self.vh = h;
        self.recorder.viewport(self.tick, w, h);
    }

    pub fn can_step(&self) -> bool {
        self.ended.is_none() && self.store.phase == GamePhase::Playing
    }

    /// `live` is the input now; None when replaying.
    pub fn step(&mut self, live: Option<&InputState>) -> bool {
        if !self.can_step() {
            return false;
        }
        if let Some(live) = live {
            let has = |a: &str, b: &str| live.keys.iter().any(|k| k == a || k == b);
            let mut keys = 0;
            for (bit, a, b) in [
                (KEY_UP, "w", "arrowup"),
                (KEY_DOWN, "s", "arrowdown"),
                (KEY_LEFT, "a", "arrowleft"),
                (KEY_RIGHT, "d", "arrowright"),
            ] {
                if has(a, b) {
                    keys |= bit;
                }
            }
            let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
            self.set_input(quantise_stick(finite(live.dx)), quantise_stick(finite(live.dy)), keys);
        }

        refresh_inventory_stats(&mut self.world, &mut self.rt);
        self.sim_cam.x = self.world.player.x;
        self.sim_cam.y = self.world.player.y;
        self.sim_cam.width = self.vw;
        self.sim_cam.height = self.vh;
        self.sim_cam.shake_intensity = 0.0;
        self.sim_cam.shake_duration = 0.0;
        let drawn = self.world.camera;
        self.world.camera = self.sim_cam;
        self.tile_gen.update(&self.world.camera);
        drain_tile_pickups(&mut self.world, &mut self.tile_gen);
        let mut rules = Rules { store: &mut self.store, loadout: &self.setup.loadout, hooks: &mut self.hooks };
        step_simulation(&mut self.world, &mut self.rt, &mut self.tile_gen, &mut rules, FIXED_DT);
        self.sim_cam = self.world.camera;
        self.world.camera = drawn;
        if self.sim_cam.shake_duration > 0.0 {
            self.world.camera.shake_intensity = self.sim_cam.shake_intensity;
            self.world.camera.shake_duration = self.sim_cam.shake_duration;
        }

        self.tick += 1;
        match self.store.phase {
            GamePhase::Dead => self.ended = Some(SoloEnd::Dead),
            GamePhase::Victory => self.ended = Some(SoloEnd::Victory),
            _ => {}
        }
        true
    }

    fn choosing(&self) -> bool {
        self.ended.is_none() && self.store.phase == GamePhase::Upgrading
    }

    pub fn pick(&mut self, index: usize) -> bool {
        if !self.choosing() || index >= self.store.upgrade_choices.len() {
            return false;
        }
        self.recorder.pick(self.tick, index);
        self.store.pick_upgrade(index);
        sync_store_to_world(&self.store, &mut self.world);
        if let Some(evolution) = check_evolution(&self.world.weapons, &self.world.catalysts) {
            // As the TypeScript store: the catalyst stays.
            self.store.evolve_weapon(evolution.weapon_id, evolution.evolved_id);
            sync_store_to_world(&self.store, &mut self.world);
            let (x, y) = (self.world.player.x, self.world.player.y);
            spawn_evolution(&mut self.world, x, y);
            self.hooks.push(SoloHook::Evolved);
        }
        self.hooks.push(SoloHook::Picked);
        true
    }

    pub fn reroll(&mut self) -> bool {
        if !self.choosing() || self.store.rerolls_remaining <= 0.0 {
            return false;
        }
        self.recorder.reroll(self.tick);
        let choices = roll_choices(&mut self.world, &self.store, &self.setup.loadout);
        self.store.reroll(choices);
        self.hooks.push(SoloHook::Rerolled);
        true
    }

    pub fn banish(&mut self, index: usize) -> bool {
        if !self.choosing() || self.store.banishes_remaining <= 0.0 || index >= self.store.upgrade_choices.len() {
            return false;
        }
        self.recorder.banish(self.tick, index);
        self.store.banish(index);
        true
    }

    /// One decoded event (replay). False when it is illegal now.
    pub fn apply(&mut self, event: SoloEvent) -> bool {
        match event.kind {
            SoloEventKind::Input { mdx, mdy, keys } => {
                self.set_input(mdx, mdy, keys);
                true
            }
            SoloEventKind::Pick { choice } => self.pick(choice),
            SoloEventKind::Reroll => self.reroll(),
            SoloEventKind::Banish { index } => self.banish(index),
            SoloEventKind::Viewport { w, h } => {
                self.set_viewport(w, h);
                true
            }
        }
    }

    pub fn result(&self) -> SoloResult {
        let s = &self.store;
        SoloResult {
            status: match self.ended {
                Some(SoloEnd::Dead) => SoloStatus::Dead,
                Some(SoloEnd::Victory) => SoloStatus::Victory,
                _ => SoloStatus::Incomplete,
            },
            steps: self.tick,
            game_time: self.world.time,
            kills: s.kills,
            level: s.level,
            xp: s.xp,
            run_coins: s.coins,
            final_coins: final_coins_for(
                s.coins,
                self.setup.loadout.greed,
                self.setup.double_time,
                self.setup.loadout.heat.unwrap_or(0.0),
            ),
            coin_breakdown: s.coin_breakdown,
            bosses_defeated: s.bosses_defeated_this_run.clone(),
        }
    }

    /// The replayable record. `end` is how the run stopped (`Quit` when the player left it running).
    pub fn to_log(&self, end: Option<SoloEnd>) -> SoloLog {
        SoloLog {
            v: SOLO_LOG_VERSION,
            sim: Some(sim_version()),
            seed: f64::from(self.setup.seed),
            class_id: self.setup.class_id.0.to_string(),
            double_time: self.setup.double_time,
            loadout: self.setup.loadout.clone(),
            vw: self.initial_vw,
            vh: self.initial_vh,
            steps: f64::from(self.tick),
            end: end.or(self.ended).unwrap_or(SoloEnd::Quit),
            ev: self.recorder.ev.clone(),
        }
    }

    pub fn drain_hooks(&mut self) -> Vec<SoloHook> {
        std::mem::take(&mut self.hooks)
    }
}
