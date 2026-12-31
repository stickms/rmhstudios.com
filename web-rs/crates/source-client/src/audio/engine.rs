//! The game client's sound mixer (audio/engine.ts), after snd_dma.cpp, SoundEmitterSystem.cpp and c_soundscape.cpp.
//!
//! - Script entries pick a random wave, volume and pitch and play on their script channel; raw paths on the event's.
//! - A new sound on an entity's channel replaces the one there (not CHAN_AUTO; statics, streams and loops never).
//! - Source's sound-level curve, applied per frame, times the game's falloff. SNDLVL_NONE sounds and the local
//!   player's own are not spatialised.
//! - At most `max_voices`: the quietest is stolen, never the local player's for someone else's, and a new sound
//!   quieter than everything playing is dropped.
//! - Speech ducks effects by 6 dB; a blocked sound is low-passed and 6 dB down.
//!
//! Files load on the backend's side; a voice waits as pending until a frame finds its file ready.

use std::collections::{HashMap, HashSet};

use source_sim::events::SoundEvent;
use source_sim::math::{angle_vectors, js};
use source_sim::{QAngle, Vec3};

use super::attenuation::{FalloffProfile, SNDLVL_NORM, falloff_profile_for, profile_distance_gain};
use super::captions::{Caption, CaptionEvent, caption_duration};
use super::channels::{
    CHAN_AUTO, CHAN_BODY, CHAN_STATIC, CHAN_VOICE, ChannelSlot, SoundGroup, VOLUME_GROUPS, VolumeGroup,
    replaces_on_channel, sound_group_of, stop_matches,
};
use super::index::{SceneSpeakEvent, Scenes, SoundEntry, SoundIndex};
use super::loops::LoopSoundHost;
use super::scene_image::scene_key;
use super::sounds::surface_sounds;
use super::soundscapes::{
    Interval, SoundscapeEntity, SoundscapeHost, SoundscapePlayer, SoundscapeSelection, Soundscapes,
    normalize_sound_path, select_soundscape,
};
use super::{AudioBackend, Listener, Load, Voice};

/// Occlusion: one trace per voice at most this often (s), at most this many per update.
pub const OCCLUSION_INTERVAL: f64 = 0.25;
pub const OCCLUSION_TRACES_PER_UPDATE: u32 = 4;
/// An occluded sound is cut to this low-pass frequency (Hz) and gain (−6 dB).
pub const OCCLUSION_LOWPASS_HZ: f64 = 1200.0;
pub const OCCLUSION_GAIN: f64 = 0.5;
pub const OPEN_LOWPASS_HZ: f64 = 20000.0;
/// Speech ducks effects by 6 dB.
pub const VOICE_DUCK_GAIN: f64 = 0.5;
/// A captioned sound quieter than this (distance gain) shows no caption.
const CAPTION_MIN_GAIN: f64 = 0.05;
/// A one-shot whose decode took longer than this is dropped rather than played late.
const MAX_START_LATENCY: f64 = 1.5;
/// Source units to metres for Web Audio (render/coords.ts).
pub const UNIT: f64 = 0.01905;

/// Voice limit and decoded-audio budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioBudget {
    pub max_voices: usize,
    pub cache_bytes: usize,
}

pub const DESKTOP_BUDGET: AudioBudget = AudioBudget { max_voices: 48, cache_bytes: 64 * 1024 * 1024 };
pub const MOBILE_BUDGET: AudioBudget = AudioBudget { max_voices: 32, cache_bytes: 24 * 1024 * 1024 };

/// Whether the user agent is a phone or tablet (iPadOS reports a Mac).
pub fn is_mobile_device(user_agent: &str, max_touch_points: i32) -> bool {
    let ua = user_agent.to_ascii_lowercase();
    ["android", "iphone", "ipad", "ipod", "mobile"].iter().any(|m| ua.contains(m))
        || (user_agent.contains("Macintosh") && max_touch_points > 1)
}

/// Source (x forward, y left, z up) to Web Audio's (x, y up, z): (y, z, x), in metres.
pub fn to_audio_space(p: Vec3) -> Vec3 {
    Vec3::new(p.y * UNIT, p.z * UNIT, p.x * UNIT)
}

/// Which caption a sound shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum CaptionChoice {
    /// The entry's or the event's name.
    #[default]
    Name,
    Token(String),
    Off,
}

