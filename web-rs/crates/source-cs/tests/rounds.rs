//! Rounds, money, buying, the bomb and deathmatch, as `rounds.test.ts` and `console.test.ts` have them.

mod support;

use source_cs::constants::*;
use source_cs::economy::loss_bonus;
use source_cs::player::{self, defusing, in_buy_zone};
use source_cs::weapons::c4::live_bomb;
use source_cs::world::{CsMode, bomb_site_at, cs, in_bomb_target};
use source_cs::{console, player::cs_player};
use source_sim::Vec3;
use source_sim::constants::*;
use source_sim::game::damage_info::{DMG_BULLET, DamageInfo};
use source_sim::game::rules::{GR_STATE_PREROUND, GR_STATE_RND_RUNNING, GR_STATE_TEAM_WIN};
use source_sim::game::v::js;
use source_sim::net::event_codec::WireEvent;
use source_sim::types::UserCmd;
use support::*;

const T: i32 = CS_TEAM_T;
const CT: i32 = CS_TEAM_CT;

fn shoot(m: &mut Match, victim: i32, attacker: i32, defindex: i32, damage: f64) -> f64 {
    let info = DamageInfo {
        attacker,
        inflictor: attacker,
        weapon_def_index: defindex,
        damage,
        damage_type: DMG_BULLET,
        ..Default::default()
    };
    m.w.with_rules(|w, rules| w.apply_damage(rules, victim, &info))
}

fn refused(m: &mut Match, id: i32, item: &str, why: &str) {
    let e = m.w.buy(id, item).unwrap_err();
    assert!(e.contains(why), "{item}: {e}");
}

#[test]
fn a_round_from_freeze_to_the_next_with_its_money() {
    let mut m = Match::new(|s| s.buy_time = 3.0);
    let (t0, t1, c0, c1) = (m.join(T), m.join(T), m.join(CT), m.join(CT));
    m.until_state(GR_STATE_PREROUND);
    assert_eq!(m.p(t0).money, 800.0);
    let from = m.origin(t0);
    let forward = UserCmd { forward_move: 450.0, buttons: IN_FORWARD, ..Default::default() };
    m.until_with(30, |_| false, |_| vec![(t0, forward)]);
    assert!(js::hypot(&[m.origin(t0).x - from.x, m.origin(t0).y - from.y]) < 1.0, "frozen");
    let state = m.w.with_rules(|w, rules| player::cannot_attack(w, rules, t0));
    assert!(state);
    m.w.buy(t0, "vest").unwrap();
    assert_eq!((m.p(t0).money, m.p(t0).armor), (150.0, 100.0));
    m.until_state(GR_STATE_RND_RUNNING);
    m.w.buy(t1, "hegrenade").unwrap();
    m.run((3.1 / TICK_INTERVAL).ceil() as usize);
    refused(&mut m, t1, "flashbang", "the buy time has expired");

    m.kill(c0);
    m.kill(c1);
    m.tick(&[]);
    assert_eq!(m.state(), GR_STATE_TEAM_WIN);
    assert_eq!((cs(&m.w).round_winner, cs(&m.w).round_win_reason), (T, CS_WIN_TERRORISTS_WIN));
    assert_eq!(m.w.rules().unwrap().team_scores[T as usize], 1.0);
    assert_eq!((m.p(t0).money, m.p(c0).money), (150.0 + 3250.0, 800.0 + 1400.0));

    m.until_state(GR_STATE_PREROUND);
    assert!(m.w.is_alive(c0) && m.w.is_alive(c1));
    assert_eq!(m.p(t0).armor, 100.0, "survivors keep what they had");
    assert!(m.p(c0).weapons[1].is_some());
    // Four more losses go up the ladder.
    let mut last = m.p(c0).money;
    for want in [1900.0, 2400.0, 2900.0, 3400.0] {
        m.until_state(GR_STATE_RND_RUNNING);
        m.kill(c0);
        m.kill(c1);
        m.tick(&[]);
        assert_eq!(m.p(c0).money - last, want);
        last = m.p(c0).money;
        m.until_state(GR_STATE_PREROUND);
    }
    assert_eq!(cs(&m.w).loss_streak[CT as usize], 5.0);
    assert_eq!((loss_bonus(1.0), loss_bonus(9.0)), (1400.0, 3400.0));
    // A win takes one step off.
    m.until_state(GR_STATE_RND_RUNNING);
    m.kill(t0);
    m.kill(t1);
    m.tick(&[]);
    assert_eq!(cs(&m.w).round_win_reason, CS_WIN_CTS_WIN);
    assert_eq!(cs(&m.w).loss_streak[CT as usize], 4.0);
}

