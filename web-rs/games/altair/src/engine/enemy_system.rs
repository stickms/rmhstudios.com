//! `engine/enemy-system.ts`. `_propHash` is an argument. The functions on one dead or hurt enemy are lent a copy of it
//! when they also take the world.

use std::borrow::Cow;
use std::f64::consts::PI;

use kit::data::Text;

use super::data;
use super::dmath::{datan2, dcos, dsin};
use super::enemy_navigation::{NavState, begin_enemy_navigation_frame, compute_path_velocity};
use super::spatial_hash::SpatialHash;
use super::status_effects::{
    apply_empower, get_empower_bonuses, get_slow_factor, is_immobilized, process_enemy_status_damage,
    tick_status_effects,
};
use super::tile_generator::DestructibleProp;
use super::types::{EnemyEntity, GameWorld, IdSet, ProjectileEntity, Rec};

#[derive(Clone, Debug, Default)]
pub struct EnemySystemEvents {
    pub enemy_projectiles: Vec<ProjectileEntity>,
    /// The duration.
    pub weapons_disabled: Option<f64>,
    pub split_spawns: Vec<EnemyEntity>,
}

/// What a behaviour is lent beside its enemy, which is taken out of `world.enemies` for its turn.
struct Ctx<'a> {
    world: &'a mut GameWorld,
    prop_hash: &'a SpatialHash<DestructibleProp>,
    nav: &'a mut NavState,
    events: EnemySystemEvents,
    delta: f64,
}

pub fn update_enemy_ai(
    world: &mut GameWorld,
    prop_hash: &SpatialHash<DestructibleProp>,
    nav: &mut NavState,
    delta: f64,
) -> EnemySystemEvents {
    begin_enemy_navigation_frame(nav, &world.enemies);
    let mut cx = Ctx { world, prop_hash, nav, events: EnemySystemEvents::default(), delta };

    for i in (0..cx.world.enemies.len()).rev() {
        // The placeholder left behind has no hp, so the witch's pass over her allies skips it, as it skips herself.
        let mut enemy = std::mem::take(&mut cx.world.enemies[i]);
        update_one(&mut enemy, &mut cx);
        cx.world.enemies[i] = enemy;
    }

    cx.events
}

fn update_one(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;

    if enemy.flash_timer > 0.0 {
        enemy.flash_timer -= delta;
        if enemy.flash_timer < 0.0 {
            enemy.flash_timer = 0.0;
        }
    }

    tick_status_effects(&mut enemy.status_effects, delta);
    process_enemy_status_damage(enemy, delta);

    if enemy.hp <= 0.0 {
        return;
    }
    if is_immobilized(&enemy.status_effects) {
        return;
    }

    let def_id = enemy.def_id;
    let proj_count_before = cx.events.enemy_projectiles.len();
    match def_id.0 {
        "shambler" => update_shambler(enemy, cx),
        "bat" => update_bat(enemy, cx),
        "skeleton_warrior" => update_skeleton_warrior(enemy, cx),
        "ghost" => update_ghost(enemy, cx),
        "werewolf" => update_werewolf(enemy, cx),
        "cultist" => update_cultist(enemy, cx),
        "swarm_rat" => update_swarm_rat(enemy, cx),
        "witch" => update_witch(enemy, cx),
        "bone_golem" => update_bone_golem(enemy, cx),
        "shadow" => update_shadow(enemy, cx),
        "vampire_noble" => update_vampire_noble(enemy, cx),
        "arcane_construct" => update_arcane_construct(enemy, cx),
        "plague_bearer" => update_plague_bearer(enemy, cx),
        "death_knight" => update_death_knight(enemy, cx),
        "banshee" => update_banshee(enemy, cx),
        "lich" => update_lich(enemy, cx),
        // Simple chase (a boss comes here too).
        _ => update_shambler(enemy, cx),
    }

    // Tag the projectiles this enemy spawned with its defId (bestiary).
    for projectile in &mut cx.events.enemy_projectiles[proj_count_before..] {
        projectile.source_def_id = Some(def_id);
    }
}

// ---- Shared helpers ---------------------------------------------------------

fn get_effective_speed(enemy: &EnemyEntity) -> f64 {
    let slow_factor = get_slow_factor(&enemy.status_effects);
    let (speed_mul, _) = get_empower_bonuses(&enemy.status_effects);
    let speed_mod = enemy.ai_params.get("speedMod").unwrap_or(1.0);
    enemy.speed * (1.0 - slow_factor) * speed_mul * speed_mod
}

