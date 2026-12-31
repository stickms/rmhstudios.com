//! The learner's profile: loaded once, changed at once on screen and saved one request at a time, each carrying the
//! whole profile as it then reads. The profile's half of `lib/rmhmusic/learn/machines/learn-data.ts` and `store.ts`,
//! with their request shapes (`GET` and `PUT /api/rmhmusic/learn/profile`). A screen that completes lessons adds the
//! other half here.

use kit::Cx;
use kit::cx::Answer;
use serde::{Deserialize, Deserializer, Serialize};

use crate::device::{Command, InstrumentId, MicHum, MicSettings, Source};
use crate::engine::input::mic_gain::{clamp_mic_gain, clamp_mic_gate};
use crate::engine::srs::practice_settings::{clamp_new_per_day, clamp_retention};

pub const URL: &str = "/api/rmhmusic/learn/profile";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Instrument {
    #[default]
    Piano,
    Guitar,
    Voice,
}

/// The way the learner plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    #[default]
    Screen,
    Keys,
    Midi,
    Mic,
}

impl Input {
    pub fn source(self) -> Source {
        match self {
            Input::Screen => Source::Screen,
            Input::Keys => Source::Keys,
            Input::Midi => Source::Midi,
            Input::Mic => Source::Mic,
        }
    }

    /// As `data-input` says it.
    pub fn id(self) -> &'static str {
        match self {
            Input::Screen => "screen",
            Input::Keys => "keys",
            Input::Midi => "midi",
            Input::Mic => "mic",
        }
    }
}

/// A field that may be left out, or hold `null`: both are kept as they came.
fn kept<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(from).map(Some)
}

/// The stored profile, as the server says it and takes it (`lib/rmhmusic/learn/schemas.ts`). Every field the server
/// sends goes back as it came unless the learner changed it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub instrument: Instrument,
    pub input: Input,
    pub latency_ms: i64,
    pub daily_goal: i64,
    #[serde(default, deserialize_with = "kept", skip_serializing_if = "Option::is_none")]
    pub sound: Option<Option<String>>,
    #[serde(default, deserialize_with = "kept", skip_serializing_if = "Option::is_none")]
    pub voice_range: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_gain: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_auto: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_gate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_hum: Option<MicHum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retention: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_per_day: Option<i64>,
}

impl Profile {
    pub fn mic(&self) -> MicSettings {
        let default = MicSettings::default();
        MicSettings {
            auto: self.mic_auto.unwrap_or(default.auto),
            gain: self.mic_gain.unwrap_or(default.gain),
            gate: self.mic_gate.unwrap_or(default.gate),
            hum: self.mic_hum.unwrap_or(default.hum),
        }
        .normalized()
    }

    /// The sound lessons play (`resolveSound`): the chosen one, else the instrument's own.
    pub fn sound(&self) -> InstrumentId {
        let chosen = self.sound.as_ref().and_then(|s| s.as_deref()).and_then(InstrumentId::parse);
        chosen.unwrap_or_else(|| crate::device::catalog::default_sound(self.instrument == Instrument::Guitar))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Input,
    Latency,
    VoiceRange,
    MicGain,
    MicAuto,
    MicGate,
    MicHum,
    Instrument,
    Retention,
    NewPerDay,
    PracticeMode,
    Sound,
}

/// A change the learner asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Change {
    Input(Input),
    Latency(i64),
    VoiceRange(String),
    MicGain(f64),
    MicAuto(bool),
    MicGate(f64),
    MicHum(MicHum),
    Instrument(Instrument),
    Retention(f64),
    NewPerDay(i64),
    PracticeMode(String),
    /// None follows the instrument.
    Sound(Option<String>),
}

impl Change {
    fn field(&self) -> Field {
        match self {
            Change::Input(_) => Field::Input,
            Change::Latency(_) => Field::Latency,
            Change::VoiceRange(_) => Field::VoiceRange,
            Change::MicGain(_) => Field::MicGain,
            Change::MicAuto(_) => Field::MicAuto,
            Change::MicGate(_) => Field::MicGate,
            Change::MicHum(_) => Field::MicHum,
            Change::Instrument(_) => Field::Instrument,
            Change::Sound(_) => Field::Sound,
            Change::Retention(_) => Field::Retention,
            Change::NewPerDay(_) => Field::NewPerDay,
            Change::PracticeMode(_) => Field::PracticeMode,
        }
    }

