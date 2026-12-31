//! House rules (`house-rules.ts`): anything at all made into a legal rule set, and what differs between two. The
//! balancer that proposes one is the server's.

use kit::js::round;
use kit::json::{self, Loose, Raw};
use serde::{Deserialize, Serialize};

use super::data::{Effects, HouseRules, RULES};
use super::tables::Bound;

/// Whatever stands where a rule set may.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Asked {
    penalty_draw: Loose,
    play_draw: Loose,
    starting_hand: Loose,
    dice_count: Loose,
    action_ms: Loose,
    claim_ms: Loose,
    call_ms: Loose,
    min_turns_before_end: Loose,
    horn_must_be_strictly_lowest: Loose,
    swap_enabled: Loose,
    effects: Option<Raw>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AskedEffects {
    azure: Loose,
    crimson: Loose,
    verdant: Loose,
    amber: Loose,
}

fn int(asked: Loose, fallback: i32, bound: Bound) -> i32 {
    let value = match asked.number {
        Some(n) if n > f64::from(bound.max) => bound.max,
        Some(n) if n < f64::from(bound.min) => bound.min,
        Some(n) => round(n),
        None => fallback,
    };
    value.clamp(bound.min, bound.max)
}

/// `clampHouseRules`: total, whatever it is given. `raw` is JSON; none at all is `base`.
pub fn clamp(raw: Option<&Raw>, base: &HouseRules) -> HouseRules {
    let asked: Asked = raw.and_then(|raw| json::read(&raw.0)).unwrap_or_default();
    let colors: AskedEffects = asked.effects.and_then(|raw| json::read(&raw.0)).unwrap_or_default();
    let was = base.effects;
    let mut effects = Effects {
        azure: colors.azure.flag.unwrap_or(was.azure),
        crimson: colors.crimson.flag.unwrap_or(was.crimson),
        verdant: colors.verdant.flag.unwrap_or(was.verdant),
        amber: colors.amber.flag.unwrap_or(was.amber),
    };
    // A table where nothing can be played is not a table.
    if !(effects.azure || effects.crimson || effects.verdant || effects.amber) {
        effects = was;
    }
    let bounds = &RULES.bounds;
    HouseRules {
        penalty_draw: int(asked.penalty_draw, base.penalty_draw, bounds.penalty_draw),
        play_draw: int(asked.play_draw, base.play_draw, bounds.play_draw),
        starting_hand: int(asked.starting_hand, base.starting_hand, bounds.starting_hand),
        dice_count: int(asked.dice_count, base.dice_count, bounds.dice_count),
        action_ms: int(asked.action_ms, base.action_ms, bounds.action_ms),
        claim_ms: int(asked.claim_ms, base.claim_ms, bounds.claim_ms),
        call_ms: int(asked.call_ms, base.call_ms, bounds.call_ms),
        min_turns_before_end: int(asked.min_turns_before_end, base.min_turns_before_end, bounds.min_turns_before_end),
        horn_must_be_strictly_lowest: asked
            .horn_must_be_strictly_lowest
            .flag
            .unwrap_or(base.horn_must_be_strictly_lowest),
        swap_enabled: asked.swap_enabled.flag.unwrap_or(base.swap_enabled),
        effects,
    }
}

/// The shipped rules where `raw` says nothing.
pub fn of(raw: Option<&Raw>) -> HouseRules {
    clamp(raw, &RULES.defaults)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub key: String,
    pub from: String,
    pub to: String,
}

/// `diffHouseRules`: what changed, as it is shown.
pub fn diff(before: &HouseRules, after: &HouseRules) -> Vec<Change> {
    let mut out = Vec::new();
    let mut put = |key: &str, from: String, to: String| out.push(Change { key: key.into(), from, to });
    let numbers = [
        ("penaltyDraw", before.penalty_draw, after.penalty_draw, false),
        ("playDraw", before.play_draw, after.play_draw, false),
        ("startingHand", before.starting_hand, after.starting_hand, false),
        ("diceCount", before.dice_count, after.dice_count, false),
        ("actionMs", before.action_ms, after.action_ms, true),
        ("claimMs", before.claim_ms, after.claim_ms, true),
        ("callMs", before.call_ms, after.call_ms, true),
        ("minTurnsBeforeEnd", before.min_turns_before_end, after.min_turns_before_end, false),
    ];
    for (key, a, b, ms) in numbers {
        let said = |n: i32| {
            if ms { [&round(f64::from(n) / 1000.0).to_string(), "s"].concat() } else { n.to_string() }
        };
        // As the TypeScript compares them: after the seconds are rounded.
        let same = if ms { round(f64::from(a) / 1000.0) == round(f64::from(b) / 1000.0) } else { a == b };
        if !same {
            put(key, said(a), said(b));
        }
    }
    let (e, f) = (before.effects, after.effects);
    let flags = [
        ("hornMustBeStrictlyLowest", before.horn_must_be_strictly_lowest, after.horn_must_be_strictly_lowest),
        ("swapEnabled", before.swap_enabled, after.swap_enabled),
        ("azure", e.azure, f.azure),
        ("crimson", e.crimson, f.crimson),
        ("verdant", e.verdant, f.verdant),
        ("amber", e.amber, f.amber),
    ];
    let word = |on: bool| if on { "on" } else { "off" }.to_owned();
    for (key, a, b) in flags {
        if a != b {
            put(key, word(a), word(b));
        }
    }
    out
}
