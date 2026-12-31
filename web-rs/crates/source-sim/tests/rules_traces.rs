//! The round rules, conditions, max speed and knockback against the TypeScript's (`traces/rules.ts`).

mod support;

use serde_json::Value;
use source_sim::Vec3;
use source_sim::game::conditions::*;
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::damage_push::*;
use source_sim::game::movement::{MaxSpeedInput, TeamWin, calculate_max_speed, tf_fall_damage};
use source_sim::game::rules::*;
use std::sync::Arc;
use support::*;

fn b(x: bool) -> f64 {
    f64::from(u8::from(x))
}

struct World {
    curtime: f64,
    players: Vec<Option<(RulesPlayer, bool)>>,
    log: Vec<f64>,
}

impl RulesWorld for World {
    fn curtime(&self) -> f64 {
        self.curtime
    }
    fn players(&self) -> Vec<RulesPlayer> {
        self.players.iter().flatten().map(|p| p.0).collect()
    }
    fn player(&self, id: i32) -> Option<RulesPlayer> {
        self.players.get(id as usize)?.map(|p| p.0)
    }
    fn set_life_state(&mut self, id: i32, state: i32) {
        if let Some(p) = &mut self.players[id as usize] {
            p.0.life_state = state;
        }
    }
    fn spawn_player(&mut self, _: &mut GameRules, id: i32) -> bool {
        self.log.extend([4.0, f64::from(id)]);
        let Some((p, ok)) = &mut self.players[id as usize] else { return false };
        if !*ok {
            return false;
        }
        p.life_state = LIFE_ALIVE;
        if p.desired_class != 0 {
            p.player_class = p.desired_class;
        }
        true
    }
    fn clean_up_map(&mut self, _: &mut GameRules) {
        self.log.push(2.0);
    }
    fn input_all(&mut self, _: &mut GameRules, name: &str) {
        // A name that starts with U+0001 is a number the mode logged.
        match name.strip_prefix('\u{1}') {
            Some(v) => self.log.push(v.parse().unwrap()),
            None => self.log.extend([3.0, hash_string(name)]),
        }
    }
    fn round_event(&mut self, e: RoundEvent) {
        let (kind, state, team, reason, full) = match e {
            RoundEvent::State { state } => ("state", state, -1, -1, -1),
            RoundEvent::Start { state, full_round } => ("start", state, -1, -1, i32::from(full_round)),
            RoundEvent::Active { state } => ("active", state, -1, -1, -1),
            RoundEvent::GameOver { state } => ("game_over", state, -1, -1, -1),
            RoundEvent::Win { state, team, reason, full_round } => ("win", state, team, reason, i32::from(full_round)),
            RoundEvent::Stalemate { state, reason } => ("stalemate", state, -1, reason, -1),
            RoundEvent::SetupFinished { state } => ("setup_finished", state, -1, -1, -1),
            RoundEvent::Overtime { state } => ("overtime", state, -1, -1, -1),
        };
        let f = f64::from;
        self.log.extend([1.0, hash_string(kind), f(state), f(team), f(reason), f(full)]);
    }
}

/// The mode of the recording. Its log goes through the world, which the hooks are given.
struct Mode;

fn note(rules: &mut GameRules, world: &mut dyn RulesWorld, log: &mut Vec<f64>) {
    // The hooks only get the trait, so they log through an input the test's world records as a number.
    for v in log.drain(..) {
        world.input_all(rules, &format!("\u{1}{v}"));
    }
}

impl GameMode for Mode {
    fn name(&self) -> &str {
        "test"
    }
    fn on_round_start(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        note(rules, world, &mut vec![10.0]);
    }
    fn on_round_active(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let state = f64::from(rules.state);
        note(rules, world, &mut vec![11.0, state]);
    }
    fn think(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let k = (world.curtime() * 1000.0).floor() as i64 % 977;
        if k < 3 && rules.state == GR_STATE_RND_RUNNING {
            rules.set_winning_team(world, 2 + (k % 2) as i32, 1 + (k % 4) as i32, k != 1, false);
        } else if k == 5 && rules.state == GR_STATE_RND_RUNNING {
            rules.set_stalemate(world, 5, true);
        }
    }
    fn on_round_win(&self, rules: &mut GameRules, world: &mut dyn RulesWorld, team: i32, reason: i32) {
        let state = f64::from(rules.state);
        note(rules, world, &mut vec![12.0, f64::from(team), f64::from(reason), state]);
    }
    fn allows_respawn(&self, _: &GameRules, p: &RulesPlayer) -> bool {
        p.id != 3
    }
    fn respawn_wave_time(&self, _: &GameRules, team: i32) -> Option<f64> {
        (team == 2).then_some(7.0)
    }
    fn force_map_reset_next_round(&self, rules: &GameRules) -> Option<bool> {
        (rules.rounds_played % 3.0 == 2.0).then_some(false)
    }
}

