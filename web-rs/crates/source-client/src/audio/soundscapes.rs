//! Soundscapes (audio/soundscapes.ts; SDK c_soundscape.cpp and soundscape.cpp): parsing the script, the server's
//! choice of the player's env_soundscape, and the client's playback with its 3-second crossfade.

use source_formats::keyvalues::{KvNode, KvParseOptions, parse_key_values};
use source_sim::Vec3;
use source_sim::math::js;

use super::attenuation::{SNDLVL_NORM, attn_to_sndlvl};

/// [min, max]; one value is drawn uniformly per use.
pub type Interval = [f64; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoopingRule {
    /// `sound/…` path (lowercase) or a script entry name.
    pub wave: String,
    pub volume: Option<Interval>,
    pub pitch: Option<Interval>,
    pub soundlevel: Option<Interval>,
    pub position: Option<i32>,
}

/// Where a random sound comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomPosition {
    Random,
    Target(i32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RandomRule {
    pub waves: Vec<String>,
    pub time: Option<Interval>,
    pub volume: Option<Interval>,
    pub pitch: Option<Interval>,
    pub soundlevel: Option<Interval>,
    pub position: Option<RandomPosition>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubSoundscapeRule {
    pub name: String,
    pub volume: Option<Interval>,
    pub position: Option<i32>,
    pub position_override: Option<i32>,
    pub ambient_position_override: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SoundscapeRule {
    Looping(LoopingRule),
    Random(RandomRule),
    Soundscape(SubSoundscapeRule),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundscapeDef {
    /// Room type for the DSP (not mixed in the browser).
    pub dsp: Option<i32>,
    pub rules: Vec<SoundscapeRule>,
}

/// Soundscapes by name, in file order.
pub type Soundscapes = Vec<(String, SoundscapeDef)>;

/// soundscape_fadetime, seconds.
pub const SOUNDSCAPE_FADE_TIME: f64 = 3.0;
/// DEFAULT_SOUND_RADIUS: where `position "random"` sounds are placed.
pub const SOUNDSCAPE_RANDOM_RADIUS: f64 = 36.0;
const MAX_RECURSION: u32 = 8;

// ------------------------------------------------------------------------------------- parsing

/// The numbers in a value, as the TypeScript's pattern finds them (`-?\d+(\.\d+)?|-?\.\d+`).
fn numbers(value: &str) -> Vec<f64> {
    let b = value.as_bytes();
    let digits = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let body = if b[i] == b'-' { i + 1 } else { i };
        let mut end = digits(body);
        let whole = end > body;
        if end < b.len() && b[end] == b'.' && digits(end + 1) > end + 1 {
            end = digits(end + 1);
        } else if !whole {
            i += 1;
            continue;
        }
        out.push(value[start..end].parse().unwrap_or(0.0));
        i = end;
    }
    out
}

fn interval(value: &str) -> Interval {
    match numbers(value)[..] {
        [] => [0.0, 0.0],
        [a] => [a, a],
        [a, b, ..] => [a, b],
    }
}

fn soundlevel_interval(value: &str) -> Interval {
    let v = value.trim().to_lowercase();
    if !v.starts_with("sndlvl_") {
        return interval(&v);
    }
    let db = v[7..]
        .strip_suffix("db")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<f64>().ok());
    let level = db.unwrap_or(match v.as_str() {
        "sndlvl_none" => 0.0,
        "sndlvl_idle" => 60.0,
        "sndlvl_talking" => 80.0,
        "sndlvl_static" => 66.0,
        "sndlvl_gunfire" => 140.0,
        _ => SNDLVL_NORM,
    });
    [level, level]
}

fn attn_interval(value: &str) -> Interval {
    let [a, b] = interval(value);
    [attn_to_sndlvl(a), attn_to_sndlvl(b)]
}

const PREFIX_CHARS: &str = "*#@><^)}$!?&~`+%";

/// A raw path without its Source sound characters, with forward slashes, lowercase, under `sound/`.
fn sound_file(w: &str) -> String {
    let mut path = String::new();
    for c in w.chars() {
        let c = if c == '\\' { '/' } else { c };
        if !(c == '/' && path.ends_with('/')) {
            path.push(c);
        }
    }
    path.strip_prefix('/').unwrap_or(&path).to_lowercase()
}

/// A raw sound path as the index keys it: `sound/` + lowercase forward-slash path.
pub fn normalize_sound_path(name: &str) -> String {
    let p = sound_file(name.trim().trim_start_matches(|c| PREFIX_CHARS.contains(c)));
    if p.starts_with("sound/") { p } else { format!("sound/{p}") }
}

/// A wave as the exporter keys it: a file under `sound/`, or a script entry's name.
pub fn soundscape_wave(value: &str) -> String {
    let w = value.trim().trim_start_matches(|c| PREFIX_CHARS.contains(c));
    let lower = w.to_ascii_lowercase();
    if lower.ends_with(".wav") || lower.ends_with(".mp3") { format!("sound/{}", sound_file(w)) } else { w.to_owned() }
}

fn leaf(n: &KvNode) -> &str {
    n.value.as_deref().unwrap_or("")
}

fn index_of(n: &KvNode) -> i32 {
    interval(leaf(n))[0] as i32
}

fn parse_rule(node: &KvNode) -> Option<SoundscapeRule> {
    match node.key.to_lowercase().as_str() {
        "playlooping" => {
            let mut r = LoopingRule::default();
            for c in &node.children {
                match c.key.to_lowercase().as_str() {
                    "volume" => r.volume = Some(interval(leaf(c))),
                    "pitch" => r.pitch = Some(interval(leaf(c))),
                    "wave" => r.wave = soundscape_wave(leaf(c)),
                    "position" => r.position = Some(index_of(c)),
                    "attenuation" => r.soundlevel = Some(attn_interval(leaf(c))),
                    "soundlevel" => r.soundlevel = Some(soundlevel_interval(leaf(c))),
                    _ => {}
                }
            }
            Some(SoundscapeRule::Looping(r))
        }
        "playrandom" => {
            let mut r = RandomRule::default();
            for c in &node.children {
                match c.key.to_lowercase().as_str() {
                    "volume" => r.volume = Some(interval(leaf(c))),
                    "pitch" => r.pitch = Some(interval(leaf(c))),
                    "time" => r.time = Some(interval(leaf(c))),
                    "rndwave" => {
                        r.waves =
                            c.children.iter().filter(|w| w.value.is_some()).map(|w| soundscape_wave(leaf(w))).collect();
                    }
                    "position" => {
                        r.position = Some(if leaf(c).trim().eq_ignore_ascii_case("random") {
                            RandomPosition::Random
                        } else {
                            RandomPosition::Target(index_of(c))
                        });
                    }
                    "attenuation" => r.soundlevel = Some(attn_interval(leaf(c))),
                    "soundlevel" => r.soundlevel = Some(soundlevel_interval(leaf(c))),
                    _ => {}
                }
            }
            Some(SoundscapeRule::Random(r))
        }
        "playsoundscape" => {
            let mut r = SubSoundscapeRule::default();
            for c in &node.children {
                match c.key.to_lowercase().as_str() {
                    "name" => r.name = leaf(c).to_owned(),
                    "volume" => r.volume = Some(interval(leaf(c))),
                    "position" => r.position = Some(index_of(c)),
                    "positionoverride" => r.position_override = Some(index_of(c)),
                    "ambientpositionoverride" => r.ambient_position_override = Some(index_of(c)),
                    _ => {}
                }
            }
            Some(SoundscapeRule::Soundscape(r))
        }
        _ => None,
    }
}

/// A soundscapes_*.txt file to its soundscapes, in file order (the first of a name wins).
pub fn parse_soundscapes(text: &str) -> Soundscapes {
    let mut out: Soundscapes = Vec::new();
    for node in &parse_key_values(text, &KvParseOptions::default()).root.children {
        if node.value.is_some() || out.iter().any(|(n, _)| n.to_lowercase() == node.key.to_lowercase()) {
            continue;
        }
        let mut def = SoundscapeDef::default();
        for c in &node.children {
            if c.key.eq_ignore_ascii_case("dsp") && c.value.is_some() {
                def.dsp = Some(index_of(c));
            } else if c.value.is_none()
                && let Some(r) = parse_rule(c)
            {
                def.rules.push(r);
            }
        }
        out.push((node.key.clone(), def));
    }
    out
}

/// Case-insensitive lookup (FindSoundscapeByName).
pub fn find_soundscape<'a>(all: &'a Soundscapes, name: &str) -> Option<&'a SoundscapeDef> {
    let lower = name.to_lowercase();
    all.iter().find(|(n, _)| n == name).or_else(|| all.iter().find(|(n, _)| n.to_lowercase() == lower)).map(|(_, d)| d)
}

// ----------------------------------------------------------------------------------- selection

/// An env_soundscape as the selection needs it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundscapeEntity {
    /// Stable id (entity index).
    pub id: i32,
    pub soundscape: String,
    pub origin: Vec3,
    /// -1 is everywhere.
    pub radius: f64,
    pub disabled: bool,
    /// `position0`…`position7` targets' origins.
    pub positions: Vec<Option<Vec3>>,
}

