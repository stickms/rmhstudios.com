//! The smaller rules: score (`scoring.ts`), the run clock (`TimeManager.ts`), achievements (`achievements.ts`), assists
//! (`assist-profile.ts`) and the tutorial (`tutorial.ts`).

use serde::Deserialize;

use super::data::{MapId, RULES, STEP_S, TOWERS, TowerType, map};

pub fn wave_score(wave: i32, on: MapId, perfect: bool, early: bool) -> f64 {
    let s = &RULES.score;
    (s.per_wave
        * f64::from(wave)
        * map(on).score_mul
        * if perfect { s.perfect_mul } else { 1.0 }
        * if early { s.early_mul } else { 1.0 }
        + 0.5)
        .floor()
}

pub fn containment_bonus(integrity: f64, on: MapId) -> f64 {
    (RULES.score.integrity_bonus * f64::max(0.0, integrity) * map(on).score_mul + 0.5).floor()
}

/// The fast speed. The toggle moves between the run's normal speed and this.
pub const FAST_SPEED: f64 = 2.0;
const MIN_SPEED: f64 = 0.5;

/// Turns real frame time into fixed steps, and keeps the run's wall-clock duration (paused time excluded).
pub struct Clock {
    pub speed: f64,
    pub min_speed: f64,
    pub paused: bool,
    /// Wall time the run has been unpaused, ms.
    pub elapsed_ms: f64,
    owed: f64,
}

impl Clock {
    pub fn new(elapsed_ms: f64, min_speed: f64) -> Self {
        Self { speed: min_speed, min_speed, paused: false, elapsed_ms, owed: 0.0 }
    }

    /// One frame's real delta (ms): how many fixed steps to run now.
    pub fn frame(&mut self, delta_ms: f64, running: bool) -> u32 {
        let d = delta_ms.clamp(0.0, 100.0);
        if self.paused {
            return 0;
        }
        self.elapsed_ms += d;
        if !running {
            self.owed = 0.0;
            return 0;
        }
        self.owed += (d / 1000.0) * self.speed;
        let mut steps = 0;
        while self.owed >= STEP_S && steps < 12 {
            self.owed -= STEP_S;
            steps += 1;
        }
        if steps == 12 {
            self.owed = 0.0;
        }
        steps
    }

    pub fn toggle(&mut self) {
        self.speed = if self.speed == FAST_SPEED { self.min_speed } else { FAST_SPEED };
    }
}

/// What an assist profile does to a run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assist {
    /// Any is on: the run is unranked.
    pub active: bool,
    pub min_speed: f64,
    pub calm: bool,
    pub safe: bool,
    pub pause_anywhere: bool,
}

pub const NO_ASSIST: Assist = Assist { active: false, min_speed: 1.0, calm: false, safe: false, pause_anywhere: false };

/// The server's profile (`lib/game/assist.ts`).
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub ranked: bool,
    pub speed_floor: f64,
    pub calm_visuals: bool,
    pub color_safe: bool,
    pub no_timed_input: bool,
}

pub fn assist_flags(profile: Option<&Profile>) -> Assist {
    let Some(p) = profile.filter(|p| !p.ranked) else { return NO_ASSIST };
    let min_speed = if p.speed_floor.is_finite() { p.speed_floor.clamp(MIN_SPEED, 1.0) } else { 1.0 };
    if min_speed == 1.0 && !p.calm_visuals && !p.color_safe && !p.no_timed_input {
        return NO_ASSIST;
    }
    Assist { active: true, min_speed, calm: p.calm_visuals, safe: p.color_safe, pause_anywhere: p.no_timed_input }
}

/// The facts of one finished run.
pub struct Facts<'a> {
    pub map: MapId,
    pub cleared: i32,
    pub integrity_lost: f64,
    pub types_built: &'a [TowerType],
    pub max_tier: usize,
    pub early_calls: i64,
    pub bosses_killed: i64,
    pub biobank_income: f64,
}

/// Achievement ids this run satisfies. The server decides again, from the same facts.
pub fn achievements(f: &Facts) -> Vec<&'static str> {
    let mut out = Vec::new();
    let goal = RULES.waves.goal;
    let mut add = |when: bool, id: &'static str| {
        if when {
            out.push(id);
        }
    };
    add(f.cleared >= 1, "game.vega.first_intake");
    add(f.bosses_killed >= 1, "game.vega.first_boss");
    add(f.cleared >= 20, "game.vega.wave_20");
    add(f.cleared >= goal, "game.vega.containment");
    add(f.cleared >= goal && f.map == MapId::Vault, "game.vega.vault_containment");
    add(f.cleared >= goal && f.map == MapId::Theatre, "game.vega.theatre_containment");
    add(f.cleared >= goal && f.integrity_lost == 0.0, "game.vega.flawless");
    add(f.cleared >= 60, "game.vega.overtime_60");
    add(TOWERS.iter().all(|t| f.types_built.contains(t)), "game.vega.full_formulary");
    add(f.max_tier >= 2, "game.vega.tier_three");
    add(f.early_calls >= 10, "game.vega.early_caller");
    add(f.biobank_income >= 2000.0, "game.vega.biobank_tycoon");
    add(f.types_built.len() == 1 && f.cleared >= 15, "game.vega.monotherapy");
    out
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Step {
    Welcome,
    Select,
    Place,
    Start,
    Watch,
    Upgrade,
    Integrity,
    Done,
}

impl Step {
    pub fn word(self) -> &'static str {
        ["welcome", "select", "place", "start", "watch", "upgrade", "integrity", "done"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Did {
    Next,
    Skip,
    Restart,
    Select,
    Placed,
    WaveStart,
    WaveClear,
    Upgraded,
}

/// The tutorial's step after something happened. An action done early jumps forward.
pub fn tutorial(at: Step, did: Did) -> Step {
    if did == Did::Restart {
        return Step::Welcome;
    }
    if at == Step::Done {
        return at;
    }
    let (completes, then) = match did {
        Did::Skip => return Step::Done,
        Did::Next => {
            return match at {
                Step::Welcome => Step::Select,
                Step::Integrity => Step::Done,
                _ => at,
            };
        }
        Did::Select => (Step::Select, Step::Place),
        Did::Placed => (Step::Place, Step::Start),
        Did::WaveStart => (Step::Start, Step::Watch),
        Did::WaveClear => (Step::Watch, Step::Upgrade),
        Did::Upgraded => (Step::Upgrade, Step::Integrity),
        Did::Restart => return Step::Welcome,
    };
    if at <= completes { then } else { at }
}
