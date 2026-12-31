//! The timeline (`Timeline.tsx`): a canvas that scrolls up the song, the pointer and the wheel on it, and beside it
//! the list of the notes in view that a screen reader gets.

use kit::{Html, Pointer, Pointing, html, use_t};

use crate::editor::artefacts::GhostOnset;
use crate::editor::nesting::{nested_delete, nested_move, nested_place};
use crate::editor::snap::{bar_beat_at, snap_time};
use crate::editor::store::{BASE_PIXELS_PER_SECOND, EditorState, SelectMode};
use crate::editor::types::{EditorNote, EditorTool, SliceType};
use crate::editor::uuid::new_note_id;

/// The ruler's gutter and the waveform's strip, in CSS pixels; the lanes begin after them.
const GUTTER: f64 = 58.0;
const WAVE_W: f64 = 30.0;
pub const LANES_X: f64 = GUTTER + WAVE_W;
/// Where the playhead sits, as a part of the height.
pub const PLAYHEAD_FRACTION: f64 = 0.78;
const NOTE_H: f64 = 15.0;
/// The slop for hitting a note, and how far a drag goes before it is no click.
const HIT_SLOP: f64 = 9.0;
const DRAG_THRESHOLD: f64 = 4.0;
/// An onset this close to a note is charted.
const GHOST_MATCH_S: f64 = 0.03;

#[derive(Clone, Copy)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub struct View {
    pub width: f64,
    pub height: f64,
    pub playhead_y: f64,
    /// Pixels a second.
    pub pps: f64,
    pub playhead: f64,
    pub start: f64,
    pub end: f64,
    pub keys: i32,
}

impl View {
    pub fn new(width: f64, height: f64, state: &EditorState) -> Self {
        let pps = BASE_PIXELS_PER_SECOND * state.zoom;
        let playhead_y = height * PLAYHEAD_FRACTION;
        Self {
            width,
            height,
            playhead_y,
            pps,
            playhead: state.playhead,
            start: state.playhead - (height - playhead_y) / pps,
            end: state.playhead + playhead_y / pps,
            keys: state.keys,
        }
    }

    pub fn y_of(&self, time: f64) -> f64 {
        self.playhead_y - (time - self.playhead) * self.pps
    }

    pub fn time_of(&self, y: f64) -> f64 {
        self.playhead + (self.playhead_y - y) / self.pps
    }

    pub fn lane_width(&self) -> f64 {
        (self.width - LANES_X) / f64::from(self.keys.max(1))
    }

    pub fn lane_x(&self, lane: i32) -> f64 {
        LANES_X + self.lane_width() * (f64::from(lane) + 0.5)
    }

    fn lane_of(&self, x: f64) -> i32 {
        (((x - LANES_X) / self.lane_width()).floor() as i32).clamp(0, (self.keys - 1).max(0))
    }

    /// The notes between `start` and `end`, backed off a minute so that a hold's tail is still drawn.
    pub fn visible(&self, notes: &[EditorNote]) -> std::ops::Range<usize> {
        let from = notes.partition_point(|note| note.time < self.start - 60.0);
        let to = notes.partition_point(|note| note.time < self.end + 0.001);
        from..to.max(from)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragKind {
    Move,
    Box,
    Erase,
}

#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub kind: DragKind,
    pub start_x: f64,
    pub start_y: f64,
    pub x: f64,
    pub y: f64,
    pub moved: bool,
    /// What of a move is already made.
    last_time: f64,
    last_lane: i32,
}

/// The canvas's size and what the pointer is doing on it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timeline {
    pub width: f64,
    pub height: f64,
    pub hover: Option<(f64, f64)>,
    pub drag: Option<Drag>,
}

fn note_at(view: &View, state: &EditorState, x: f64, y: f64) -> Option<EditorNote> {
    let notes = &state.charts[state.active].notes;
    let half = (view.lane_width() * 0.42).min(48.0);
    notes[view.visible(notes)]
        .iter()
        .filter(|note| (x - view.lane_x(note.lane)).abs() <= half + HIT_SLOP)
        .map(|note| ((y - view.y_of(note.time)).abs(), note))
        .filter(|(dy, _)| *dy <= NOTE_H / 2.0 + HIT_SLOP)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, note)| note.clone())
}

