//! `multiplayer/snapshot-view.ts`, and `renderer.ts`'s `PlayerMarker`. The world a co-op client draws, built from
//! snapshots; entities are kept by id so that their animation goes on from frame to frame.

use std::borrow::Cow;
use std::collections::HashMap;

use kit::data::Text;

use super::snapshot::{DecodedPlayer, DecodedSnapshot};
use super::types::PLAYER_ALIVE;
use crate::engine::animation::{
    AnimationState, SheetId, create_anim_state, pick_directional_anim, update_animation, update_enemy_animation,
};
use crate::engine::data::{self, BOSSES, CLASSES, SPRITES};
use crate::engine::game_loop::create_game_world;
use crate::engine::types::{
    BossWarning, EnemyEntity, GameWorld, PickupEntity, ProjectileEntity,
};

const PLAYER_RADIUS: f64 = 12.0;
const CORPSE_SECONDS: f64 = 1.5;
/// A still projectile at least this big is a lingering pool (the wire has no flag for one).
const POOL_MIN_RADIUS: f64 = 30.0;

#[derive(Clone, Debug)]
pub struct PlayerMarker {
    pub player_id: String,
    pub name: String,
    pub color: String,
    pub class_id: Text,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub facing_x: f64,
    pub facing_y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub state: u8,
    pub down_timer: f64,
    pub revive: f64,
    pub is_local: bool,
    pub anim_state: Option<AnimationState>,
}

#[derive(Clone, Debug)]
pub struct RosterEntry {
    pub name: String,
    pub color: String,
}

#[derive(Clone, Debug)]
pub struct BossView {
    pub def_id: Text,
    pub name: Text,
    pub title: Text,
    pub hp_frac: f64,
    pub color: Text,
}

#[derive(Default)]
pub struct SnapshotView {
    pub world: GameWorld,
    /// Every player, in the snapshot's order.
    pub markers: Vec<PlayerMarker>,
    pub players: Vec<DecodedPlayer>,
    pub boss: Option<BossView>,
    pub shared_kills: f64,
    pub time: f64,
    pub local_player_id: String,
    pub follow_id: String,
    prev_pos: HashMap<String, (f64, f64)>,
    prev_enemy_hp: HashMap<u32, f64>,
    dead_since: HashMap<u32, f64>,
}

fn has_sheet(class_id: &str) -> bool {
    let name = format!("/characters/{}.png", class_id.replace('_', "-"));
    SPRITES.sheets.0.iter().any(|s| s.src.ends_with(name.as_str()))
}

fn animate(
    state: Option<AnimationState>,
    class_id: Text,
    fx: f64,
    fy: f64,
    moving: bool,
    dt: f64,
) -> Option<AnimationState> {
    if !has_sheet(&class_id) {
        return state;
    }
    let (kind, _) = pick_directional_anim(fx, fy, moving);
    let sheet = SheetId::Player(class_id);
    let mut state = match state {
        Some(s) if s.kind == kind && s.sheet == sheet => s,
        _ => create_anim_state(sheet, kind),
    };
    update_animation(&mut state, dt);
    Some(state)
}

impl SnapshotView {
    /// The camera is 1280 by 720 until the screen says otherwise (`world.camera`).
    pub fn new() -> Self {
        let class = CLASSES.0[0].id;
        Self { world: create_game_world(1280.0, 720.0, class, false, 0), ..Self::default() }
    }

    pub fn set_local(&mut self, player_id: &str, class_id: &str) {
        self.local_player_id = player_id.to_owned();
        self.follow_id = player_id.to_owned();
        if let Some(class) = data::class(class_id) {
            self.world.class_id = class.id;
        }
    }

    /// Whom the camera follows (the local player, or a teammate when spectating).
    pub fn set_follow(&mut self, player_id: &str) {
        self.follow_id = player_id.to_owned();
    }

    pub fn followed_id(&self) -> &str {
        &self.follow_id
    }