/// (dx, dy, dist) to the player, or in multiplayer to the nearest living one (`distToNearestPlayer`).
fn dist_to_player(enemy: &EnemyEntity, world: &GameWorld) -> (f64, f64, f64) {
    let mut target = (world.player.x, world.player.y);
    let mut nearest_dist = f64::INFINITY;
    for &(px, py) in &world.target_positions {
        let dx = px - enemy.x;
        let dy = py - enemy.y;
        let dist = dx * dx + dy * dy;
        if dist < nearest_dist {
            nearest_dist = dist;
            target = (px, py);
        }
    }
    let dx = target.0 - enemy.x;
    let dy = target.1 - enemy.y;
    let dist = (dx * dx + dy * dy).sqrt();
    // `|| 1`
    (dx, dy, if dist == 0.0 || dist.is_nan() { 1.0 } else { dist })
}

fn move_toward_player(enemy: &mut EnemyEntity, cx: &mut Ctx, speed: f64) {
    let delta = cx.delta;
    let (dx, dy, dist) = dist_to_player(enemy, cx.world);
    let target_x = enemy.x + dx;
    let target_y = enemy.y + dy;
    let mut vx = (dx / dist) * speed;
    let mut vy = (dy / dist) * speed;

    // Local pathfinding around props (not for the intangible or flying).
    if !enemy.intangible && !enemy.can_fly {
        (vx, vy) = compute_path_velocity(cx.nav, enemy, target_x, target_y, speed, delta, cx.prop_hash);
    }

    enemy.x += vx * delta;
    enemy.y += vy * delta;
    enemy.last_move_vx = vx;
    enemy.last_move_vy = vy;
}

