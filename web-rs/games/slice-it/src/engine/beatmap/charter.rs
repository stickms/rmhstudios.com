//! `charter.ts`: which onsets become notes, on which lane, as taps, holds or mines, for the four difficulties.

use kit::js::mulberry32;

use super::math::{fixed, pow, round};
use super::onsets::Onset;
use super::sections::Section;
use crate::engine::chart::{CHART_MINE_ID_PREFIX, seed_state};
use crate::engine::constants::SliceType;
use crate::engine::types::Slice;

const SUBDIVISIONS: [f64; 7] = [0.0, 1.0 / 4.0, 1.0 / 3.0, 1.0 / 2.0, 2.0 / 3.0, 3.0 / 4.0, 1.0];
const MAX_SNAP_SECONDS: f64 = 0.055;
const MAX_SNAP_FRACTION: f64 = 0.18;
const SNAP_MOVE_SECONDS: f64 = 0.03;
const SNAP_MOVE_FRACTION: f64 = 0.1;
const SNAP_TIME_SECONDS: f64 = 0.006;
const MIN_HOLD_SECONDS: f64 = 0.4;
const MIN_HOLD_BEATS: f64 = 0.75;
const MAX_HOLD_BEATS: f64 = 4.0;
const TAIL_DIVISIONS: f64 = 4.0;
const SECTION_WEIGHT_MIN: f64 = 0.7;
const SECTION_WEIGHT_MAX: f64 = 1.45;
const MIN_CLUSTER_SEPARATION: f64 = 0.8;
const LANE_AMBIGUITY: f64 = 0.2;
const LOW_LANE_BIAS: f64 = 0.42;
const HIGH_LANE_BIAS: f64 = 0.3;
const MAX_JACK_RUN: u32 = 2;
const MAX_SPACED_RUN: u32 = 4;
const MINE_MIN_SPACING_SECONDS: f64 = 3.0;
const MINE_RUN_MIN_LENGTH: usize = 4;
const MINE_RUN_MAX_GAP_BEATS: f64 = 0.55;
const MINE_LEAD_IN_SECONDS: f64 = 2.0;

#[derive(Clone, Debug, Default)]
pub struct QuantizedNote {
    pub time: f64,
    pub strength: f64,
    pub frame: usize,
    pub low_ratio: f64,
    pub high_ratio: f64,
    pub sustain: f64,
    pub beat_index: usize,
    pub fraction: f64,
    pub beat_length: f64,
    pub centroid: Option<f64>,
    pub hold_duration: Option<f64>,
    pub rank: Option<f64>,
    pub lane_hint: Option<usize>,
    pub off_grid: bool,
}

fn quant_of(fraction: f64) -> f64 {
    let mut quant = 1.0;
    let mut best = f64::INFINITY;
    for (at, q) in
        [(0.0, 1.0), (1.0 / 4.0, 4.0), (1.0 / 3.0, 3.0), (1.0 / 2.0, 2.0), (2.0 / 3.0, 3.0), (3.0 / 4.0, 4.0)]
    {
        let error = (fraction - at).abs();
        if error < best {
            best = error;
            quant = q;
        }
    }
    quant
}

/// Index of the last beat at or before `time`.
fn beat_index_at(beats: &[f64], time: f64) -> Option<usize> {
    beats.partition_point(|&beat| beat <= time).checked_sub(1)
}

