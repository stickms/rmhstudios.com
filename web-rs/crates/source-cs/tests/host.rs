//! `server/{console,p2p,checkpoint}.test.ts` in meaning: the console through the host, a player on the wire, bots with
//! a driver, and a match that goes on from a checkpoint.

mod support;

use source_cs::constants::{CS_TEAM_CT, CS_TEAM_T};
use source_cs::host::CsMatchHost;
use source_cs::net_schema::{NET_CS_PLAYER, NET_CS_RULES, NET_CS_WEAPON};
use source_cs::player::{CsPlayer, cs_player, cs_player_mut};
use source_cs::server_console::Policy;
use source_cs::world::{capture, cs};
use source_server::host::*;
use source_server::level::Level;
use source_server::runner::{MatchRunner, TICK_INTERVAL_MS};
use source_sim::constants::{FL_GODMODE, MOVETYPE_NOCLIP};
use source_sim::game::world::{Map, World};
use source_sim::net::lobby::{Arg, ExtraCommand};
use source_sim::net::protocol::{ReliableMessage, decode_reliable};
use source_sim::net::snapshot::{CapturedEntity, CapturedFrame, NetValue, SnapshotFrame, decode_snapshot};
use source_sim::net::string_table::ClientStringTable;
use source_sim::net::usercmd_codec::{InputPacket, encode_input_packet};
use source_sim::types::UserCmd;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use support::*;

const LISTEN: Policy = Policy { listen: true, owner: Some(1) };

fn level() -> Level {
    let doc = fixture("match");
    Level { map: Map::Still(Box::new(box_world(&doc["brushes"]))), entities: entities(&doc["entities"]), pvs: None }
}

fn host(policy: Policy, bot_count: usize) -> CsMatchHost {
    let options = MatchOptions {
        map: "de_dust2".into(),
        mode: "de".into(),
        max_players: 8,
        bot_count,
        seed: 77,
        ..Default::default()
    };
    let mut h = CsMatchHost::new(options, level(), &weapon_table(), &|s| s.freeze_time = 5.0, policy);
    h.add_player(1, PlayerInfo { name: "Host".into(), spectate: false });
    h.on_command(1, MatchCommand::Team("red".into()));
    ticks(&mut h, 5);
    h
}

fn ticks(h: &mut CsMatchHost, n: usize) {
    for _ in 0..n {
        h.tick();
    }
}

fn run(h: &mut CsMatchHost, command: &str, args: &[&str]) {
    let args = args.iter().map(|a| Arg::Str((*a).into())).collect();
    h.on_command(1, MatchCommand::Extra(ExtraCommand { command: command.into(), args }));
}

fn me(h: &CsMatchHost) -> &CsPlayer {
    cs_player(&h.host.world, h.host.entity_of(1).unwrap()).unwrap()
}

fn holds(h: &CsMatchHost) -> Option<String> {
    me(h).weapons[0].as_ref().map(|x| x.classname())
}

fn bots_of(h: &CsMatchHost, team: i32) -> usize {
    h.host.bots().into_iter().filter(|&b| h.host.world.entity(b).unwrap().team == team).count()
}

#[test]
fn the_owner_sets_the_matchs_cvars() {
    let mut h = host(LISTEN, 0);
    for (name, value) in [
        ("mp_roundtime", "3"),
        ("mp_freezetime", "7"),
        ("mp_buytime", "30"),
        ("mp_maxrounds", "24"),
        ("mp_startmoney", "4000"),
        ("mp_c4timer", "35"),
        ("mp_friendlyfire", "1"),
    ] {
        run(&mut h, name, &[value]);
        assert_eq!(h.console.value(name), Some(value));
    }
    let s = cs(&h.host.world).settings;
    assert_eq!((s.round_time, s.freeze_time, s.buy_time, s.max_rounds), (3.0, 7.0, 30.0, 24.0));
    assert_eq!((s.start_money, s.c4_timer), (4000.0, 35.0));
    let o = h.host.world.rules().unwrap().options;
    assert_eq!((o.preround_time, o.win_limit), (7.0, 13.0));
    assert!(h.host.world.options.friendly_fire);
}

#[test]
fn bots_are_added_to_a_team_and_kicked() {
    let mut h = host(LISTEN, 0);
    run(&mut h, "bot_add_ct", &[]);
    run(&mut h, "bot_add_ct", &[]);
    run(&mut h, "bot_add_t", &["hard"]);
    assert_eq!((bots_of(&h, CS_TEAM_CT), bots_of(&h, CS_TEAM_T)), (2, 1));
    run(&mut h, "bot_kick", &["ct"]);
    assert_eq!(h.host.bots().len(), 1);
    run(&mut h, "bot_kick", &[]);
    assert_eq!(h.host.bots().len(), 0);
}

