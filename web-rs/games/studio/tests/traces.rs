//! The store and the pure rules are the TypeScript's: `pnpm games:traces studio 400` plays that many sessions in both.

use std::path::Path;

use serde::{Deserialize, Serialize};
use studio::engine::clipboard::Payload;
use studio::engine::history::{History, Label};
use studio::engine::midi::*;
use studio::engine::project::*;
use studio::engine::store::*;
use studio::engine::types::*;
use studio::engine::{constants, edit, export, grid, keybinds, record, time};

#[derive(Debug, Deserialize)]
struct Act {
    at: f64,
    ids: u32,
    act: Kind,
}

#[derive(Debug, Deserialize)]
struct Patched<P> {
    id: String,
    patch: P,
}

#[derive(Debug, Deserialize)]
struct TakeInput {
    events: Vec<record::RecordEvent>,
    options: record::TakeOptions,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    AddTrack(Track),
    RemoveTrack(String),
    UpdateTrack(Patched<TrackPatch>),
    ReorderTracks(usize, usize),
    AddClip(Clip),
    RemoveClip(String),
    UpdateClip(Patched<ClipPatch>),
    SelectClips(Vec<String>),
    SelectNotes(Vec<String>),
    SelectTrack(Option<String>),
    AddPattern(Pattern),
    RemovePattern(String),
    UpdatePattern(Patched<PatternPatch>),
    SetMasterVolume(f64),
    SetTrackVolume(String, f64),
    SetTrackPan(String, f64),
    ToggleMute(String),
    ToggleSolo(String),
    ToggleArm(String),
    SetBpm(f64),
    SetTimeSignature([u32; 2]),
    OpenPianoRoll(String),
    SetView(ViewMode),
    SetCurrentBeat(f64),
    Undo,
    Redo,
    Flush,
    MarkClean,
    Copy,
    Cut,
    Paste(Option<String>),
    Delete,
    Duplicate,
    SelectAll,
    Transpose(i32),
    Shift(f64),
    Midi,
    Range(export::ExportMode, f64, f64),
    Grid(f64, f64, bool, f64),
    Take(TakeInput),
    MidiBytes(Vec<u8>),
    Share,
    Conflicts(String, String),
    Links(String),
    Wav(f64, u16),
    Files,
    NewProject,
}

/// What an act that only asks has answered.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Out {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    done: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    numbers: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    names: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    imported: Option<Vec<ImportedTrack>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tracks: Option<Vec<Track>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clips: Option<Vec<Clip>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    take: Option<record::Take>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shared: Option<Project>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    bpm: f64,
    time_signature: [u32; 2],
    tracks: Vec<Track>,
    clips: Clips,
    patterns: Vec<Pattern>,
    master_volume: f64,
    project_dirty: bool,
    current_beat: f64,
    selected_track_id: Option<String>,
    selected_clip_ids: Vec<String>,
    selected_note_ids: Vec<String>,
    active_view: ViewMode,
    piano_roll_clip_id: Option<String>,
    history: History,
    last_history_move: Option<HistoryMove>,
    memory: Option<Memory>,
    clock: f64,
    ids: u32,
    out: Out,
}

/// The clipboard's notes or clips.
#[derive(Serialize, Deserialize)]
struct Memory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    notes: Option<Vec<MidiNote>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clips: Option<Vec<Clip>>,
}

#[derive(Clone)]
struct Play {
    store: Store,
    board: edit::Clipboard,
    clock: f64,
    ids: u32,
    out: Out,
}

impl Serialize for Play {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let s = &self.store;
        Snapshot {
            bpm: s.bpm,
            time_signature: *s.time_signature,
            tracks: s.tracks.to_vec(),
            clips: (*s.clips).clone(),
            patterns: s.patterns.to_vec(),
            master_volume: s.master_volume,
            project_dirty: s.project_dirty,
            current_beat: s.current_beat,
            selected_track_id: s.selected_track_id.clone(),
            selected_clip_ids: s.selected_clip_ids.clone(),
            selected_note_ids: s.selected_note_ids.clone(),
            active_view: s.active_view,
            piano_roll_clip_id: s.piano_roll_clip_id.clone(),
            history: s.history.clone(),
            last_history_move: s.last_history_move,
            memory: self.board.memory.as_ref().map(|m| match m {
                Payload::Clips(c) => Memory { notes: None, clips: Some(c.clone()) },
                Payload::Notes(n) => Memory { notes: Some(n.clone()), clips: None },
            }),
            clock: self.clock,
            ids: self.ids,
            out: self.out.clone(),
        }
        .serialize(to)
    }
}