/// Snaps onsets to the beat grid, dropping those that land nowhere near it.
pub fn quantize_onsets(onsets: &[Onset], beats: &[f64]) -> Vec<QuantizedNote> {
    if beats.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for onset in onsets {
        let index = beat_index_at(beats, onset.time).unwrap_or(0).min(beats.len() - 2);
        let start = beats[index];
        let beat_length = beats[index + 1] - start;
        if beat_length.is_nan() || beat_length <= 0.0 {
            continue;
        }
        let fraction = (onset.time - start) / beat_length;
        let mut best_fraction = 0.0;
        let mut best = f64::INFINITY;
        for candidate in SUBDIVISIONS {
            let error = (fraction - candidate).abs();
            if error < best {
                best = error;
                best_fraction = candidate;
            }
        }
        let error = best * beat_length;
        if error > MAX_SNAP_SECONDS.min(beat_length * MAX_SNAP_FRACTION) {
            continue;
        }
        let snap = error <= SNAP_MOVE_SECONDS.min(beat_length * SNAP_MOVE_FRACTION);

        let mut beat_index = index;
        let mut snapped = best_fraction;
        if best_fraction >= 1.0 {
            beat_index = index + 1;
            snapped = 0.0;
        }
        let snapped_start = beats[beat_index.min(beats.len() - 1)];
        let snapped_length =
            if beat_index + 1 < beats.len() { beats[beat_index + 1] - snapped_start } else { beat_length };
        let grid = snapped_start + snapped * snapped_length;
        let time = if snap && (grid - onset.time).abs() <= SNAP_TIME_SECONDS { grid } else { onset.time };
        out.push(QuantizedNote {
            time,
            strength: onset.strength,
            frame: onset.frame,
            low_ratio: onset.low_ratio,
            high_ratio: onset.high_ratio,
            sustain: onset.sustain,
            beat_index,
            fraction: if snap { snapped } else { 0.0f64.max(1.0f64.min(fraction)) },
            beat_length: snapped_length,
            off_grid: !snap,
            centroid: onset.centroid,
            hold_duration: hold_for(onset, time, snapped_length, beats),
            rank: None,
            lane_hint: None,
        });
    }
    out.sort_by(|a, b| a.time.total_cmp(&b.time));
    merge_coincident(out)
}

fn snap_tail(time: f64, beats: &[f64]) -> f64 {
    let index = beat_index_at(beats, time).unwrap_or(0).min(beats.len().saturating_sub(2));
    let start = beats[index];
    let length = beats[index + 1] - start;
    if length.is_nan() || length <= 0.0 {
        return time;
    }
    let fraction = (time - start) / length;
    let snapped = round(fraction * TAIL_DIVISIONS) / TAIL_DIVISIONS;
    let grid = start + snapped * length;
    if (grid - time).abs() <= SNAP_TIME_SECONDS * 2.0 { grid } else { time }
}

fn hold_for(onset: &Onset, note_time: f64, beat_length: f64, beats: &[f64]) -> Option<f64> {
    let end = onset.hold_end.unwrap_or(if onset.sustain > 0.0 { onset.time + onset.sustain } else { 0.0 });
    if end.is_nan() || end <= note_time {
        return None;
    }
    let duration = (snap_tail(end, beats) - note_time).min(beat_length * MAX_HOLD_BEATS);
    (duration >= MIN_HOLD_SECONDS.max(beat_length * MIN_HOLD_BEATS)).then_some(duration)
}

/// Two onsets in one grid slot are one note, where the stronger attack is.
fn merge_coincident(notes: Vec<QuantizedNote>) -> Vec<QuantizedNote> {
    let mut out: Vec<QuantizedNote> = Vec::new();
    for note in notes {
        if let Some(previous) = out.last_mut() {
            let same_slot = !previous.off_grid
                && !note.off_grid
                && previous.beat_index == note.beat_index
                && previous.fraction == note.fraction
                && (previous.time - note.time).abs() <= SNAP_MOVE_SECONDS * 2.0;
            if same_slot || (previous.time - note.time).abs() < 0.001 {
                if note.strength > previous.strength {
                    previous.time = note.time;
                }
                previous.strength = previous.strength.max(note.strength);
                previous.sustain = previous.sustain.max(note.sustain);
                if let Some(hold) = note.hold_duration
                    && !previous.hold_duration.is_some_and(|had| had >= hold)
                {
                    previous.hold_duration = Some(hold);
                }
                previous.low_ratio = (previous.low_ratio + note.low_ratio) / 2.0;
                previous.high_ratio = (previous.high_ratio + note.high_ratio) / 2.0;
                continue;
            }
        }
        out.push(note);
    }
    out
}

struct Tier {
    name: &'static str,
    target_nps: f64,
    min_gap: f64,
    lane_min_gap: f64,
    hold_share: f64,
    mine_share: f64,
}

