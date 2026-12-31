//! The chart editor's screen (`ChartEditor.tsx`): its state, messages and keys. `crate::editor` has the document and
//! what edits do to it; here is when they happen, what is asked of the server and what is drawn.

mod dialogs;
mod icons;
mod overview;
mod parts;
mod rail;
mod timeline;
mod toolbar;

use std::collections::BTreeMap;
use std::rc::Rc;

use kit::cx::Answer;
use kit::tape::Track;
use kit::{Cx, Game, Html, Key, Pointer, Pointing, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

pub use overview::Misses;
use timeline::Timeline;

use crate::editor::api_client::{self, VERSIONS_LIMIT};
use crate::editor::api_schemas::{ChartDto, ChartMissesDto, ChartRevisionDetailDto, ChartRevisionDto, RevisionKind};
use crate::editor::artefacts::{ArtefactsInput, StoredAnalysis, build_artefacts, read_analysis};
use crate::editor::clipboard::ClipboardResult;
use crate::editor::commands::{Command, retype_notes, set_duration};
use crate::editor::generate::{GenerateOptions, GenerateScope, build_generate_plan, plan_command};
use crate::editor::lint::{group_findings, issues_by_note, request_of};
use crate::editor::lint_runner::LintRunner;
use crate::editor::nesting::{nested_delete, nested_move, repair_nesting};
use crate::editor::overview::{MINIMAP_STEP_SECONDS, issue_order, next_issue, prev_issue, time_at_fraction};
use crate::editor::playtest::{PlaytestSession, start_editor_playtest, stop_editor_playtest};
use crate::editor::restore::{restore_version_command, version_preview_plan};
use crate::editor::snap::{meter_at, snap_step_seconds};
use crate::editor::store::{EditorState, LintFocus, LoadState, Saved, SelectMode};
use crate::editor::sv::{with_sv_point, without_sv_point};
use crate::editor::types::{
    DIFFICULTIES, Difficulty, EditorTool, LintCode, NestingMode, SNAP_DIVISIONS, SvPoint, TimingPoint, to_slices,
};
use crate::engine::game::Effect;
use crate::engine::input::lane_for_key;
use crate::engine::settings::{STORAGE_KEY, Settings};
use crate::engine::types::SliceSong;

/// Autosave: a timer, not a write for every change.
const AUTOSAVE_MS: f64 = 20_000.0;
const TOAST_MS: f64 = 4_000.0;
const MISSES_STALE_MS: f64 = 60_000.0;
/// How far a regenerate of "this section" reaches around the playhead with nothing selected.
const RANGE_SECONDS: f64 = 12.0;

/// An operation of the clipboard or on time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Copy,
    Cut,
    Paste,
    PasteMirrored,
    Duplicate,
    Mirror,
    Quantize,
    Scale,
    InsertTime,
    RemoveTime,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Scope {
    #[default]
    AutoOnly,
    Range,
    FillGaps,
    ReplaceAll,
}

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Space(bool),
    StopPlay,
    LaneDown(i32),
    LaneUp(i32),
    Sheet,
    Deselect,
    Delete,
    /// Up or down the song: by the grid, by a millisecond, or the playhead alone.
    Step {
        up: bool,
        alt: bool,
        shift: bool,
    },
    Lane(i32),
    Bar(i32),
    Home,
    End,
    Snap(i32),
    NextTab(bool),
    TabMove(Difficulty),
    Issue(bool),
    Undo,
    Redo,
    SelectAll,
    ToggleSnap,
    Type(usize),
    MenuFocus(usize),
    HeatFocus(usize),
    Overview(f64),
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Song(Answer),
    #[serde(skip)]
    Seeded(Answer),
    #[serde(skip)]
    Key(Act),
    #[serde(skip)]
    Pointer(Pointer),
    #[serde(skip)]
    Resized(f64, f64),
    Tab(Difficulty),
    Nesting(String),
    Repair,
    Tool(EditorTool),
    PlaceType(String),
    Snap(String),
    SnapToggle,
    Zoom(bool),
    Undo,
    Redo,
    Ghosts,
    Menu(bool),
    Run(Op),
    Play(bool),
    Versions(bool),
    Save,
    Autosave,
    Away,
    Lint,
    #[serde(skip)]
    Saved(u32, Answer),
    Shortcuts(bool),
    CloseDialog,
    Seek(f64),
    Retype(String),
    Duration(String),
    DeleteSelection,
    StepIssue(bool),
    LintScope,
    LintExpand(String),
    LintGo(usize),
    Publish,
    #[serde(skip)]
    Published(Difficulty, Answer),
    TimingAdd,
    Bpm(usize, String),
    Meter(usize, String),
    TimingRemove(usize),
    SvAdd,
    SvSet(usize, String),
    SvRemove(usize),
    Scope(Scope),
    Preserve,
    Gap(String),
    Density(String),
    GenDifficulty(String),
    Cascade,
    Confirm,
    GenPreview,
    GenApply,
    GenDiscard,
    Reseed,
    ScaleInput(String),
    ScaleApply,
    NameAsk,
    Name(String),
    NameOk,
    NameCancel,
    VersionsRetry,
    VersionPreview(String),
    VersionRestore(String),
    #[serde(skip)]
    VersionList(u32, Answer),
    #[serde(skip)]
    Revision(bool, Difficulty, Answer),
    PreviewRestore,
    PreviewStop,
    ToastUndo,
    ToastGone(u32),
    #[serde(skip)]
    Misses(String, Answer),
}

pub enum VersionList {
    Loading,
    Failed(String),
    Known(Vec<ChartRevisionDto>),
}

pub struct Toast {
    turn: u32,
    text: String,
    error: bool,
    /// The restore this toast can take back, while it is the last step.
    undo: Option<Rc<Command>>,
}

/// A save under way: one write for each difficulty.
struct Batch {
    turn: u32,
    left: usize,
    revision: u64,
    saved: Saved,
    timing: (Vec<TimingPoint>, Vec<SvPoint>),
    manual: bool,
    label: bool,
}

enum Persist {
    Busy,
    Nothing,
    Sent,
}

pub struct Form {
    scope: Scope,
    preserve: bool,
    gap: f64,
    density: i32,
    difficulty: Option<Difficulty>,
    cascade: bool,
    confirmed: bool,
    seed: u64,
    ran: bool,
    last: Option<GenerateOptions>,
}

pub struct Editor {
    pub state: EditorState,
    song_id: String,
    player: Settings,
    song: Option<SliceSong>,
    analysis: Option<StoredAnalysis>,
    timeline: Timeline,
    announcement: String,
    menu: bool,
    shortcuts: bool,
    scale: Option<String>,
    versions_open: bool,
    versions: VersionList,
    version_turn: u32,
    version_busy: Option<String>,
    preview_when: String,
    naming: Option<String>,
    name_problem: Option<String>,
    toast: Option<Toast>,
    turn: u32,
    lint_runner: LintRunner,
    linted: Option<(u64, NestingMode)>,
    lint_all: bool,
    lint_open: Option<LintCode>,
    batch: Option<Batch>,
    /// The difficulty a press of Publish is about, until it is answered.
    publishing: Option<Difficulty>,
    /// It waits for the save before it.
    publish_waits: bool,
    generate: Form,
    misses: BTreeMap<String, (Misses, f64)>,
    session: Option<PlaytestSession>,
    judgement: String,
    /// The track the player holds.
    loaded_url: Option<String>,
    /// What goes before a path of `public/`: the hit sounds may be on a CDN.
    assets: kit::asset::Assets,
    dragging_overview: bool,
    #[cfg(target_arch = "wasm32")]
    theme: Option<timeline::Theme>,
}

pub fn difficulty_label(difficulty: Difficulty) -> &'static str {
    let t = use_t("r-slice-it");
    match difficulty {
        Difficulty::Easy => t.s("editor-difficulty-easy", "Easy"),
        Difficulty::Normal => t.s("editor-difficulty-normal", "Normal"),
        Difficulty::Hard => t.s("editor-difficulty-hard", "Hard"),
        Difficulty::Expert => t.s("editor-difficulty-expert", "Expert"),
    }
}

