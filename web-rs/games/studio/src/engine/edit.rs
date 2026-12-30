//! `lib/studio/edit-commands.ts`: what the keybinds and toolbar call. Each command that changes the document is one
//! history step. The system clipboard is the app's business ([`super::app::App::action`]).

use super::clipboard::{self, Payload};
use super::history::Label;
use super::store::{ClipPatch, Store};
use super::time::new_id;
use super::types::*;

/// What a tab copied; the system clipboard carries the same text so another tab can paste it.
#[derive(Clone, Debug, Default)]
pub struct Clipboard {
    pub memory: Option<Payload>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Availability {
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<Label>,
    pub redo_label: Option<Label>,
    /// Off because a jam is connected.
    pub blocked: bool,
}

pub fn history_availability(s: &Store) -> Availability {
    let blocked = s.jam.status != super::jam::JamStatus::Off;
    Availability {
        blocked,
        can_undo: !blocked && s.history.can_undo(),
        can_redo: !blocked && s.history.can_redo(),
        undo_label: s.history.undo_label(),
        redo_label: s.history.redo_label(),
    }
}

pub fn undo(s: &mut Store) -> bool {
    let can = history_availability(s).can_undo;
    if can {
        s.undo();
    }
    can
}

pub fn redo(s: &mut Store) -> bool {
    let can = history_availability(s).can_redo;
    if can {
        s.redo();
    }
    can
}

fn open_midi_clip(s: &Store) -> Option<&Clip> {
    s.clips.get(s.piano_roll_clip_id.as_deref()?).filter(|c| c.kind == ClipType::Midi)
}

/// Notes are the target while the piano roll is the view and a MIDI clip is open in it: the clip and the selected
/// notes.
fn note_target(s: &Store) -> Option<(Clip, Vec<MidiNote>)> {
    if s.active_view != ViewMode::PianoRoll {
        return None;
    }
    let clip = open_midi_clip(s)?.clone();
    let notes = clip.notes().iter().filter(|n| s.selected_note_ids.contains(&n.id)).cloned().collect();
    Some((clip, notes))
}

fn selected_clips(s: &Store) -> Vec<Clip> {
    s.selected_clip_ids.iter().filter_map(|id| s.clips.get(id).cloned()).collect()
}

fn current_payload(s: &Store) -> Option<Payload> {
    if let Some((_, notes)) = note_target(s) {
        return (!notes.is_empty()).then_some(Payload::Notes(notes));
    }
    let clips = selected_clips(s);
    (!clips.is_empty()).then_some(Payload::Clips(clips))
}

/// The text for the system clipboard, or None with nothing selected.
pub fn copy(s: &Store, board: &mut Clipboard) -> Option<String> {
    let payload = current_payload(s)?;
    let text = clipboard::serialize(&payload);
    board.memory = Some(payload);
    Some(text)
}

fn notes_end(notes: &[MidiNote]) -> f64 {
    notes.iter().map(|n| n.start_beat + n.duration_beats).fold(f64::NEG_INFINITY, f64::max)
}

fn put_notes(s: &mut Store, label: Label, clip: &Clip, notes: Vec<MidiNote>, duration: Option<f64>) {
    let patch = ClipPatch { notes: Some(notes), duration_beats: duration, ..ClipPatch::default() };
    s.run_step(label, |s| s.update_clip(&clip.id, patch));
}

pub fn delete(s: &mut Store, label: Label) -> bool {
    if let Some((clip, notes)) = note_target(s) {
        if notes.is_empty() {
            return false;
        }
        let kept = clip.notes().iter().filter(|n| !notes.iter().any(|gone| gone.id == n.id)).cloned().collect();
        put_notes(s, label, &clip, kept, None);
        s.select_notes(Vec::new());
        return true;
    }
    let clips = selected_clips(s);
    if clips.is_empty() {
        return false;
    }
    s.run_step(label, |s| {
        for c in &clips {
            s.remove_clip(&c.id);
        }
    });
    s.select_clips(Vec::new());
    true
}

pub fn cut(s: &mut Store, board: &mut Clipboard) -> Option<String> {
    let text = copy(s, board)?;
    delete(s, Label::Cut);
    Some(text)
}

/// `text` is the system clipboard when it could be read; without it, this tab's copy.
pub fn paste(s: &mut Store, board: &Clipboard, text: Option<&str>) -> bool {
    let payload = match text {
        None => board.memory.clone(),
        Some(text) => clipboard::parse(text),
    };
    match payload {
        None => false,
        Some(Payload::Notes(notes)) => {
            let Some(clip) = open_midi_clip(s).cloned() else { return false };
            let added = clipboard::place_notes(&notes, clip.start_beat, s.current_beat, new_id);
            let end = notes_end(&added);
            let ids = added.iter().map(|n| n.id.clone()).collect();
            let all = clip.notes().iter().cloned().chain(added).collect();
            put_notes(s, Label::Paste, &clip, all, Some(clip.duration_beats.max(end)));
            s.select_notes(ids);
            true
        }
        Some(Payload::Clips(clips)) => {
            let placed = clipboard::place_clips(
                &clips,
                s.current_beat,
                s.selected_track_id.as_deref(),
                &s.tracks,
                new_id,
            );
            if placed.is_empty() {
                return false;
            }
            let ids = placed.iter().map(|c| c.id.clone()).collect();
            s.run_step(Label::Paste, |s| {
                for c in placed {
                    s.add_clip(c);
                }
            });
            s.select_clips(ids);
            true
        }
    }
}

/// Duplicates land right after the selection, keeping their spacing and their own tracks.
pub fn duplicate(s: &mut Store) -> bool {
    if let Some((clip, notes)) = note_target(s) {
        if notes.is_empty() {
            return false;
        }
        let start = notes.iter().map(|n| n.start_beat).fold(f64::INFINITY, f64::min);
        let end = notes_end(&notes);
        let added: Vec<MidiNote> = notes
            .iter()
            .map(|n| MidiNote { id: new_id(), start_beat: n.start_beat + (end - start), ..n.clone() })
            .collect();
        let new_end = notes_end(&added);
        let ids = added.iter().map(|n| n.id.clone()).collect();
        let all = clip.notes().iter().cloned().chain(added).collect();
        put_notes(s, Label::Duplicate, &clip, all, Some(clip.duration_beats.max(new_end)));
        s.select_notes(ids);
        return true;
    }
    let clips = selected_clips(s);
    if clips.is_empty() {
        return false;
    }
    let start = clips.iter().map(|c| c.start_beat).fold(f64::INFINITY, f64::min);
    let end = clips.iter().map(|c| c.start_beat + c.duration_beats).fold(f64::NEG_INFINITY, f64::max);
    let copies: Vec<Clip> = clips
        .iter()
        .map(|c| {
            let mut copy = c.clone();
            copy.id = new_id();
            copy.start_beat = c.start_beat + (end - start);
            if copy.kind == ClipType::Midi
                && let Some(notes) = &mut copy.notes
            {
                for n in notes {
                    n.id = new_id();
                }
            }
            copy
        })
        .collect();
    let ids = copies.iter().map(|c| c.id.clone()).collect();
    s.run_step(Label::Duplicate, |s| {
        for c in copies {
            s.add_clip(c);
        }
    });
    s.select_clips(ids);
    true
}

pub fn select_all(s: &mut Store) {
    let notes = (s.active_view == ViewMode::PianoRoll)
        .then(|| open_midi_clip(s).map(|c| c.notes().iter().map(|n| n.id.clone()).collect()))
        .flatten();
    match notes {
        Some(ids) => s.select_notes(ids),
        None => s.select_clips(s.clips.iter().map(|c| c.id.clone()).collect()),
    }
}

fn map_selected(s: &mut Store, clip: &Clip, chosen: &[MidiNote], label: Label, change: impl Fn(&mut MidiNote)) {
    let mut notes = clip.notes().to_vec();
    for n in notes.iter_mut().filter(|n| chosen.iter().any(|c| c.id == n.id)) {
        change(n);
    }
    let duration = clip.duration_beats.max(notes_end(&notes));
    put_notes(s, label, clip, notes, Some(duration));
}

/// The whole group stops at the edge of the MIDI range rather than squashing a chord.
pub fn transpose(s: &mut Store, semitones: i32) -> bool {
    let Some((clip, notes)) = note_target(s).filter(|(_, n)| !n.is_empty()) else { return false };
    let lo = notes.iter().map(|n| n.pitch).min().unwrap_or(0);
    let hi = notes.iter().map(|n| n.pitch).max().unwrap_or(0);
    let delta = (-lo).max((127 - hi).min(semitones));
    if delta == 0 {
        return false;
    }
    map_selected(s, &clip, &notes, Label::Transpose, |n| n.pitch += delta);
    true
}

/// The earliest note never goes before beat 0.
pub fn shift(s: &mut Store, beats: f64) -> bool {
    let Some((clip, notes)) = note_target(s).filter(|(_, n)| !n.is_empty()) else { return false };
    let first = notes.iter().map(|n| n.start_beat).fold(f64::INFINITY, f64::min);
    let delta = (-first).max(beats);
    if delta == 0.0 {
        return false;
    }
    map_selected(s, &clip, &notes, Label::ShiftNotes, |n| n.start_beat += delta);
    true
}

/// One snap step in beats, what the shift keys move by.
pub fn shift_step(s: &Store) -> f64 {
    if s.snap_value > 0.0 { s.snap_value } else { 0.25 }
}
