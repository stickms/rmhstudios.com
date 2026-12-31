//! The client's settings and run state (`store.ts`). The settings are what `localStorage` keeps under
//! [`STORAGE_KEY`], as zustand writes it: `{"state":{…},"version":10}`. What React wrote is read, every migration
//! included, and what is written React reads; a key this build does not know is kept.

use std::fmt::Write;

use kit::json::{self, Raw};
use serde::de::{DeserializeOwned, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use super::constants::{
    BASE_APPROACH_SEC, DEFAULT_LINE_POSITION, MAX_LANE_COVER, MAX_SCROLL_SPEED, MIN_LANE_COVER, MIN_SCROLL_SPEED,
    ScrollMode, VisibilityMode, clamp_line_position,
};
use super::input::Keybinds;
use super::modifiers::{DEFAULT_MODIFIERS, apply_exclusions};
use super::presentation::resolve_backdrop;
use super::types::Modifiers;

pub const STORAGE_KEY: &str = "slice-it-storage";
pub const VERSION: f64 = 10.0;

kit::names!(ComboPosition { Center = "center", Left = "left", Right = "right", Hidden = "hidden" });

/// A named set of modifiers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub modifiers: Modifiers,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub keybinds: Keybinds,
    /// More keys for each lane, by lane.
    pub extra_binds: Vec<Vec<String>>,
    /// How late the keypress is, ms.
    pub input_offset: f64,
    /// Percent; master, then music and effects under it.
    pub volume: f64,
    pub music_volume: f64,
    pub sfx_volume: f64,
    pub hit_sound: String,
    /// How late the sound is, ms.
    pub audio_offset: f64,
    pub quant_colors: bool,
    pub lane_palette: String,
    pub note_skin: String,
    pub backdrop: String,
    pub reduced_flash: bool,
    pub effect_intensity: f64,
    /// The worst judgement that still gets a popup, by rank.
    pub show_judgements_below: String,
    pub judgement_scale: f64,
    pub judgement_opacity: f64,
    pub combo_position: ComboPosition,
    pub metronome: bool,
    pub assist_tick: bool,
    pub modifiers: Modifiers,
    pub modifier_presets: Vec<Preset>,
    pub scroll_speed: f64,
    pub scroll_mode: ScrollMode,
    pub visibility_mode: VisibilityMode,
    pub lane_cover_height: f64,
    pub line_position: f64,
    /// What the blob had that this build does not know, as written.
    pub unknown: Vec<(String, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            keybinds: Keybinds::default(),
            extra_binds: vec![Vec::new(), Vec::new()],
            input_offset: 0.0,
            volume: 100.0,
            music_volume: 100.0,
            sfx_volume: 80.0,
            hit_sound: "default".into(),
            audio_offset: 0.0,
            quant_colors: true,
            lane_palette: "default".into(),
            note_skin: "default".into(),
            backdrop: "pulse".into(),
            reduced_flash: false,
            effect_intensity: 1.0,
            show_judgements_below: "MARVELOUS".into(),
            judgement_scale: 1.0,
            judgement_opacity: 1.0,
            combo_position: ComboPosition::Center,
            metronome: false,
            assist_tick: false,
            modifiers: DEFAULT_MODIFIERS,
            modifier_presets: Vec::new(),
            scroll_speed: 1.0,
            scroll_mode: ScrollMode::Constant,
            visibility_mode: VisibilityMode::FadeOut,
            lane_cover_height: 0.3,
            line_position: DEFAULT_LINE_POSITION,
            unknown: Vec::new(),
        }
    }
}

/// An object's keys in order, each value as written.
#[derive(Default)]
struct Entries(Vec<(String, String)>);

impl<'de> Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Entries;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Entries, A::Error> {
                let mut all = Entries::default();
                while let Some(key) = map.next_key::<String>()? {
                    let value = map.next_value::<Raw>()?;
                    all.set(&key, &value.0);
                }
                Ok(all)
            }
        }
        from.deserialize_map(All)
    }
}