fn maintain_range(enemy: &mut EnemyEntity, cx: &mut Ctx, preferred_range: f64, speed: f64) {
    let delta = cx.delta;
    let (dx, dy, dist) = dist_to_player(enemy, cx.world);
    let margin = 20.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    let mut target_x = enemy.x;
    let mut target_y = enemy.y;
    let mut should_move = false;

    if dist < preferred_range - margin {
        // Too close, move away
        target_x = enemy.x - (dx / dist) * preferred_range;
        target_y = enemy.y - (dy / dist) * preferred_range;
        vx = (target_x - enemy.x) / preferred_range * speed;
        vy = (target_y - enemy.y) / preferred_range * speed;
        should_move = true;
    } else if dist > preferred_range + margin {
        // Too far, move closer
        target_x = enemy.x + dx;
        target_y = enemy.y + dy;
        vx = (dx / dist) * speed;
        vy = (dy / dist) * speed;
        should_move = true;
    }

    if should_move && !enemy.intangible && !enemy.can_fly {
        (vx, vy) = compute_path_velocity(cx.nav, enemy, target_x, target_y, speed, delta, cx.prop_hash);
    }

    enemy.x += vx * delta;
    enemy.y += vy * delta;
    if vx != 0.0 || vy != 0.0 {
        enemy.last_move_vx = vx;
        enemy.last_move_vy = vy;
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_enemy_projectile(
    world: &mut GameWorld,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    damage: f64,
    radius: f64,
    lifetime: f64,
    pierce: f64,
    color: &'static str,
) -> ProjectileEntity {
    ProjectileEntity {
        id: world.create_id(),
        x,
        y,
        vx,
        vy,
        damage,
        radius,
        lifetime,
        pierce_left: pierce,
        hit_enemy_ids: IdSet::default(),
        is_enemy: true,
        color: Cow::Borrowed(color),
        ..Default::default()
    }
}

/// A new enemy for summons, splits and resurrections.
fn spawn_enemy_entity(world: &mut GameWorld, def_id: &str, x: f64, y: f64, hp_override: Option<f64>) -> EnemyEntity {
    // The fallback is the shambler, which the table always has.
    let def = data::enemy(def_id).or_else(|| data::enemy("shambler")).expect("the shambler");
    let hp = hp_override.unwrap_or(def.base_hp);
    EnemyEntity {
        id: world.create_id(),
        x,
        y,
        radius: def.radius,
        def_id: def.id,
        hp,
        max_hp: hp,
        damage: def.base_damage,
        speed: def.base_speed,
        xp_drop: def.xp_drop,
        flash_timer: 0.0,
        ai_state: Text("chase"),
        ai_timer: 0.0,
        ai_timer2: 0.0,
        ai_params: Rec::default(),
        status_effects: Vec::new(),
        is_boss: false,
        armor: def.special_params.get("armor").copied().unwrap_or(0.0),
        intangible: false,
        can_fly: def.can_fly,
        opacity: 1.0,
        dash_vx: 0.0,
        dash_vy: 0.0,
        last_move_vx: 0.0,
        last_move_vy: 0.0,
        is_dead: false,
        corpse_timer: 0.0,
        ..Default::default()
    }
}

/// `if (!enemy.aiState) enemy.aiState = state`.
fn default_state(enemy: &mut EnemyEntity, state: &'static str) {
    if enemy.ai_state.0.is_empty() {
        enemy.ai_state = Text(state);
    }
}

/// True once, the first time (`aiParams.initialized`).
fn initialize(enemy: &mut EnemyEntity) -> bool {
    if enemy.ai_params.get("initialized").is_some() {
        return false;
    }
    enemy.ai_params.set("initialized", 1.0);
    true
}

// ---- Tier 1 -----------------------------------------------------------------

fn update_shambler(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let speed = get_effective_speed(enemy);
    move_toward_player(enemy, cx, speed);
}

fn update_bat(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    let speed = get_effective_speed(enemy);
    let wave_amplitude = 30.0;
    let wave_period = 2.2;

    enemy.ai_timer += delta;

    let (dx, dy, dist) = dist_to_player(enemy, cx.world);
    let ndx = dx / dist;
    let ndy = dy / dist;

    let perp_x = -ndy;
    let perp_y = ndx;

    let wave_offset = dsin((enemy.ai_timer / wave_period) * PI * 2.0) * wave_amplitude;
    let prev_wave_offset = dsin(((enemy.ai_timer - delta) / wave_period) * PI * 2.0) * wave_amplitude;
    let wave_delta = wave_offset - prev_wave_offset;

    let mvx = ndx * speed + perp_x * (wave_delta / delta);
    let mvy = ndy * speed + perp_y * (wave_delta / delta);
    enemy.x += mvx * delta;
    enemy.y += mvy * delta;
    enemy.last_move_vx = mvx;
    enemy.last_move_vy = mvy;
}

// ---- Tier 2 -----------------------------------------------------------------

fn update_skeleton_warrior(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "chase");

    let speed = get_effective_speed(enemy);
    let lunge_range = 50.0;
    let lunge_windup = 0.5;
    let lunge_duration = 0.3;
    let recover_duration = 0.3;

    match enemy.ai_state.0 {
        "chase" => {
            move_toward_player(enemy, cx, speed);
            let (_, _, dist) = dist_to_player(enemy, cx.world);
            if dist <= lunge_range {
                enemy.ai_state = Text("windup");
                enemy.ai_timer = lunge_windup;
            }
        }
        "windup" => {
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                let (dx, dy, dist) = dist_to_player(enemy, cx.world);
                let lunge_speed = 300.0;
                enemy.dash_vx = (dx / dist) * lunge_speed;
                enemy.dash_vy = (dy / dist) * lunge_speed;
                enemy.ai_state = Text("lunge");
                enemy.ai_timer = lunge_duration;
            }
        }
        "lunge" => {
            enemy.ai_timer -= delta;
            enemy.x += enemy.dash_vx * delta;
            enemy.y += enemy.dash_vy * delta;
            enemy.last_move_vx = enemy.dash_vx;
            enemy.last_move_vy = enemy.dash_vy;
            if enemy.ai_timer <= 0.0 {
                enemy.dash_vx = 0.0;
                enemy.dash_vy = 0.0;
                enemy.ai_state = Text("recover");
                enemy.ai_timer = recover_duration;
            }
        }
        "recover" => {
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("chase");
            }
        }
        _ => {}
    }
}

fn update_ghost(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    let speed = get_effective_speed(enemy);
    let phase_cooldown = 4.0;
    let phase_duration = 1.5;

    if initialize(enemy) {
        enemy.ai_timer = phase_cooldown;
        enemy.ai_state = Text("tangible");
    }

    move_toward_player(enemy, cx, speed);

    enemy.ai_timer -= delta;

    match enemy.ai_state.0 {
        "tangible" => {
            enemy.intangible = false;
            enemy.opacity = 1.0;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("intangible");
                enemy.ai_timer = phase_duration;
            }
        }
        "intangible" => {
            enemy.intangible = true;
            enemy.opacity = 0.4;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("tangible");
                enemy.ai_timer = phase_cooldown;
            }
        }
        _ => {}
    }
}

// ---- Tier 3 -----------------------------------------------------------------

