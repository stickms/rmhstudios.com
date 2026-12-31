//! Co-op against the TypeScript: `trace-host.ts` recorded runs of its `HostDriver` (`tests/host.jsonl`); the same calls
//! here give the same world (floats bit for bit), snapshots (the same text), events, offers and run log. Also what a
//! guest makes of a TypeScript host's snapshots, and a replay of the TypeScript's run log.

use altair::engine::data;
use altair::engine::multiplayer::host_driver::{HostDriver, HostDriverOptions, HostOut};
use altair::engine::multiplayer::host_sim::{HostPlayerInit, HostSim, HostSimOptions, HostStatus, create_host_sim};
use altair::engine::multiplayer::snapshot::{DecodedSnapshot, decode_snapshot};
use altair::engine::multiplayer::snapshot_buffer::SnapshotBuffer;
use altair::engine::multiplayer::types::GameStateSnapshot;
use altair::engine::run_log::{DecodedEventKind, check_run_log};
use altair::engine::store::UpgradeChoice;
use kit::json::{self, Raw};
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    player_id: String,
    class_id: String,
    slot: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    player_id: String,
    class_id: String,
    slot: f64,
    level: f64,
    kills: f64,
    coins: f64,
    time_survived: f64,
    revives_given: f64,
    revives_received: f64,
    was_downed: bool,
    was_alive_at_end: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    seed: f64,
    double_time: bool,
    players: Vec<Player>,
    ops: Vec<Vec<Raw>>,
    views: Vec<Vec<Raw>>,
    ended: bool,
    log: String,
    stats: Vec<Stats>,
    shared_kills: f64,
    time: f64,
}

fn read<T: DeserializeOwned>(raw: &Raw) -> T {
    json::read(&raw.0).unwrap_or_else(|| panic!("not what was expected: {}", raw.0))
}

/// `JSON.stringify` writes -0 as 0.
fn zeros(mut s: String) -> String {
    for end in [",", "]", "}"] {
        s = s.replace(&format!(":-0{end}"), &format!(":0{end}")).replace(&format!(",-0{end}"), &format!(",0{end}"));
    }
    s
}

