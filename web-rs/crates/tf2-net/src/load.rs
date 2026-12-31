//! From the press of a button to a running match, and what is measured while it runs: the stages of loading, a map's
//! files in the order they are needed, what can go wrong, and the frame rate.

use std::collections::BTreeMap;

use serde_json::Value;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::{MASK_SOLID, MASK_SOLID_BRUSHONLY};
use source_sim::types::TraceResult;

use crate::json::{self, one_of, text, whole};
use crate::words::words;

words!(
    /// The parts of loading, in the order they are shown.
    Stage {
        Connect = "connect",
        Map = "map",
        Textures = "textures",
        Models = "models",
        Sounds = "sounds",
        World = "world",
    }
);

pub const STAGES: [Stage; 6] =
    [Stage::Connect, Stage::Map, Stage::Textures, Stage::Models, Stage::Sounds, Stage::World];

words!(StageState {
    Pending = "pending",
    Active = "active",
    Done = "done",
    Skipped = "skipped",
});

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageProgress {
    pub state: StageState,
    pub done: f64,
    pub total: f64,
}

/// How far loading is.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    /// As [`STAGES`].
    pub stages: [StageProgress; 6],
    /// The map's name for people, once it is known.
    pub title: String,
}

impl Progress {
    pub fn new(skipped: &[Stage]) -> Self {
        let state = |s: &Stage| if skipped.contains(s) { StageState::Skipped } else { StageState::Pending };
        Self { stages: STAGES.map(|s| StageProgress { state: state(&s), done: 0.0, total: 1.0 }), title: String::new() }
    }

    pub fn stage(&self, stage: Stage) -> &StageProgress {
        &self.stages[stage as usize]
    }

    pub fn begin(&mut self, stage: Stage, total: f64) {
        self.stages[stage as usize] = StageProgress { state: StageState::Active, done: 0.0, total: total.max(1.0) };
    }

    pub fn step(&mut self, stage: Stage, done: f64, total: Option<f64>) {
        let s = &mut self.stages[stage as usize];
        if let Some(total) = total {
            s.total = total.max(1.0);
        }
        s.done = s.total.min(done);
        if s.state == StageState::Pending {
            s.state = StageState::Active;
        }
    }

    pub fn finish(&mut self, stage: Stage) {
        let s = &mut self.stages[stage as usize];
        s.state = StageState::Done;
        s.done = s.total;
    }

    /// 0 to 1, over every stage that is not skipped.
    pub fn fraction(&self) -> f64 {
        let wanted = || self.stages.iter().filter(|s| s.state != StageState::Skipped);
        let count = wanted().count();
        if count == 0 {
            return 1.0;
        }
        let part = |s: &StageProgress| if s.state == StageState::Done { 1.0 } else { s.done / s.total };
        wanted().map(part).sum::<f64>() / count as f64
    }
}

words!(Phase {
    Loading = "loading",
    Running = "running",
    Error = "error",
    Ended = "ended",
});

words!(
    /// What a player is told went wrong.
    Trouble {
        WebGl = "webgl",
        /// The map is not published.
        MapMissing = "map-missing",
        MapFailed = "map-failed",
        Network = "network",
        Kicked = "kicked",
        Room = "room",
        HostLeft = "host-left",
        AuthRequired = "auth-required",
        /// No path to the host, direct or through the hub.
        PeerConnect = "p2p-connect",
        WrongGame = "wrong-game",
        ContextLost = "context-lost",
        Unknown = "unknown",
    }
);

#[derive(Clone, Debug, PartialEq)]
pub struct ClientError {
    pub code: Trouble,
    /// For whoever looks into it, in English.
    pub detail: String,
    pub retryable: bool,
}

impl ClientError {
    fn final_(code: Trouble, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into(), retryable: false }
    }
}

// ── A map's files ───────────────────────────────────────────────────────────────────────────────────────────────────

/// A file of the map, as [`MapLoad`] asks for them. The path is under the game's asset folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum File {
    Index,
    Manifest,
    Bsp,
    /// The collision hulls of the map's props.
    Hulls,
}

