//! `lib/rmhmusic/score/layout.ts`: where a score's systems and events are for a width.

use serde::Serialize;

use super::melody::{event_beats, head_midi};
use super::schema::{Clef, Display, Event, NoteHead, ScoreDoc, Tab};

pub const STAFF_LINE_GAP: f64 = 10.0;
pub const STAFF_PAD_TOP: f64 = 44.0;
pub const STAFF_PAD_BOTTOM: f64 = 26.0;
pub const STAFF_BLOCK_H: f64 = STAFF_PAD_TOP + 4.0 * STAFF_LINE_GAP + STAFF_PAD_BOTTOM;
pub const TAB_PAD_TOP: f64 = 14.0;
pub const TAB_PAD_BOTTOM: f64 = 14.0;
pub const BLOCK_GAP: f64 = 8.0;
pub const SYSTEM_GAP: f64 = 18.0;
pub const SIDE_PAD: f64 = 8.0;

const MIN_WIDTH: f64 = 240.0;
const MIN_MEASURE_W: f64 = 70.0;
const CLEF_W: f64 = 44.0;
const TIME_W: f64 = 30.0;
const KEY_W_PER_ACCIDENTAL: f64 = 11.0;
const EVENT_BASE_W: f64 = 28.0;
const EVENT_W_PER_BEAT: f64 = 10.0;
const CONTENT_PAD: f64 = 12.0;
/// A last system fuller than this is stretched like the others.
const STRETCH_LAST_FROM: f64 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct EventBox {
    pub measure: usize,
    pub event: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub system: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct MeasureLayout {
    pub index: usize,
    pub x: f64,
    pub width: f64,
    /// Taken by the clef, key and time signature at the start.
    pub prefix: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLayout {
    pub index: usize,
    pub y: f64,
    pub height: f64,
    pub staff_top: Option<f64>,
    pub tab_top: Option<f64>,
    pub measures: Vec<MeasureLayout>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreLayout {
    pub width: f64,
    pub height: f64,
    pub systems: Vec<SystemLayout>,
    pub event_boxes: Vec<EventBox>,
}

pub fn event_weight(e: &Event) -> f64 {
    EVENT_BASE_W + EVENT_W_PER_BEAT * event_beats(e).min(4.0)
}

fn events(doc: &ScoreDoc, m: usize) -> &[Event] {
    doc.measures.get(m).map_or(&[], |x| &x.events)
}

fn prefix_width(doc: &ScoreDoc, measure: usize, first: bool) -> f64 {
    if !first {
        return 0.0;
    }
    let keys = f64::from(doc.meta.fifths.abs()) * KEY_W_PER_ACCIDENTAL;
    CLEF_W + keys + if measure == 0 { TIME_W } else { 0.0 }
}

fn natural_width(doc: &ScoreDoc, m: usize) -> f64 {
    let sum = events(doc, m).iter().fold(0.0, |sum, e| sum + event_weight(e));
    MIN_MEASURE_W.max(CONTENT_PAD * 2.0 + sum)
}

/// The staff's height, the tab's and both together.
fn block_heights(doc: &ScoreDoc) -> (f64, f64, f64) {
    let staff = if doc.meta.display == Display::Tab { 0.0 } else { STAFF_BLOCK_H };
    let tab = if doc.meta.display == Display::Staff {
        0.0
    } else {
        TAB_PAD_TOP + (doc.meta.tuning.len() as f64 - 1.0) * STAFF_LINE_GAP + TAB_PAD_BOTTOM
    };
    let gap = if staff > 0.0 && tab > 0.0 { BLOCK_GAP } else { 0.0 };
    (staff, tab, staff + tab + gap)
}

pub fn layout_score(doc: &ScoreDoc, width: f64) -> ScoreLayout {
    let total = MIN_WIDTH.max(width.floor());
    let usable = total - SIDE_PAD * 2.0;
    let (staff, tab, system_height) = block_heights(doc);

    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut line: Vec<usize> = Vec::new();
    let mut used = 0.0;
    for m in 0..doc.measures.len() {
        let w = natural_width(doc, m) + prefix_width(doc, m, line.is_empty());
        if !line.is_empty() && used + w > usable {
            lines.push(std::mem::take(&mut line));
            used = 0.0;
        }
        used += natural_width(doc, m) + prefix_width(doc, m, line.is_empty());
        line.push(m);
    }
    if !line.is_empty() {
        lines.push(line);
    }

    let mut systems = Vec::new();
    let mut boxes = Vec::new();
    let mut y = 0.0;
    for (s, ms) in lines.iter().enumerate() {
        let naturals: Vec<f64> =
            ms.iter().enumerate().map(|(i, &m)| natural_width(doc, m) + prefix_width(doc, m, i == 0)).collect();
        let natural = naturals.iter().fold(0.0, |a, b| a + b);
        let last = s == lines.len() - 1;
        let stretch = if last && natural < usable * STRETCH_LAST_FROM { 1.0 } else { usable / natural };
        let mut x = SIDE_PAD;
        let measures: Vec<MeasureLayout> = ms
            .iter()
            .enumerate()
            .map(|(i, &m)| {
                let prefix = prefix_width(doc, m, i == 0);
                let w = (naturals[i] * stretch).floor();
                let laid = MeasureLayout { index: m, x, width: w, prefix };
                x += w;
                laid
            })
            .collect();
        for ml in &measures {
            let weights: Vec<f64> = events(doc, ml.index).iter().map(event_weight).collect();
            let sum = weights.iter().fold(0.0, |a, b| a + b);
            let sum = if sum == 0.0 { 1.0 } else { sum };
            let start = ml.x + ml.prefix + CONTENT_PAD;
            let room = ml.width - ml.prefix - CONTENT_PAD * 2.0;
            let mut cx = start;
            for (e, weight) in weights.iter().enumerate() {
                let w = (weight / sum) * room;
                boxes.push(EventBox { measure: ml.index, event: e, x: cx, y, w, h: system_height, system: s });
                cx += w;
            }
        }
        systems.push(SystemLayout {
            index: s,
            y,
            height: system_height,
            staff_top: (staff > 0.0).then_some(y + STAFF_PAD_TOP),
            tab_top: (tab > 0.0).then_some(y + if staff > 0.0 { staff + BLOCK_GAP } else { 0.0 } + TAB_PAD_TOP),
            measures,
        });
        y += system_height + SYSTEM_GAP;
    }
    ScoreLayout { width: total, height: (y - SYSTEM_GAP).max(0.0), systems, event_boxes: boxes }
}

/// Semitones from a head's written pitch to the pitch that sounds.
pub fn sounding_shift(clef: Clef) -> i32 {
    if clef == Clef::Treble8 { -12 } else { 0 }
}

/// The lowest fret on any string that sounds the head's pitch, or None when the tuning cannot reach it.
pub fn derive_tab(head: &NoteHead, tuning: &[i32], capo: i32, shift: i32) -> Option<Tab> {
    if head.tab.is_some() {
        return head.tab;
    }
    let midi = head_midi(head) + shift;
    let mut best: Option<Tab> = None;
    for (i, open) in tuning.iter().enumerate() {
        let fret = midi - (open + capo);
        if !(0..=24).contains(&fret) {
            continue;
        }
        if best.is_none_or(|b| fret < b.fret) {
            best = Some(Tab { string: (tuning.len() - i) as i32, fret });
        }
    }
    best
}

/// The event whose box holds the point, or None.
pub fn event_at(layout: &ScoreLayout, x: f64, y: f64) -> Option<EventBox> {
    layout.event_boxes.iter().find(|b| x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h).copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct CursorRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// The insertion point at a measure's end (a thin caret).
    pub caret: bool,
}

/// Where to draw the cursor, or None when the measure is not in the layout.
pub fn cursor_rect(layout: &ScoreLayout, doc: &ScoreDoc, measure: usize, event: usize) -> Option<CursorRect> {
    let count = events(doc, measure).len();
    let at = |e: usize| layout.event_boxes.iter().find(|b| b.measure == measure && b.event == e);
    if let Some(b) = at(event).filter(|_| event < count) {
        return Some(CursorRect { x: b.x, y: b.y, w: b.w, h: b.h, caret: false });
    }
    for s in &layout.systems {
        let Some(ml) = s.measures.iter().find(|m| m.index == measure) else { continue };
        let last = count.checked_sub(1).and_then(at);
        let x = last.map_or(ml.x + ml.prefix + CONTENT_PAD, |l| l.x + l.w);
        return Some(CursorRect { x, y: s.y, w: 2.0, h: s.height, caret: true });
    }
    None
}