pub fn has_note_near(notes: &[EditorNote], time: f64) -> bool {
    let from = notes.partition_point(|note| note.time < time - GHOST_MATCH_S);
    notes.get(from).is_some_and(|note| note.time <= time + GHOST_MATCH_S)
}

/// The onset under the pointer, on the lane it is on: asked only where no note is.
fn ghost_at(view: &View, state: &EditorState, x: f64, y: f64) -> Option<GhostOnset> {
    let artefacts = state.artefacts.as_ref().filter(|_| state.show_ghosts)?;
    let notes = &state.charts[state.active].notes;
    let time = view.time_of(y);
    let tolerance = (NOTE_H / 2.0 + HIT_SLOP) / view.pps;
    artefacts
        .ghosts
        .iter()
        .filter(|ghost| (ghost.time - time).abs() <= tolerance && !has_note_near(notes, ghost.time))
        .min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()))
        .map(|ghost| GhostOnset { lane: view.lane_of(x), ..*ghost })
}

fn delete(state: &mut EditorState, note: EditorNote) {
    let command = nested_delete(state.nesting_mode, &state.charts, state.active, &[note]);
    state.apply(command, false);
}

fn place(state: &mut EditorState, note: EditorNote) {
    let id = note.id.clone();
    let command = nested_place(state.nesting_mode, &state.charts, state.active, note);
    state.apply(command, false);
    state.set_selection(&[id], SelectMode::Replace);
}

impl Timeline {
    /// Whether this pointer changes anything: a passing pointer on a chart with nothing to light up does not.
    pub fn hears(&self, pointer: &Pointer) -> bool {
        match pointer.what {
            Pointing::Down => matches!(pointer.button, 0 | 2) && pointer.x >= LANES_X,
            Pointing::Move | Pointing::Wheel => true,
            Pointing::Up => self.drag.is_some(),
            Pointing::Leave => self.hover.is_some(),
            Pointing::Cancel => false,
        }
    }

    pub fn pointer(&mut self, state: &mut EditorState, pointer: &Pointer) {
        if pointer.width > 0.0 && pointer.height > 0.0 {
            (self.width, self.height) = (pointer.width, pointer.height);
        }
        let view = View::new(self.width, self.height, state);
        let (x, y) = (pointer.x, pointer.y);
        match pointer.what {
            Pointing::Down => self.down(state, &view, pointer),
            Pointing::Move => {
                self.hover = Some((x, y));
                self.moved(state, &view, x, y);
            }
            Pointing::Up => self.up(state, &view, pointer.shift),
            Pointing::Leave => self.hover = None,
            Pointing::Cancel => {}
            Pointing::Wheel => {
                if pointer.ctrl {
                    state.set_zoom(state.zoom * if pointer.dy > 0.0 { 0.9 } else { 1.1 });
                } else {
                    state.set_playhead(state.playhead - pointer.dy / (BASE_PIXELS_PER_SECOND * state.zoom));
                }
            }
        }
    }