fn value(s: &str) -> serde_json::Value {
    serde_json::from_str(s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

fn init(p: &Player) -> HostPlayerInit {
    HostPlayerInit { player_id: p.player_id.clone(), class_id: data::intern(&p.class_id).unwrap(), slot: p.slot }
}

const BASIS: u32 = 0x811c_9dc5;

fn fnv(h: u32, bytes: &[u8]) -> u32 {
    bytes.iter().fold(h, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn numbers(values: impl IntoIterator<Item = f64>) -> u32 {
    values.into_iter().fold(BASIS, |h, v| {
        let v = if v == 0.0 {
            0.0
        } else if v.is_nan() {
            f64::from_bits(0x7ff8_0000_0000_0000)
        } else {
            v
        };
        fnv(h, &v.to_le_bytes())
    })
}

fn flag(b: bool) -> f64 {
    if b { 1.0 } else { 0.0 }
}

const PARTS: [&str; 6] = ["clock", "players", "enemies", "projectiles", "pickups", "summons"];

fn probe(sim: &HostSim) -> [u32; 6] {
    let w = &sim.world.base;
    let players = sim.player_ids().into_iter().flat_map(|id| {
        let e = sim.get_player(&id).unwrap();
        let (level, xp, kills, coins) = sim.get_player_progress(&id).unwrap();
        let l = sim.get_loadout(&id).unwrap();
        let b = &e.base;
        [b.x, b.y, b.hp, b.max_hp, b.i_frames, e.down_timer, e.revival_progress, e.threat_score, e.damage_dealt]
            .into_iter()
            .chain([level, xp, kills, coins])
            .chain([l.weapons.len() as f64, l.passives.len() as f64, l.catalysts.len() as f64])
            .chain(l.weapons.iter().flat_map(|x| [x.level, x.cooldown_timer]))
            .collect::<Vec<_>>()
    });
    [
        numbers([
            f64::from(sim.tick),
            w.time,
            f64::from(w.next_id),
            sim.world.shared_kills,
            flag(w.boss_active),
            w.boss_warning.as_ref().map_or(-1.0, |b| b.timer),
        ]),
        numbers(players),
        numbers(w.enemies.iter().flat_map(|e| [f64::from(e.id), e.x, e.y, e.hp, e.max_hp, flag(e.is_dead)])),
        numbers(w.projectiles.iter().flat_map(|p| [f64::from(p.id), p.x, p.y, p.vx, p.vy, p.damage, p.lifetime])),
        numbers(w.pickups.iter().flat_map(|p| [f64::from(p.id), p.x, p.y, p.value])),
        numbers(w.summons.iter().flat_map(|s| [f64::from(s.id), s.x, s.y, s.hp])),
    ]
}

fn decoded(s: &DecodedSnapshot) -> u32 {
    let players = s.players.iter().flat_map(|p| [p.x, p.y, p.hp, p.facing_x, p.facing_y, p.revive, f64::from(p.state)]);
    let enemies =
        s.enemies.iter().flat_map(|e| [f64::from(e.id), e.x, e.y, e.hp_frac, flag(e.is_boss), flag(e.is_dead)]);
    let projectiles = s
        .projectiles
        .iter()
        .flat_map(|p| [f64::from(p.id), p.x, p.y, p.vx, p.vy, p.radius, flag(p.is_enemy), f64::from(p.color)]);
    let pickups = s.pickups.iter().flat_map(|p| [f64::from(p.id), p.x, p.y, p.value]);
    numbers(
        [s.tick, s.time, s.shared_kills].into_iter().chain(players).chain(enemies).chain(projectiles).chain(pickups),
    )
}

fn check_stats(sim: &HostSim, want: &[Stats], at: &str) {
    let got = sim.get_player_stats();
    assert_eq!(got.len(), want.len(), "{at}: players at the end");
    for (g, w) in got.iter().zip(want) {
        assert_eq!(
            (&g.player_id, g.class_id.0, g.slot, g.level, g.kills, g.coins, g.time_survived),
            (&w.player_id, w.class_id.as_str(), w.slot, w.level, w.kills, w.coins, w.time_survived),
            "{at}"
        );
        assert_eq!(
            (g.revives_given, g.revives_received, g.was_downed, g.was_alive_at_end),
            (w.revives_given, w.revives_received, w.was_downed, w.was_alive_at_end),
            "{at}: {}",
            g.player_id
        );
    }
}

fn play(run: &Run) {
    let seed = run.seed as u32;
    let mut driver = HostDriver::new(HostDriverOptions {
        players: run.players.iter().map(init).collect(),
        double_time: run.double_time,
        seed,
    })
    .unwrap();
    let mut ended = None;
    for (n, op) in run.ops.iter().enumerate() {
        let at = format!("seed {seed}, op {n}, tick {}", driver.sim.tick);
        let name: String = read(&op[0]);
        match name.as_str() {
            "i" => driver.input(&read::<String>(&op[1]), read(&op[2]), read(&op[3]), read(&op[4])),
            "l" => driver.local_input(&read::<String>(&op[1]), read(&op[2]), read(&op[3])),
            "c" => {
                let took = driver.choose_upgrade(&read::<String>(&op[1]), read::<u32>(&op[2]) as usize);
                assert_eq!(took, read::<bool>(&op[3]), "{at}: choose");
            }
            "j" => driver.sim.add_player(init(&read::<Player>(&op[1]))),
            "r" => driver.sim.remove_player(&read::<String>(&op[1])),
            "a" => {
                let steps = driver.advance(read(&op[1]));
                assert_eq!(steps, read::<u32>(&op[2]), "{at}: steps");
                let (mut sends, mut events, mut offers) = (Vec::new(), Vec::new(), Vec::new());
                for out in driver.drain() {
                    match out {
                        HostOut::Send(mut s) => {
                            // As `trace-host.ts`: the probe holds the timer.
                            if let Some(warning) = &mut s.boss_warning {
                                warning.timer = 0.0;
                            }
                            sends.push(fnv(BASIS, zeros(json::write(&s).unwrap()).as_bytes()));
                        }
                        HostOut::Events(e) => events.extend(e),
                        HostOut::LevelUpOffer(id, o) => offers.push((id, o)),
                        HostOut::End(end) => ended = Some(end),
                    }
                }
                // The first advance only sets the clock.
                let got = probe(&driver.sim);
                let want: [u32; 6] = read::<Vec<u32>>(&op[6]).try_into().unwrap();
                let wrong: Vec<&str> = (0..6).filter(|&i| got[i] != want[i]).map(|i| PARTS[i]).collect();
                assert!(wrong.is_empty(), "{at}: the world differs in {wrong:?}");
                assert_eq!(sends, read::<Vec<u32>>(&op[3]), "{at}: snapshots");
                assert_eq!(value(&json::write(&events).unwrap()), value(&op[4].0), "{at}: events");
                let want: Vec<(String, Raw, f64, f64)> = read(&op[5]);
                assert_eq!(offers.len(), want.len(), "{at}: offers");
                for ((id, o), (want_id, choices, remaining, level)) in offers.iter().zip(&want) {
                    let got: &Vec<UpgradeChoice> = &o.pending.choices;
                    assert_eq!((id, o.pending.remaining, o.level), (want_id, *remaining, *level), "{at}: offer");
                    assert_eq!(value(&json::write(got).unwrap()), value(&choices.0), "{at}: choices");
                }
            }
            other => panic!("{at}: {other}"),
        }
    }

    let at = format!("seed {seed}, the end");
    assert_eq!(driver.is_ended(), run.ended, "{at}");
    assert_eq!(zeros(json::write(&driver.sim.get_run_log()).unwrap()), run.log, "{at}: run log");
    if let Some(end) = ended {
        assert_eq!(json::write(end.log.as_ref().unwrap()).unwrap(), run.log, "{at}: the end's log");
        assert_eq!((end.shared_kills, end.time), (run.shared_kills, run.time), "{at}");
    }
    assert_eq!((driver.sim.world.shared_kills, driver.sim.world.base.time), (run.shared_kills, run.time), "{at}");
    check_stats(&driver.sim, &run.stats, &at);
}

/// What the server does with a log, with this engine.
fn replay(run: &Run) {
    let (log, events) = check_run_log(&run.log).unwrap_or_else(|why| panic!("the TypeScript's log: {why}"));
    let player = |p: &altair::engine::run_log::LogPlayer| HostPlayerInit {
        player_id: p.id.clone(),
        class_id: p.class_id,
        slot: p.slot,
    };
    let mut sim = create_host_sim(HostSimOptions {
        players: log.roster.iter().map(player).collect(),
        double_time: log.double_time,
        seed: log.seed as u32,
        level_up_timeout: None,
    })
    .unwrap();
    let ids: Vec<String> = log.roster.iter().chain(&log.joins).map(|p| p.id.clone()).collect();
    let mut next = 0;
    while f64::from(sim.tick) < log.steps && sim.status == HostStatus::Playing {
        while let Some(e) = events.get(next).filter(|e| e.tick <= sim.tick) {
            next += 1;
            match e.kind {
                DecodedEventKind::Input { player, dx, dy } => sim.set_quantised_input(&ids[player], dx, dy),
                DecodedEventKind::Pick { player, choice } => {
                    sim.choose_upgrade(&ids[player], choice);
                }
                DecodedEventKind::Join { join } => sim.add_player(player(&log.joins[join])),
                DecodedEventKind::Leave { player } => sim.remove_player(&ids[player]),
            }
        }
        sim.step();
    }
    assert_eq!(f64::from(sim.tick), log.steps, "seed {}: replay", run.seed);
    check_stats(&sim, &run.stats, &format!("seed {}, replayed", run.seed));
}

/// A guest here reading a TypeScript host; the texts being equal, the reverse follows.
fn view(run: &Run) {
    let mut buffer = SnapshotBuffer::default();
    for v in &run.views {
        let raw: String = read(&v[0]);
        let at: f64 = read(&v[1]);
        let snap: GameStateSnapshot = json::read(&raw).expect("a TypeScript snapshot reads");
        assert_eq!(
            value(&json::write(&snap).unwrap()).to_string().replace(".0", ""),
            value(&raw).to_string().replace(".0", "")
        );
        let d = decode_snapshot(&snap).expect("it decodes");
        assert_eq!(decoded(&d), read::<u32>(&v[3]), "seed {}: decoded", run.seed);
        assert_eq!(buffer.push(d, at), read::<bool>(&v[2]), "seed {}: pushed", run.seed);
        let samples: Vec<u32> = [-60.0, -10.0, 10.0, 100.0].map(|o| decoded(&buffer.sample(at + o).unwrap())).to_vec();
        assert_eq!(samples, read::<Vec<u32>>(&v[4]), "seed {}: sampled", run.seed);
    }
}

#[test]
fn the_same_runs_as_script() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/host.jsonl");
    let lines = std::fs::read_to_string(file).unwrap();
    assert!(lines.lines().count() >= 5);
    for line in lines.lines() {
        let run: Run = json::read(line).expect("a recorded run");
        play(&run);
        // A run that ends is among them.
        assert!(run.ended || run.seed != 9.0);
        replay(&run);
        view(&run);
    }
}