/// A sound to play: the simulation's `SoundEvent`, plus a few client-side extras.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioEmit {
    /// Script entry name, or a raw path (`sound/…` or relative to `sound/`).
    pub name: String,
    /// Entity the sound follows (and whose channels it uses); 0 for none.
    pub entity: i32,
    pub pos: Option<Vec3>,
    /// Replaces the script's volume (0..1).
    pub volume: Option<f64>,
    /// Replaces the script's pitch (percent).
    pub pitch: Option<f64>,
    /// Channel for a raw path (script entries use their own).
    pub channel: Option<i32>,
    /// Replaces the script's sound level (dB).
    pub soundlevel: Option<f64>,
    /// Stop the entity's sound on this channel (and of this name) instead.
    pub stop: bool,
    /// Volume group, instead of the one its channel and folder give.
    pub group: Option<SoundGroup>,
    pub caption: CaptionChoice,
    /// Seconds before it starts.
    pub delay: f64,
    /// Forces looping or not; otherwise the index's loop points decide.
    pub looping: Option<bool>,
}

impl AudioEmit {
    pub fn new(name: &str) -> Self {
        AudioEmit { name: name.to_owned(), ..Default::default() }
    }
}

impl From<&SoundEvent> for AudioEmit {
    fn from(e: &SoundEvent) -> Self {
        AudioEmit {
            name: e.name.clone(),
            entity: e.entity,
            pos: e.pos,
            volume: e.volume,
            pitch: e.pitch,
            channel: Some(e.channel),
            soundlevel: e.soundlevel,
            stop: e.stop,
            ..Default::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceHandle {
    pub id: u32,
    /// Whether it loops (until stopped) rather than ending by itself.
    pub looping: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foot {
    Left,
    Right,
}

/// Who speaks in a choreographed scene.
#[derive(Clone, Copy, Debug, Default)]
pub struct SceneActor {
    pub entity: i32,
    pub pos: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioStats {
    pub voices: usize,
    pub playing: usize,
    pub pending: usize,
    pub cache_bytes: usize,
    pub cached: usize,
    pub missing: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Pending,
    /// The backend's id.
    Playing(u32),
    Ended,
}

struct Sounding {
    id: u32,
    name: String,
    sha: String,
    entity: Option<i32>,
    channel: i32,
    looping: bool,
    group: SoundGroup,
    volume: f64,
    soundlevel: f64,
    rate: f64,
    pos: Option<Vec3>,
    spatial: bool,
    local: bool,
    caption: Option<String>,
    delay: f64,
    state: State,
    distance: f64,
    occluded: bool,
    next_occlusion: f64,
    requested_at: f64,
}

impl Sounding {
    fn slot(&self) -> ChannelSlot {
        ChannelSlot { entity: self.entity, channel: self.channel, looping: self.looping }
    }
}

type Actor = Box<dyn FnMut(&str) -> Option<SceneActor>>;

struct ActiveScene {
    id: u32,
    speak: Vec<SceneSpeakEvent>,
    next: usize,
    start: f64,
    actor: Actor,
}

pub struct AudioOptions {
    pub game: String,
    pub mobile: bool,
    /// Default: the budget's.
    pub max_voices: Option<usize>,
    /// Default: the game's.
    pub falloff: Option<FalloffProfile>,
    /// Initial group volumes in [`VOLUME_GROUPS`]' order.
    pub volumes: [f64; 5],
    /// In [0, 1).
    pub random: Box<dyn FnMut() -> f64>,
}

impl AudioOptions {
    pub fn new(game: &str, random: impl FnMut() -> f64 + 'static) -> Self {
        AudioOptions {
            game: game.to_owned(),
            mobile: false,
            max_voices: None,
            falloff: None,
            volumes: [1.0; 5],
            random: Box::new(random),
        }
    }
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn distance(a: Vec3, b: Vec3) -> f64 {
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn is_raw_path(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    [".wav", ".mp3", ".ogg"].iter().any(|e| lower.ends_with(e))
}

fn sha_of(file: &str) -> &str {
    file.strip_suffix(".mp3").unwrap_or(file)
}

struct Resolved {
    sha: String,
    entry: Option<SoundEntry>,
    key: String,
    path: Option<String>,
}

pub struct AudioEngine<B: AudioBackend> {
    pub backend: B,
    game: String,
    max_voices: usize,
    falloff: FalloffProfile,
    random: Box<dyn FnMut() -> f64>,
    entity_position: Option<Box<dyn Fn(i32) -> Option<Vec3>>>,
    occlusion: Option<Box<dyn FnMut(Vec3, Vec3) -> bool>>,
    index: Option<SoundIndex>,
    /// Lowercase entry name → its name.
    entries_lower: HashMap<String, String>,
    path_of_sha: HashMap<String, String>,
    captions: HashMap<String, Caption>,
    scenes: Scenes,
    soundscape: SoundscapePlayer,
    selection: SoundscapeSelection,
    volumes: [f64; 5],
    voices: Vec<Sounding>,
    next_id: u32,
    listener_pos: Vec3,
    listener_forward: Vec3,
    listener_right: Vec3,
    listener_up: Vec3,
    local_entity: Option<i32>,
    captions_wanted: bool,
    caption_queue: Vec<CaptionEvent>,
    caption_shown: HashMap<String, f64>,
    active_scenes: Vec<ActiveScene>,
    next_scene: u32,
    missing: HashSet<String>,
    ended_scratch: Vec<u32>,
}

impl<B: AudioBackend> AudioEngine<B> {
    pub fn new(mut backend: B, options: AudioOptions) -> Self {
        let budget = if options.mobile { MOBILE_BUDGET } else { DESKTOP_BUDGET };
        let volumes = options.volumes.map(clamp01);
        for (group, volume) in VOLUME_GROUPS.iter().zip(volumes) {
            backend.set_volume(*group, volume);
        }
        AudioEngine {
            backend,
            max_voices: options.max_voices.unwrap_or(budget.max_voices),
            falloff: options.falloff.unwrap_or_else(|| falloff_profile_for(&options.game)),
            game: options.game,
            random: options.random,
            entity_position: None,
            occlusion: None,
            index: None,
            entries_lower: HashMap::new(),
            path_of_sha: HashMap::new(),
            captions: HashMap::new(),
            scenes: Scenes::new(),
            soundscape: SoundscapePlayer::default(),
            selection: SoundscapeSelection::default(),
            volumes,
            voices: Vec::new(),
            next_id: 1,
            listener_pos: Vec3::ZERO,
            listener_forward: Vec3::new(1.0, 0.0, 0.0),
            listener_right: Vec3::new(0.0, -1.0, 0.0),
            listener_up: Vec3::new(0.0, 0.0, 1.0),
            local_entity: None,
            captions_wanted: false,
            caption_queue: Vec::new(),
            caption_shown: HashMap::new(),
            active_scenes: Vec::new(),
            next_scene: 1,
            missing: HashSet::new(),
            ended_scratch: Vec::new(),
        }
    }

    pub fn game(&self) -> &str {
        &self.game
    }

    pub fn loaded(&self) -> bool {
        self.index.is_some()
    }

    /// An entity's current (interpolated) position, or `None` when unknown.
    pub fn set_entity_position(&mut self, f: impl Fn(i32) -> Option<Vec3> + 'static) {
        self.entity_position = Some(Box::new(f));
    }

    /// True when the line between two points is blocked by the world.
    pub fn set_occlusion(&mut self, f: impl FnMut(Vec3, Vec3) -> bool + 'static) {
        self.occlusion = Some(Box::new(f));
    }

    pub fn set_index(&mut self, index: SoundIndex) {
        self.entries_lower = index.entries.keys().map(|k| (k.to_lowercase(), k.clone())).collect();
        self.path_of_sha.clear();
        for (path, file) in &index.files {
            self.path_of_sha.entry(sha_of(file).to_owned()).or_insert_with(|| path.clone());
        }
        self.index = Some(index);
    }

    pub fn set_captions(&mut self, captions: HashMap<String, Caption>) {
        self.captions = captions;
    }

    pub fn set_scenes(&mut self, scenes: Scenes) {
        self.scenes = scenes;
    }

    pub fn set_soundscapes(&mut self, defs: Soundscapes) {
        self.soundscape.defs = defs;
    }

    /// Set a group's volume (0..1): the user's settings.
    pub fn set_volume(&mut self, group: VolumeGroup, volume: f64) {
        self.volumes[group as usize] = clamp01(volume);
        self.backend.set_volume(group, self.volumes[group as usize]);
    }

    pub fn volume(&self, group: VolumeGroup) -> f64 {
        self.volumes[group as usize]
    }

    /// The entity whose sounds are the listener's own (not spatialised).
    pub fn set_local_entity(&mut self, entity: Option<i32>) {
        self.local_entity = entity;
    }

    /// The camera: eye position and angles.
    pub fn set_listener(&mut self, pos: Vec3, angles: QAngle) {
        let basis = angle_vectors(angles);
        self.set_listener_vectors(pos, basis.forward, basis.up, Some(basis.right));
    }

    /// The camera from vectors (Source space).
    pub fn set_listener_vectors(&mut self, pos: Vec3, forward: Vec3, up: Vec3, right: Option<Vec3>) {
        self.listener_pos = pos;
        self.listener_forward = forward;
        self.listener_up = up;
        self.listener_right = right.unwrap_or_else(|| forward.cross(up));
        self.backend.set_listener(Listener {
            position: to_audio_space(pos),
            forward: Vec3::new(forward.y, forward.z, forward.x),
            up: Vec3::new(up.y, up.z, up.x),
        });
    }

    /// Position, forward and up, in Source space.
    pub fn listener(&self) -> (Vec3, Vec3, Vec3) {
        (self.listener_pos, self.listener_forward, self.listener_up)
    }

    // ------------------------------------------------------------------------------- playback

    fn draw(&mut self, [a, b]: Interval) -> f64 {
        a + (b - a) * (self.random)()
    }

    fn resolve(&mut self, name: &str) -> Option<Resolved> {
        let index = self.index.as_ref()?;
        let hit = self.entries_lower.get(&name.trim().to_lowercase());
        if let Some((key, entry)) = hit.and_then(|key| index.entries.get_key_value(key))
            && !entry.waves.is_empty()
        {
            let count = entry.waves.len();
            let pick = (((self.random)() * count as f64).floor() as usize).min(count - 1);
            return Some(Resolved {
                sha: entry.waves[pick].clone(),
                entry: Some(entry.clone()),
                key: key.clone(),
                path: None,
            });
        }
        if is_raw_path(name) {
            let path = normalize_sound_path(name);
            if let Some(file) = index.files.get(&path) {
                return Some(Resolved {
                    sha: sha_of(file).to_owned(),
                    entry: None,
                    key: path.clone(),
                    path: Some(path),
                });
            }
        }
        self.missing.insert(name.to_owned());
        None
    }

    /// Play (or stop) a sound. `None` when nothing will play.
    pub fn emit(&mut self, ev: AudioEmit) -> Option<VoiceHandle> {
        self.reap();
        let entity = (ev.entity != 0).then_some(ev.entity);
        if ev.stop {
            self.stop_sound(entity, ev.channel.unwrap_or(CHAN_AUTO), Some(&ev.name));
            return None;
        }
        let resolved = self.resolve(&ev.name)?;
        let Resolved { sha, entry, key, path } = resolved;
        let entry = entry.as_ref();
        let channel = entry.map_or_else(|| ev.channel.unwrap_or(CHAN_AUTO), |e| e.channel);
        // The draws are made in the order the TypeScript makes them, and only when the event has no value.
        let volume = match ev.volume {
            Some(v) => v,
            None => entry.map_or(1.0, |e| self.draw(e.volume)),
        };
        let volume = clamp01(volume);
        let pitch = match ev.pitch {
            Some(p) => p,
            None => entry.map_or(100.0, |e| self.draw(e.pitch)),
        };
        let soundlevel = ev.soundlevel.unwrap_or_else(|| entry.map_or(SNDLVL_NORM, |e| e.soundlevel));
        let looping = ev
            .looping
            .unwrap_or_else(|| self.index.as_ref().is_some_and(|i| i.loops.contains_key(&format!("{sha}.mp3"))));
        let local = entity.is_some() && entity == self.local_entity;
        let mut pos = entity.and_then(|e| self.entity_position.as_ref().and_then(|f| f(e)));
        if pos.is_none() {
            pos = ev.pos;
        }
        let spatial = soundlevel > 0.0 && !local && pos.is_some();
        let path = path.or_else(|| self.path_of_sha.get(&sha).cloned());
        let group = ev.group.unwrap_or_else(|| sound_group_of(channel, path.as_deref()));
        let dist = match pos {
            Some(p) if spatial => distance(p, self.listener_pos),
            _ => 0.0,
        };
        let audibility = volume * if spatial { self.distance_gain(soundlevel, dist) } else { 1.0 };
        // Out of earshot: a one-shot is culled (a loop may come into range).
        if !looping && spatial && audibility <= 0.0 {
            return None;
        }

        // Channel rules: replace the entity's sound on the same channel.
        let slot = ChannelSlot { entity, channel, looping };
        for i in 0..self.voices.len() {
            if self.voices[i].state != State::Ended && replaces_on_channel(self.voices[i].slot(), slot) {
                self.end_voice(i);
            }
        }
        // Voice limit: steal the quietest, or drop this one.
        if !self.make_room(audibility, local) {
            return None;
        }

        let caption = match ev.caption {
            CaptionChoice::Off => None,
            CaptionChoice::Token(t) => Some(t),
            CaptionChoice::Name => Some(if entry.is_some() { key } else { ev.name.clone() }),
        };
        let id = self.next_id;
        self.next_id += 1;
        let load = self.backend.request(&sha);
        self.voices.push(Sounding {
            id,
            name: ev.name,
            sha,
            entity,
            channel,
            looping,
            group,
            volume,
            soundlevel,
            rate: js::max(0.01, pitch / 100.0),
            pos,
            spatial,
            local,
            caption: caption.map(|c| c.to_lowercase()).filter(|c| !c.is_empty()),
            delay: js::max(0.0, ev.delay),
            state: State::Pending,
            distance: dist,
            occluded: false,
            next_occlusion: 0.0,
            requested_at: self.backend.now(),
        });
        match load {
            Load::Ready { seconds } => self.start_voice(self.voices.len() - 1, seconds),
            Load::Missing => self.voices.last_mut().expect("just pushed").state = State::Ended,
            Load::Loading => {}
        }
        Some(VoiceHandle { id, looping })
    }

    /// Stops an entity's sounds on a channel (CHAN_AUTO and CHAN_REPLACE: any), or by name on any of its channels:
    /// a script entry plays on its script's channel whatever the emitter passed. With no entity, the positional
    /// sounds of that name.
    pub fn stop_sound(&mut self, entity: Option<i32>, channel: i32, name: Option<&str>) {
        let name = name.filter(|n| !n.is_empty()).map(str::to_lowercase);
        if entity.is_none() && name.is_none() {
            return;
        }
        for i in 0..self.voices.len() {
            let v = &self.voices[i];
            if v.state == State::Ended {
                continue;
            }
            let matches = match entity {
                None => v.entity.is_none(),
                Some(e) if name.is_some() => v.entity == Some(e),
                Some(e) => stop_matches(v.slot(), e, channel),
            };
            if matches && name.as_ref().is_none_or(|n| v.name.to_lowercase() == *n) {
                self.end_voice(i);
            }
        }
        self.prune();
    }

    /// Stops everything (soundscape and scenes included).
    pub fn stop_all(&mut self) {
        let mut scape = std::mem::take(&mut self.soundscape);
        scape.stop(self);
        self.soundscape = scape;
        self.active_scenes.clear();
        for i in 0..self.voices.len() {
            self.end_voice(i);
        }
        self.prune();
    }

    /// Footstep (PlayStepSound) on a surface ("concrete", "metalgrate"…).
    pub fn footstep(
        &mut self,
        surface: &str,
        foot: Foot,
        entity: i32,
        pos: Option<Vec3>,
        volume: Option<f64>,
    ) -> Option<VoiceHandle> {
        let fallback = surface_sounds("default")?;
        let s = surface_sounds(&surface.to_lowercase()).unwrap_or(fallback);
        let pick = |s: &super::sounds::SurfaceSounds| match foot {
            Foot::Left => s.step_left,
            Foot::Right => s.step_right,
        };
        // Resolving to see whether it exists draws from the stream, as the TypeScript does.
        let name = match pick(s) {
            Some(n) if self.resolve(n).is_some() => Some(n),
            _ => pick(fallback),
        }?;
        self.emit(AudioEmit { entity, pos, volume, channel: Some(CHAN_BODY), ..AudioEmit::new(name) })
    }

    /// Whether the voice is pending or playing.
    pub fn is_playing(&self, handle: VoiceHandle) -> bool {
        self.voices.iter().any(|v| v.id == handle.id && v.state != State::Ended)
    }

    pub fn stop_voice(&mut self, handle: VoiceHandle) {
        if let Some(i) = self.voices.iter().position(|v| v.id == handle.id) {
            self.end_voice(i);
            self.prune();
        }
    }

    pub fn set_voice_volume(&mut self, handle: VoiceHandle, volume: f64) {
        let Some(i) = self.voices.iter().position(|v| v.id == handle.id) else { return };
        self.voices[i].volume = clamp01(volume);
        if let State::Playing(id) = self.voices[i].state {
            let voice = self.voice_of(&self.voices[i]);
            self.backend.update(id, voice);
        }
    }

    // ------------------------------------------------------------------------------- scenes

    /// Plays a choreographed scene's speech. `actor` maps the scene's actor names to who speaks. Returns a number for
    /// [`AudioEngine::cancel_scene`], or `None` for a scene that is not known.
    pub fn play_scene(&mut self, file: &str, actor: impl FnMut(&str) -> Option<SceneActor> + 'static) -> Option<u32> {
        let speak = self.scenes.get(&scene_key(file))?.clone();
        let id = self.next_scene;
        self.next_scene += 1;
        let start = self.backend.now();
        self.active_scenes.push(ActiveScene { id, speak, next: 0, start, actor: Box::new(actor) });
        self.update_scenes();
        Some(id)
    }

    pub fn cancel_scene(&mut self, id: u32) {
        self.active_scenes.retain(|s| s.id != id);
    }

    fn update_scenes(&mut self) {
        if self.active_scenes.is_empty() {
            return;
        }
        let now = self.backend.now();
        let mut scenes = std::mem::take(&mut self.active_scenes);
        for s in &mut scenes {
            while s.next < s.speak.len() && now - s.start >= s.speak[s.next].start {
                let e = &s.speak[s.next];
                s.next += 1;
                let who = (s.actor)(&e.actor).unwrap_or_default();
                let caption = match e.cc_type {
                    Some(1 | 2) => CaptionChoice::Off,
                    _ => CaptionChoice::Token(e.cc.clone().unwrap_or_else(|| e.sound.clone())),
                };
                self.emit(AudioEmit {
                    entity: who.entity,
                    pos: who.pos,
                    channel: Some(CHAN_VOICE),
                    caption,
                    ..AudioEmit::new(&e.sound)
                });
            }
        }
        scenes.retain(|s| s.next < s.speak.len());
        self.active_scenes = scenes;
    }

    // ------------------------------------------------------------------------------- soundscapes

    /// Plays a soundscape (`None` stops it); `positions` are its env_soundscape's targets.
    pub fn set_soundscape(&mut self, name: Option<&str>, positions: &[Option<Vec3>]) {
        if name == self.soundscape.current() {
            return;
        }
        let mut scape = std::mem::take(&mut self.soundscape);
        scape.start(self, name, positions);
        self.soundscape = scape;
    }

    pub fn current_soundscape(&self) -> Option<&str> {
        self.soundscape.current()
    }

    /// Loops alive and random-sound rules active.
    pub fn soundscape_stats(&self) -> (usize, usize) {
        self.soundscape.stats()
    }

    /// Picks the player's soundscape from the map's env_soundscapes (the server's rule) and plays it. `visible` is a
    /// trace from the env_soundscape to the listener.
    pub fn update_soundscape(&mut self, envs: &[SoundscapeEntity], visible: &mut dyn FnMut(Vec3, Vec3) -> bool) {
        let before = self.selection.current.as_ref().map(|e| e.id);
        let env = select_soundscape(envs, self.listener_pos, &mut self.selection, visible).cloned();
        let Some(env) = env else { return };
        if Some(env.id) != before || self.soundscape.current() != Some(env.soundscape.as_str()) {
            let mut scape = std::mem::take(&mut self.soundscape);
            scape.start(self, Some(&env.soundscape), &env.positions);
            self.soundscape = scape;
        }
    }

    // ------------------------------------------------------------------------------- captions

    /// Captions are made only once someone wants them (HL2 and Portal subtitles).
    pub fn want_captions(&mut self, wanted: bool) {
        self.captions_wanted = wanted;
    }

    /// The captions of the sounds that started since the last call.
    pub fn drain_captions(&mut self) -> Vec<CaptionEvent> {
        std::mem::take(&mut self.caption_queue)
    }

    fn caption(&mut self, i: usize, seconds: f64) {
        if !self.captions_wanted {
            return;
        }
        let v = &self.voices[i];
        let Some(token) = v.caption.as_ref() else { return };
        let Some(c) = self.captions.get(token) else { return };
        if v.spatial && self.distance_gain(v.soundlevel, v.distance) < CAPTION_MIN_GAIN {
            return;
        }
        let now = self.backend.now();
        if let Some(wait) = c.norepeat.filter(|&n| n != 0.0)
            && self.caption_shown.get(token).is_some_and(|&last| now - last < wait)
        {
            return;
        }
        self.caption_shown.insert(token.clone(), now);
        self.caption_queue.push(CaptionEvent {
            token: token.clone(),
            text: c.text.clone(),
            color: c.color.clone(),
            sfx: c.sfx,
            duration: caption_duration(c, if v.looping { 0.0 } else { seconds }),
            delay: v.delay + c.delay.unwrap_or(0.0),
        });
    }

    // ------------------------------------------------------------------------------- frame

    /// Per frame: loaded files start; follow entities, distance and occlusion, ducking, soundscape, scenes.
    pub fn update(&mut self) {
        self.reap();
        self.start_loaded();
        let now = self.backend.now();
        let mut traces = 0;
        let mut speaking = false;
        for i in 0..self.voices.len() {
            if self.voices[i].state == State::Ended {
                continue;
            }
            let v = &mut self.voices[i];
            if let Some(p) = v.entity.and_then(|e| self.entity_position.as_ref().and_then(|f| f(e))) {
                v.pos = Some(p);
            }
            if v.spatial
                && let Some(pos) = v.pos
            {
                v.distance = distance(pos, self.listener_pos);
                if let Some(occlusion) = self.occlusion.as_mut()
                    && now >= v.next_occlusion
                    && traces < OCCLUSION_TRACES_PER_UPDATE
                {
                    traces += 1;
                    v.next_occlusion = now + OCCLUSION_INTERVAL;
                    v.occluded = occlusion(self.listener_pos, pos);
                }
            }
            if let State::Playing(id) = v.state {
                speaking |= v.group == SoundGroup::Voice;
                let voice = self.voice_of(&self.voices[i]);
                self.backend.update(id, voice);
            }
        }
        self.backend.duck(if speaking { VOICE_DUCK_GAIN } else { 1.0 });
        let mut scape = std::mem::take(&mut self.soundscape);
        scape.update(self, now);
        self.soundscape = scape;
        self.update_scenes();
        self.prune();
    }

    pub fn stats(&self) -> AudioStats {
        let playing = self.voices.iter().filter(|v| matches!(v.state, State::Playing(_))).count();
        let pending = self.voices.iter().filter(|v| v.state == State::Pending).count();
        let (cache_bytes, cached) = self.backend.cache_use();
        AudioStats { voices: playing + pending, playing, pending, cache_bytes, cached, missing: self.missing.len() }
    }

    // ------------------------------------------------------------------------------- internals

    /// The distance gain (0..1) of a sound of `soundlevel` dB `dist` units away, under the profile.
    pub fn distance_gain(&self, soundlevel: f64, dist: f64) -> f64 {
        profile_distance_gain(self.falloff, soundlevel, dist)
    }

    fn audibility(&self, v: &Sounding) -> f64 {
        let d = if v.spatial { self.distance_gain(v.soundlevel, v.distance) } else { 1.0 };
        v.volume * d * if v.occluded { OCCLUSION_GAIN } else { 1.0 }
    }

    /// Makes room for one more voice; false when the new one should be dropped.
    fn make_room(&mut self, audibility: f64, local: bool) -> bool {
        if self.voices.iter().filter(|v| v.state != State::Ended).count() < self.max_voices {
            return true;
        }
        let mut victim = None;
        let mut quietest = f64::INFINITY;
        for (i, v) in self.voices.iter().enumerate() {
            // Never take the local player's sounds for someone else's.
            if v.state == State::Ended || (v.local && !local) {
                continue;
            }
            let a = self.audibility(v);
            if a < quietest {
                quietest = a;
                victim = Some(i);
            }
        }
        let Some(victim) = victim.filter(|_| quietest <= audibility) else { return false };
        self.end_voice(victim);
        self.prune();
        true
    }

    fn voice_of(&self, v: &Sounding) -> Voice {
        let loop_region = self.index.as_ref().and_then(|i| i.loops.get(&format!("{}.mp3", v.sha)).copied());
        Voice {
            gain: self.audibility(v),
            position: v.pos.filter(|_| v.spatial).map(to_audio_space),
            lowpass: if v.occluded { OCCLUSION_LOWPASS_HZ } else { OPEN_LOWPASS_HZ },
            rate: v.rate,
            looped: v.looping,
            loop_region: loop_region.filter(|_| v.looping),
            delay: v.delay,
            group: v.group,
        }
    }

    fn start_voice(&mut self, i: usize, seconds: f64) {
        let voice = self.voice_of(&self.voices[i]);
        match self.backend.play(&self.voices[i].sha, voice) {
            Some(id) => {
                self.voices[i].state = State::Playing(id);
                self.caption(i, seconds / self.voices[i].rate);
            }
            None => self.voices[i].state = State::Ended,
        }
    }

    /// Starts the pending voices whose files have arrived.
    fn start_loaded(&mut self) {
        for i in 0..self.voices.len() {
            if self.voices[i].state != State::Pending {
                continue;
            }
            match self.backend.poll(&self.voices[i].sha) {
                Load::Loading => {}
                Load::Missing => self.voices[i].state = State::Ended,
                Load::Ready { seconds } => {
                    let v = &self.voices[i];
                    let late = self.backend.now() - v.requested_at;
                    if !v.looping && v.group != SoundGroup::Voice && late > MAX_START_LATENCY {
                        self.voices[i].state = State::Ended;
                    } else {
                        self.start_voice(i, seconds);
                    }
                }
            }
        }
        self.prune();
    }

    /// Forgets the voices that ended by themselves. [`AudioEngine::emit`] and [`AudioEngine::update`] do it first.
    pub fn reap(&mut self) {
        let mut ended = std::mem::take(&mut self.ended_scratch);
        self.backend.ended(&mut ended);
        for id in ended.drain(..) {
            if let Some(v) = self.voices.iter_mut().find(|v| v.state == State::Playing(id)) {
                v.state = State::Ended;
            }
        }
        self.ended_scratch = ended;
        self.prune();
    }

    fn end_voice(&mut self, i: usize) {
        if let State::Playing(id) = self.voices[i].state {
            self.backend.stop(id);
        }
        self.voices[i].state = State::Ended;
    }

    /// Ended voices go. Callers that walk the list by index prune after the walk.
    fn prune(&mut self) {
        self.voices.retain(|v| v.state != State::Ended);
    }
}

impl<B: AudioBackend> SoundscapeHost for AudioEngine<B> {
    fn start_loop(&mut self, wave: &str, volume: f64, pitch: f64, soundlevel: f64, pos: Option<Vec3>) -> Option<u32> {
        self.emit(AudioEmit {
            volume: Some(volume),
            pitch: Some(pitch),
            soundlevel: Some(soundlevel),
            pos,
            channel: Some(CHAN_STATIC),
            looping: Some(true),
            caption: CaptionChoice::Off,
            ..AudioEmit::new(wave)
        })
        .map(|h| h.id)
    }

    fn set_loop_volume(&mut self, id: u32, volume: f64) {
        self.set_voice_volume(VoiceHandle { id, looping: true }, volume);
    }

    fn stop_loop(&mut self, id: u32) {
        self.stop_voice(VoiceHandle { id, looping: true });
    }

    fn play_once(&mut self, wave: &str, volume: f64, pitch: f64, soundlevel: f64, pos: Option<Vec3>) {
        self.emit(AudioEmit {
            volume: Some(volume),
            pitch: Some(pitch),
            soundlevel: Some(soundlevel),
            pos,
            channel: Some(CHAN_STATIC),
            ..AudioEmit::new(wave)
        });
    }

    fn listener(&self) -> (Vec3, Vec3, Vec3) {
        (self.listener_pos, self.listener_forward, self.listener_right)
    }

    fn random(&mut self) -> f64 {
        (self.random)()
    }
}

impl<B: AudioBackend> LoopSoundHost for AudioEngine<B> {
    fn emit(&mut self, ev: AudioEmit) -> Option<VoiceHandle> {
        AudioEngine::emit(self, ev)
    }

    fn playing(&self, handle: VoiceHandle) -> bool {
        self.is_playing(handle)
    }

    fn stop(&mut self, handle: VoiceHandle) {
        self.stop_voice(handle);
    }
}
