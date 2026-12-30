//! What hits what: bullets, blasts, bodies, pickups and the abilities that strike.

use super::consts::*;
use super::game::{Game, claim};
use super::jsmath::{PI, angle_diff, atan2, clamp, cos, dist, fixed1, hypot, norm, round, sin};
use super::map::circle_overlaps;
use super::state::*;
use super::tables::{EnemyKind, ObstacleKind};

impl Game {
    fn explode_enemy_bomb(&mut self, p: Projectile) {
        let pl = self.player;
        self.shockwave(p.x, p.y, p.blast_radius, "#ff8844", 5.0);
        self.spawn_particles(p.x, p.y, "#ff8844", 14, 180.0);
        self.sound_gain("detonate", 0.55);
        self.shake(5.0);
        if self.elapsed_ms >= pl.invincible_until && dist(p.x, p.y, pl.x, pl.y) < p.blast_radius {
            self.damage_player(p.damage);
        }
    }

    fn explode_player_bomb(&mut self, p: Projectile) {
        self.shockwave(p.x, p.y, p.blast_radius, "#ffaa44", 5.0);
        self.spawn_particles(p.x, p.y, "#ffaa44", 14, 180.0);
        self.sound_gain("detonate", 0.5);
        self.add_trauma(0.35);
        self.aoe(p.x, p.y, p.blast_radius, p.damage, -1);
    }

    fn aoe(&mut self, x: f64, y: f64, radius: f64, damage: f64, except: i64) {
        for i in 0..self.enemies.len() {
            let e = self.enemies[i];
            if !e.hittable() || i64::from(e.id) == except {
                continue;
            }
            if dist(e.x, e.y, x, y) < radius + e.radius {
                self.enemies[i].hp -= damage;
                self.enemies[i].hit_flash_until = self.assist.flash_until(self.elapsed_ms);
                if self.enemies[i].hp <= 0.0 {
                    self.kill(i);
                }
            }
        }
    }

    /// The nearest enemy that can be hit, within `within`.
    fn nearest(&self, x: f64, y: f64, except: i64, within: f64) -> Option<usize> {
        let mut best = None;
        let mut best_d = within;
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.hittable() || i64::from(e.id) == except {
                continue;
            }
            let d = dist(e.x, e.y, x, y);
            if d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        best
    }

    fn chain(&mut self, x: f64, y: f64, hit: i64, damage: f64, hops: f64) {
        let Some(i) = self.nearest(x, y, hit, 260.0) else { return };
        self.enemies[i].hp -= damage;
        self.enemies[i].hit_flash_until = self.assist.flash_until(self.elapsed_ms);
        let e = self.enemies[i];
        self.spawn_particles(e.x, e.y, "#cc88ff", 4, 90.0);
        self.sound_at("hit", 1.3);
        if e.hp <= 0.0 {
            self.kill(i);
        } else if hops > 1.0 {
            self.chain(e.x, e.y, i64::from(e.id), damage, hops - 1.0);
        }
    }

    pub(super) fn update_orbitals(&mut self, dt: f64) {
        let count = self.stats.orbital_count.max(0.0) as usize;
        if count == 0 {
            self.orbitals.clear();
            return;
        }
        let (radius, reach, dps, spin) = (70.0, 22.0, 9.0, 2.4);
        self.orbital_phase += spin * dt;
        if self.orbitals.len() != count {
            self.orbitals = vec![(0.0, 0.0); count];
        }
        let p = self.player;
        for i in 0..count {
            let a = self.orbital_phase + (PI * 2.0 * i as f64) / count as f64;
            let bx = p.x + cos(a) * radius;
            let by = p.y + sin(a) * radius;
            self.orbitals[i] = (bx, by);
            for j in 0..self.enemies.len() {
                let e = self.enemies[j];
                if !e.hittable() {
                    continue;
                }
                if dist(e.x, e.y, bx, by) < reach + e.radius {
                    self.enemies[j].hp -= dps * dt;
                    if self.enemies[j].hp <= 0.0 {
                        self.kill(j);
                    }
                }
            }
        }
    }