/// What a fetch came to: its bytes, a status that is not good, or no answer at all.
#[derive(Clone, Debug, PartialEq)]
pub enum Fetched {
    Bytes(Vec<u8>),
    Status(u16),
    Lost(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum MapOut {
    Fetch(File, String),
    /// The manifest is here. Whoever draws reads the rest of it.
    Manifest(Vec<u8>),
    /// Everything is here. What cannot be parsed is reported with [`MapLoad::broken`].
    Ready {
        bsp: Vec<u8>,
        hulls: Option<Vec<u8>>,
    },
    Failed(ClientError),
}

/// Fetches the index, the map's manifest, then its geometry and its hulls together.
#[derive(Debug)]
pub struct MapLoad {
    map: String,
    game: String,
    bsp: Option<Vec<u8>>,
    /// The inner `None` is a map without hulls.
    hulls: Option<Option<Vec<u8>>>,
    waiting_for: Vec<(File, String)>,
}

struct Entry {
    manifest: String,
    title: String,
}

/// A path that the build gave a file: `maps/`, its hash, and what it is.
fn is_map_file(path: &str, ending: &str) -> bool {
    path.strip_prefix("maps/")
        .and_then(|rest| rest.strip_suffix(ending))
        .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

fn map_file(of: &Value, name: &str, ending: &str) -> Option<String> {
    text(of, name, 96).filter(|path| is_map_file(path, ending)).map(str::to_owned)
}

fn index(bytes: &[u8]) -> Option<BTreeMap<String, Entry>> {
    let of = json::read(bytes)?;
    whole(of.get("v")?, 1.0, 1.0)?;
    let entry = |of: &Value| {
        of.get("mode")?.as_str()?;
        whole(of.get("bytes")?, 0.0, f64::INFINITY)?;
        Some(Entry { manifest: map_file(of, "manifest", ".json")?, title: of.get("title")?.as_str()?.to_owned() })
    };
    of.get("maps")?.as_object()?.iter().map(|(name, of)| Some((name.clone(), entry(of)?))).collect()
}

/// The geometry and the hulls that a manifest names.
fn manifest(bytes: &[u8]) -> Option<(String, Option<String>)> {
    let of = json::read(bytes)?;
    whole(of.get("v")?, 1.0, 1.0)?;
    one_of(of.get("game")?, &["tf2", "hl2", "portal", "csgo"])?;
    let hulls = match of.get("hulls")? {
        Value::Null => None,
        _ => Some(map_file(&of, "hulls", ".hulls.bin")?),
    };
    Some((map_file(&of, "bsp", ".bsp")?, hulls))
}

impl MapLoad {
    pub fn start(game: &str, map: &str, progress: &mut Progress) -> (Self, Vec<MapOut>) {
        progress.begin(Stage::Map, 4.0);
        let mut load =
            Self { map: map.to_owned(), game: game.to_owned(), bsp: None, hulls: None, waiting_for: Vec::new() };
        let mut out = Vec::new();
        load.fetch(File::Index, "maps/index.json".into(), &mut out);
        (load, out)
    }

    fn fetch(&mut self, file: File, path: String, out: &mut Vec<MapOut>) {
        self.waiting_for.push((file, path.clone()));
        out.push(MapOut::Fetch(file, path));
    }

    fn fail(&mut self, error: ClientError) -> Vec<MapOut> {
        // What still comes is not waited for.
        self.waiting_for.clear();
        vec![MapOut::Failed(error)]
    }

    /// Part of the geometry is here.
    pub fn arriving(&self, bytes: f64, total: f64, progress: &mut Progress) {
        if total > 0.0 && self.waiting_for.iter().any(|(file, _)| *file == File::Bsp) {
            progress.step(Stage::Map, 2.0 + (bytes / total).min(0.95), None);
        }
    }

    pub fn fetched(&mut self, file: File, got: Fetched, progress: &mut Progress) -> Vec<MapOut> {
        let Some(at) = self.waiting_for.iter().position(|(waiting, _)| *waiting == file) else { return Vec::new() };
        let (_, path) = self.waiting_for.remove(at);
        let bytes = match got {
            Fetched::Bytes(bytes) => bytes,
            Fetched::Status(404) => return self.fail(ClientError::final_(Trouble::MapMissing, format!("{path}: 404"))),
            Fetched::Status(status) => {
                let detail = format!("{path}: HTTP {status}");
                return self.fail(ClientError { code: Trouble::Network, detail, retryable: true });
            }
            Fetched::Lost(why) => {
                let detail = format!("{path}: {why}");
                return self.fail(ClientError { code: Trouble::Network, detail, retryable: true });
            }
        };
        let mut out = Vec::new();
        match file {
            File::Index => {
                let Some(mut all) = index(&bytes) else {
                    return self.fail(ClientError::final_(Trouble::MapFailed, "maps/index.json is malformed"));
                };
                let Some(entry) = all.remove(&self.map) else {
                    let detail = format!("{}/{} is not published", self.game, self.map);
                    return self.fail(ClientError::final_(Trouble::MapMissing, detail));
                };
                if progress.title.is_empty() {
                    progress.title = entry.title;
                }
                progress.step(Stage::Map, 1.0, None);
                self.fetch(File::Manifest, entry.manifest, &mut out);
            }
            File::Manifest => {
                let Some((bsp, hulls)) = manifest(&bytes) else {
                    return self.fail(ClientError::final_(Trouble::MapFailed, "manifest: malformed"));
                };
                progress.step(Stage::Map, 2.0, None);
                out.push(MapOut::Manifest(bytes));
                self.fetch(File::Bsp, bsp, &mut out);
                match hulls {
                    Some(hulls) => self.fetch(File::Hulls, hulls, &mut out),
                    None => self.hulls = Some(None),
                }
            }
            File::Bsp => self.bsp = Some(bytes),
            File::Hulls => self.hulls = Some(Some(bytes)),
        }
        if self.hulls.is_some()
            && let Some(bsp) = self.bsp.take()
        {
            progress.step(Stage::Map, 3.0, None);
            out.push(MapOut::Ready { bsp, hulls: self.hulls.take().flatten() });
        }
        out
    }

    /// The error for geometry that does not parse.
    pub fn broken(why: &str) -> ClientError {
        ClientError::final_(Trouble::MapFailed, format!("BSP: {why}"))
    }
}

// ── Traces of the picture ───────────────────────────────────────────────────────────────────────────────────────────

fn trace(world: &dyn CollisionWorld, start: Vec3, end: Vec3, half: f64, mask: u32) -> TraceResult {
    let mut out = TraceResult::default();
    let corner = Vec3::new(half, half, half);
    world.trace_hull(start, end, Vec3::new(-half, -half, -half), corner, mask, None, &mut out);
    out
}

/// What a falling body's joint lands on: the map's solid brushes and props.
pub fn body_trace(world: &dyn CollisionWorld, start: Vec3, end: Vec3, radius: f64) -> TraceResult {
    trace(world, start, end, radius, MASK_SOLID_BRUSHONLY)
}

/// How far from the walls a camera behind the player stays.
pub const CAMERA_HALF: f64 = 6.0;

/// Where a camera ends that is pulled from `start` to `end`, and how much of the way that is.
pub fn camera_trace(world: &dyn CollisionWorld, start: Vec3, end: Vec3, half: f64) -> (Vec3, f64) {
    let hit = trace(world, start, end, half, MASK_SOLID);
    (hit.end_pos, if hit.all_solid { 0.0 } else { hit.fraction })
}

/// Whether a prop is further away than the picture's quality draws them. All of it in one unit; 0 draws everything.
pub fn is_too_far(center: Vec3, radius: f64, eye: Vec3, limit: f64) -> bool {
    limit > 0.0 && center.distance(eye) - radius > limit
}

// ── Measuring ───────────────────────────────────────────────────────────────────────────────────────────────────────

/// Frames a second, from how long frames really took, and how long each part of one takes.
#[derive(Clone, Debug)]
pub struct Meter {
    pub fps: f64,
    /// Smoothed, for the stats line.
    pub frame_ms: f64,
    pub phases: Vec<(&'static str, f64)>,
    spent: f64,
    frames: f64,
}

impl Default for Meter {
    fn default() -> Self {
        Self { fps: 0.0, frame_ms: 16.7, phases: Vec::new(), spent: 0.0, frames: 0.0 }
    }
}

impl Meter {
    pub fn frame(&mut self, ms: f64) {
        if ms > 0.0 && ms < 250.0 {
            self.frame_ms += (ms - self.frame_ms) * 0.05;
        }
        if ms > 0.0 {
            self.spent += ms;
            self.frames += 1.0;
            if self.spent >= 500.0 {
                self.fps = self.frames * 1000.0 / self.spent;
                (self.spent, self.frames) = (0.0, 0.0);
            }
        }
    }

    pub fn phase(&mut self, name: &'static str, ms: f64) {
        match self.phases.iter_mut().find(|(had, _)| *had == name) {
            Some((_, smooth)) => *smooth += (ms - *smooth) * 0.1,
            None => self.phases.push((name, ms)),
        }
    }
}
