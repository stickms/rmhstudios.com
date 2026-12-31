//! Whole matches against the TypeScript's `CsWorld` (`traces/match.ts`): the same script plays both, reading the world
//! it plays in, and every ten ticks the hash of all they hold must agree. `DEBUG=seed,block` prints a block's ticks;
//! `FIXTURES=<dir>` reads a longer recording.

mod support;

use serde_json::Value as Json;
use source_cs::console;
use source_cs::host::{self, TeamChoice};
use source_cs::player::{self, cs_player, cs_player_mut};
use source_cs::weapons::grenades::{Blast, flash_players, radius_damage};
use source_cs::world::{CsMode, CsWorld, CsWorldInit, cs, in_bomb_target};
use source_sim::Vec3;
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::v::js;
use source_sim::game::world::{Map, WorldOptions};
use source_sim::net::event_codec::WireEvent;
use source_sim::net::schema::by_id;
use source_sim::net::snapshot::{
    CapturedFrame, ClientSnapshotState, EncodeParams, SNAPSHOT_MAX_BYTES, SnapshotViewer, encode_snapshot,
};
use source_sim::net::string_table::ServerStringTable;
use source_sim::types::UserCmd;
use support::*;

const BUTTONS: [u32; 11] = [1, 2, 4, 8, 16, 32, 512, 1024, 2048, 8192, 1 << 17];
const DMG: [u32; 7] = [0, 2, 4, 8, 32, 64, 2 | 4096];
const CVARS: [(&str, &str); 12] = [
    ("mp_roundtime", "1"),
    ("mp_freezetime", "1"),
    ("mp_buytime", "6"),
    ("mp_maxrounds", "6"),
    ("mp_startmoney", "2000"),
    ("mp_maxmoney", "12000"),
    ("mp_c4timer", "10"),
    ("mp_round_restart_delay", "0.7"),
    ("mp_buy_anywhere", "1"),
    ("mp_teammates_are_enemies", "0"),
    ("mp_respawn_immunitytime", "1.5"),
    ("mp_timelimit", "1"),
];
const COMMANDS: [(&str, &str); 11] = [
    ("buy", "ak47"),
    ("buy", "nothing"),
    ("drop", ""),
    ("bot_kill", "t"),
    ("bot_kill", "p1"),
    ("god", ""),
    ("impulse", "101"),
    ("impulse", "100"),
    ("give", "awp"),
    ("give", "weapon_molotov"),
    ("give", "rock"),
];
const GRENADES: [&str; 6] = ["hegrenade", "flashbang", "smokegrenade", "molotov", "incgrenade", "decoy"];

#[derive(Clone, Copy, Default)]
struct Held {
    buttons: u32,
    fwd: f64,
    side: f64,
    yaw: f64,
    pitch: f64,
}

type State = Vec<(String, f64)>;

fn fields(state: &mut State, at: &str, schema: u32, value: impl Fn(&str) -> f64) {
    for f in &by_id(schema).unwrap().fields {
        state.push((format!("{at}.{}", f.name), value(f.name)));
    }
}