    fn apply(&self, p: &mut Profile) {
        match self {
            Change::Input(v) => p.input = *v,
            Change::Latency(v) => p.latency_ms = (*v).clamp(-500, 500),
            Change::VoiceRange(v) => p.voice_range = Some(Some(v.clone())),
            Change::MicGain(v) => p.mic_gain = Some(clamp_mic_gain(*v)),
            Change::MicAuto(v) => p.mic_auto = Some(*v),
            Change::MicGate(v) => p.mic_gate = Some(clamp_mic_gate(*v)),
            Change::MicHum(v) => p.mic_hum = Some(*v),
            Change::Instrument(v) => p.instrument = *v,
            Change::Sound(v) => p.sound = Some(v.clone()),
            Change::Retention(v) => p.retention = Some(clamp_retention(*v)),
            Change::NewPerDay(v) => p.new_per_day = Some(clamp_new_per_day(*v as f64) as i64),
            Change::PracticeMode(v) => p.practice_mode = Some(v.clone()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressRow {
    pub lesson_id: String,
    pub stars: i64,
    #[serde(default)]
    pub best_score: i64,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Deserialize)]
struct Loaded {
    profile: Profile,
    progress: Vec<ProgressRow>,
}

#[derive(Deserialize)]
struct Saved {
    profile: Profile,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Load {
    #[default]
    Loading,
    Ready,
    Failed {
        unauthorized: bool,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    #[serde(skip)]
    Loaded(Answer),
    #[serde(skip)]
    Saved(Answer),
    Retry,
}

#[derive(Default)]
pub struct Learner {
    load: Load,
    confirmed: Option<Profile>,
    intents: Vec<Change>,
    /// What the request under way carries.
    sending: Option<Profile>,
    /// Fields whose newest change failed to save.
    pub failed: Vec<Field>,
    /// A save came back 401 and nothing since has succeeded.
    pub expired: bool,
    pub progress: Vec<ProgressRow>,
}

impl Learner {
    /// Asks for the profile. `wrap` makes the game's message of the learner's.
    pub fn load<M: 'static>(&mut self, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        self.load = Load::Loading;
        self.failed.clear();
        cx.get(URL, move |answer| wrap(Msg::Loaded(answer)));
    }

    pub fn state(&self) -> Load {
        match self.load {
            Load::Ready if self.expired => Load::Failed { unauthorized: true },
            other => other,
        }
    }

    /// What the learner sees: the server's, with every unanswered change on top. None until loaded.
    pub fn profile(&self) -> Option<Profile> {
        let mut profile = self.confirmed.clone()?;
        for change in &self.intents {
            change.apply(&mut profile);
        }
        Some(profile)
    }

    /// Changes a setting. Nothing happens before the profile has loaded.
    pub fn change<M: 'static>(&mut self, change: Change, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        if self.confirmed.is_none() {
            return;
        }
        let mic = matches!(change.field(), Field::MicGain | Field::MicAuto | Field::MicGate | Field::MicHum);
        self.failed.retain(|f| *f != change.field());
        self.intents.push(change);
        if mic && let Some(profile) = self.profile() {
            Command::Mic(profile.mic()).send(cx);
        }
        self.flush(cx, wrap);
    }

    fn flush<M: 'static>(&mut self, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        if self.sending.is_some() || self.intents.is_empty() {
            return;
        }
        let Some(body) = self.profile() else { return };
        self.sending = Some(body.clone());
        cx.send("PUT", URL, Some(&body), move |answer| wrap(Msg::Saved(answer)));
    }

    pub fn update<M: 'static>(&mut self, msg: Msg, cx: &mut Cx<M>, wrap: fn(Msg) -> M) {
        match msg {
            Msg::Retry => {
                if self.load != Load::Loading {
                    self.load(cx, wrap);
                }
            }
            Msg::Loaded(answer) => {
                if self.load != Load::Loading {
                    return;
                }
                let unauthorized = answer.status == 401;
                let Some(loaded) = answer.found::<Loaded>() else {
                    self.load = Load::Failed { unauthorized };
                    return;
                };
                self.load = Load::Ready;
                self.expired = false;
                self.confirmed = Some(loaded.profile);
                self.progress = loaded.progress;
                if let Some(profile) = self.profile() {
                    Command::Mic(profile.mic()).send(cx);
                }
            }
            Msg::Saved(answer) => {
                let Some(sent) = self.sending.take() else { return };
                if self.intents.is_empty() {
                    return;
                }
                let done = self.intents.remove(0);
                if answer.ok() {
                    self.expired = false;
                    self.confirmed = Some(answer.found::<Saved>().map_or(sent, |s| s.profile));
                } else {
                    let field = done.field();
                    if !self.intents.iter().any(|c| c.field() == field) && !self.failed.contains(&field) {
                        self.failed.push(field);
                    }
                    self.expired |= answer.status == 401;
                }
                self.flush(cx, wrap);
            }
        }
    }
}
