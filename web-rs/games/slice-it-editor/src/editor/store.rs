//! The editor's document and view (`store.ts`): [`EditorState`], a plain value the page owns. Nothing sets `charts`
//! but a [`Command`], a selection, a load and the saves' marks.

use std::collections::BTreeSet;
use std::rc::Rc;

use serde::Serialize;

use super::artefacts::EditorArtefacts;
use super::clipboard::{self, ClipboardData, ClipboardResult, EditContext, Outcome};
use super::commands::Command;
use super::generate::{DifficultyPlan, GeneratePlan};
use super::lint::LintResult;
use super::types::{
    Charts, DIFFICULTIES, Difficulty, EditorChart, EditorNote, EditorTool, LintCode, NestingMode, SliceType, SvPoint,
    TimingPoint, single_timing_point,
};

pub const HISTORY_LIMIT: usize = 200;
/// Pixels a second at zoom 1.
pub const BASE_PIXELS_PER_SECOND: f64 = 260.0;
pub const MIN_ZOOM: f64 = 0.15;
pub const MAX_ZOOM: f64 = 6.0;

kit::names!(LoadState { Idle = "idle", Loading = "loading", Ready = "ready", Error = "error" });
kit::names!(SelectMode { Replace = "replace", Add = "add", Toggle = "toggle" });

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSong {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub duration: f64,
    pub bpm: f64,
    pub audio_url: String,
}