fn update_werewolf(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "chase");

    let speed = get_effective_speed(enemy);
    let pounce_range = 200.0;
    let crouch_duration = 1.0;
    let pounce_speed = 350.0;
    let pounce_max_dist = 250.0;
    let pounce_duration_limit = 0.8;
    let landing_pause = 0.8;
    let pounce_cooldown = 6.0;

    match enemy.ai_state.0 {
        "chase" => {
            move_toward_player(enemy, cx, speed);
            if enemy.ai_timer > 0.0 {
                enemy.ai_timer -= delta;
            }
            let (_, _, dist) = dist_to_player(enemy, cx.world);
            if dist <= pounce_range && enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("crouch");
                enemy.ai_timer = crouch_duration;
            }
        }
        "crouch" => {
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                let (dx, dy, dist) = dist_to_player(enemy, cx.world);
                enemy.dash_vx = (dx / dist) * pounce_speed;
                enemy.dash_vy = (dy / dist) * pounce_speed;
                enemy.ai_state = Text("pounce");
                enemy.ai_timer = pounce_duration_limit;
                enemy.ai_params.set("pounceTraveled", 0.0);
            }
        }
        "pounce" => {
            enemy.ai_timer -= delta;
            let move_x = enemy.dash_vx * delta;
            let move_y = enemy.dash_vy * delta;
            enemy.x += move_x;
            enemy.y += move_y;
            enemy.last_move_vx = enemy.dash_vx;
            enemy.last_move_vy = enemy.dash_vy;
            let traveled = enemy.ai_params.num("pounceTraveled") + (move_x * move_x + move_y * move_y).sqrt();
            enemy.ai_params.set("pounceTraveled", traveled);

            if traveled >= pounce_max_dist || enemy.ai_timer <= 0.0 {
                enemy.dash_vx = 0.0;
                enemy.dash_vy = 0.0;
                enemy.ai_state = Text("landing");
                enemy.ai_timer = landing_pause;
            }
        }
        "landing" => {
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("chase");
                enemy.ai_timer = pounce_cooldown;
            }
        }
        _ => {}
    }
}

fn update_cultist(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    let speed = get_effective_speed(enemy);
    let preferred_range = 200.0;
    let fire_cooldown = 3.0;
    let proj_speed = 200.0;
    let proj_radius = 12.0;
    let proj_lifetime = 3.0;

    maintain_range(enemy, cx, preferred_range, speed);

    enemy.ai_timer -= delta;
    if enemy.ai_timer <= 0.0 {
        enemy.ai_timer = fire_cooldown;

        let (dx, dy, dist) = dist_to_player(enemy, cx.world);
        let vx = (dx / dist) * proj_speed;
        let vy = (dy / dist) * proj_speed;

        let orb = spawn_enemy_projectile(
            cx.world,
            enemy.x,
            enemy.y,
            vx,
            vy,
            enemy.damage,
            proj_radius,
            proj_lifetime,
            999.0,
            "#800080",
        );
        cx.events.enemy_projectiles.push(orb);
    }
}

fn update_swarm_rat(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    if enemy.ai_params.get("speedMod").is_none() {
        let speed_mod = 0.8 + cx.world.rng.rand() * 0.4;
        enemy.ai_params.set("speedMod", speed_mod);
    }
    let speed = get_effective_speed(enemy);
    move_toward_player(enemy, cx, speed);
}

// ---- Tier 4 -----------------------------------------------------------------

fn update_witch(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    let speed = get_effective_speed(enemy);
    let preferred_range = 250.0;
    let curse_cooldown = 8.0;
    let empower_cooldown = 12.0;
    let empower_range = 200.0;
    let empower_speed_bonus = 0.25;
    let empower_duration = 5.0;

    if initialize(enemy) {
        enemy.ai_timer = curse_cooldown;
        enemy.ai_timer2 = empower_cooldown;
    }

    maintain_range(enemy, cx, preferred_range, speed);

    enemy.ai_timer -= delta;
    if enemy.ai_timer <= 0.0 {
        enemy.ai_timer = curse_cooldown;
        // A projectile with no damage whose weaponId carries the curse; the collision system applies it.
        let (dx, dy, dist) = dist_to_player(enemy, cx.world);
        let mut curse = spawn_enemy_projectile(
            cx.world,
            enemy.x,
            enemy.y,
            (dx / dist) * 400.0,
            (dy / dist) * 400.0,
            0.0,
            8.0,
            1.5,
            1.0,
            "#9400D3",
        );
        // `curse_${curseSlow}_${curseDuration}`
        curse.weapon_id = Some(Text("curse_0.15_4"));
        cx.events.enemy_projectiles.push(curse);
    }

    enemy.ai_timer2 -= delta;
    if enemy.ai_timer2 <= 0.0 {
        enemy.ai_timer2 = empower_cooldown;
        for ally in &mut cx.world.enemies {
            if ally.id == enemy.id {
                continue;
            }
            if ally.hp <= 0.0 {
                continue;
            }
            let adx = ally.x - enemy.x;
            let ady = ally.y - enemy.y;
            let adist = (adx * adx + ady * ady).sqrt();
            if adist <= empower_range {
                apply_empower(&mut ally.status_effects, empower_speed_bonus, empower_duration, Some(enemy.id));
            }
        }
    }
}