/// In the order they are derived: each is selected from the one before.
const TIERS: [Tier; 4] = [
    Tier { name: "expert", target_nps: 6.0, min_gap: 0.075, lane_min_gap: 0.12, hold_share: 0.16, mine_share: 0.045 },
    Tier { name: "hard", target_nps: 4.2, min_gap: 0.105, lane_min_gap: 0.17, hold_share: 0.22, mine_share: 0.03 },
    Tier { name: "normal", target_nps: 2.8, min_gap: 0.16, lane_min_gap: 0.26, hold_share: 0.3, mine_share: 0.015 },
    Tier { name: "easy", target_nps: 1.4, min_gap: 0.3, lane_min_gap: 0.45, hold_share: 0.35, mine_share: 0.0 },
];

fn section_weight(sections: &[Section], mean: f64, time: f64) -> f64 {
    if sections.len() < 2 || mean.is_nan() || mean <= 0.0 {
        return 1.0;
    }
    let Some(section) = sections.iter().find(|s| time >= s.start && time < s.end) else { return 1.0 };
    SECTION_WEIGHT_MIN.max(SECTION_WEIGHT_MAX.min(section.energy / mean))
}

fn metric_weight(note: &QuantizedNote) -> f64 {
    if note.off_grid {
        return 0.9;
    }
    if note.fraction < 0.001 {
        return if note.beat_index.is_multiple_of(4) { 1.6 } else { 1.35 };
    }
    if (note.fraction - 0.5).abs() < 0.001 {
        return 1.15;
    }
    if (note.fraction - 1.0 / 3.0).abs() < 0.01 || (note.fraction - 2.0 / 3.0).abs() < 0.01 {
        return 1.05;
    }
    1.0
}

/// Ranks every note's strength within its own register.
fn assign_ranks(notes: &mut [QuantizedNote]) {
    for register in ["low", "mid", "high"] {
        let mut group: Vec<usize> = (0..notes.len()).filter(|&i| register_of(&notes[i]) == register).collect();
        if group.len() < 6 {
            for i in group {
                notes[i].rank = Some(notes[i].strength);
            }
            continue;
        }
        group.sort_by(|&a, &b| notes[a].strength.total_cmp(&notes[b].strength));
        let top = (group.len() - 1) as f64;
        for (place, i) in group.into_iter().enumerate() {
            notes[i].rank = Some(0.35 + 0.65 * (place as f64 / top));
        }
    }
}

fn register_weight(register: &str) -> f64 {
    match register {
        "low" => 1.2,
        "mid" => 1.1,
        _ => 0.9,
    }
}

/// Splits the notes in two by their spectral centroid; the lower cluster is lane 0.
fn assign_lane_hints(notes: &mut [QuantizedNote]) {
    let weighted: Vec<(f64, f64)> = notes.iter().filter_map(|n| n.centroid.map(|c| (c, 0.2 + n.strength))).collect();
    if weighted.len() >= 12 {
        let mut values: Vec<f64> = weighted.iter().map(|w| w.0).collect();
        values.sort_by(f64::total_cmp);
        let mut lo = values[(values.len() as f64 * 0.1).floor() as usize];
        let mut hi = values[(values.len() as f64 * 0.9).floor() as usize];
        for _ in 0..16 {
            let boundary = (lo + hi) / 2.0;
            let (mut lo_sum, mut lo_weight, mut hi_sum, mut hi_weight) = (0.0, 0.0, 0.0, 0.0);
            for &(c, w) in &weighted {
                if c <= boundary {
                    lo_sum += c * w;
                    lo_weight += w;
                } else {
                    hi_sum += c * w;
                    hi_weight += w;
                }
            }
            if lo_weight == 0.0 || hi_weight == 0.0 {
                break;
            }
            let (next_lo, next_hi) = (lo_sum / lo_weight, hi_sum / hi_weight);
            let settled = (next_lo - lo).abs() + (next_hi - hi).abs() < 1e-4;
            lo = next_lo;
            hi = next_hi;
            if settled {
                break;
            }
        }
        if hi - lo >= MIN_CLUSTER_SEPARATION {
            let boundary = (lo + hi) / 2.0;
            for n in notes {
                let Some(c) = n.centroid else { continue };
                if c < boundary - LANE_AMBIGUITY {
                    n.lane_hint = Some(0);
                } else if c > boundary + LANE_AMBIGUITY {
                    n.lane_hint = Some(1);
                }
            }
            return;
        }
    }
    for n in notes {
        if n.low_ratio >= LOW_LANE_BIAS {
            n.lane_hint = Some(0);
        } else if n.high_ratio >= HIGH_LANE_BIAS {
            n.lane_hint = Some(1);
        }
    }
}

