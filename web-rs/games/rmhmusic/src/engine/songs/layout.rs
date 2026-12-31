//! `songs/layout.ts`: where everything on a song's score goes.

use serde::Serialize;

use super::score::{Printed, ScoreNote, Song, Version, natural_of, notes_of};
use crate::engine::learn::staff_card_layout::{CARD_GAP, CARD_TOP, HEAD_RX, card_y};
use crate::engine::theory::clef::{Clef, clef_step, ledger_steps};
use crate::engine::theory::fretboard::{FretPosition, MAX_FRET, positions_of};

/// CSS pixels per layout unit.
pub const UNIT_PX: f64 = 1.1;
/// The score window's height (units).
pub const WINDOW_H: f64 = 324.0;
pub const STAFF_TOP: f64 = CARD_TOP;
pub const STAFF_BOTTOM: f64 = CARD_TOP + 4.0 * CARD_GAP;
pub const TAB_TOP: f64 = 114.0;
pub const TAB_GAP: f64 = 8.0;
pub const NOW_Y: f64 = 17.0;
pub const MARK_Y: f64 = 10.0;
pub const JUSTIFY_LAST: f64 = 0.7;

const GAP: f64 = CARD_GAP;
const RX: f64 = HEAD_RX;
const EDGE: f64 = 4.0;
const STEM: f64 = 3.5 * GAP;
const BAR_LEAD: f64 = 10.0;
const ACC_W: f64 = 11.0;
const CLEF_W: f64 = 38.0;
const KEY_ACC_W: f64 = 9.0;
const TIME_W: f64 = 18.0;
const MIN_SQUEEZE: f64 = 0.5;
const LEDGER_HALF: f64 = 11.0;
const FLAG_W: f64 = 8.0;

/// A system's height (units): the staff, or the staff and the tab.
pub fn system_h(version: Version) -> f64 {
    if version == Version::Guitar { 162.0 } else { 108.0 }
}

/// Room a note of this many beats takes after its head.
pub fn note_width(beats: f64) -> f64 {
    12.0 + 12.0 * beats
}