fn update_bone_golem(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "chase");

    let speed = get_effective_speed(enemy);
    let slam_cooldown = 5.0;
    let slam_windup = 1.0;
    let slam_radius = 150.0;
    let slam_damage = 30.0;

    if initialize(enemy) {
        enemy.ai_timer = slam_cooldown;
    }

    match enemy.ai_state.0 {
        "chase" => {
            move_toward_player(enemy, cx, speed);
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("slam_windup");
                enemy.ai_timer = slam_windup;
                enemy.ai_params.set("damageReduction", 0.5);
            }
        }
        "slam_windup" => {
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("slam");
                enemy.ai_params.set("damageReduction", 0.0);
            }
        }
        "slam" => {
            // The shockwave, with a smaller collision radius than what is seen.
            let mut wave = spawn_enemy_projectile(
                cx.world,
                enemy.x,
                enemy.y,
                0.0,
                0.0,
                slam_damage,
                40.0,
                0.3,
                999.0,
                "#F5F5DC",
            );
            wave.aoe_radius = Some(slam_radius);
            cx.events.enemy_projectiles.push(wave);

            enemy.ai_state = Text("chase");
            enemy.ai_timer = slam_cooldown;
        }
        _ => {}
    }
}

/// Queues 3 skeleton warriors as split spawns.
pub fn on_bone_golem_death(enemy: &EnemyEntity, world: &mut GameWorld, events: &mut EnemySystemEvents) {
    let split_count = 3.0;
    for i in 0..3 {
        let angle = (PI * 2.0 * f64::from(i)) / split_count;
        let offset_x = dcos(angle) * 30.0;
        let offset_y = dsin(angle) * 30.0;
        let split = spawn_enemy_entity(world, "skeleton_warrior", enemy.x + offset_x, enemy.y + offset_y, None);
        events.split_spawns.push(split);
    }
}

fn update_shadow(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    if enemy.ai_state.0.is_empty() {
        enemy.ai_state = Text("invisible");
        enemy.opacity = 0.1;
        enemy.intangible = true;
    }

    let speed = get_effective_speed(enemy);
    let reveal_range = 150.0;
    let fade_in_duration = 0.3;
    let recloak_cooldown = 10.0;
    let recloak_min_range = 200.0;

    let (_, _, dist) = dist_to_player(enemy, cx.world);

    match enemy.ai_state.0 {
        "invisible" => {
            move_toward_player(enemy, cx, speed);
            enemy.intangible = true;
            enemy.opacity = 0.1;

            if dist <= reveal_range {
                enemy.ai_state = Text("fading_in");
                enemy.ai_timer = fade_in_duration;
                enemy.ai_params.set("fadeProgress", 0.0);
            }
        }
        "fading_in" => {
            move_toward_player(enemy, cx, speed);
            enemy.ai_timer -= delta;
            let progress = 1.0 - enemy.ai_timer.max(0.0) / fade_in_duration;
            enemy.ai_params.set("fadeProgress", progress);
            enemy.opacity = 0.1 + 0.9 * progress;

            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("revealed");
                enemy.opacity = 1.0;
                enemy.intangible = false;
                enemy.ai_timer = 0.0;
            }
        }
        "revealed" => {
            enemy.opacity = 1.0;
            enemy.intangible = false;
            move_toward_player(enemy, cx, speed);

            // Time spent far from the player, for re-cloaking.
            if dist > recloak_min_range {
                enemy.ai_timer += delta;
                if enemy.ai_timer >= recloak_cooldown {
                    enemy.ai_state = Text("invisible");
                    enemy.opacity = 0.1;
                    enemy.intangible = true;
                    enemy.ai_timer = 0.0;
                }
            } else {
                enemy.ai_timer = 0.0;
            }
        }
        _ => {}
    }
}

/// A shadow hurt while unseen shows itself.
pub fn on_shadow_damaged(enemy: &mut EnemyEntity) {
    if enemy.def_id.0 == "shadow" && (enemy.ai_state.0 == "invisible" || enemy.ai_state.0 == "fading_in") {
        enemy.ai_state = Text("revealed");
        enemy.opacity = 1.0;
        enemy.intangible = false;
        enemy.ai_timer = 0.0;
    }
}

