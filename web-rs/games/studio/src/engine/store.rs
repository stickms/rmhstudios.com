//! `lib/studio/store.ts`: the store, every action of it. The fields have the TypeScript's names; the parts of the
//! document are shared (`Rc`), so a snapshot costs nothing and "unchanged" is the same pointer.

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::constants::{DEFAULT_BPM, DEFAULT_TIME_SIGNATURE};
use super::history::{COALESCE_MS, Doc, History, Label};
use super::jam::{Jam, JamStatus};
use super::time;
use super::types::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecordPhase {
    #[default]
    Idle,
    CountIn,
    Recording,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Travel {
    Undo,
    Redo,
}

/// The latest undo or redo, for the polite live region; `seq` changes on every move.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryMove {
    pub kind: Travel,
    pub label: Label,
    pub seq: u32,
}

/// `Partial<Track>`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackPatch {
    pub name: Option<String>,
    pub color: Option<String>,
    pub volume: Option<f64>,
    pub pan: Option<f64>,
    pub muted: Option<bool>,
    pub soloed: Option<bool>,
    pub armed: Option<bool>,
    pub clip_ids: Option<Vec<String>>,
    pub plugin_chain: Option<Vec<PluginInstance>>,
    pub sends: Option<Vec<Send>>,
    pub height: Option<f64>,
}

/// `Partial<Clip>`. Which fields are set names the history step.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClipPatch {
    pub track_id: Option<String>,
    pub name: Option<String>,
    pub start_beat: Option<f64>,
    pub duration_beats: Option<f64>,
    pub color: Option<String>,
    pub buffer_id: Option<String>,
    pub sample_offset: Option<f64>,
    pub fade_in_beats: Option<f64>,
    pub fade_out_beats: Option<f64>,
    pub notes: Option<Vec<MidiNote>>,
    pub breakpoints: Option<Vec<AutomationPoint>>,
    pub pattern_id: Option<String>,
}

impl ClipPatch {
    fn label(&self) -> Label {
        if self.notes.is_some() {
            return Label::EditNotes;
        }
        let other = self.name.is_some()
            || self.duration_beats.is_some()
            || self.color.is_some()
            || self.buffer_id.is_some()
            || self.sample_offset.is_some()
            || self.fade_in_beats.is_some()
            || self.fade_out_beats.is_some()
            || self.breakpoints.is_some()
            || self.pattern_id.is_some();
        if !other && (self.start_beat.is_some() || self.track_id.is_some()) {
            Label::MoveClip
        } else {
            Label::EditClip
        }
    }
}

/// `Partial<Pattern>`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PatternPatch {
    pub name: Option<String>,
    pub length_beats: Option<f64>,
    pub steps_per_beat: Option<u32>,
    pub tracks: Option<Vec<PatternTrack>>,
}

macro_rules! patch {
    ($to:expr, $from:expr, $($field:ident),*) => {$(
        if let Some(value) = $from.$field.clone() {
            $to.$field = value;
        }
    )*};
}
macro_rules! patch_some {
    ($to:expr, $from:expr, $($field:ident),*) => {$(
        if let Some(value) = $from.$field.clone() {
            $to.$field = Some(value);
        }
    )*};
}

#[derive(Clone, Debug)]
pub struct Store {
    // Project
    pub project_id: Option<String>,
    pub project_name: String,
    pub project_dirty: bool,
    // Transport
    pub is_playing: bool,
    pub is_recording: bool,
    pub record_phase: RecordPhase,
    pub bpm: f64,
    pub time_signature: Rc<[u32; 2]>,
    pub current_beat: f64,
    pub loop_enabled: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub metronome_enabled: bool,
    // Tracks, clips, patterns, mixer
    pub tracks: Rc<Vec<Track>>,
    pub selected_track_id: Option<String>,
    pub clips: Rc<Clips>,
    pub selected_clip_ids: Vec<String>,
    /// Notes selected in the piano roll (view state, not history).
    pub selected_note_ids: Vec<String>,
    pub patterns: Rc<Vec<Pattern>>,
    pub master_volume: f64,
    // UI
    pub active_view: ViewMode,
    pub selected_tool: ToolMode,
    pub snap_enabled: bool,
    pub snap_value: f64,
    pub zoom_x: f64,
    pub zoom_y: f64,
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub open_plugin_windows: Vec<String>,
    pub sample_browser_open: bool,
    pub piano_roll_clip_id: Option<String>,
    pub piano_roll_note_length: f64,
    // Keybinds
    pub typing_keyboard_enabled: bool,
    pub typing_keyboard_octave: i32,
    // Settings (kept in storage)
    pub settings: Settings,
    // History
    pub history: History,
    pub last_history_move: Option<HistoryMove>,
    /// The live jam (`jam/store.ts`). History is off while one is connected.
    pub jam: Jam,