fn state_of(w: &mut CsWorld, ids: &[i32]) -> State {
    use source_cs::net_schema::*;
    use source_sim::game::entity::Class;
    w.refresh_records();
    let mut state = State::new();
    for &id in ids {
        let (e, p) = (w.entity(id).unwrap(), cs_player(w, id).unwrap());
        fields(&mut state, &id.to_string(), NET_CS_PLAYER, |n| net(&p.net_field(e, n)));
        let s = &p.stats;
        let stats = [
            s.kills,
            s.deaths,
            s.assists,
            s.dominations,
            s.revenges,
            s.captures,
            s.defenses,
            s.destructions,
            s.healing,
            s.damage,
            s.invulns,
            s.teleports,
            s.backstabs,
            s.headshots,
            s.suicides,
            s.bonus_points,
            s.flag_returns,
        ];
        let body = [e.mins.x, e.mins.z, e.maxs.x, e.maxs.z, f64::from(e.solid)];
        let from: Vec<f64> = p.damage_from.iter().flat_map(|d| [f64::from(d.0), d.1]).collect();
        state.extend([
            (format!("{id}.core.health"), e.health),
            (format!("{id}.core.flags"), f64::from(e.flags)),
            (
                format!("{id}.core.box"),
                hash(&[body.as_slice(), &[f64::from(e.solid_flags), f64::from(e.effects)]].concat()),
            ),
            (format!("{id}.stats"), hash(&stats)),
            (format!("{id}.noise"), hash(&[p.last_noise_at, p.noise_range])),
            (format!("{id}.from"), hash(&from)),
            (format!("{id}.spawn"), f64::from(p.last_spawn_point)),
        ]);
        for x in p.weapons.iter().flatten() {
            let at = format!("{id}.w{}", x.slot());
            fields(&mut state, &at, NET_CS_WEAPON, |n| net(&x.net_field(id, n)));
            if let Some(g) = x.gun() {
                let mut shot = vec![g.last_inaccuracy];
                shot.extend(g.last_shot_dirs.iter().flat_map(|d| [d.x, d.y, d.z]));
                state.push((format!("{id}.shot"), hash(&shot)));
            }
        }
    }
    for id in w.ids() {
        let e = w.entity(id).unwrap();
        let schema = match e.classname.as_str() {
            "cs_gamerules" => NET_CS_RULES,
            "planted_c4" => NET_CS_C4,
            "cs_grenade_projectile" => NET_CS_GRENADE,
            "cs_area" => NET_CS_AREA,
            "cs_dropped_weapon" => NET_CS_DROPPED,
            _ => continue,
        };
        fields(&mut state, &format!("{}{id}", e.classname), schema, |n| {
            net(&w.with_volume(id, |c| c.net_field(e, n)).unwrap())
        });
        state.push((format!("e{id}.think"), e.next_think));
        state.push((format!("e{id}.v"), hash(&[e.velocity.x, e.velocity.y, e.velocity.z])));
    }
    let r = w.rules().unwrap();
    state.extend([
        ("rules".into(), f64::from(r.state)),
        ("rules.until".into(), r.state_transition_time),
        ("scores".into(), hash(&r.team_scores)),
        ("serial".into(), f64::from(cs(w).round_serial)),
    ]);
    state
}

fn captured(w: &mut CsWorld, frame: &mut CapturedFrame, t: i32, state: &mut State) {
    *frame = w.capture(f64::from(t), None, frame);
    for c in &frame.list {
        let flag = |b: bool| f64::from(u8::from(b));
        let mut n = vec![
            c.key as f64,
            c.serial,
            f64::from(c.schema.id),
            f64::from(c.owner_id),
            flag(c.owner_only),
            flag(c.always),
            c.pos.x,
            c.pos.y,
            c.pos.z,
            c.pub_values.len() as f64,
        ];
        n.extend(c.pub_values.iter().map(net));
        n.extend(c.own_values.iter().flat_map(|o| o.iter().map(net)));
        state.push((format!("cap{}.{}", c.key, c.schema.kind), hash(&n)));
    }
}

fn join(w: &mut CsWorld, id: i32, team: i32) {
    w.request_team(id, team);
    w.request_class(id);
}

fn give(w: &mut CsWorld, id: i32, name: &str) -> Option<usize> {
    player::give_named_weapon(w, id, name)
}

struct Lists {
    weapons: Vec<String>,
    items: Vec<String>,
}

