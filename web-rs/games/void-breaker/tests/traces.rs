//! The engine is the TypeScript one: `pnpm games:traces void-breaker 400` plays that many runs in both. A state is
//! compared with its numbers in millionths: the two are held within that distance.

use std::io::{BufRead, BufReader};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};
use void_breaker::engine::assist::{Flags, Profile};
use void_breaker::engine::data;
use void_breaker::engine::game::Game;
use void_breaker::engine::meta::{Meta, combine};
use void_breaker::engine::save;
use void_breaker::engine::state::{Anim, DashState, Input, Phase};
use void_breaker::engine::tables::{CharacterId, ModifierId, UpgradeId, WeaponId};
use void_breaker::engine::upgrades::Choice;

#[derive(Deserialize, Debug)]
struct Start {
    seed: u32,
    character: CharacterId,
    weapon: WeaponId,
    levels: Option<serde_json::Map<String, Value>>,
    mods: Vec<ModifierId>,
    hp: f64,
    damage: f64,
    rush: bool,
    profile: Option<Profile>,
    upgrades: Vec<UpgradeId>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
enum Act {
    Step { frames: u32, rate: f64, keys: u32, x: f64, y: f64 },
    Pick(UpgradeId),
    Resume,
    Continue,
    Reload,
}

#[derive(Deserialize)]
struct Played {
    seed: i64,
    start: Start,
    acts: Vec<(Act, u32)>,
    end: Value,
}

fn begin(start: &Start) -> Game {
    let mut game = Game::new(start.seed as i32);
    game.character = Some(data::character(start.character));
    game.weapon = data::weapon(start.weapon);
    if let Some(levels) = &start.levels {
        let levels = levels.iter().map(|(name, n)| (name.clone(), n.as_f64().unwrap_or(0.0))).collect();
        game.meta_bonuses = Some(Meta { levels, ..Meta::default() }.bonuses());
    }
    let (mut modifiers, _) = combine(&start.mods);
    modifiers.max_hp_delta += start.hp;
    modifiers.damage_bonus += start.damage;
    game.modifiers = modifiers;
    game.boss_rush = start.rush;
    game.assist = start.profile.as_ref().map_or_else(Flags::default, Flags::of);
    game.start();
    for &id in &start.upgrades {
        game.state = Phase::Upgrade;
        game.pending_upgrades = vec![Choice { id, owned: 0 }];
        game.apply_upgrade(id);
    }
    if !start.upgrades.is_empty() {
        game.state = Phase::Countdown;
        game.wave_break_timer = 0.0;
    }
    game.sfx.clear();
    game
}

fn act(game: &mut Game, act: &Act) {
    match *act {
        Act::Step { frames, rate, keys, x, y } => {
            let on = |bit: u32| keys & (1 << bit) != 0;
            let input = Input {
                up: on(0),
                down: on(1),
                left: on(2),
                right: on(3),
                mouse_x: x,
                mouse_y: y,
                detonate: on(4),
                dash: on(5),
                focus: on(6),
                pause: on(7),
                void_pulse: on(8),
                phase_shift: on(9),
                reflect_shield: on(10),
                ally_synergy: on(11),
            };
            for _ in 0..frames {
                game.update(1.0 / rate, &input);
            }
        }
        Act::Pick(id) => game.apply_upgrade(id),
        Act::Resume => game.resume(),
        Act::Continue => game.assist_continue(),
        Act::Reload => {
            let text = save::write_stored(game, 0.0).expect("a save");
            let state = save::read_stored(&text).and_then(|stored| stored.state_json).expect("read back");
            assert!(game.hydrate(&state));
        }
    }
}

/// A number in millionths.
fn q(x: f64) -> Value {
    if x.is_finite() { json!((x * 1e6 + 0.5).floor() as i64) } else { Value::Null }
}

fn n(x: u32) -> Value {
    q(f64::from(x))
}

fn i(x: i32) -> Value {
    q(f64::from(x))
}

fn list<const N: usize>(items: [Value; N]) -> Value {
    Value::Array(items.into())
}

fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

/// The slots of a pool that are in use.
fn pool<T>(items: &[T], active: impl Fn(&T) -> bool, show: impl Fn(&T) -> Value) -> Value {
    let shown = items.iter().enumerate().filter(|(_, item)| active(item)).map(|(slot, item)| {
        let mut value = show(item);
        value["slot"] = q(slot as f64);
        value["active"] = json!(true);
        value
    });
    Value::Array(shown.collect())
}

fn snapshot(g: &Game) -> Value {
    let p = g.player;
    let dash = |s: DashState| match s {
        DashState::Idle => "idle",
        DashState::Charging => "charging",
        DashState::Dashing => "dashing",
        DashState::Cooldown => "cooldown",
    };
    let anim = |a: Anim| match a {
        Anim::Spawning => "spawning",
        Anim::Alive => "alive",
        Anim::Dying => "dying",
    };
    let enemies = pool(
        &g.enemies,
        |e| e.active,
        |e| {
            object([
                ("id", n(e.id)),
                ("type", json!(e.kind.word())),
                ("x", q(e.x)),
                ("y", q(e.y)),
                ("radius", q(e.radius)),
                ("hp", q(e.hp)),
                ("maxHp", q(e.max_hp)),
                ("speed", q(e.speed)),
                ("vx", q(e.vx)),
                ("vy", q(e.vy)),
                ("angle", q(e.angle)),
                ("value", q(e.value)),
                ("color", json!(e.color)),
                ("dashTimer", q(e.dash_timer)),
                ("dashState", json!(dash(e.dash_state))),
                ("dashTargetX", q(e.dash_target_x)),
                ("dashTargetY", q(e.dash_target_y)),
                ("orbitAngle", q(e.orbit_angle)),
                ("orbitFireTimer", q(e.orbit_fire_timer)),
                ("shardCount", n(e.shard_count)),
                ("isBoss", json!(e.is_boss)),
                ("bossAttackTimer", q(e.boss_attack_timer)),
                ("bossSummonTimer", q(e.boss_summon_timer)),
                ("bossPhase", n(e.boss_phase.into())),
                ("tentacleAngle", q(e.tentacle_angle)),
                ("tentacleTimer", q(e.tentacle_timer)),
                ("telegraphTimer", q(e.telegraph_timer)),
                ("isElite", json!(e.is_elite)),
                ("bossSpecialTimer", q(e.special_timer)),
                ("bossSpecialActive", json!(e.special_active)),
                ("bossSpecialAngle", q(e.special_angle)),
                ("hitFlashUntil", q(e.hit_flash_until)),
                ("anim", json!(anim(e.anim))),
                ("animTimer", q(e.anim_timer)),
            ])
        },
    );
    let projectiles = pool(
        &g.projectiles,
        |b| b.active,
        |b| {
            object([
                ("x", q(b.x)),
                ("y", q(b.y)),
                ("vx", q(b.vx)),
                ("vy", q(b.vy)),
                ("radius", q(b.radius)),
                ("damage", q(b.damage)),
                ("isPlayer", json!(b.is_player)),
                ("life", q(b.life)),
                ("pierce", q(b.pierce)),
                ("lastHitId", q(b.last_hit_id as f64)),
                ("fuse", q(b.fuse)),
                ("blastRadius", q(b.blast_radius)),
                ("bounces", q(b.bounces)),
                ("chains", q(b.chains)),
                ("explodeOnHit", json!(b.explode_on_hit)),
                ("explodeRadius", q(b.explode_radius)),
                ("homing", q(b.homing)),
            ])
        },
    );
    let shards = pool(
        &g.shards,
        |s| s.active,
        |s| {
            object([
                ("x", q(s.x)),
                ("y", q(s.y)),
                ("vx", q(s.vx)),
                ("vy", q(s.vy)),
                ("collected", json!(s.collected)),
                ("orbitAngle", q(s.orbit_angle)),
                ("orbitSpeed", q(s.orbit_speed)),
            ])
        },
    );
    let particles = pool(
        &g.particles,
        |s| s.active,
        |s| {
            object([
                ("x", q(s.x)),
                ("y", q(s.y)),
                ("vx", q(s.vx)),
                ("vy", q(s.vy)),
                ("life", q(s.life)),
                ("maxLife", q(s.max_life)),
                ("color", json!(s.color)),
                ("size", q(s.size)),
            ])
        },
    );
    let hearts = pool(
        &g.hearts,
        |h| h.active,
        |h| object([("x", q(h.x)), ("y", q(h.y)), ("lifetime", q(h.lifetime)), ("maxLifetime", q(h.max_lifetime))]),
    );
    let s = g.stats;
    let stats = object([
        ("fireRateMult", q(s.fire_rate_mult)),
        ("projectileCount", q(s.projectile_count)),
        ("damageBonus", q(s.damage_bonus)),
        ("pierce", q(s.pierce)),
        ("projSpeedMult", q(s.proj_speed_mult)),
        ("moveSpeedMult", q(s.move_speed_mult)),
        ("maxHpBonus", q(s.max_hp_bonus)),
        ("dashCooldownMult", q(s.dash_cooldown_mult)),
        ("detonateRadiusMult", q(s.detonate_radius_mult)),
        ("detonateDamageBonus", q(s.detonate_damage_bonus)),
        ("lifestealChance", q(s.lifesteal_chance)),
        ("critChance", q(s.crit_chance)),
        ("critMult", q(s.crit_mult)),
        ("magnetMult", q(s.magnet_mult)),
        ("focusCooldownMult", q(s.focus_cooldown_mult)),
        ("thornsDamage", q(s.thorns_damage)),
        ("bounceCount", q(s.bounce_count)),
        ("chainCount", q(s.chain_count)),
        ("explodeOnHit", json!(s.explode_on_hit)),
        ("explodeRadius", q(s.explode_radius)),
        ("homingTurn", q(s.homing_turn)),
        ("orbitalCount", q(s.orbital_count)),
        ("overchargeEvery", q(s.overcharge_every)),
    ]);
    let p = object([
        ("x", q(p.x)),
        ("y", q(p.y)),
        ("radius", q(p.radius)),
        ("speed", q(p.speed)),
        ("hp", q(p.hp)),
        ("maxHp", q(p.max_hp)),
        ("invincibleUntil", q(p.invincible_until)),
        ("fireTimer", q(p.fire_timer)),
        ("fireRate", q(p.fire_rate)),
        ("aimAngle", q(p.aim_angle)),
        ("shards", i(p.shards)),
        ("detonateCooldown", q(p.detonate_cooldown)),
        ("dashCooldown", q(p.dash_cooldown)),
        ("dashActive", json!(p.dash_active)),
        ("dashTimer", q(p.dash_timer)),
        ("dashVx", q(p.dash_vx)),
        ("dashVy", q(p.dash_vy)),
        ("focusCooldown", q(p.focus_cooldown)),
        ("focusActive", json!(p.focus_active)),
        ("focusTimer", q(p.focus_timer)),
        ("hitFlashUntil", q(p.hit_flash_until)),
        ("recoil", q(p.recoil)),
    ]);
    let a = &g.abilities;
    let abilities = list([
        a.unlocked.iter().map(|id| id.word()).collect(),
        q(a.void_pulse_cooldown),
        q(a.phase_shift_cooldown),
        json!(a.phase_shift_active),
        q(a.phase_shift_timer),
        q(a.reflect_shield_cooldown),
        json!(a.reflect_shield_active),
        q(a.reflect_shield_timer),
        q(a.ally_synergy_cooldown),
        json!(a.ally_synergy_active),
        q(a.ally_synergy_timer),
    ]);
    let ally = g.ally;
    let ally = list([
        json!(ally.active),
        q(ally.x),
        q(ally.y),
        q(ally.hp),
        json!(ally.state.word()),
        q(ally.revive_timer),
        q(ally.fire_timer),
        q(ally.aim_angle),
        q(ally.phase),
    ]);
    let popups = g.popups.iter().map(|p| list([json!(p.text), q(p.x), q(p.y), q(p.life), json!(p.color)]));
    let waves = g
        .shockwaves
        .iter()
        .map(|s| list([q(s.x), q(s.y), q(s.radius), q(s.life), json!(s.color), q(s.width)]));
    let line = g.dialogue.active;
    let sounds = g
        .sfx
        .iter()
        .map(|e| list([json!(e.name), e.pitch.map_or(Value::Null, q), e.gain.map_or(Value::Null, q)]));
    object([
        ("state", json!(g.state.word())),
        ("wave", i(g.wave)),
        (
            "timers",
            list([
                q(g.wave_break_timer),
                q(g.countdown_timer),
                q(g.elapsed_ms),
                q(g.hit_stop_timer),
                q(g.slow_mo_timer),
                q(g.arena_phase),
            ]),
        ),
        ("alive", list([i(g.wave_enemies_alive), i(g.wave_start_count), i(g.wave_killed_count)])),
        ("score", q(g.score)),
        (
            "multipliers",
            list([q(g.shard_multiplier), q(g.combo_multiplier), q(g.surge_multiplier), q(g.max_multiplier)]),
        ),
        ("combo", list([n(g.combo_count), q(g.combo_timer), n(g.max_combo)])),
        (
            "counts",
            list([
                q(g.enemies_killed),
                q(g.shards_collected),
                q(g.detonations),
                q(g.bosses_killed),
                q(g.focus_used),
            ]),
        ),
        ("flags", list([json!(g.victory), json!(g.controls_inverted), json!(g.upgrade_is_boss_reward)])),
        ("shake", list([q(g.shake_x), q(g.shake_y), q(g.trauma)])),
        ("wing", q(g.wing_level as f64)),
        ("player", p),
        ("enemies", enemies),
        ("projectiles", projectiles),
        ("shards", shards),
        ("particles", particles),
        ("hearts", hearts),
        ("popups", popups.collect()),
        ("shockwaves", waves.collect()),
        ("orbitals", g.orbitals.iter().map(|o| list([q(o.0), q(o.1)])).collect()),
        ("pending", g.pending_upgrades.iter().map(|c| list([json!(c.id.word()), n(c.owned)])).collect()),
        ("stacks", g.stacks.0.iter().map(|(id, c)| list([json!(id.word()), n(*c)])).collect()),
        ("stats", stats),
        ("abilities", abilities),
        ("ally", ally),
        ("obstacles", g.obstacles.iter().map(|o| list([json!(o.active), q(o.hp)])).collect()),
        ("map", i(g.map.id)),
        ("boss", json!(g.boss_name)),
        (
            "dialogue",
            line.map_or(Value::Null, |d| list([json!(d.line.speaker.0), json!(g.dialogue.text()), q(d.timer)])),
        ),
        ("sfx", sounds.collect()),
    ])
}

/// FNV-1a.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// Where two values differ.
fn differences(at: &str, rust: &Value, script: &Value, out: &mut Vec<String>) {
    match (rust, script) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|key| !a.contains_key(*key))) {
                differences(&format!("{at}.{key}"), &rust[key], &script[key], out);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                differences(&format!("{at}[{i}]"), a, b, out);
            }
        }
        _ if rust != script => out.push(format!("  {at}: Rust {rust}, TypeScript {script}")),
        _ => {}
    }
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| file.display().to_string());
    let (mut games, mut acts, mut frames, mut furthest, mut bosses) = (0, 0, 0u64, 0, 0.0);
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            let line = line.expect("a line");
            let played: Played = serde_json::from_str(&line).unwrap_or_else(|error| panic!("{file}: {error}"));
            let mut game = begin(&played.start);
            for (at, (said, expected)) in played.acts.iter().enumerate() {
                act(&mut game, said);
                if let Act::Step { frames: n, .. } = said {
                    frames += u64::from(*n);
                }
                let now = snapshot(&game);
                game.sfx.clear();
                if hash(&now.to_string()) != *expected {
                    let mut out = Vec::new();
                    // Only the last state came whole.
                    if at + 1 == played.acts.len() {
                        differences("state", &now, &played.end, &mut out);
                        out.truncate(40);
                    }
                    panic!(
                        "seed {}, act {at} of {}: {said:?} from {:?}\n{}",
                        played.seed,
                        played.acts.len(),
                        played.start,
                        out.join("\n")
                    );
                }
                acts += 1;
                furthest = furthest.max(game.wave);
                bosses = f64::max(bosses, game.bosses_killed);
            }
            games += 1;
        }
    }
    println!(
        "{games} runs, {acts} acts, {frames} frames, wave {furthest} and {bosses} bosses at most: within a millionth"
    );
    assert!(games > 0);
}