    pub(super) fn update_projectiles(&mut self, dt: f64) {
        for i in 0..self.projectiles.len() {
            let mut p = self.projectiles[i];
            if !p.active {
                continue;
            }
            // A lobbed bomb slows, touches nothing and bursts when its fuse ends.
            if p.fuse > 0.0 {
                p.x += p.vx * dt;
                p.y += p.vy * dt;
                p.vx *= 0.95;
                p.vy *= 0.95;
                p.fuse -= dt;
                self.projectiles[i] = p;
                if p.fuse <= 0.0 {
                    if p.is_player {
                        self.explode_player_bomb(p);
                    } else {
                        self.explode_enemy_bomb(p);
                    }
                    self.projectiles[i].active = false;
                }
                continue;
            }
            if p.is_player
                && p.homing > 0.0
                && let Some(t) = self.nearest(p.x, p.y, -1, f64::INFINITY)
            {
                let t = self.enemies[t];
                let desired = atan2(t.y - p.y, t.x - p.x);
                let now = atan2(p.vy, p.vx);
                let speed = hypot(p.vx, p.vy);
                let next = now + (-p.homing * dt).max((p.homing * dt).min(angle_diff(desired, now)));
                p.vx = cos(next) * speed;
                p.vy = sin(next) * speed;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
            if p.x < -20.0 || p.x > ARENA_W + 20.0 || p.y < -20.0 || p.y > ARENA_H + 20.0 || p.life <= 0.0 {
                p.active = false;
                self.projectiles[i] = p;
                continue;
            }
            for k in 0..self.obstacles.len() {
                let o = self.obstacles[k];
                if !o.active
                    || matches!(o.def.kind, ObstacleKind::Hazard | ObstacleKind::Terminal | ObstacleKind::Billboard)
                {
                    continue;
                }
                if o.overlaps(p.x, p.y, p.radius) {
                    p.active = false;
                    self.spawn_particles(p.x, p.y, if p.is_player { "#44ddff" } else { "#ff00cc" }, 3, 60.0);
                    if o.def.destructible {
                        self.obstacles[k].hp -= p.damage;
                        if self.obstacles[k].hp <= 0.0 {
                            self.obstacles[k].active = false;
                            let (x, y) = (o.def.x + o.def.w / 2.0, o.def.y + o.def.h / 2.0);
                            self.spawn_particles(x, y, "#888888", 10, 100.0);
                        }
                    }
                    break;
                }
            }
            self.projectiles[i] = p;
        }
    }

    pub(super) fn check_player_hits(&mut self) {
        let s = self.stats;
        for i in 0..self.projectiles.len() {
            let p = self.projectiles[i];
            if !p.active || !p.is_player {
                continue;
            }
            for j in 0..self.enemies.len() {
                let e = self.enemies[j];
                if !e.hittable() || p.last_hit_id == i64::from(e.id) {
                    continue;
                }
                if dist(p.x, p.y, e.x, e.y) >= p.radius + e.radius {
                    continue;
                }
                // Its front turns shots away: go around.
                if e.kind == EnemyKind::Shielded {
                    let at = atan2(p.y - e.y, p.x - e.x);
                    if angle_diff(at, e.special_angle).abs() < SHIELD_HALF_ARC {
                        self.projectiles[i].active = false;
                        self.spawn_particles(p.x, p.y, "#88aaff", 4, 90.0);
                        self.sound("shardBlock");
                        break;
                    }
                }
                let crit = s.crit_chance > 0.0 && self.random() < s.crit_chance;
                let damage = if crit { round(p.damage * s.crit_mult).max(1.0) } else { p.damage };
                self.enemies[j].hp -= damage;
                self.enemies[j].hit_flash_until = self.assist.flash_until(self.elapsed_ms);
                self.projectiles[i].last_hit_id = i64::from(e.id);
                self.spawn_particles(
                    p.x,
                    p.y,
                    if crit { "#ffe066" } else { e.color },
                    if crit { 8 } else { 4 },
                    if crit { 150.0 } else { 100.0 },
                );
                if crit {
                    self.popup("CRIT".into(), e.x, e.y - 18.0, 0.5, "#ffe066");
                    self.add_trauma(0.12);
                    self.hit_stop(45.0);
                }
                if self.enemies[j].hp <= 0.0 {
                    self.kill(j);
                } else {
                    let pitch = 0.9 + self.random() * 0.2;
                    self.sound_at(if e.is_boss { "bossHit" } else { "hit" }, pitch);
                }
                if p.chains > 0.0 {
                    self.chain(e.x, e.y, i64::from(e.id), p.damage, p.chains);
                    self.projectiles[i].chains = 0.0;
                }
                if p.explode_on_hit {
                    self.shockwave(p.x, p.y, p.explode_radius, "#ffaa44", 4.0);
                    self.aoe(p.x, p.y, p.explode_radius, p.damage, i64::from(e.id));
                    self.add_trauma(0.15);
                }
                if p.bounces > 0.0
                    && let Some(next) = self.nearest(p.x, p.y, i64::from(e.id), f64::INFINITY)
                {
                    let next = self.enemies[next];
                    let angle = atan2(next.y - p.y, next.x - p.x);
                    let mut speed = hypot(p.vx, p.vy);
                    if speed == 0.0 {
                        speed = 400.0;
                    }
                    let slot = &mut self.projectiles[i];
                    slot.vx = cos(angle) * speed;
                    slot.vy = sin(angle) * speed;
                    slot.last_hit_id = -1;
                    slot.bounces -= 1.0;
                    break;
                }
                let slot = &mut self.projectiles[i];
                if slot.pierce > 0.0 {
                    slot.pierce -= 1.0;
                } else {
                    slot.active = false;
                }
                break;
            }
        }
    }

    pub(super) fn check_enemy_proj_hits(&mut self) {
        if self.elapsed_ms < self.player.invincible_until {
            return;
        }
        for i in 0..self.projectiles.len() {
            let proj = self.projectiles[i];
            if !proj.active || proj.is_player {
                continue;
            }
            let shard = self
                .shards
                .iter()
                .position(|s| s.active && s.collected && dist(proj.x, proj.y, s.x, s.y) < proj.radius + 5.0);
            if let Some(k) = shard {
                self.projectiles[i].active = false;
                self.shards[k].active = false;
                self.shards[k].collected = false;
                self.player.shards -= 1;
                let s = self.shards[k];
                self.spawn_particles(s.x, s.y, "#ffd700", 5, 80.0);
                self.sound("shardBlock");
                continue;
            }
            if dist(proj.x, proj.y, self.player.x, self.player.y) < proj.radius + self.player.radius {
                self.projectiles[i].active = false;
                self.damage_player(proj.damage);
            }
        }
    }

    pub(super) fn check_contact(&mut self) {
        if self.elapsed_ms < self.player.invincible_until {
            return;
        }
        for i in 0..self.enemies.len() {
            let e = self.enemies[i];
            if !e.hittable() {
                continue;
            }
            let pl = self.player;
            if dist(e.x, e.y, pl.x, pl.y) < e.radius + pl.radius {
                self.damage_player(1.0);
                let (nx, ny) = norm(e.x - pl.x, e.y - pl.y);
                self.enemies[i].x += nx * 30.0;
                self.enemies[i].y += ny * 30.0;
                if self.stats.thorns_damage > 0.0 && !e.is_boss {
                    self.enemies[i].hp -= self.stats.thorns_damage;
                    self.enemies[i].hit_flash_until = self.assist.flash_until(self.elapsed_ms);
                    if self.enemies[i].hp <= 0.0 {
                        self.kill(i);
                    }
                }
                break;
            }
        }
    }

    fn damage_player(&mut self, damage: f64) {
        self.player.hp -= damage;
        self.player.hit_flash_until = self.assist.flash_until(self.elapsed_ms);
        self.player.invincible_until = self.elapsed_ms + INVINCIBILITY_MS;
        self.shake(8.0);
        self.hit_stop(70.0);
        self.sound("playerHurt");
        self.spawn_particles(self.player.x, self.player.y, "#ff4444", 10, 120.0);
        let text = ["-", &(damage as i64).to_string(), " HP"].concat();
        self.popup(text, self.player.x, self.player.y - 30.0, 1.0, "#ff2244");
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.sound("gameOver");
            self.state = Phase::GameOver;
        }
    }