impl Entries {
    fn set(&mut self, key: &str, raw: &str) {
        match self.0.iter_mut().find(|(had, _)| had == key) {
            Some(entry) => raw.clone_into(&mut entry.1),
            None => self.0.push((key.to_owned(), raw.to_owned())),
        }
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(had, _)| had == key).map(|(_, raw)| raw.as_str())
    }

    /// Takes a known key out; one whose value is not of this shape leaves `into` as it was.
    fn take<T: DeserializeOwned>(&mut self, key: &str, into: &mut T) {
        if let Some(at) = self.0.iter().position(|(had, _)| had == key) {
            let (_, raw) = self.0.remove(at);
            if let Some(value) = json::read(&raw) {
                *into = value;
            }
        }
    }

    fn write(&self) -> String {
        let mut out = String::from("{");
        for (key, raw) in &self.0 {
            if out.len() > 1 {
                out.push(',');
            }
            let _ = write!(out, "{}:{raw}", json::write(key).unwrap_or_default());
        }
        out.push('}');
        out
    }
}

#[derive(Deserialize)]
struct Blob {
    #[serde(default)]
    state: Entries,
    #[serde(default)]
    version: Option<json::Loose>,
}

/// `store.ts`'s `migrate`.
fn migrate(state: &mut Entries, version: f64) {
    let defaults = || json::write(&DEFAULT_MODIFIERS).unwrap_or_default();
    let all = |state: &mut Entries, pairs: &[(&str, &str)]| {
        for (key, raw) in pairs {
            state.set(key, raw);
        }
    };
    if version < 2.0 {
        state.set("modifiers", &defaults());
    }
    if version < 3.0 {
        let mut merged = json::read::<Entries>(&defaults()).unwrap_or_default();
        let stored = state.get("modifiers").and_then(json::read::<Entries>).unwrap_or_default();
        for (key, raw) in &stored.0 {
            merged.set(key, raw);
        }
        state.set("modifiers", &merged.write());
        state.set("quantColors", "true");
    }
    if version < 4.0 {
        all(
            state,
            &[
                ("mirror", "false"),
                ("scrollSpeed", "1"),
                ("scrollMode", "\"constant\""),
                ("visibilityMode", "\"fadeOut\""),
                ("laneCoverHeight", "0.3"),
            ],
        );
    }
    if version < 5.0 {
        all(state, &[("metronome", "false"), ("assistTick", "false")]);
    }
    if version < 6.0 {
        all(
            state,
            &[
                ("lanePalette", "\"default\""),
                ("noteSkin", "\"default\""),
                ("reducedFlash", "false"),
                ("effectIntensity", "1"),
                ("showJudgementsBelow", "\"MARVELOUS\""),
                ("judgementScale", "1"),
                ("judgementOpacity", "1"),
                ("comboPosition", "\"center\""),
                ("modifierPresets", "[]"),
                ("linePosition", "0.15"),
                ("extraBinds", "[[],[]]"),
                ("inputOffset", "0"),
            ],
        );
    }
    if version < 8.0 {
        state.set("backdrop", "\"pulse\"");
    }
    if version < 9.0 {
        all(state, &[("audioOffset", "0"), ("inputOffset", "0")]);
    }
    if version < 10.0 {
        state.0.retain(|(key, _)| key != "userName" && key != "mirror");
        state.set("musicVolume", "100");
    }
}

macro_rules! fields {
    ($($field:ident = $key:literal),+ $(,)?) => {
        impl Settings {
            fn take(&mut self, state: &mut Entries) {
                $(state.take($key, &mut self.$field);)+
            }

            fn entries(&self) -> Entries {
                let mut state = Entries::default();
                $(state.set($key, &json::write(&self.$field).unwrap_or_default());)+
                state
            }
        }
    };
}

// `partialize`, in its order.
fields! {
    keybinds = "keybinds",
    extra_binds = "extraBinds",
    input_offset = "inputOffset",
    volume = "volume",
    music_volume = "musicVolume",
    sfx_volume = "sfxVolume",
    hit_sound = "hitSound",
    audio_offset = "audioOffset",
    quant_colors = "quantColors",
    lane_palette = "lanePalette",
    note_skin = "noteSkin",
    backdrop = "backdrop",
    reduced_flash = "reducedFlash",
    effect_intensity = "effectIntensity",
    show_judgements_below = "showJudgementsBelow",
    judgement_scale = "judgementScale",
    judgement_opacity = "judgementOpacity",
    combo_position = "comboPosition",
    metronome = "metronome",
    assist_tick = "assistTick",
    modifiers = "modifiers",
    modifier_presets = "modifierPresets",
    scroll_speed = "scrollSpeed",
    scroll_mode = "scrollMode",
    visibility_mode = "visibilityMode",
    lane_cover_height = "laneCoverHeight",
    line_position = "linePosition",
}

