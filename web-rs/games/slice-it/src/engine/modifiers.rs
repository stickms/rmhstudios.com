//! The modifier contract (`modifiers.ts`): every field clamps rather than rejects.

use kit::json::{self, Loose};
use serde::Deserialize;

use super::constants::{
    DIFFICULTIES, Difficulty, MAX_SPEED, MIN_SPEED, MULTIPLAYER_MIN_SPEED, RANKED_MIN_SPEED, VisibilityMode,
};
use super::types::{Incompatible, Modifiers};

/// `DEFAULT_MODIFIERS`: every field there, the optional ones too.
pub const DEFAULT_MODIFIERS: Modifiers = Modifiers {
    invisible: false,
    speed: 1.0,
    sudden_death: false,
    bombs: false,
    switching: false,
    spin: false,
    strict_timing: false,
    one_track: false,
    health_gauge: false,
    difficulty: Difficulty::Normal,
    lenient_timing: Some(false),
    perfectionist: Some(false),
    no_fail: Some(false),
    assist: Some(false),
    s_random: Some(false),
    tap_holds: Some(false),
};

impl Modifiers {
    pub fn lenient(&self) -> bool {
        self.lenient_timing == Some(true)
    }
    pub fn is_perfectionist(&self) -> bool {
        self.perfectionist == Some(true)
    }
    pub fn is_no_fail(&self) -> bool {
        self.no_fail == Some(true)
    }
    pub fn is_assist(&self) -> bool {
        self.assist == Some(true)
    }
    pub fn is_s_random(&self) -> bool {
        self.s_random == Some(true)
    }
    pub fn is_tap_holds(&self) -> bool {
        self.tap_holds == Some(true)
    }

    /// The boolean field by the TypeScript's name; false for one that is absent or no boolean.
    pub fn flag(&self, key: &str) -> bool {
        match key {
            "invisible" => self.invisible,
            "suddenDeath" => self.sudden_death,
            "bombs" => self.bombs,
            "switching" => self.switching,
            "spin" => self.spin,
            "strictTiming" => self.strict_timing,
            "oneTrack" => self.one_track,
            "healthGauge" => self.health_gauge,
            "lenientTiming" => self.lenient(),
            "perfectionist" => self.is_perfectionist(),
            "noFail" => self.is_no_fail(),
            "assist" => self.is_assist(),
            "sRandom" => self.is_s_random(),
            "tapHolds" => self.is_tap_holds(),
            _ => false,
        }
    }

