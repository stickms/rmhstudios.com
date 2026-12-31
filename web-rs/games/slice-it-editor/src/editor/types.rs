//! The editor's own types (`types.ts`). Only [`to_slice`]'s fields cross the wire.

use std::ops::{Index, IndexMut};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

pub use crate::engine::constants::{DIFFICULTIES, Difficulty, SliceType};
pub use crate::engine::types::Slice;

/// A tempo marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TimingPoint {
    /// Seconds from the start of the track.
    pub time: f64,
    pub bpm: f64,
    /// Beats per measure.
    pub meter: f64,
}

/// A scroll-velocity marker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SvPoint {
    pub time: f64,
    pub multiplier: f64,
}

/// The timing map of a generated chart: one point, the song's own BPM.
pub fn single_timing_point(bpm: f64, meter: f64) -> Vec<TimingPoint> {
    vec![TimingPoint { time: 0.0, bpm: if bpm > 0.0 { bpm } else { 120.0 }, meter }]
}

/// A note plus the editor state that is never stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EditorNote {
    pub id: String,
    pub time: f64,
    #[serde(rename = "type")]
    pub kind: SliceType,
    pub lane: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_multiplier: Option<f64>,
    pub selected: bool,
    /// From the generator and not touched since.
    pub auto: bool,
}

kit::names!(Severity { Error = "error", Warning = "warning" });

kit::names!(LintCode {
    UnhittableJack = "unhittable-jack",
    TooEarly = "too-early",
    HoldTooShort = "hold-too-short",
    DensitySpike = "density-spike",
    EmptyStretch = "empty-stretch",
    OffGrid = "off-grid",
    NestingViolation = "nesting-violation",
});

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LintIssue {
    pub code: LintCode,
    pub severity: Severity,
    pub message: String,
}

/// One difficulty's editable state. `notes` is replaced, never changed, by every edit: the same `Rc` means nothing
/// has happened to the list (`mark_saved`, `plan_command`).
#[derive(Clone, Debug, PartialEq)]
pub struct EditorChart {
    pub difficulty: Difficulty,
    pub keys: i32,
    pub name: String,
    pub notes: Rc<Vec<EditorNote>>,
    /// The notes differ from what was last saved.
    pub dirty: bool,
    pub rating: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Charts {
    pub easy: EditorChart,
    pub normal: EditorChart,
    pub hard: EditorChart,
    pub expert: EditorChart,
}

impl Index<Difficulty> for Charts {
    type Output = EditorChart;
    fn index(&self, difficulty: Difficulty) -> &EditorChart {
        match difficulty {
            Difficulty::Easy => &self.easy,
            Difficulty::Normal => &self.normal,
            Difficulty::Hard => &self.hard,
            Difficulty::Expert => &self.expert,
        }
    }
}

impl IndexMut<Difficulty> for Charts {
    fn index_mut(&mut self, difficulty: Difficulty) -> &mut EditorChart {
        match difficulty {
            Difficulty::Easy => &mut self.easy,
            Difficulty::Normal => &mut self.normal,
            Difficulty::Hard => &mut self.hard,
            Difficulty::Expert => &mut self.expert,
        }
    }
}

/// Offered by the toolbar, coarsest first.
pub const SNAP_DIVISIONS: [u32; 10] = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32];

kit::names!(
    /// `timing` edits timing and SV points.
    EditorTool { Select = "select", Place = "place", Erase = "erase", Hold = "hold", Timing = "timing" }
);

kit::names!(
    /// How hard Easy ⊆ Normal ⊆ Hard ⊆ Expert is enforced.
    NestingMode { Cascade = "cascade", Warn = "warn", Off = "off" }
);

/// The wire shape of a note.
pub fn to_slice(note: &EditorNote) -> Slice {
    Slice {
        id: note.id.clone(),
        time: note.time,
        kind: note.kind,
        lane: note.lane,
        duration: note.duration,
        speed_multiplier: note.speed_multiplier,
        ..Slice::default()
    }
}

pub fn to_slices(notes: &[EditorNote]) -> Vec<Slice> {
    notes.iter().map(to_slice).collect()
}

/// A stored list as editor notes, each tagged `auto`.
pub fn to_editor_notes(slices: &[Slice], auto: bool) -> Vec<EditorNote> {
    slices
        .iter()
        .map(|slice| EditorNote {
            id: slice.id.clone(),
            time: slice.time,
            kind: slice.kind,
            lane: slice.lane,
            duration: slice.duration,
            speed_multiplier: slice.speed_multiplier,
            selected: false,
            auto,
        })
        .collect()
}