impl Settings {
    /// From what is stored; the second is true when it was migrated, and is to be written back at once.
    pub fn load(stored: Option<&str>) -> (Self, bool) {
        let mut settings = Self::default();
        let Some(mut blob) = stored.and_then(json::read::<Blob>) else { return (settings, false) };
        let version = blob.version.and_then(|v| v.number).filter(|v| *v != VERSION);
        if let Some(version) = version {
            migrate(&mut blob.state, version);
        }
        settings.take(&mut blob.state);
        settings.unknown = blob.state.0;
        (settings, version.is_some())
    }

    /// What goes under [`STORAGE_KEY`].
    pub fn stored(&self) -> String {
        let mut state = self.entries();
        for (key, raw) in &self.unknown {
            state.set(key, raw);
        }
        format!("{{\"state\":{},\"version\":10}}", state.write())
    }

    pub fn set_input_offset(&mut self, ms: f64) {
        self.input_offset = js_round(ms).clamp(-200.0, 200.0);
    }
    pub fn set_audio_offset(&mut self, ms: f64) {
        self.audio_offset = js_round(ms).clamp(-500.0, 500.0);
    }
    pub fn set_volume(&mut self, value: f64) {
        self.volume = clamp_percent(value);
    }
    pub fn set_music_volume(&mut self, value: f64) {
        self.music_volume = clamp_percent(value);
    }
    pub fn set_sfx_volume(&mut self, value: f64) {
        self.sfx_volume = clamp_percent(value);
    }
    pub fn set_backdrop(&mut self, id: &str) {
        resolve_backdrop(id).word().clone_into(&mut self.backdrop);
    }
    pub fn set_effect_intensity(&mut self, value: f64) {
        self.effect_intensity = value.clamp(0.0, 1.0);
    }
    pub fn set_judgement_scale(&mut self, value: f64) {
        self.judgement_scale = value.clamp(0.5, 1.5);
    }
    pub fn set_judgement_opacity(&mut self, value: f64) {
        self.judgement_opacity = value.clamp(0.2, 1.0);
    }
    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = apply_exclusions(modifiers);
    }
    pub fn set_scroll_speed(&mut self, value: f64) {
        self.scroll_speed = if value.is_finite() {
            (js_round(value * 10.0) / 10.0).clamp(MIN_SCROLL_SPEED, MAX_SCROLL_SPEED)
        } else {
            1.0
        };
    }
    pub fn set_lane_cover_height(&mut self, value: f64) {
        self.lane_cover_height = if value.is_finite() { value.clamp(MIN_LANE_COVER, MAX_LANE_COVER) } else { 0.0 };
    }
    pub fn set_line_position(&mut self, value: f64) {
        self.line_position = clamp_line_position(value);
    }

    /// Saves the current modifiers under a name, in the place of one of the same; twelve are kept. `clock` is
    /// `Date.now()`.
    pub fn save_modifier_preset(&mut self, name: &str, clock: f64) {
        // 40 UTF-16 units, as `slice` cuts them.
        let mut units = 0;
        let trimmed: String = name
            .trim()
            .chars()
            .take_while(|c| {
                units += c.len_utf16();
                units <= 40
            })
            .collect();
        if trimmed.is_empty() {
            return;
        }
        self.modifier_presets.retain(|preset| preset.name != trimmed);
        self.modifier_presets.push(Preset { id: base36(clock as u64), name: trimmed, modifiers: self.modifiers });
        let over = self.modifier_presets.len().saturating_sub(12);
        self.modifier_presets.drain(..over);
    }

    pub fn apply_modifier_preset(&mut self, id: &str) {
        if let Some(preset) = self.modifier_presets.iter().find(|preset| preset.id == id) {
            // `{ ...DEFAULT_MODIFIERS, ...preset.modifiers }`.
            let m = preset.modifiers;
            self.modifiers = apply_exclusions(Modifiers {
                lenient_timing: m.lenient_timing.or(Some(false)),
                perfectionist: m.perfectionist.or(Some(false)),
                no_fail: m.no_fail.or(Some(false)),
                assist: m.assist.or(Some(false)),
                s_random: m.s_random.or(Some(false)),
                tap_holds: m.tap_holds.or(Some(false)),
                ..m
            });
        }
    }

    pub fn delete_modifier_preset(&mut self, id: &str) {
        self.modifier_presets.retain(|preset| preset.id != id);
    }

    /// The gain of the track, 0 to 1.
    pub fn music_gain(&self) -> f64 {
        music_gain(self.volume, self.music_volume)
    }
    /// The gain of effects, 0 to 1.
    pub fn sfx_gain(&self) -> f64 {
        sfx_gain(self.volume, self.sfx_volume)
    }
}