/// The server's per-player selection state.
#[derive(Clone, Debug, Default)]
pub struct SoundscapeSelection {
    pub current: Option<SoundscapeEntity>,
}

fn dist(a: Vec3, b: Vec3) -> f64 {
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// CEnvSoundscape::UpdateForPlayer over every env_soundscape: the current one stays while it is in range and visible;
/// another takes over when it is in range, visible and either the current one is not or it is closer.
pub fn select_soundscape<'a>(
    envs: &[SoundscapeEntity],
    ear: Vec3,
    state: &'a mut SoundscapeSelection,
    visible: &mut dyn FnMut(Vec3, Vec3) -> bool,
) -> Option<&'a SoundscapeEntity> {
    // The TypeScript holds the caller's object, so changes to it show: take it afresh by id.
    let mut current = state.current.as_ref().and_then(|c| envs.iter().find(|e| e.id == c.id));
    let mut current_distance = 0.0;
    let mut in_range = false;
    current = current.filter(|c| !c.disabled);
    if let Some(c) = current {
        current_distance = dist(c.origin, ear);
        in_range = (c.radius == -1.0 || c.radius > current_distance) && visible(c.origin, ear);
    }
    for env in envs {
        if env.disabled || current.is_some_and(|c| c.id == env.id) {
            continue;
        }
        let range = dist(env.origin, ear);
        if (!in_range || range < current_distance)
            && (env.radius == -1.0 || env.radius > range)
            && visible(env.origin, ear)
        {
            current = Some(env);
            current_distance = range;
            in_range = true;
        }
    }
    state.current = current.cloned();
    state.current.as_ref()
}