/// A quantisation as a fraction (`QUANT_LABELS`).
fn snap_label(division: u32) -> &'static str {
    match division {
        1 => "1/4",
        2 => "1/8",
        3 => "1/12",
        4 => "1/16",
        6 => "1/24",
        8 => "1/32",
        _ => "off-grid",
    }
}

/// A seed that is a song's own, so that opening it again generates the same.
fn seed_of(id: &str) -> u64 {
    let hash = id.encode_utf16().fold(2_166_136_261u32, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(16_777_619));
    u64::from(hash)
}

fn parse(written: &str) -> Option<f64> {
    written.trim().parse::<f64>().ok().filter(|value| value.is_finite())
}

/// What a clipboard operation is announced with (`useClipboardActions.ts`).
fn describe(result: &ClipboardResult) -> String {
    let t = use_t("slice-it-clipboard");
    let unit = |division: u32| if division == 1 { "1".to_owned() } else { format!("1/{division}") };
    let extras = |clamped: usize, skipped: usize| {
        let mut out = String::new();
        if clamped > 0 {
            out.push(' ');
            out.push_str(&t.count(
                "announce-clamped",
                "{{count}} clamped to the chart’s lanes.",
                "{{count}} clamped to the chart’s lanes.",
                clamped as i64,
            ));
        }
        if skipped > 0 {
            out.push(' ');
            out.push_str(&t.count(
                "announce-skipped",
                "{{count}} skipped, already there.",
                "{{count}} skipped, already there.",
                skipped as i64,
            ));
        }
        out
    };
    let merged = |merged: usize| {
        if merged == 0 {
            return String::new();
        }
        [
            " ",
            &t.count(
                "announce-merged",
                "{{count}} merged into an earlier note.",
                "{{count}} merged into an earlier note.",
                merged as i64,
            ),
        ]
        .concat()
    };
    match *result {
        ClipboardResult::NothingSelected => t.s("announce-select-first", "Select notes first").to_owned(),
        ClipboardResult::ClipboardEmpty => t.s("announce-clipboard-empty", "Nothing copied yet").to_owned(),
        ClipboardResult::NothingChanged => t.s("announce-nothing-changed", "Nothing to change").to_owned(),
        ClipboardResult::Copied { count } => {
            t.count("announce-copied", "Copied {{count}} note", "Copied {{count}} notes", count as i64).into_owned()
        }
        ClipboardResult::Cut { count } => {
            t.count("announce-cut", "Cut {{count}} note", "Cut {{count}} notes", count as i64).into_owned()
        }
        ClipboardResult::Pasted { count, clamped, skipped, mirrored } => {
            let said = if mirrored {
                t.count(
                    "announce-pasted-mirrored",
                    "Pasted {{count}} note, mirrored.",
                    "Pasted {{count}} notes, mirrored.",
                    count as i64,
                )
            } else {
                t.count("announce-pasted", "Pasted {{count}} note.", "Pasted {{count}} notes.", count as i64)
            };
            said.into_owned() + &extras(clamped, skipped)
        }
        ClipboardResult::Duplicated { count, clamped, skipped } => {
            t.count(
                "announce-duplicated",
                "Duplicated {{count}} note one measure on.",
                "Duplicated {{count}} notes one measure on.",
                count as i64,
            )
            .into_owned()
                + &extras(clamped, skipped)
        }
        ClipboardResult::Mirrored { count, skipped } => {
            let mut said = t
                .count("announce-mirrored", "Mirrored {{count}} note.", "Mirrored {{count}} notes.", count as i64)
                .into_owned();
            if skipped > 0 {
                said.push(' ');
                said.push_str(&t.count(
                    "announce-mirror-blocked",
                    "{{count}} left in place, the mirrored lane is taken.",
                    "{{count}} left in place, the mirrored lane is taken.",
                    skipped as i64,
                ));
            }
            said
        }
        ClipboardResult::Quantized { count, merged: folded, division } => {
            let said = t.count(
                "announce-quantized",
                "Quantized {{count}} note to 1/{{division}}.",
                "Quantized {{count}} notes to 1/{{division}}.",
                count as i64,
            );
            said.replace("{{division}}", &division.to_string()) + &merged(folded)
        }
        ClipboardResult::Scaled { count, merged: folded, percent } => {
            let said = t.count(
                "announce-scaled",
                "Scaled {{count}} note to {{percent}}%.",
                "Scaled {{count}} notes to {{percent}}%.",
                count as i64,
            );
            said.replace("{{percent}}", &percent.to_string()) + &merged(folded)
        }
        ClipboardResult::Inserted { at, division, moved } => t
            .with(
                "announce-inserted",
                "Inserted {{unit}} beat at {{time}}; {{moved}} notes moved.",
                &[("unit", &unit(division)), ("time", &parts::format_time(at)), ("moved", &moved)],
            )
            .into_owned(),
        ClipboardResult::Removed { at, division, moved, deleted } => t
            .with(
                "announce-removed",
                "Removed {{unit}} beat at {{time}}; {{deleted}} notes deleted, {{moved}} moved.",
                &[
                    ("unit", &unit(division)),
                    ("time", &parts::format_time(at)),
                    ("deleted", &deleted),
                    ("moved", &moved),
                ],
            )
            .into_owned(),
    }
}

/// The key of an operation (`clipboard-keys.ts`).
fn op_of(key: &Key) -> Option<Op> {
    if key.alt {
        return None;
    }
    let letter = key.key.to_lowercase();
    if key.ctrl {
        let plain = |op| (!key.shift).then_some(op);
        return match letter.as_str() {
            "c" => plain(Op::Copy),
            "x" => plain(Op::Cut),
            "v" => Some(if key.shift { Op::PasteMirrored } else { Op::Paste }),
            "d" => plain(Op::Duplicate),
            "i" => plain(Op::InsertTime),
            // Ctrl+Shift+I opens the developer tools, so removing time is this.
            "l" => key.shift.then_some(Op::RemoveTime),
            "s" => key.shift.then_some(Op::Scale),
            _ => None,
        };
    }
    match letter.as_str() {
        "h" if !key.shift => Some(Op::Mirror),
        "q" if !key.shift => Some(Op::Quantize),
        _ => None,
    }
}

impl Editor {
    fn ready(&self) -> bool {
        self.state.load_state == LoadState::Ready && self.state.song.is_some()
    }

    fn dirty(&self) -> bool {
        self.ready() && self.state.revision != self.state.last_saved_revision
    }

    fn selected_count(&self) -> usize {
        self.state.charts[self.state.active].notes.iter().filter(|n| n.selected).count()
    }

    fn can_run(&self, op: Op) -> bool {
        match op {
            Op::Copy | Op::Cut | Op::Duplicate | Op::Mirror | Op::Quantize | Op::Scale => self.selected_count() > 0,
            Op::Paste | Op::PasteMirrored => self.state.clipboard.is_some(),
            Op::InsertTime | Op::RemoveTime => true,
        }
    }

    fn misses_of_active(&self) -> Option<&Misses> {
        let id = self.state.chart_ids[self.state.active as usize].as_ref()?;
        self.misses.get(id).map(|(misses, _)| misses)
    }

    fn generate_range(&self) -> (f64, f64) {
        let selected = self.state.selected_notes();
        if let [first, .., last] = selected.as_slice() {
            return (first.time, last.time);
        }
        if let Some(range) = self.state.loop_range {
            return (range.start, range.end);
        }
        let at = f64::from(kit::js::round(self.state.playhead));
        let duration = self.state.song.as_ref().map_or(0.0, |song| song.duration);
        let end = if duration > 0.0 { duration } else { at + RANGE_SECONDS };
        ((at - RANGE_SECONDS).max(0.0), end.min(at + RANGE_SECONDS))
    }