    step_depth: u32,
    /// The document as last saved or loaded; undoing back to it clears the dirty flag.
    saved_doc: Option<Doc>,
    releases: u64,
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

impl Store {
    pub fn new() -> Self {
        Self {
            project_id: None,
            project_name: "Untitled Project".into(),
            project_dirty: false,
            is_playing: false,
            is_recording: false,
            record_phase: RecordPhase::Idle,
            bpm: DEFAULT_BPM,
            time_signature: Rc::new(DEFAULT_TIME_SIGNATURE),
            current_beat: 0.0,
            loop_enabled: false,
            loop_start: 0.0,
            loop_end: 16.0,
            metronome_enabled: false,
            tracks: Rc::default(),
            selected_track_id: None,
            clips: Rc::default(),
            selected_clip_ids: Vec::new(),
            selected_note_ids: Vec::new(),
            patterns: Rc::default(),
            master_volume: 1.0,
            active_view: ViewMode::Arrangement,
            selected_tool: ToolMode::Select,
            snap_enabled: true,
            snap_value: 0.25,
            zoom_x: 1.0,
            zoom_y: 1.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            open_plugin_windows: Vec::new(),
            sample_browser_open: false,
            piano_roll_clip_id: None,
            piano_roll_note_length: 0.25,
            typing_keyboard_enabled: false,
            typing_keyboard_octave: 3,
            settings: Settings::default(),
            history: History::default(),
            last_history_move: None,
            jam: Jam::default(),
            step_depth: 0,
            saved_doc: None,
            releases: 0,
        }
    }

    /// `selectDoc`.
    pub fn doc(&self) -> Doc {
        Doc {
            bpm: self.bpm,
            time_signature: self.time_signature.clone(),
            tracks: self.tracks.clone(),
            clips: self.clips.clone(),
            patterns: self.patterns.clone(),
            master_volume: self.master_volume,
        }
    }

    fn put_doc(&mut self, doc: Doc) {
        self.bpm = doc.bpm;
        self.time_signature = doc.time_signature;
        self.tracks = doc.tracks;
        self.clips = doc.clips;
        self.patterns = doc.patterns;
        self.master_volume = doc.master_volume;
    }

    fn history_active(&self) -> bool {
        self.jam.status == JamStatus::Off
    }

    fn mutate(&mut self, label: Label, coalesce: bool, change: impl FnOnce(&mut Self)) {
        let before = self.doc();
        change(self);
        if before.same(&self.doc()) {
            return;
        }
        self.project_dirty = true;
        if self.step_depth > 0 || !self.history_active() {
            return;
        }
        let mut now = time::now();
        // A gesture whose pointer was let go has ended.
        if self.releases != time::releases() {
            self.releases = time::releases();
            self.history.flush();
        }
        // A held pointer is one gesture however long it pauses, so it keeps joining the pending step.
        if let Some(since) = time::held_since()
            && let Some(pending) = &self.history.pending
        {
            if pending.last_at + COALESCE_MS <= since {
                self.history.flush();
            } else {
                now = pending.last_at;
            }
        }
        self.history.commit(label, before, now, coalesce);
    }

    // ─── Transport ──────────────────────────────────────────────────────────

    pub fn set_is_playing(&mut self, playing: bool) {
        self.is_playing = playing;
    }
    pub fn set_is_recording(&mut self, recording: bool) {
        self.is_recording = recording;
    }
    pub fn set_record_phase(&mut self, phase: RecordPhase) {
        self.record_phase = phase;
    }
    pub fn set_bpm(&mut self, bpm: f64) {
        self.mutate(Label::Tempo, true, |s| s.bpm = bpm);
    }
    pub fn set_time_signature(&mut self, signature: [u32; 2]) {
        self.mutate(Label::TimeSignature, false, |s| s.time_signature = Rc::new(signature));
    }
    pub fn set_current_beat(&mut self, beat: f64) {
        self.current_beat = beat;
    }
    pub fn set_loop_enabled(&mut self, enabled: bool) {
        self.loop_enabled = enabled;
    }
    pub fn set_loop_points(&mut self, start: f64, end: f64) {
        self.loop_start = start;
        self.loop_end = end;
    }
    pub fn set_metronome_enabled(&mut self, enabled: bool) {
        self.metronome_enabled = enabled;
    }

