//! `components/rmhmusic/score/`: a member's score as notation (`ScoreRenderer.tsx`) and the listening to it
//! (`PlaybackControls.tsx`, `usePlayback.ts`). React draws the notation with VexFlow; here it is drawn from the same
//! layout (`engine::score::layout`), with the app's own pencilled clefs and signs.

use kit::js::short;
use kit::{Cx, Html, act, html};
use serde::{Deserialize, Serialize};

use super::score_view::{flag_path, natural_path};
use crate::device::{Command, InstrumentId, Sequence};
use crate::engine::learn::staff_card_layout::{clef_glyph, flat_path, sharp_path};
use crate::engine::score::editor::Cursor;
use crate::engine::score::layout::{ScoreLayout, SystemLayout, cursor_rect, derive_tab, layout_score, sounding_shift};
use crate::engine::score::playback::{build_timeline, index_of_event, measure_range};
use crate::engine::score::player::Player;
use crate::engine::score::schema::{Clef, Dur, Event, Letter, ScoreDoc};
use crate::engine::score::ties::{TiePair, tie_pairs};
use crate::engine::theory::clef::Clef as Staff;
use crate::ui::Msg as App;
use crate::ui::shell::{SECONDARY, t};

const SPEEDS: [f64; 4] = [0.5, 0.75, 1.0, 1.25];
/// Where a head's middle stands in its event's box.
const HEAD_AT: f64 = 5.0;

fn n(value: f64) -> String {
    short((value * 100.0).round() / 100.0).to_string()
}

fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> String {
    format!("M {} {} L {} {}", n(x1), n(y1), n(x2), n(y2))
}

/// Steps above the bottom line.
fn step_of(letter: Letter, octave: i32, clef: Clef) -> i32 {
    let bottom = if clef == Clef::Bass { 2 * 7 + 4 } else { 4 * 7 + 2 };
    octave * 7 + letter as i32 - bottom
}

/// The key signature's signs: each letter and its step on the staff.
fn signature(fifths: i32, clef: Clef) -> Vec<(Letter, i32)> {
    use Letter::*;
    let sharps = [(F, 8), (C, 5), (G, 9), (D, 6), (A, 3), (E, 7), (B, 4)];
    let flats = [(B, 4), (E, 7), (A, 3), (D, 6), (G, 2), (C, 5), (F, 1)];
    let down = if clef == Clef::Bass { 2 } else { 0 };
    let from = if fifths < 0 { flats } else { sharps };
    from.into_iter().take(fifths.unsigned_abs() as usize).map(|(l, s)| (l, s - down)).collect()
}

/// A note or rest, placed.
struct Laid<'a> {
    event: &'a Event,
    x: f64,
    /// Each head's height, step and the sign before it.
    heads: Vec<(f64, i32, Option<i32>)>,
    up: bool,
    /// The stem's end.
    tip: f64,
    beamed: bool,
}

fn flags(dur: Dur) -> usize {
    match dur {
        Dur::Eighth => 1,
        Dur::Sixteenth => 2,
        Dur::ThirtySecond => 3,
        Dur::SixtyFourth => 4,
        _ => 0,
    }
}

fn rest(x: f64, top: f64, dur: Dur) -> Html {
    html! {
        @match dur {
            Dur::Whole => { rect x=(n(x - 6.0)) y=(n(top + 10.0)) width="12" height="5" fill="currentColor" {} }
            Dur::Half => { rect x=(n(x - 6.0)) y=(n(top + 15.0)) width="12" height="5" fill="currentColor" {} }
            Dur::Quarter => {
                path d={ "M " (n(x - 2.0)) " " (n(top + 8.0)) " l 6 8 l -6 7 l 6 8 c -7 -3 -10 3 -2 8" }
                    fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" {}
            }
            _ => {
                path d=(line(x + 4.0, top + 13.0, x - 3.0, top + 33.0)) stroke="currentColor" stroke-width="1.5" fill="none" {}
                @for i in 0..flags(dur) {
                    @let y = top + 14.0 + i as f64 * 8.0;
                    circle cx=(n(x - 3.0 - i as f64 * 2.0)) cy=(n(y + 2.0)) r="2.6" fill="currentColor" {}
                    path d={ "M " (n(x - 3.0 - i as f64 * 2.0)) " " (n(y + 4.0)) " q 4 2 " (n(7.0 - i as f64 * 0.7)) " -3" }
                        stroke="currentColor" stroke-width="1.3" fill="none" {}
                }
            }
        }
    }
}