    fn generate_options(&self) -> GenerateOptions {
        let form = &self.generate;
        let scope = match form.scope {
            Scope::ReplaceAll => GenerateScope::ReplaceAll,
            Scope::Range => {
                let (start, end) = self.generate_range();
                GenerateScope::Range { start, end, preserve_edited: form.preserve }
            }
            Scope::FillGaps => GenerateScope::FillGaps { min_gap_seconds: form.gap },
            Scope::AutoOnly => GenerateScope::AutoOnly,
        };
        GenerateOptions {
            scope,
            difficulty: form.difficulty,
            density_bias: f64::from(form.density),
            cascade: form.cascade,
            seed: form.seed,
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.announcement = text.into();
    }

    fn toast(&mut self, text: impl Into<String>, error: bool, undo: Option<Rc<Command>>, cx: &mut Cx<Msg>) {
        self.turn += 1;
        self.toast = Some(Toast { turn: self.turn, text: text.into(), error, undo });
        cx.later(TOAST_MS, Msg::ToastGone(self.turn));
    }

    /// What the server said of a refusal; a request nobody answered has `or`.
    fn refused(answer: &Answer, or: &str) -> String {
        if answer.status == 0 { or.to_owned() } else { api_client::error_message(answer.status, &answer.text) }
    }

    fn fail(&mut self, answer: &Answer) {
        let or = use_t("r-slice-it").s("editor-load-failed", "Could not open this chart.");
        self.state.fail(Self::refused(answer, or));
    }

    fn song_came(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let song = if answer.ok() { kit::json::read::<SliceSong>(&answer.text) } else { None };
        let Some(song) = song else { return self.fail(&answer) };
        self.analysis = read_analysis(&answer.text);
        self.song = Some(song);
        let seed = api_client::seed_request(&self.song_id);
        cx.send_json(seed.method, &seed.path, seed.body, Msg::Seeded);
    }

    fn seeded(&mut self, answer: Answer, cx: &mut Cx<Msg>) {
        let charts: Option<Vec<ChartDto>> = if answer.ok() { api_client::read_seed(&answer.text) } else { None };
        let (Some(charts), Some(song)) = (charts, self.song.take()) else { return self.fail(&answer) };
        self.state.load(api_client::to_load_payload(&song, &charts));
        // The waveform and the onsets are a help and not a need.
        self.build_artefacts();
        cx.later(AUTOSAVE_MS, Msg::Autosave);
    }

    fn build_artefacts(&mut self) {
        let Some(song) = &self.state.song else { return };
        let charts = &self.state.charts;
        let densest = if charts.expert.notes.is_empty() { &charts[self.state.active] } else { &charts.expert };
        let fallback = to_slices(&densest.notes);
        let input = ArtefactsInput { song_id: &song.id, duration: song.duration, bpm: song.bpm, fallback: &fallback };
        let artefacts = build_artefacts(&input, self.analysis.as_ref());
        self.state.set_artefacts(Some(Rc::new(artefacts)));
    }

    /// One write for each difficulty that has changed, and the open one when a version of it is named.
    fn persist(&mut self, manual: bool, label: Option<&str>, cx: &mut Cx<Msg>) -> Persist {
        if self.batch.is_some() {
            return Persist::Busy;
        }
        let revision = self.state.revision;
        if label.is_none() && revision == self.state.last_saved_revision {
            return Persist::Nothing;
        }
        let pending: Vec<Difficulty> = DIFFICULTIES
            .into_iter()
            .filter(|&d| {
                let named = label.is_some() && d == self.state.active;
                self.state.chart_ids[d as usize].is_some() && (self.state.charts[d].dirty || named)
            })
            .collect();
        if pending.is_empty() {
            self.state.mark_saved(revision, &Vec::new(), cx.clock);
            return Persist::Nothing;
        }
        self.turn += 1;
        let turn = self.turn;
        // The very lists that are sent, so that an edit made meanwhile is told from one that went.
        let mut saved = Saved::new();
        for &difficulty in &pending {
            let Some(chart_id) = &self.state.chart_ids[difficulty as usize] else { continue };
            let notes = self.state.charts[difficulty].notes.clone();
            let kind = if manual { RevisionKind::Manual } else { RevisionKind::Autosave };
            let request = api_client::save_request(&api_client::SaveChartInput {
                chart_id,
                notes: to_slices(&notes),
                timing_points: Some(&self.state.timing_points),
                sv_points: Some(&self.state.sv_points),
                kind,
                label: label.filter(|_| difficulty == self.state.active),
                keepalive: false,
            });
            cx.send_json(request.method, &request.path, request.body, move |answer| Msg::Saved(turn, answer));
            saved.push((difficulty, notes));
        }
        self.batch = Some(Batch {
            turn,
            left: saved.len(),
            revision,
            saved,
            timing: (self.state.timing_points.clone(), self.state.sv_points.clone()),
            manual,
            label: label.is_some(),
        });
        self.state.set_saving(true);
        Persist::Sent
    }

    fn saved(&mut self, turn: u32, answer: Answer, cx: &mut Cx<Msg>) {
        let Some(batch) = self.batch.as_mut().filter(|batch| batch.turn == turn) else { return };
        if !answer.ok() {
            // Nothing is marked: all that was dirty is written again next time.
            self.batch = None;
            self.state.set_saving(false);
            if self.publish_waits {
                (self.publish_waits, self.publishing) = (false, None);
            }
            let or = use_t("r-slice-it").s("editor-save-failed", "Could not save the chart");
            return self.toast(Self::refused(&answer, or), true, None, cx);
        }
        batch.left -= 1;
        if batch.left > 0 {
            return;
        }
        let Some(batch) = self.batch.take() else { return };
        self.state.mark_saved(batch.revision, &batch.saved, cx.clock);
        // The timing map is on every chart and is not in the lists: one changed while they were on the way goes next.
        if (&self.state.timing_points, &self.state.sv_points) != (&batch.timing.0, &batch.timing.1) {
            for difficulty in DIFFICULTIES {
                self.state.charts[difficulty].dirty = true;
            }
        }
        if batch.manual {
            let text = if batch.label {
                use_t("chart-history").s("version-saved", "Version saved")
            } else {
                use_t("r-slice-it").s("editor-save-ok", "Chart saved")
            };
            self.toast(text, false, None, cx);
        }
        if batch.label && self.versions_open {
            self.load_versions(cx);
        }
        if self.publish_waits {
            // What was edited meanwhile goes first too: what is published is what the server holds.
            if !matches!(self.persist(true, None, cx), Persist::Sent) {
                self.send_publish(cx);
            }
        }
    }

    fn publish(&mut self, cx: &mut Cx<Msg>) {
        let active = self.state.active;
        if self.publishing.is_some() || self.state.chart_ids[active as usize].is_none() {
            return;
        }
        self.publishing = Some(active);
        self.publish_waits = true;
        if matches!(self.persist(true, None, cx), Persist::Nothing) {
            self.send_publish(cx);
        }
    }

    fn send_publish(&mut self, cx: &mut Cx<Msg>) {
        self.publish_waits = false;
        let Some(difficulty) = self.publishing else { return };
        let Some(chart_id) = &self.state.chart_ids[difficulty as usize] else { return };
        let published = matches!(self.state.chart_status[difficulty as usize].as_str(), "public" | "ranked");
        let request = api_client::publish_request(chart_id, if published { "draft" } else { "public" });
        cx.send_json(request.method, &request.path, request.body, move |answer| Msg::Published(difficulty, answer));
    }

    fn published(&mut self, difficulty: Difficulty, answer: Answer, cx: &mut Cx<Msg>) {
        let t = use_t("r-slice-it");
        self.publishing = None;
        let dto = if answer.ok() { kit::json::read::<ChartDto>(&answer.text) } else { None };
        match dto {
            Some(dto) => {
                self.state.set_chart_status(difficulty, &dto.status);
                let text = if dto.status == "draft" {
                    t.s("editor-unpublish-ok", "Chart returned to draft")
                } else {
                    t.s("editor-publish-ok", "Chart published")
                };
                self.toast(text, false, None, cx);
            }
            None => {
                let or = t.s("editor-publish-failed", "Could not publish this chart");
                self.toast(Self::refused(&answer, or), true, None, cx);
            }
        }
    }

    fn load_versions(&mut self, cx: &mut Cx<Msg>) {
        let Some(chart_id) = &self.state.chart_ids[self.state.active as usize] else { return };
        self.version_turn += 1;
        let turn = self.version_turn;
        self.versions = VersionList::Loading;
        let request = api_client::list_revisions_request(chart_id, VERSIONS_LIMIT);
        cx.get(&request.path, move |answer| Msg::VersionList(turn, answer));
    }

    fn ask_revision(&mut self, id: String, restore: bool, cx: &mut Cx<Msg>) {
        let active = self.state.active;
        let Some(chart_id) = &self.state.chart_ids[active as usize] else { return };
        if self.version_busy.is_some() {
            return;
        }
        let request = api_client::revision_request(chart_id, &id);
        self.version_busy = Some(id);
        cx.get(&request.path, move |answer| Msg::Revision(restore, active, answer));
    }

    fn revision(&mut self, restore: bool, difficulty: Difficulty, answer: Answer, cx: &mut Cx<Msg>) {
        let created = match (&self.versions, &self.version_busy) {
            (VersionList::Known(all), Some(id)) => all.iter().find(|v| v.id == *id).map(|v| v.created_at.clone()),
            _ => None,
        };
        self.version_busy = None;
        let detail = if answer.ok() { kit::json::read::<ChartRevisionDetailDto>(&answer.text) } else { None };
        let Some(detail) = detail else {
            let or = use_t("chart-history").s("error-title", "Could not load versions");
            self.toast(Self::refused(&answer, or), true, None, cx);
            // A version that was pruned: the list is out of date.
            if answer.status == 404 {
                self.load_versions(cx);
            }
            return;
        };
        let when = parts::clock_of(&created.unwrap_or(detail.created_at));
        if restore {
            self.restore(difficulty, &detail.notes, &when, cx);
        } else {
            let plan = version_preview_plan(difficulty, &self.state.charts[difficulty].notes, &detail.notes);
            self.state.set_version_preview(Some(plan));
            self.preview_when = when;
        }
        self.close_versions();
    }

    /// As one edit that can be undone.
    fn restore(
        &mut self,
        difficulty: Difficulty,
        stored: &[crate::editor::types::Slice],
        when: &str,
        cx: &mut Cx<Msg>,
    ) {
        let t = use_t("chart-history");
        let label = format!("Restore version from {when}");
        match restore_version_command(difficulty, &self.state.charts[difficulty].notes, stored, &label) {
            None => {
                let text = t.s("restore-same", "That version is the same as the chart now");
                self.toast(text, false, None, cx);
            }
            Some(command) => {
                let entry = self.state.apply(Some(command), false);
                let text = t.with("restored", "Restored the version from {{when}}", &[("when", &when)]).into_owned();
                self.toast(text, false, entry, cx);
            }
        }
    }

    fn close_versions(&mut self) {
        self.versions_open = false;
        self.naming = None;
    }

    fn stop_play(&mut self, cx: &mut Cx<Msg>) {
        let (_, fx) = stop_editor_playtest(&mut self.state, self.session.take(), &cx.music);
        carry(fx, cx);
        self.judgement.clear();
    }

    fn start_play(&mut self, looped: bool, cx: &mut Cx<Msg>) {
        if !self.ready() {
            return;
        }
        let url = self.state.song.as_ref().map(|song| song.audio_url.clone());
        let held = cx.music.track == Track::Ready && self.loaded_url == url;
        cx.tape(kit::tape::Command::Volume(self.player.music_gain()));
        let started =
            start_editor_playtest(&mut self.state, looped, &self.player, &cx.music, cx.now, held, &self.assets);
        if let Some((session, fx)) = started {
            self.session = Some(session);
            self.loaded_url = url;
            carry(fx, cx);
        }
    }

    fn run_op(&mut self, op: Op) {
        let result = match op {
            Op::Copy => self.state.copy(),
            Op::Cut => self.state.cut(),
            Op::Paste => self.state.paste(false),
            Op::PasteMirrored => self.state.paste(true),
            Op::Duplicate => self.state.duplicate(),
            Op::Mirror => self.state.mirror(),
            Op::Quantize => self.state.quantize(),
            Op::Scale if self.selected_count() == 0 => ClipboardResult::NothingSelected,
            Op::Scale => {
                self.scale = Some("100".to_owned());
                return;
            }
            Op::InsertTime => self.state.insert_time(),
            Op::RemoveTime => self.state.remove_time(),
        };
        self.say(describe(&result));
    }

    fn move_selection(&mut self, time: f64, lane: i32) -> bool {
        let selected = self.state.selected_notes();
        if selected.is_empty() {
            return false;
        }
        let s = &self.state;
        let command = nested_move(s.nesting_mode, &s.charts, s.active, &selected, time, lane, s.keys);
        self.state.apply(command, false);
        let said = use_t("r-slice-it")
            .count("editor-announce-moved", "Moved {{count}} note", "Moved {{count}} notes", selected.len() as i64)
            .into_owned();
        self.say(said);
        true
    }

    fn delete_selection(&mut self) -> usize {
        let selected = self.state.selected_notes();
        if !selected.is_empty() {
            let command = nested_delete(self.state.nesting_mode, &self.state.charts, self.state.active, &selected);
            self.state.apply(command, false);
        }
        selected.len()
    }

    fn step_issue(&mut self, next: bool) -> Option<f64> {
        let issues = issues_by_note(&self.state.lint, self.state.active);
        let notes = &self.state.charts[self.state.active].notes;
        let order = issue_order(notes, &issues);
        let selected = self.state.selected_notes();
        let current = match selected.as_slice() {
            [only] => Some(only.id.as_str()),
            _ => None,
        };
        let pick = if next { next_issue } else { prev_issue };
        let target = pick(&order, self.state.playhead, current)?.clone();
        self.state.set_selection(&[target.note_id], SelectMode::Replace);
        self.state.set_playhead(target.time);
        Some(target.time)
    }

    fn act(&mut self, act: Act, cx: &mut Cx<Msg>) {
        let t = use_t("r-slice-it");
        let overview = use_t("chart-overview");
        match act {
            Act::Space(looped) => {
                if self.state.playtesting {
                    self.stop_play(cx);
                    self.say(t.s("editor-announce-playtest-stopped", "Playtest stopped"));
                } else {
                    self.start_play(looped, cx);
                }
            }
            Act::StopPlay => self.stop_play(cx),
            Act::LaneDown(lane) => {
                if let Some(session) = &mut self.session {
                    let fx = session.press(lane, cx.pressed, &cx.music, cx.now);
                    carry(fx, cx);
                }
            }
            Act::LaneUp(lane) => {
                if let Some(session) = &mut self.session {
                    let fx = session.release(lane, &cx.music, cx.now);
                    carry(fx, cx);
                }
            }
            Act::Sheet => self.shortcuts = !self.shortcuts,
            Act::Deselect => self.state.clear_selection(),
            Act::Delete => {
                let count = self.delete_selection();
                if count > 0 {
                    let said = t.count(
                        "editor-announce-deleted",
                        "Deleted {{count}} note",
                        "Deleted {{count}} notes",
                        count as i64,
                    );
                    self.say(said);
                }
            }
            Act::Step { up, alt, shift } => {
                let sign = if up { 1.0 } else { -1.0 };
                let step = snap_step_seconds(self.state.playhead, self.state.snap, &self.state.timing_points);
                if alt {
                    // Off the grid, by a millisecond.
                    self.move_selection(sign * 0.001, 0);
                } else if shift {
                    self.move_selection(sign * step, 0);
                } else {
                    self.state.set_playhead(self.state.playhead + sign * step);
                }
            }
            Act::Lane(by) => {
                self.move_selection(0.0, by);
            }
            Act::Bar(sign) => {
                let meter = meter_at(self.state.playhead, &self.state.timing_points);
                let bar = snap_step_seconds(self.state.playhead, 1, &self.state.timing_points) * meter;
                self.state.set_playhead(self.state.playhead + f64::from(sign) * bar);
            }
            Act::Home => self.state.set_playhead(0.0),
            Act::End => {
                let end = self.state.song.as_ref().map_or(0.0, |song| song.duration);
                self.state.set_playhead(end);
            }
            Act::Snap(by) => {
                let at = SNAP_DIVISIONS.iter().position(|d| *d == self.state.snap).unwrap_or(0) as i32;
                let to = (at + by).clamp(0, SNAP_DIVISIONS.len() as i32 - 1);
                self.state.set_snap(SNAP_DIVISIONS[to as usize]);
            }
            Act::NextTab(back) => {
                let at = self.state.active as usize;
                let to = if back { at.saturating_sub(1) } else { (at + 1).min(DIFFICULTIES.len() - 1) };
                self.state.set_active(DIFFICULTIES[to]);
            }
            Act::TabMove(to) => {
                self.state.set_active(to);
                cx.focus(format!("#slice-tab-{}", to.word()));
            }
            Act::Issue(next) => {
                let said = match self.step_issue(next) {
                    Some(time) => overview
                        .with("editor-announce-issue", "Issue at {{time}} seconds", &[("time", &format!("{time:.2}"))])
                        .into_owned(),
                    None => overview.s("editor-announce-no-issues", "No issues in this difficulty").to_owned(),
                };
                self.say(said);
            }
            Act::Undo => self.state.undo(),
            Act::Redo => self.state.redo(),
            Act::SelectAll => self.state.select_all(),
            Act::ToggleSnap => self.state.set_snap_enabled(!self.state.snap_enabled),
            Act::Type(at) => {
                let Some(&kind) = rail::SLICE_TYPES.get(at) else { return };
                self.state.set_place_type(kind);
                let selected = self.state.selected_notes();
                if !selected.is_empty() {
                    let command = retype_notes(self.state.active, &selected, kind);
                    self.state.apply(Some(command), false);
                }
            }
            Act::MenuFocus(at) => cx.focus(format!("#slice-edit-menu [data-at=\"menu:{at}\"]")),
            Act::HeatFocus(at) => cx.focus(format!("[data-at=\"heat:{at}\"]")),
            Act::Overview(to) => self.state.set_playhead(to),
        }
    }

    fn change(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        let t = use_t("r-slice-it");
        match msg {
            Msg::Song(answer) => self.song_came(answer, cx),
            Msg::Seeded(answer) => self.seeded(answer, cx),
            Msg::Key(act) => self.act(act, cx),
            Msg::Pointer(pointer) if pointer.on == "timeline" => self.timeline.pointer(&mut self.state, &pointer),
            Msg::Pointer(pointer) => {
                self.dragging_overview = pointer.what != Pointing::Up;
                let duration = self.state.song.as_ref().map_or(0.0, |song| song.duration);
                if pointer.width > 0.0 && pointer.what != Pointing::Up {
                    self.state.set_playhead(time_at_fraction(pointer.x / pointer.width, duration));
                }
            }
            Msg::Resized(width, height) => {
                (self.timeline.width, self.timeline.height) = (width, height);
                self.state.set_view_height(height);
            }
            Msg::Tab(to) => self.state.set_active(to),
            Msg::Nesting(mode) => {
                let mode =
                    [NestingMode::Cascade, NestingMode::Warn, NestingMode::Off].into_iter().find(|m| m.word() == mode);
                if let Some(mode) = mode {
                    self.state.set_nesting_mode(mode);
                }
            }
            Msg::Repair => {
                let command = repair_nesting(&self.state.charts);
                self.state.apply(command, false);
            }
            Msg::Tool(tool) => self.state.set_tool(tool),
            Msg::PlaceType(word) => {
                if let Some(kind) = rail::SLICE_TYPES.into_iter().find(|k| k.word() == word) {
                    self.state.set_place_type(kind);
                }
            }
            Msg::Snap(word) => {
                if let Some(&division) = SNAP_DIVISIONS.iter().find(|d| d.to_string() == word) {
                    self.state.set_snap(division);
                }
            }
            Msg::SnapToggle => self.state.set_snap_enabled(!self.state.snap_enabled),
            Msg::Zoom(closer) => {
                let zoom = self.state.zoom;
                self.state.set_zoom(if closer { zoom * 1.25 } else { zoom / 1.25 });
            }
            Msg::Undo => self.state.undo(),
            Msg::Redo => self.state.redo(),
            Msg::Ghosts => self.state.set_show_ghosts(!self.state.show_ghosts),
            Msg::Menu(open) => {
                self.menu = open;
                cx.focus(if open { "#slice-edit-menu [role=menuitem]:not([disabled])" } else { "#slice-edit-button" });
            }
            Msg::Run(op) => {
                if self.menu {
                    self.menu = false;
                    cx.focus("#slice-edit-button");
                }
                self.run_op(op);
            }
            Msg::Play(looped) => {
                if self.state.playtesting {
                    self.stop_play(cx);
                } else {
                    self.start_play(looped, cx);
                }
            }
            Msg::Versions(open) => {
                if open {
                    self.versions_open = true;
                    self.load_versions(cx);
                } else {
                    self.close_versions();
                }
            }
            Msg::Save => {
                self.persist(true, None, cx);
            }
            Msg::Autosave => {
                self.persist(false, None, cx);
                cx.later(AUTOSAVE_MS, Msg::Autosave);
            }
            Msg::Away => {
                self.persist(false, None, cx);
            }
            Msg::Lint => {
                if let Some(result) = self.lint_runner.poll(cx.now) {
                    self.state.set_lint(result);
                }
            }
            Msg::Saved(turn, answer) => self.saved(turn, answer, cx),
            Msg::Shortcuts(open) => self.shortcuts = open,
            Msg::CloseDialog => {
                if self.scale.take().is_none() && !std::mem::take(&mut self.shortcuts) {
                    if self.naming.take().is_some() {
                        cx.focus("#slice-save-version");
                    } else {
                        self.close_versions();
                    }
                }
            }
            Msg::Seek(time) => self.state.set_playhead(time),
            Msg::Retype(word) => {
                let selected = self.state.selected_notes();
                if let Some(kind) = rail::SLICE_TYPES.into_iter().find(|k| k.word() == word) {
                    let command = retype_notes(self.state.active, &selected, kind);
                    self.state.apply(Some(command), false);
                }
            }
            Msg::Duration(written) => {
                let selected = self.state.selected_notes();
                if let Some(seconds) = parse(&written).filter(|_| !selected.is_empty()) {
                    let command = set_duration(self.state.active, &selected, seconds);
                    self.state.apply(Some(command), false);
                }
            }
            Msg::DeleteSelection => {
                self.delete_selection();
            }
            Msg::StepIssue(next) => {
                self.step_issue(next);
            }
            Msg::LintScope => self.lint_all = !self.lint_all,
            Msg::LintExpand(word) => {
                let open = self.lint_open.map(LintCode::word) == Some(word.as_str());
                let lint = &self.state.lint;
                self.lint_open =
                    (!open).then(|| lint.findings.iter().map(|f| f.code).find(|c| c.word() == word)).flatten();
            }
            Msg::LintGo(at) => {
                let groups = group_findings(&self.state.lint, (!self.lint_all).then_some(self.state.active));
                let found = groups.iter().find(|g| Some(g.code) == self.lint_open).and_then(|g| g.findings.get(at));
                let Some(finding) = found.cloned() else { return };
                self.state.set_active(finding.difficulty);
                self.state.set_playhead(finding.time);
                self.state.set_lint_focus(Some(LintFocus { code: finding.code, time: finding.time }));
                if let Some(id) = finding.note_id.clone() {
                    self.state.set_selection(&[id], SelectMode::Replace);
                }
            }
            Msg::Publish => self.publish(cx),
            Msg::Published(difficulty, answer) => self.published(difficulty, answer, cx),
            Msg::TimingAdd => {
                let at = self.state.playhead;
                let before = self.state.timing_points.iter().rev().find(|p| p.time <= at);
                let next = TimingPoint {
                    time: at,
                    bpm: before.map_or(120.0, |p| p.bpm),
                    meter: before.map_or(4.0, |p| p.meter),
                };
                let mut points: Vec<TimingPoint> =
                    self.state.timing_points.iter().copied().filter(|p| (p.time - at).abs() > 1e-3).collect();
                points.push(next);
                points.sort_by(|a, b| a.time.total_cmp(&b.time));
                self.state.set_timing_points(points);
            }
            Msg::Bpm(at, written) => self.edit_timing(at, parse(&written), |p, v| p.bpm = v),
            Msg::Meter(at, written) => self.edit_timing(at, parse(&written), |p, v| p.meter = v),
            Msg::TimingRemove(at) => {
                if at > 0 && at < self.state.timing_points.len() {
                    let mut points = self.state.timing_points.clone();
                    points.remove(at);
                    self.state.set_timing_points(points);
                }
            }
            Msg::SvAdd => {
                let point = SvPoint { time: self.state.playhead, multiplier: 1.0 };
                self.state.set_sv_points(with_sv_point(&self.state.sv_points, point));
            }
            Msg::SvSet(at, written) => {
                let point = self.state.sv_points.get(at).copied();
                if let (Some(point), Some(multiplier)) = (point, parse(&written)) {
                    let next = SvPoint { time: point.time, multiplier };
                    self.state.set_sv_points(with_sv_point(&self.state.sv_points, next));
                }
            }
            Msg::SvRemove(at) => {
                if let Some(point) = self.state.sv_points.get(at).copied() {
                    self.state.set_sv_points(without_sv_point(&self.state.sv_points, point.time));
                }
            }
            Msg::Scope(scope) => self.generate.scope = scope,
            Msg::Preserve => self.generate.preserve = !self.generate.preserve,
            Msg::Gap(written) => self.generate.gap = parse(&written).unwrap_or(self.generate.gap),
            Msg::Density(written) => {
                self.generate.density = written.parse().map_or(0, |d: i32| d.clamp(-2, 2));
            }
            Msg::GenDifficulty(word) => {
                self.generate.difficulty = DIFFICULTIES.into_iter().find(|d| d.word() == word);
            }
            Msg::Cascade => self.generate.cascade = !self.generate.cascade,
            Msg::Confirm => self.generate.confirmed = !self.generate.confirmed,
            Msg::GenPreview => {
                // With no stored analysis the densest chart as it is now stands in.
                if !self.generate.ran && self.state.artefacts.as_ref().is_some_and(|a| !a.from_analysis) {
                    self.build_artefacts();
                }
                self.generate.ran = true;
                let (Some(artefacts), Some(song)) = (self.state.artefacts.clone(), &self.state.song) else { return };
                if artefacts.pool.is_empty() {
                    let text = t.s("editor-generate-no-analysis", "This song has no stored analysis to re-chart from.");
                    return self.toast(text, true, None, cx);
                }
                let options = self.generate_options();
                let plan = build_generate_plan(&self.state.charts, &artefacts.pool, song.duration, options);
                self.state.set_preview(Some(plan));
            }
            Msg::GenApply => {
                let Some(plan) = self.state.preview.clone() else { return };
                let label = t.s("editor-generate-step", "Generate notes");
                match plan_command(&self.state.charts, &plan, label) {
                    None => {
                        self.state.set_preview(None);
                        self.toast(t.s("editor-generate-nothing", "Nothing to change"), false, None, cx);
                    }
                    Some(command) => {
                        self.state.apply(Some(command), false);
                        self.generate.confirmed = false;
                        let text = t.with(
                            "editor-generate-applied",
                            "{{added}} notes generated, {{kept}} of yours kept",
                            &[("added", &plan.total_generated), ("kept", &plan.total_kept_authored)],
                        );
                        self.toast(text.into_owned(), false, None, cx);
                    }
                }
            }
            Msg::GenDiscard => self.state.set_preview(None),
            Msg::Reseed => {
                self.generate.seed = u64::from((self.generate.seed as u32).wrapping_add(0x9e37_79b1));
            }
            Msg::ScaleInput(written) => self.scale = Some(written),
            Msg::ScaleApply => {
                let Some(percent) = self.scale.as_deref().and_then(dialogs::scale_percent) else { return };
                self.scale = None;
                let result = self.state.scale_timing(percent);
                self.say(describe(&result));
            }
            Msg::NameAsk => {
                (self.naming, self.name_problem) = (Some(String::new()), None);
                cx.focus("#slice-version-name");
            }
            Msg::Name(name) => (self.naming, self.name_problem) = (Some(name), None),
            Msg::NameOk => {
                let Some(name) = self.naming.clone() else { return };
                if let Some(problem) = dialogs::name_problem(&name) {
                    self.name_problem = Some(problem);
                    return;
                }
                self.naming = None;
                cx.focus("#slice-save-version");
                if matches!(self.persist(true, Some(name.trim()), cx), Persist::Busy) {
                    let history = use_t("chart-history");
                    let text = history.s("version-busy", "The chart is saving. Try again in a moment.");
                    self.toast(text, true, None, cx);
                }
            }
            Msg::NameCancel => {
                self.naming = None;
                cx.focus("#slice-save-version");
            }
            Msg::VersionsRetry => self.load_versions(cx),
            Msg::VersionPreview(id) => self.ask_revision(id, false, cx),
            Msg::VersionRestore(id) => self.ask_revision(id, true, cx),
            Msg::VersionList(turn, answer) => {
                if turn != self.version_turn {
                    return;
                }
                self.versions = match answer.ok().then(|| api_client::read_revisions(&answer.text)).flatten() {
                    Some(all) => VersionList::Known(all),
                    None => {
                        let or = use_t("chart-history").s("error-title", "Could not load versions");
                        VersionList::Failed(Self::refused(&answer, or))
                    }
                };
            }
            Msg::Revision(restore, difficulty, answer) => self.revision(restore, difficulty, answer, cx),
            Msg::PreviewRestore => {
                let Some(plan) = self.state.version_preview.clone() else { return };
                let stored = to_slices(&plan.next);
                self.restore(plan.difficulty, &stored, &self.preview_when.clone(), cx);
                self.state.set_version_preview(None);
            }
            Msg::PreviewStop => self.state.set_version_preview(None),
            Msg::ToastUndo => {
                let undo = self.toast.take().and_then(|toast| toast.undo);
                // Only while the restore is still the last step.
                if let (Some(entry), Some(last)) = (undo, self.state.undo_stack.last())
                    && Rc::ptr_eq(&entry, last)
                {
                    self.state.undo();
                }
            }
            Msg::ToastGone(turn) => {
                if self.toast.as_ref().is_some_and(|toast| toast.turn == turn) {
                    self.toast = None;
                }
            }
            Msg::Misses(id, answer) => {
                let found = answer.ok().then(|| kit::json::read::<ChartMissesDto>(&answer.text)).flatten();
                let misses = found.map_or(Misses::Failed, Misses::Known);
                self.misses.insert(id, (misses, cx.now));
            }
        }
    }

    fn edit_timing(&mut self, at: usize, value: Option<f64>, set: impl Fn(&mut TimingPoint, f64)) {
        let mut points = self.state.timing_points.clone();
        if let (Some(point), Some(value)) = (points.get_mut(at), value) {
            set(point, value);
            self.state.set_timing_points(points);
        }
    }

    /// What follows from a change, whatever made it.
    fn settle(&mut self, was: Difficulty, cx: &mut Cx<Msg>) {
        if !self.ready() {
            return;
        }
        let now = (self.state.revision, self.state.nesting_mode);
        if self.linted != Some(now) {
            self.linted = Some(now);
            if let Some(request) = request_of(&self.state) {
                let wait = self.lint_runner.schedule(request, cx.now);
                cx.later(wait, Msg::Lint);
            }
        }
        // A plan is shown only for the settings that made it.
        let options = self.generate_options();
        if self.generate.last != Some(options) {
            if self.generate.last.is_some() {
                self.generate.confirmed = false;
                self.state.set_preview(None);
            }
            self.generate.last = Some(options);
        }
        if let Some(id) = &self.state.chart_ids[self.state.active as usize] {
            let stale = match self.misses.get(id) {
                None => true,
                Some((Misses::Loading, _)) => false,
                Some((_, at)) => was != self.state.active && cx.now - at > MISSES_STALE_MS,
            };
            if stale {
                let id = id.clone();
                let request = api_client::misses_request(&id);
                self.misses.insert(id.clone(), (Misses::Loading, cx.now));
                cx.get(&request.path, move |answer| Msg::Misses(id, answer));
            }
        }
    }

    fn error_screen(&self) -> Html {
        let t = use_t("r-slice-it");
        let said = match &self.state.error {
            Some(error) => error.clone(),
            None => t.s("editor-load-failed", "Could not open this chart.").to_owned(),
        };
        html! {
            div data-key="error" class="editor-arrive flex min-h-dvh flex-col items-center justify-center gap-4 p-8 text-center" {
                p class="text-sm opacity-80" { (said) }
                a href="/slice-it" class="neumorphic-sm px-4 py-2 text-sm" { (t.s("editor-back", "Back to Slice It")) }
            }
        }
    }

    fn editor(&self) -> Html {
        html! {
            div data-key="editor" class="editor-arrive flex h-dvh flex-col gap-3 overflow-hidden p-3" {
                (toolbar::header(self))
                (toolbar::tabs(self))
                div class="flex min-h-0 flex-1 gap-3" {
                    div class="flex min-w-0 flex-1 flex-col" {
                        (dialogs::preview_bar(self))
                        div class="min-h-0 flex-1" data-key="timeline" {
                            div class="flex h-full w-full flex-col" {
                                (self.timeline.view(&self.state))
                                (overview::heat_row(self.misses_of_active()))
                            }
                        }
                    }
                    aside class="hidden w-72 shrink-0 flex-col gap-3 overflow-y-auto lg:flex [&>section]:shrink-0" {
                        (rail::inspector(self))
                        (rail::lint_panel(self))
                        (rail::timing_panel(self))
                        (rail::generate_panel(self))
                    }
                }
                (toolbar::toolbar(self))
                (overview::minimap(&self.state, self.timeline.height))
                p aria-live="polite" class="sr-only" data-key="said" { (self.announcement) }
            }
        }
    }
}

fn carry(fx: Vec<Effect>, cx: &mut Cx<Msg>) {
    for effect in fx {
        match effect {
            Effect::Tape(command) => cx.tape(command),
            Effect::Sound(sound) => cx.play(vec![sound]),
            Effect::Vibrate(ms) => cx.vibrate(ms),
            Effect::Status(_) | Effect::Score(_) | Effect::Finish(_) => {}
        }
    }
}

/// The editor's frame while the script or the song comes (`EditorFrame.tsx`). With no words it is the cover.
fn frame(words: bool) -> Html {
    let t = use_t("r-slice-it");
    let line = |size: &str, width: &str| {
        html! {
            span aria-hidden="true" class={ "flex h-[1lh] items-center " (size) } {
                span class="slice-skeleton block h-[0.72em]" style=(format!("inline-size:{width}")) {}
            }
        }
    };
    let tabs: Vec<Html> = DIFFICULTIES
        .into_iter()
        .map(|difficulty| {
            html! {
                button type="button" role="tab" disabled class={ (toolbar::TAB) "text-site-text-muted" } {
                    @if words { (difficulty_label(difficulty)) } @else { (line("", "3rem")) }
                }
            }
        })
        .collect();
    html! {
        div data-key="frame" aria-busy="true" class="flex h-dvh flex-col gap-3 overflow-hidden p-3" {
            @if words { p role="status" class="sr-only" { (t.s("editor-loading", "Opening the chart…")) } }
            header class="neumorphic flex flex-wrap items-center gap-3 px-4 py-3" {
                @if words {
                    a class=(toolbar::BACK) aria-label=(t.s("editor-back", "Back to Slice It")) href="/slice-it" {
                        (parts::icon(icons::ARROW_LEFT, "h-4 w-4"))
                    }
                } @else {
                    span class="slice-skeleton block h-9 w-9" {}
                }
                div class="min-w-0" { (line("text-base", "12rem")) (line("text-xs", "7rem")) }
                div class="ms-auto flex items-center gap-3" {
                    (line("text-xs", "5.5rem"))
                    @if words {
                        button type="button" class={ (toolbar::BACK) " disabled:opacity-60" }
                            data-do=(act(&Msg::Shortcuts(true)))
                            aria-label=(t.s("editor-shortcuts-open", "Keyboard shortcuts")) {
                            (parts::icon(icons::KEYBOARD, "h-4 w-4"))
                        }
                    } @else {
                        span class="slice-skeleton block h-9 w-9" {}
                    }
                }
            }
            div class="flex flex-wrap items-center gap-3" {
                (toolbar::tab_strip(if words { t.s("editor-difficulty-tabs", "Difficulty") } else { "" }, &tabs))
                div class="flex items-center gap-2" {
                    @if words { span class="text-xs opacity-70" { (t.s("editor-nesting-label", "Nesting")) } }
                    span aria-hidden="true" class="slice-skeleton block h-8 w-28" {}
                }
            }
            div class="flex min-h-0 flex-1 gap-3" {
                div aria-hidden="true" class="slice-skeleton min-w-0 flex-1" {}
                div aria-hidden="true" class="hidden w-72 shrink-0 flex-col gap-3 lg:flex" {
                    div class="slice-skeleton h-40 w-full" {}
                    div class="slice-skeleton h-32 w-full" {}
                    div class="slice-skeleton min-h-24 flex-1" {}
                }
            }
            div aria-hidden="true" class="neumorphic flex flex-wrap items-center gap-3 px-4 py-3" {
                (line("font-mono text-sm", "5.5rem"))
                div class="flex items-center gap-1.5" { @for _ in 0..7 { span class="slice-skeleton block h-9 w-9" {} } }
            }
            div aria-hidden="true" class="slice-skeleton hidden h-10 w-full lg:block" {}
        }
    }
}

fn root(body: Html) -> Html {
    html! { div class="slice-theme min-h-svh" { (body) } }
}

impl Game for Editor {
    const ID: &'static str = "slice-it";
    const NAME: &'static str = "Slice It!";
    const CANVAS: bool = true;
    const KEYBOARD: bool = true;
    type Msg = Msg;

