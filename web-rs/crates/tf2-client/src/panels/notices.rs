//! What the round says in passing: what the team is to do (`CHudTeamGoal`), sudden death (`CHudStalemate`), and in
//! Arena who is left and the last seconds before the point opens.

use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::show;

use super::moments::{goal, looks_dead};
use super::{Live, Over, Part, label, shown};
use crate::hud::state::{Mode, RoundState};

pub const GOAL: &str = "resource/ui/hudteamgoal.res";
pub const STALEMATE: &str = "resource/ui/hudstalemate.res";
pub const ARENA_COUNT: &str = "resource/ui/hudarenaplayercount.res";
pub const ARENA_CAP: &str = "resource/ui/hudarenacappointcountdown.res";

const SECONDS: f64 = 15.0;
/// `WINREASON_TIMELIMIT`.
const TIME_LIMIT: i32 = 6;

pub struct Notices<'a> {
    live: Live<'a>,
    /// What to do, and the picture for it.
    goal: Option<(&'a str, i32)>,
    stalemate: bool,
}

impl<'a> Notices<'a> {
    pub fn new(live: Live<'a>) -> Self {
        let up = |at: Option<f64>| at.is_some_and(|at| live.state.now - at < SECONDS);
        let alive = live.local().is_some_and(|local| local.alive);
        let goal = goal(live.state).filter(|_| alive && up(live.moments.goal_at));
        Self { live, goal, stalemate: up(live.moments.stalemate_at) }
    }

    fn is_arena(&self) -> bool {
        self.live.state.round.mode == Mode::Arena && self.live.state.local.is_some()
    }
    /// Until the point opens, when it is about to.
    fn seconds(&self) -> f64 {
        let round = &self.live.state.round;
        let left = round.arena_cap_in.filter(|_| round.round_state == RoundState::Stalemate);
        left.map_or(0.0, f64::ceil)
    }

    pub fn on(&self) -> Vec<&'static str> {
        let round = &self.live.state.round;
        let counts =
            !round.waiting && round.round_state != RoundState::Preround && self.live.state.freezecam.is_none();
        let all = [
            (GOAL, self.goal.is_some()),
            (STALEMATE, self.stalemate),
            (ARENA_COUNT, self.is_arena() && counts),
            (ARENA_CAP, self.is_arena() && (1.0..=5.0).contains(&self.seconds())),
        ];
        all.into_iter().filter(|(_, on)| *on).map(|(file, _)| file).collect()
    }
    pub fn all_vars(&self) -> Vec<(&'static str, String)> {
        if !self.is_arena() {
            return Vec::new();
        }
        let left = |team: i32| {
            self.live.state.scoreboard.iter().filter(|row| row.team == team && !looks_dead(row)).count().to_string()
        };
        vec![
            ("red_alive", left(TF_TEAM_RED)),
            ("blue_alive", left(TF_TEAM_BLUE)),
            ("capturetime", show(self.seconds())),
        ]
    }
}

impl Part for Notices<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        // The line over the goal is for when the teams change sides. Without it the goal moves up.
        (self.goal.is_some() && file == GOAL && name == "switchlabel").then_some(false)
    }

    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        let live = &self.live;
        match (file, name) {
            (GOAL, "goallabel") => {
                let (goal, _) = self.goal?;
                let words = goal.strip_prefix('#').map_or(goal.to_owned(), |token| live.say(token, token, &[]));
                Some(vec![("labeltext", words), ("ypos", "25".into())])
            }
            (GOAL, "goalimage") => {
                let image = match self.goal?.1 {
                    1 => "../hud/hud_icon_defend",
                    2 => "../hud/hud_icon_attack",
                    _ => "../hud/hud_icon_capture",
                };
                Some(vec![("image", image.to_owned())])
            }
            (STALEMATE, _) if !self.stalemate => None,
            // `hudlayout.res` has it hidden, and the code shows it.
            (STALEMATE, "hudstalemate") => Some(vec![shown(true)]),
            (STALEMATE, "stalematelabel") => Some(label(live.say("TF_suddendeath", "SUDDEN DEATH!", &[]))),
            (STALEMATE, "reasonlabel") => {
                let (token, words) = if live.state.round.stalemate_reason == TIME_LIMIT {
                    ("TF_suddendeath_limit", "Map time limit reached. No more spawning, so make this count.")
                } else {
                    let words = "You've run out of time. Watch your back and finish 'em off. No more spawning.";
                    ("TF_suddendeath_timer", words)
                };
                Some(label(live.say(token, words, &[])))
            }
            _ => None,
        }
    }
}