/// The notes of `pool` (indices into `notes`) one tier takes: greedy by weighted strength, with a least gap.
fn select_tier(
    notes: &[QuantizedNote],
    pool: &[usize],
    tier: &Tier,
    duration: f64,
    sections: &[Section],
) -> Vec<usize> {
    // `biasedBudget`; the run that makes a chart has no density bias.
    let budget = 8.0f64.max((tier.target_nps * duration.max(1.0) * pow(1.45, 0.0)).floor()) as usize;
    let mean = sections.iter().fold(0.0, |sum, s| sum + s.energy) / sections.len() as f64;

    let mut ranked: Vec<(usize, f64)> = pool
        .iter()
        .map(|&i| {
            let note = &notes[i];
            let priority = note.rank.unwrap_or(note.strength)
                * register_weight(register_of(note))
                * if note.hold_duration.is_some() { 1.25 } else { 1.0 }
                * metric_weight(note)
                * section_weight(sections, mean, note.time);
            (i, priority)
        })
        .collect();
    // Stable, so ties stay in the pool's order.
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

    let mut accepted = Vec::new();
    let mut times: Vec<f64> = Vec::new();
    for (i, _) in ranked {
        if accepted.len() >= budget {
            break;
        }
        let time = notes[i].time;
        let at = times.partition_point(|&t| t < time);
        if (at > 0 && time - times[at - 1] < tier.min_gap) || times.get(at).is_some_and(|&t| t - time < tier.min_gap) {
            continue;
        }
        times.insert(at, time);
        accepted.push(i);
    }
    accepted.sort_by(|&a, &b| notes[a].time.total_cmp(&notes[b].time));
    accepted
}

fn register_of(note: &QuantizedNote) -> &'static str {
    if note.low_ratio >= LOW_LANE_BIAS {
        "low"
    } else if note.high_ratio >= HIGH_LANE_BIAS {
        "high"
    } else {
        "mid"
    }
}

