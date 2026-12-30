//! How enemies come and what they do.

use super::boss;
use super::consts::*;
use super::data;
use super::game::{Game, claim};
use super::jsmath::{PI, TAU, angle_diff, atan2, clamp, cos, dist, norm, round, sin};
use super::map;
use super::state::*;
use super::tables::{EnemyKind, Special};

impl Game {
    pub(super) fn spawn_wave(&mut self) {
        let cap_wave = self.wave.min(MAX_WAVE);
        let budget = round(f64::from(3 + cap_wave * 2) * self.modifiers.spawn_budget_mult) as i32;
        let available: Vec<_> =
            data::ENEMIES.iter().filter(|e| e.min_wave <= cap_wave && e.wave_cost > 0).collect();
        if available.is_empty() {
            return;
        }
        let mut remaining = budget;
        let mut count = 0;
        let ambush = cap_wave >= 25 && cap_wave % 5 == 0;
        let spawn_cap = if ambush { 40 } else { 30 };
        while remaining > 0 && count < spawn_cap {
            let affordable: Vec<_> = available.iter().filter(|e| e.wave_cost <= remaining).collect();
            if affordable.is_empty() {
                break;
            }
            let chosen = affordable[(self.random() * affordable.len() as f64).floor() as usize];
            let elite_chance = if cap_wave >= 25 {
                0.25
            } else if cap_wave >= 8 {
                0.15
            } else {
                0.0
            };
            let elite = self.random() < elite_chance;
            self.spawn_enemy(chosen.kind, elite);
            remaining -= chosen.wave_cost;
            count += 1;
        }
        self.wave_enemies_alive = count;
        self.wave_start_count = count;
    }

    fn edge_position(&mut self, radius: f64) -> (f64, f64) {
        let inset = 55.0;
        let margin = radius + 15.0;
        let (inner_w, inner_h) = (ARENA_W - inset * 2.0, ARENA_H - inset * 2.0);
        for _ in 0..15 {
            let edge = (self.random() * 4.0).floor() as u32;
            let pos = match edge {
                0 => (inset + self.random() * inner_w, inset),
                1 => (ARENA_W - inset, inset + self.random() * inner_h),
                2 => (inset + self.random() * inner_w, ARENA_H - inset),
                _ => (inset, inset + self.random() * inner_h),
            };
            if !self.obstacles.iter().any(|o| o.active && o.overlaps(pos.0, pos.1, margin)) {
                return pos;
            }
        }
        match (self.random() * 4.0).floor() as u32 {
            0 => (ARENA_W / 2.0, inset),
            1 => (ARENA_W - inset, ARENA_H / 2.0),
            2 => (ARENA_W / 2.0, ARENA_H - inset),
            _ => (inset, ARENA_H / 2.0),
        }
    }

    fn free_enemy(&self) -> Option<usize> {
        self.enemies.iter().position(|e| !e.active)
    }