    fn down(&mut self, state: &mut EditorState, view: &View, pointer: &Pointer) {
        let (x, y) = (pointer.x, pointer.y);
        let hit = note_at(view, state, x, y);
        let raw = view.time_of(y);
        let time = if state.snap_enabled { snap_time(raw, state.snap, &state.timing_points) } else { raw };
        let drag = |kind| Some(Drag { kind, start_x: x, start_y: y, x, y, moved: false, last_time: 0.0, last_lane: 0 });

        // The other button always erases.
        if pointer.button == 2 || state.tool == EditorTool::Erase {
            if let Some(hit) = hit {
                delete(state, hit);
            }
            self.drag = drag(DragKind::Erase);
            return;
        }
        let note = |time: f64, lane: i32, kind: SliceType| EditorNote {
            id: new_note_id(),
            time: time.max(0.0),
            lane,
            kind,
            auto: false,
            selected: true,
            ..EditorNote::default()
        };
        // One click makes a note of an onset, at the onset's own time and not the grid's.
        if hit.is_none()
            && matches!(state.tool, EditorTool::Select | EditorTool::Place)
            && let Some(ghost) = ghost_at(view, state, x, y)
        {
            let kind = if state.tool == EditorTool::Place { state.place_type } else { SliceType::Standard };
            place(state, note(ghost.time, ghost.lane, kind));
            return;
        }
        if matches!(state.tool, EditorTool::Place | EditorTool::Hold) {
            let hold = state.tool == EditorTool::Hold;
            let mut new = note(time, view.lane_of(x), if hold { SliceType::Long } else { state.place_type });
            new.duration = hold.then_some(0.25);
            place(state, new);
            return;
        }
        if let Some(hit) = hit {
            let mode = if pointer.shift {
                Some(SelectMode::Add)
            } else if pointer.ctrl {
                Some(SelectMode::Toggle)
            } else {
                (!hit.selected).then_some(SelectMode::Replace)
            };
            if let Some(mode) = mode {
                state.set_selection(&[hit.id], mode);
            }
            self.drag = drag(DragKind::Move);
        } else {
            if !pointer.shift && !pointer.ctrl {
                state.clear_selection();
            }
            self.drag = drag(DragKind::Box);
        }
    }

    fn moved(&mut self, state: &mut EditorState, view: &View, x: f64, y: f64) {
        let Some(drag) = &mut self.drag else { return };
        (drag.x, drag.y) = (x, y);
        drag.moved |= (x - drag.start_x).hypot(y - drag.start_y) > DRAG_THRESHOLD;
        if !drag.moved {
            return;
        }
        if drag.kind == DragKind::Erase {
            if let Some(hit) = note_at(view, state, x, y) {
                delete(state, hit);
            }
            return;
        }
        if drag.kind != DragKind::Move {
            return;
        }
        // Measured from where the gesture began and made as the step since the last, so that the merged command says
        // the whole gesture.
        let selected = state.selected_notes();
        let Some(anchor) = selected.first() else { return };
        let mut total = view.time_of(y) - view.time_of(drag.start_y);
        if state.snap_enabled {
            // The first note's landing is snapped, so that the selection keeps its spacing.
            total = snap_time(anchor.time + total, state.snap, &state.timing_points) - anchor.time;
        }
        let lanes = view.lane_of(x) - view.lane_of(drag.start_x);
        let (step, step_lane) = (total - drag.last_time, lanes - drag.last_lane);
        if step == 0.0 && step_lane == 0 {
            return;
        }
        (drag.last_time, drag.last_lane) = (total, lanes);
        let command =
            nested_move(state.nesting_mode, &state.charts, state.active, &selected, step, step_lane, state.keys);
        state.apply(command, true);
    }

    fn up(&mut self, state: &mut EditorState, view: &View, shift: bool) {
        let Some(drag) = self.drag.take() else { return };
        if drag.kind != DragKind::Box || !drag.moved {
            return;
        }
        let (a, b) = (view.time_of(drag.start_y), view.time_of(drag.y));
        let (t0, t1) = (a.min(b), a.max(b));
        let (x0, x1) = (drag.start_x.min(drag.x), drag.start_x.max(drag.x));
        let inside: Vec<String> = state.charts[state.active]
            .notes
            .iter()
            .filter(|note| note.time >= t0 && note.time <= t1)
            .filter(|note| {
                let x = view.lane_x(note.lane);
                x >= x0 - HIT_SLOP && x <= x1 + HIT_SLOP
            })
            .map(|note| note.id.clone())
            .collect();
        state.set_selection(&inside, if shift { SelectMode::Add } else { SelectMode::Replace });
    }