/// One thing that happens to the world from outside.
fn poke(w: &mut CsWorld, r: &mut Rng, ids: &[i32], lists: &Lists) {
    let a = r.pick(ids);
    let b = r.pick(ids);
    let kind = r.int(0, 17);
    let origin = |w: &CsWorld, id: i32| w.entity(id).unwrap().origin;
    let zero = Some(Vec3::ZERO);
    match kind {
        0 | 1 => {
            let slot = if w.is_alive(a) { give(w, a, &r.pick(&lists.weapons)) } else { None };
            if let Some(s) = slot {
                player::switch_to_slot(w, a, s as i32);
            }
        }
        2 | 3 => {
            if r.chance(0.3) {
                cs_player_mut(w, a).unwrap().money = r.pick(&[300.0, 2000.0, 9000.0]);
            }
            let _ = w.buy(a, &r.pick(&lists.items));
        }
        4 => {
            w.drop_active(a);
        }
        5 => {
            let o = origin(w, b);
            let (x, y) = (o.x + r.num(-60, 60), o.y + r.num(-60, 60));
            let at = Vec3::new(x, y, o.z + r.pick(&[1.0, 1.0, 80.0]));
            if a != b && w.is_alive(a) {
                let v = if r.chance(0.5) { zero } else { None };
                w.teleport_entity(a, at, None, v);
            }
        }
        6 | 7 => {
            let carrier = ids.iter().copied().find(|&i| cs_player(w, i).unwrap().has_c4());
            let bomb = cs(w).planted.as_ref().map(|c| c.entity.id);
            if let Some(o) = bomb.map(|c| origin(w, c)) {
                let at = Vec3::new(o.x + r.num(-40, 40), o.y + r.num(-40, 40), 0.03125);
                if w.is_alive(a) && w.entity(a).unwrap().team == 3 {
                    w.teleport_entity(a, at, None, zero);
                }
            } else if let Some(c) = carrier {
                let x = r.num(-100, 100);
                let at = Vec3::new(x, r.pick(&[650.0, -650.0]) + r.num(-20, 20), 0.03125);
                w.teleport_entity(c, at, None, zero);
            }
        }
        8 => {
            let attacker = if r.chance(0.1) { 0 } else { b };
            let info = DamageInfo {
                attacker,
                inflictor: attacker,
                damage_type: r.pick(&DMG),
                damage: r.num(1, 60) + 0.5,
                hit_group: r.int(0, 7),
                weapon_def_index: r.pick(&[-1, 7, 9, 42]),
                custom_kill: r.pick(&[0, 1]),
                position: origin(w, b),
                ..Default::default()
            };
            w.with_rules(|w, rules| w.apply_damage(rules, a, &info));
        }
        9 => {
            if r.chance(0.3) {
                w.with_player(a, player::commit_suicide);
            } else if r.chance(0.3) {
                let team = r.pick(&[1, 2, 3]);
                join(w, a, team);
            }
        }
        10 => {
            let p = cs_player_mut(w, a).unwrap();
            p.armor = r.pick(&[0.0, 3.0, 50.0, 100.0]);
            p.helmet = r.chance(0.5);
            p.defuser = r.chance(0.5);
        }
        11 => {
            let (x, y) = (r.num(-400, 400), r.num(-400, 400));
            w.entity_mut(a).unwrap().velocity = Vec3::new(x, y, r.pick(&[0.0, 300.0, 900.0]));
        }
        12 => {
            let o = origin(w, a);
            let (x, y) = (o.x + r.num(-200, 200), o.y + r.num(-200, 200));
            let at = Vec3::new(x, y, o.z + r.num(5, 90));
            if r.chance(0.5) {
                flash_players(w, at);
            } else {
                let blast = Blast {
                    src: at,
                    damage: r.num(20, 100),
                    radius: r.num(50, 400),
                    attacker: b,
                    weapon_def_index: r.pick(&[44, -1]),
                    kill_icon: "hegrenade",
                    damage_type: 64,
                };
                w.with_rules(|w, rules| radius_damage(w, rules, &blast));
            }
        }
        13 => cs_player_mut(w, a).unwrap().buddha = r.chance(0.3),
        14 if w.is_alive(a) => {
            let name = format!("weapon_{}", r.pick(&GRENADES));
            if give(w, a, &name).is_some() {
                player::switch_to_slot(w, a, 3);
            }
        }
        15 if ids.iter().all(|&i| matches!(w.entity(i).unwrap().team, 2 | 3)) => {
            w.options.friendly_fire = r.chance(0.5);
        }
        16 => {
            let last = *ids.last().unwrap();
            if w.entity(last).unwrap().team == 0 {
                let team = r.pick(&[2, 3]);
                join(w, last, team);
            } else if r.chance(0.3) {
                use TeamChoice::*;
                host::join_team(w, a, r.pick(&[Red, Blue, Spectator, Auto]));
            }
        }
        17 => {
            if r.chance(0.4) {
                let (name, value) = r.pick(&CVARS);
                assert!(console::set_cvar(w, name, value));
                assert_eq!(console::cvar(w, name).is_some(), name.starts_with("mp_"));
            } else {
                let (name, arg) = r.pick(&COMMANDS);
                assert!(console::run(w, a, name, &[arg]));
            }
        }
        _ => {}
    }
}