    fn cover() -> Html {
        root(frame(false))
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let song_id = start.path().rsplit('/').next().unwrap_or_default().to_owned();
        let state = EditorState { load_state: LoadState::Loading, ..EditorState::default() };
        cx.get(&api_client::song_request(&song_id).path, Msg::Song);
        let generate = Form {
            scope: Scope::AutoOnly,
            preserve: true,
            gap: 0.5,
            density: 0,
            difficulty: None,
            cascade: true,
            confirmed: false,
            seed: seed_of(&song_id),
            ran: false,
            last: None,
        };
        Self {
            state,
            song_id,
            player: Settings::load(start.read(STORAGE_KEY).as_deref()).0,
            song: None,
            analysis: None,
            timeline: Timeline::default(),
            announcement: String::new(),
            menu: false,
            shortcuts: false,
            scale: None,
            versions_open: false,
            versions: VersionList::Loading,
            version_turn: 0,
            version_busy: None,
            preview_when: String::new(),
            naming: None,
            name_problem: None,
            toast: None,
            turn: 0,
            lint_runner: LintRunner::default(),
            linted: None,
            lint_all: false,
            lint_open: None,
            batch: None,
            publishing: None,
            publish_waits: false,
            generate,
            misses: BTreeMap::new(),
            session: None,
            judgement: String::new(),
            loaded_url: None,
            assets: start.assets(),
            dragging_overview: false,
            #[cfg(target_arch = "wasm32")]
            theme: None,
        }
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        let was = self.state.active;
        self.change(msg, cx);
        self.settle(was, cx);
    }

