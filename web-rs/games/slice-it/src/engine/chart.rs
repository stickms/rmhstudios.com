//! Chart preparation (`chart.ts`): the difficulty's notes, rewritten by the modifiers with a generator seeded from the
//! song and the settings. Every draw is in the TypeScript's order.

use std::collections::BTreeMap;

use kit::js::mulberry32;

use super::constants::{BOMB_CONVERSION_RATE, Difficulty, SWITCH_CONVERSION_RATE, SliceType};
use super::types::{BeatMap, Modifiers, Slice, Slices};

pub const CHART_MINE_ID_PREFIX: &str = "mine:";

/// A `BOMB` the charter placed, as opposed to a note the modifier converted.
pub fn is_chart_native_mine(slice: &Slice) -> bool {
    slice.kind == SliceType::Bomb && slice.id.starts_with(CHART_MINE_ID_PREFIX)
}

pub fn without_chart_mines(mut slices: Vec<Slice>) -> Vec<Slice> {
    slices.retain(|slice| !is_chart_native_mine(slice));
    slices
}

/// The state `createSeededRandom(seed)` starts from; `kit::js::mulberry32` draws from it.
pub fn seed_state(seed: &str) -> i32 {
    seed.encode_utf16().fold(0i32, |h, unit| h.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

pub fn chart_seed(song_id: &str, modifiers: &Modifiers) -> String {
    [
        song_id,
        modifiers.difficulty.word(),
        if modifiers.bombs { "b" } else { "-" },
        if modifiers.switching { "s" } else { "-" },
        if modifiers.one_track { "o" } else { "-" },
    ]
    .join(":")
}

/// The notes of a difficulty. A chart that lacks it gives `normal`, then whatever it has.
pub fn resolve_slices(map: &BeatMap, difficulty: Difficulty) -> Vec<Slice> {
    match &map.slices {
        Slices::Flat(list) => list.clone(),
        Slices::Tiers(all) => map
            .slices
            .tier(difficulty.word())
            .or_else(|| map.slices.tier("normal"))
            .or_else(|| all.first().map(|(_, list)| list))
            .cloned()
            .unwrap_or_default(),
    }
}

pub fn apply_chart_modifiers(slices: Vec<Slice>, modifiers: &Modifiers, random: &mut i32) -> Vec<Slice> {
    let mut out = if modifiers.bombs { slices } else { without_chart_mines(slices) };

    // A hold becomes a tap; the tail is dropped.
    if modifiers.is_tap_holds() {
        for slice in out.iter_mut().filter(|slice| slice.kind == SliceType::Long) {
            slice.kind = SliceType::Standard;
            slice.duration = None;
        }
    }
    if modifiers.one_track {
        for slice in &mut out {
            slice.lane = 0;
        }
    }

    // S-Random, by instant, so that a chord stays a chord.
    if modifiers.is_s_random() && !modifiers.one_track {
        let lane_count = out.iter().fold(0, |n, s| n.max(s.lane + 1)).max(2);
        // In the order first met.
        let mut by_time: Vec<(f64, Vec<usize>)> = Vec::new();
        for (i, slice) in out.iter().enumerate() {
            let key = (slice.time * 1000.0 + 0.5).floor();
            match by_time.iter_mut().rev().find(|(had, _)| *had == key) {
                Some((_, group)) => group.push(i),
                None => by_time.push((key, vec![i])),
            }
        }
        let mut reassigned = BTreeMap::new();
        for (_, group) in &by_time {
            let mut lanes: Vec<i32> = (0..lane_count).collect();
            for i in (1..lanes.len()).rev() {
                let j = (mulberry32(random) * (i + 1) as f64).floor() as usize;
                lanes.swap(i, j);
            }
            for (index, &at) in group.iter().enumerate() {
                reassigned.insert(out[at].id.clone(), lanes[index % lanes.len()]);
            }
        }
        for slice in &mut out {
            if let Some(&lane) = reassigned.get(&slice.id) {
                slice.lane = lane;
            }
        }
    }

    if modifiers.switching && !modifiers.one_track {
        // (lane, time, duration) of the holds.
        let long: Vec<(i32, f64, f64)> = out
            .iter()
            .filter(|s| s.kind == SliceType::Long)
            .map(|s| (s.lane, s.time, s.duration.unwrap_or(0.0)))
            .collect();
        for slice in &mut out {
            if matches!(slice.kind, SliceType::Bomb | SliceType::Long) {
                continue;
            }
            if mulberry32(random) >= SWITCH_CONVERSION_RATE {
                continue;
            }
            let dest_lane = i32::from(slice.lane == 0);
            let buffer = 0.1;
            let conflicts = long.iter().any(|&(lane, time, duration)| {
                lane == dest_lane && slice.time >= time - buffer && slice.time <= time + duration + buffer
            });
            if !conflicts {
                slice.kind = SliceType::Switch;
                slice.duration = None;
            }
        }
    }

    if modifiers.bombs {
        for slice in &mut out {
            if matches!(slice.kind, SliceType::Switch | SliceType::Long | SliceType::Bomb) {
                continue;
            }
            if mulberry32(random) < BOMB_CONVERSION_RATE {
                slice.kind = SliceType::Bomb;
                slice.duration = None;
            }
        }
    }
    out
}

pub fn prepare_chart(map: &BeatMap, modifiers: &Modifiers) -> Vec<Slice> {
    let base = resolve_slices(map, modifiers.difficulty);
    let mut random = seed_state(&chart_seed(&map.id, modifiers));
    let mut out = apply_chart_modifiers(base, modifiers, &mut random);
    for slice in &mut out {
        slice.hit = Some(false);
        slice.hit_time = None;
    }
    out
}

/// Notes that count toward accuracy.
pub fn scorable_note_count(slices: &[Slice]) -> u32 {
    slices.iter().filter(|s| !matches!(s.kind, SliceType::Bomb | SliceType::Silent)).count() as u32
}