#[test]
fn a_player_buys_and_drops() {
    let mut h = host(LISTEN, 0);
    run(&mut h, "buy", &["vest"]);
    assert_eq!((me(&h).armor, me(&h).money), (100.0, 150.0));
    let id = h.host.entity_of(1).unwrap();
    cs_player_mut(&mut h.host.world, id).unwrap().money = 3000.0;
    run(&mut h, "buy", &["ak47"]);
    assert_eq!(holds(&h).as_deref(), Some("weapon_ak47"));
    run(&mut h, "drop", &[]);
    assert_eq!(holds(&h), None);
    assert_eq!(h.host.world.find_by_classname("cs_dropped_weapon").len(), 1);
}

#[test]
fn cheats_need_sv_cheats() {
    let mut h = host(LISTEN, 0);
    run(&mut h, "give", &["weapon_awp"]);
    assert_eq!(holds(&h), None);
    run(&mut h, "sv_cheats", &["1"]);
    run(&mut h, "give", &["weapon_awp"]);
    assert_eq!(holds(&h).as_deref(), Some("weapon_awp"));
    run(&mut h, "impulse", &["101"]);
    assert_eq!((me(&h).money, me(&h).armor, me(&h).helmet), (16000.0, 100.0, true));
    run(&mut h, "god", &[]);
    run(&mut h, "noclip", &[]);
    let id = h.host.entity_of(1).unwrap();
    assert_ne!(h.host.world.entity(id).unwrap().flags & FL_GODMODE, 0);
    assert_eq!(me(&h).mv.move_type, MOVETYPE_NOCLIP);
    // They end with it.
    run(&mut h, "sv_cheats", &["0"]);
    assert_eq!(h.host.world.entity(id).unwrap().flags & FL_GODMODE, 0);
    assert_ne!(me(&h).mv.move_type, MOVETYPE_NOCLIP);
}

#[test]
fn a_room_without_an_admin_refuses_the_hosts_commands() {
    let mut h = host(Policy::default(), 0);
    run(&mut h, "bot_add_t", &[]);
    assert!(h.host.bots().is_empty());
    run(&mut h, "sv_cheats", &["1"]);
    assert_eq!(h.console.value("sv_cheats"), Some("0"));
}

#[test]
fn commands_are_limited() {
    let mut h = host(LISTEN, 0);
    h.drain_outgoing();
    for _ in 0..30 {
        run(&mut h, "getpos", &[]);
    }
    let lines = h.host.world.drain_events().len();
    assert_eq!(lines, 20);
}

/// The page's side of an offline match: input in, packets out, read as a client reads them.
#[test]
fn a_player_on_the_wire_sees_the_match() {
    let mut h = host(LISTEN, 4);
    let mut runner = MatchRunner::default();
    let mut strings = ClientStringTable::default();
    let mut frames: BTreeMap<u64, Arc<SnapshotFrame>> = BTreeMap::new();
    let mut mode = String::new();
    let mut entity = 0.0;
    let mut sent = Vec::new();
    let start = h.host.world.entity(h.host.entity_of(1).unwrap()).unwrap().origin;
    for n in 1..=500 {
        let ack_tick = frames.keys().next_back().map_or(0.0, |&t| t as f64);
        sent.push(UserCmd { command_number: n, forward_move: 450.0, ..Default::default() });
        let cmds = sent[sent.len().saturating_sub(4)..].to_vec();
        let packet = encode_input_packet(&InputPacket { ack_tick, interp_ticks: 7.0, cmds }).unwrap();
        h.on_input(1, &packet);
        if n == 50 {
            run(&mut h, "buy", &["vest"]);
        }
        runner.pump(f64::from(n) * TICK_INTERVAL_MS, &mut h, |_, packets| {
            for p in packets {
                if p.reliable {
                    for m in decode_reliable(&p.data, &mut strings).expect("a reliable packet").messages {
                        if let ReliableMessage::Hello(x) = m {
                            (mode, entity) = (x.mode, x.local_entity);
                        }
                    }
                    continue;
                }
                let lookup = |id| strings.get(id).map(str::to_owned);
                let base = |t: f64| frames.get(&(t as u64)).cloned();
                let d = decode_snapshot(&p.data, &base, &lookup).expect("a snapshot");
                frames.insert(d.tick as u64, Arc::new(d.frame));
            }
        });
    }
    assert_eq!(mode, "de");
    assert!(frames.len() > 200, "{}", frames.len());
    let last = frames.values().next_back().unwrap();
    let field = |schema: u32, name: &str| {
        let (_, e) = last
            .states
            .iter()
            .find(|(k, e)| e.schema.id == schema && (schema != NET_CS_PLAYER || **k as f64 == entity))?;
        let at = e.schema.fields.iter().position(|f| f.name == name)?;
        Some(e.values[at].clone())
    };
    assert_eq!(field(NET_CS_PLAYER, "health"), Some(NetValue::Num(100.0)));
    assert_eq!(field(NET_CS_PLAYER, "armor"), Some(NetValue::Num(100.0)));
    assert_eq!(field(NET_CS_RULES, "mode"), Some(NetValue::Str("de".into())));
    assert!(last.states.iter().filter(|(_, e)| e.schema.id == NET_CS_WEAPON).count() >= 2);
    assert!(h.host.last_command_run(1) > 480);
    let at = h.host.world.entity(h.host.entity_of(1).unwrap()).unwrap().origin;
    assert!(at.x > start.x + 100.0, "{at:?}");
}