    fn view(&self) -> Html {
        let body = match self.state.load_state {
            LoadState::Error => self.error_screen(),
            _ if !self.ready() => frame(true),
            _ => self.editor(),
        };
        root(html! {
            (body)
            (dialogs::versions(self))
            @if self.shortcuts { (dialogs::shortcuts()) }
            @if let Some(written) = &self.scale { (dialogs::scale(written)) }
            (dialogs::toast(self))
        })
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        let act = |act| Some(Msg::Key(act));
        if key.dialog {
            return (key.key == "Escape").then_some(Msg::CloseDialog);
        }
        if !self.ready() {
            return None;
        }
        let at = key.at.split_once(':').unwrap_or((&key.at, ""));
        if self.menu {
            let count = [
                Op::Copy,
                Op::Cut,
                Op::Paste,
                Op::PasteMirrored,
                Op::Duplicate,
                Op::Mirror,
                Op::Quantize,
                Op::Scale,
                Op::InsertTime,
                Op::RemoveTime,
            ];
            let open: Vec<usize> = (0..count.len()).filter(|&i| self.can_run(count[i])).collect();
            let here = (at.0 == "menu").then(|| at.1.parse().ok()).flatten();
            let place = here.and_then(|here: usize| open.iter().position(|&i| i == here));
            let to = match key.key.as_str() {
                "Escape" | "Tab" => return Some(Msg::Menu(false)),
                "ArrowDown" => place.map_or(0, |p| (p + 1) % open.len()),
                "ArrowUp" => place.map_or(open.len() - 1, |p| (p + open.len() - 1) % open.len()),
                "Home" => 0,
                "End" => open.len() - 1,
                _ => return None,
            };
            return open.get(to).and_then(|&i| act(Act::MenuFocus(i)));
        }
        match (at.0, key.key.as_str()) {
            ("tab", "ArrowRight" | "ArrowDown" | "ArrowLeft" | "ArrowUp" | "Home" | "End") => {
                let here = DIFFICULTIES.iter().position(|d| d.word() == at.1)?;
                let n = DIFFICULTIES.len();
                let to = match key.key.as_str() {
                    "ArrowRight" | "ArrowDown" => (here + 1) % n,
                    "Home" => 0,
                    "End" => n - 1,
                    _ => (here + n - 1) % n,
                };
                return act(Act::TabMove(DIFFICULTIES[to]));
            }
            ("heat", "ArrowRight" | "ArrowLeft") => {
                let here: usize = at.1.parse().ok()?;
                let to = if key.key == "ArrowRight" { here + 1 } else { here.checked_sub(1)? };
                return act(Act::HeatFocus(to));
            }
            ("minimap", "ArrowLeft") => return act(Act::Overview(self.state.playhead - MINIMAP_STEP_SECONDS)),
            ("minimap", "ArrowRight") => return act(Act::Overview(self.state.playhead + MINIMAP_STEP_SECONDS)),
            _ => {}
        }
        if key.code == "Space" || key.key == " " {
            return act(Act::Space(key.ctrl));
        }
        if self.state.playtesting {
            if key.key == "Escape" {
                return act(Act::StopPlay);
            }
            let lane = self.lane(key)?;
            return if key.repeat { None } else { act(Act::LaneDown(lane)) };
        }
        let selected = self.selected_count() > 0;
        match key.key.as_str() {
            "?" => return act(Act::Sheet),
            "Escape" => return act(Act::Deselect),
            "Delete" | "Backspace" => return if selected { act(Act::Delete) } else { None },
            "ArrowUp" | "ArrowDown" => {
                let up = key.key == "ArrowUp";
                if key.ctrl {
                    return Some(Msg::Zoom(up));
                }
                return act(Act::Step { up, alt: key.alt, shift: key.shift });
            }
            "ArrowLeft" | "ArrowRight" => {
                return if selected { act(Act::Lane(if key.key == "ArrowRight" { 1 } else { -1 })) } else { None };
            }
            "PageUp" => return act(Act::Bar(1)),
            "PageDown" => return act(Act::Bar(-1)),
            "Home" => return act(Act::Home),
            "End" => return act(Act::End),
            "[" => return act(Act::Snap(-1)),
            "]" => return act(Act::Snap(1)),
            // Only on the timeline, and past its last difficulty the keyboard moves on: it is never held.
            "Tab" => {
                let end = if key.shift { Difficulty::Easy } else { Difficulty::Expert };
                return (key.at == "timeline" && self.state.active != end).then_some(Msg::Key(Act::NextTab(key.shift)));
            }
            "e" | "E" if !key.ctrl && !key.alt => return act(Act::Issue(!key.shift)),
            _ => {}
        }
        if let Some(op) = op_of(key) {
            return Some(Msg::Run(op));
        }
        if key.ctrl {
            return match key.key.to_lowercase().as_str() {
                "z" => act(if key.shift { Act::Redo } else { Act::Undo }),
                "y" => act(Act::Redo),
                "a" => act(Act::SelectAll),
                "s" => Some(Msg::Save),
                _ => None,
            };
        }
        if key.alt {
            return None;
        }
        match key.key.as_str() {
            "s" | "S" => act(Act::ToggleSnap),
            digit => match digit.parse::<usize>() {
                Ok(n @ 1..=7) => act(Act::Type(n - 1)),
                _ => None,
            },
        }
    }