fn command(w: &mut CsWorld, r: &mut Rng, ids: &[i32], (i, t, calm): (usize, i32, bool), h: &mut Held) {
    let id = ids[i];
    if r.chance(0.06) {
        h.buttons = 0;
        for bit in BUTTONS {
            if r.chance(0.12) {
                h.buttons |= bit;
            }
        }
        if r.chance(0.45) {
            h.buttons |= 1;
        }
        if calm && r.chance(0.93) {
            h.buttons &= !2049;
        }
        h.fwd = r.pick(&[-450.0, 0.0, 450.0, 450.0]);
        h.side = r.pick(&[-450.0, 0.0, 0.0, 450.0]);
    }
    if r.chance(0.08) {
        h.yaw = r.num(-180, 180);
        h.pitch = r.num(-80, 80);
    }
    let me = w.entity(id).unwrap().origin;
    let team = w.entity(id).unwrap().team;
    let aim_at = |h: &mut Held, o: Vec3, dz: f64| {
        let (dx, dy) = (o.x - me.x, o.y - me.y);
        h.yaw = (js::atan2(dy, dx) * 180.0) / std::f64::consts::PI;
        h.pitch = (-js::atan2(o.z + dz - me.z, js::hypot(&[dx, dy])) * 180.0) / std::f64::consts::PI;
    };
    let other = ids[(i + 1 + (t >> 7) as usize) % ids.len()];
    if r.chance(0.6) && other != id {
        let o = w.entity(other).unwrap().origin;
        aim_at(h, o, r.pick(&[2.0, 0.0, -20.0, -45.0]));
    }
    let (mut buttons, mut fwd, mut side) = (h.buttons, h.fwd, h.side);
    let mut select = if r.chance(0.02) { r.int(1, 6) } else { 0 };
    let bomb = cs(w).planted.as_ref().map(|b| w.entity(b.entity.id).unwrap().origin);
    let p = cs_player(w, id).unwrap();
    if w.is_alive(id) && p.has_c4() && in_bomb_target(w, id) {
        select = if p.active_slot != 4 { 5 } else { 0 };
        buttons = u32::from(r.chance(0.9985));
        (fwd, side) = (0.0, 0.0);
    } else if let Some(o) = bomb.filter(|o| w.is_alive(id) && team == 3 && js::hypot(&[o.x - me.x, o.y - me.y]) < 90.0)
    {
        aim_at(h, o, -60.0);
        buttons = if r.chance(0.9985) { 32 } else { 0 };
        (fwd, side) = (0.0, 0.0);
    }
    let n = if r.chance(0.03) {
        0
    } else if r.chance(0.02) {
        3
    } else {
        1
    };
    for _ in 0..n {
        let tick_count = w.tick_count as i32 + 1 - r.int(0, 6);
        let cmd = UserCmd {
            command_number: t,
            tick_count,
            view_angles: Vec3::new(h.pitch, h.yaw, 0.0),
            forward_move: fwd,
            side_move: side,
            buttons,
            weapon_select: select,
            random_seed: r.int(0, 1 << 30),
            ..Default::default()
        };
        w.queue_command(id, cmd);
    }
}

/// How often what happened, to say that the matches had it all.
#[derive(Default)]
struct Seen(std::collections::BTreeMap<String, usize>);