    pub(super) fn kill(&mut self, i: usize) {
        let e = self.enemies[i];
        self.spawn_particles(e.x, e.y, e.color, 15, 150.0);
        self.register_kill();

        if e.is_boss {
            self.sound("bossKill");
            self.sound("slowmo");
            self.hit_stop(220.0);
            self.shake(16.0);
            if !self.assist.calm {
                self.slow_mo_timer = 0.6;
            }
            self.shockwave(e.x, e.y, 240.0, "#ffffff", 7.0);
            self.shockwave(e.x, e.y, 160.0, if e.color.is_empty() { "#ff3355" } else { e.color }, 5.0);
            self.controls_inverted = false;
            self.invert_timer = 0.0;
            self.invert_cooldown = 0.0;
            self.arena_shrink = 0.0;
            self.boss_name = "";
        } else if e.is_elite {
            self.sound("eliteKill");
            self.hit_stop(50.0);
            self.shake(7.0);
        } else {
            let pitch = 0.85 + self.random() * 0.3;
            self.sound_at("kill", pitch);
            self.add_trauma(0.04);
        }
        let points = round(e.value * self.total_multiplier());
        self.score += points;
        self.enemies_killed += 1.0;
        if e.is_boss {
            self.bosses_killed += 1.0;
        }
        let text = ["+", &(points as i64).to_string()].concat();
        self.popup(text, e.x, e.y - 15.0, 0.8, if e.is_boss { "#ffd700" } else { e.color });

        let by_focus = if self.player.focus_active { 2 } else { 1 };
        for _ in 0..e.shard_count * by_focus {
            self.spawn_shard(e.x, e.y);
        }
        if self.stats.lifesteal_chance > 0.0
            && self.player.hp < self.player.max_hp
            && self.random() < self.stats.lifesteal_chance
        {
            self.player.hp += 1.0;
            self.sound("heal");
            self.popup("+1 HP".into(), self.player.x, self.player.y - 25.0, 0.7, "#cc66ff");
        }
        if self.random() < DROP_HEART_CHANCE {
            self.spawn_heart(e.x, e.y);
        }
        if e.kind == EnemyKind::Splitter && !e.is_boss {
            for _ in 0..2 {
                self.spawn_mini(e.x, e.y, 15.0);
            }
        }
        // The slot is freed when the death has been shown.
        let e = &mut self.enemies[i];
        e.anim = Anim::Dying;
        e.anim_timer = DEATH_ANIM_TIME;
        e.hp = 0.0;
        self.wave_enemies_alive -= 1;
        self.wave_killed_count += 1;
    }