    fn key_up(&self, key: &Key) -> Option<Msg> {
        let lane = self.state.playtesting.then(|| self.lane(key)).flatten()?;
        Some(Msg::Key(Act::LaneUp(lane)))
    }

    fn pointer(&self, pointer: &Pointer) -> Option<Msg> {
        if !pointer.primary {
            return None;
        }
        let mut pointer = pointer.clone();
        // One the browser took away is lifted.
        if pointer.what == Pointing::Cancel {
            pointer.what = Pointing::Up;
        }
        let heard = match pointer.on.as_str() {
            "timeline" => self.timeline.hears(&pointer),
            "minimap" => match pointer.what {
                Pointing::Down => pointer.button == 0,
                Pointing::Move | Pointing::Up => self.dragging_overview,
                Pointing::Cancel | Pointing::Leave | Pointing::Wheel => false,
            },
            _ => false,
        };
        heard.then_some(Msg::Pointer(pointer))
    }

    fn resized(&self, width: f64, height: f64) -> Option<Msg> {
        Some(Msg::Resized(width, height))
    }

    fn moving(&self) -> bool {
        self.state.playtesting
    }

    // The screen stays lit for a playtest, not for a track alone.
    #[allow(clippy::misnamed_getters)]
    fn playing(&self) -> bool {
        self.state.playtesting
    }