/// A start, or the check that a state is read back.
impl<'de> Deserialize<'de> for Play {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let v = Snapshot::deserialize(from)?;
        let mut s = Store::new();
        s.bpm = v.bpm;
        s.time_signature = v.time_signature.into();
        s.tracks = v.tracks.into();
        s.clips = v.clips.into();
        s.patterns = v.patterns.into();
        s.master_volume = v.master_volume;
        s.project_dirty = v.project_dirty;
        s.current_beat = v.current_beat;
        s.selected_track_id = v.selected_track_id;
        s.selected_clip_ids = v.selected_clip_ids;
        s.selected_note_ids = v.selected_note_ids;
        s.active_view = v.active_view;
        s.piano_roll_clip_id = v.piano_roll_clip_id;
        s.history = v.history;
        s.last_history_move = v.last_history_move;
        let memory = v.memory.and_then(|m| m.clips.map(Payload::Clips).or_else(|| m.notes.map(Payload::Notes)));
        Ok(Play { store: s, board: edit::Clipboard { memory }, clock: v.clock, ids: v.ids, out: v.out })
    }
}

/// A clipboard's text with its keys in order.
fn sorted(text: String) -> String {
    serde_json::from_str::<serde_json::Value>(&text).unwrap().to_string()
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn numbers(numbers: Vec<f64>) -> Out {
    Out { numbers: Some(numbers), ..Out::default() }
}
fn done(done: bool) -> Out {
    Out { done: Some(done), ..Out::default() }
}
fn name_of<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value).unwrap().as_str().unwrap().to_owned()
}