fn run(doc: &Json, recorded: &Json, lists: &Lists, seen: &mut Seen) -> usize {
    let seed = num(&recorded["seed"]) as i32;
    let ticks = num(&doc["ticks"]) as i32;
    let debug: Vec<i32> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect();
    let mut r = Rng::new((seed * 977 + 3) as u32);
    let mode = if seed % 3 == 0 { CsMode::Dm } else { CsMode::De };
    // Half of the matches are quiet, so that rounds last long enough for the bomb.
    let calm = matches!(seed % 4, 1 | 2);
    let freeze_time = r.pick(&[0.0, 1.0, 2.0]);
    let buy_time = r.pick(&[2.0, 10.0]);
    let round_time = r.pick(&if calm { [0.5, 1.0, 1.5] } else { [0.1, 0.3, 1.0] });
    let max_rounds = r.pick(&[2.0, 4.0, 6.0]);
    let c4_timer = r.pick(&[3.0, 6.0, 20.0]);
    let round_restart_delay = r.pick(&[0.5, 1.0]);
    let buy_anywhere = r.chance(0.5);
    let start_money = r.pick(&[800.0, 16000.0]);
    let dm_time_limit = r.pick(&[0.2, 1.0]);
    let friendly_fire = r.chance(0.5);
    // The walls are in the recording; the script drew them here.
    for _ in 0..8 {
        for _ in 0..7 {
            r.next();
        }
    }
    let mut lump = entities(&doc["entities"]);
    if seed % 2 == 0 {
        lump.extend(entities(&doc["triggers"]));
    }
    let make = || {
        CsWorld::new(CsWorldInit {
            map: Map::Still(Box::new(box_world(&recorded["brushes"]))),
            entities: lump.clone(),
            mode,
            weapons: weapon_table(),
            settings: &|s| {
                s.freeze_time = freeze_time;
                s.buy_time = buy_time;
                s.round_time = round_time;
                s.max_rounds = max_rounds;
                s.c4_timer = c4_timer;
                s.round_restart_delay = round_restart_delay;
                s.buy_anywhere = buy_anywhere;
                s.start_money = start_money;
                s.dm_time_limit = dm_time_limit;
            },
            options: WorldOptions { seed: seed * 131, friendly_fire, ..Default::default() },
        })
    };
    let mut w = make();
    let count = r.int(4, 8);
    let mut ids = Vec::new();
    for i in 0..count {
        let id = w.add_player(&format!("p{i}"), r.chance(0.3)).unwrap();
        let p = cs_player_mut(&mut w, id).unwrap();
        p.lerp_ticks = r.num(0, 4);
        p.latency = r.num(0, 30) / 100.0;
        ids.push(id);
    }
    for (i, &id) in ids[..ids.len() - 1].iter().enumerate() {
        join(&mut w, id, if i % 2 == 1 { 3 } else { 2 });
    }
    let hashes = nums(&recorded["hashes"]);
    let mut held = vec![Held::default(); ids.len()];
    let mut frame = CapturedFrame::default();
    let mut strings = ServerStringTable::default();
    let mut client = ClientSnapshotState::default();
    let mut block = SEED;
    for t in 0..ticks {
        while r.chance(if calm { 0.05 } else { 0.12 }) {
            poke(&mut w, &mut r, &ids, lists);
        }
        for (i, h) in held.iter_mut().enumerate() {
            command(&mut w, &mut r, &ids, (i, t, calm), h);
        }
        w.step();
        let mut state = state_of(&mut w, &ids);
        let clock = host::round_time_left(&w, w.rules().unwrap().state).unwrap_or(-1.0);
        state.push(("clock".into(), clock));
        state.extend(ids.iter().map(|&i| (format!("score{i}"), host::score(&w, i))));
        for (k, e) in w.drain_events().iter().enumerate() {
            let wire = WireEvent::from(e);
            let say = |k: &str| match wire.get(k) {
                Some(source_sim::net::event_codec::Value::Str(s)) => s.clone(),
                _ => String::new(),
            };
            let name = format!("{}{}{}", wire.kind, say("name"), say("kind"));
            state.push((format!("event{k}.{name}"), event_hash(&wire)));
            *seen.0.entry(name).or_default() += 1;
        }
        if t % 10 == 9 {
            captured(&mut w, &mut frame, t, &mut state);
            frame = w.capture(f64::from(t + 1), None, &frame);
            let tick = f64::from(t + 1);
            let viewer = SnapshotViewer { entity_id: 1, eye: None };
            let params = EncodeParams { tick, ack_cmd: 0.0, viewer, max_bytes: SNAPSHOT_MAX_BYTES };
            let encoded = encode_snapshot(&mut strings, &mut client, &frame, None, &params);
            let bytes: Vec<f64> = encoded.bytes.iter().map(|&b| f64::from(b)).collect();
            state.push(("encoded".into(), hash(&bytes)));
            if t % 70 == 9 {
                client.acknowledge(f64::from(t - 19));
            }
        }
        if debug == [seed, t / 10] {
            println!("{}", serde_json::to_string(&state).unwrap());
        }
        block = hash_from(&state.iter().map(|s| s.1).collect::<Vec<_>>(), block);
        if t % 10 == 9 {
            let at = (t / 10) as usize;
            assert_eq!(f64::from(block), hashes[at], "seed {seed}, block {at} (ticks {} to {t})", t - 9);
        }
        // Now and then the match goes on in another world, from a checkpoint.
        if t % 97 == 96 {
            let bytes = w.checkpoint().expect("a checkpoint");
            // The options are the new world's own: whoever keeps the match sets them.
            let options = w.options;
            w = make();
            w.options = options;
            w.restore(&bytes).expect("the same map");
        }
    }
    ticks as usize
}

#[test]
fn matches_are_the_typescripts() {
    let doc = fixture("match");
    let lists = Lists { weapons: strings(&doc["weapons"]), items: strings(&doc["items"]) };
    let mut seen = Seen::default();
    let ticks: usize = list(&doc["runs"]).iter().map(|recorded| run(&doc, recorded, &lists, &mut seen)).sum();
    println!("{ticks} ticks; {:?}", seen.0);
    for what in ["cs_bombplanted", "cs_bombdefused", "cs_bombexploded", "cs_roundhalftime", "death", "effecttracer"] {
        assert!(seen.0.contains_key(what), "no {what} in the matches");
    }
}
