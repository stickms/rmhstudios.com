//! `learn/staff-card-layout.ts`: where everything on a flashcard's staff goes, and the sight reading sheet.

use std::sync::LazyLock;

use kit::js::short;

use crate::engine::content::spelling::{KeyCardKey, key_signature_of};
use crate::engine::theory::clef::{Clef, clef_step, ledger_steps};
use crate::engine::theory::key_signatures::{Accidental, signature_positions};

pub const CARD_W: f64 = 200.0;
pub const CARD_H: f64 = 102.0;
pub const CARD_GAP: f64 = 10.0;
pub const CARD_TOP: f64 = 32.0;
pub const CARD_NOTE_X: f64 = 122.0;
pub const CARD_MIN_STEP: i32 = -4;
pub const CARD_MAX_STEP: i32 = 12;
pub const CARD_LOW_MIN_STEP: i32 = -7;
pub const CARD_LOW_H: f64 = 117.0;
const STEM: f64 = 3.5 * CARD_GAP;
pub const HEAD_RX: f64 = 6.6;
pub const HEAD_RY: f64 = 4.6;

pub fn card_y(step: i32) -> f64 {
    CARD_TOP + 4.0 * CARD_GAP - f64::from(step) * CARD_GAP / 2.0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stem {
    pub x: f64,
    pub y1: f64,
    pub y2: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardLayout {
    pub step: i32,
    pub note_y: f64,
    pub ledger_ys: Vec<f64>,
    pub stem: Stem,
}

/// A card's marks. `min_step` is `CARD_MIN_STEP`, or `CARD_LOW_MIN_STEP` on the low card.
pub fn card_layout(clef: Clef, midi: i32, min_step: i32) -> CardLayout {
    let step = clef_step(clef, midi).max(min_step).min(CARD_MAX_STEP);
    let note_y = card_y(step);
    let stem = if step < 4 {
        Stem { x: CARD_NOTE_X + HEAD_RX - 0.6, y1: note_y - 1.0, y2: note_y - STEM }
    } else {
        Stem { x: CARD_NOTE_X - HEAD_RX + 0.6, y1: note_y + 1.0, y2: note_y + STEM }
    };
    CardLayout { step, note_y, ledger_ys: ledger_steps(step).into_iter().map(card_y).collect(), stem }
}

const BOW: [f64; 5] = [0.35, -0.45, 0.25, -0.3, 0.4];
const TILT: [f64; 5] = [-0.25, 0.2, -0.1, 0.3, -0.2];

/// `Number(n.toFixed(2))`.
fn fixed(n: f64) -> f64 {
    // An exact half goes away from zero in script, and to even in `format!`.
    if (n * 8.0).fract() == 0.0 && (n * 100.0).fract() != 0.0 {
        return (n.abs() * 100.0 + 0.5).floor() / 100.0 * n.signum();
    }
    format!("{n:.2}").parse().unwrap_or(n)
}

fn f(n: f64) -> String {
    short(fixed(n))
}

/// One staff line, 0 (top) to 4, as a gently bowed path.
pub fn ruled_line(i: i32, x0: f64, x1: f64) -> String {
    let y = CARD_TOP + f64::from(i) * CARD_GAP;
    let k = i.rem_euclid(5) as usize;
    let (ya, yb) = (y - TILT[k], y + TILT[k]);
    let mx = (x0 + x1) / 2.0;
    format!("M {} {} Q {} {} {} {}", short(x0), f(ya), f(mx), f(y + BOW[k] * 2.0), short(x1), f(yb))
}

/// A ledger line at `y`, centred on the note at `x`.
pub fn ledger_line(y: f64, n: usize, x: f64) -> String {
    let t = if n.is_multiple_of(2) { 0.35 } else { -0.3 };
    format!("M {} {} L {} {}", short(x - 12.0), f(y + t), short(x + 12.0), f(y - t))
}

type Pt = [f64; 3];

/// Uniform Catmull-Rom through [x, y, width] points.
fn spline(pts: &[Pt], per: usize) -> Vec<Pt> {
    let mut out = Vec::new();
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        for k in 0..per {
            let t = k as f64 / per as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            let cr = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            let e = t * t * (3.0 - 2.0 * t);
            out.push([cr(p0[0], p1[0], p2[0], p3[0]), cr(p0[1], p1[1], p2[1], p3[1]), p1[2] + (p2[2] - p1[2]) * e]);
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// The filled outline of a stroke whose pen width varies along it, scaled and moved into place.
pub fn ribbon(pts: &[Pt], per: usize, x: f64, y: f64, s: f64) -> String {
    let line = spline(pts, per);
    let mut left = Vec::new();
    let mut right = Vec::new();
    for i in 0..line.len() {
        let a = line[i.saturating_sub(1)];
        let b = line[(i + 1).min(line.len() - 1)];
        let mut dx = b[0] - a[0];
        let mut dy = b[1] - a[1];
        let len = Some(dx.hypot(dy)).filter(|&l| l != 0.0).unwrap_or(1.0);
        dx /= len;
        dy /= len;
        let h = line[i][2] / 2.0;
        left.push((line[i][0] - dy * h, line[i][1] + dx * h));
        right.push((line[i][0] + dy * h, line[i][1] - dx * h));
    }
    right.reverse();
    let ring: Vec<String> =
        left.iter().chain(&right).map(|&(px, py)| format!("{} {}", f(x + px * s), f(y + py * s))).collect();
    format!("M{}Z", ring.join("L"))
}

/// The treble clef in staff spaces; the spiral curls round the G line.
const TREBLE_STROKE: [Pt; 23] = [
    [0.3, 3.1, 0.06],
    [0.6, 2.76, 0.14],
    [0.34, 2.2, 0.22],
    [-0.32, 2.18, 0.3],
    [-0.84, 2.86, 0.42],
    [-0.64, 3.8, 0.42],
    [0.12, 4.24, 0.34],
    [0.88, 3.88, 0.28],
    [1.1, 3.0, 0.3],
    [0.8, 2.02, 0.38],
    [0.12, 1.08, 0.42],
    [-0.36, 0.1, 0.34],
    [-0.34, -0.9, 0.2],
    [-0.06, -1.66, 0.13],
    [0.32, -1.96, 0.11],
    [0.6, -1.64, 0.12],
    [0.56, -0.98, 0.13],
    [0.32, -0.28, 0.14],
    [0.2, 1.4, 0.15],
    [0.13, 3.4, 0.16],
    [0.07, 5.0, 0.15],
    [-0.12, 5.6, 0.13],
    [-0.56, 5.68, 0.09],
];

/// The bass clef, from the ball on the F line.
const BASS_STROKE: [Pt; 10] = [
    [0.05, 0.95, 0.5],
    [0.1, 0.4, 0.2],
    [0.6, -0.04, 0.24],
    [1.3, 0.02, 0.34],
    [1.86, 0.55, 0.42],
    [1.98, 1.4, 0.44],
    [1.72, 2.3, 0.38],
    [1.14, 3.1, 0.28],
    [0.36, 3.72, 0.15],
    [-0.24, 4.02, 0.05],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClefGlyph {
    pub path: String,
    pub dots: Vec<Dot>,
}

fn glyph(clef: Clef) -> ClefGlyph {
    let x = match clef {
        Clef::Treble => 24.0,
        Clef::Bass => 14.0,
    };
    let s = CARD_GAP;
    let at = |dx: f64, dy: f64, r: f64| Dot { cx: fixed(x + dx * s), cy: fixed(CARD_TOP + dy * s), r: fixed(r * s) };
    match clef {
        Clef::Treble => {
            ClefGlyph { path: ribbon(&TREBLE_STROKE, 24, x, CARD_TOP, s), dots: vec![at(-0.5, 5.18, 0.36)] }
        }
        Clef::Bass => ClefGlyph {
            path: ribbon(&BASS_STROKE, 24, x, CARD_TOP, s),
            dots: vec![at(0.18, 1.0, 0.36), at(2.6, 0.5, 0.17), at(2.6, 1.5, 0.17)],
        },
    }
}

static TREBLE_GLYPH: LazyLock<ClefGlyph> = LazyLock::new(|| glyph(Clef::Treble));
static BASS_GLYPH: LazyLock<ClefGlyph> = LazyLock::new(|| glyph(Clef::Bass));

/// `CLEF_GLYPHS[clef]`, built once.
pub fn clef_glyph(clef: Clef) -> &'static ClefGlyph {
    match clef {
        Clef::Treble => &TREBLE_GLYPH,
        Clef::Bass => &BASS_GLYPH,
    }
}

/// A written note: the natural it sits on and the accidental printed before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SheetNote {
    pub written: i32,
    pub accidental: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetHead {
    pub x: f64,
    pub y: f64,
    pub step: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetAccidental {
    pub x: f64,
    pub y: f64,
    pub kind: Accidental,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetLedger {
    pub y: f64,
    pub x0: f64,
    pub x1: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetLayout {
    pub heads: Vec<SheetHead>,
    pub accidentals: Vec<SheetAccidental>,
    pub ledgers: Vec<SheetLedger>,
    pub stems: Vec<Stem>,
    /// The "now" mark's tip, x and y (a bar only).
    pub now: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrangement {
    Chord,
    Bar,
}

pub const BAR_X: [f64; 4] = [66.0, 100.0, 134.0, 168.0];
const SECOND_OFFSET: f64 = 2.0 * HEAD_RX - 1.2;
const ACC_GAP: f64 = HEAD_RX + 7.0;
const ACC_COLUMN: f64 = 11.5;
const ACC_CLEAR_STEPS: i32 = 6;
const LEDGER_HALF: f64 = 12.0;
const NOW_Y: f64 = 10.0;

fn stem_for(x: f64, steps: &[i32]) -> Stem {
    let lo = steps.iter().copied().min().unwrap_or(0);
    let hi = steps.iter().copied().max().unwrap_or(0);
    if f64::from(lo + hi) / 2.0 < 4.0 {
        Stem { x: x + HEAD_RX - 0.6, y1: card_y(lo) - 1.0, y2: card_y(hi) - STEM }
    } else {
        Stem { x: x - HEAD_RX + 0.6, y1: card_y(hi) + 1.0, y2: card_y(lo) + STEM }
    }
}

struct Placed {
    step: i32,
    y: f64,
    accidental: i32,
}

fn place_accidentals(notes: &[Placed], x: f64) -> Vec<SheetAccidental> {
    let mut columns: Vec<Vec<i32>> = Vec::new();
    let mut out = Vec::new();
    let mut marked: Vec<&Placed> = notes.iter().filter(|n| n.accidental != 0).collect();
    marked.sort_by_key(|n| -n.step);
    for nt in marked {
        let col = columns.iter().position(|c| c.iter().all(|s| (s - nt.step).abs() >= ACC_CLEAR_STEPS)).unwrap_or_else(
            || {
                columns.push(Vec::new());
                columns.len() - 1
            },
        );
        columns[col].push(nt.step);
        let kind = if nt.accidental > 0 { Accidental::Sharp } else { Accidental::Flat };
        out.push(SheetAccidental { x: x - col as f64 * ACC_COLUMN, y: nt.y, kind });
    }
    out
}

pub fn sheet_layout(
    clef: Clef,
    notes: &[SheetNote],
    arrangement: Arrangement,
    now: Option<usize>,
    min_step: i32,
) -> SheetLayout {
    let placed: Vec<Placed> = notes
        .iter()
        .map(|nt| {
            let step = clef_step(clef, nt.written).max(min_step).min(CARD_MAX_STEP);
            Placed { step, y: card_y(step), accidental: nt.accidental }
        })
        .collect();
    if arrangement == Arrangement::Bar {
        let last_x = BAR_X[BAR_X.len() - 1];
        let heads: Vec<SheetHead> = placed
            .iter()
            .enumerate()
            .map(|(i, p)| SheetHead { x: BAR_X.get(i).copied().unwrap_or(last_x), y: p.y, step: p.step })
            .collect();
        return SheetLayout {
            accidentals: placed
                .iter()
                .zip(&heads)
                .flat_map(|(p, h)| place_accidentals(std::slice::from_ref(p), h.x - ACC_GAP))
                .collect(),
            ledgers: heads
                .iter()
                .flat_map(|h| {
                    ledger_steps(h.step).into_iter().map(|s| SheetLedger {
                        y: card_y(s),
                        x0: h.x - LEDGER_HALF + 1.0,
                        x1: h.x + LEDGER_HALF - 1.0,
                    })
                })
                .collect(),
            stems: heads.iter().map(|h| stem_for(h.x, &[h.step])).collect(),
            now: now.and_then(|at| heads.get(at)).map(|h| (h.x, NOW_Y)),
            heads,
        };
    }
    if placed.is_empty() {
        return SheetLayout::default();
    }
    let steps: Vec<i32> = placed.iter().map(|p| p.step).collect();
    let stem = stem_for(CARD_NOTE_X, &steps);
    let up = stem.x > CARD_NOTE_X;
    // Walk from the stem's root end; a note a second from the last unshifted one moves aside.
    let mut order: Vec<(usize, i32)> = steps.iter().copied().enumerate().collect();
    order.sort_by_key(|&(_, step)| if up { step } else { -step });
    let mut shift = vec![0.0; placed.len()];
    let mut last_step: Option<i32> = None;
    for (i, step) in order {
        if last_step.is_some_and(|last| (step - last).abs() == 1) {
            shift[i] = if up { SECOND_OFFSET } else { -SECOND_OFFSET };
            last_step = None;
        } else {
            last_step = Some(step);
        }
    }
    let heads: Vec<SheetHead> =
        placed.iter().zip(&shift).map(|(p, dx)| SheetHead { x: CARD_NOTE_X + dx, y: p.y, step: p.step }).collect();
    let min_x = heads.iter().fold(f64::INFINITY, |m, h| m.min(h.x));
    let max_x = heads.iter().fold(f64::NEG_INFINITY, |m, h| m.max(h.x));
    let mut ledgers: Vec<i32> = ledger_steps(steps.iter().copied().min().unwrap_or(0));
    for s in ledger_steps(steps.iter().copied().max().unwrap_or(0)) {
        if !ledgers.contains(&s) {
            ledgers.push(s);
        }
    }
    SheetLayout {
        accidentals: place_accidentals(&placed, min_x - ACC_GAP),
        ledgers: ledgers
            .into_iter()
            .map(|s| SheetLedger { y: card_y(s), x0: min_x - LEDGER_HALF, x1: max_x + LEDGER_HALF })
            .collect(),
        stems: vec![stem],
        now: None,
        heads,
    }
}

/// A sheet's ledger line, tilted like a card's.
pub fn sheet_ledger_line(l: SheetLedger, n: usize) -> String {
    let t = if n.is_multiple_of(2) { 0.35 } else { -0.3 };
    format!("M {} {} L {} {}", f(l.x0), f(l.y + t), f(l.x1), f(l.y - t))
}

/// A pencilled sharp centred on (x, y).
pub fn sharp_path(x: f64, y: f64) -> String {
    [
        format!("M {} {} L {} {}", f(x - 2.0), f(y - 8.5), f(x - 2.2), f(y + 9.0)),
        format!("M {} {} L {} {}", f(x + 2.2), f(y - 9.5), f(x + 2.0), f(y + 8.0)),
        format!("M {} {} L {} {}", f(x - 4.6), f(y - 1.6), f(x + 4.6), f(y - 4.0)),
        format!("M {} {} L {} {}", f(x - 4.6), f(y + 4.0), f(x + 4.6), f(y + 1.6)),
    ]
    .join(" ")
}

/// A pencilled flat centred on (x, y).
pub fn flat_path(x: f64, y: f64) -> String {
    format!(
        "M {} {} L {} {} C {} {} {} {} {} {}",
        f(x - 2.5),
        f(y - 12.0),
        f(x - 2.6),
        f(y + 4.5),
        f(x + 5.0),
        f(y + 0.5),
        f(x + 4.0),
        f(y - 5.5),
        f(x - 2.55),
        f(y - 0.8)
    )
}

pub const CARD_ACC_X: f64 = CARD_NOTE_X - (HEAD_RX + 7.0);
const KEY_SIG_X0: f64 = 46.0;
const KEY_SIG_DX: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeySignSign {
    pub kind: Accidental,
    pub x: f64,
    pub y: f64,
}

/// The signs of a key signature on `clef`, left to right.
pub fn key_signature_layout(clef: Clef, key: KeyCardKey) -> Vec<KeySignSign> {
    let sig = key_signature_of(key);
    let Some(kind) = sig.accidental else { return Vec::new() };
    signature_positions(sig, clef)
        .into_iter()
        .enumerate()
        .map(|(i, midi)| KeySignSign { kind, x: KEY_SIG_X0 + i as f64 * KEY_SIG_DX, y: card_y(clef_step(clef, midi)) })
        .collect()
}

/// The "now" mark, tip at (x, y).
pub fn now_mark_path(x: f64, y: f64) -> String {
    format!("M {} {} L {} {} L {} {}", f(x - 4.0), f(y - 4.0), f(x), f(y), f(x + 4.2), f(y - 3.8))
}