/// By difficulty, in [`DIFFICULTIES`]' order.
pub type ChartIds = [Option<String>; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct EditorLoadPayload {
    pub song: EditorSong,
    pub keys: i32,
    pub charts: Charts,
    pub chart_ids: ChartIds,
    pub chart_status: [String; 4],
    pub timing_points: Vec<TimingPoint>,
    pub sv_points: Vec<SvPoint>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LintFocus {
    pub code: LintCode,
    pub time: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Loop {
    pub start: f64,
    pub end: f64,
}

/// The lists that were sent, for [`EditorState::mark_saved`].
pub type Saved = Vec<(Difficulty, Rc<Vec<EditorNote>>)>;

#[derive(Clone, Debug)]
pub struct EditorState {
    pub song: Option<EditorSong>,
    pub keys: i32,
    pub chart_ids: ChartIds,
    /// `draft` or `public`.
    pub chart_status: [String; 4],
    pub charts: Charts,
    pub active: Difficulty,
    pub timing_points: Vec<TimingPoint>,
    pub sv_points: Vec<SvPoint>,

    pub load_state: LoadState,
    pub error: Option<String>,
    pub saving: bool,
    /// Milliseconds since 1970.
    pub last_saved_at: Option<f64>,

    /// Seconds.
    pub playhead: f64,
    pub zoom: f64,
    pub playing: bool,
    pub playback_rate: f64,
    pub view_height: f64,
    pub loop_range: Option<Loop>,
    pub playtesting: bool,

    pub preview: Option<Rc<GeneratePlan>>,
    pub version_preview: Option<Rc<DifficultyPlan>>,
    pub artefacts: Option<Rc<EditorArtefacts>>,
    pub show_ghosts: bool,
    pub lint: Rc<LintResult>,
    pub lint_focus: Option<LintFocus>,

    pub tool: EditorTool,
    /// One of `SNAP_DIVISIONS`.
    pub snap: u32,
    pub snap_enabled: bool,
    pub place_type: SliceType,
    pub nesting_mode: NestingMode,

    pub clipboard: Option<ClipboardData>,

    pub undo_stack: Vec<Rc<Command>>,
    pub redo_stack: Vec<Rc<Command>>,
    /// Bumped by every change of the document.
    pub revision: u64,
    pub last_saved_revision: u64,
}

pub fn empty_chart(difficulty: Difficulty, keys: i32) -> EditorChart {
    let mut name = difficulty.word().to_owned();
    name[..1].make_ascii_uppercase();
    EditorChart { difficulty, keys, name, notes: Rc::new(Vec::new()), dirty: false, rating: None }
}

pub fn empty_charts(keys: i32) -> Charts {
    Charts {
        easy: empty_chart(Difficulty::Easy, keys),
        normal: empty_chart(Difficulty::Normal, keys),
        hard: empty_chart(Difficulty::Hard, keys),
        expert: empty_chart(Difficulty::Expert, keys),
    }
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            song: None,
            keys: 2,
            chart_ids: Default::default(),
            chart_status: std::array::from_fn(|_| "draft".to_owned()),
            charts: empty_charts(2),
            active: Difficulty::Normal,
            timing_points: single_timing_point(120.0, 4.0),
            sv_points: Vec::new(),
            load_state: LoadState::Idle,
            error: None,
            saving: false,
            last_saved_at: None,
            playhead: 0.0,
            zoom: 1.0,
            view_height: 0.0,
            playing: false,
            playback_rate: 1.0,
            loop_range: None,
            playtesting: false,
            preview: None,
            version_preview: None,
            artefacts: None,
            show_ghosts: true,
            lint: Rc::new(LintResult::default()),
            lint_focus: None,
            tool: EditorTool::Select,
            snap: 4,
            snap_enabled: true,
            place_type: SliceType::Standard,
            nesting_mode: NestingMode::Cascade,
            clipboard: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            revision: 0,
            last_saved_revision: 0,
        }
    }
}

impl EditorState {
    pub fn load(&mut self, payload: EditorLoadPayload) {
        self.timing_points = if payload.timing_points.is_empty() {
            single_timing_point(payload.song.bpm, 4.0)
        } else {
            payload.timing_points
        };
        self.song = Some(payload.song);
        self.keys = payload.keys;
        self.charts = payload.charts;
        self.chart_ids = payload.chart_ids;
        self.chart_status = payload.chart_status;
        self.sv_points = payload.sv_points;
        self.load_state = LoadState::Ready;
        self.error = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.revision = 0;
        self.last_saved_revision = 0;
        self.playhead = 0.0;
        self.lint = Rc::new(LintResult::default());
        self.lint_focus = None;
        self.artefacts = None;
        self.version_preview = None;
    }

    pub fn fail(&mut self, message: impl Into<String>) {
        self.load_state = LoadState::Error;
        self.error = Some(message.into());
    }

    /// Every edit goes through here. `merge` is a drag's: the document advances by this command, and the history's
    /// last entry becomes both. Gives back the entry, which `undo_stack.last()` is (`Rc::ptr_eq`).
    pub fn apply(&mut self, command: Option<Command>, merge: bool) -> Option<Rc<Command>> {
        let command = command?;
        self.charts = command.apply(&self.charts);
        self.retime(&command, true);
        let merged = self.undo_stack.last().filter(|_| merge).and_then(|previous| command.merge_with(previous));
        let entry = match merged {
            Some(merged) => {
                self.undo_stack.pop();
                Rc::new(merged)
            }
            None => Rc::new(command),
        };
        self.undo_stack.push(entry.clone());
        if self.undo_stack.len() > HISTORY_LIMIT {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.changed();
        Some(entry)
    }

    pub fn undo(&mut self) {
        let Some(command) = self.undo_stack.pop() else { return };
        self.charts = command.invert(&self.charts);
        self.retime(&command, false);
        self.redo_stack.push(command);
        self.changed();
    }

    pub fn redo(&mut self) {
        let Some(command) = self.redo_stack.pop() else { return };
        self.charts = command.apply(&self.charts);
        self.retime(&command, true);
        self.undo_stack.push(command);
        self.changed();
    }

    /// A preview was made against the chart as it was.
    fn changed(&mut self) {
        self.revision += 1;
        self.preview = None;
        self.version_preview = None;
    }

    fn retime(&mut self, command: &Command, forward: bool) {
        if let Some(map) = command.timing(forward) {
            self.timing_points = map.timing_points;
            self.sv_points = map.sv_points;
        }
    }

    pub fn set_active(&mut self, difficulty: Difficulty) {
        self.active = difficulty;
    }

    pub fn set_playhead(&mut self, seconds: f64) {
        let end = self.song.as_ref().map_or(9_007_199_254_740_991.0, |song| song.duration);
        self.playhead = seconds.min(end).max(0.0);
    }

    pub fn set_zoom(&mut self, zoom: f64) {
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    pub fn set_view_height(&mut self, height: f64) {
        self.view_height = height;
    }

    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
    }

    pub fn set_playback_rate(&mut self, rate: f64) {
        self.playback_rate = rate.clamp(0.25, 2.0);
    }

    pub fn set_loop(&mut self, range: Option<Loop>) {
        self.loop_range = range.filter(|r| r.end > r.start);
    }

    pub fn set_playtesting(&mut self, playtesting: bool) {
        self.playtesting = playtesting;
    }

    pub fn set_preview(&mut self, preview: Option<GeneratePlan>) {
        self.preview = preview.map(Rc::new);
    }

    pub fn set_version_preview(&mut self, plan: Option<DifficultyPlan>) {
        self.version_preview = plan.map(Rc::new);
    }

    /// The map is the song's and stored on every chart row, so all four are dirty. Not a history step.
    pub fn set_timing_points(&mut self, points: Vec<TimingPoint>) {
        self.timing_points = points;
        self.all_dirty();
    }

    pub fn set_sv_points(&mut self, points: Vec<SvPoint>) {
        self.sv_points = points;
        self.all_dirty();
    }

    fn all_dirty(&mut self) {
        for difficulty in DIFFICULTIES {
            self.charts[difficulty].dirty = true;
        }
        self.revision += 1;
    }

    pub fn set_artefacts(&mut self, artefacts: Option<Rc<EditorArtefacts>>) {
        self.artefacts = artefacts;
    }

    pub fn set_show_ghosts(&mut self, show: bool) {
        self.show_ghosts = show;
    }

    /// A result older than the one held is dropped.
    pub fn set_lint(&mut self, lint: LintResult) {
        if lint.revision >= self.lint.revision {
            self.lint = Rc::new(lint);
        }
    }

    pub fn set_lint_focus(&mut self, focus: Option<LintFocus>) {
        self.lint_focus = focus;
    }

    pub fn set_chart_status(&mut self, difficulty: Difficulty, status: &str) {
        self.chart_status[difficulty as usize] = status.to_owned();
    }

    pub fn set_tool(&mut self, tool: EditorTool) {
        self.tool = tool;
    }

    pub fn set_snap(&mut self, snap: u32) {
        self.snap = snap;
    }

    pub fn set_snap_enabled(&mut self, enabled: bool) {
        self.snap_enabled = enabled;
    }

    pub fn set_place_type(&mut self, kind: SliceType) {
        self.place_type = kind;
    }

    pub fn set_nesting_mode(&mut self, mode: NestingMode) {
        self.nesting_mode = mode;
    }

    /// Selection is view state: the list is replaced only when a flag changes, and the chart is not dirtied.
    fn reselect(&mut self, next: impl Fn(&EditorNote) -> bool) {
        let chart = &mut self.charts[self.active];
        if chart.notes.iter().all(|n| n.selected == next(n)) {
            return;
        }
        chart.notes = Rc::new(chart.notes.iter().map(|n| EditorNote { selected: next(n), ..n.clone() }).collect());
    }

    pub fn set_selection(&mut self, ids: &[String], mode: SelectMode) {
        let ids: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
        self.reselect(|note| {
            let named = ids.contains(note.id.as_str());
            match mode {
                SelectMode::Replace => named,
                SelectMode::Add => named || note.selected,
                SelectMode::Toggle => named != note.selected,
            }
        });
    }

    pub fn clear_selection(&mut self) {
        self.reselect(|_| false);
    }

    pub fn select_all(&mut self) {
        self.reselect(|_| true);
    }

    /// The selected notes of the open difficulty.
    pub fn selected_notes(&self) -> Vec<EditorNote> {
        clipboard::selection_of(&self.charts, self.active)
    }

    fn context(&self) -> EditContext<'_> {
        EditContext {
            charts: &self.charts,
            difficulty: self.active,
            keys: self.keys,
            nesting: self.nesting_mode,
            timing_points: &self.timing_points,
            sv_points: &self.sv_points,
            snap: self.snap,
            snap_enabled: self.snap_enabled,
            playhead: self.playhead,
        }
    }

    /// An operation as one step, then its notes selected.
    fn commit(&mut self, outcome: Outcome) -> ClipboardResult {
        if outcome.command.is_some() {
            self.apply(outcome.command, false);
            if let Some(ids) = outcome.select {
                self.set_selection(&ids, SelectMode::Replace);
            }
        }
        outcome.result
    }

    pub fn copy(&mut self) -> ClipboardResult {
        let Some(clip) = clipboard::copy_selection(&self.selected_notes(), self.keys) else {
            return ClipboardResult::NothingSelected;
        };
        let count = clip.notes.len();
        self.clipboard = Some(clip);
        ClipboardResult::Copied { count }
    }

    pub fn cut(&mut self) -> ClipboardResult {
        let (outcome, clip) = clipboard::cut_selection(&self.context());
        if clip.is_some() {
            self.clipboard = clip;
        }
        self.commit(outcome)
    }

    pub fn paste(&mut self, mirrored: bool) -> ClipboardResult {
        let outcome = clipboard::paste_at(&self.context(), self.clipboard.as_ref(), mirrored);
        self.commit(outcome)
    }

    pub fn duplicate(&mut self) -> ClipboardResult {
        let outcome = clipboard::duplicate_selection(&self.context());
        self.commit(outcome)
    }

    pub fn mirror(&mut self) -> ClipboardResult {
        let outcome = clipboard::mirror_lanes(&self.context());
        self.commit(outcome)
    }

    pub fn quantize(&mut self) -> ClipboardResult {
        let outcome = clipboard::quantize_selection(&self.context());
        self.commit(outcome)
    }

    pub fn scale_timing(&mut self, percent: f64) -> ClipboardResult {
        let outcome = clipboard::scale_selection(&self.context(), percent);
        self.commit(outcome)
    }

    pub fn insert_time(&mut self) -> ClipboardResult {
        let outcome = clipboard::insert_time(&self.context());
        self.commit(outcome)
    }

    pub fn remove_time(&mut self) -> ClipboardResult {
        let outcome = clipboard::remove_time(&self.context());
        self.commit(outcome)
    }

    pub fn set_saving(&mut self, saving: bool) {
        self.saving = saving;
    }

    /// The document as of `revision` reached the server. A chart is clean only when its list is still the one sent.
    pub fn mark_saved(&mut self, revision: u64, saved: &Saved, now: f64) {
        self.last_saved_revision = revision;
        self.last_saved_at = Some(now);
        self.saving = false;
        for (difficulty, sent) in saved {
            let chart = &mut self.charts[*difficulty];
            if Rc::ptr_eq(&chart.notes, sent) {
                chart.dirty = false;
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