    /// The canvas, named for where the playhead is, and the notes in view in words.
    pub fn view(&self, state: &EditorState) -> Html {
        let t = use_t("r-slice-it");
        let at = bar_beat_at(state.playhead, &state.timing_points);
        let label = t.with(
            "editor-timeline-label",
            "Chart timeline. Bar {{bar}}, beat {{beat}}.",
            &[("bar", &at.bar), ("beat", &at.beat)],
        );
        let notes = &state.charts[state.active].notes;
        let range = if self.width > 0.0 {
            let range = View::new(self.width, self.height, state).visible(notes);
            range.start..range.end.min(range.start + 60)
        } else {
            0..0
        };
        html! {
            div class="editor-timeline relative min-h-0 w-full flex-1 overflow-hidden" {
                canvas dir="ltr" data-canvas="" data-pointer="timeline" data-at="timeline" tabindex="0" role="application"
                    aria-label=(label) class="h-full w-full touch-none outline-none focus-visible:outline-2" {}
                ul role="listbox" aria-label=(t.s("editor-note-list-label", "Notes in view"))
                    aria-multiselectable="true" class="sr-only" {
                    @for note in &notes[range] {
                        @let at = bar_beat_at(note.time, &state.timing_points);
                        li role="option" aria-selected=(if note.selected { "true" } else { "false" }) data-key=(note.id) {
                            (t.with("editor-note-option", "{{type}} note, lane {{lane}}, bar {{bar}} beat {{beat}}",
                                &[("type", &note.kind.word()), ("lane", &(note.lane + 1)), ("bar", &at.bar),
                                    ("beat", &at.beat)]))
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use draw::{Theme, draw};

#[cfg(target_arch = "wasm32")]
mod draw {
    use std::collections::BTreeMap;

    use kit::browser::wasm_bindgen::JsValue;
    use web_sys::CanvasRenderingContext2d as Ctx;

    use super::{DragKind, GUTTER, LANES_X, NOTE_H, Timeline, View, WAVE_W, has_note_near};
    use crate::editor::playtest::PlaytestSession;
    use crate::editor::snap::{GridWeight, MAX_GRID_LINES, bar_beat_at, grid_lines, quantization_of};
    use crate::editor::store::EditorState;
    use crate::editor::types::{EditorNote, LintIssue, Severity, SliceType};
    use crate::engine::presentation::envelope_peak;
    use crate::ui::parts::format_time;

    const PREVIEW_ADDED: &str = "#22c55e";
    const PREVIEW_REMOVED: &str = "#ef4444";
    const HIT: &str = "#22d3ee";
    const MISS: &str = "#ef4444";
    const HIT_FADE_MS: f64 = 900.0;

    /// The canvas's colours, read from the page once for each canvas size (`theme.ts`).
    pub struct Theme {
        glow: bool,
        bg: String,
        shadow_dark: String,
        text_muted: String,
        primary: String,
        accent: String,
        hold_trail: String,
        danger: String,
        warning: String,
    }

    impl Theme {
        pub fn read(of: &web_sys::Element) -> Self {
            let window = kit::browser::window();
            let style = window.get_computed_style(of).ok().flatten();
            let of = |name: &str, or: &str| {
                let value = style.as_ref().and_then(|style| style.get_property_value(name).ok()).unwrap_or_default();
                let value = value.trim();
                if value.is_empty() { or.to_owned() } else { value.to_owned() }
            };
            let still = window.match_media("(prefers-reduced-motion: reduce)").ok().flatten();
            let still = still.is_some_and(|query| query.matches())
                || kit::browser::document()
                    .document_element()
                    .is_some_and(|html| html.get_attribute("data-jelly-motion").as_deref() == Some("still"));
            Self {
                glow: !still,
                bg: of("--slice-bg", "#0b1241"),
                shadow_dark: of("--slice-shadow-dark", "#050921"),
                text_muted: of("--slice-text-muted", "#8f9ac9"),
                primary: of("--slice-primary", "#2db3f0"),
                accent: of("--slice-accent", "#f4509f"),
                hold_trail: of("--slice-hold-trail", "rgba(240, 241, 246, 0.5)"),
                danger: of("--slice-danger", "#f4509f"),
                warning: of("--slice-warning", "#f5c542"),
            }
        }

        /// The note colours by subdivision: a notation, the same in every theme.
        fn quant(&self, division: u32) -> &str {
            match division {
                1 => "#ef4444",
                2 => "#3b82f6",
                3 => "#a855f7",
                4 => "#eab308",
                6 => "#ec4899",
                8 => "#f97316",
                16 => "#94a3b8",
                _ => &self.text_muted,
            }
        }
    }

    fn dash(ctx: &Ctx, on: &[f64]) {
        let list = js_sys::Array::new();
        for part in on {
            list.push(&JsValue::from_f64(*part));
        }
        let _ = ctx.set_line_dash(&list);
    }

    fn round_rect(ctx: &Ctx, x: f64, y: f64, w: f64, h: f64, r: f64) {
        let r = r.min(w.abs() / 2.0).min(h.abs() / 2.0).max(0.0);
        ctx.begin_path();
        ctx.move_to(x + r, y);
        let _ = ctx.arc_to(x + w, y, x + w, y + h, r);
        let _ = ctx.arc_to(x + w, y + h, x, y + h, r);
        let _ = ctx.arc_to(x, y + h, x, y, r);
        let _ = ctx.arc_to(x, y, x + w, y, r);
        ctx.close_path();
    }

    /// The shape says what a note is, as the colour says when: colour is never the only sign.
    fn shape(ctx: &Ctx, kind: SliceType, cx: f64, cy: f64, w: f64) {
        let half = w / 2.0;
        match kind {
            SliceType::Bomb => {
                ctx.begin_path();
                let _ = ctx.arc(cx, cy, NOTE_H * 0.72, 0.0, std::f64::consts::TAU);
            }
            SliceType::Switch => {
                ctx.begin_path();
                ctx.move_to(cx, cy - NOTE_H * 0.85);
                ctx.line_to(cx + half * 0.5, cy);
                ctx.line_to(cx, cy + NOTE_H * 0.85);
                ctx.line_to(cx - half * 0.5, cy);
                ctx.close_path();
            }
            SliceType::Speed => {
                ctx.begin_path();
                ctx.move_to(cx - half * 0.6, cy + NOTE_H * 0.7);
                ctx.line_to(cx + half * 0.6, cy + NOTE_H * 0.7);
                ctx.line_to(cx, cy - NOTE_H * 0.8);
                ctx.close_path();
            }
            _ => round_rect(ctx, cx - half, cy - NOTE_H / 2.0, w, NOTE_H, NOTE_H / 2.0),
        }
    }

    fn line(ctx: &Ctx, from: (f64, f64), to: (f64, f64)) {
        ctx.begin_path();
        ctx.move_to(from.0, from.1);
        ctx.line_to(to.0, to.1);
        ctx.stroke();
    }

    fn note_width(view: &View) -> f64 {
        (view.lane_width() * 0.72).min(96.0)
    }

    pub fn draw(
        ctx: &Ctx,
        timeline: &Timeline,
        state: &EditorState,
        theme: &Theme,
        issues: &BTreeMap<String, Vec<LintIssue>>,
        session: Option<&PlaytestSession>,
    ) {
        let view = View::new(timeline.width, timeline.height, state);
        let notes = &state.charts[state.active].notes;
        ctx.set_fill_style_str(&theme.bg);
        ctx.fill_rect(0.0, 0.0, view.width, view.height);
        lanes(ctx, &view, theme);
        waveform(ctx, &view, theme, state);
        sections(ctx, &view, theme, state);
        if let Some(range) = state.loop_range {
            let (top, bottom) = (view.y_of(range.end), view.y_of(range.start));
            ctx.save();
            ctx.set_global_alpha(0.12);
            ctx.set_fill_style_str(&theme.accent);
            ctx.fill_rect(LANES_X, top, view.width - LANES_X, bottom - top);
            ctx.restore();
        }
        grid(ctx, &view, theme, state);
        // Ghosts under the notes, and so are removals: what is struck through is seen where it is.
        if state.show_ghosts {
            ghosts(ctx, &view, theme, state);
        }
        preview(ctx, &view, state);
        chart(ctx, &view, theme, state, timeline.hover, issues);
        if let Some(session) = session {
            hits(ctx, &view, notes, session);
        }
        if let Some(drag) = timeline.drag.filter(|drag| drag.kind == DragKind::Box && drag.moved) {
            let (x, y) = (drag.start_x.min(drag.x), drag.start_y.min(drag.y));
            let (w, h) = ((drag.x - drag.start_x).abs(), (drag.y - drag.start_y).abs());
            ctx.save();
            ctx.set_global_alpha(0.18);
            ctx.set_fill_style_str(&theme.primary);
            ctx.fill_rect(x, y, w, h);
            ctx.set_global_alpha(0.8);
            ctx.set_stroke_style_str(&theme.primary);
            ctx.set_line_width(1.0);
            ctx.stroke_rect(x.round() + 0.5, y.round() + 0.5, w, h);
            ctx.restore();
        }
        let y = view.playhead_y.round() + 0.5;
        ctx.save();
        ctx.set_stroke_style_str(&theme.accent);
        ctx.set_line_width(2.0);
        line(ctx, (GUTTER - 6.0, y), (view.width, y));
        ctx.restore();
    }

    fn lanes(ctx: &Ctx, view: &View, theme: &Theme) {
        ctx.save();
        ctx.set_global_alpha(0.5);
        ctx.set_stroke_style_str(&theme.shadow_dark);
        ctx.set_line_width(1.0);
        for lane in 0..=view.keys {
            let x = (LANES_X + view.lane_width() * f64::from(lane)).round() + 0.5;
            line(ctx, (x, 0.0), (x, view.height));
        }
        ctx.restore();
    }

    /// One row for each pixel, the loudest of the time it covers.
    fn waveform(ctx: &Ctx, view: &View, theme: &Theme, state: &EditorState) {
        let Some(artefacts) = &state.artefacts else { return };
        if artefacts.envelope.is_empty() || artefacts.envelope_rate <= 0.0 {
            return;
        }
        let centre = GUTTER + WAVE_W / 2.0;
        ctx.save();
        ctx.set_fill_style_str(&theme.primary);
        ctx.set_global_alpha(0.5);
        for y in 0..view.height.ceil() as u32 {
            let y = f64::from(y);
            let time = view.time_of(y);
            if time < 0.0 {
                continue;
            }
            let peak = envelope_peak(&artefacts.envelope, artefacts.envelope_rate, time - 1.0 / view.pps, time);
            if peak > 0.0 {
                let half = peak * (WAVE_W - 6.0) / 2.0;
                ctx.fill_rect(centre - half, y, half * 2.0, 1.0);
            }
        }
        ctx.restore();
    }

    fn sections(ctx: &Ctx, view: &View, theme: &Theme, state: &EditorState) {
        let Some(artefacts) = &state.artefacts else { return };
        ctx.save();
        dash(ctx, &[2.0, 6.0]);
        ctx.set_stroke_style_str(&theme.accent);
        ctx.set_line_width(1.0);
        ctx.set_font("600 10px ui-monospace, monospace");
        ctx.set_text_baseline("top");
        for section in &artefacts.sections {
            if section.start < view.start || section.start > view.end {
                continue;
            }
            let y = view.y_of(section.start).round() + 0.5;
            ctx.set_global_alpha(0.55);
            line(ctx, (GUTTER, y), (view.width, y));
            ctx.set_global_alpha(0.9);
            ctx.set_fill_style_str(&theme.accent);
            let _ = ctx.fill_text(&section.label, GUTTER + 3.0, y + 2.0);
        }
        ctx.restore();
    }

    fn grid(ctx: &Ctx, view: &View, theme: &Theme, state: &EditorState) {
        let points = &state.timing_points;
        ctx.save();
        ctx.set_font("11px \"IBM Plex Mono\", ui-monospace, monospace");
        ctx.set_text_baseline("middle");
        for grid in grid_lines(view.start.max(0.0), view.end, state.snap, points, MAX_GRID_LINES) {
            let y = view.y_of(grid.time).round() + 0.5;
            if y < -1.0 || y > view.height + 1.0 {
                continue;
            }
            let (alpha, width, from) = match grid.weight {
                GridWeight::Measure => (0.85, 1.5, GUTTER),
                GridWeight::Beat => (0.45, 1.0, GUTTER),
                GridWeight::Sub => (0.18, 1.0, LANES_X + 8.0),
            };
            ctx.set_global_alpha(alpha);
            let measure = grid.weight == GridWeight::Measure;
            ctx.set_stroke_style_str(if measure { &theme.text_muted } else { &theme.shadow_dark });
            ctx.set_line_width(width);
            line(ctx, (from, y), (view.width, y));
            if measure {
                ctx.set_global_alpha(0.9);
                ctx.set_fill_style_str(&theme.text_muted);
                let _ = ctx.fill_text(&bar_beat_at(grid.time, points).bar.to_string(), 10.0, y);
                ctx.set_global_alpha(0.55);
                let _ = ctx.fill_text(&format_time(grid.time), 10.0, y + 13.0);
            }
        }
        ctx.restore();
    }

    /// The onsets this difficulty does not chart, stronger ones plainer.
    fn ghosts(ctx: &Ctx, view: &View, theme: &Theme, state: &EditorState) {
        let Some(artefacts) = &state.artefacts else { return };
        let notes = &state.charts[state.active].notes;
        let width = note_width(view);
        ctx.save();
        ctx.set_stroke_style_str(&theme.text_muted);
        ctx.set_line_width(1.5);
        dash(ctx, &[3.0, 3.0]);
        for ghost in &artefacts.ghosts {
            if ghost.time < view.start || ghost.time > view.end || has_note_near(notes, ghost.time) {
                continue;
            }
            let cy = view.y_of(ghost.time);
            let cx = view.lane_x(ghost.lane.min(view.keys - 1));
            ctx.set_global_alpha(0.18 + 0.35 * ghost.strength.min(1.0));
            round_rect(ctx, cx - width / 2.0, cy - NOTE_H / 2.0, width, NOTE_H, NOTE_H / 2.0);
            ctx.stroke();
        }
        ctx.restore();
    }

    /// What a regenerate or a version would change: outlines, so that it is never taken for the chart.
    fn preview(ctx: &Ctx, view: &View, state: &EditorState) {
        let generated = state.preview.as_ref().map(|plan| &plan.by_difficulty[state.active as usize]);
        let version = state.version_preview.as_deref().filter(|plan| plan.difficulty == state.active);
        let Some(plan) = generated.or(version) else { return };
        let width = note_width(view);
        let out = |y: f64| y < -NOTE_H || y > view.height + NOTE_H;
        ctx.save();
        ctx.set_line_width(2.0);
        dash(ctx, &[5.0, 3.0]);
        ctx.set_stroke_style_str(PREVIEW_ADDED);
        for note in &plan.added {
            let cy = view.y_of(note.time);
            if !out(cy) {
                shape(ctx, note.kind, view.lane_x(note.lane), cy, width + 6.0);
                ctx.stroke();
            }
        }
        ctx.restore();
        ctx.save();
        ctx.set_stroke_style_str(PREVIEW_REMOVED);
        ctx.set_line_width(2.0);
        ctx.set_global_alpha(0.9);
        for note in &plan.removed {
            let cy = view.y_of(note.time);
            if !out(cy) {
                let cx = view.lane_x(note.lane);
                line(ctx, (cx - width / 2.0 - 4.0, cy), (cx + width / 2.0 + 4.0, cy));
            }
        }
        ctx.restore();
    }

    fn chart(
        ctx: &Ctx,
        view: &View,
        theme: &Theme,
        state: &EditorState,
        hover: Option<(f64, f64)>,
        issues: &BTreeMap<String, Vec<LintIssue>>,
    ) {
        let notes = &state.charts[state.active].notes;
        let range = view.visible(notes);
        let width = note_width(view);
        // Every note at the hovered one's time lifts with it.
        let hovered = hover.and_then(|(x, y)| {
            notes[range.clone()]
                .iter()
                .filter(|note| (x - view.lane_x(note.lane)).abs() <= view.lane_width() * 0.5)
                .map(|note| ((y - view.y_of(note.time)).abs(), note.time))
                .filter(|(dy, _)| *dy < NOTE_H)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, time)| time)
        });
        for note in &notes[range] {
            let (cx, cy) = (view.lane_x(note.lane), view.y_of(note.time));
            if note.kind == SliceType::Long
                && let Some(duration) = note.duration.filter(|d| *d != 0.0)
            {
                let top = view.y_of(note.time + duration);
                ctx.save();
                ctx.set_global_alpha(if note.auto { 0.35 } else { 0.6 });
                ctx.set_fill_style_str(&theme.hold_trail);
                round_rect(ctx, cx - 8.0, top, 16.0, cy - top, 6.0);
                ctx.fill();
                ctx.restore();
            }
            if cy < -NOTE_H || cy > view.height + NOTE_H {
                continue;
            }
            let color = theme.quant(quantization_of(note.time, &state.timing_points));
            ctx.save();
            // What the generator made and nobody touched is fainter.
            let alpha = if note.auto { 0.55 } else { 1.0 };
            ctx.set_global_alpha(alpha);
            ctx.set_fill_style_str(color);
            if theme.glow {
                ctx.set_shadow_color(&theme.shadow_dark);
                ctx.set_shadow_blur(6.0);
                ctx.set_shadow_offset_x(2.0);
                ctx.set_shadow_offset_y(2.0);
            }
            shape(ctx, note.kind, cx, cy, width);
            if note.kind == SliceType::Silent {
                ctx.set_global_alpha(alpha * 0.5);
                ctx.set_stroke_style_str(color);
                ctx.set_line_width(2.0);
                ctx.stroke();
            } else {
                ctx.fill();
            }
            ctx.restore();
            let ring = |alpha: f64, width_line: f64, grown: f64| {
                ctx.save();
                ctx.set_stroke_style_str(&theme.primary);
                ctx.set_global_alpha(alpha);
                ctx.set_line_width(width_line);
                shape(ctx, note.kind, cx, cy, width + grown);
                ctx.stroke();
                ctx.restore();
            };
            if hovered.is_some_and(|time| (note.time - time).abs() < 0.002) {
                ring(0.5, 2.0, 8.0);
            }
            if note.selected {
                ring(1.0, 2.5, 12.0);
            }
            // Solid for an error, dashed for a warning, and a "!" beside it.
            if let Some(found) = issues.get(&note.id) {
                let error = found.iter().any(|issue| issue.severity == Severity::Error);
                let color = if error { &theme.danger } else { &theme.warning };
                ctx.save();
                ctx.set_stroke_style_str(color);
                ctx.set_fill_style_str(color);
                ctx.set_line_width(2.0);
                dash(ctx, if error { &[] } else { &[5.0, 3.0] });
                shape(ctx, note.kind, cx, cy, width + 6.0);
                ctx.stroke();
                ctx.set_font("700 12px sans-serif");
                ctx.set_text_align("left");
                ctx.set_text_baseline("middle");
                let _ = ctx.fill_text("!", cx + width / 2.0 + 10.0, cy);
                ctx.restore();
            }
        }
    }

    /// What the playtest's judge said of each note, fading.
    fn hits(ctx: &Ctx, view: &View, notes: &[EditorNote], session: &PlaytestSession) {
        let width = note_width(view);
        let now = kit::browser::now();
        ctx.save();
        ctx.set_line_width(3.0);
        for note in &notes[view.visible(notes)] {
            let Some(mark) = session.hit_of(&note.id) else { continue };
            let age = now - mark.at;
            let cy = view.y_of(note.time);
            if age > HIT_FADE_MS || cy < -NOTE_H || cy > view.height + NOTE_H {
                continue;
            }
            ctx.set_global_alpha((1.0 - age / HIT_FADE_MS).clamp(0.0, 1.0));
            ctx.set_stroke_style_str(if mark.hit { HIT } else { MISS });
            shape(ctx, note.kind, view.lane_x(note.lane), cy, width + 14.0);
            ctx.stroke();
        }
        ctx.restore();
    }
}