#[test]
fn out_of_time_the_targets_are_saved() {
    let mut m = Match::new(|s| s.round_time = 0.05);
    let (t0, t1, c0) = (m.join(T), m.join(T), m.join(CT));
    m.until_state(GR_STATE_RND_RUNNING);
    m.kill(t1);
    let (m0, m1) = (m.p(t0).money, m.p(t1).money);
    m.until_state(GR_STATE_TEAM_WIN);
    assert_eq!((cs(&m.w).round_winner, cs(&m.w).round_win_reason), (CT, CS_WIN_TARGET_SAVED));
    assert_eq!(m.p(c0).money, 800.0 + 3250.0);
    assert_eq!(m.p(t0).money, m0, "alive when the time ran out");
    assert_eq!(m.p(t1).money, m1 + 1400.0);
}

#[test]
fn a_kill_pays_what_the_weapon_says_and_a_teammate_costs() {
    let mut m = Match::new(|s| s.freeze_time = 0.0);
    let (t0, t1, c0, c1) = (m.join(T), m.join(T), m.join(CT), m.join(CT));
    m.until_state(GR_STATE_RND_RUNNING);
    shoot(&mut m, c0, t0, 7, 500.0);
    assert_eq!(m.p(t0).money, 800.0 + 300.0);
    shoot(&mut m, c1, t1, 42, 500.0);
    assert_eq!(m.p(t1).money, 800.0 + 1500.0 + 3250.0);

    let mut m = Match::new(|s| s.freeze_time = 0.0);
    let (t0, t1, _) = (m.join(T), m.join(T), m.join(CT));
    m.until_state(GR_STATE_RND_RUNNING);
    assert_eq!(shoot(&mut m, t1, t0, 7, 50.0), 0.0, "friendly fire is off by default");
    assert_eq!(m.health(t1), 100.0);
    m.w.options.friendly_fire = true;
    shoot(&mut m, t1, t0, 7, 1000.0);
    assert!(!m.w.is_alive(t1));
    assert_eq!(m.p(t0).money, 800.0 - 300.0);
}

#[test]
fn halftime_changes_sides_and_the_match_ends() {
    let mut m = Match::new(|s| s.max_rounds = 4.0);
    let (a, b) = (m.join(T), m.join(CT));
    let team = |m: &Match, id: i32| m.w.entity(id).unwrap().team;
    let score = |m: &Match, t: i32| m.w.rules().unwrap().team_scores[t as usize];
    for _ in 0..2 {
        m.until_state(GR_STATE_RND_RUNNING);
        m.kill(b);
        m.tick(&[]);
        m.until_state(GR_STATE_PREROUND);
    }
    assert_eq!((team(&m, a), team(&m, b)), (CT, T));
    assert_eq!(m.p(a).money, 800.0);
    assert_eq!((score(&m, CT), score(&m, T)), (2.0, 0.0));
    assert!(cs(&m.w).halftime_done);
    m.until_state(GR_STATE_RND_RUNNING);
    m.kill(b);
    m.tick(&[]);
    assert!(m.w.rules().unwrap().game_over);
    m.until_state(GR_STATE_PREROUND);
    assert_eq!(score(&m, T) + score(&m, CT), 0.0);
    assert_eq!(m.p(a).money, 800.0);
}