// ---- Tier 5 -----------------------------------------------------------------

fn update_vampire_noble(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "chase");

    let speed = get_effective_speed(enemy);
    let melee_range = 100.0;
    let combo_damage = 22.0;
    let combo_hits = 3.0;
    let combo_interval = 0.2;
    let bat_summon_cooldown = 8.0;
    let bat_summon_count = 4;
    let passive_heal_per_second = 5.0;

    if initialize(enemy) {
        enemy.ai_timer2 = bat_summon_cooldown;
        enemy.ai_params.set("comboHit", 0.0);
    }

    enemy.hp = enemy.max_hp.min(enemy.hp + passive_heal_per_second * delta);

    enemy.ai_timer2 -= delta;
    if enemy.ai_timer2 <= 0.0 {
        enemy.ai_timer2 = bat_summon_cooldown;
        for i in 0..bat_summon_count {
            let angle = (PI * 2.0 * f64::from(i)) / f64::from(bat_summon_count);
            let offset_x = dcos(angle) * 25.0;
            let offset_y = dsin(angle) * 25.0;
            let bat = spawn_enemy_entity(cx.world, "bat", enemy.x + offset_x, enemy.y + offset_y, None);
            cx.events.split_spawns.push(bat);
        }
    }

    match enemy.ai_state.0 {
        "chase" => {
            move_toward_player(enemy, cx, speed);
            let (_, _, dist) = dist_to_player(enemy, cx.world);
            if dist <= melee_range {
                enemy.ai_state = Text("combo");
                enemy.ai_params.set("comboHit", 0.0);
                enemy.ai_timer = 0.0; // first hit immediately
            }
        }
        "combo" => {
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                let (dx, dy, dist) = dist_to_player(enemy, cx.world);
                if dist <= melee_range * 1.5 {
                    let hit = spawn_enemy_projectile(
                        cx.world,
                        enemy.x + (dx / dist) * 20.0,
                        enemy.y + (dy / dist) * 20.0,
                        0.0,
                        0.0,
                        combo_damage,
                        15.0,
                        0.1,
                        1.0,
                        "#8B0000",
                    );
                    cx.events.enemy_projectiles.push(hit);
                }
                let combo_hit = enemy.ai_params.num("comboHit") + 1.0;
                enemy.ai_params.set("comboHit", combo_hit);
                if combo_hit >= combo_hits {
                    enemy.ai_state = Text("chase");
                    enemy.ai_params.set("comboHit", 0.0);
                } else {
                    enemy.ai_timer = combo_interval;
                }
            }
        }
        _ => {}
    }
}

fn update_arcane_construct(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "hover");

    let speed = get_effective_speed(enemy);
    let preferred_range = 300.0;
    let laser_cooldown = 4.0;
    let laser_telegraph = 1.0;
    let laser_width = 12.0;
    let laser_duration = 0.5;
    let laser_damage = 25.0;

    if initialize(enemy) {
        enemy.ai_timer = laser_cooldown;
    }

    match enemy.ai_state.0 {
        "hover" => {
            maintain_range(enemy, cx, preferred_range, speed * 0.6);
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("telegraph");
                enemy.ai_timer = laser_telegraph;
            }
        }
        "telegraph" => {
            enemy.ai_timer -= delta;

            // A leading shot: where the player is going.
            let (_, _, dist) = dist_to_player(enemy, cx.world);
            let player_vx = cx.world.input_state.dx * 200.0;
            let player_vy = cx.world.input_state.dy * 200.0;
            let time_to_hit = dist / 500.0;
            let predicted_x = cx.world.player.x + player_vx * time_to_hit;
            let predicted_y = cx.world.player.y + player_vy * time_to_hit;
            let pdx = predicted_x - enemy.x;
            let pdy = predicted_y - enemy.y;
            enemy.ai_params.set("beamAngle", datan2(pdy, pdx));

            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("fire_beam");
            }
        }
        "fire_beam" => {
            let angle = enemy.ai_params.num("beamAngle");
            let beam_speed = 800.0;
            let vx = dcos(angle) * beam_speed;
            let vy = dsin(angle) * beam_speed;

            let beam = spawn_enemy_projectile(
                cx.world,
                enemy.x,
                enemy.y,
                vx,
                vy,
                laser_damage,
                laser_width,
                laser_duration,
                999.0,
                "#00CED1",
            );
            cx.events.enemy_projectiles.push(beam);

            enemy.ai_state = Text("hover");
            enemy.ai_timer = laser_cooldown;
        }
        _ => {}
    }
}

