//! The screens of `components/studio` as a [`kit::Game`]: the engine's [`App`] beside what only the page knows (which
//! menu is open, what is typed, what a drag holds).

mod creative;
#[cfg(target_arch = "wasm32")]
mod dom;
mod export;
mod fmt;
mod icons;
mod panels;
mod parts;
mod projects;
mod shell;
mod views;

use kit::{Cx, Game, Html, Key, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::app::{App, Cmd, Event};
use crate::engine::constants::PAD_LABELS;
use crate::engine::edit;
use crate::engine::export::{ExportMode, safe_file_name};
use crate::engine::grid::{pixels_per_beat, snap_to_grid};
use crate::engine::keybinds;
use crate::engine::record::MAX_INPUT_LATENCY_MS;
use crate::engine::session::{Loaded, OpenTab};
use crate::engine::store::{ClipPatch, PatternPatch};
use crate::engine::time;
use crate::engine::types::*;
use crate::engine::words::{Notice, Tone};

use self::creative::{Audio, ChallengeUi};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PopMenu {
    Projects,
    Record,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    Versions,
    Share,
    Links,
    Report,
    Challenge,
    Jam,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SampleTab {
    #[default]
    User,
    Packs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MobileTab {
    Arrange,
    Piano,
    Drums,
    Mixer,
    Samples,
    Settings,
}

impl MobileTab {
    fn view(self) -> Option<ViewMode> {
        match self {
            Self::Arrange => Some(ViewMode::Arrangement),
            Self::Piano => Some(ViewMode::PianoRoll),
            Self::Drums => Some(ViewMode::Pattern),
            Self::Mixer => Some(ViewMode::Mixer),
            Self::Samples | Self::Settings => None,
        }
    }
}

/// A question the screens ask themselves (the session asks its own).
#[derive(Clone, Debug)]
pub enum Confirm {
    /// A version, and when it was saved.
    Restore(String, String),
    /// A share's token and name.
    Stop(String, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
    /// A second press at the same place.
    Double,
}

/// A finger or mouse on a surface (`data-pad`), from its corner in CSS pixels. A divider's is its box's.
#[derive(Clone, Debug)]
pub struct Pad {
    pub pad: String,
    pub phase: Phase,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub shift: bool,
}

/// Whether a surface takes this key (with no Ctrl or Meta) for itself, so that no shortcut hears it.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn takes(pad: &str, key: &str, alt: bool, cursor: bool) -> bool {
    let arrows = matches!(key, "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight");
    match pad.split(':').next().unwrap_or("") {
        "grid" => {
            (arrows && (!alt || matches!(key, "ArrowLeft" | "ArrowRight")))
                || (key == " " && cursor)
                || (key == "Enter" && !alt)
        }
        "fader" | "knob" => {
            !alt && (arrows
                || matches!(key, "Home" | "End" | "PageUp" | "PageDown")
                || (key == "Enter" && pad.starts_with("knob")))
        }
        "ruler" => !alt && matches!(key, "ArrowLeft" | "ArrowRight" | "Home"),
        "split" => !alt && arrows,
        "lane" => !alt && key == "Enter",
        _ => false,
    }
}

#[derive(Debug)]
enum Drag {
    Marquee { x: f64, y: f64, additive: bool, moved: bool },
    Point { x: f64, y: f64 },
    Knob { y: f64, value: f64 },
}

#[derive(Debug)]
struct Export {
    mode: ExportMode,
    depth: u16,
    name: String,
    /// The name the last render was saved under.
    saved: String,
}

impl Default for Export {
    fn default() -> Self {
        Self { mode: ExportMode::Song, depth: 16, name: String::new(), saved: String::new() }
    }
}

#[derive(Debug, Default)]
struct Report {
    reason: String,
    details: String,
    sending: bool,
}

#[derive(Debug, Default)]
struct Ui {
    mobile: bool,
    origin: String,
    now: f64,
    settings: bool,
    expanded: bool,
    menu: Option<PopMenu>,
    panel: Option<Panel>,
    confirm: Option<Confirm>,
    sample_tab: SampleTab,
    search: String,
    drag_over: bool,
    pattern: Option<String>,
    cursor_note: Option<String>,
    marquee: Option<[f64; 4]>,
    drag: Option<Drag>,
    /// The track whose pan is being turned.
    turning: Option<String>,
    rebinding: Option<String>,
    conflict: Option<String>,
    /// The sample browser's width and the mixer's height, per cent.
    split_side: Option<f64>,
    split_bottom: Option<f64>,
    toasts: Vec<(u32, &'static str, String)>,
    toast: u32,
    prompt: String,
    prompting: bool,
    prompt_error: bool,
    export: Export,
    export_was_open: bool,
    share_wait: bool,
    copied: bool,
    jam_code: String,
    challenge: ChallengeUi,
    report: Report,
}

/// What happens to the studio.
#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Heard(Event),
    #[serde(skip)]
    Pad(Pad),
    #[serde(skip)]
    PadKey {
        pad: String,
        key: String,
        alt: bool,
        shift: bool,
    },
    #[serde(skip)]
    Wheel(f64),
    #[serde(skip)]
    Scroll(f64, f64),
    #[serde(skip)]
    Mobile(bool),
    #[serde(skip)]
    Origin(String),
    #[serde(skip)]
    Rebound(String),
    #[serde(skip)]
    ClipOpen(String),
    #[serde(skip)]
    DragOver(bool),
    Action(String),
    Stop,
    Bpm(String),
    Expand,
    Settings,
    ToggleBrowser,
    View(ViewMode),
    Tool(ToolMode),
    Snap,
    SnapValue(String),
    Tab(MobileTab),
    Menu(PopMenu),
    CloseMenu,
    CountIn,
    Quantize(String),
    Latency(String),
    MidiInput(String),
    UseMidi,
    Challenges,
    JamPanel,
    AddTrack(TrackType),
    SelectTrack(String),
    Mute(String),
    Solo(String),
    Arm(String),
    NewPattern,
    Pattern(String),
    Step(usize, usize),
    Upload,
    Uploaded,
    Search(String),
    Samples(SampleTab),
    DeleteSample(String),
    ResetKeys,
    Rebind(String),
    NewProject,
    Open(OpenTab),
    OpenTab(OpenTab),
    CloseOpen,
    Save,
    SaveAs,
    Rename,
    DeleteCurrent,
    OpenExport,
    ExportMidi,
    OpenImport,
    SaveAccount,
    DeleteAccount,
    Show(Panel),
    ClosePanel,
    OpenLocal(String),
    OpenCloud(String),
    DeleteLocal(String, String),
    DeleteCloud(String, String),
    Answer(bool),
    Name(bool),
    Prompt(String),
    Restore(String, String),
    VersionCopy(String, String),
    CopyLink(String),
    StopSharing(String, String),
    MakeLink,
    Sure(bool),
    Conflict(u8),
    CloseShared,
    RetryShared,
    OpenShared,
    Reason(String),
    Details(String),
    SendReport,
    Reported(u16, String),
    Challenge(String),
    ChallengeBack,
    EntryTitle(String),
    EntryLink(String),
    EntryFile,
    Submit,
    Vote(String),
    Listed(u16, String),
    Detailed(u16, String),
    Entered(u16, String),
    Voted(u16, String),
    ChallengeExport,
    ExportMode(ExportMode),
    Depth(u16),
    FileName(String),
    Render,
    CancelMix,
    CloseExport,
    CloseImport,
    MidiChosen,
    UseTempo,
    Import,
    JamCode(String),
    StartJam,
    JoinJam,
    LeaveJam,
    SaveSnapshot,
    CopyCode,
    DismissToast(u32),
}

pub struct Studio {
    pub app: App,
    ui: Ui,
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

impl Studio {
    fn toast(&mut self, cx: &mut Cx<Msg>, tone: &'static str, text: String) {
        self.ui.toast += 1;
        self.ui.toasts.push((self.ui.toast, tone, text));
        if self.ui.toasts.len() > 3 {
            self.ui.toasts.remove(0);
        }
        cx.later(4_000.0, Msg::DismissToast(self.ui.toast));
    }

    fn open_panel(&mut self, panel: Panel, cx: &mut Cx<Msg>) {
        self.ui.menu = None;
        self.ui.panel = Some(panel);
        match panel {
            Panel::Versions => self.app.load_versions(),
            Panel::Share => {
                self.app.session.new_share = Loaded::Not;
                self.ui.copied = false;
                self.ui.share_wait = false;
            }
            Panel::Links => self.app.load_shares(),
            Panel::Report => self.ui.report = Report::default(),
            Panel::Challenge => {
                self.ui.challenge = ChallengeUi::default();
                self.load_challenges(cx);
            }
            Panel::Jam => {}
        }
    }

    fn browser_toggled(&mut self) {
        self.app.store.toggle_sample_browser();
        if self.app.store.sample_browser_open {
            self.app.load_samples();
        }
    }

    /// What follows every message: the engine's notices, what waited for it, and its work for the browser.
    fn after(&mut self, cx: &mut Cx<Msg>) {
        if self.ui.share_wait && !self.app.session.saving {
            self.ui.share_wait = false;
            if self.app.linked() && !self.app.session.failed && self.app.session.conflict.is_none() {
                self.app.create_share();
            } else if self.app.session.conflict.is_none() {
                let text = use_t("studio-share")
                    .s("create-failed", "Could not make a link. Save the project to your account and try again.");
                self.toast(cx, "error", text.to_owned());
            }
        }
        if matches!(self.app.session.new_share, Loaded::Failed(_)) {
            self.app.session.new_share = Loaded::Not;
            let text = use_t("studio-share")
                .s("create-failed", "Could not make a link. Save the project to your account and try again.");
            self.toast(cx, "error", text.to_owned());
        }
        if let Some(ok) = self.app.copied.take() {
            let t = use_t("studio-share");
            self.ui.copied = ok;
            if ok {
                self.toast(cx, "success", t.s("link-copied", "Link copied.").to_owned());
            } else {
                self.toast(
                    cx,
                    "error",
                    t.s("copy-failed", "Could not copy the link. Select it and copy it by hand.").to_owned(),
                );
            }
        }
        if let Some(error) = self.app.store.jam.error.take() {
            self.toast(cx, "error", error);
        }
        self.watch_challenge_mix();
        if let Some(result) = self.app.challenge_audio.take()
            && self.ui.challenge.busy
        {
            // The chosen file was read and the field emptied.
            self.ui.challenge.audio = None;
            match result {
                Ok(key) => self.send_entry(cx, Some(&key)),
                Err(error) => {
                    self.ui.challenge.busy = false;
                    let error = if error.is_empty() {
                        use_t("f-creative").s("challenge-error", "Something went wrong").to_owned()
                    } else {
                        error
                    };
                    self.toast(cx, "error", error);
                }
            }
        }
        // The export dialog starts afresh, however it was opened.
        if self.app.export_open && !self.ui.export_was_open {
            self.ui.export = Export { name: safe_file_name(&self.app.store.project_name), ..Export::default() };
            self.app.reset_mix();
        }
        self.ui.export_was_open = self.app.export_open;
        // A name prompt begins with the name there is.
        let initial = match &self.app.session.ask {
            Some(crate::engine::session::Ask::SaveAs { initial } | crate::engine::session::Ask::Rename { initial }) => {
                Some(initial)
            }
            _ => None,
        };
        match initial {
            Some(initial) if !self.ui.prompting => {
                self.ui.prompt = initial.clone();
                self.ui.prompting = true;
                self.ui.prompt_error = false;
            }
            Some(_) => {}
            None => self.ui.prompting = false,
        }
        for notice in std::mem::take(&mut self.app.notices) {
            let tone = match notice.tone() {
                Tone::Success => "success",
                Tone::Info => "info",
                Tone::Warning => "warning",
                Tone::Error => "error",
            };
            if matches!(notice, Notice::SharedOpened) {
                self.ui.panel = None;
            }
            self.toast(cx, tone, notice.text());
        }
        self.app.drive(cx, Msg::Heard);
    }

    // ─── Surfaces ───────────────────────────────────────────────────────────

    fn midi_clip(&self) -> Option<&Clip> {
        let s = &self.app.store;
        s.clips.get(s.piano_roll_clip_id.as_deref()?).filter(|c| c.kind == ClipType::Midi)
    }

    fn put_notes(&mut self, clip: &str, notes: Vec<MidiNote>) {
        self.app.store.update_clip(clip, ClipPatch { notes: Some(notes), ..ClipPatch::default() });
    }

    fn add_note(&mut self, clip: &str, mut notes: Vec<MidiNote>, beat: f64, pitch: i32) {
        let s = &self.app.store;
        let length = if s.snap_value > 0.0 { s.snap_value } else { 0.25 };
        notes.push(MidiNote {
            id: time::new_id(),
            pitch: pitch.clamp(0, 127),
            start_beat: beat,
            duration_beats: length,
            velocity: s.settings.typing_keyboard_velocity,
        });
        self.put_notes(clip, notes);
    }

    fn note_at(notes: &[MidiNote], x: f64, y: f64, ppb: f64) -> Option<&MidiNote> {
        notes.iter().find(|n| {
            let (left, top) = (n.start_beat * ppb, f64::from(127 - n.pitch) * 16.0);
            x >= left && x <= left + (n.duration_beats * ppb).max(2.0) && y >= top && y <= top + 16.0
        })
    }

    fn grid_pad(&mut self, pad: &Pad) {
        let Some(clip) = self.midi_clip() else { return };
        let (id, notes) = (clip.id.clone(), clip.notes().to_vec());
        let s = &self.app.store;
        let (tool, ppb) = (s.selected_tool, pixels_per_beat(s.zoom_x));
        let (x, y) = (pad.x, pad.y);
        match pad.phase {
            Phase::Down => {
                self.ui.drag = Some(match tool {
                    ToolMode::Select => Drag::Marquee { x, y, additive: pad.shift, moved: false },
                    _ => Drag::Point { x, y },
                });
            }
            Phase::Move => {
                if let Some(Drag::Marquee { x: x0, y: y0, moved, .. }) = &mut self.ui.drag
                    && (*moved || (x - *x0).hypot(y - *y0) >= 4.0)
                {
                    *moved = true;
                    self.ui.marquee = Some([*x0, *y0, x, y]);
                }
            }
            Phase::Up => {
                self.ui.marquee = None;
                match self.ui.drag.take() {
                    Some(Drag::Marquee { x: x0, y: y0, additive, moved }) => {
                        let before = self.app.store.selected_note_ids.clone();
                        let hit: Vec<String> = if moved {
                            let (x0, x1, y0, y1) = (x0.min(x), x0.max(x), y0.min(y), y0.max(y));
                            notes
                                .iter()
                                .filter(|n| {
                                    let (left, top) = (n.start_beat * ppb, f64::from(127 - n.pitch) * 16.0);
                                    left <= x1
                                        && left + (n.duration_beats * ppb).max(2.0) >= x0
                                        && top <= y1
                                        && top + 16.0 >= y0
                                })
                                .map(|n| n.id.clone())
                                .collect()
                        } else {
                            let found = Self::note_at(&notes, x, y, ppb).map(|n| n.id.clone());
                            if let Some(found) = &found {
                                self.ui.cursor_note = Some(found.clone());
                                if additive && before.contains(found) {
                                    let rest = before.into_iter().filter(|n| n != found).collect();
                                    self.app.store.select_notes(rest);
                                    return;
                                }
                            }
                            found.into_iter().collect()
                        };
                        let all = if additive {
                            let mut all = before;
                            all.extend(hit.into_iter().filter(|h| !self.app.store.selected_note_ids.contains(h)));
                            all
                        } else {
                            hit
                        };
                        self.app.store.select_notes(all);
                    }
                    Some(Drag::Point { x: x0, y: y0 }) if (x - x0).hypot(y - y0) < 4.0 => {
                        let s = &self.app.store;
                        if tool == ToolMode::Draw {
                            let beat = snap_to_grid(x / ppb, s.snap_value, s.snap_enabled);
                            self.add_note(&id, notes, beat, 127 - (y / 16.0).floor() as i32);
                        } else if tool == ToolMode::Erase
                            && let Some(gone) = Self::note_at(&notes, x, y, ppb).map(|n| n.id.clone())
                        {
                            self.put_notes(&id, notes.into_iter().filter(|n| n.id != gone).collect());
                        }
                    }
                    _ => {}
                }
            }
            Phase::Cancel => {
                self.ui.drag = None;
                self.ui.marquee = None;
            }
            Phase::Double => {}
        }
    }

    fn grid_key(&mut self, key: &str, alt: bool) {
        let Some(clip) = self.midi_clip() else { return };
        let (id, notes) = (clip.id.clone(), clip.notes().to_vec());
        let mut order: Vec<(f64, i32, String)> = notes.iter().map(|n| (n.start_beat, -n.pitch, n.id.clone())).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let at = self.ui.cursor_note.as_ref().and_then(|c| order.iter().position(|n| &n.2 == c));
        if alt {
            let next = match at {
                Some(at) if key == "ArrowRight" => (at + 1).min(order.len().saturating_sub(1)),
                Some(at) => at.saturating_sub(1),
                None => 0,
            };
            if let Some(next) = order.get(next) {
                self.ui.cursor_note = Some(next.2.clone());
            }
            return;
        }
        let cursor = at.map(|at| order[at].2.clone());
        match key {
            " " => {
                if let Some(cursor) = cursor {
                    let mut chosen = self.app.store.selected_note_ids.clone();
                    match chosen.iter().position(|n| *n == cursor) {
                        Some(i) => drop(chosen.remove(i)),
                        None => chosen.push(cursor),
                    }
                    self.app.store.select_notes(chosen);
                }
            }
            // The keyboard's way to what a press does with the draw and erase tools.
            "Enter" => {
                let at = cursor.as_ref().and_then(|c| notes.iter().find(|n| &n.id == c));
                match self.app.store.selected_tool {
                    ToolMode::Draw => {
                        let beat = at.map_or(0.0, |n| n.start_beat + n.duration_beats);
                        let pitch = at.map_or(60, |n| n.pitch);
                        self.add_note(&id, notes, beat, pitch);
                        self.ui.cursor_note = self.midi_clip().and_then(|c| c.notes().last()).map(|n| n.id.clone());
                    }
                    ToolMode::Erase => {
                        if let Some(cursor) = cursor {
                            self.put_notes(&id, notes.into_iter().filter(|n| n.id != cursor).collect());
                        }
                    }
                    _ => {}
                }
            }
            _ => {
                if self.app.store.selected_note_ids.is_empty()
                    && let Some(cursor) = cursor
                {
                    self.app.store.select_notes(vec![cursor]);
                }
                let s = &mut self.app.store;
                if s.selected_note_ids.is_empty() {
                    return;
                }
                let step = edit::shift_step(s);
                let done = match key {
                    "ArrowUp" => edit::transpose(s, 1),
                    "ArrowDown" => edit::transpose(s, -1),
                    "ArrowLeft" => edit::shift(s, -step),
                    "ArrowRight" => edit::shift(s, step),
                    _ => false,
                };
                let _ = done;
            }
        }
    }

    /// A press on a lane at this beat: a clip is chosen, or the draw tool makes one.
    fn lane_press(&mut self, track_id: &str, beat: f64, shift: bool) {
        let s = &self.app.store;
        let Some(track) = s.track(track_id) else { return };
        let (kind, color) = (track.kind, track.color.clone());
        let found = track
            .clip_ids
            .iter()
            .filter_map(|id| s.clips.get(id))
            .find(|c| beat >= c.start_beat && beat <= c.start_beat + c.duration_beats)
            .map(|c| c.id.clone());
        if let Some(found) = found {
            let mut chosen = if shift { s.selected_clip_ids.clone() } else { Vec::new() };
            chosen.push(found);
            self.app.store.select_clips(chosen);
        } else if s.selected_tool == ToolMode::Draw {
            let t = use_t("c-studio");
            let midi = kind == TrackType::Midi;
            let name = if midi { t.s("new-pattern", "New Pattern") } else { t.s("new-clip", "New Clip") };
            let mut clip = Clip {
                id: time::new_id(),
                track_id: track_id.to_owned(),
                kind: if midi { ClipType::Midi } else { ClipType::Audio },
                name: name.to_owned(),
                start_beat: snap_to_grid(beat, s.snap_value, s.snap_enabled).max(0.0),
                duration_beats: f64::from(s.time_signature[0]),
                color,
                ..Clip::default()
            };
            if midi {
                clip.notes = Some(Vec::new());
            } else {
                clip.buffer_id = Some(String::new());
                clip.sample_offset = Some(0.0);
                clip.fade_in_beats = Some(0.0);
                clip.fade_out_beats = Some(0.0);
            }
            let id = clip.id.clone();
            self.app.store.add_clip(clip);
            self.app.store.select_clips(vec![id]);
        } else {
            self.app.store.select_clips(Vec::new());
        }
    }

    fn open_in_roll(&mut self, clip_id: &str) {
        if self.app.store.clips.get(clip_id).is_some_and(|c| c.kind == ClipType::Midi) {
            self.app.store.set_piano_roll_clip(Some(clip_id.to_owned()));
            self.app.store.set_active_view(ViewMode::PianoRoll);
            self.ui.cursor_note = None;
        }
    }

    fn set_volume(&mut self, id: &str, value: f64) {
        if id == "master" {
            self.app.store.set_master_volume(value);
        } else {
            self.app.store.set_track_volume(id, value);
        }
    }

    fn set_pan(&mut self, id: &str, value: f64) {
        let value = ((value * 100.0).round() / 100.0).clamp(-1.0, 1.0);
        self.app.store.set_track_pan(id, value);
    }

    fn pad(&mut self, pad: &Pad) {
        let (kind, id) = pad.pad.split_once(':').unwrap_or((&pad.pad, ""));
        let down = pad.phase == Phase::Down;
        let ends = matches!(pad.phase, Phase::Up | Phase::Cancel);
        match kind {
            "grid" => self.grid_pad(pad),
            "lane" => {
                let s = &self.app.store;
                let beat = pad.x / pixels_per_beat(s.zoom_x);
                if down {
                    self.lane_press(id, beat, pad.shift);
                } else if pad.phase == Phase::Double {
                    let found = s.track(id).and_then(|t| {
                        t.clip_ids
                            .iter()
                            .filter_map(|c| s.clips.get(c))
                            .find(|c| beat >= c.start_beat && beat <= c.start_beat + c.duration_beats)
                    });
                    if let Some(found) = found.map(|c| c.id.clone()) {
                        self.open_in_roll(&found);
                    }
                }
            }
            "ruler" => {
                if down {
                    let s = &self.app.store;
                    let beat = (pad.x + s.scroll_x) / pixels_per_beat(s.zoom_x);
                    self.app.store.set_current_beat(beat.max(0.0));
                }
            }
            "fader" => {
                if down {
                    self.ui.drag = Some(Drag::Point { x: 0.0, y: 0.0 });
                }
                if ends {
                    self.ui.drag = None;
                } else if self.ui.drag.is_some() && pad.h > 12.0 {
                    let value = 1.0 - ((pad.y - 6.0) / (pad.h - 12.0)).clamp(0.0, 1.0);
                    self.set_volume(id, value);
                }
            }
            "knob" => match pad.phase {
                Phase::Down => {
                    let value = self.app.store.track(id).map_or(0.0, |t| t.pan);
                    self.ui.drag = Some(Drag::Knob { y: pad.y, value });
                    self.ui.turning = Some(id.to_owned());
                }
                Phase::Move => {
                    if let Some(Drag::Knob { y, value }) = self.ui.drag {
                        let fine = if pad.shift { 0.001 } else { 0.005 };
                        self.set_pan(id, value + (y - pad.y) * fine * 2.0);
                    }
                }
                Phase::Double => self.set_pan(id, 0.0),
                Phase::Up | Phase::Cancel => {
                    self.ui.drag = None;
                    self.ui.turning = None;
                }
            },
            "split" => {
                if down {
                    self.ui.drag = Some(Drag::Point { x: 0.0, y: 0.0 });
                }
                if ends {
                    self.ui.drag = None;
                } else if pad.phase == Phase::Move && self.ui.drag.is_some() {
                    if id == "side" && pad.w > 0.0 {
                        self.ui.split_side = Some((pad.x / pad.w * 100.0).clamp(10.0, 50.0));
                    } else if pad.h > 0.0 {
                        self.ui.split_bottom = Some(((pad.h - pad.y) / pad.h * 100.0).clamp(20.0, 80.0));
                    }
                }
            }
            _ => {}
        }
    }

    fn pad_key(&mut self, pad: &str, key: &str, alt: bool, shift: bool) {
        let (kind, id) = pad.split_once(':').unwrap_or((pad, ""));
        let up = matches!(key, "ArrowUp" | "ArrowRight" | "PageUp");
        match kind {
            "grid" => self.grid_key(key, alt),
            "lane" => {
                let s = &self.app.store;
                let (beat, id) = (s.current_beat, id.to_owned());
                if s.selected_tool == ToolMode::Draw {
                    self.lane_press(&id, beat, shift);
                } else if let Some(first) = s.track(&id).and_then(|t| t.clip_ids.first()).cloned() {
                    self.app.store.select_clips(vec![first]);
                }
            }
            "ruler" => {
                let s = &self.app.store;
                let step = if s.snap_value > 0.0 { s.snap_value } else { 1.0 };
                let beat = match key {
                    "Home" => 0.0,
                    "ArrowLeft" => s.current_beat - step,
                    _ => s.current_beat + step,
                };
                self.app.store.set_current_beat(beat.max(0.0));
            }
            "fader" => {
                let s = &self.app.store;
                let now = if id == "master" { s.master_volume } else { s.track(id).map_or(0.0, |t| t.volume) };
                let step = if shift || key.starts_with("Page") { 0.1 } else { 0.01 };
                let value = match key {
                    "Home" => 0.0,
                    "End" => 1.0,
                    _ => (((now + if up { step } else { -step }) * 100.0).round() / 100.0).clamp(0.0, 1.0),
                };
                self.set_volume(id, value);
            }
            "knob" => {
                let now = self.app.store.track(id).map_or(0.0, |t| t.pan);
                let step = if shift || key.starts_with("Page") { 0.1 } else { 0.01 };
                let value = match key {
                    "Home" => -1.0,
                    "End" => 1.0,
                    "Enter" => 0.0,
                    _ => now + if up { step } else { -step },
                };
                self.set_pan(id, value);
            }
            "split" => {
                if id == "side" {
                    let more = if key == "ArrowRight" { 2.0 } else { -2.0 };
                    self.ui.split_side = Some((self.ui.split_side.unwrap_or(15.0) + more).clamp(10.0, 50.0));
                } else {
                    let more = if key == "ArrowUp" { 2.0 } else { -2.0 };
                    self.ui.split_bottom = Some((self.ui.split_bottom.unwrap_or(35.0) + more).clamp(20.0, 80.0));
                }
            }
            _ => {}
        }
    }

    fn rebound(&mut self, key: &str) {
        let Some(action) = self.ui.rebinding.take() else { return };
        self.ui.conflict = None;
        if key == "Escape" {
            return;
        }
        let map = keybinds::resolve(&self.app.store.settings.keybind_overrides);
        if let Some(other) = keybinds::find_conflicts(&action, key, &map).first() {
            // It is set all the same; the reader can mend it.
            let label = keybinds::ACTIONS.iter().find(|a| a.id == other).map_or(other.as_str(), |a| a.label);
            self.ui.conflict = Some(label.to_owned());
        }
        self.app.store.set_keybind_override(&action, vec![key.to_owned()]);
    }

    fn send_report(&mut self, cx: &mut Cx<Msg>) {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            entity_type: &'static str,
            entity_id: &'a str,
            reason: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            details: Option<&'a str>,
        }
        let report = &self.ui.report;
        let Some(token) = self.app.session.share_token.as_deref() else { return };
        if report.reason.is_empty() || report.sending {
            return;
        }
        let details = report.details.trim();
        let body = Body {
            entity_type: "studio-share",
            entity_id: token,
            reason: &report.reason,
            details: (!details.is_empty()).then_some(details),
        };
        cx.send("POST", "/api/moderation/report", Some(&body), |a| Msg::Reported(a.status, a.text));
        self.ui.report.sending = true;
    }

    fn reported(&mut self, cx: &mut Cx<Msg>, status: u16, text: &str) {
        #[derive(Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct Sent {
            already_reported: bool,
        }
        self.ui.report.sending = false;
        let t = use_t("c-moderation");
        if (200..300).contains(&status) {
            if kit::json::read::<Sent>(text).unwrap_or_default().already_reported {
                let text = use_t("my-reports").s("already-reported", "You already have an open report on this.");
                self.toast(cx, "info", text.to_owned());
            } else {
                self.toast(cx, "success", t.s("toast-success", "Thanks — our team will review this.").to_owned());
            }
            self.ui.panel = None;
        } else if status == 401 {
            self.toast(cx, "error", t.s("toast-sign-in", "Please sign in to report content.").to_owned());
        } else {
            self.toast(cx, "error", t.s("toast-error", "Could not submit report. Please try again.").to_owned());
        }
    }

    fn handle(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Heard(event) => self.app.hear(event),
            Msg::Pad(pad) => self.pad(&pad),
            Msg::PadKey { pad, key, alt, shift } => self.pad_key(&pad, &key, alt, shift),
            Msg::Wheel(delta) => {
                let s = &mut self.app.store;
                let by = if delta > 0.0 { 0.9 } else { 1.1 };
                s.set_zoom((s.zoom_x * by).clamp(0.1, 10.0), 1.0);
            }
            Msg::Scroll(x, y) => self.app.store.set_scroll(x, y),
            Msg::Mobile(mobile) => self.ui.mobile = mobile,
            Msg::Origin(origin) => self.ui.origin = origin,
            Msg::Rebound(key) => self.rebound(&key),
            Msg::ClipOpen(id) => {
                // Chosen already: into the piano roll.
                if self.app.store.selected_clip_ids == [id.clone()] {
                    self.open_in_roll(&id);
                } else {
                    self.app.store.select_clips(vec![id]);
                }
            }
            Msg::DragOver(over) => self.ui.drag_over = over,
            Msg::Action(id) => self.app.action(&id),
            Msg::Stop => {
                self.app.store.set_is_recording(false);
                self.app.store.set_is_playing(false);
            }
            Msg::Bpm(text) => {
                if let Some(bpm) = number(&text).map(f64::trunc).filter(|b| (20.0..=999.0).contains(b)) {
                    self.app.store.set_bpm(bpm);
                }
            }
            Msg::Expand => self.ui.expanded = !self.ui.expanded,
            Msg::Settings => self.ui.settings = !self.ui.settings,
            Msg::ToggleBrowser => self.browser_toggled(),
            Msg::View(view) => {
                self.app.store.set_active_view(view);
                self.app.store.set_scroll(0.0, 0.0);
            }
            Msg::Tool(tool) => self.app.store.set_selected_tool(tool),
            Msg::Snap => {
                let on = self.app.store.snap_enabled;
                self.app.store.set_snap_enabled(!on);
            }
            Msg::SnapValue(text) => {
                if let Some(value) = number(&text) {
                    self.app.store.set_snap_value(value);
                }
            }
            Msg::Tab(MobileTab::Settings) => self.ui.settings = !self.ui.settings,
            Msg::Tab(MobileTab::Samples) => {
                self.ui.settings = false;
                self.browser_toggled();
            }
            Msg::Tab(tab) => {
                self.ui.settings = false;
                if let Some(view) = tab.view() {
                    self.app.store.set_active_view(view);
                }
                if self.app.store.sample_browser_open {
                    self.app.store.toggle_sample_browser();
                }
            }
            Msg::Menu(menu) => {
                if self.ui.menu == Some(menu) {
                    self.ui.menu = None;
                } else {
                    self.ui.menu = Some(menu);
                    cx.focus("[data-menu] [role=menuitem], [data-menu] button");
                }
            }
            Msg::CloseMenu => {
                // The keyboard goes back to what opened it.
                cx.focus(match self.ui.menu.take() {
                    Some(PopMenu::Projects) => "[aria-haspopup=menu]",
                    _ => "[aria-haspopup=dialog]",
                });
            }
            Msg::CountIn => self.app.store.update_settings(|s| s.record_count_in = !s.record_count_in),
            Msg::Quantize(value) => {
                let q = crate::engine::record::QUANTIZE_VALUES.into_iter().find(|q| shell::quantize_value(*q) == value);
                if let Some(q) = q {
                    self.app.store.update_settings(|s| s.record_quantize = q);
                }
            }
            Msg::Latency(text) => {
                if let Some(value) = number(&text) {
                    let value = value.round().clamp(0.0, MAX_INPUT_LATENCY_MS);
                    self.app.store.update_settings(|s| s.input_latency_ms = value);
                }
            }
            Msg::MidiInput(name) => {
                self.app.store.update_settings(|s| s.midi_input_name = (!name.is_empty()).then_some(name));
            }
            Msg::UseMidi => self.app.enable_midi(),
            Msg::Challenges => self.open_panel(Panel::Challenge, cx),
            Msg::JamPanel => self.open_panel(Panel::Jam, cx),
            Msg::AddTrack(kind) => self.app.add_new_track(kind),
            Msg::SelectTrack(id) => self.app.store.select_track(Some(id)),
            Msg::Mute(id) => self.app.store.toggle_track_mute(&id),
            Msg::Solo(id) => self.app.store.toggle_track_solo(&id),
            Msg::Arm(id) => {
                let track = self.app.store.track(&id);
                // Audio recording is not offered: say so instead of arming a track that cannot record.
                if track.is_some_and(|t| t.kind == TrackType::Audio && !t.armed) {
                    let text = use_t("studio-record").s("arm-audio-refused", "Recording is for MIDI tracks");
                    self.toast(cx, "error", text.to_owned());
                } else {
                    self.app.store.toggle_track_arm(&id);
                }
            }
            Msg::NewPattern => self.ui.pattern = Some(self.app.add_new_pattern()),
            Msg::Pattern(id) => self.ui.pattern = Some(id),
            Msg::Step(row, step) => {
                let Some(id) = self.pattern_id().map(str::to_owned) else { return };
                let Some(pattern) = self.app.store.pattern(&id) else { return };
                let mut tracks = pattern.tracks.clone();
                if row < PAD_LABELS.len()
                    && let Some(on) = tracks.get_mut(row).and_then(|t| t.steps.get_mut(step))
                {
                    on.active = !on.active;
                    self.app
                        .store
                        .update_pattern(&id, PatternPatch { tracks: Some(tracks), ..PatternPatch::default() });
                }
            }
            Msg::Upload => cx.run(|_| {
                #[cfg(target_arch = "wasm32")]
                dom::click("#studio-samples");
            }),
            Msg::Uploaded => self.app.import_samples("#studio-samples"),
            Msg::Search(text) => self.ui.search = text,
            Msg::Samples(tab) => self.ui.sample_tab = tab,
            Msg::DeleteSample(id) => self.app.delete_sample(&id),
            Msg::ResetKeys => {
                self.app.store.reset_keybinds();
                self.ui.conflict = None;
            }
            Msg::Rebind(action) => {
                self.ui.rebinding = if self.ui.rebinding.as_deref() == Some(&action) { None } else { Some(action) };
            }
            Msg::NewProject => {
                self.ui.menu = None;
                self.app.new_project();
            }
            Msg::Open(tab) => {
                self.ui.menu = None;
                self.app.open_dialog(Some(tab));
            }
            Msg::OpenTab(tab) => self.app.session.open_dialog = Some(tab),
            Msg::CloseOpen => self.app.open_dialog(None),
            Msg::Save => {
                self.ui.menu = None;
                self.app.save();
            }
            Msg::SaveAs => {
                self.ui.menu = None;
                self.app.save_as();
            }
            Msg::Rename => {
                self.ui.menu = None;
                self.app.rename();
            }
            Msg::DeleteCurrent => {
                self.ui.menu = None;
                self.app.delete_current();
            }
            Msg::OpenExport => {
                self.ui.menu = None;
                self.ui.panel = None;
                self.app.export_open = true;
            }
            Msg::ExportMidi => {
                self.ui.menu = None;
                let t = use_t("studio-export");
                if self.app.export_midi() {
                    let name = [safe_file_name(&self.app.store.project_name).as_str(), ".mid"].concat();
                    self.toast(cx, "success", parts::fill(t.s("midi-done", "Exported {{name}}."), &[("name", &name)]));
                } else {
                    let text = t.s(
                        "midi-none",
                        "There are no MIDI or pattern notes to export. Audio tracks cannot be exported as MIDI.",
                    );
                    self.toast(cx, "error", text.to_owned());
                }
            }
            Msg::OpenImport => {
                self.ui.menu = None;
                self.app.import = Default::default();
                self.app.import.open = true;
            }
            Msg::SaveAccount => {
                self.ui.menu = None;
                self.app.save_to_account();
            }
            Msg::DeleteAccount => {
                self.ui.menu = None;
                self.app.delete_current_from_account();
            }
            Msg::Show(panel) => self.open_panel(panel, cx),
            Msg::ClosePanel => {
                // A report closes back onto the shared project it is about.
                self.ui.panel = None;
            }
            Msg::OpenLocal(id) => self.app.open_local(&id),
            Msg::OpenCloud(id) => self.app.open_cloud(&id),
            Msg::DeleteLocal(id, name) => self.app.delete_local(&id, &name),
            Msg::DeleteCloud(id, name) => self.app.delete_cloud(&id, &name),
            Msg::Answer(yes) => self.app.answer(yes),
            Msg::Name(true) => {
                let name = self.ui.prompt.clone();
                self.ui.prompt_error = !self.app.answer_name(Some(&name));
            }
            Msg::Name(false) => drop(self.app.answer_name(None)),
            Msg::Prompt(text) => {
                self.ui.prompt = text;
                self.ui.prompt_error = false;
            }
            Msg::Restore(version, when) => self.ui.confirm = Some(Confirm::Restore(version, when)),
            Msg::VersionCopy(version, when) => {
                let name = parts::fill(
                    use_t("studio-history").s("copy-name", "{{name}} (version of {{when}})"),
                    &[("name", &self.app.store.project_name), ("when", &when)],
                );
                self.ui.panel = None;
                self.app.open_version_as_copy(&version, &name);
            }
            Msg::CopyLink(token) => self.app.copy_share_link(&token),
            Msg::StopSharing(token, name) => self.ui.confirm = Some(Confirm::Stop(token, name)),
            Msg::MakeLink => {
                if !self.app.signed_in() || self.ui.share_wait {
                    return;
                }
                // The copy is made from the account's version, so that is brought up to date first.
                if !self.app.linked() || self.app.save_state() != crate::engine::project::SaveState::Saved {
                    self.app.save_to_account();
                    self.ui.share_wait = true;
                } else {
                    self.app.create_share();
                }
            }
            Msg::Sure(yes) => match self.ui.confirm.take() {
                Some(Confirm::Restore(version, _)) if yes => {
                    self.ui.panel = None;
                    self.app.restore_version(&version);
                }
                Some(Confirm::Stop(token, _)) if yes => self.app.revoke_share(&token),
                _ => {}
            },
            Msg::Conflict(choice) => self.app.resolve_conflict(Self::conflict_choice(choice)),
            Msg::CloseShared => self.app.dismiss_shared(),
            Msg::RetryShared => {
                if let Some(token) = self.app.session.share_token.clone() {
                    self.app.read_shared(token);
                }
            }
            Msg::OpenShared => self.app.open_shared_copy(),
            Msg::Reason(reason) => self.ui.report.reason = reason,
            Msg::Details(text) => self.ui.report.details = text,
            Msg::SendReport => self.send_report(cx),
            Msg::Reported(status, text) => self.reported(cx, status, &text),
            Msg::Challenge(id) => {
                self.ui.challenge.open = Some(id);
                self.ui.challenge.detail = None;
                self.load_challenge(cx);
            }
            Msg::ChallengeBack => {
                let list = std::mem::take(&mut self.ui.challenge.list);
                self.ui.challenge = ChallengeUi { list, ..ChallengeUi::default() };
            }
            Msg::EntryTitle(text) => self.ui.challenge.title = text,
            Msg::EntryLink(text) => self.ui.challenge.link = text,
            Msg::EntryFile => self.ui.challenge.audio = Some(Audio::File),
            Msg::Submit => self.submit_entry(cx),
            Msg::Vote(entry) => self.vote(cx, &entry),
            Msg::Listed(status, text) => self.challenges_listed(status, &text),
            Msg::Detailed(status, text) => self.challenge_detailed(status, &text),
            Msg::Entered(status, text) => self.challenge_done(cx, status, &text, true),
            Msg::Voted(status, text) => self.challenge_done(cx, status, &text, false),
            Msg::ChallengeExport => self.export_for_challenge(),
            Msg::ExportMode(mode) => self.ui.export.mode = mode,
            Msg::Depth(depth) => self.ui.export.depth = if depth == 24 { 24 } else { 16 },
            Msg::FileName(name) => self.ui.export.name = name,
            Msg::Render => {
                let (mode, depth, name) = (self.ui.export.mode, self.ui.export.depth, self.mix_name());
                self.app.render_mix(mode, depth, None, crate::engine::app::Purpose::Download);
                for cmd in &mut self.app.queue {
                    if let Cmd::Render(job) = cmd {
                        job.file_name.clone_from(&name);
                    }
                }
                self.ui.export.saved = name;
            }
            Msg::CancelMix => self.app.cancel_mix(),
            Msg::CloseExport => {
                if !matches!(self.app.mix, crate::engine::export::MixState::Rendering { .. }) {
                    self.app.export_open = false;
                    self.app.reset_mix();
                }
            }
            Msg::CloseImport => self.app.import = Default::default(),
            Msg::MidiChosen => self.app.choose_midi_file("#studio-midi"),
            Msg::UseTempo => self.app.import.use_tempo = !self.app.import.use_tempo,
            Msg::Import => self.app.import_midi(),
            Msg::JamCode(code) => self.ui.jam_code = code.to_uppercase(),
            Msg::StartJam => self.app.start_jam(),
            Msg::JoinJam => {
                let code = self.ui.jam_code.clone();
                if code.trim().len() >= 4 {
                    self.app.join_jam(&code);
                }
            }
            Msg::LeaveJam => {
                self.app.leave_jam();
                self.ui.panel = None;
            }
            Msg::SaveSnapshot => {
                self.app.backup_local();
                let text = use_t("f-creative").s("jam-saved", "Snapshot saved to your library");
                self.toast(cx, "success", text.to_owned());
            }
            Msg::CopyCode => {
                if let Some(code) = self.app.store.jam.code.clone() {
                    self.app.queue.push(Cmd::ClipboardWrite(code));
                    let text = use_t("f-creative").s("jam-copied", "Code copied");
                    self.toast(cx, "success", text.to_owned());
                }
            }
            Msg::DismissToast(id) => self.ui.toasts.retain(|t| t.0 != id),
        }
    }

    // ─── The page ───────────────────────────────────────────────────────────

    fn active_view(&self) -> Html {
        match self.app.store.active_view {
            ViewMode::Arrangement => self.arrangement(),
            ViewMode::PianoRoll => self.piano_roll(),
            ViewMode::Mixer => self.mixer(self.ui.mobile),
            ViewMode::Pattern => self.pattern_view(),
        }
    }

    fn separator(&self, which: &str, label: &str, value: f64) -> Html {
        let across = which == "bottom";
        html! {
            div data-gesture="" data-pad={ "split:" (which) } role="separator" tabindex="0" aria-label=(label)
                aria-orientation=(if across { "horizontal" } else { "vertical" }) aria-valuenow=(fmt::fixed(value, 0))
                class={ "relative z-10 flex shrink-0 touch-none items-center justify-center bg-app-border "
                    (if across { "h-px w-full cursor-row-resize after:absolute after:inset-x-0 after:-inset-y-1" }
                     else { "w-px cursor-col-resize after:absolute after:inset-y-0 after:-inset-x-1" }) } {
                div class={ "z-10 flex h-4 w-3 items-center justify-center rounded-site-sm border border-site-border bg-site-surface " (if across { "rotate-90" } else { "" }) } {
                    (icons::icon(icons::GRIP_VERTICAL, "h-2.5 w-2.5"))
                }
            }
        }
    }

    fn desktop(&self) -> Html {
        let t = use_t("c-studio");
        let side = self.ui.split_side.unwrap_or(15.0);
        let bottom = self.ui.split_bottom.unwrap_or(35.0);
        html! {
            div class="app-viewport app-safe-x bg-app-bg" data-fluid-press-scope data-key="desktop" {
                (self.transport())
                (self.toolbar())
                div class="min-h-0 flex-1 overflow-hidden" {
                    div class="flex h-full w-full" {
                        @if self.app.store.sample_browser_open {
                            div data-key="side" class="min-w-0 shrink-0 overflow-hidden" style={ "width:" (fmt::fixed(side, 1)) "%" } { (self.sample_browser()) }
                            (self.separator("side", t.s("sample-browser", "Sample Browser"), side))
                        }
                        div data-key="main" class="flex h-full min-w-0 flex-1 flex-col" {
                            div class="min-h-0 flex-1 overflow-hidden" { (self.active_view()) }
                            (self.separator("bottom", t.s("view-mixer", "Mixer"), bottom))
                            div class="min-h-0 shrink-0 overflow-hidden" style={ "height:" (fmt::fixed(bottom, 1)) "%" } {
                                @if self.ui.settings { (self.keybind_settings()) } @else { (self.mixer(false)) }
                            }
                        }
                    }
                }
                (self.status_bar())
            }
        }
    }

    fn phone(&self) -> Html {
        html! {
            div class="app-viewport bg-app-bg" data-fluid-press-scope data-key="phone" {
                (self.transport())
                div class="relative min-h-0 flex-1 overflow-hidden" {
                    @if self.ui.settings { (self.keybind_settings()) }
                    @else if self.app.store.sample_browser_open { (self.sample_browser()) }
                    @else { (self.active_view()) }
                }
                (self.mobile_tabs())
            }
        }
    }

    fn overlays(&self) -> Html {
        let session = &self.app.session;
        let reporting = self.ui.panel == Some(Panel::Report);
        html! {
            @if self.app.export_open { div data-key="export" { (self.export_dialog()) } }
            @if self.app.import.open { div data-key="import" { (self.import_dialog()) } }
            @if let Some(tab) = session.open_dialog { div data-key="open" { (self.open_dialog(tab)) } }
            @if session.share_token.is_some() && !reporting { div data-key="shared" { (self.shared_dialog()) } }
            @if let Some(panel) = self.ui.panel {
                div data-key={ "panel-" (act(&panel)) } {
                    @match panel {
                        Panel::Versions => { (self.versions_dialog()) }
                        Panel::Share => { (self.share_dialog()) }
                        Panel::Links => { (self.links_dialog()) }
                        Panel::Report => { (self.report_dialog()) }
                        Panel::Challenge => { (self.challenge_panel()) }
                        Panel::Jam => { (self.jam_panel()) }
                    }
                }
            }
            @if let Some(confirm) = &self.ui.confirm { div data-key="confirm" { (self.confirm_dialog(confirm)) } }
            @if let Some(conflict) = &session.conflict { div data-key="conflict" { (self.conflict_dialog(&conflict.name)) } }
            @if let Some(ask) = &session.ask { div data-key="ask" { (self.ask_dialog(ask)) } }
            div data-key="toasts" role="status" aria-live="polite"
                class="pointer-events-none fixed inset-x-0 bottom-[calc(1rem+var(--safe-bottom))] z-[90] flex flex-col items-center gap-2 px-4" {
                @for (id, tone, text) in &self.ui.toasts {
                    div data-key=(id) data-toast=(tone)
                        class={ "pointer-events-auto max-w-md rounded-app border bg-app-surface px-4 py-3 text-sm text-app-text shadow-app "
                            (match *tone { "error" => "border-app-danger", "warning" => "border-app-warning", "success" => "border-app-success", _ => "border-app-border" }) } {
                        (text)
                    }
                }
            }
        }
    }
}

const THEME: &str = "app-theme studio-theme";

fn root(body: Html) -> Html {
    html! { div class=(THEME) data-app-theme="dark" data-tier="app" data-fluid-press-scope { (body) } }
}

impl Game for Studio {
    const ID: &'static str = "studio";
    const NAME: &'static str = "RMH Studio";
    type Msg = Msg;

    fn cover() -> Html {
        root(html! { div class="app-viewport app-safe-x bg-app-bg" data-key="desktop" {} })
    }

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let mut app = App::new(start);
        app.set_record_clip_name(use_t("studio-record").s("clip-name", "Take"));
        let mut studio = Self { app, ui: Ui { now: cx.clock, ..Ui::default() } };
        cx.run(|_send| {
            #[cfg(target_arch = "wasm32")]
            dom::install(_send);
        });
        studio.after(cx);
        studio
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.ui.now = cx.clock;
        self.handle(msg, cx);
        self.after(cx);
    }

    fn view(&self) -> Html {
        root(html! {
            @if self.ui.mobile { (self.phone()) } @else { (self.desktop()) }
            (self.overlays())
        })
    }

    /// Only what closes: the shortcuts are the browser side's, which hears Ctrl and Cmd.
    fn key(&self, key: &Key) -> Option<Msg> {
        if self.ui.rebinding.is_some() {
            return Some(Msg::Rebound(keybinds::event_to_key_string(&key.key, false, false, false)));
        }
        if key.key != "Escape" {
            return None;
        }
        let session = &self.app.session;
        if session.ask.is_some() {
            return Some(match session.ask {
                Some(crate::engine::session::Ask::Confirm(_)) => Msg::Answer(false),
                _ => Msg::Name(false),
            });
        }
        if session.conflict.is_some() {
            Some(Msg::Conflict(2))
        } else if self.ui.confirm.is_some() {
            Some(Msg::Sure(false))
        } else if self.ui.panel.is_some() {
            Some(Msg::ClosePanel)
        } else if session.share_token.is_some() {
            Some(Msg::CloseShared)
        } else if session.open_dialog.is_some() {
            Some(Msg::CloseOpen)
        } else if self.app.import.open {
            Some(Msg::CloseImport)
        } else if self.app.export_open {
            Some(Msg::CloseExport)
        } else if self.ui.menu.is_some() {
            Some(Msg::CloseMenu)
        } else {
            None
        }
    }

    fn playing(&self) -> bool {
        self.app.store.is_playing
    }
}