/// Places the events of one measure on the staff whose top line is `top`.
fn place<'a>(doc: &'a ScoreDoc, layout: &ScoreLayout, measure: usize, top: f64) -> Vec<Laid<'a>> {
    let clef = doc.meta.clef;
    let key = signature(doc.meta.fifths, clef);
    let sharp = doc.meta.fifths >= 0;
    let y_of = |step: i32| top + 40.0 - f64::from(step) * 5.0;
    // The alteration in force for a letter in an octave, for the rest of the bar.
    let mut held: Vec<(Letter, i32, i32)> = Vec::new();
    let events = doc.measures.get(measure).map_or(&[][..], |m| &m.events);
    let boxes: Vec<_> = layout.event_boxes.iter().filter(|b| b.measure == measure).collect();
    events
        .iter()
        .zip(&boxes)
        .map(|(event, b)| {
            let x = b.x + (b.w * 0.2).min(8.0) + HEAD_AT;
            let heads: Vec<(f64, i32, Option<i32>)> = event
                .heads
                .iter()
                .map(|h| {
                    let p = h.pitch;
                    let step = step_of(p.letter, p.octave, clef);
                    let current = held
                        .iter()
                        .rev()
                        .find(|x| x.0 == p.letter && x.1 == p.octave)
                        .map(|x| x.2)
                        .unwrap_or_else(|| {
                            if key.iter().any(|k| k.0 == p.letter) { if sharp { 1 } else { -1 } } else { 0 }
                        });
                    let sign = (p.alter != current).then_some(p.alter);
                    held.push((p.letter, p.octave, p.alter));
                    (y_of(step), step, sign)
                })
                .collect();
            let low = heads.iter().map(|h| h.1).min().unwrap_or(4);
            let high = heads.iter().map(|h| h.1).max().unwrap_or(4);
            let up = low + high < 8;
            let tip = if up { y_of(high) - 35.0 } else { y_of(low) + 35.0 };
            Laid { event, x, heads, up, tip, beamed: false }
        })
        .collect()
}

/// Joins the short notes of one beat with beams.
fn beam(doc: &ScoreDoc, notes: &mut [Laid]) -> Vec<Html> {
    let beat = (4.0 / f64::from(doc.meta.beat_type)).max(if doc.meta.beat_type == 8 { 1.5 } else { 1.0 });
    let mut groups: Vec<(f64, Vec<usize>)> = Vec::new();
    let mut at = 0.0;
    let mut open = false;
    for (i, laid) in notes.iter().enumerate() {
        let slot = (at / beat + 1e-9).floor();
        let short_note = laid.event.is_note() && flags(laid.event.dur) > 0;
        match groups.last_mut() {
            Some(group) if open && short_note && group.0 == slot => group.1.push(i),
            _ if short_note => groups.push((slot, vec![i])),
            _ => {}
        }
        open = short_note;
        at += crate::engine::score::melody::event_beats(laid.event);
    }
    let mut drawn = Vec::new();
    for (_, group) in groups.into_iter().filter(|g| g.1.len() > 1) {
        let sum: i32 = group.iter().flat_map(|&i| notes[i].heads.iter().map(|h| h.1 - 4)).sum();
        let up = sum < 0;
        let ys = group.iter().flat_map(|&i| notes[i].heads.iter().map(|h| h.0));
        let edge = if up { ys.fold(f64::MAX, f64::min) - 32.0 } else { ys.fold(f64::MIN, f64::max) + 32.0 };
        for &i in &group {
            notes[i].up = up;
            notes[i].tip = edge;
            notes[i].beamed = true;
        }
        let stem_x = |i: usize| notes[i].x + if up { 5.0 } else { -5.0 };
        let (first, last) = (stem_x(group[0]), stem_x(*group.last().unwrap_or(&group[0])));
        let most = group.iter().map(|&i| flags(notes[i].event.dur)).max().unwrap_or(1);
        for level in 0..most {
            let y = edge + level as f64 * if up { 7.0 } else { -7.0 };
            if level == 0 {
                drawn.push(html! { path d=(line(first, y, last, y)) stroke="currentColor" stroke-width="4" {} });
                continue;
            }
            for (k, &i) in group.iter().enumerate() {
                if flags(notes[i].event.dur) <= level {
                    continue;
                }
                // To the neighbour that has this beam too, else a stub.
                let x = stem_x(i);
                let next = group.get(k + 1).filter(|&&j| flags(notes[j].event.dur) > level);
                let before = k > 0 && flags(notes[group[k - 1]].event.dur) > level;
                let to = match next {
                    Some(&j) => stem_x(j),
                    None if before => continue,
                    None => x + if k + 1 < group.len() { 7.0 } else { -7.0 },
                };
                drawn.push(html! { path d=(line(x, y, to, y)) stroke="currentColor" stroke-width="4" {} });
            }
        }
    }
    drawn
}

