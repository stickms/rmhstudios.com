//! `lib/studio/types.ts`. Field names in JSON are the TypeScript's, so React's projects open.

use std::collections::BTreeMap;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub bpm: f64,
    pub time_signature: [u32; 2],
    pub tracks: Vec<Track>,
    pub clips: Clips,
    pub patterns: Vec<Pattern>,
    pub master_volume: f64,
    #[serde(default)]
    pub created_at: f64,
    #[serde(default)]
    pub updated_at: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    pub id: String,
    pub name: String,
    pub updated_at: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackType {
    Audio,
    #[default]
    Midi,
    Automation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Send {
    pub bus_id: String,
    pub level: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Track {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: TrackType,
    pub color: String,
    /// 0 to 1.
    pub volume: f64,
    /// -1 to 1.
    pub pan: f64,
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
    pub clip_ids: Vec<String>,
    pub plugin_chain: Vec<PluginInstance>,
    pub sends: Vec<Send>,
    /// Lane height in px.
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipType {
    Audio,
    #[default]
    Midi,
    Automation,
    Pattern,
}

/// The TypeScript's union of clip kinds as one struct: `kind` says which of the optional fields are there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Clip {
    pub id: String,
    pub track_id: String,
    #[serde(rename = "type")]
    pub kind: ClipType,
    pub name: String,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub color: String,
    // audio
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buffer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_offset: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_in_beats: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_out_beats: Option<f64>,
    // midi
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<MidiNote>>,
    // automation
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automation_param: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breakpoints: Option<Vec<AutomationPoint>>,
    // pattern
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern_id: Option<String>,
}

impl Clip {
    /// A MIDI clip's notes; empty for the other kinds.
    pub fn notes(&self) -> &[MidiNote] {
        self.notes.as_deref().unwrap_or(&[])
    }
}

/// `Record<string, Clip>`: by id, in the order they were added (as a JavaScript object keeps them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clips(Vec<Clip>);

impl Clips {
    pub fn get(&self, id: &str) -> Option<&Clip> {
        self.0.iter().find(|clip| clip.id == id)
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Clip> {
        self.0.iter_mut().find(|clip| clip.id == id)
    }
    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }
    /// Takes the place of the clip with this id, or goes last.
    pub fn insert(&mut self, clip: Clip) {
        match self.get_mut(&clip.id) {
            Some(old) => *old = clip,
            None => self.0.push(clip),
        }
    }
    pub fn remove(&mut self, id: &str) {
        self.0.retain(|clip| clip.id != id);
    }
    pub fn iter(&self) -> std::slice::Iter<'_, Clip> {
        self.0.iter()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<Clip> for Clips {
    fn from_iter<I: IntoIterator<Item = Clip>>(all: I) -> Self {
        let mut out = Self::default();
        for clip in all {
            out.insert(clip);
        }
        out
    }
}

impl Serialize for Clips {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for clip in &self.0 {
            map.serialize_entry(&clip.id, clip)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Clips {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Clips;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("clips by id")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Clips, A::Error> {
                let mut out = Vec::new();
                while let Some((id, mut clip)) = map.next_entry::<String, Clip>()? {
                    clip.id = id;
                    out.push(clip);
                }
                Ok(Clips(out))
            }
        }
        from.deserialize_map(All)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiNote {
    pub id: String,
    /// 0 to 127.
    pub pitch: i32,
    /// From the clip's start.
    pub start_beat: f64,
    pub duration_beats: f64,
    /// 0 to 127.
    pub velocity: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Curve {
    #[default]
    Linear,
    Exponential,
    Step,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutomationPoint {
    pub beat: f64,
    pub value: f64,
    pub curve: Curve,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternTrack {
    pub instrument_id: String,
    pub steps: Vec<PatternStep>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PatternStep {
    pub active: bool,
    pub velocity: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pattern {
    pub id: String,
    pub name: String,
    pub length_beats: f64,
    pub steps_per_beat: u32,
    pub tracks: Vec<PatternTrack>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginType {
    #[default]
    Instrument,
    Effect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInstance {
    pub id: String,
    pub plugin_id: String,
    #[serde(rename = "type")]
    pub kind: PluginType,
    pub params: BTreeMap<String, f64>,
    pub preset: Option<String>,
    pub bypassed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SampleMeta {
    pub id: String,
    pub name: String,
    /// Seconds.
    pub duration: f64,
    pub sample_rate: f64,
    pub channels: u32,
    /// Bytes.
    pub size: f64,
    pub folder: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewMode {
    #[default]
    Arrangement,
    PianoRoll,
    Mixer,
    Pattern,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolMode {
    #[default]
    Select,
    Draw,
    Erase,
    Slice,
    Mute,
}

pub type KeybindMap = BTreeMap<String, Vec<String>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quantize {
    #[default]
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "1/4")]
    Quarter,
    #[serde(rename = "1/8")]
    Eighth,
    #[serde(rename = "1/16")]
    Sixteenth,
}

/// `StudioSettings`. A field a saved object lacks has its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub audio_device_id: Option<String>,
    pub buffer_size: u32,
    pub default_bpm: f64,
    pub default_time_signature: [u32; 2],
    pub recent_projects: Vec<ProjectMeta>,
    pub keybind_overrides: KeybindMap,
    pub typing_keyboard_velocity: f64,
    pub typing_keyboard_octave: i32,
    /// One bar of clicks before a take starts.
    pub record_count_in: bool,
    pub record_quantize: Quantize,
    /// Taken off every recorded note, 0 to 200.
    pub input_latency_ms: f64,
    /// By name; None for none.
    pub midi_input_name: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            audio_device_id: None,
            buffer_size: super::constants::DEFAULT_BUFFER_SIZE,
            default_bpm: super::constants::DEFAULT_BPM,
            default_time_signature: super::constants::DEFAULT_TIME_SIGNATURE,
            recent_projects: Vec::new(),
            keybind_overrides: KeybindMap::new(),
            typing_keyboard_velocity: super::constants::DEFAULT_VELOCITY,
            typing_keyboard_octave: 3,
            record_count_in: true,
            record_quantize: Quantize::Off,
            input_latency_ms: 0.0,
            midi_input_name: None,
        }
    }
}