// ------------------------------------------------------------------------------------ playback

/// What plays a soundscape.
pub trait SoundscapeHost {
    /// Starts a loop; no `pos` is ambient.
    fn start_loop(&mut self, wave: &str, volume: f64, pitch: f64, soundlevel: f64, pos: Option<Vec3>) -> Option<u32>;
    fn set_loop_volume(&mut self, id: u32, volume: f64);
    fn stop_loop(&mut self, id: u32);
    /// Plays one random sound; no `pos` is ambient.
    fn play_once(&mut self, wave: &str, volume: f64, pitch: f64, soundlevel: f64, pos: Option<Vec3>);
    /// Listener origin, forward and right.
    fn listener(&self) -> (Vec3, Vec3, Vec3);
    /// In [0, 1).
    fn random(&mut self) -> f64;
}

fn draw(host: &mut dyn SoundscapeHost, [a, b]: Interval) -> f64 {
    a + (b - a) * host.random()
}

struct ActiveLoop {
    wave: String,
    pitch: f64,
    ambient: bool,
    pos: Option<Vec3>,
    current: f64,
    target: f64,
    generation: u64,
    handle: Option<u32>,
}

struct ActiveRandom {
    rule: RandomRule,
    master: f64,
    ambient: bool,
    random: bool,
    pos: Option<Vec3>,
    next: f64,
}

#[derive(Clone, Copy)]
struct SubParams {
    master: f64,
    start: i32,
    depth: u32,
    position_override: i32,
    ambient_position_override: i32,
}

impl SubParams {
    fn resolve(&self, index: Option<i32>) -> i32 {
        let i = index.map_or(-1, |i| self.start.saturating_add(i));
        if i < 0 {
            self.ambient_position_override
        } else if self.position_override >= 0 {
            self.position_override
        } else {
            i
        }
    }
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a.x - b.x).abs() <= 0.1 && (a.y - b.y).abs() <= 0.1 && (a.z - b.z).abs() <= 0.1
}

fn target(positions: &[Option<Vec3>], index: i32) -> Option<Vec3> {
    usize::try_from(index).ok().and_then(|i| positions.get(i).copied().flatten())
}