fn note_glyph(laid: &Laid, top: f64) -> Html {
    let Laid { event, x, .. } = *laid;
    if !event.is_note() {
        return html! {
            (rest(x, top, event.dur))
            @for i in 0..event.dots {
                circle cx=(n(x + 10.0 + f64::from(i) * 5.0)) cy=(n(top + 15.0)) r="1.6" fill="currentColor" {}
            }
        };
    }
    let open = matches!(event.dur, Dur::Whole | Dur::Half);
    let steps: Vec<i32> = laid.heads.iter().map(|h| h.1).collect();
    // A second apart, the upper head stands on the stem's other side.
    let shift = |step: i32| {
        let lower = steps.contains(&(step - 1)) && !steps.contains(&(step - 2));
        if lower { if laid.up { 10.0 } else { -10.0 } } else { 0.0 }
    };
    let low = steps.iter().copied().min().unwrap_or(0);
    let high = steps.iter().copied().max().unwrap_or(8);
    let ledgers = (low..=-2).chain(10..=high).filter(|s| s.rem_euclid(2) == 0);
    let stem_x = x + if laid.up { 5.0 } else { -5.0 };
    let from = if laid.up {
        laid.heads.iter().map(|h| h.0).fold(f64::MIN, f64::max)
    } else {
        laid.heads.iter().map(|h| h.0).fold(f64::MAX, f64::min)
    };
    html! {
        @for step in ledgers {
            path d=(line(x - 9.0, top + 40.0 - f64::from(step) * 5.0, x + 9.0, top + 40.0 - f64::from(step) * 5.0))
                stroke="currentColor" stroke-width="1.2" {}
        }
        @for &(y, step, sign) in &laid.heads {
            @let cx = x + shift(step);
            ellipse cx=(n(cx)) cy=(n(y)) rx="5.6" ry="4.2" transform={ "rotate(-20 " (n(cx)) " " (n(y)) ")" }
                fill=(if open { "none" } else { "currentColor" }) stroke="currentColor" stroke-width=(if open { "1.6" } else { "0" }) {}
            @if let Some(alter) = sign {
                path d=(match alter {
                    1 => sharp_path(x - 12.0, y),
                    -1 => flat_path(x - 12.0, y),
                    _ => natural_path(x - 12.0, y),
                }) fill="none" stroke="currentColor" stroke-width="1.2" {}
            }
            @for i in 0..event.dots {
                circle cx=(n(x + 10.0 + f64::from(i) * 5.0)) cy=(n(if step % 2 == 0 { y - 5.0 } else { y })) r="1.6" fill="currentColor" {}
            }
        }
        @if event.dur != Dur::Whole {
            path d=(line(stem_x, from, stem_x, laid.tip)) stroke="currentColor" stroke-width="1.3" {}
            @if !laid.beamed {
                @for i in 0..flags(event.dur) {
                    path d=(flag_path(stem_x, laid.tip + i as f64 * if laid.up { 7.0 } else { -7.0 }, laid.up))
                        fill="none" stroke="currentColor" stroke-width="1.6" {}
                }
            }
        }
    }
}