    fn take_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id - 1
    }

    pub(super) fn spawn_boss(&mut self) {
        let Some(at) = self.free_enemy() else { return };
        let tier = self.wave / BOSS_WAVE_INTERVAL;
        let pattern = boss::pattern(tier);
        let (x, y) = self.edge_position(BOSS_RADIUS);
        let id = self.take_id();
        let hp = (BOSS_BASE_HP + f64::from(tier) * BOSS_HP_PER_TIER + boss::boss_hp(0.0, tier)) * pattern.hp_mult;
        let angle = self.random() * PI * 2.0;
        let flash = self.enemies[at].hit_flash_until;
        self.enemies[at] = Enemy {
            active: true,
            kind: EnemyKind::Tank,
            is_boss: true,
            x,
            y,
            radius: BOSS_RADIUS,
            hp,
            max_hp: hp,
            speed: BOSS_SPEED,
            value: BOSS_VALUE,
            color: pattern.popup_color,
            shard_count: BOSS_SHARD_DROP,
            boss_attack_timer: boss::attack_interval(BOSS_ATTACK_INTERVAL, tier),
            boss_summon_timer: BOSS_SUMMON_INTERVAL,
            special_timer: if pattern.special == Special::VoidForm { 5.0 } else { 0.0 },
            special_angle: angle,
            anim: Anim::Spawning,
            anim_timer: SPAWN_ANIM_TIME * 2.0,
            hit_flash_until: flash,
            ..Enemy::empty(id)
        };
        self.boss_name = pattern.title;
        self.wave_enemies_alive = 1;
        self.wave_start_count = 1;
        self.wave_killed_count = 0;
        self.sound("bossSpawn");
        self.shake(10.0);
        self.popup(pattern.arrival_text.into(), self.player.x, self.player.y - 60.0, 2.5, pattern.popup_color);
    }

    pub(super) fn spawn_enemy(&mut self, kind: EnemyKind, elite: bool) {
        let Some(at) = self.free_enemy() else { return };
        let cfg = data::enemy(kind);
        let (x, y) = self.edge_position(cfg.radius);
        let speed_mult = 1.0 + f64::from(self.wave) * 0.02;
        let scaled = boss::enemy_hp(cfg.hp, self.wave);
        let id = self.take_id();
        let hp = scaled * if elite { 2.0 } else { 1.0 };
        let dash_timer = 1.0 + self.random() * 2.0;
        let orbit_angle = self.random() * PI * 2.0;
        let orbit_fire_timer = 2.0 + self.random();
        let flash = self.enemies[at].hit_flash_until;
        let mut e = Enemy {
            active: true,
            kind,
            x,
            y,
            radius: cfg.radius * if elite { 1.3 } else { 1.0 },
            hp,
            max_hp: hp,
            speed: cfg.speed * speed_mult * if elite { 1.25 } else { 1.0 } * self.modifiers.enemy_speed_mult,
            value: cfg.value * if elite { 3.0 } else { 1.0 },
            color: if elite { "#ff44aa" } else { cfg.color.0 },
            shard_count: cfg.shard_count * if elite { 2 } else { 1 },
            dash_timer,
            orbit_angle,
            orbit_fire_timer,
            is_elite: elite,
            hit_flash_until: flash,
            ..Enemy::empty(id)
        };
        if matches!(kind, EnemyKind::Sniper | EnemyKind::Healer) {
            e.special_timer = 1.0 + self.random() * 1.5;
        } else if kind == EnemyKind::Shielded {
            e.special_angle = atan2(self.player.y - e.y, self.player.x - e.x);
        }
        if elite {
            e.tentacle_timer = 2.0 + self.random() * 2.0;
        }
        if matches!(kind, EnemyKind::Hive | EnemyKind::Bomber) {
            e.special_timer = 1.5 + self.random();
        }
        e.anim = Anim::Spawning;
        e.anim_timer = SPAWN_ANIM_TIME;
        self.enemies[at] = e;
    }

    pub(super) fn spawn_mini(&mut self, x: f64, y: f64, jitter: f64) -> bool {
        let Some(at) = self.free_enemy() else { return false };
        let cfg = data::enemy(EnemyKind::MiniDrifter);
        let a = self.random() * PI * 2.0;
        let id = self.take_id();
        let flash = self.enemies[at].hit_flash_until;
        self.enemies[at] = Enemy {
            active: true,
            kind: EnemyKind::MiniDrifter,
            x: x + cos(a) * jitter,
            y: y + sin(a) * jitter,
            radius: cfg.radius,
            hp: cfg.hp,
            max_hp: cfg.hp,
            speed: cfg.speed * (1.0 + f64::from(self.wave) * 0.02),
            value: cfg.value,
            color: cfg.color.0,
            shard_count: cfg.shard_count,
            orbit_fire_timer: 99.0,
            anim: Anim::Spawning,
            anim_timer: SPAWN_ANIM_TIME,
            hit_flash_until: flash,
            ..Enemy::empty(id)
        };
        self.wave_enemies_alive += 1;
        true
    }

    pub(super) fn update_enemies(&mut self, dt: f64) {
        let (px, py) = (self.player.x, self.player.y);
        for i in 0..self.enemies.len() {
            let mut e = self.enemies[i];
            if !e.active {
                continue;
            }
            match e.anim {
                Anim::Spawning => {
                    e.anim_timer -= dt;
                    if e.anim_timer <= 0.0 {
                        e.anim = Anim::Alive;
                        e.anim_timer = 0.0;
                    }
                    self.enemies[i] = e;
                    continue;
                }
                Anim::Dying => {
                    e.anim_timer -= dt;
                    if e.anim_timer <= 0.0 {
                        e.active = false;
                    }
                    self.enemies[i] = e;
                    continue;
                }
                Anim::Alive => {}
            }
            if e.is_boss {
                self.ai_boss(&mut e, dt, px, py);
            } else {
                match e.kind {
                    EnemyKind::Drifter | EnemyKind::MiniDrifter | EnemyKind::Splitter | EnemyKind::Tank => {
                        self.ai_drifter(&mut e, dt, px, py);
                    }
                    EnemyKind::Dasher => self.ai_dasher(&mut e, dt, px, py),
                    EnemyKind::Orbiter => self.ai_orbiter(&mut e, dt, px, py),
                    EnemyKind::Sniper => self.ai_sniper(&mut e, dt, px, py),
                    EnemyKind::Healer => self.ai_healer(i, &mut e, dt, px, py),
                    EnemyKind::Shielded => self.ai_shielded(&mut e, dt, px, py),
                    EnemyKind::Hive => self.ai_hive(&mut e, dt, px, py),
                    EnemyKind::Bomber => self.ai_bomber(&mut e, dt, px, py),
                }
                if e.is_elite {
                    e.tentacle_timer -= dt;
                    if e.tentacle_timer <= 0.0 {
                        e.tentacle_timer = 3.5 + self.random() * 1.5;
                        self.elite_burst(&mut e);
                    }
                }
            }
            if !self.obstacles.is_empty() && !e.is_boss {
                (e.x, e.y) = map::resolve(e.x, e.y, e.radius, &self.obstacles);
            }
            e.x = clamp(e.x, e.radius, ARENA_W - e.radius);
            e.y = clamp(e.y, e.radius, ARENA_H - e.radius);
            self.enemies[i] = e;
        }
    }

    fn ai_drifter(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        let (nx, ny) = map::steer(e.x, e.y, e.radius, px, py, &self.obstacles);
        e.x += nx * e.speed * dt;
        e.y += ny * e.speed * dt;
    }

    fn ai_dasher(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        match e.dash_state {
            DashState::Idle => {
                let (nx, ny) = norm(px - e.x, py - e.y);
                e.x += nx * e.speed * 0.4 * dt;
                e.y += ny * e.speed * 0.4 * dt;
                e.dash_timer -= dt;
                if e.dash_timer <= 0.0 {
                    e.dash_state = DashState::Charging;
                    e.dash_timer = 0.5;
                    e.dash_target_x = px;
                    e.dash_target_y = py;
                }
            }
            DashState::Charging => {
                e.x += (self.random() - 0.5) * 3.0;
                e.y += (self.random() - 0.5) * 3.0;
                e.dash_timer -= dt;
                if e.dash_timer <= 0.0 {
                    e.dash_state = DashState::Dashing;
                    let (nx, ny) = norm(e.dash_target_x - e.x, e.dash_target_y - e.y);
                    e.vx = nx * 350.0;
                    e.vy = ny * 350.0;
                    e.dash_timer = 0.35;
                }
            }
            DashState::Dashing => {
                e.x += e.vx * dt;
                e.y += e.vy * dt;
                e.dash_timer -= dt;
                if e.dash_timer <= 0.0 {
                    e.dash_state = DashState::Cooldown;
                    e.dash_timer = 1.2 + self.random();
                    e.vx = 0.0;
                    e.vy = 0.0;
                }
            }
            DashState::Cooldown => {
                e.dash_timer -= dt;
                if e.dash_timer <= 0.0 {
                    e.dash_state = DashState::Idle;
                    e.dash_timer = 1.5 + self.random();
                }
            }
        }
    }

    fn ai_orbiter(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        e.orbit_angle += dt * 0.8;
        let r = 200.0;
        let tx = px + cos(e.orbit_angle) * r;
        let ty = py + sin(e.orbit_angle) * r;
        e.x += (tx - e.x) * 2.0 * dt;
        e.y += (ty - e.y) * 2.0 * dt;
        e.orbit_fire_timer -= dt;
        if e.orbit_fire_timer <= 0.0 {
            e.orbit_fire_timer = 2.5 + self.random();
            self.fire_enemy(e, 1);
        }
    }

    fn ai_sniper(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        let d = dist(e.x, e.y, px, py);
        let (tx, ty) = norm(px - e.x, py - e.y);
        let desired = 340.0;
        if d < desired - 50.0 {
            e.x -= tx * e.speed * dt;
            e.y -= ty * e.speed * dt;
        } else if d > desired + 70.0 {
            e.x += tx * e.speed * dt;
            e.y += ty * e.speed * dt;
        } else {
            e.x += -ty * e.speed * 0.6 * dt;
            e.y += tx * e.speed * 0.6 * dt;
        }
        if e.special_active {
            e.telegraph_timer -= dt;
            if e.telegraph_timer <= 0.0 {
                let speed = boss::proj_speed(420.0, self.wave);
                self.fire_boss_bullet(e.x, e.y, e.special_angle, speed);
                self.sound_at("enemyShoot", 1.4);
                e.special_active = false;
                e.special_timer = 2.2 + self.random();
            }
        } else {
            e.special_timer -= dt;
            if e.special_timer <= 0.0 && d < 620.0 {
                e.special_active = true;
                e.special_angle = atan2(py - e.y, px - e.x);
                e.telegraph_timer = 0.85;
            }
        }
    }

    fn ai_healer(&mut self, i: usize, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        let d = dist(e.x, e.y, px, py);
        let (tx, ty) = norm(px - e.x, py - e.y);
        if d < 300.0 {
            e.x -= tx * e.speed * dt;
            e.y -= ty * e.speed * dt;
        } else {
            e.x += -ty * e.speed * 0.5 * dt;
            e.y += tx * e.speed * 0.5 * dt;
        }
        e.special_timer -= dt;
        if e.special_timer <= 0.0 {
            e.special_timer = 2.5;
            let mut healed = false;
            for j in 0..self.enemies.len() {
                let o = self.enemies[j];
                if !o.active || !o.alive() || j == i || o.is_boss {
                    continue;
                }
                if o.hp < o.max_hp && dist(o.x, o.y, e.x, e.y) < 220.0 {
                    self.enemies[j].hp = o.max_hp.min(o.hp + 1.0);
                    self.spawn_particles(o.x, o.y, "#33ff99", 4, 60.0);
                    healed = true;
                }
            }
            if healed {
                self.spawn_particles(e.x, e.y, "#33ff99", 8, 90.0);
                self.sound_gain("heal", 0.6);
            }
        }
    }

    fn ai_shielded(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        self.ai_drifter(e, dt, px, py);
        let want = atan2(py - e.y, px - e.x);
        let diff = angle_diff(want, e.special_angle);
        let step = SHIELD_TURN_RATE * dt;
        e.special_angle += clamp(diff, -step, step);
    }

    fn ai_hive(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        let d = dist(e.x, e.y, px, py);
        let (tx, ty) = norm(px - e.x, py - e.y);
        if d < 320.0 {
            e.x -= tx * e.speed * dt;
            e.y -= ty * e.speed * dt;
        } else {
            e.x += -ty * e.speed * 0.4 * dt;
            e.y += tx * e.speed * 0.4 * dt;
        }
        e.special_timer -= dt;
        if e.special_timer <= 0.0 {
            e.special_timer = 3.6;
            let mut spawned = 0;
            for _ in 0..2 {
                if self.spawn_mini(e.x, e.y, 22.0) {
                    spawned += 1;
                }
            }
            if spawned > 0 {
                self.spawn_particles(e.x, e.y, "#66dd55", 7, 90.0);
                self.sound_at("enemyShoot", 0.7);
            }
        }
    }

    fn ai_bomber(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        let d = dist(e.x, e.y, px, py);
        let (tx, ty) = norm(px - e.x, py - e.y);
        if d < 220.0 {
            e.x -= tx * e.speed * dt;
            e.y -= ty * e.speed * dt;
        } else if d > 340.0 {
            e.x += tx * e.speed * dt;
            e.y += ty * e.speed * dt;
        } else {
            e.x += -ty * e.speed * 0.5 * dt;
            e.y += tx * e.speed * 0.5 * dt;
        }
        e.special_timer -= dt;
        if e.special_timer <= 0.0 {
            e.special_timer = 3.2 + self.random() * 0.9;
            self.fire_bomb(e.x, e.y);
        }
    }

    fn slot(&mut self) -> Option<&mut Projectile> {
        let at = claim(&self.projectiles, &mut self.cursors.projectiles, |p| !p.active)?;
        Some(&mut self.projectiles[at])
    }

    /// A bullet of the enemy's. What it does not set keeps what the slot last had, as there.
    fn enemy_bullet(&mut self, x: f64, y: f64, vx: f64, vy: f64, damage: f64, life: f64) -> bool {
        let Some(slot) = self.slot() else { return false };
        slot.active = true;
        slot.x = x;
        slot.y = y;
        slot.vx = vx;
        slot.vy = vy;
        slot.radius = 4.0;
        slot.damage = damage;
        slot.is_player = false;
        slot.life = life;
        slot.pierce = 0.0;
        slot.last_hit_id = -1;
        true
    }

    fn fire_bomb(&mut self, x: f64, y: f64) {
        let damage = boss::enemy_damage(1.0, self.wave);
        let a = atan2(self.player.y - y, self.player.x - x);
        let Some(slot) = self.slot() else { return };
        let speed = 210.0;
        slot.active = true;
        slot.x = x;
        slot.y = y;
        slot.vx = cos(a) * speed;
        slot.vy = sin(a) * speed;
        slot.radius = 6.0;
        slot.damage = damage;
        slot.is_player = false;
        slot.life = 5.0;
        slot.pierce = 0.0;
        slot.last_hit_id = -1;
        slot.fuse = 1.3;
        slot.blast_radius = 80.0;
        self.sound_at("enemyShoot", 0.55);
    }

    fn elite_burst(&mut self, e: &mut Enemy) {
        let speed = boss::proj_speed(190.0, self.wave);
        for i in 0..6 {
            self.fire_boss_bullet(e.x, e.y, e.angle + (TAU * f64::from(i)) / 6.0, speed);
        }
        e.angle += 0.3;
        self.spawn_particles(e.x, e.y, "#ff44aa", 8, 120.0);
        self.sound("enemyShoot");
    }

    fn ai_boss(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64) {
        let tier = self.wave / BOSS_WAVE_INTERVAL;
        let pattern = boss::pattern(tier);
        let hp_frac = e.hp / e.max_hp;

        // Phased out: no attack and no movement.
        if e.special_active {
            self.boss_special(e, pattern.special, dt, px, py, hp_frac);
            return;
        }

        if tier >= 2 {
            let next = if hp_frac <= 0.25 && e.boss_phase < 3 {
                Some((3, "PHASE III — TENTACLE RAGE", "#ff0066", 14.0))
            } else if hp_frac <= 0.5 && e.boss_phase < 2 {
                Some((2, "PHASE II — ARENA SHIFT", "#ff6622", 12.0))
            } else {
                None
            };
            if let Some((phase, text, color, shake)) = next {
                e.boss_phase = phase;
                self.popup(text.into(), self.player.x, self.player.y - 60.0, 2.0, color);
                self.sound("bossPhase");
                self.hit_stop(120.0);
                self.shake(shake);
            }
        }

        let (nx, ny) = norm(px - e.x, py - e.y);
        let speed = match e.boss_phase {
            3 => e.speed * 1.6,
            2 => e.speed * 1.25,
            _ => e.speed,
        };
        e.x += nx * speed * dt;
        e.y += ny * speed * dt;

        let by_phase = match e.boss_phase {
            3 => 0.55,
            2 => 0.75,
            _ => 1.0,
        };
        let interval =
            boss::attack_interval(BOSS_ATTACK_INTERVAL * by_phase, tier) * self.modifiers.boss_attack_mult;
        e.boss_attack_timer -= dt;
        if e.boss_attack_timer <= 0.0 {
            e.boss_attack_timer = interval;
            self.fire_enemy(e, 5);
            if e.boss_phase >= 2 {
                self.fire_ring(e.x, e.y, 8);
            }
            if e.boss_phase == 3 {
                self.fire_ring(e.x, e.y, 16);
            }
        }

        e.boss_summon_timer -= dt;
        if e.boss_summon_timer <= 0.0 {
            e.boss_summon_timer = BOSS_SUMMON_INTERVAL * if e.boss_phase == 3 { 0.5 } else { 0.75 };
            let count = if e.boss_phase >= 2 { 3 } else { 2 };
            for _ in 0..count {
                self.spawn_enemy(EnemyKind::Drifter, false);
                self.wave_enemies_alive += 1;
            }
        }

        if e.boss_phase == 3 && tier >= 2 {
            e.tentacle_timer -= dt;
            if e.tentacle_timer <= 0.0 {
                e.telegraph_timer = 0.8;
                e.tentacle_timer = 3.5 + self.random();
            }
            if e.telegraph_timer > 0.0 {
                e.telegraph_timer -= dt;
                if e.telegraph_timer <= 0.0 {
                    self.fire_ring(e.x, e.y, 24);
                    self.shake(14.0);
                    self.popup("GROUND SLAM".into(), e.x, e.y - 40.0, 0.8, "#ff0055");
                }
            }
            e.tentacle_angle += dt * 1.2;
            self.fire_sweep(e, dt);
        }

        self.boss_special(e, pattern.special, dt, px, py, hp_frac);
    }

    fn boss_special(&mut self, e: &mut Enemy, special: Special, dt: f64, px: f64, py: f64, hp_frac: f64) {
        match special {
            Special::LaserBeams => self.boss_spiral(e, dt, if e.boss_phase >= 2 { 4 } else { 3 }, 1.6),
            Special::Enhanced => self.boss_spiral(e, dt, 3, 1.15),
            Special::ArenaShrink => self.boss_converge(e, dt),
            Special::RealityWarp => self.boss_warp(),
            Special::VoidForm => self.boss_void(e, dt, px, py, hp_frac),
            Special::Standard | Special::MultiPhase => {}
        }
    }

    fn fire_boss_bullet(&mut self, x: f64, y: f64, angle: f64, speed: f64) {
        let damage = boss::enemy_damage(1.0, self.wave);
        self.enemy_bullet(x, y, cos(angle) * speed, sin(angle) * speed, damage, 4.0);
    }

    fn boss_spiral(&mut self, e: &mut Enemy, dt: f64, arms: u32, turn: f64) {
        e.special_angle += dt * turn;
        e.special_timer -= dt;
        if e.special_timer > 0.0 {
            return;
        }
        e.special_timer = 0.08;
        let speed = boss::proj_speed(BOSS_PROJ_SPEED, self.wave) * 0.95;
        for i in 0..arms {
            self.fire_boss_bullet(e.x, e.y, e.special_angle + (TAU * f64::from(i)) / f64::from(arms), speed);
        }
    }

    fn boss_converge(&mut self, e: &mut Enemy, dt: f64) {
        e.special_timer -= dt;
        if e.special_timer > 0.0 {
            return;
        }
        e.special_timer = 2.6;
        let speed = boss::proj_speed(BOSS_PROJ_SPEED, self.wave) * 0.7;
        let gap = 80.0;
        if self.random() < 0.5 {
            let safe = 80.0 + self.random() * (ARENA_H - 160.0);
            let mut y: f64 = 60.0;
            while y < ARENA_H - 60.0 {
                if (y - safe).abs() >= 90.0 {
                    self.wall_bullet(4.0, y, speed, 0.0);
                    self.wall_bullet(ARENA_W - 4.0, y, -speed, 0.0);
                }
                y += gap;
            }
        } else {
            let safe = 80.0 + self.random() * (ARENA_W - 160.0);
            let mut x: f64 = 60.0;
            while x < ARENA_W - 60.0 {
                if (x - safe).abs() >= 90.0 {
                    self.wall_bullet(x, 4.0, 0.0, speed);
                    self.wall_bullet(x, ARENA_H - 4.0, 0.0, -speed);
                }
                x += gap;
            }
        }
        self.popup("DOMAIN COLLAPSE".into(), e.x, e.y - 44.0, 0.9, "#cc00ff");
        self.sound("bossRing");
    }

    fn wall_bullet(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        let damage = boss::enemy_damage(1.0, self.wave);
        self.enemy_bullet(x, y, vx, vy, damage, 8.0);
    }

    fn boss_warp(&mut self) {
        if self.controls_inverted || self.invert_cooldown > 0.0 {
            return;
        }
        self.controls_inverted = true;
        self.invert_timer = 3.5;
        self.popup("⚠ REALITY FRACTURED ⚠".into(), self.player.x, self.player.y - 50.0, 1.5, "#0066ff");
        self.sound("voidPulse");
        self.shake(8.0);
    }

    fn boss_void(&mut self, e: &mut Enemy, dt: f64, px: f64, py: f64, hp_frac: f64) {
        e.special_timer -= dt;
        if e.special_active {
            if e.special_timer <= 0.0 {
                e.special_active = false;
                e.special_timer = 4.0 + self.random() * 2.0;
                let a = self.random() * PI * 2.0;
                e.x = clamp(px + cos(a) * 280.0, 60.0, ARENA_W - 60.0);
                e.y = clamp(py + sin(a) * 280.0, 60.0, ARENA_H - 60.0);
                self.fire_ring(e.x, e.y, if hp_frac < 0.5 { 24 } else { 16 });
                self.spawn_particles(e.x, e.y, "#ffffff", 24, 220.0);
                self.sound("bossPhase");
                self.shake(8.0);
            }
        } else if e.special_timer <= 0.0 {
            e.special_active = true;
            e.special_timer = 1.6;
            self.spawn_particles(e.x, e.y, "#88aaff", 16, 180.0);
            self.sound("phaseShift");
        }
    }

    fn fire_ring(&mut self, x: f64, y: f64, count: u32) {
        let speed = boss::proj_speed(BOSS_PROJ_SPEED, self.wave);
        let damage = boss::enemy_damage(1.0, self.wave);
        for i in 0..count {
            let a = (TAU * f64::from(i)) / f64::from(count);
            if !self.enemy_bullet(x, y, cos(a) * speed, sin(a) * speed, damage, 4.0) {
                break;
            }
        }
        self.sound("bossRing");
    }

    fn fire_sweep(&mut self, e: &mut Enemy, dt: f64) {
        e.orbit_fire_timer -= dt;
        if e.orbit_fire_timer > 0.0 {
            return;
        }
        e.orbit_fire_timer = 0.18;
        let speed = boss::proj_speed(BOSS_PROJ_SPEED, self.wave) * 0.8;
        for i in -1..=1 {
            self.fire_boss_bullet(e.x, e.y, e.tentacle_angle + f64::from(i) * 0.18, speed);
        }
    }

    fn fire_enemy(&mut self, e: &Enemy, count: u32) {
        let base = atan2(self.player.y - e.y, self.player.x - e.x);
        let spread = if count > 1 { PI * 0.4 } else { 0.0 };
        let speed = boss::proj_speed(if e.is_boss { BOSS_PROJ_SPEED } else { 200.0 }, self.wave);
        let damage = boss::enemy_damage(1.0, self.wave);
        for i in 0..count {
            let a = if count == 1 {
                base
            } else {
                base - spread / 2.0 + (spread * f64::from(i)) / f64::from(count - 1)
            };
            if !self.enemy_bullet(e.x, e.y, cos(a) * speed, sin(a) * speed, damage, 4.0) {
                break;
            }
        }
        self.sound(if e.is_boss { "bossRing" } else { "enemyShoot" });
    }
}