#[derive(Default)]
struct Log(Vec<String>);

/// Runs ahead, and writes down what it was told.
struct Runners(Rc<RefCell<Log>>);

impl BotDriver for Runners {
    fn added(&mut self, _: &mut World, entity: i32, difficulty: i32) {
        self.0.borrow_mut().0.push(format!("+{entity} {difficulty}"));
    }
    fn left(&mut self, entity: i32) {
        self.0.borrow_mut().0.push(format!("-{entity}"));
    }
    fn new_level(&mut self, _: &mut World) {
        self.0.borrow_mut().0.push("level".into());
    }
    fn think(&mut self, w: &mut World, entity: i32) -> UserCmd {
        UserCmd { view_angles: cs_player(w, entity).unwrap().eye_angles, forward_move: 450.0, ..Default::default() }
    }
}

#[test]
fn a_driver_thinks_for_the_bots() {
    let mut h = host(LISTEN, 2);
    let log = Rc::new(RefCell::new(Log::default()));
    h.host.set_bot_driver(Box::new(Runners(log.clone())));
    let bot = h.host.bots()[0];
    let from = h.host.world.entity(bot).unwrap().origin;
    ticks(&mut h, 66 * 7);
    assert!((h.host.world.entity(bot).unwrap().origin.x - from.x).abs() > 100.0);
    run(&mut h, "bot_add_t", &["expert"]);
    run(&mut h, "bot_kick", &["t"]);
    assert!(log.borrow().0.iter().any(|l| l.starts_with('+') && l.ends_with(" 3")));
    log.borrow_mut().0.clear();
    h.change_level("de_dust2", level());
    let said = log.borrow().0.clone();
    assert!(said.iter().any(|l| l == "level") && said.last().is_some_and(|l| l.starts_with('+')), "{said:?}");
}

#[test]
fn a_match_goes_on_from_a_checkpoint() {
    let mut a = host(LISTEN, 6);
    run(&mut a, "mp_c4timer", &["30"]);
    run(&mut a, "mp_friendlyfire", &["1"]);
    run(&mut a, "buy", &["vest"]);
    ticks(&mut a, 66 * 8);
    run(&mut a, "bot_kill", &["ct"]);
    ticks(&mut a, 20);
    let bytes = a.checkpoint().unwrap();
    assert_eq!(CsMatchHost::checkpoint_options(&bytes).unwrap().map, "de_dust2");
    let mut b = CsMatchHost::restore(&bytes, level(), &weapon_table(), LISTEN).unwrap();
    assert_eq!(b.console.value("mp_c4timer"), Some("30"));
    assert_eq!(b.host.entity_of(1), a.host.entity_of(1));
    for i in 0..1500 {
        for h in [&mut a, &mut b] {
            h.tick();
            h.drain_outgoing();
        }
        if i % 100 == 0 || i == 1499 {
            // Every record of everything in the world.
            let [x, y] = [&mut a, &mut b].map(|h| {
                let frame = capture(&mut h.host.world, 0.0, None, &CapturedFrame::default());
                let own = |c: &CapturedEntity| c.own_values.as_ref().map(|o| o.to_vec());
                frame.list.iter().map(|c| (c.key, c.serial, c.pub_values.to_vec(), own(c))).collect::<Vec<_>>()
            });
            assert_eq!(x, y, "tick {i}");
        }
    }
    // Not onto what is no such match.
    assert!(CsMatchHost::restore(&bytes[..bytes.len() / 2], level(), &weapon_table(), LISTEN).is_err());
}