    fn spawn_shard(&mut self, x: f64, y: f64) {
        let Some(at) = claim(&self.shards, &mut self.cursors.shards, |s| !s.active) else { return };
        let a = self.random() * PI * 2.0;
        let speed = 80.0 + self.random() * 60.0;
        let orbit_angle = self.random() * PI * 2.0;
        let orbit_speed = 2.0 + self.random() * 2.0;
        self.shards[at] = Shard {
            active: true,
            collected: false,
            x,
            y,
            vx: cos(a) * speed,
            vy: sin(a) * speed,
            orbit_angle,
            orbit_speed,
        };
    }

    pub(super) fn update_shards(&mut self, dt: f64) {
        let (px, py) = (self.player.x, self.player.y);
        for i in 0..self.shards.len() {
            let mut s = self.shards[i];
            if !s.active {
                continue;
            }
            if s.collected {
                let orbit = SHARD_ORBIT_BASE + f64::from(self.player.shards) * SHARD_ORBIT_PER;
                s.orbit_angle += s.orbit_speed * dt;
                s.x = px + cos(s.orbit_angle) * orbit;
                s.y = py + sin(s.orbit_angle) * orbit;
                self.shards[i] = s;
                continue;
            }
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.vx *= 0.95;
            s.vy *= 0.95;
            s.x = clamp(s.x, 5.0, ARENA_W - 5.0);
            s.y = clamp(s.y, 5.0, ARENA_H - 5.0);
            let pd = dist(s.x, s.y, px, py);
            if pd < SHARD_MAGNET_RANGE * self.stats.magnet_mult && self.player.shards < MAX_SHARDS {
                let (nx, ny) = norm(px - s.x, py - s.y);
                s.x += nx * SHARD_PULL_SPEED * dt;
                s.y += ny * SHARD_PULL_SPEED * dt;
            }
            if pd < self.player.radius + 8.0 && self.player.shards < MAX_SHARDS {
                s.collected = true;
                self.player.shards += 1;
                self.shards_collected += 1.0;
                self.score += round(SHARD_POINTS * self.total_multiplier());
                let pitch = 1.0 + (f64::from(self.player.shards) / f64::from(MAX_SHARDS)) * 0.9;
                self.sound_at("shardPickup", pitch);
            }
            self.shards[i] = s;
        }
    }

