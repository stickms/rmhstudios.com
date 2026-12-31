//! `console-server.test.ts`: the permission cases, and the main effects.

use super::*;
use source_server::host::{MatchCommand, MatchHost, MatchOptions, PlayerInfo};
use source_server::level::load_bsp;
use source_sim::net::lobby::Arg;

const LISTEN: Policy = Policy { listen: true, owner: Some(1) };
const DEDICATED: Policy = Policy { listen: false, owner: None };

fn game(policy: Policy, max: usize) -> (Tf2MatchHost, ServerConsole) {
    let level = load_bsp(&crate::map::bsp(), |_| None).expect("the test map");
    let options = MatchOptions { max_players: max, auto_team: true, auto_class: true, ..MatchOptions::default() };
    let host = Tf2MatchHost::new(options, level);
    let console = ServerConsole::new(&host, policy);
    (host, console)
}

/// Adds a human and runs the match until they are alive.
fn spawn(host: &mut Tf2MatchHost, id: i32) -> i32 {
    host.add_player(id, PlayerInfo { name: format!("P{id}"), spectate: false });
    host.on_command(id, MatchCommand::Class("soldier".into()));
    let me = host.entity_of(id).unwrap();
    for _ in 0..2000 {
        if host.world.is_alive(me) {
            break;
        }
        host.tick();
    }
    assert!(host.world.is_alive(me));
    host.drain_outgoing();
    host.world.drain_events();
    me
}

fn send(host: &mut Tf2MatchHost, console: &mut ServerConsole, id: i32, line: &str) -> (bool, Vec<String>) {
    let mut words = line.split(' ');
    let command = words.next().unwrap().to_owned();
    let cmd = ExtraCommand { command, args: words.map(|w| Arg::Str(w.into())).collect() };
    host.world.drain_events();
    let taken = console.handle(host, id, &cmd);
    let said = host.world.events.iter().filter_map(|e| match e {
        SimEvent::Console(c) => Some(c.text.clone()),
        _ => None,
    });
    (taken, said.collect())
}

fn said(host: &mut Tf2MatchHost, console: &mut ServerConsole, id: i32, line: &str) -> String {
    send(host, console, id, line).1.join("\n")
}

/// Time passes so that the rate limit is not in the way.
fn rest(host: &mut Tf2MatchHost) {
    host.world.curtime += 10.0;
}

/// Every command and variable of TF2 that needs more than being there.
fn guarded() -> Vec<(&'static str, Access)> {
    let commands = server::COMMANDS.iter().filter(|c| c.games.contains(&Game::Tf2));
    let cvars = server::CVARS.iter().filter(|c| c.games.contains(&Game::Tf2) && !LACKING.contains(&c.name));
    let all = commands.map(|c| (c.name, c.access)).chain(cvars.map(|c| (c.name, c.access)));
    all.filter(|(_, a)| *a != Access::Player).collect()
}

#[test]
fn a_dedicated_room_locks_cheats_and_host_commands() {
    let (mut host, mut console) = game(DEDICATED, 12);
    let me = spawn(&mut host, 1);
    let (console, host) = (&mut console, &mut host);
    assert_eq!(said(host, console, 1, "sv_cheats 1"), "sv_cheats is locked to 0 on dedicated servers.");
    let cheat = "Can't use cheat command noclip in multiplayer, unless the server has sv_cheats set to 1.";
    assert_eq!(said(host, console, 1, "noclip"), cheat);
    assert_ne!(host.world.tf_player(me).unwrap().mv.move_type, MOVETYPE_NOCLIP);
    assert!(said(host, console, 1, "tf_bot_add 3").contains("dedicated servers have none"));
    assert!(said(host, console, 1, "mp_timelimit 5").contains("Can't change"));
    assert!(said(host, console, 1, "status").starts_with("hostname:"));
    assert!(said(host, console, 1, "getpos").starts_with("setpos "));
    // A checkpoint cannot bring cheats to a dedicated room.
    let mut state = console.state();
    state.values.push(("sv_cheats".into(), "1".into()));
    console.set_state(state);
    assert!(!console.cheats());
    assert!(said(host, console, 1, "noclip").starts_with("Can't use cheat"));
}

#[test]
fn a_dedicated_rooms_owner_sets_the_match_but_never_cheats() {
    let (mut host, mut console) = game(Policy { listen: false, owner: Some(1) }, 12);
    spawn(&mut host, 1);
    send(&mut host, &mut console, 1, "mp_timelimit 5");
    assert_eq!(console.value("mp_timelimit"), Some("5"));
    assert!(said(&mut host, &mut console, 1, "sv_cheats 1").contains("locked to 0"));
    assert!(said(&mut host, &mut console, 1, "host_timescale 2").contains("Can't use cheat cvar"));
    assert_eq!(console.timescale(), 1.0);
}

