//! The engine is the TypeScript one: `pnpm games:traces altair 200` plays that many runs in both. `trace.ts` says what a
//! line holds, and how to find the first step and the fields that differ.

use std::io::{BufRead, BufReader};
use std::path::Path;

use altair::engine::solo_log::{SoloEnd, check_solo_log};
use altair::engine::solo_run::{SoloRun, SoloSetup};
use altair::engine::store::GamePhase;
use altair::engine::tile_generator::DestructibleProp;
use altair::engine::types::{EnemyEntity, Rec};
use altair::engine::{data, types};
use serde::Serialize;
use serde_json::{Value, json};

fn value(of: &impl Serialize) -> Value {
    serde_json::to_value(of).unwrap_or_else(|error| panic!("a state is no JSON: {error}"))
}

fn absent(v: &Value) -> bool {
    matches!(v, Value::Null | Value::Bool(false))
}

/// The keys that count, in order.
fn keys(object: &serde_json::Map<String, Value>) -> Vec<&String> {
    let mut keys: Vec<&String> = object.keys().filter(|k| !absent(&object[*k])).collect();
    keys.sort();
    keys
}

/// FNV-1a, walking as `trace.ts` does.
fn hash(of: &Value) -> u32 {
    fn byte(h: &mut u32, b: u8) {
        *h = (*h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    fn text(h: &mut u32, s: &str) {
        s.bytes().for_each(|b| byte(h, b));
        byte(h, 0);
    }
    fn walk(h: &mut u32, v: &Value) {
        match v {
            Value::Null => byte(h, b'n'),
            Value::Bool(b) => byte(h, if *b { b't' } else { b'f' }),
            Value::Number(n) => {
                byte(h, b'd');
                n.as_f64().unwrap_or(0.0).to_le_bytes().into_iter().for_each(|b| byte(h, b));
            }
            Value::String(s) => {
                byte(h, b's');
                text(h, s);
            }
            Value::Array(items) => {
                byte(h, b'[');
                items.iter().for_each(|item| walk(h, item));
                byte(h, b']');
            }
            Value::Object(object) => {
                byte(h, b'{');
                for key in keys(object) {
                    text(h, key);
                    walk(h, &object[key]);
                }
                byte(h, b'}');
            }
        }
    }
    let mut h = 0x811c_9dc5;
    walk(&mut h, of);
    h
}

fn enemy(e: &EnemyEntity) -> Value {
    value(e)
}

fn prop(p: &DestructibleProp) -> Value {
    json!({ "id": p.id, "x": p.x, "y": p.y, "halfW": p.half_w, "halfH": p.half_h, "radius": p.radius,
        "type": p.kind.word(), "hp": p.hp, "destroyed": p.destroyed })
}

fn rec(r: &Rec) -> Value {
    value(r)
}

/// The same parts, in the same order, as `parts` in `trace.ts`.
fn parts(run: &SoloRun) -> Vec<(&'static str, Value)> {
    let w: &types::GameWorld = &run.world;
    let rt = &run.rt;

    let mut world = value(w);
    let object = world.as_object_mut().unwrap_or_else(|| panic!("the world is no object"));
    for key in [
        "player",
        "enemies",
        "projectiles",
        "pickups",
        "particles",
        "meleeHitboxes",
        "auras",
        "summons",
        "pools",
        "camera",
        "inputState",
        "weapons",
        "passives",
        "catalysts",
    ] {
        object.remove(key);
    }
    object.insert("tick".into(), json!(run.tick));
    object.insert("ended".into(), value(&run.ended));

    let mut store = value(&run.store);
    if let Some(store) = store.as_object_mut() {
        store.remove("previousPhase");
    }

    let a = &rt.ability_state;
    let ability = json!({
        "ability1Timer": a.ability1_timer, "ability2Timer": a.ability2_timer, "shieldTimer": a.shield_timer,
        "rallyCrySpeedTimer": a.rally_cry_speed_timer, "manaSurgeCharges": a.mana_surge_charges,
        "miasmaTrailTimer": a.miasma_trail_timer, "pandemicChainCount": a.pandemic_chain_count,
        "pandemicChainTimer": a.pandemic_chain_timer, "savageSlamActive": a.savage_slam_active,
        "savageSlamTimer": a.savage_slam_timer, "timeDilationApplied": a.time_dilation_applied,
        "lifestealAccum": a.lifesteal_accum, "bloodNovaKillHealAccum": a.blood_nova_kill_heal_accum,
    });
    let catalyst_states: Vec<Value> = rt
        .catalyst_states
        .iter()
        .map(|c| {
            json!({ "catalystId": c.catalyst_id, "level": c.level, "timer": c.timer, "accumulator": c.accumulator,
                "charges": c.charges, "cooldownTimer": c.cooldown_timer, "active": c.active,
                "extraState": rec(&c.extra_state) })
        })
        .collect();
    let wave = &rt.wave_state;
    let wave = json!({
        "budgetAccumulator": wave.budget_accumulator, "lastSpawnTime": wave.last_spawn_time,
        "bossSpawned": wave.boss_spawned, "surgeTimer": wave.surge_timer, "nextSurgeIndex": wave.next_surge_index,
    });
    let boss = rt.boss_state.as_ref().map(|b| {
        json!({
            "bossId": b.boss_id, "entity": b.entity(w).map(enemy), "defIndex": b.def_index,
            "currentPhase": b.current_phase, "attackTimers": rec(&b.attack_timers), "phaseState": rec(&b.phase_state),
            "deathMarchActive": b.death_march_active, "consumeActive": b.consume_active,
            "swoopActive": b.swoop_active, "teleportFading": b.teleport_fading, "staggered": b.staggered,
            "orbitAngle": b.orbit_angle, "soulStormAngle": b.soul_storm_angle, "hpSnapshot": b.hp_snapshot,
            "damageTakenThisSecond": b.damage_taken_this_second, "damageWindowTimer": b.damage_window_timer,
            "timeSinceSpawn": b.time_since_spawn, "enraged": b.enraged,
        })
    });

    vec![
        ("world", world),
        // The next draw of a copy says where the stream stands.
        ("rng", json!(w.rng.clone().rand())),
        ("player", value(&w.player)),
        ("enemies", value(&w.enemies)),
        ("projectiles", value(&w.projectiles)),
        ("pickups", value(&w.pickups)),
        ("particles", value(&w.particles)),
        ("meleeHitboxes", value(&w.melee_hitboxes)),
        ("auras", value(&w.auras)),
        ("summons", value(&w.summons)),
        ("pools", value(&w.pools)),
        ("camera", value(&w.camera)),
        ("simCam", value(&run.sim_cam)),
        ("input", value(&w.input_state)),
        ("inventory", json!({ "weapons": w.weapons, "passives": w.passives, "catalysts": w.catalysts })),
        ("store", store),
        ("props", run.tile_gen.get_damageable_props().iter().map(prop).collect()),
        ("ability", ability),
        ("catalystStates", Value::Array(catalyst_states)),
        ("wave", wave),
        ("boss", boss.unwrap_or(Value::Null)),
        ("historyAccum", json!(rt.position_history_accum)),
    ]
}

/// The fields of a dumped state (numbers as `#…` words) that are not Rust's.
fn differences(at: &str, rust: &Value, script: &Value, out: &mut Vec<String>) {
    match (rust, script) {
        (Value::Object(a), Value::Object(b)) => {
            let mut all = keys(a);
            all.extend(keys(b).into_iter().filter(|k| !a.get(*k).is_some_and(|v| !absent(v))));
            for key in all {
                let null = Value::Null;
                differences(&format!("{at}.{key}"), a.get(key).unwrap_or(&null), b.get(key).unwrap_or(&null), out);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                differences(&format!("{at}[{i}]"), a, b, out);
            }
        }
        (Value::Number(n), Value::String(s))
            if s.strip_prefix('#').and_then(|s| s.parse::<f64>().ok()).map(f64::to_bits)
                == n.as_f64().map(f64::to_bits) => {}
        (Value::Array(a), Value::Array(b)) => {
            out.push(format!("  {at}: {} in Rust, {} in TypeScript", a.len(), b.len()))
        }
        _ if rust != script && !(absent(rust) && absent(script)) => {
            out.push(format!("  {at}: Rust {rust}, TypeScript {script}"));
        }
        _ => {}
    }
}

#[derive(Default)]
struct Tally {
    runs: usize,
    steps: u64,
    checks: usize,
    picks: usize,
    bosses: usize,
    evolved: usize,
    victories: usize,
    deaths: usize,
    crashed: usize,
}

fn replay(line: &str, tally: &mut Tally) {
    let played: Value = serde_json::from_str(line).unwrap_or_else(|error| panic!("a line: {error}"));
    let seed = &played["seed"];
    // The log as the server gets it.
    let sent = played["log"].to_string();
    let (log, events) = check_solo_log(&sent).unwrap_or_else(|reason| panic!("seed {seed}: {reason}"));
    let class_id = data::intern(&log.class_id).unwrap_or_else(|| panic!("seed {seed}: no class {}", log.class_id));
    let setup =
        SoloSetup { seed: log.seed as u32, class_id, double_time: log.double_time, loadout: log.loadout.clone() };
    let mut run = SoloRun::new(setup, log.vw, log.vh);

    let digests = played["digests"].as_array().unwrap_or_else(|| panic!("seed {seed}: no digests"));
    // Where the TypeScript engine threw there is no last state, and its payout is from half a step.
    let crashed = played.get("crashed").is_some();
    let mut next = 0;
    let mut event = 0;
    let steps = log.steps as u32;
    let mut apply_due = |run: &mut SoloRun, tally: &mut Tally| {
        while events.get(event).is_some_and(|e| e.tick <= run.tick) {
            assert!(run.apply(events[event]), "seed {seed}: event {event} is refused at step {}", run.tick);
            tally.picks +=
                usize::from(matches!(events[event].kind, altair::engine::solo_log::SoloEventKind::Pick { .. }));
            event += 1;
        }
        run.hooks.clear();
    };
    let mut check = |run: &SoloRun, last: bool, tally: &mut Tally| {
        while let Some(digest) = digests.get(next) {
            let tick = digest[0].as_u64().unwrap_or(0);
            // The last is the state when play stopped, after what was done at that step.
            if tick != u64::from(run.tick) || (!crashed && next + 1 == digests.len() && !last) {
                break;
            }
            let state = parts(run);
            let theirs: Vec<&str> = digest[1].as_str().unwrap_or("").split(' ').collect();
            let mut wrong: Vec<&str> = Vec::new();
            for (i, (name, part)) in state.iter().enumerate() {
                if theirs.get(i) != Some(&format!("{:x}", hash(part)).as_str()) {
                    wrong.push(name);
                }
            }
            let mut fields = Vec::new();
            if let Some(dump) = played.get("dump")
                && state.len() == theirs.len()
                && dump_is_here(&played, run.tick)
            {
                for (name, part) in &state {
                    differences(name, part, &dump[*name], &mut fields);
                }
                fields.truncate(60);
            }
            assert!(
                wrong.is_empty() && theirs.len() == state.len(),
                "seed {seed}, step {}: {wrong:?} differ (checked {} times before)\n{}",
                run.tick,
                tally.checks,
                fields.join("\n")
            );
            tally.checks += 1;
            next += 1;
        }
    };

    check(&run, false, tally);
    while run.tick < steps && run.ended.is_none() {
        apply_due(&mut run, tally);
        assert!(run.step(None), "seed {seed}: the run cannot advance at step {}", run.tick);
        check(&run, false, tally);
    }
    apply_due(&mut run, tally);
    check(&run, true, tally);
    assert_eq!(next, digests.len(), "seed {seed}: states that were never reached");

    // The Rust recorder writes what the TypeScript one wrote.
    let again = kit::json::write(&run.to_log(Some(log.end))).unwrap_or_default();
    let again: Value = serde_json::from_str(&again).unwrap_or_else(|error| panic!("seed {seed}: {error}"));
    let mut out = Vec::new();
    same_json("log", &again, &played["log"], &mut out);
    assert!(out.is_empty(), "seed {seed}: the log differs\n{}", out.join("\n"));
    let result = run.result();
    if !crashed {
        assert_eq!(Some(result.final_coins), played["result"]["finalCoins"].as_f64(), "seed {seed}: the payout");
    }
    tally.crashed += usize::from(crashed);

    tally.runs += 1;
    tally.steps += u64::from(run.tick);
    tally.bosses += result.bosses_defeated.len();
    tally.evolved += run.store.weapons.iter().filter(|w| w.evolved).count();
    tally.victories += usize::from(run.ended == Some(SoloEnd::Victory));
    tally.deaths += usize::from(run.ended == Some(SoloEnd::Dead));
}

fn dump_is_here(played: &Value, tick: u32) -> bool {
    played["dump"]["world"]["tick"].as_str().is_some_and(|t| t == format!("#{tick}"))
}

/// Equal as JSON, a whole number however it is written.
fn same_json(at: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) if x.as_f64() == y.as_f64() => {}
        (Value::Object(x), Value::Object(y)) if x.len() == y.len() => {
            x.iter().for_each(|(k, v)| same_json(&format!("{at}.{k}"), v, &b[k], out));
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().for_each(|(i, (x, y))| same_json(&format!("{at}[{i}]"), x, y, out));
        }
        _ if a != b => out.push(format!("  {at}: Rust {a}, TypeScript {b}")),
        _ => {}
    }
}