/// A poison pool that stands still.
fn spawn_pool(world: &mut GameWorld, x: f64, y: f64, radius: f64, duration: f64, color: &'static str) -> ProjectileEntity {
    let trail_damage_per_tick = 4.0;
    let trail_ticks_per_second = 2.0;
    let mut pool = spawn_enemy_projectile(world, x, y, 0.0, 0.0, 0.0, radius, duration, 999.0, color);
    pool.is_pool = true;
    pool.pool_damage_per_tick = Some(trail_damage_per_tick);
    pool.pool_tick_interval = Some(1.0 / trail_ticks_per_second);
    pool.pool_timer = Some(0.0);
    pool.pool_radius = Some(radius);
    pool
}

fn update_plague_bearer(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    let speed = get_effective_speed(enemy);
    let trail_interval = 0.5;
    let trail_radius = 40.0;
    let trail_duration = 3.0;

    if initialize(enemy) {
        enemy.ai_timer = trail_interval;
    }

    move_toward_player(enemy, cx, speed);

    enemy.ai_timer -= delta;
    if enemy.ai_timer <= 0.0 {
        enemy.ai_timer = trail_interval;
        let pool = spawn_pool(cx.world, enemy.x, enemy.y, trail_radius, trail_duration, "rgba(46, 139, 87, 0.4)");
        cx.events.enemy_projectiles.push(pool);
    }
}

/// A large poison cloud where it died.
pub fn on_plague_bearer_death(enemy: &EnemyEntity, world: &mut GameWorld, events: &mut EnemySystemEvents) {
    let death_radius = 120.0;
    let death_duration = 4.0;
    let cloud = spawn_pool(world, enemy.x, enemy.y, death_radius, death_duration, "rgba(46, 139, 87, 0.6)");
    events.enemy_projectiles.push(cloud);
}

// ---- Tier 6 -----------------------------------------------------------------

fn update_death_knight(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "chase");

    let speed = get_effective_speed(enemy);
    let melee_range = 100.0;
    let melee_cooldown = 2.0;
    let melee_damage = 35.0;
    let shockwave_cooldown = 6.0;
    let shockwave_width = 14.0;
    let shockwave_range: f64 = 300.0;
    let shockwave_damage = 20.0;

    if initialize(enemy) {
        enemy.ai_timer = melee_cooldown;
        enemy.ai_timer2 = shockwave_cooldown;
        enemy.armor = 3.0;
    }

    enemy.ai_timer2 -= delta;
    if enemy.ai_timer2 <= 0.0 {
        enemy.ai_timer2 = shockwave_cooldown;

        // N, S, E, W
        let directions: [(f64, f64); 4] = [(0.0, -1.0), (0.0, 1.0), (1.0, 0.0), (-1.0, 0.0)];
        let shock_speed = shockwave_range / 1.0;

        for (dir_vx, dir_vy) in directions {
            let wave = spawn_enemy_projectile(
                cx.world,
                enemy.x,
                enemy.y,
                dir_vx * shock_speed,
                dir_vy * shock_speed,
                shockwave_damage,
                shockwave_width,
                1.0,
                999.0,
                "#4B0082",
            );
            cx.events.enemy_projectiles.push(wave);
        }
    }

    match enemy.ai_state.0 {
        "chase" => {
            move_toward_player(enemy, cx, speed);
            enemy.ai_timer -= delta;
            let (_, _, dist) = dist_to_player(enemy, cx.world);
            if dist <= melee_range && enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("swing");
            }
        }
        "swing" => {
            let (dx, dy, _) = dist_to_player(enemy, cx.world);
            let angle = datan2(dy, dx);
            let mut swing = spawn_enemy_projectile(
                cx.world,
                enemy.x + dcos(angle) * 40.0,
                enemy.y + dsin(angle) * 40.0,
                0.0,
                0.0,
                melee_damage,
                20.0,
                0.15,
                1.0,
                "#4B0082",
            );
            swing.aoe_radius = Some(50.0);
            cx.events.enemy_projectiles.push(swing);

            enemy.ai_timer = melee_cooldown;
            enemy.ai_state = Text("chase");
        }
        _ => {}
    }
}