#[test]
fn nobody_but_the_host_and_nothing_without_cheats() {
    for policy in [DEDICATED, LISTEN] {
        let (mut host, mut console) = game(policy, 12);
        spawn(&mut host, 1);
        let guest = spawn(&mut host, 2);
        let values = console.values.clone();
        for (name, access) in guarded() {
            rest(&mut host);
            let line = if access == Access::Host { format!("{name} 1") } else { format!("{name} 101 1") };
            let reply = said(&mut host, &mut console, 2, &line);
            let refused = ["only the", "Can't", "locked to 0"].iter().any(|w| reply.contains(w));
            assert!(refused, "{name}: {reply}");
        }
        assert_eq!(console.values, values);
        assert_eq!(host.bots().len(), 0);
        assert!(console.restart_at.is_none() && host.world.queue.is_empty());
        assert_ne!(host.world.tf_player(guest).unwrap().mv.move_type, MOVETYPE_NOCLIP);
    }
}

#[test]
fn a_listen_servers_host_administers_it() {
    let (mut host, mut console) = game(LISTEN, 12);
    spawn(&mut host, 1);
    let guest = spawn(&mut host, 2);
    let (console, host) = (&mut console, &mut host);
    assert!(said(host, console, 2, "sv_cheats 1").contains("only the listen server's host"));
    assert!(said(host, console, 1, "sv_cheats 1").contains("Server cvar 'sv_cheats' changed to 1"));
    assert!(
        host.world
            .events
            .iter()
            .any(|e| matches!(e, SimEvent::Cvar { name, value } if name == "sv_cheats" && value == "1"))
    );
    assert_eq!(said(host, console, 2, "noclip"), "noclip ON");
    assert!(said(host, console, 2, "tf_bot_add 1").contains("only the listen server's host"));
    send(host, console, 2, "notarget");
    send(host, console, 1, "host_timescale 25");
    assert_eq!(console.timescale(), 10.0);
    send(host, console, 1, "sv_cheats 0");
    assert_eq!(host.world.tf_player(guest).unwrap().mv.move_type, MOVETYPE_WALK);
    assert_eq!(host.world.entity(guest).unwrap().flags & FL_NOTARGET, 0);
    assert_eq!((console.value("host_timescale"), console.timescale()), (Some("1"), 1.0));
}

#[test]
fn the_owner_can_move_and_a_joiner_learns_and_a_flood_is_cut() {
    let (mut host, mut console) = game(LISTEN, 12);
    spawn(&mut host, 1);
    let two = spawn(&mut host, 2);
    send(&mut host, &mut console, 1, "sv_cheats 1");
    console.set_owner(Some(2));
    assert!(said(&mut host, &mut console, 1, "mp_winlimit 3").contains("only the"));
    host.world.drain_events();
    console.joined(&mut host.world, two);
    assert!(host.world.events.iter().any(|e| matches!(e, SimEvent::Other(w) if w.kind == "cvar")));
    rest(&mut host);
    host.world.drain_events();
    let cmd = ExtraCommand { command: "getpos".into(), args: Vec::new() };
    for _ in 0..100 {
        assert!(console.handle(&mut host, 1, &cmd));
    }
    assert_eq!(host.world.events.len() as f64, RATE_BURST);
}

#[test]
fn cheats_and_bots_do_what_they_say() {
    let (mut host, mut console) = game(LISTEN, 4);
    let me = spawn(&mut host, 1);
    let (console, host) = (&mut console, &mut host);
    send(host, console, 1, "sv_cheats 1");
    assert!(said(host, console, 1, "god").contains("no effect in TF2 multiplayer"));
    assert_eq!(said(host, console, 1, "buddha"), "Buddha Mode on...");
    send(host, console, 1, "setpos 100 -50 64");
    assert_eq!(host.world.entity(me).unwrap().origin, Vec3::new(100.0, -50.0, 64.0));
    assert!(said(host, console, 1, "setpos abc 1").contains("must be a number"));
    assert!(said(host, console, 1, "setpos 99999 1").contains("between"));
    assert_eq!(said(host, console, 1, "give item_healthkit_full"), "");
    assert_eq!(host.world.find_by_classname("item_healthkit_full").len(), 1);
    assert_eq!(said(host, console, 1, "give tf_weapon_shotgun_soldier"), "give: tf_weapon_shotgun_soldier");
    assert!(said(host, console, 1, "give point_servercommand").contains("not a pickup"));
    rest(host);
    assert_eq!(said(host, console, 1, "tf_bot_add 10 heavy blue"), "Added 3 bots (heavy)");
    assert_eq!(console.value("tf_bot_quota"), Some("3"));
    assert_eq!(console.fixed_classes().len(), 3);
    for &bot in console.fixed_classes().keys() {
        assert_eq!(host.world.tf_player(bot).unwrap().desired_class, class_index("heavy"));
    }
    assert!(said(host, console, 1, "tf_bot_add 1").contains("the server is full"));
    assert_eq!(said(host, console, 1, "tf_bot_kick all"), "Kicked 3 bots");
    assert!(said(host, console, 1, "tf_bot_kick nobody").contains("no bot matches"));
    // The simulation has one gravity for players.
    assert!(!send(host, console, 1, "sv_gravity 200").0);
}