    /// Sets a boolean field by the TypeScript's name; any other name is ignored.
    pub fn set_flag(&mut self, key: &str, on: bool) {
        match key {
            "invisible" => self.invisible = on,
            "suddenDeath" => self.sudden_death = on,
            "bombs" => self.bombs = on,
            "switching" => self.switching = on,
            "spin" => self.spin = on,
            "strictTiming" => self.strict_timing = on,
            "oneTrack" => self.one_track = on,
            "healthGauge" => self.health_gauge = on,
            "lenientTiming" => self.lenient_timing = Some(on),
            "perfectionist" => self.perfectionist = Some(on),
            "noFail" => self.no_fail = Some(on),
            "assist" => self.assist = Some(on),
            "sRandom" => self.s_random = Some(on),
            "tapHolds" => self.tap_holds = Some(on),
            _ => {}
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Any {
    invisible: Loose,
    speed: Loose,
    sudden_death: Loose,
    bombs: Loose,
    switching: Loose,
    spin: Loose,
    strict_timing: Loose,
    one_track: Loose,
    health_gauge: Loose,
    difficulty: Option<kit::json::Raw>,
    lenient_timing: Loose,
    perfectionist: Loose,
    no_fail: Loose,
    assist: Loose,
    s_random: Loose,
    tap_holds: Loose,
}

/// Anything, as JSON, as a valid set (`normalizeModifiers`). It cannot fail.
pub fn normalize_modifiers(raw: &str) -> Modifiers {
    if !raw.trim_start().starts_with('{') {
        return DEFAULT_MODIFIERS;
    }
    let Some(any) = json::read::<Any>(raw) else { return DEFAULT_MODIFIERS };
    let speed = any.speed.number.filter(|n| n.is_finite()).unwrap_or(1.0);
    // `Math.round`.
    let stepped = (speed * 10.0 + 0.5).floor() / 10.0;
    let on = |value: Loose| value.flag == Some(true);
    let word = any.difficulty.and_then(|raw| json::read::<String>(&raw.0));
    apply_exclusions(Modifiers {
        invisible: on(any.invisible),
        speed: MAX_SPEED.min(MIN_SPEED.max(stepped)),
        sudden_death: on(any.sudden_death),
        bombs: on(any.bombs),
        switching: on(any.switching),
        spin: on(any.spin),
        strict_timing: on(any.strict_timing),
        one_track: on(any.one_track),
        health_gauge: on(any.health_gauge),
        difficulty: DIFFICULTIES.into_iter().find(|d| word.as_deref() == Some(d.word())).unwrap_or(Difficulty::Normal),
        lenient_timing: Some(on(any.lenient_timing)),
        perfectionist: Some(on(any.perfectionist)),
        no_fail: Some(on(any.no_fail)),
        assist: Some(on(any.assist)),
        s_random: Some(on(any.s_random)),
        tap_holds: Some(on(any.tap_holds)),
    })
}

pub fn apply_exclusions(mut m: Modifiers) -> Modifiers {
    if m.switching && m.one_track {
        m.switching = false;
    }
    if m.strict_timing && m.lenient() {
        m.lenient_timing = Some(false);
    }
    if m.is_perfectionist() && m.sudden_death {
        m.sudden_death = false;
    }
    // No Fail wins over what ends a run early.
    if m.is_no_fail() {
        m.sudden_death = false;
        m.perfectionist = Some(false);
    }
    m
}

/// They make the game easier, are worth nothing and leave a run unranked.
pub const ASSIST_MODIFIERS: [&str; 4] = ["noFail", "assist", "lenientTiming", "tapHolds"];

pub fn is_ranked_modifier_set(modifiers: &Modifiers) -> bool {
    !ASSIST_MODIFIERS.iter().any(|key| modifiers.flag(key))
}

kit::names!(
    /// Why a run is not uploaded.
    UnrankedReason { Speed = "speed", Lenient = "lenient", Assist = "assist", Practice = "practice" }
);

pub fn unranked_reason(modifiers: &Modifiers, practice_aids: bool) -> Option<UnrankedReason> {
    if modifiers.speed < RANKED_MIN_SPEED {
        return Some(UnrankedReason::Speed);
    }
    if modifiers.lenient() {
        return Some(UnrankedReason::Lenient);
    }
    if !is_ranked_modifier_set(modifiers) {
        return Some(UnrankedReason::Assist);
    }
    practice_aids.then_some(UnrankedReason::Practice)
}

/// Modifiers as a lobby takes them.
pub fn for_multiplayer(modifiers: Modifiers) -> Modifiers {
    apply_exclusions(Modifiers {
        speed: MULTIPLAYER_MIN_SPEED.max(modifiers.speed),
        sudden_death: false,
        perfectionist: Some(false),
        ..modifiers
    })
}

/// How opaque a note is under `invisible`; `travel_ratio` is 1 where it appears and 0 at the line.
pub fn visibility_alpha(travel_ratio: f64, mode: VisibilityMode, cover_fraction: f64) -> f64 {
    match mode {
        VisibilityMode::FadeIn => {
            if travel_ratio > 0.55 {
                0.0
            } else if travel_ratio > 0.35 {
                1.0 - (travel_ratio - 0.35) / 0.2
            } else {
                1.0
            }
        }
        VisibilityMode::Flashlight => {
            if travel_ratio < 0.15 {
                1.0
            } else {
                0.0
            }
        }
        VisibilityMode::LaneCover => {
            if travel_ratio > 1.0 - cover_fraction {
                0.0
            } else {
                1.0
            }
        }
        VisibilityMode::FadeOut => {
            if travel_ratio < 0.08 {
                0.0
            } else if travel_ratio < 0.2 {
                (travel_ratio - 0.08) / 0.12
            } else {
                1.0
            }
        }
    }
}

/// What differs from the defaults, by the TypeScript's names, for badges.
pub fn active_modifier_keys(modifiers: &Modifiers) -> Vec<&'static str> {
    const KEYS: [&str; 10] = [
        "invisible",
        "bombs",
        "switching",
        "spin",
        "strictTiming",
        "oneTrack",
        "healthGauge",
        "suddenDeath",
        "lenientTiming",
        "perfectionist",
    ];
    let mut keys: Vec<&str> = KEYS.into_iter().filter(|key| modifiers.flag(key)).collect();
    if modifiers.speed != 1.0 {
        keys.push("speed");
    }
    keys
}

/// The set a chart accepts: the flags it names are turned off.
pub fn legal_for(modifiers: Modifiers, incompatible: Option<&[Incompatible]>) -> Modifiers {
    let mut out = modifiers;
    for entry in incompatible.unwrap_or_default() {
        if out.flag(&entry.key) {
            out.set_flag(&entry.key, false);
        }
    }
    apply_exclusions(out)
}

pub fn incompatible_reason<'a>(key: &str, incompatible: Option<&'a [Incompatible]>) -> Option<&'a str> {
    incompatible?.iter().find(|entry| entry.key == key).map(|entry| entry.reason.as_str())
}