fn update_banshee(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "chase");

    let speed = get_effective_speed(enemy);
    let scream_cooldown = 7.0;
    let scream_windup = 1.5;
    let scream_range = 400.0;
    let scream_disable_duration = 2.0;

    enemy.intangible = false;

    if initialize(enemy) {
        enemy.ai_timer = scream_cooldown;
    }

    match enemy.ai_state.0 {
        "chase" => {
            move_toward_player(enemy, cx, speed);
            enemy.ai_timer -= delta;
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("scream_windup");
                enemy.ai_timer = scream_windup;
                enemy.ai_params.set("windupTimer", scream_windup);
            }
        }
        "scream_windup" => {
            enemy.ai_timer -= delta;
            enemy.ai_params.set("windupTimer", enemy.ai_timer);
            if enemy.ai_timer <= 0.0 {
                enemy.ai_state = Text("scream");
            }
        }
        "scream" => {
            let (_, _, dist) = dist_to_player(enemy, cx.world);
            if dist <= scream_range {
                cx.events.weapons_disabled = Some(scream_disable_duration);
            }
            enemy.ai_state = Text("chase");
            enemy.ai_timer = scream_cooldown;
        }
        _ => {}
    }
}

fn update_lich(enemy: &mut EnemyEntity, cx: &mut Ctx) {
    let delta = cx.delta;
    default_state(enemy, "hover");

    let speed = get_effective_speed(enemy);
    let preferred_range = 350.0;
    let volley_cooldown = 5.0;
    let volley_projectiles = 5;
    let volley_arc_deg = 60.0;
    let volley_projectile_speed = 180.0;
    let volley_damage = 20.0;
    let resurrect_cooldown = 15.0;
    let resurrect_count = 3;
    let phylactery_hp_init = 30.0;
    let regen_rate = 0.005;

    if initialize(enemy) {
        enemy.ai_timer = volley_cooldown;
        enemy.ai_timer2 = resurrect_cooldown;
        enemy.ai_params.set("phylacteryHp", phylactery_hp_init);
    }

    // While the phylactery holds, the lich heals.
    if enemy.ai_params.num("phylacteryHp") > 0.0 {
        enemy.hp = enemy.max_hp.min(enemy.hp + enemy.max_hp * regen_rate * delta);
    }

    maintain_range(enemy, cx, preferred_range, speed * 0.6);

    enemy.ai_timer -= delta;
    if enemy.ai_timer <= 0.0 {
        enemy.ai_timer = volley_cooldown;

        let (dx, dy, _) = dist_to_player(enemy, cx.world);
        let base_angle = datan2(dy, dx);
        let arc_rad = (volley_arc_deg * PI) / 180.0;
        let start_angle = base_angle - arc_rad / 2.0;

        for i in 0..volley_projectiles {
            let angle = start_angle + (arc_rad * f64::from(i)) / f64::from(volley_projectiles - 1);
            let vx = dcos(angle) * volley_projectile_speed;
            let vy = dsin(angle) * volley_projectile_speed;

            let bolt = spawn_enemy_projectile(
                cx.world,
                enemy.x,
                enemy.y,
                vx,
                vy,
                volley_damage,
                10.0,
                3.0,
                1.0,
                "#483D8B",
            );
            cx.events.enemy_projectiles.push(bolt);
        }
    }

    enemy.ai_timer2 -= delta;
    if enemy.ai_timer2 <= 0.0 {
        enemy.ai_timer2 = resurrect_cooldown;

        // Shamblers at half hp beside the lich.
        for i in 0..resurrect_count {
            let angle = (PI * 2.0 * f64::from(i)) / f64::from(resurrect_count);
            let offset_x = dcos(angle) * 40.0;
            let offset_y = dsin(angle) * 40.0;
            let half_hp = data::enemy("shambler").map_or(4.0, |def| (def.base_hp * 0.5).floor());
            let raised =
                spawn_enemy_entity(cx.world, "shambler", enemy.x + offset_x, enemy.y + offset_y, Some(half_hp));
            cx.events.split_spawns.push(raised);
        }
    }
}

/// The phylactery takes damage first; the rest is for the lich.
pub fn process_lich_damage(enemy: &mut EnemyEntity, damage: f64) -> f64 {
    if enemy.def_id.0 != "lich" {
        return damage;
    }
    let phyl_hp = enemy.ai_params.num("phylacteryHp");
    if phyl_hp > 0.0 {
        let absorbed = phyl_hp.min(damage);
        enemy.ai_params.set("phylacteryHp", phyl_hp - absorbed);
        return damage - absorbed;
    }
    damage
}

/// Less damage during the slam's windup.
pub fn process_bone_golem_damage(enemy: &mut EnemyEntity, damage: f64) -> f64 {
    if enemy.def_id.0 != "bone_golem" {
        return damage;
    }
    let reduction = enemy.ai_params.num("damageReduction");
    damage * (1.0 - reduction)
}