pub struct SoundscapePlayer {
    pub defs: Soundscapes,
    pub fade_time: f64,
    loops: Vec<ActiveLoop>,
    randoms: Vec<ActiveRandom>,
    generation: u64,
    name: Option<String>,
    time: f64,
}

impl Default for SoundscapePlayer {
    fn default() -> Self {
        SoundscapePlayer {
            defs: Vec::new(),
            fade_time: SOUNDSCAPE_FADE_TIME,
            loops: Vec::new(),
            randoms: Vec::new(),
            generation: 0,
            name: None,
            time: 0.0,
        }
    }
}

impl SoundscapePlayer {
    /// The soundscape playing (or fading in).
    pub fn current(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Loops alive (fading included) and random-sound rules active.
    pub fn stats(&self) -> (usize, usize) {
        (self.loops.len(), self.randoms.len())
    }

    /// StartNewSoundscape: crossfades to `name` (`None` stops everything at once).
    pub fn start(&mut self, host: &mut dyn SoundscapeHost, name: Option<&str>, positions: &[Option<Vec3>]) {
        let def = name.and_then(|n| find_soundscape(&self.defs, n)).cloned();
        for l in &mut self.loops {
            l.target = 0.0;
            if def.is_none() {
                l.current = 0.0;
            }
        }
        self.generation += 1;
        self.randoms.clear();
        self.name = def.as_ref().and(name).map(str::to_owned);
        if let Some(def) = def {
            let p = SubParams { master: 1.0, start: 0, depth: 0, position_override: -1, ambient_position_override: -1 };
            self.start_sub(host, &def, positions, p);
        }
        self.apply_volumes(host);
    }

    /// Advances to `time` (seconds, monotonic): fades loops, plays due random sounds.
    pub fn update(&mut self, host: &mut dyn SoundscapeHost, time: f64) {
        let dt = js::max(0.0, time - self.time);
        self.time = time;
        let step = if self.fade_time > 0.0 { dt / self.fade_time } else { 1.0 };
        for l in &mut self.loops {
            if l.current < l.target {
                l.current = js::min(l.target, l.current + step);
            } else if l.current > l.target {
                l.current = js::max(l.target, l.current - step);
            }
        }
        self.apply_volumes(host);
        for r in &mut self.randoms {
            if time < r.next {
                continue;
            }
            play_random(host, r);
            r.next = time + draw(host, r.rule.time.unwrap_or_default());
        }
    }

    pub fn stop(&mut self, host: &mut dyn SoundscapeHost) {
        self.start(host, None, &[]);
    }

    fn start_sub(
        &mut self,
        host: &mut dyn SoundscapeHost,
        def: &SoundscapeDef,
        positions: &[Option<Vec3>],
        p: SubParams,
    ) {
        for rule in &def.rules {
            match rule {
                SoundscapeRule::Looping(r) => self.add_looping(host, r, positions, p),
                SoundscapeRule::Random(r) => self.add_random(host, r, positions, p),
                SoundscapeRule::Soundscape(r) => self.add_sub(host, r, positions, p),
            }
        }
    }

    fn add_looping(
        &mut self,
        host: &mut dyn SoundscapeHost,
        rule: &LoopingRule,
        positions: &[Option<Vec3>],
        p: SubParams,
    ) {
        let volume = p.master * rule.volume.map_or(0.0, |v| draw(host, v));
        let pitch = rule.pitch.map_or(100.0, |v| draw(host, v));
        let soundlevel = rule.soundlevel.map_or(SNDLVL_NORM, |v| draw(host, v));
        if volume == 0.0 || volume.is_nan() || rule.wave.is_empty() {
            return;
        }
        let index = p.resolve(rule.position);
        let mut pos = None;
        if index >= 0 {
            pos = target(positions, index);
            if pos.is_none() {
                return; // the position is not available: suppressed
            }
        }
        let ambient = pos.is_none();
        let pitch = js::round(pitch);
        // A loop of the previous soundscape with the same wave, pitch and place carries on.
        let generation = self.generation;
        let wave = rule.wave.to_lowercase();
        let found = self.loops.iter().position(|l| {
            l.generation != generation
                && l.pitch == pitch
                && l.wave.to_lowercase() == wave
                && l.ambient == ambient
                && (ambient || l.pos.zip(pos).is_some_and(|(a, b)| near(a, b)))
        });
        let slot = found.unwrap_or_else(|| {
            let handle = host.start_loop(&rule.wave, 0.0, pitch, if ambient { 0.0 } else { soundlevel }, pos);
            self.loops.push(ActiveLoop {
                wave: rule.wave.clone(),
                pitch,
                ambient,
                pos,
                current: 0.0,
                target: 0.0,
                generation,
                handle,
            });
            self.loops.len() - 1
        });
        self.loops[slot].target = volume;
        self.loops[slot].generation = generation;
    }

    fn add_random(
        &mut self,
        host: &mut dyn SoundscapeHost,
        rule: &RandomRule,
        positions: &[Option<Vec3>],
        p: SubParams,
    ) {
        if rule.waves.is_empty() {
            return;
        }
        // `position "random"` reads as no index; a numeric one takes the sub-soundscape's override.
        let random = rule.position == Some(RandomPosition::Random);
        let index = p.resolve(match rule.position {
            Some(RandomPosition::Target(i)) => Some(i),
            _ => None,
        });
        let mut pos = None;
        if index >= 0 && !random {
            pos = target(positions, index);
            if pos.is_none() {
                return;
            }
        }
        let next = self.time + 0.5 * draw(host, rule.time.unwrap_or_default());
        let ambient = !random && pos.is_none();
        self.randoms.push(ActiveRandom { rule: rule.clone(), master: p.master, ambient, random, pos, next });
    }

    fn add_sub(
        &mut self,
        host: &mut dyn SoundscapeHost,
        rule: &SubSoundscapeRule,
        positions: &[Option<Vec3>],
        p: SubParams,
    ) {
        if p.depth + 1 > MAX_RECURSION {
            return;
        }
        let Some(def) = find_soundscape(&self.defs, &rule.name).cloned() else { return };
        let mut sub = SubParams { depth: p.depth + 1, ..p };
        if let Some(v) = rule.volume {
            sub.master = p.master * draw(host, v);
        }
        if let Some(i) = rule.position {
            sub.start = p.start.saturating_add(i);
        }
        if let Some(i) = rule.position_override
            && p.position_override < 0
        {
            sub.position_override = p.start.saturating_add(i);
            sub.ambient_position_override = p.start.saturating_add(i);
        }
        if let Some(i) = rule.ambient_position_override
            && p.ambient_position_override < 0
        {
            sub.ambient_position_override = p.start.saturating_add(i);
        }
        self.start_sub(host, &def, positions, sub);
    }

    /// Pushes the current volumes; a loop faded out completely is stopped.
    fn apply_volumes(&mut self, host: &mut dyn SoundscapeHost) {
        self.loops.retain(|l| {
            let keep = l.target != 0.0 || l.current != 0.0;
            if let Some(h) = l.handle {
                if keep {
                    host.set_loop_volume(h, l.current);
                } else {
                    host.stop_loop(h);
                }
            }
            keep
        });
    }
}

fn play_random(host: &mut dyn SoundscapeHost, r: &ActiveRandom) {
    let count = r.rule.waves.len();
    let pick = ((host.random() * count as f64).floor() as usize).min(count - 1);
    let volume = r.master * draw(host, r.rule.volume.unwrap_or_default());
    let pitch = draw(host, r.rule.pitch.unwrap_or([100.0, 100.0])).trunc();
    let soundlevel = draw(host, r.rule.soundlevel.unwrap_or_default()).trunc();
    let mut pos = r.pos;
    if r.random {
        let (origin, forward, right) = host.listener();
        let a = (host.random() * 360.0 - 180.0) * (std::f64::consts::PI / 180.0);
        let (s, c) = (js::sin(a), js::cos(a));
        let radius = SOUNDSCAPE_RANDOM_RADIUS;
        pos = Some(Vec3::new(
            origin.x + radius * (c * right.x + s * forward.x),
            origin.y + radius * (c * right.y + s * forward.y),
            origin.z + radius * (c * right.z + s * forward.z),
        ));
    }
    let pitch = if pitch == 0.0 || pitch.is_nan() { 100.0 } else { pitch };
    let (level, pos) = if r.ambient { (0.0, None) } else { (soundlevel, pos) };
    host.play_once(&r.rule.waves[pick], volume, pitch, level, pos);
}
