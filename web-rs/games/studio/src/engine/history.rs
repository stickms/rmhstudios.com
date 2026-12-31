//! `lib/studio/history.ts`: undo and redo over snapshots of the document. A snapshot shares what did not change.

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::types::{Clips, Pattern, Track};

/// The most steps kept; the oldest fall off the bottom.
pub const MAX_HISTORY_STEPS: usize = 100;
/// A keyboard-driven change commits this long after the last change of the same kind.
pub const COALESCE_MS: f64 = 400.0;

/// What a saved project holds: the document.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Doc {
    pub bpm: f64,
    #[serde(with = "shared")]
    pub time_signature: Rc<[u32; 2]>,
    #[serde(with = "shared")]
    pub tracks: Rc<Vec<Track>>,
    #[serde(with = "shared")]
    pub clips: Rc<Clips>,
    #[serde(with = "shared")]
    pub patterns: Rc<Vec<Pattern>>,
    pub master_volume: f64,
}

mod shared {
    use std::rc::Rc;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(value: &Rc<T>, to: S) -> Result<S::Ok, S::Error> {
        T::serialize(value, to)
    }
    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(from: D) -> Result<Rc<T>, D::Error> {
        T::deserialize(from).map(Rc::new)
    }
}

impl Doc {
    /// `docEqual`: an unchanged part is the same object.
    pub fn same(&self, other: &Self) -> bool {
        self.bpm == other.bpm
            && Rc::ptr_eq(&self.time_signature, &other.time_signature)
            && Rc::ptr_eq(&self.tracks, &other.tracks)
            && Rc::ptr_eq(&self.clips, &other.clips)
            && Rc::ptr_eq(&self.patterns, &other.patterns)
            && self.master_volume == other.master_volume
    }
}

/// Fixed step names; `words::step_name` says each in the reader's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Label {
    AddTrack,
    DeleteTrack,
    EditTrack,
    ReorderTracks,
    AddClip,
    DeleteClip,
    MoveClip,
    EditClip,
    EditNotes,
    AddPattern,
    DeletePattern,
    EditPattern,
    MasterVolume,
    TrackVolume,
    TrackPan,
    TrackMute,
    TrackSolo,
    TrackArm,
    Tempo,
    TimeSignature,
    Paste,
    Cut,
    DeleteSelection,
    Duplicate,
    Transpose,
    ShiftNotes,
    ImportMidi,
    RecordTake,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    pub label: Label,
    /// The document to restore when this step is undone (or redone).
    pub doc: Doc,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub label: Label,
    pub base: Doc,
    pub last_at: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct History {
    /// Oldest first.
    pub past: Vec<Step>,
    /// Next redo last.
    pub future: Vec<Step>,
    /// A gesture still collecting changes; counts as the top of `past`.
    pub pending: Option<Pending>,
}

impl History {
    fn push_past(&mut self, step: Step) {
        self.past.push(step);
        if self.past.len() > MAX_HISTORY_STEPS {
            self.past.drain(..self.past.len() - MAX_HISTORY_STEPS);
        }
    }

    /// Moves the pending gesture, if any, onto the undo stack.
    pub fn flush(&mut self) {
        if let Some(pending) = self.pending.take() {
            self.push_past(Step { label: pending.label, doc: pending.base });
        }
    }

    /// The document changed away from `before`. A continuous change joins the pending step when the label matches
    /// and the last change was at most 400 ms ago. Any new change empties the redo stack.
    pub fn commit(&mut self, label: Label, before: Doc, now: f64, coalesce: bool) {
        if coalesce
            && let Some(pending) = &mut self.pending
            && pending.label == label
            && now - pending.last_at <= COALESCE_MS
        {
            pending.last_at = now;
            self.future.clear();
            return;
        }
        self.flush();
        if coalesce {
            self.pending = Some(Pending { label, base: before, last_at: now });
        } else {
            self.push_past(Step { label, doc: before });
        }
        self.future.clear();
    }

    pub fn pending_expired(&self, now: f64) -> bool {
        self.pending.as_ref().is_some_and(|p| now - p.last_at >= COALESCE_MS)
    }
    pub fn can_undo(&self) -> bool {
        self.pending.is_some() || !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
    pub fn undo_label(&self) -> Option<Label> {
        self.pending.as_ref().map(|p| p.label).or_else(|| self.past.last().map(|s| s.label))
    }
    pub fn redo_label(&self) -> Option<Label> {
        self.future.last().map(|s| s.label)
    }
    /// The number of steps that can be undone (pending included).
    pub fn depth(&self) -> usize {
        self.past.len() + usize::from(self.pending.is_some())
    }

    /// The document to restore and its step's name; `current` becomes the redo target.
    pub fn undo(&mut self, current: Doc) -> Option<(Doc, Label)> {
        self.flush();
        let step = self.past.pop()?;
        self.future.push(Step { label: step.label, doc: current });
        Some((step.doc, step.label))
    }

    pub fn redo(&mut self, current: Doc) -> Option<(Doc, Label)> {
        self.flush();
        let step = self.future.pop()?;
        self.push_past(Step { label: step.label, doc: current });
        Some((step.doc, step.label))
    }
}