    // ─── Tracks ─────────────────────────────────────────────────────────────

    pub fn track(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }
    pub fn clip(&self, id: &str) -> Option<&Clip> {
        self.clips.get(id)
    }
    pub fn pattern(&self, id: &str) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.id == id)
    }

    pub fn add_track(&mut self, track: Track) {
        self.mutate(Label::AddTrack, false, |s| {
            s.selected_track_id = Some(track.id.clone());
            Rc::make_mut(&mut s.tracks).push(track);
        });
    }

    pub fn remove_track(&mut self, track_id: &str) {
        self.mutate(Label::DeleteTrack, false, |s| {
            let gone = s.track(track_id).map(|t| t.clip_ids.clone()).unwrap_or_default();
            let clips = Rc::make_mut(&mut s.clips);
            for id in gone {
                clips.remove(&id);
            }
            Rc::make_mut(&mut s.tracks).retain(|t| t.id != track_id);
            if s.selected_track_id.as_deref() == Some(track_id) {
                s.selected_track_id = None;
            }
        });
    }

    fn patch_track(&mut self, label: Label, coalesce: bool, track_id: &str, change: impl Fn(&mut Track)) {
        self.mutate(label, coalesce, |s| {
            for track in Rc::make_mut(&mut s.tracks).iter_mut().filter(|t| t.id == track_id) {
                change(track);
            }
        });
    }

    pub fn update_track(&mut self, track_id: &str, updates: TrackPatch) {
        self.patch_track(Label::EditTrack, true, track_id, |t| {
            patch!(
                t, updates, name, color, volume, pan, muted, soloed, armed, clip_ids, plugin_chain, sends, height
            );
        });
    }

    pub fn select_track(&mut self, track_id: Option<String>) {
        self.selected_track_id = track_id;
    }

    pub fn reorder_tracks(&mut self, from: usize, to: usize) {
        self.mutate(Label::ReorderTracks, false, |s| {
            let tracks = Rc::make_mut(&mut s.tracks);
            if from < tracks.len() {
                let moved = tracks.remove(from);
                tracks.insert(to.min(tracks.len()), moved);
            }
        });
    }

    // ─── Clips ──────────────────────────────────────────────────────────────

    pub fn add_clip(&mut self, clip: Clip) {
        self.mutate(Label::AddClip, false, |s| {
            for track in Rc::make_mut(&mut s.tracks).iter_mut().filter(|t| t.id == clip.track_id) {
                track.clip_ids.push(clip.id.clone());
            }
            Rc::make_mut(&mut s.clips).insert(clip);
        });
    }

    pub fn remove_clip(&mut self, clip_id: &str) {
        self.mutate(Label::DeleteClip, false, |s| {
            let Some(track_id) = s.clips.get(clip_id).map(|c| c.track_id.clone()) else { return };
            Rc::make_mut(&mut s.clips).remove(clip_id);
            for track in Rc::make_mut(&mut s.tracks).iter_mut().filter(|t| t.id == track_id) {
                track.clip_ids.retain(|id| id != clip_id);
            }
            s.selected_clip_ids.retain(|id| id != clip_id);
        });
    }

    pub fn update_clip(&mut self, clip_id: &str, updates: ClipPatch) {
        self.mutate(updates.label(), true, |s| {
            if let Some(clip) = Rc::make_mut(&mut s.clips).get_mut(clip_id) {
                patch!(clip, updates, track_id, name, start_beat, duration_beats, color);
                patch_some!(
                    clip,
                    updates,
                    buffer_id,
                    sample_offset,
                    fade_in_beats,
                    fade_out_beats,
                    notes,
                    breakpoints,
                    pattern_id
                );
            }
        });
    }

    pub fn select_clips(&mut self, ids: Vec<String>) {
        self.selected_clip_ids = ids;
    }
    pub fn select_notes(&mut self, ids: Vec<String>) {
        self.selected_note_ids = ids;
    }

    // ─── Patterns ───────────────────────────────────────────────────────────

    pub fn add_pattern(&mut self, pattern: Pattern) {
        self.mutate(Label::AddPattern, false, |s| Rc::make_mut(&mut s.patterns).push(pattern));
    }
    pub fn remove_pattern(&mut self, pattern_id: &str) {
        self.mutate(Label::DeletePattern, false, |s| Rc::make_mut(&mut s.patterns).retain(|p| p.id != pattern_id));
    }
    pub fn update_pattern(&mut self, pattern_id: &str, updates: PatternPatch) {
        self.mutate(Label::EditPattern, true, |s| {
            for p in Rc::make_mut(&mut s.patterns).iter_mut().filter(|p| p.id == pattern_id) {
                patch!(p, updates, name, length_beats, steps_per_beat, tracks);
            }
        });
    }

    // ─── Mixer ──────────────────────────────────────────────────────────────

    pub fn set_master_volume(&mut self, volume: f64) {
        self.mutate(Label::MasterVolume, true, |s| s.master_volume = volume);
    }
    pub fn set_track_volume(&mut self, track_id: &str, volume: f64) {
        self.patch_track(Label::TrackVolume, true, track_id, |t| t.volume = volume);
    }
    pub fn set_track_pan(&mut self, track_id: &str, pan: f64) {
        self.patch_track(Label::TrackPan, true, track_id, |t| t.pan = pan);
    }
    pub fn toggle_track_mute(&mut self, track_id: &str) {
        if self.track(track_id).is_some() {
            self.patch_track(Label::TrackMute, false, track_id, |t| t.muted = !t.muted);
        }
    }
    pub fn toggle_track_solo(&mut self, track_id: &str) {
        if self.track(track_id).is_some() {
            self.patch_track(Label::TrackSolo, false, track_id, |t| t.soloed = !t.soloed);
        }
    }
    pub fn toggle_track_arm(&mut self, track_id: &str) {
        if self.track(track_id).is_some() {
            self.patch_track(Label::TrackArm, false, track_id, |t| t.armed = !t.armed);
        }
    }

    // ─── UI ─────────────────────────────────────────────────────────────────

    pub fn set_active_view(&mut self, view: ViewMode) {
        self.active_view = view;
    }
    pub fn set_selected_tool(&mut self, tool: ToolMode) {
        self.selected_tool = tool;
    }
    pub fn set_snap_enabled(&mut self, enabled: bool) {
        self.snap_enabled = enabled;
    }
    pub fn set_snap_value(&mut self, value: f64) {
        self.snap_value = value;
    }
    pub fn set_zoom(&mut self, x: f64, y: f64) {
        self.zoom_x = x;
        self.zoom_y = y;
    }
    pub fn set_scroll(&mut self, x: f64, y: f64) {
        self.scroll_x = x;
        self.scroll_y = y;
    }
    pub fn toggle_sample_browser(&mut self) {
        self.sample_browser_open = !self.sample_browser_open;
    }
    pub fn open_plugin_window(&mut self, id: String) {
        if !self.open_plugin_windows.contains(&id) {
            self.open_plugin_windows.push(id);
        }
    }
    pub fn close_plugin_window(&mut self, id: &str) {
        self.open_plugin_windows.retain(|w| w != id);
    }
    pub fn set_piano_roll_clip(&mut self, clip_id: Option<String>) {
        self.piano_roll_clip_id = clip_id;
        self.selected_note_ids.clear();
    }
    pub fn set_piano_roll_note_length(&mut self, beats: f64) {
        self.piano_roll_note_length = beats;
    }

    // ─── Keybinds and settings ──────────────────────────────────────────────

    pub fn set_typing_keyboard_enabled(&mut self, enabled: bool) {
        self.typing_keyboard_enabled = enabled;
    }
    pub fn set_typing_keyboard_octave(&mut self, octave: i32) {
        self.typing_keyboard_octave = octave.clamp(0, 8);
    }
    /// `updateSettings`: change what the closure changes.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
    }
    pub fn set_keybind_override(&mut self, action_id: &str, keys: Vec<String>) {
        self.settings.keybind_overrides.insert(action_id.into(), keys);
    }
    pub fn reset_keybinds(&mut self) {
        self.settings.keybind_overrides.clear();
    }

    /// The settings as they are kept (`SETTINGS_KEY`).
    pub fn settings_record(&self) -> String {
        #[derive(Serialize)]
        struct State<'a> {
            settings: &'a Settings,
        }
        #[derive(Serialize)]
        struct Record<'a> {
            state: State<'a>,
            version: u32,
        }
        kit::json::write(&Record { state: State { settings: &self.settings }, version: 0 }).unwrap_or_default()
    }

    /// Reads what [`Store::settings_record`] or React wrote. What cannot be read is left.
    pub fn load_settings(&mut self, record: &str) {
        #[derive(Deserialize)]
        struct State {
            settings: Option<Settings>,
        }
        #[derive(Deserialize)]
        struct Record {
            state: State,
        }
        if let Some(settings) = kit::json::read::<Record>(record).and_then(|r| r.state.settings) {
            self.settings = settings;
        }
    }

    // ─── Project ────────────────────────────────────────────────────────────

    /// `setProject(id, name, …)`.
    pub fn set_project(&mut self, project: &Project, name: &str) {
        self.project_id = Some(project.id.clone());
        self.project_name = name.into();
        self.tracks = Rc::new(project.tracks.clone());
        self.clips = Rc::new(project.clips.clone());
        self.patterns = Rc::new(project.patterns.clone());
        self.bpm = project.bpm;
        self.time_signature = Rc::new(project.time_signature);
        self.master_volume = project.master_volume;
        self.project_dirty = false;
        self.is_playing = false;
        self.is_recording = false;
        self.record_phase = RecordPhase::Idle;
        self.current_beat = 0.0;
        self.selected_track_id = project.tracks.first().map(|t| t.id.clone());
        self.selected_clip_ids.clear();
        self.selected_note_ids.clear();
        self.history = History::default();
        self.last_history_move = None;
        self.saved_doc = Some(self.doc());
    }

    pub fn mark_dirty(&mut self) {
        self.project_dirty = true;
    }
    pub fn mark_clean(&mut self) {
        self.saved_doc = Some(self.doc());
        self.project_dirty = false;
    }
    /// Names (and, on first save or Save as, ids) the open project without touching its content.
    pub fn set_project_identity(&mut self, id: Option<String>, name: &str) {
        self.project_id = id;
        self.project_name = name.into();
    }

    pub fn new_project(&mut self) {
        self.project_id = None;
        self.project_name = "Untitled Project".into();
        self.project_dirty = false;
        self.tracks = Rc::default();
        self.clips = Rc::default();
        self.patterns = Rc::default();
        self.bpm = DEFAULT_BPM;
        self.time_signature = Rc::new(DEFAULT_TIME_SIGNATURE);
        self.master_volume = 1.0;
        self.is_playing = false;
        self.is_recording = false;
        self.record_phase = RecordPhase::Idle;
        self.current_beat = 0.0;
        self.selected_track_id = None;
        self.selected_clip_ids.clear();
        self.selected_note_ids.clear();
        self.open_plugin_windows.clear();
        self.piano_roll_clip_id = None;
        self.history = History::default();
        self.last_history_move = None;
        self.saved_doc = Some(self.doc());
    }

    // ─── History ────────────────────────────────────────────────────────────

    fn travel(&mut self, kind: Travel) {
        if !self.history_active() {
            return;
        }
        let current = self.doc();
        let moved = match kind {
            Travel::Undo => self.history.undo(current),
            Travel::Redo => self.history.redo(current),
        };
        let Some((doc, label)) = moved else { return };
        self.project_dirty = self.saved_doc.as_ref().is_none_or(|saved| !doc.same(saved));
        self.put_doc(doc);
        let clips = self.clips.clone();
        self.selected_clip_ids.retain(|id| clips.contains(id));
        if !self.tracks.iter().any(|t| Some(&t.id) == self.selected_track_id.as_ref()) {
            self.selected_track_id = None;
        }
        self.selected_note_ids.clear();
        if self.piano_roll_clip_id.as_ref().is_some_and(|id| !clips.contains(id)) {
            self.piano_roll_clip_id = None;
        }
        let seq = self.last_history_move.map_or(0, |m| m.seq) + 1;
        self.last_history_move = Some(HistoryMove { kind, label, seq });
    }

    pub fn undo(&mut self) {
        self.travel(Travel::Undo);
    }
    pub fn redo(&mut self) {
        self.travel(Travel::Redo);
    }

    /// Runs several actions as ONE history step.
    pub fn run_step(&mut self, label: Label, run: impl FnOnce(&mut Self)) {
        if self.step_depth > 0 {
            run(self);
            return;
        }
        let before = self.doc();
        self.step_depth += 1;
        run(self);
        self.step_depth -= 1;
        if before.same(&self.doc()) || !self.history_active() {
            return;
        }
        self.history.commit(label, before, time::now(), false);
    }

    /// Commits a gesture still collecting changes.
    pub fn flush_history(&mut self) {
        self.history.flush();
    }

    pub fn clear_history(&mut self) {
        self.history = History::default();
        self.last_history_move = None;
        self.saved_doc = Some(self.doc());
    }

    /// The jam's status. History is dropped when a jam connects and again when it ends, so that Undo after leaving
    /// cannot rewind other people's edits.
    pub fn set_jam_status(&mut self, status: JamStatus) {
        let was = self.jam.status;
        self.jam.status = status;
        if was != status && (status == JamStatus::Off || was == JamStatus::Off) {
            self.clear_history();
        }
    }
}