#[test]
fn every_run_is_the_typescript_engines() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| kept.display().to_string());
    let mut tally = Tally::default();
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            replay(&line.unwrap_or_else(|error| panic!("{file}: {error}")), &mut tally);
        }
    }
    let Tally { runs, steps, checks, picks, bosses, evolved, victories, deaths, crashed } = tally;
    println!(
        "{runs} runs, {steps} steps, {checks} states compared: all the TypeScript engine's \
         ({picks} picks, {bosses} bosses beaten, {evolved} weapons evolved, {victories} victories, {deaths} deaths, {crashed} cut short where the TypeScript engine threw)"
    );
    assert!(runs > 0);
}

/// What a browser does: live input sampled by the step. The log it writes must replay to the same state.
#[test]
fn a_live_run_replays_from_its_own_log() {
    let class_id = data::CLASSES.0[0].id;
    let loadout = altair::engine::solo_log::SoloLoadout::default();
    let setup = SoloSetup { seed: 7, class_id, double_time: true, loadout };
    let mut live = SoloRun::new(setup.clone(), 1280.0, 720.0);
    let mut input = types::InputState::default();
    for step in 0..3000u32 {
        if step % 40 == 0 {
            let turn = step / 40;
            input.keys = if turn % 3 == 0 { vec!["arrowup".into(), "d".into()] } else { Vec::new() };
            // A stick a hair from the middle, which is -0 before it is rounded.
            input.dx = if turn % 3 == 1 { 0.7 } else { 0.0 };
            input.dy = if turn % 3 == 1 { -0.001 } else { 0.0 };
        }
        if live.store.phase != GamePhase::Upgrading {
            live.step(Some(&input));
        } else {
            live.pick(0);
        }
    }
    let sent = kit::json::write(&live.to_log(None)).unwrap_or_default();
    let (log, events) = check_solo_log(&sent).unwrap_or_else(|reason| panic!("{reason}: {sent}"));
    let mut again = SoloRun::new(setup, log.vw, log.vh);
    let mut events = events.into_iter().peekable();
    loop {
        while let Some(event) = events.next_if(|e| e.tick <= again.tick) {
            assert!(again.apply(event), "refused at step {}", again.tick);
        }
        if again.tick >= log.steps as u32 || !again.step(None) {
            break;
        }
    }
    assert!(log.steps > 0.0 && again.tick == live.tick);
    for ((name, a), (_, b)) in parts(&live).iter().zip(parts(&again).iter()) {
        assert_eq!(hash(a), hash(b), "{name} differs");
    }
}