    /// (x, y), None before the first snapshot.
    pub fn follow_target(&self) -> Option<(f64, f64)> {
        let of = |id: &str| self.markers.iter().find(|m| m.player_id == id);
        of(&self.follow_id).or_else(|| of(&self.local_player_id)).map(|m| (m.x, m.y))
    }

    /// Fill the world from `snap`. `dt` is the frame time in seconds (animation and corpse fade only). `roster` is
    /// (player id, entry).
    pub fn apply(&mut self, snap: &DecodedSnapshot, roster: &[(String, RosterEntry)], dt: f64) {
        self.world.time = snap.time;
        self.world.boss_active = snap.boss_active;
        self.world.boss_warning = snap
            .boss_warning
            .as_ref()
            .and_then(|w| Some(BossWarning { boss_id: data::boss(&w.boss_id)?.id, timer: w.timer }));
        self.shared_kills = snap.shared_kills;
        self.time = snap.time;
        self.players = snap.players.clone();

        self.apply_players(snap, roster, dt);
        self.apply_enemies(snap, dt);
        self.apply_projectiles(snap);
        self.apply_pickups(snap);
    }

    fn apply_players(&mut self, snap: &DecodedSnapshot, roster: &[(String, RosterEntry)], dt: f64) {
        let mut old = std::mem::take(&mut self.markers);
        for p in &snap.players {
            let class_id = data::class(&p.class_id).map_or(CLASSES.0[0].id, |c| c.id);
            let at = old.iter().position(|m| m.player_id == p.player_id);
            let anim = at.map(|i| old.swap_remove(i)).and_then(|m| m.anim_state);
            let entry = roster.iter().rev().find(|(id, _)| *id == p.player_id).map(|(_, e)| e);
            let is_local = p.player_id == self.local_player_id;

            // Walk or idle from how far the body moved since the last frame.
            let moving = self
                .prev_pos
                .get(&p.player_id)
                .is_some_and(|&(x, y)| dt > 0.0 && (p.x - x).hypot(p.y - y) / dt > 8.0);
            self.prev_pos.insert(p.player_id.clone(), (p.x, p.y));
            let anim_state = animate(anim, class_id, p.facing_x, p.facing_y, moving, dt);

            if is_local {
                let e = &mut self.world.player;
                e.x = p.x;
                e.y = p.y;
                e.facing_x = if p.facing_x == 0.0 { 1.0 } else { p.facing_x };
                e.facing_y = p.facing_y;
                e.hp = p.hp;
                e.max_hp = p.max_hp;
                e.i_frames = if p.invuln { 0.5 } else { 0.0 };
                e.anim_state = anim_state;
                self.world.class_id = class_id;
            }
            self.markers.push(PlayerMarker {
                player_id: p.player_id.clone(),
                name: entry.map_or_else(|| p.player_id.chars().take(6).collect(), |e| e.name.clone()),
                color: entry.map_or_else(|| "#ffffff".to_owned(), |e| e.color.clone()),
                class_id,
                x: p.x,
                y: p.y,
                radius: PLAYER_RADIUS,
                facing_x: p.facing_x,
                facing_y: p.facing_y,
                hp: p.hp,
                max_hp: p.max_hp,
                state: if p.state > 2 { PLAYER_ALIVE } else { p.state },
                down_timer: p.down_timer,
                revive: p.revive,
                is_local,
                anim_state,
            });
        }
        // Those who are gone.
        for m in old {
            self.prev_pos.remove(&m.player_id);
        }
    }