#[test]
fn a_buy_is_checked_for_zone_time_team_money_and_room() {
    let mut m = Match::new(|s| s.freeze_time = 10.0);
    let (t, ct) = (m.join(T), m.join(CT));
    m.until_state(GR_STATE_PREROUND);
    assert!(in_buy_zone(&m.w, t));
    refused(&mut m, t, "m4a1", "not available to your team");
    refused(&mut m, t, "ak47", "insufficient funds");
    refused(&mut m, t, "defuser", "only Counter-Terrorists");
    refused(&mut m, t, "nonsense", "unknown item");
    m.p_mut(t).money = 16000.0;
    m.w.buy(t, "ak47").unwrap();
    assert_eq!(m.p(t).weapons[0].as_ref().unwrap().classname(), "weapon_ak47");
    refused(&mut m, t, "ak47", "already have");
    m.w.buy(t, "vesthelm").unwrap();
    refused(&mut m, t, "vest", "already have armor");
    m.w.buy(t, "flashbang").unwrap();
    m.w.buy(t, "flashbang").unwrap();
    refused(&mut m, t, "flashbang", "cannot carry");
    m.w.buy(t, "hegrenade").unwrap();
    m.w.buy(t, "molotov").unwrap();
    refused(&mut m, t, "smokegrenade", "cannot carry");
    m.p_mut(ct).money = 5000.0;
    m.w.buy(ct, "incgrenade").unwrap();
    m.w.buy(ct, "defuser").unwrap();
    assert!(m.p(ct).defuser);
    refused(&mut m, ct, "defuser", "already have");
    m.w.teleport_entity(ct, Vec3::new(0.0, 0.0, 100.0), None, None);
    refused(&mut m, ct, "vest", "not in a buy zone");
}

#[test]
fn the_assault_suit_costs_what_is_missing() {
    let mut m = Match::new(|s| s.freeze_time = 10.0);
    let (t, _) = (m.join(T), m.join(CT));
    m.until_state(GR_STATE_PREROUND);
    m.p_mut(t).money = 5000.0;
    m.w.buy(t, "vesthelm").unwrap();
    assert_eq!(m.p(t).money, 4000.0);
    m.p_mut(t).helmet = false;
    m.w.buy(t, "vesthelm").unwrap();
    assert_eq!(m.p(t).money, 3650.0);
    m.p_mut(t).armor = 40.0;
    m.w.buy(t, "vesthelm").unwrap();
    assert_eq!((m.p(t).money, m.p(t).armor, m.p(t).helmet), (3000.0, 100.0, true));
}

#[test]
fn who_comes_late_gets_the_start_money_once() {
    let mut m = Match::new(|s| s.freeze_time = 10.0);
    let (_, _) = (m.join(T), m.join(CT));
    m.until_state(GR_STATE_PREROUND);
    let late = m.w.add_player("late", false).unwrap();
    assert_eq!(m.p(late).money, 0.0);
    m.w.request_team(late, CT);
    assert_eq!(m.p(late).money, 800.0);
    m.p_mut(late).money = 100.0;
    m.w.request_team(late, T);
    assert_eq!(m.p(late).money, 100.0);
}

// ── The bomb ─────────────────────────────────────────────────────────────

fn plant() -> UserCmd {
    UserCmd { buttons: IN_ATTACK, weapon_select: 5, view_angles: Vec3::new(60.0, 0.0, 0.0), ..Default::default() }
}

fn bomb_round(settings: impl Fn(&mut source_cs::rules::CsSettings)) -> (Match, i32, i32) {
    let mut m = Match::new(|s| {
        s.freeze_time = 0.0;
        settings(s);
    });
    let (t, ct) = (m.join(T), m.join(CT));
    m.until_state(GR_STATE_RND_RUNNING);
    m.until(10, |m| m.p(t).has_c4()).expect("the Terrorist gets the bomb");
    (m, t, ct)
}

fn is_planted(m: &Match) -> bool {
    cs(&m.w).planted.is_some()
}