/// The lowest fret that sounds the pitch (`songs/fingering.ts`).
pub fn finger_for(sounding: i32) -> Option<FretPosition> {
    positions_of(sounding, MAX_FRET).into_iter().reduce(|best, p| if p.fret < best.fret { p } else { best })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Stem {
    pub x: f64,
    pub y1: f64,
    pub y2: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Accidental {
    pub x: f64,
    pub y: f64,
    pub kind: Printed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Ledger {
    pub y: f64,
    pub x0: f64,
    pub x1: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct TabMark {
    pub string: i32,
    pub fret: i32,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LaidNote {
    pub index: usize,
    pub bar: usize,
    pub written: i32,
    pub x: f64,
    pub y: f64,
    pub step: i32,
    pub filled: bool,
    pub stem: Option<Stem>,
    pub flag: bool,
    pub dot: Option<Point>,
    pub accidental: Option<Accidental>,
    pub ledgers: Vec<Ledger>,
    pub tab: Option<TabMark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct KeySign {
    pub x: f64,
    pub y: f64,
    pub kind: Printed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct TimeSig {
    pub x: f64,
    pub beats: f64,
    pub unit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Beam {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct System {
    pub index: usize,
    pub top: f64,
    pub first_bar: usize,
    pub last_bar: usize,
    pub header_end: f64,
    pub key_sig: Vec<KeySign>,
    pub time_sig: Option<TimeSig>,
    pub bar_lines: Vec<f64>,
    #[serde(rename = "final")]
    pub is_final: bool,
    pub right: f64,
    pub notes: Vec<LaidNote>,
    pub beams: Vec<Beam>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub version: Version,
    pub width: f64,
    pub systems: Vec<System>,
    /// Every note's system, by note index.
    pub system_of: Vec<usize>,
    pub height: f64,
}

struct BarPlan {
    bar: usize,
    notes: Vec<ScoreNote>,
    fixed: f64,
    flex: f64,
}

fn header_width(keys: usize, first: bool) -> f64 {
    CLEF_W + keys as f64 * KEY_ACC_W + if first { TIME_W } else { 0.0 }
}

/// The staff step of each key-signature sign, per clef.
fn key_step(bass: bool, sharp: bool, letter: &str) -> i32 {
    let step = match (sharp, letter) {
        (true, "F") => 8,
        (true, "C") => 5,
        (true, "G") => 9,
        (false, "B") => 4,
        (false, "E") => 7,
        (false, "A") => 3,
        _ => return 0,
    };
    if bass { step - 2 } else { step }
}

/// The onset (beats) of a bar's first beat.
fn bar_start(song: &Song, bar: usize) -> f64 {
    if song.pickup > 0.0 {
        return if bar == 0 {
            song.pickup - song.beats_per_bar
        } else {
            song.pickup + (bar as f64 - 1.0) * song.beats_per_bar
        };
    }
    bar as f64 * song.beats_per_bar
}

fn stem_of(x: f64, y: f64, up: bool) -> Stem {
    if up {
        Stem { x: x + RX - 0.6, y1: y - 1.0, y2: y - STEM }
    } else {
        Stem { x: x - RX + 0.6, y1: y + 1.0, y2: y + STEM }
    }
}

pub fn score_layout(song: &Song, version: Version, width: f64) -> Layout {
    let all = notes_of(song);
    // Two eighths in one beat of one bar share a beam; any other eighth takes a flag.
    let beat_of = |n: &ScoreNote| (n.onset - bar_start(song, n.bar) + 1e-9).floor();
    let mut pairs = vec![false; all.len()];
    let mut lone = vec![false; all.len()];
    let mut i = 0;
    while i < all.len() {
        let a = &all[i];
        if a.beats == 0.5 {
            match all.get(i + 1) {
                Some(b) if b.beats == 0.5 && b.bar == a.bar && beat_of(a) == beat_of(b) => {
                    pairs[i] = true;
                    i += 1;
                }
                _ => lone[i] = true,
            }
        }
        i += 1;
    }
    let room_of = |n: &ScoreNote| note_width(n.beats) + if lone[n.index] { FLAG_W } else { 0.0 };
    let bars: Vec<BarPlan> = (0..song.bars.len())
        .map(|b| {
            let notes: Vec<ScoreNote> = all.iter().filter(|n| n.bar == b).copied().collect();
            let acc = notes.iter().filter(|n| n.printed.is_some()).count();
            let flex = notes.iter().fold(0.0, |sum, n| sum + room_of(n));
            BarPlan { bar: b, notes, fixed: BAR_LEAD + acc as f64 * ACC_W, flex }
        })
        .collect();
    let right = (EDGE + 1.0).max(width - EDGE);
    let signature = song.key.signature();
    let keys = signature.len();

    let mut groups: Vec<Vec<BarPlan>> = Vec::new();
    let mut current: Vec<BarPlan> = Vec::new();
    let mut used = 0.0;
    for plan in bars {
        let start = EDGE + header_width(keys, groups.is_empty());
        let need = plan.fixed + plan.flex;
        if !current.is_empty() && start + used + need > right {
            groups.push(std::mem::take(&mut current));
            used = 0.0;
        }
        current.push(plan);
        used += need;
    }
    if !current.is_empty() {
        groups.push(current);
    }

    let h = system_h(version);
    let bass = version.bass();
    let clef = if bass { Clef::Bass } else { Clef::Treble };
    let mut system_of = vec![0; all.len()];
    let count = groups.len();
    let systems: Vec<System> = groups
        .iter()
        .enumerate()
        .map(|(s, group)| {
            let first = s == 0;
            let last = s == count - 1;
            let key_sig = signature
                .iter()
                .enumerate()
                .map(|(i, &(letter, alter))| KeySign {
                    x: EDGE + CLEF_W + i as f64 * KEY_ACC_W + KEY_ACC_W / 2.0,
                    y: card_y(key_step(bass, alter > 0, letter.name())),
                    kind: if alter > 0 { Printed::Sharp } else { Printed::Flat },
                })
                .collect();
            let header_end = EDGE + header_width(keys, first);
            let time_sig =
                first.then_some(TimeSig { x: header_end - TIME_W / 2.0, beats: song.beats_per_bar, unit: 4 });
            let fixed = group.iter().fold(0.0, |sum, p| sum + p.fixed);
            let flex = group.iter().fold(0.0, |sum, p| sum + p.flex);
            let room = right - header_end - fixed;
            let fill = (fixed + flex) / (right - header_end);
            let justify = !last || fill >= JUSTIFY_LAST;
            let mut stretch = if flex > 0.0 { room / flex } else { 1.0 };
            if !justify {
                stretch = stretch.min(1.0);
            }
            stretch = stretch.max(MIN_SQUEEZE);

            let mut notes: Vec<LaidNote> = Vec::new();
            let mut bar_lines = Vec::new();
            let mut x = header_end;
            for plan in group {
                x += BAR_LEAD;
                for n in &plan.notes {
                    if n.printed.is_some() {
                        x += ACC_W;
                    }
                    let head_x = x + RX + 1.0;
                    let step = clef_step(clef, natural_of(n));
                    let y = card_y(step);
                    let up = step < 4;
                    let dotted = n.beats == 1.5 || n.beats == 3.0;
                    let fret =
                        if version == Version::Guitar { finger_for(Version::Guitar.sounding(n.written)) } else { None };
                    notes.push(LaidNote {
                        index: n.index,
                        bar: n.bar,
                        written: n.written,
                        x: head_x,
                        y,
                        step,
                        filled: n.beats < 2.0,
                        stem: (n.beats < 4.0).then(|| stem_of(head_x, y, up)),
                        flag: false,
                        dot: dotted.then_some(Point {
                            x: head_x + RX + 3.5,
                            y: if step % 2 == 0 { y - GAP / 2.0 } else { y },
                        }),
                        accidental: n.printed.map(|kind| Accidental { x: head_x - RX - 6.0, y, kind }),
                        ledgers: ledger_steps(step)
                            .into_iter()
                            .map(|ls| Ledger { y: card_y(ls), x0: head_x - LEDGER_HALF, x1: head_x + LEDGER_HALF })
                            .collect(),
                        tab: fret.map(|f| TabMark {
                            string: f.string,
                            fret: f.fret,
                            y: TAB_TOP + f64::from(5 - f.string) * TAB_GAP,
                        }),
                    });
                    system_of[n.index] = s;
                    x += room_of(n) * stretch;
                }
                bar_lines.push(right.min(x));
            }
            if (justify || stretch < 1.0)
                && let Some(end) = bar_lines.last_mut()
            {
                *end = right;
            }

            let mut beams = Vec::new();
            let mut i = 0;
            while i < notes.len() {
                let index = notes[i].index;
                if lone[index] {
                    notes[i].flag = true;
                } else if pairs[index] && i + 1 < notes.len() && notes[i].stem.is_some() && notes[i + 1].stem.is_some()
                {
                    let up = f64::from(notes[i].step + notes[i + 1].step) / 2.0 < 4.0;
                    let sa = stem_of(notes[i].x, notes[i].y, up);
                    let sb = stem_of(notes[i + 1].x, notes[i + 1].y, up);
                    let beam_y = if up { sa.y2.min(sb.y2) } else { sa.y2.max(sb.y2) };
                    notes[i].stem = Some(Stem { y2: beam_y, ..sa });
                    notes[i + 1].stem = Some(Stem { y2: beam_y, ..sb });
                    beams.push(Beam { x1: sa.x, y1: beam_y, x2: sb.x, y2: beam_y });
                    i += 1;
                }
                i += 1;
            }

            System {
                index: s,
                top: s as f64 * h,
                first_bar: group.first().map_or(0, |p| p.bar),
                last_bar: group.last().map_or(0, |p| p.bar),
                header_end,
                key_sig,
                time_sig,
                right: bar_lines.last().copied().unwrap_or(right),
                bar_lines,
                is_final: last,
                notes,
                beams,
            }
        })
        .collect();
    let height = systems.len() as f64 * h;
    Layout { version, width, systems, system_of, height }
}