/// A tie from `from` to `to`, either of which may be off this system.
fn tie(from: Option<(f64, f64)>, to: Option<(f64, f64)>, left: f64, right: f64, up: bool) -> Html {
    let bend = if up { 8.0 } else { -8.0 };
    let Some(y) = from.or(to).map(|p| p.1 + if up { 6.0 } else { -6.0 }) else { return html! {} };
    let x0 = from.map_or(left, |p| p.0 + 3.0);
    let x1 = to.map_or(right, |p| p.0 - 3.0);
    html! {
        path d={ "M " (n(x0)) " " (n(y)) " Q " (n((x0 + x1) / 2.0)) " " (n(y + bend)) " " (n(x1)) " " (n(y)) }
            fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" {}
    }
}

fn system(doc: &ScoreDoc, layout: &ScoreLayout, sys: &SystemLayout, ties: &[TiePair]) -> Html {
    let meta = &doc.meta;
    let strings = meta.tuning.len();
    let Some(first) = sys.measures.first() else { return html! {} };
    let left = first.x;
    let right = sys.measures.last().map_or(left, |m| m.x + m.width);
    let tab_bottom = |top: f64| top + (strings as f64 - 1.0) * 10.0;
    let spans: Vec<(f64, f64)> =
        [sys.staff_top.map(|t| (t, t + 40.0)), sys.tab_top.map(|t| (t, tab_bottom(t)))].into_iter().flatten().collect();
    let top = sys.staff_top.unwrap_or(0.0);
    let mut measures: Vec<(usize, Vec<Laid>, Vec<Html>)> = Vec::new();
    if sys.staff_top.is_some() {
        for ml in &sys.measures {
            let mut notes = place(doc, layout, ml.index, top);
            let beams = beam(doc, &mut notes);
            measures.push((ml.index, notes, beams));
        }
    }
    // Where a tie's end is, if it is on this system, and whether it bows downward.
    let end = |e: crate::engine::score::ties::TieEnd| {
        let laid = measures.iter().find(|m| m.0 == e.measure)?.1.get(e.event)?;
        let head = laid.heads.get(e.head)?;
        Some(((laid.x, head.0), laid.up))
    };
    let glyph = clef_glyph(if meta.clef == Clef::Bass { Staff::Bass } else { Staff::Treble });
    let key = signature(meta.fifths, meta.clef);
    html! {
        g {
            g stroke="currentColor" stroke-width="1" opacity="0.6" fill="none" {
                @if let Some(top) = sys.staff_top {
                    @for i in 0..5 { path d=(line(left, top + f64::from(i) * 10.0, right, top + f64::from(i) * 10.0)) {} }
                }
                @if let Some(top) = sys.tab_top {
                    @for i in 0..strings { path d=(line(left, top + i as f64 * 10.0, right, top + i as f64 * 10.0)) {} }
                }
            }
            g stroke="currentColor" stroke-width="1.2" fill="none" {
                @if let (Some(a), Some(b)) = (sys.staff_top, sys.tab_top) {
                    path d=(line(left, a, left, tab_bottom(b))) {}
                    path d=(line(right, a, right, tab_bottom(b))) {}
                }
                @for &(y0, y1) in &spans {
                    @for ml in &sys.measures {
                        @let x = ml.x + ml.width;
                        @if ml.index + 1 == doc.measures.len() {
                            path d=(line(x - 5.0, y0, x - 5.0, y1)) {}
                            path d=(line(x - 1.5, y0, x - 1.5, y1)) stroke-width="3" {}
                        } @else {
                            path d=(line(x, y0, x, y1)) {}
                        }
                    }
                }
            }
            @if let Some(top) = sys.staff_top {
                g transform={ "translate(" (n(left - 2.0)) " " (n(top - 32.0)) ")" } fill="currentColor" {
                    path d=(glyph.path) {}
                    @for d in &glyph.dots { circle cx=(n(d.cx)) cy=(n(d.cy)) r=(n(d.r)) {} }
                    @if meta.clef == Clef::Treble8 {
                        text x="19.5" y="101" text-anchor="middle" font-size="10" class="rmm-display" { "8" }
                    }
                }
                g fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" {
                    @for (i, &(_, step)) in key.iter().enumerate() {
                        @let x = left + 40.0 + i as f64 * 11.0;
                        @let y = top + 40.0 - f64::from(step) * 5.0;
                        path d=(if meta.fifths > 0 { sharp_path(x, y) } else { flat_path(x, y) }) {}
                    }
                }
                @if first.index == 0 {
                    @let x = left + first.prefix - 14.0;
                    g fill="currentColor" text-anchor="middle" font-size="21" class="rmm-display" {
                        text x=(n(x)) y=(n(top + 18.0)) { (meta.beats) }
                        text x=(n(x)) y=(n(top + 38.0)) { (meta.beat_type) }
                    }
                }
            }
            @if let Some(top) = sys.tab_top {
                g fill="currentColor" font-size="11" text-anchor="middle" class="rmm-display" {
                    @for (i, letter) in ["T", "A", "B"].into_iter().enumerate() {
                        text x=(n(left + 14.0)) y=(n(top + (strings as f64 - 1.0) * 5.0 - 7.0 + i as f64 * 11.0)) { (letter) }
                    }
                }
            }
            @for (index, notes, beams) in &measures {
                g {
                    @for laid in notes { (note_glyph(laid, top)) }
                    @for b in beams { (b) }
                    // Chord symbols and tuplet figures.
                    g fill="currentColor" font-size="12" {
                        @for laid in notes {
                            @if let Some(chord) = &laid.event.chord {
                                text x=(n(laid.x - 5.0)) y=(n(top - 18.0)) { (chord) }
                            }
                        }
                        @let events = doc.measures.get(*index).map_or(&[][..], |m| &m.events);
                        @for (from, to, actual) in tuplets(events) {
                            @if let (Some(a), Some(b)) = (notes.get(from), notes.get(to)) {
                                text x=(n((a.x + b.x) / 2.0)) y=(n(top - 6.0)) text-anchor="middle" font-style="italic" { (actual) }
                            }
                        }
                    }
                }
            }
            @for pair in ties {
                @let (from, to) = (end(pair.from), end(pair.to));
                @if from.is_some() || to.is_some() {
                    (tie(from.map(|f| f.0), to.map(|t| t.0), left, right, from.or(to).is_some_and(|e| e.1)))
                }
            }
            @if let Some(top) = sys.tab_top {
                g font-size="11" text-anchor="middle" direction="ltr" class="rmm-tab-fret" {
                    @for b in layout.event_boxes.iter().filter(|b| b.system == sys.index) {
                        @if let Some(event) = doc.measures.get(b.measure).and_then(|m| m.events.get(b.event)) {
                            @for h in &event.heads {
                                @if let Some(tab) = derive_tab(h, &meta.tuning, meta.capo, sounding_shift(meta.clef)) {
                                    @let x = b.x + (b.w * 0.2).min(8.0) + HEAD_AT;
                                    @let y = top + f64::from(tab.string - 1) * 10.0;
                                    @let wide = if tab.fret > 9 { 14.0 } else { 8.0 };
                                    rect x=(n(x - wide / 2.0)) y=(n(y - 5.0)) width=(n(wide)) height="10" fill="var(--app-surface)" {}
                                    text x=(n(x)) y=(n(y + 4.0)) fill="currentColor" { (tab.fret) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Runs of `actual` events that share a tuplet ratio: first, last and the figure.
fn tuplets(events: &[Event]) -> Vec<(usize, usize, i32)> {
    let mut out = Vec::new();
    let mut run: Option<(usize, usize, crate::engine::score::schema::Tuplet)> = None;
    for (i, e) in events.iter().enumerate() {
        let next = match (run, e.tuplet) {
            (Some((from, _, held)), Some(t)) if held == t => Some((from, i, t)),
            (before, t) => {
                if let Some((from, to, held)) = before.filter(|r| r.1 > r.0) {
                    out.push((from, to, held.actual));
                }
                t.map(|t| (i, i, t))
            }
        };
        run = match next {
            Some((from, to, t)) if (to - from + 1) as i32 == t.actual => {
                out.push((from, to, t.actual));
                None
            }
            other => other,
        };
    }
    if let Some((from, to, t)) = run.filter(|r| r.1 > r.0) {
        out.push((from, to, t.actual));
    }
    out
}

/// The notation at `width` pixels (0: not measured yet, an empty box), the cursor over it.
pub fn score(doc: &ScoreDoc, width: f64, cursor: Option<Cursor>, label: &str) -> Html {
    let layout = (width > 0.0).then(|| layout_score(doc, width));
    let at = cursor.zip(layout.as_ref()).and_then(|(c, l)| cursor_rect(l, doc, c.measure, c.event));
    let ties = tie_pairs(doc);
    let height = layout.as_ref().map_or(0.0, |l| l.height);
    html! {
        div data-written="" data-key="written" role="img" aria-label=(label) class="relative w-full overflow-hidden"
            style={ "height:" (n(height)) "px" } dir="ltr" {
            div aria-hidden="true" class="rmm-score-svg" {
                @if let Some(layout) = &layout {
                    svg width=(n(layout.width)) height=(n(layout.height.max(1.0))) viewBox={ "0 0 " (n(layout.width)) " " (n(layout.height.max(1.0))) } {
                        @for sys in &layout.systems { (system(doc, layout, sys, &ties)) }
                    }
                }
            }
            @if let Some(at) = at {
                div aria-hidden="true" data-key="cursor"
                    class=(if at.caret { "pointer-events-none absolute bg-app-accent" } else { "pointer-events-none absolute rounded-app-sm bg-app-accent/20" })
                    style={ "left:" (n(at.x)) "px;top:" (n(at.y)) "px;width:" (n(at.w)) "px;height:" (n(at.h)) "px" } {}
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    Toggle,
    Speed(String),
    Repeat(bool),
    /// The wait of this turn is over.
    Wait(u32),
}

/// The ids of the notes a score plays.
const IDS: std::ops::Range<u32> = 0x7200..0x7300;

/// Listening to one score.
pub struct Playback {
    player: Player,
    pub position: Option<Cursor>,
    speed: f64,
    repeat: bool,
    pub blocked: bool,
    has_notes: bool,
    sounding: Vec<u32>,
    next: u32,
}

impl Playback {
    pub fn new(doc: &ScoreDoc) -> Self {
        let timeline = build_timeline(doc);
        let has_notes = timeline.iter().any(|t| !t.notes.is_empty());
        Self {
            player: Player::new(timeline, f64::from(doc.meta.bpm)),
            position: None,
            speed: 1.0,
            repeat: false,
            blocked: false,
            has_notes,
            sounding: Vec::new(),
            next: IDS.start,
        }
    }

    pub fn playing(&self) -> bool {
        self.player.playing()
    }

    /// An edit: the timeline is another, so it stops. The choices stay.
    pub fn renew(&mut self, doc: &ScoreDoc, cx: &mut Cx<App>) {
        self.stop(cx);
        let mut new = Playback::new(doc);
        (new.speed, new.repeat, new.next) = (self.speed, self.repeat, self.next);
        new.player.turn = self.player.turn + 1;
        new.player.set_speed(self.speed, cx.now);
        *self = new;
    }

    pub fn stop(&mut self, cx: &mut Cx<App>) {
        self.player.pause();
        self.position = None;
        for id in self.sounding.drain(..) {
            Command::Cancel(id).send(cx);
        }
    }

    /// Sound would not start.
    pub fn refused(&mut self, id: u32, cx: &mut Cx<App>) {
        if self.sounding.contains(&id) {
            self.stop(cx);
            self.blocked = true;
        }
    }

    fn wait(&self, wait: Option<f64>, cx: &mut Cx<App>, wrap: fn(Msg) -> App) {
        if let Some(wait) = wait {
            cx.later(wait, wrap(Msg::Wait(self.player.turn)));
        }
    }

    /// `from`: where Play starts, the editor's cursor.
    pub fn update(
        &mut self,
        msg: Msg,
        from: Option<Cursor>,
        sound: Option<InstrumentId>,
        cx: &mut Cx<App>,
        wrap: fn(Msg) -> App,
    ) {
        match msg {
            Msg::Toggle => {
                if self.playing() {
                    return self.stop(cx);
                }
                Command::Wake.send(cx);
                self.blocked = false;
                let start = from
                    .and_then(|c| index_of_event(&self.player.timeline, c.measure, c.event))
                    .unwrap_or(0);
                let range = from.filter(|_| self.repeat).and_then(|c| measure_range(&self.player.timeline, c.measure));
                self.player.set_loop(range);
                let wait = self.player.play(Some(range.map_or(start, |r| r.0)), cx.now);
                self.wait(wait, cx, wrap);
            }
            Msg::Speed(value) => {
                let Some(speed) = value.parse().ok().filter(|s| SPEEDS.contains(s)) else { return };
                self.speed = speed;
                let wait = self.player.set_speed(speed, cx.now);
                self.wait(wait, cx, wrap);
            }
            Msg::Repeat(on) => self.repeat = on,
            Msg::Wait(turn) => {
                if turn != self.player.turn {
                    return;
                }
                let fired = self.player.fire(cx.now);
                if !fired.voices.is_empty() {
                    let id = self.next;
                    self.next = if id + 1 >= IDS.end { IDS.start } else { id + 1 };
                    self.sounding.retain(|held| *held != id);
                    self.sounding.push(id);
                    if self.sounding.len() > 24 {
                        self.sounding.remove(0);
                    }
                    Command::Play(Sequence {
                        id,
                        notes: fired.voices.iter().map(|v| v.midi).collect(),
                        holds_ms: fired.voices.iter().map(|v| v.hold_ms).collect(),
                        instrument: sound,
                        ..Sequence::default()
                    })
                    .send(cx);
                }
                if let Some(at) = fired.position.and_then(|i| self.player.timeline.get(i)) {
                    self.position = Some(Cursor { measure: at.measure, event: at.event });
                }
                if fired.ended {
                    self.position = None;
                }
                self.wait(fired.wait, cx, wrap);
            }
        }
    }

    /// The controls; `repeat` offers "Repeat this measure".
    pub fn controls(&self, repeat: bool, wrap: fn(Msg) -> App) -> Html {
        let t = t();
        html! {
            div class="flex flex-wrap items-center gap-3" data-key="playback" {
                button type="button" disabled[!self.has_notes] data-do=(act(&wrap(Msg::Toggle))) class=(SECONDARY) {
                    @if self.playing() { (t.s("pb-pause", "Pause")) } @else { (t.s("pb-play", "Listen")) }
                }
                label class="flex items-center gap-2 text-sm text-app-text-muted" {
                    (t.s("pb-speed", "Speed"))
                    select data-change=(act(&wrap(Msg::Speed("$value".into()))))
                        class="min-h-11 rounded-app-sm border border-app-border bg-app-surface px-2 text-sm text-app-text" {
                        @for s in SPEEDS {
                            option value=(n(s)) selected[self.speed == s] { (n(s * 100.0)) "%" }
                        }
                    }
                }
                @if repeat {
                    label class="flex min-h-11 items-center gap-2 text-sm text-app-text-muted" {
                        input type="checkbox" checked[self.repeat] data-change=(act(&wrap(Msg::Repeat(!self.repeat))));
                        (t.s("pb-repeat", "Repeat this measure"))
                    }
                }
                p role="status" class="min-h-5 w-full text-sm text-app-text-muted" {
                    @if self.blocked {
                        (t.s("pb-blocked", "Sound isn't available. Tap Listen again, or check your device's volume."))
                    }
                }
            }
        }
    }
}