fn js_round(x: f64) -> f64 {
    let below = x.floor();
    if x - below >= 0.5 { below + 1.0 } else { below }
}

fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize] as char);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().collect()
}

fn clamp_percent(value: f64) -> f64 {
    if value.is_finite() { js_round(value).clamp(0.0, 100.0) } else { 100.0 }
}

pub fn music_gain(volume: f64, music_volume: f64) -> f64 {
    (clamp_percent(volume) / 100.0) * (clamp_percent(music_volume) / 100.0)
}

pub fn sfx_gain(volume: f64, sfx_volume: f64) -> f64 {
    (clamp_percent(volume) / 100.0) * (clamp_percent(sfx_volume) / 100.0)
}

/// How many seconds before it is due a note is first seen.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN tempo is none
pub fn approach_seconds(bpm: f64, scroll_speed: f64, mode: ScrollMode) -> f64 {
    let speed = if scroll_speed > 0.0 { scroll_speed } else { 1.0 };
    let base = BASE_APPROACH_SEC / speed;
    if mode != ScrollMode::Bpm || !(bpm > 0.0) {
        return base;
    }
    base * (120.0 / bpm)
}

/// The lane cover's reaction window in ms; `approach_sec` is already divided by the playback rate.
pub fn reaction_window_ms(approach_sec: f64, cover_fraction: f64) -> f64 {
    js_round(approach_sec * (1.0 - cover_fraction) * 1000.0)
}

/// Loads haptics as `lib/shared/platform` does from `rmh:haptics:enabled` and `rmh:haptics:intensity`: the strength,
/// or None when off. For `GameEngine::haptics`.
pub fn haptics(enabled: Option<&str>, intensity: Option<&str>) -> Option<f64> {
    if enabled.is_some_and(|raw| raw != "1") {
        return None;
    }
    let value = intensity.and_then(|raw| raw.trim().parse::<f64>().ok());
    Some(value.filter(|v| v.is_finite() && *v > 0.0 && *v <= 1.0).unwrap_or(0.7))
}

kit::names!(
    /// Where the game is.
    GameStatus { Menu = "MENU", Playing = "PLAYING", Finished = "FINISHED" }
);

/// The track on the deck, as the margins show it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub cover_url: Option<String>,
}

/// A picked chart the run plays instead of the generated one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayingChart {
    pub id: String,
    pub name: String,
    /// `public`, `ranked`, or `draft` for the author's playtest, never submitted.
    pub status: String,
    pub note_count: u32,
}

/// The run's part of the store. The engine writes the score and the status; the screens the rest.
#[derive(Clone, Debug, PartialEq)]
pub struct RunState {
    pub status: GameStatus,
    pub song_id: String,
    pub now_playing: Option<NowPlaying>,
    pub run_token: Option<String>,
    pub selected_chart_id: Option<String>,
    pub playing_chart: Option<PlayingChart>,
    pub score: f64,
    pub combo: u32,
    pub max_combo: u32,
    pub accuracy: f64,
    pub multiplier: f64,
    pub is_paused: bool,
    pub is_loading_song: bool,
    pub loading_progress: f64,
    pub loading_progress_text: String,
    pub countdown: u32,
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            status: GameStatus::Menu,
            song_id: String::new(),
            now_playing: None,
            run_token: None,
            selected_chart_id: None,
            playing_chart: None,
            score: 0.0,
            combo: 0,
            max_combo: 0,
            accuracy: 0.0,
            multiplier: 1.0,
            is_paused: false,
            is_loading_song: false,
            loading_progress: 0.0,
            loading_progress_text: String::new(),
            countdown: 0,
        }
    }
}