#[test]
fn the_round_rules() {
    let data = fixture("rules");
    for (run, sc) in list(&data["rules"]).iter().enumerate() {
        let o = &sc["options"];
        let n = |k: &str| num(&o[k]);
        let flag = |k: &str| o[k].as_bool().unwrap();
        let mut rules = GameRules::new(RulesOptions {
            respawn_wave_time: n("respawnWaveTime"),
            bonus_round_time: n("bonusRoundTime"),
            preround_time: n("preroundTime"),
            waiting_for_players_time: n("waitingForPlayersTime"),
            time_limit: n("timeLimit"),
            win_limit: n("winLimit"),
            max_rounds: n("maxRounds"),
            stalemate_enable: flag("stalemateEnable"),
            disable_respawn_times: flag("disableRespawnTimes"),
            instant_respawn: flag("instantRespawn"),
            loop_forever: flag("loopForever"),
        });
        if sc["mode"].as_bool().unwrap() {
            rules.mode = Some(Arc::new(Mode));
        }
        let mut world = World { curtime: 0.0, players: vec![None; 33], log: Vec::new() };
        let mut ops = list(&sc["ops"]).iter().map(nums).peekable();
        for (t, want) in list(&sc["hashes"]).iter().enumerate() {
            world.curtime = t as f64 * 0.1;
            while let Some(op) = ops.next_if(|op| op[0] as usize == t) {
                let (kind, a, x, y) = (op[1] as i32, op[2] as i32, op[3], op[4]);
                let id = a as usize;
                match kind {
                    0 => {
                        let p = RulesPlayer {
                            id: a,
                            life_state: LIFE_DEAD,
                            respawn_time_override: -1.0,
                            ..Default::default()
                        };
                        world.players[id] = Some((p, true));
                    }
                    1 => world.players[id] = None,
                    2..=4 => {
                        let now = world.curtime;
                        if let Some((p, ok)) = &mut world.players[id] {
                            if kind == 2 {
                                p.team = x as i32;
                                p.desired_class = y as i32;
                            } else if kind == 3 {
                                p.life_state = x as i32;
                                p.death_time = now;
                                p.respawn_time_override = y;
                            } else {
                                *ok = x != 0.0;
                            }
                        }
                    }
                    5 => rules.set_winning_team(&mut world, a, x as i32, y != 0.0, false),
                    6 => rules.set_stalemate(&mut world, a, true),
                    7 => rules.set_setup(&mut world, a != 0),
                    8 => rules.set_overtime(&mut world, a != 0),
                    9 => rules.set_team_respawn_wave_time(a, x),
                    _ => rules.add_team_score(a, x),
                }
            }
            rules.think(&mut world);
            let mut h = std::mem::take(&mut world.log);
            h.extend([f64::from(rules.state), rules.state_entered_at, rules.state_transition_time]);
            h.extend([
                f64::from(rules.winning_team),
                f64::from(rules.win_reason),
                rules.rounds_played,
                rules.round_start_time,
            ]);
            h.extend(rules.team_scores);
            h.extend(rules.next_respawn_wave);
            h.extend([b(rules.force_map_reset), b(rules.score_added), rules.map_start_time]);
            h.extend([b(rules.in_setup), b(rules.in_overtime), b(rules.game_over)]);
            for p in world.players() {
                h.extend([
                    f64::from(p.id),
                    f64::from(p.life_state),
                    rules.next_respawn_time(&world, &p),
                    rules.min_time_when_player_may_spawn(&world, &p),
                    b(rules.is_ready_to_spawn(&world, &p)),
                    b(rules.can_spawn_instantly(&p)),
                ]);
            }
            assert_eq!(f64::from(hash(&h)), num(want), "run {run} tick {t}: {h:?}");
        }
    }
}

#[test]
fn conditions() {
    let data = fixture("rules");
    let mut c = Conditions::default();
    let sc = &data["conditions"];
    for (i, (op, want)) in list(&sc["ops"]).iter().zip(list(&sc["hashes"])).enumerate() {
        let op = nums(op);
        let (cond, d, prov) = (op[1] as usize, op[2], op[3] as i32);
        let changes: Vec<CondChange> = match op[0] as i32 {
            0 => c.add(cond, d, prov).into_iter().collect(),
            1 => c.remove(cond).into_iter().collect(),
            2 => {
                c.set_duration(cond, d);
                Vec::new()
            }
            3 => c.think(0.015),
            _ => c.clear(),
        };
        let mut h: Vec<f64> = changes
            .iter()
            .flat_map(|ch| match *ch {
                CondChange::Added { cond, provider } => [1.0, cond as f64, f64::from(provider)],
                CondChange::Removed { cond, provider } => [2.0, cond as f64, f64::from(provider)],
            })
            .collect();
        h.extend(c.bits.iter().map(|&w| f64::from(w)));
        h.extend([c.duration(cond), f64::from(c.get_provider(cond)), b(c.crit_boosted()), b(c.invulnerable())]);
        assert_eq!(f64::from(hash(&h)), num(want), "op {i}");
    }
}