fn planted(settings: impl Fn(&mut source_cs::rules::CsSettings)) -> (Match, i32, i32) {
    let (mut m, t, ct) = bomb_round(settings);
    m.w.teleport_entity(t, SITE_A, None, Some(Vec3::ZERO));
    m.until_with(66 * 6, is_planted, |_| vec![(t, plant())]).expect("it is planted");
    (m, t, ct)
}

fn bomb_origin(m: &Match) -> Vec3 {
    m.origin(live_bomb(&m.w).unwrap().entity.id)
}

#[test]
fn the_bomb_is_planted_on_a_site_by_holding_still() {
    let (mut m, t, _) = bomb_round(|_| {});
    m.until_with((4.0 / TICK_INTERVAL) as usize, |_| false, |_| vec![(t, plant())]);
    assert!(!is_planted(&m), "not outside a bomb target");
    m.w.teleport_entity(t, SITE_A, None, Some(Vec3::ZERO));
    assert!(in_bomb_target(&m.w, t));
    m.until_with(170, |_| false, |_| vec![(t, plant())]);
    assert!(m.p(t).planting());
    m.tick(&[(t, UserCmd { forward_move: 450.0, ..plant() })]);
    assert!(!m.p(t).planting(), "moving lets go");
    m.until_with(132, |m| m.p(t).planting(), |_| vec![(t, plant())]).unwrap();
    let start = m.w.curtime;
    m.until_with(66 * 6, is_planted, |_| vec![(t, plant())]).unwrap();
    assert!((m.w.curtime - start - C4_ARM_TIME).abs() < 2.0 * TICK_INTERVAL);
    assert!(!m.p(t).has_c4());
    assert_eq!(m.p(t).money, 800.0 + 300.0);
    assert_eq!(bomb_site_at(&m.w, bomb_origin(&m)), "A");
}

fn defuse(m: &Match, ct: i32) -> UserCmd {
    let (eye, c4) = (player::eye_position(&m.w, ct), bomb_origin(m));
    let deg = 180.0 / std::f64::consts::PI;
    let pitch = js::atan2(eye.z - c4.z, js::hypot(&[c4.x - eye.x, c4.y - eye.y])) * deg;
    let yaw = js::atan2(c4.y - eye.y, c4.x - eye.x) * deg;
    UserCmd { buttons: IN_USE, view_angles: Vec3::new(pitch, yaw, 0.0), ..Default::default() }
}

#[test]
fn a_defuse_takes_ten_seconds_and_five_with_a_kit() {
    for (kit, seconds) in [(false, 10.0), (true, 5.0)] {
        let (mut m, _, ct) = planted(|_| {});
        m.p_mut(ct).defuser = kit;
        let c4 = bomb_origin(&m);
        m.w.teleport_entity(ct, Vec3::new(c4.x + 30.0, c4.y, 0.03125), None, Some(Vec3::ZERO));
        m.until_with(66, |_| false, |m| vec![(ct, defuse(m, ct))]);
        assert!(defusing(&m.w, ct));
        m.until_with(2, |_| false, |m| vec![(ct, UserCmd { buttons: 0, ..defuse(m, ct) })]);
        assert!(!defusing(&m.w, ct), "letting go stops it");
        let start = m.w.curtime;
        let done = |m: &Match| live_bomb(&m.w).is_some_and(|b| b.defused);
        m.until_with(66 * 12, done, |m| vec![(ct, defuse(m, ct))]).expect("it is defused");
        assert!((m.w.curtime - start - seconds).abs() < 0.05);
        assert_eq!(cs(&m.w).round_win_reason, CS_WIN_BOMB_DEFUSED);
        assert_eq!(m.p(ct).money, 800.0 + 300.0 + 3500.0);
    }
}

#[test]
fn it_goes_off_and_the_terrorists_win() {
    let (mut m, _, ct) = planted(|s| s.c4_timer = 10.0);
    let c4 = bomb_origin(&m);
    m.w.teleport_entity(ct, Vec3::new(c4.x + 200.0, c4.y, 0.03125), None, None);
    let ticks = m.until(66 * 12, |m| live_bomb(&m.w).is_some_and(|b| b.exploded)).unwrap();
    assert!(ticks as f64 * TICK_INTERVAL > 9.5);
    assert_eq!(cs(&m.w).round_win_reason, CS_WIN_TARGET_BOMBED);
    assert!(!m.w.is_alive(ct));
}