    fn frame(&mut self, cx: &mut Cx<Msg>) {
        let Some(session) = &mut self.session else { return };
        let (time, fx) = session.tick(&cx.music, cx.now);
        let looping = session.looping();
        if let Some(said) = session.drain_feedback().last() {
            said.text.clone_into(&mut self.judgement);
        }
        carry(fx, cx);
        self.state.set_playhead(time);
        let duration = self.state.song.as_ref().map_or(0.0, |song| song.duration);
        if duration > 0.0 && time > duration + 1.0 && !looping {
            self.stop_play(cx);
        }
    }

    fn loaded(&mut self, cx: &mut Cx<Msg>) {
        if let Some(session) = &mut self.session {
            let fx = session.loaded(&cx.music, cx.now);
            carry(fx, cx);
        }
    }

    fn away(&self) -> Option<Msg> {
        self.ready().then_some(Msg::Away)
    }

    fn unsaved(&self) -> bool {
        self.dirty()
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        let Some(ctx) = on.flat() else { return };
        if on.fresh || self.theme.is_none() {
            self.theme = Some(timeline::Theme::read(&on.element));
        }
        let Some(theme) = &self.theme else { return };
        (self.timeline.width, self.timeline.height) = (on.width, on.height);
        let issues = issues_by_note(&self.state.lint, self.state.active);
        timeline::draw(&ctx, &self.timeline, &self.state, theme, &issues, self.session.as_ref());
    }
}

impl Editor {
    /// The lane a key plays, by what it types or where it is.
    fn lane(&self, key: &Key) -> Option<i32> {
        let (keybinds, extra) = (&self.player.keybinds, &self.player.extra_binds);
        let lane = lane_for_key(keybinds, extra, &key.code).or_else(|| lane_for_key(keybinds, extra, &key.key));
        lane.map(|lane| lane as i32)
    }
}