#[test]
fn max_speed_and_fall_damage() {
    let data = fixture("rules");
    for case in list(&data["speeds"]) {
        let v = &case["input"];
        let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        let n = |k: &str| v.get(k).and_then(Value::as_f64);
        let input = MaxSpeedInput {
            class_index: n("classIndex").unwrap() as i32,
            is_observer: flag("isObserver"),
            observer_roaming: flag("observerRoaming"),
            cannot_move: v.get("canMove").and_then(Value::as_bool) == Some(false),
            disguise_class: n("disguiseClass").unwrap_or(0.0) as i32,
            stealthed: flag("stealthed"),
            aiming: flag("aiming"),
            aiming_with_bow: flag("aimingWithBow"),
            aiming_speed_mult: n("aimingSpeedMult"),
            speed_boost: flag("speedBoost"),
            team_win: match v.get("teamWin").and_then(Value::as_str) {
                Some("winner") => TeamWin::Winner,
                Some("loser") => TeamWin::Loser,
                _ => TeamWin::None,
            },
            weapon_speed_mod: n("weaponSpeedMod"),
            sword_speed_mod: n("swordSpeedMod"),
            shield_charging: flag("shieldCharging"),
            carrying_object: flag("carryingObject"),
            loser_stunned: flag("loserStunned"),
            stun_by_trigger: flag("stunByTrigger"),
            move_speed_mult: n("moveSpeedMult"),
            heal_target_max_speed: n("healTargetMaxSpeed"),
            active_weapon_speed_mult: n("activeWeaponSpeedMult"),
            heavy_energy_buff: flag("heavyEnergyBuff"),
            baby_face_hype: n("babyFaceHype"),
        };
        assert_eq!(calculate_max_speed(&input), num(&case["speed"]), "{v}");
        let args = nums(&case["args"]);
        assert_eq!(tf_fall_damage(num(&case["fall"]), args[0], args[1]), num(&case["damage"]));
    }
}

#[test]
fn knockback() {
    let data = fixture("rules");
    for (i, case) in list(&data["pushes"]).iter().enumerate() {
        let flag = |k: &str| case[k].as_bool().unwrap();
        let n = |k: &str| num(&case[k]);
        let mut cond = Conditions::default();
        if flag("hidden") {
            cond.add(51, PERMANENT_CONDITION, -1);
        }
        let victim = PushVictim {
            id: 1,
            player_class: n("cls") as i32,
            origin: Vec3::ZERO,
            mins: Vec3::new(-24.0, -24.0, 0.0),
            maxs: Vec3::new(24.0, 24.0, if flag("ducked") { 62.0 } else { 82.0 }),
            flags: n("flags") as u32,
            cond: &cond,
            force_reduction: n("reduce"),
        };
        let info = DamageInfo {
            attacker: if flag("self") { 1 } else { 2 },
            inflictor: 7,
            damage: n("damage"),
            damage_for_force: n("force"),
            damage_type: n("type") as u32,
            custom_kill: n("custom") as i32,
            weapon_id: n("weapon") as i32,
            ..DamageInfo::default()
        };
        let dir = nums(&case["dir"]);
        let sentry = case["sentry"].as_array().map(|_| {
            let s = nums(&case["sentry"]);
            Vec3::new(s[0], s[1], s[2])
        });
        // The frozen preround is the caller's check.
        let push = flag("canMove")
            .then(|| push_from_damage(&victim, &info, Vec3::new(dir[0], dir[1], dir[2]), sentry))
            .flatten();
        let got = &case["got"];
        assert_eq!(push.is_some(), got["pushed"].as_bool().unwrap(), "push {i}");
        let p = push.unwrap_or_default();
        let want = nums(&got["force"]);
        assert_eq!([p.force.x, p.force.y, p.force.z], [want[0], want[1], want[2]], "push {i}");
        assert_eq!(p.rocket_jumped, got["rocket"].as_bool().unwrap(), "push {i}");
        assert_eq!(p.reset_air_ducked, got["airReset"].as_bool().unwrap(), "push {i}");
        assert_eq!(p.taken_blast, got["blast"].as_bool().unwrap(), "push {i}");
    }
}