fn does(play: &mut Play, act: &Kind) -> Out {
    let Play { store: s, board, .. } = play;
    match act {
        Kind::AddTrack(t) => s.add_track(t.clone()),
        Kind::RemoveTrack(id) => s.remove_track(id),
        Kind::UpdateTrack(p) => s.update_track(&p.id, p.patch.clone()),
        Kind::ReorderTracks(from, to) => s.reorder_tracks(*from, *to),
        Kind::AddClip(c) => s.add_clip(c.clone()),
        Kind::RemoveClip(id) => s.remove_clip(id),
        Kind::UpdateClip(p) => s.update_clip(&p.id, p.patch.clone()),
        Kind::SelectClips(ids) => s.select_clips(ids.clone()),
        Kind::SelectNotes(ids) => s.select_notes(ids.clone()),
        Kind::SelectTrack(id) => s.select_track(id.clone()),
        Kind::AddPattern(p) => s.add_pattern(p.clone()),
        Kind::RemovePattern(id) => s.remove_pattern(id),
        Kind::UpdatePattern(p) => s.update_pattern(&p.id, p.patch.clone()),
        Kind::SetMasterVolume(v) => s.set_master_volume(*v),
        Kind::SetTrackVolume(id, v) => s.set_track_volume(id, *v),
        Kind::SetTrackPan(id, v) => s.set_track_pan(id, *v),
        Kind::ToggleMute(id) => s.toggle_track_mute(id),
        Kind::ToggleSolo(id) => s.toggle_track_solo(id),
        Kind::ToggleArm(id) => s.toggle_track_arm(id),
        Kind::SetBpm(v) => s.set_bpm(*v),
        Kind::SetTimeSignature(v) => s.set_time_signature(*v),
        Kind::OpenPianoRoll(id) => {
            s.set_piano_roll_clip(Some(id.clone()));
            s.set_active_view(ViewMode::PianoRoll);
        }
        Kind::SetView(v) => s.set_active_view(*v),
        Kind::SetCurrentBeat(v) => s.set_current_beat(*v),
        Kind::Undo => drop(edit::undo(s)),
        Kind::Redo => drop(edit::redo(s)),
        Kind::Flush => s.flush_history(),
        Kind::MarkClean => s.mark_clean(),
        Kind::Copy => return Out { text: edit::copy(s, board).map(sorted), ..Out::default() },
        Kind::Cut => return Out { text: edit::cut(s, board).map(sorted), ..Out::default() },
        Kind::Paste(text) => return done(edit::paste(s, board, text.as_deref())),
        Kind::Delete => return done(edit::delete(s, Label::DeleteSelection)),
        Kind::Duplicate => return done(edit::duplicate(s)),
        Kind::SelectAll => edit::select_all(s),
        Kind::Transpose(v) => return done(edit::transpose(s, *v)),
        Kind::Shift(v) => return done(edit::shift(s, *v)),
        Kind::Midi => {
            let (file, count) = project_to_smf(s.bpm, *s.time_signature, &s.tracks, &s.clips, &s.patterns);
            let data = write_smf(&file);
            let found = smf_to_import(&read_smf(&data).unwrap());
            let (tracks, clips) =
                import_to_studio(&found.tracks, time::new_id, 3, &constants::TRACK_COLORS, 80.0, 4.0);
            return Out {
                text: Some(hex(&data)),
                numbers: Some(vec![count as f64, found.note_count as f64, found.bpm.unwrap_or(-1.0)]),
                imported: Some(found.tracks),
                tracks: Some(tracks),
                clips: Some(clips),
                error: read_smf(&data[..data.len() - 7]).err().map(|e| name_of(&e)),
                ..Out::default()
            };
        }
        Kind::Range(mode, start, end) => {
            return match export::export_range(*mode, s.bpm, &s.tracks, &s.clips, *start, *end) {
                Ok(r) => numbers(vec![
                    r.start_beat,
                    r.end_beat,
                    r.start_seconds,
                    r.duration_seconds,
                    export::wav_bytes(r.duration_seconds, 44100.0, 24, 2),
                    export::audible_tracks(&s.tracks).len() as f64,
                ]),
                Err((why, seconds)) => Out { error: Some(name_of(&why)), ..numbers(vec![seconds]) },
            };
        }
        Kind::Grid(beat, snap, enabled, per_bar) => {
            let text = Some(grid::format_beat_position(beat.max(0.0), *per_bar));
            return Out { text, ..numbers(vec![grid::snap_to_grid(*beat, *snap, *enabled)]) };
        }
        Kind::Take(t) => {
            return Out { take: record::build_take(&t.events, &t.options, time::new_id), ..Out::default() };
        }
        Kind::MidiBytes(data) => {
            let mut running = 0;
            let notes = parse_midi_messages(data, &mut running);
            return numbers(
                notes
                    .iter()
                    .flat_map(|n| [f64::from(u8::from(n.on)), n.pitch.into(), n.velocity.into(), n.channel.into()])
                    .collect(),
            );
        }
        Kind::Share => {
            let project = Project {
                id: "shared".into(),
                name: "S".into(),
                bpm: s.bpm,
                time_signature: *s.time_signature,
                tracks: s.tracks.to_vec(),
                clips: (*s.clips).clone(),
                patterns: s.patterns.to_vec(),
                master_volume: s.master_volume,
                ..Project::default()
            };
            let copy = copy_from_share(&project, None, play.clock, time::new_id, |n| format!("Audio track {n}"));
            return Out { shared: Some(copy), ..Out::default() };
        }
        Kind::Conflicts(id, key) => {
            let map = keybinds::resolve(&KeybindMap::new());
            return Out { names: Some(keybinds::find_conflicts(id, key, &map)), ..Out::default() };
        }
        Kind::Links(raw) => {
            let links = parse_cloud_links(Some(raw));
            return Out {
                names: Some(links.keys().cloned().collect()),
                ..numbers(links.values().map(|v| f64::from(*v)).collect())
            };
        }
        Kind::Wav(sample, depth) => return numbers(vec![export::quantize_sample(*sample, *depth).into()]),
        Kind::Files => {
            let clock = ChangeClock { change_count: 2, saved_change_count: 1, last_change_at: Some(play.clock - 100.0) };
            let wait = matches!(autosave_decision(&clock, play.clock), Autosave::Wait(_));
            let mut all = vec![count_missing_samples(&s.clips, &["a".to_owned()]) as f64, f64::from(u8::from(wait))];
            for p in s.patterns.iter() {
                for n in flatten_pattern(p, 6.0) {
                    all.extend([f64::from(n.pitch), n.start_beat, n.duration_beats, n.velocity]);
                }
            }
            return numbers(all);
        }
        Kind::NewProject => {
            s.new_project();
            board.memory = None;
        }
    }
    Out::default()
}

#[test]
fn every_state_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |play: &Play, act: &Act| {
        let mut next = play.clone();
        time::set_now(act.at);
        time::set_ids(act.ids);
        next.clock = act.at;
        next.out = does(&mut next, &act.act);
        next.ids = time::ids();
        Some(next)
    });
}
