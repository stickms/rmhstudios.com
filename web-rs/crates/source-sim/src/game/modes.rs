//! `sim/modes/index.ts`: the game modes, plugged into the round rules.

use super::damage_info::DamageInfo;
use super::objectives::{self, ArenaLogic};
use super::rules::*;
use super::world::World;
use crate::constants::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// TFMode and its subclasses, told apart by the name.
pub struct Mode {
    name: &'static str,
    last_overtime: AtomicBool,
}

impl GameMode for Mode {
    fn name(&self) -> &str {
        self.name
    }

    fn kept(&self) -> bool {
        self.last_overtime.load(Ordering::Relaxed)
    }

    fn on_round_start(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        let Some(w) = world.game_world() else { return };
        objectives::restore_original_wave_times(w, rules);
        objectives::setup_control_spawns(w);
        self.last_overtime.store(false, Ordering::Relaxed);
        if self.name == "ctf" && rules.force_map_reset {
            rules.flag_captures = [0.0; 4];
        }
    }

    fn on_round_active(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        if self.name != "arena" {
            return;
        }
        rules.transition(world, GR_STATE_STALEMATE);
        let Some(w) = world.game_world() else { return };
        for id in w.ids() {
            w.with_class::<ArenaLogic, _>(id, |c, w| c.round_start(w, id));
        }
    }

    fn think(&self, rules: &mut GameRules, world: &mut dyn RulesWorld) {
        if rules.in_overtime
            && !self.last_overtime.load(Ordering::Relaxed)
            && let Some(w) = world.game_world()
        {
            super::train::start_overtime(w);
        }
        self.last_overtime.store(rules.in_overtime, Ordering::Relaxed);
        if self.name == "ctf" && matches!(rules.state, GR_STATE_RND_RUNNING | GR_STATE_STALEMATE) {
            let mut best = (-1.0, TEAM_UNASSIGNED);
            for team in [TF_TEAM_RED, TF_TEAM_BLUE] {
                let caps = rules.flag_captures[team as usize];
                if caps >= super::flags::CAPS_PER_ROUND && caps > best.0 {
                    best = (caps, team);
                }
            }
            if best.1 != TEAM_UNASSIGNED {
                rules.set_winning_team(world, best.1, WINREASON_FLAG_CAPTURE_LIMIT, true, false);
            }
        }
        if self.name != "arena" || rules.state != GR_STATE_STALEMATE {
            return;
        }
        let mut alive = [0; 2];
        let mut players = [0; 2];
        for p in world.players() {
            let side = match p.team {
                TF_TEAM_RED => 0,
                TF_TEAM_BLUE => 1,
                _ => continue,
            };
            players[side] += 1;
            if p.life_state == LIFE_ALIVE {
                alive[side] += 1;
            }
        }
        if players.contains(&0) {
            return;
        }
        let (team, reason) = match alive {
            [0, 0] => (TEAM_UNASSIGNED, WINREASON_STALEMATE),
            [0, _] => (TF_TEAM_BLUE, WINREASON_OPPONENTS_DEAD),
            [_, 0] => (TF_TEAM_RED, WINREASON_OPPONENTS_DEAD),
            _ => return,
        };
        rules.set_winning_team(world, team, reason, true, false);
    }

    fn on_player_killed(
        &self,
        _rules: &mut GameRules,
        world: &mut dyn RulesWorld,
        victim: i32,
        _info: &DamageInfo,
        scorer: Option<i32>,
        _assister: Option<i32>,
    ) {
        let Some(w) = world.game_world() else { return };
        super::flags::drop_player_flag(w, victim, false);
        let Some(scorer) = scorer else { return };
        for area in w.objectives.area_ids.clone() {
            if objectives::death_may_block(w, area, victim, scorer) {
                break;
            }
        }
    }

    fn on_round_win(&self, rules: &mut GameRules, world: &mut dyn RulesWorld, team: i32, _reason: i32) {
        if rules.force_map_reset || team == TEAM_UNASSIGNED {
            return;
        }
        if let Some(w) = world.game_world() {
            rules.rounds_remaining = f64::from(objectives::calc_num_rounds_remaining(w, team));
        }
    }

    fn allows_respawn(&self, rules: &GameRules, _player: &RulesPlayer) -> bool {
        self.name != "arena" || rules.state != GR_STATE_STALEMATE
    }
}

/// DetectGameType, from what the map's entities are. Flags and the payload's watcher mark their maps.
pub fn detect_game_type(world: &World) -> &'static str {
    let has = |class: &str| !world.find_by_classname(class).is_empty();
    if has("item_teamflag") {
        return "ctf";
    }
    if has("team_train_watcher") {
        return "pl";
    }
    if has("tf_logic_arena") {
        return "arena";
    }
    if has("tf_logic_koth") {
        return "koth";
    }
    let o = &world.objectives;
    let Some(master) = o.master().and_then(|m| o.masters.get(&m)) else { return "" };
    if master.invalid_cap_winner() > 1.0 || !o.round_ids.is_empty() {
        return "cp_ad";
    }
    let mut owners: Vec<i32> = o.point_ids.iter().filter_map(|p| o.points.get(p)).map(|p| p.default_owner).collect();
    owners.sort_unstable();
    owners.dedup();
    if owners.len() == 1 && owners[0] != TEAM_UNASSIGNED { "cp_ad" } else { "cp" }
}

/// The mode by its name, as a checkpoint restores it.
pub(super) fn restored(name: &str, last_overtime: bool) -> Option<Arc<dyn GameMode>> {
    let name = ["", "ctf", "cp", "cp_ad", "koth", "pl", "arena"].into_iter().find(|&n| n == name)?;
    Some(Arc::new(Mode { name, last_overtime: AtomicBool::new(last_overtime) }))
}

impl World {
    /// Plugs in the mode the map is made for (createGameModeForMap and setMode). `hint` is the map list's mode, for
    /// a map that does not show one.
    pub fn set_game_mode_for_map(&mut self, hint: Option<&'static str>) {
        let detected = detect_game_type(self);
        let name = if detected.is_empty() { hint.unwrap_or("") } else { detected };
        self.with_rules(|w, rules| {
            rules.mode = Some(Arc::new(Mode { name, last_overtime: AtomicBool::new(false) }));
            let o = &mut w.objectives;
            o.game_type = name;
            o.is_koth = name == "koth";
            o.is_arena = name == "arena";
            objectives::ensure_objective_resource(w, rules);
            if w.find_by_classname("tf_gamerules").is_empty() {
                let id = w.add("tf_gamerules");
                if let Some(e) = w.entity_mut(id) {
                    e.set_targetname("tf_gamerules");
                }
                w.dispatch_spawn(rules, id);
            }
        });
    }
}