    fn apply_enemies(&mut self, snap: &DecodedSnapshot, dt: f64) {
        let mut old: HashMap<u32, EnemyEntity> =
            std::mem::take(&mut self.world.enemies).into_iter().map(|e| (e.id, e)).collect();
        for d in &snap.enemies {
            let mut e = old.remove(&d.id).unwrap_or_else(|| {
                let radius = if d.is_boss {
                    data::boss(&d.def_id).map(|b| 12.0 * b.size)
                } else {
                    data::enemy(&d.def_id).map(|def| def.radius)
                };
                EnemyEntity {
                    id: d.id,
                    x: d.x,
                    y: d.y,
                    radius: radius.unwrap_or(12.0),
                    def_id: d.def_id,
                    hp: d.hp_frac,
                    max_hp: 1.0,
                    ai_state: Text("chase"),
                    is_boss: d.is_boss,
                    boss_id: d.is_boss.then_some(d.def_id),
                    opacity: 1.0,
                    ..EnemyEntity::default()
                }
            });
            if dt > 0.0 {
                e.last_move_vx = (d.x - e.x) / dt;
                e.last_move_vy = (d.y - e.y) / dt;
            }
            if self.prev_enemy_hp.get(&d.id).is_some_and(|&before| d.hp_frac < before - 0.001) {
                e.flash_timer = 0.08;
            } else if e.flash_timer > 0.0 {
                e.flash_timer = (e.flash_timer - dt).max(0.0);
            }
            self.prev_enemy_hp.insert(d.id, d.hp_frac);
            e.x = d.x;
            e.y = d.y;
            e.hp = d.hp_frac;
            e.is_dead = d.is_dead;
            if d.is_dead {
                let since = *self.dead_since.entry(d.id).or_insert(snap.time);
                e.corpse_timer = (CORPSE_SECONDS - (snap.time - since)).max(0.0);
            }
            update_enemy_animation(&mut e, dt);
            self.world.enemies.push(e);
        }
        for id in old.keys() {
            self.prev_enemy_hp.remove(id);
            self.dead_since.remove(id);
        }

        self.boss = snap.enemies.iter().find(|d| d.is_boss && !d.is_dead).and_then(|d| {
            let def = BOSSES.0.iter().find(|b| b.id == d.def_id)?;
            Some(BossView { def_id: def.id, name: def.name, title: def.title, hp_frac: d.hp_frac, color: def.color })
        });
    }

    fn apply_projectiles(&mut self, snap: &DecodedSnapshot) {
        let mut old: HashMap<u32, ProjectileEntity> =
            std::mem::take(&mut self.world.projectiles).into_iter().map(|p| (p.id, p)).collect();
        for d in &snap.projectiles {
            let mut p = old.remove(&d.id).unwrap_or_else(|| ProjectileEntity {
                id: d.id,
                lifetime: 1.0,
                ..ProjectileEntity::default()
            });
            p.x = d.x;
            p.y = d.y;
            p.vx = d.vx;
            p.vy = d.vy;
            p.is_enemy = d.is_enemy;
            p.color = Cow::Owned(format!("#{:06x}", d.color));
            p.radius = d.radius;
            p.is_pool = d.vx == 0.0 && d.vy == 0.0 && d.radius >= POOL_MIN_RADIUS;
            if p.is_pool {
                p.pool_radius = Some(d.radius);
                p.pool_timer = Some(p.pool_timer.unwrap_or(0.0) + 0.05);
            }
            self.world.projectiles.push(p);
        }
    }

    fn apply_pickups(&mut self, snap: &DecodedSnapshot) {
        let old: HashMap<u32, PickupEntity> =
            std::mem::take(&mut self.world.pickups).into_iter().map(|p| (p.id, p)).collect();
        for d in &snap.pickups {
            let mut p = old.get(&d.id).cloned().unwrap_or(PickupEntity {
                id: d.id,
                x: d.x,
                y: d.y,
                radius: 8.0,
                kind: d.kind,
                value: d.value,
                magnetized: false,
            });
            p.x = d.x;
            p.y = d.y;
            p.value = d.value;
            self.world.pickups.push(p);
        }
    }
}

/// The local player's own row of a snapshot.
pub fn find_player<'a>(snap: Option<&'a DecodedSnapshot>, player_id: &str) -> Option<&'a DecodedPlayer> {
    snap?.players.iter().find(|p| p.player_id == player_id)
}
