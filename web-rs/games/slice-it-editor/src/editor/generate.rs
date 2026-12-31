//! The generate modes (`generate.ts`). A note with `auto: false` is the author's and is never moved or removed, but by
//! the modes that say so.

use std::collections::BTreeSet;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::analysis::charter::{QuantizedNote, build_charts};
use super::commands::{Command, bundle, replace_chart_notes, sort_notes};
use super::nesting::{TIER_ORDER, repair_nesting};
use super::types::{Charts, Difficulty, EditorNote, to_editor_notes};
use crate::engine::beatmap::math::round;
use crate::engine::constants::INPUT_COOLDOWN_MS;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum GenerateScope {
    /// Everything.
    ReplaceAll,
    /// Only what is still the generator's. The default.
    AutoOnly,
    Range {
        start: f64,
        end: f64,
        preserve_edited: bool,
    },
    /// Only adds.
    FillGaps {
        min_gap_seconds: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateOptions {
    pub scope: GenerateScope,
    /// None for all four.
    pub difficulty: Option<Difficulty>,
    /// -2 to 2.
    pub density_bias: f64,
    /// Keep the tiers nested.
    pub cascade: bool,
    pub seed: u64,
}

pub fn default_generate_options(seed: u64) -> GenerateOptions {
    GenerateOptions { scope: GenerateScope::AutoOnly, difficulty: None, density_bias: 0.0, cascade: true, seed }
}

/// The only scopes that may remove an author's note.
pub fn scope_discards_author_work(scope: GenerateScope) -> bool {
    matches!(scope, GenerateScope::ReplaceAll | GenerateScope::Range { preserve_edited: false, .. })
}

/// What a scope carries over.
fn kept_for(existing: &[EditorNote], scope: GenerateScope) -> Vec<EditorNote> {
    let keep = |note: &&EditorNote| match scope {
        GenerateScope::ReplaceAll => false,
        GenerateScope::AutoOnly => !note.auto,
        GenerateScope::Range { start, end, preserve_edited } => {
            !(note.time >= start && note.time <= end) || (preserve_edited && !note.auto)
        }
        GenerateScope::FillGaps { .. } => true,
    };
    existing.iter().filter(keep).cloned().collect()
}

/// The kept notes and the generated ones that do not fall on them.
pub fn merge_generated(
    existing: &[EditorNote],
    generated: &[EditorNote],
    options: &GenerateOptions,
) -> Vec<EditorNote> {
    let kept = kept_for(existing, options.scope);
    let guard = INPUT_COOLDOWN_MS / 1000.0;
    let accepted: Vec<EditorNote> = generated
        .iter()
        .filter(|candidate| {
            match options.scope {
                GenerateScope::Range { start, end, .. } if candidate.time < start || candidate.time > end => {
                    return false;
                }
                GenerateScope::FillGaps { min_gap_seconds } => {
                    let gap = guard.max(min_gap_seconds);
                    if kept.iter().any(|n| (n.time - candidate.time).abs() < gap) {
                        return false;
                    }
                }
                _ => {}
            }
            !kept.iter().any(|n| n.lane == candidate.lane && (n.time - candidate.time).abs() < guard)
        })
        .map(|note| EditorNote { auto: true, ..note.clone() })
        .collect();
    let mut all = kept;
    all.extend(accepted);
    sort_notes(all)
}

/// The bias as a scale on the duration the charter budgets by.
pub fn density_factor(bias: f64) -> f64 {
    let clamped = round(bias).clamp(-2.0, 2.0);
    if clamped == -2.0 {
        0.55
    } else if clamped == -1.0 {
        0.75
    } else if clamped == 1.0 {
        1.35
    } else if clamped == 2.0 {
        1.8
    } else {
        1.0
    }
}

fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.extend(char::from_digit((n % 36) as u32, 36));
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.into_iter().rev().collect()
}

/// The four tiers re-charted from the pool, in [`TIER_ORDER`].
pub fn regenerate(pool: &[QuantizedNote], duration: f64, options: &GenerateOptions) -> [Vec<EditorNote>; 4] {
    let scaled = (duration * density_factor(options.density_bias)).max(1.0);
    let charts = build_charts(pool.to_vec(), scaled, &format!("editor:{}", options.seed), &[]);
    TIER_ORDER.map(|difficulty| {
        let slices = charts.slices.iter().find(|(name, _)| name == difficulty.word());
        let mut notes = slices.map_or_else(Vec::new, |(_, slices)| to_editor_notes(slices, true));
        for (index, note) in notes.iter_mut().enumerate() {
            // By seed, so never an author's id nor one of another run.
            note.id = format!("g{}-{}-{index}", base36(options.seed), difficulty.word());
        }
        notes
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct DifficultyPlan {
    pub difficulty: Difficulty,
    /// The chart if applied.
    pub next: Rc<Vec<EditorNote>>,
    pub added: Vec<EditorNote>,
    pub removed: Vec<EditorNote>,
    pub kept_authored: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GeneratePlan {
    pub options: GenerateOptions,
    pub charts: Charts,
    /// In [`TIER_ORDER`].
    pub by_difficulty: [DifficultyPlan; 4],
    pub targets: Vec<Difficulty>,
    pub total_generated: usize,
    pub total_kept_authored: usize,
    pub total_removed: usize,
}

pub fn targets_of(options: &GenerateOptions) -> Vec<Difficulty> {
    options.difficulty.map_or_else(|| TIER_ORDER.to_vec(), |d| vec![d])
}

/// The whole proposal, with nothing committed.
pub fn build_generate_plan(
    charts: &Charts,
    pool: &[QuantizedNote],
    duration: f64,
    options: GenerateOptions,
) -> GeneratePlan {
    let generated = regenerate(pool, duration, &options);
    let targets = targets_of(&options);
    let mut next = charts.clone();
    for &difficulty in &targets {
        let merged = merge_generated(&charts[difficulty].notes, &generated[difficulty as usize], &options);
        next[difficulty].notes = Rc::new(merged);
        next[difficulty].dirty = true;
    }
    // After every target: nesting is a property of all four.
    if options.cascade
        && let Some(repair) = repair_nesting(&next)
    {
        next = repair.apply(&next);
    }
    let (mut total_generated, mut total_kept_authored, mut total_removed) = (0, 0, 0);
    let by_difficulty = TIER_ORDER.map(|difficulty| {
        let after = next[difficulty].notes.clone();
        let (added, removed) = diff_notes(&charts[difficulty].notes, &after);
        let kept_authored = after.iter().filter(|n| !n.auto).count();
        if targets.contains(&difficulty) || !added.is_empty() || !removed.is_empty() {
            total_generated += after.iter().filter(|n| n.auto).count();
            total_kept_authored += kept_authored;
            total_removed += removed.len();
        }
        DifficultyPlan { difficulty, next: after, added, removed, kept_authored }
    });
    GeneratePlan { options, charts: next, by_difficulty, targets, total_generated, total_kept_authored, total_removed }
}

/// A previewed plan as one step.
pub fn plan_command(charts: &Charts, plan: &GeneratePlan, label: &str) -> Option<Command> {
    let parts = TIER_ORDER
        .into_iter()
        .filter_map(|difficulty| {
            let before = &charts[difficulty].notes;
            let after = &plan.by_difficulty[difficulty as usize].next;
            (!Rc::ptr_eq(before, after)).then(|| replace_chart_notes(difficulty, before, after, label))
        })
        .collect();
    bundle(label, parts)
}

/// `(added, removed)`, by id.
pub fn diff_notes(before: &[EditorNote], after: &[EditorNote]) -> (Vec<EditorNote>, Vec<EditorNote>) {
    let had: BTreeSet<&str> = before.iter().map(|n| n.id.as_str()).collect();
    let has: BTreeSet<&str> = after.iter().map(|n| n.id.as_str()).collect();
    (
        after.iter().filter(|n| !had.contains(n.id.as_str())).cloned().collect(),
        before.iter().filter(|n| !has.contains(n.id.as_str())).cloned().collect(),
    )
}