    pub(super) fn detonate(&mut self) {
        let p = self.player;
        let before = f64::from(p.shards);
        let blast = (DET_BASE_RADIUS + before * DET_RADIUS_PER_SHARD) * self.stats.detonate_radius_mult;
        let damage = DET_DAMAGE + self.stats.detonate_damage_bonus + (before * DET_DMG_PER_SHARD).floor();
        for i in 0..self.enemies.len() {
            let e = self.enemies[i];
            if !e.hittable() {
                continue;
            }
            if dist(e.x, e.y, p.x, p.y) < blast {
                self.enemies[i].hp -= damage;
                self.spawn_particles(e.x, e.y, "#ff6644", 6, 100.0);
                if self.enemies[i].hp <= 0.0 {
                    self.kill(i);
                }
            }
        }
        for i in 0..self.projectiles.len() {
            let proj = self.projectiles[i];
            if !proj.active || proj.is_player {
                continue;
            }
            if dist(proj.x, proj.y, p.x, p.y) < blast {
                self.projectiles[i].active = false;
                self.spawn_particles(proj.x, proj.y, "#ff6644", 3, 60.0);
            }
        }
        for _ in 0..30 {
            let Some(at) = claim(&self.particles, &mut self.cursors.particles, |p| !p.active) else { break };
            let a = self.random() * PI * 2.0;
            let speed = blast * 1.5 + self.random() * 200.0;
            let life = 0.5 + self.random() * 0.5;
            let size = 3.0 + self.random() * 5.0;
            self.particles[at] = Particle {
                active: true,
                x: p.x,
                y: p.y,
                vx: cos(a) * speed,
                vy: sin(a) * speed,
                life,
                max_life: life,
                color: "#ff6644",
                size,
            };
        }
        for s in &mut self.shards {
            if s.active && s.collected {
                s.active = false;
                s.collected = false;
            }
        }
        self.player.shards = 0;
        self.player.detonate_cooldown = DET_COOLDOWN;
        self.detonations += 1.0;
        // The multiplier that was spent lives on for a while.
        let peak = self.surge_multiplier.max(self.shard_multiplier);
        self.surge_peak = peak;
        self.surge_multiplier = peak;
        self.surge_timer = SURGE_DURATION;
        self.shockwave(p.x, p.y, blast, "#ff8855", 6.0);
        self.sound_gain("detonate", 1.3_f64.min(0.7 + blast / 300.0));
        if peak > 1.5 {
            self.sound("surge");
        }
        self.hit_stop(90.0);
        self.shake(12.0);
        let text = if peak > 1.5 {
            ["VOID BURST! ", &fixed1(peak), "× SURGE"].concat()
        } else {
            "VOID BURST!".into()
        };
        self.popup(text, p.x, p.y - 30.0, 1.2, "#ff6644");
    }

    pub(super) fn try_void_pulse(&mut self) {
        if !self.abilities.try_void_pulse() {
            return;
        }
        let p = self.player;
        for i in 0..self.enemies.len() {
            let e = self.enemies[i];
            if !e.hittable() {
                continue;
            }
            if hypot(e.x - p.x, e.y - p.y) < VOID_PULSE_RADIUS {
                self.enemies[i].hp -= VOID_PULSE_DAMAGE;
                if self.enemies[i].hp <= 0.0 {
                    self.kill(i);
                }
            }
        }
        for pr in self.projectiles.iter_mut().filter(|pr| pr.active && !pr.is_player) {
            if hypot(pr.x - p.x, pr.y - p.y) < VOID_PULSE_RADIUS {
                pr.active = false;
            }
        }
        self.spawn_particles(p.x, p.y, "#00f5ff", 16, 200.0);
        self.shockwave(p.x, p.y, VOID_PULSE_RADIUS, "#00f5ff", 4.0);
        self.popup("VOID PULSE".into(), p.x, p.y - 40.0, 1.0, "#00f5ff");
        self.sound("voidPulse");
        self.shake(6.0);
    }