#[test]
fn with_the_bomb_down_the_round_goes_on_without_terrorists() {
    let (mut m, t, _) = planted(|s| s.c4_timer = 10.0);
    m.kill(t);
    m.tick(&[]);
    assert_eq!(m.state(), GR_STATE_RND_RUNNING);
    assert!(live_bomb(&m.w).is_some());
}

#[test]
fn the_bombs_pickups_are_for_the_terrorists() {
    let e = WireEvent::new("cs_bomb").with("kind", "pickup").with("team", T);
    assert!(e.visible_to(1, T) && !e.visible_to(2, CT));
}

// ── Deathmatch ───────────────────────────────────────────────────────────

#[test]
fn deathmatch_brings_you_back_protected_until_you_fire() {
    let mut m = Match::with(CsMode::Dm, Vec::new(), |_| {});
    let (p, other) = (m.join(T), m.join(CT));
    m.until_state(GR_STATE_RND_RUNNING);
    assert!((cs(&m.w).match_ends_at - m.w.curtime - 600.0).abs() < 0.5);
    assert_eq!(m.p(p).weapons[0].as_ref().unwrap().classname(), "weapon_ak47");
    assert_eq!(m.p(p).armor, 100.0);
    m.kill(p);
    let ticks = m.until(66 * 5, |m| m.w.is_alive(p)).unwrap() as f64;
    assert!((1.8..2.3).contains(&(ticks * TICK_INTERVAL)));
    m.p_mut(p).armor = 0.0;
    assert_eq!(shoot(&mut m, p, other, -1, 50.0), 0.0);
    m.p_mut(p).on_fired_weapon();
    assert_eq!(shoot(&mut m, p, other, -1, 50.0), 50.0);
    m.w.buy(p, "awp").unwrap();
    assert_eq!(m.p(p).money, 800.0, "everything is free");
}

// ── The console ──────────────────────────────────────────────────────────

#[test]
fn cvars_reach_the_rules() {
    let mut m = Match::new(|_| {});
    for (name, value) in [("mp_freezetime", "7"), ("mp_maxrounds", "24"), ("mp_c4timer", "35"), ("mp_roundtime", "3")] {
        assert!(console::set_cvar(&mut m.w, name, value));
        assert_eq!(console::cvar(&m.w, name).as_deref(), Some(value));
    }
    let o = m.w.rules().unwrap().options;
    assert_eq!((o.preround_time, o.win_limit), (7.0, 13.0));
    assert!(!console::set_cvar(&mut m.w, "sv_cheats", "1"), "the shared console's");
}

#[test]
fn commands_buy_drop_give_and_fill() {
    let mut m = Match::new(|s| s.freeze_time = 5.0);
    let p = m.join(T);
    m.until_state(GR_STATE_PREROUND);
    m.p_mut(p).money = 3000.0;
    console::run(&mut m.w, p, "buy", &["ak47"]);
    assert!(m.p(p).weapons[0].is_some());
    console::run(&mut m.w, p, "drop", &[]);
    assert!(m.p(p).weapons[0].is_none());
    assert_eq!(m.w.find_by_classname("cs_dropped_weapon").len(), 1);
    console::run(&mut m.w, p, "give", &["weapon_awp"]);
    assert_eq!(m.p(p).weapons[0].as_ref().unwrap().classname(), "weapon_awp");
    console::run(&mut m.w, p, "impulse", &["101"]);
    let me = cs_player(&m.w, p).unwrap();
    assert_eq!((me.money, me.armor, me.helmet), (16000.0, 100.0, true));
    console::run(&mut m.w, p, "god", &[]);
    assert_ne!(m.w.entity(p).unwrap().flags & FL_GODMODE, 0);
}