/// Assigns lanes, places holds and makes the slices. Returns them, the notes that survived, and writes each one's lane
/// into `lanes`. With `frozen`, the lanes are the tier above's and a note can only be dropped.
fn build_slices(
    notes: &[QuantizedNote],
    selected: &[usize],
    tier: &Tier,
    random: &mut i32,
    lanes: &mut [usize],
    frozen: bool,
) -> (Vec<Slice>, Vec<usize>) {
    // 1. The lane each sound asks for.
    let mut natural: Vec<usize> = Vec::with_capacity(selected.len());
    for &i in selected {
        let previous = natural.last().copied();
        let lane = if frozen {
            lanes[i]
        } else if let Some(hint) = notes[i].lane_hint {
            hint
        } else if let Some(previous) = previous {
            1 - previous
        } else {
            usize::from(mulberry32(random) >= 0.5)
        };
        natural.push(lane);
    }

    // 2. What two fingers can do.
    let mut slices = Vec::new();
    let mut kept = Vec::new();
    let mut last_time = [f64::NEG_INFINITY; 2];
    let mut hold_end = [f64::NEG_INFINITY; 2];
    let mut run_lane = None;
    let mut run_length = 0;
    let mut holds = 0;
    let hold_budget = (selected.len() as f64 * tier.hold_share).floor() as usize;

    for (i, &index) in selected.iter().enumerate() {
        let note = &notes[index];
        let mut lane = natural[i];
        let since = note.time - last_time[lane];
        let max_run = if since >= tier.lane_min_gap * 1.6 { MAX_SPACED_RUN } else { MAX_JACK_RUN };
        if !frozen && run_lane == Some(lane) && run_length >= max_run {
            lane = 1 - lane;
        }
        if note.time - last_time[lane] < tier.lane_min_gap || note.time < hold_end[lane] {
            let other = 1 - lane;
            if !frozen && note.time - last_time[other] >= tier.lane_min_gap && note.time >= hold_end[other] {
                lane = other;
            } else {
                continue;
            }
        }

        let mut duration = None;
        if let Some(hold) = note.hold_duration
            && holds < hold_budget
        {
            let importance = note.rank.unwrap_or(note.strength);
            let mut limit = note.time + hold;
            for (j, &later) in selected.iter().enumerate().skip(i + 1) {
                let other = &notes[later];
                if other.time >= limit {
                    break;
                }
                if natural[j] == lane && other.rank.unwrap_or(other.strength) >= importance {
                    limit = other.time - tier.lane_min_gap;
                    break;
                }
            }
            let step = note.beat_length / TAIL_DIVISIONS;
            let fitted = ((limit - note.time) / step + 1e-6).floor() * step;
            if fitted >= MIN_HOLD_SECONDS.max(note.beat_length * MIN_HOLD_BEATS) {
                duration = Some(fitted);
                holds += 1;
            }
        }

        slices.push(Slice {
            id: [tier.name, "-", &i.to_string(), "-", &millis(note.time)].concat(),
            time: fixed(note.time, 10_000.0),
            kind: if duration.is_some() { SliceType::Long } else { SliceType::Standard },
            lane: lane as i32,
            quant: Some(if note.off_grid { 16.0 } else { quant_of(note.fraction) }),
            sound: Some(register_of(note).to_owned()),
            duration: duration.map(|d| fixed(d, 10_000.0)),
            ..Slice::default()
        });
        kept.push(index);
        lanes[index] = lane;
        last_time[lane] = note.time;
        if let Some(duration) = duration {
            hold_end[lane] = note.time + duration;
        }
        if run_lane == Some(lane) {
            run_length += 1;
        } else {
            run_lane = Some(lane);
            run_length = 1;
        }
    }
    (slices, kept)
}

/// `Math.round(seconds * 1000)` as a note's id has it.
fn millis(seconds: f64) -> String {
    (round(seconds * 1000.0) as i64).to_string()
}

/// `(start, length)` of the beat a note sits in, from the last of `kept` at or before `time`.
fn beat_frame_at(notes: &[QuantizedNote], kept: &[usize], time: f64) -> Option<(f64, f64)> {
    let best = kept.partition_point(|&i| notes[i].time <= time).saturating_sub(1);
    let near = &notes[*kept.get(best)?];
    (near.beat_length > 0.0).then_some((near.time - near.fraction * near.beat_length, near.beat_length))
}