    pub(super) fn try_phase_shift(&mut self) {
        if !self.abilities.try_phase_shift() {
            return;
        }
        self.player.invincible_until = self.elapsed_ms + 1800.0;
        self.spawn_particles(self.player.x, self.player.y, "#ffffff", 12, 180.0);
        self.popup("PHASE SHIFT".into(), self.player.x, self.player.y - 40.0, 1.5, "#ffffff");
        self.sound("phaseShift");
    }

    pub(super) fn try_reflect_shield(&mut self) {
        if !self.abilities.try_reflect_shield() {
            return;
        }
        let p = self.player;
        for pr in self.projectiles.iter_mut().filter(|pr| pr.active && !pr.is_player) {
            if hypot(pr.x - p.x, pr.y - p.y) < 200.0 {
                pr.is_player = true;
                pr.vx = -pr.vx;
                pr.vy = -pr.vy;
                pr.damage = 2.0;
            }
        }
        self.spawn_particles(p.x, p.y, "#00ffcc", 10, 160.0);
        self.popup("REFLECT!".into(), p.x, p.y - 40.0, 1.0, "#00ffcc");
        self.sound("reflect");
    }

    pub(super) fn check_hazard_contact(&mut self) {
        let p = self.player;
        if self.elapsed_ms < p.invincible_until {
            return;
        }
        let on = self.obstacles.iter().any(|o| {
            o.active
                && o.def.kind == ObstacleKind::Hazard
                && circle_overlaps(p.x, p.y, p.radius, o.def.x, o.def.y, o.def.w, o.def.h)
        });
        if !on {
            return;
        }
        self.player.hp -= 1.0;
        self.player.invincible_until = self.elapsed_ms + 2000.0;
        self.shake(8.0);
        self.sound("playerHurt");
        self.spawn_particles(p.x, p.y, "#ff00cc", 8, 120.0);
        if self.player.hp <= 0.0 {
            self.sound("gameOver");
            self.state = Phase::GameOver;
        }
    }

    fn spawn_heart(&mut self, x: f64, y: f64) {
        let Some(at) = claim(&self.hearts, &mut self.cursors.hearts, |h| !h.active) else { return };
        let dx = (self.random() - 0.5) * 20.0;
        let dy = (self.random() - 0.5) * 20.0;
        self.hearts[at] = Heart {
            active: true,
            x: x + dx,
            y: y + dy,
            lifetime: HEART_PICKUP_LIFETIME,
            max_lifetime: HEART_PICKUP_LIFETIME,
        };
    }

    pub(super) fn update_hearts(&mut self, dt: f64) {
        for i in 0..self.hearts.len() {
            let mut h = self.hearts[i];
            if !h.active {
                continue;
            }
            let p = self.player;
            h.lifetime -= dt;
            if h.lifetime <= 0.0 {
                h.active = false;
                self.hearts[i] = h;
                continue;
            }
            let mut d = dist(h.x, h.y, p.x, p.y);
            if d < HEART_MAGNET_RANGE && d > 1.0 {
                let (nx, ny) = norm(p.x - h.x, p.y - h.y);
                h.x += nx * HEART_PULL_SPEED * dt;
                h.y += ny * HEART_PULL_SPEED * dt;
                d = dist(h.x, h.y, p.x, p.y);
            }
            if d < p.radius + 18.0 {
                h.active = false;
                self.spawn_particles(h.x, h.y, "#ff00cc", 8, 100.0);
                if p.hp < p.max_hp {
                    self.player.hp = (p.hp + HEART_HEAL_AMOUNT).min(p.max_hp);
                    self.sound("heal");
                    self.popup("+1 HP".into(), p.x, p.y - 25.0, 0.8, "#ff00cc");
                } else {
                    self.popup("FULL HP".into(), p.x, p.y - 25.0, 0.6, "#888888");
                }
            }
            self.hearts[i] = h;
        }
    }
}