/// Mines at the rests the chart wants not to be hit. `slices` are in time order.
fn place_mines(
    ordered: &[Slice],
    notes: &[QuantizedNote],
    kept: &[usize],
    tier: &Tier,
    duration: f64,
    random: &mut i32,
) -> Vec<Slice> {
    let budget = (ordered.len() as f64 * tier.mine_share).floor() as usize;
    if budget < 1 || ordered.len() < MINE_RUN_MIN_LENGTH {
        return Vec::new();
    }
    let first = ordered[0].time;
    let last = ordered[ordered.len() - 1].time;
    let any_guard = (tier.min_gap * 2.0).max(0.15);
    let same_guard = tier.lane_min_gap.max(0.18);

    // (time, lane, quant)
    let mut candidates: Vec<(f64, i32, f64)> = Vec::new();

    // 1. The step after a run ends.
    let mut run_start = 0;
    for i in 1..=ordered.len() {
        let beat = beat_frame_at(notes, kept, ordered[i - 1].time).map_or(0.5, |frame| frame.1);
        let gap = ordered.get(i).map_or(f64::INFINITY, |next| next.time - ordered[i - 1].time);
        if gap <= beat * MINE_RUN_MAX_GAP_BEATS {
            continue;
        }
        let run = i - run_start;
        run_start = i;
        if run < MINE_RUN_MIN_LENGTH {
            continue;
        }
        let (tail, before) = (&ordered[i - 1], &ordered[i - 2]);
        let step = tail.time - before.time;
        if step.is_nan() || step <= 0.0 {
            continue;
        }
        let lane = if tail.lane == before.lane { tail.lane } else { 1 - tail.lane };
        let time = fixed(tail.time + step, 10_000.0);
        let fraction = beat_frame_at(notes, kept, time).map_or(0.0, |(start, length)| ((time - start) / length) % 1.0);
        candidates.push((time, lane, quant_of(if fraction < 0.0 { fraction + 1.0 } else { fraction })));
    }

    // 2. The downbeat a syncopation skips.
    for slice in ordered {
        if slice.quant.is_none_or(|q| q == 1.0) {
            continue;
        }
        let Some((start, _)) = beat_frame_at(notes, kept, slice.time) else { continue };
        let time = fixed(start, 10_000.0);
        if time >= slice.time {
            continue;
        }
        candidates.push((time, slice.lane, 1.0));
    }

    // 3. Refusal.
    candidates.retain(|&(time, lane, _)| {
        time >= MINE_LEAD_IN_SECONDS.max(first)
            && time <= last.min(duration)
            && !ordered.iter().any(|slice| {
                let distance = (slice.time - time).abs();
                distance < any_guard || (slice.lane == lane && distance < same_guard)
            })
            && !ordered.iter().any(|hold| {
                let length = hold.duration.unwrap_or(0.0);
                hold.kind == SliceType::Long
                    && length > 0.0
                    && hold.lane == lane
                    && time >= hold.time - same_guard
                    && time <= hold.time + length + same_guard
            })
    });
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut deduped: Vec<(f64, i32, f64)> = Vec::new();
    for candidate in candidates {
        if deduped.last().is_some_and(|previous| candidate.0 - previous.0 < any_guard) {
            continue;
        }
        deduped.push(candidate);
    }
    if deduped.is_empty() {
        return Vec::new();
    }

    // 4. Spread, then spend the budget.
    let stride = 1.0f64.max(deduped.len() as f64 / budget as f64);
    let offset = mulberry32(random) * stride;
    let mut picked: Vec<(f64, i32, f64)> = Vec::new();
    let mut i = 0;
    while picked.len() < budget {
        let index = (offset + i as f64 * stride).floor() as usize;
        i += 1;
        let Some(&candidate) = deduped.get(index) else { break };
        if picked.last().is_some_and(|previous| candidate.0 - previous.0 < MINE_MIN_SPACING_SECONDS) {
            continue;
        }
        picked.push(candidate);
    }
    picked
        .into_iter()
        .enumerate()
        .map(|(index, (time, lane, quant))| Slice {
            id: [CHART_MINE_ID_PREFIX, tier.name, "-", &index.to_string(), "-", &millis(time)].concat(),
            time,
            kind: SliceType::Bomb,
            lane,
            quant: Some(quant),
            ..Slice::default()
        })
        .collect()
}

/// The four difficulties' slices, and how many notes (mines aside) each has, from expert down to easy.
pub struct ChartResult {
    pub slices: Vec<(String, Vec<Slice>)>,
    pub note_counts: Vec<(&'static str, usize)>,
}

pub fn build_charts(mut notes: Vec<QuantizedNote>, duration: f64, seed: &str, sections: &[Section]) -> ChartResult {
    assign_ranks(&mut notes);
    assign_lane_hints(&mut notes);

    let mut pool: Vec<usize> = (0..notes.len()).collect();
    let mut lanes = vec![0; notes.len()];
    let mut result = ChartResult { slices: Vec::new(), note_counts: Vec::new() };
    for (at, tier) in TIERS.iter().enumerate() {
        let selected = select_tier(&notes, &pool, tier, duration, sections);
        let mut random = seed_state(&[seed, ":", tier.name].concat());
        let (mut slices, kept) = build_slices(&notes, &selected, tier, &mut random, &mut lanes, at > 0);
        // A stream of its own, so that mines move no note.
        let mut random = seed_state(&[seed, ":", tier.name, ":mines"].concat());
        let mines = place_mines(&slices, &notes, &kept, tier, duration, &mut random);
        result.note_counts.push((tier.name, slices.len()));
        slices.extend(mines);
        slices.sort_by(|a, b| a.time.total_cmp(&b.time));
        result.slices.push((tier.name.to_owned(), slices));
        pool = kept;
    }
    result
}
