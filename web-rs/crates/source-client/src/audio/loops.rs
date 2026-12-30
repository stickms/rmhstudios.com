//! Looping sounds that follow replicated state instead of start and stop events (audio/loops.ts).
//!
//! Every frame the caller says which loop each entity wants and [`EntityLoopSounds`] starts, swaps and stops voices to
//! match; an entity it is not told about any more is silenced. A loop that failed to start or was stolen is retried
//! after [`LOOP_RETRY_INTERVAL`]. [`LateStartFilter`] drops a start older than a stop of the same sound on the same
//! entity: starts ride unreliable snapshots while stops are reliable.

use std::collections::{HashMap, HashSet};

use super::engine::{AudioEmit, VoiceHandle};

/// Seconds before a wanted loop that is not playing is tried again.
pub const LOOP_RETRY_INTERVAL: f64 = 0.5;

pub trait LoopSoundHost {
    fn emit(&mut self, ev: AudioEmit) -> Option<VoiceHandle>;
    fn playing(&self, handle: VoiceHandle) -> bool;
    fn stop(&mut self, handle: VoiceHandle);
}

struct EntityLoop {
    entity: i32,
    name: String,
    handle: Option<VoiceHandle>,
    /// Clock time of the last start attempt.
    tried: f64,
}

#[derive(Default)]
pub struct EntityLoopSounds {
    /// In the order the entities first wanted a loop.
    loops: Vec<EntityLoop>,
}

impl EntityLoopSounds {
    /// Number of entities with a wanted loop.
    pub fn len(&self) -> usize {
        self.loops.len()
    }

    pub fn is_empty(&self) -> bool {
        self.loops.is_empty()
    }

    /// The loop an entity currently wants ("" for none).
    pub fn wanted(&self, entity: i32) -> &str {
        self.loops.iter().find(|l| l.entity == entity).map_or("", |l| &l.name)
    }

    /// One frame: `wants` lists every entity's wanted loop ("" = none) at clock `now`. Entities missing are stopped.
    pub fn update<'a>(
        &mut self,
        host: &mut dyn LoopSoundHost,
        wants: impl IntoIterator<Item = (i32, &'a str)>,
        now: f64,
    ) {
        let mut seen = HashSet::new();
        for (entity, name) in wants {
            seen.insert(entity);
            self.set(host, entity, name, now);
        }
        let gone: Vec<i32> = self.loops.iter().map(|l| l.entity).filter(|e| !seen.contains(e)).collect();
        for entity in gone {
            self.set(host, entity, "", now);
        }
    }

    /// Stops everything (map change, disconnect).
    pub fn stop_all(&mut self, host: &mut dyn LoopSoundHost) {
        for l in self.loops.drain(..) {
            if let Some(h) = l.handle {
                host.stop(h);
            }
        }
    }

    fn set(&mut self, host: &mut dyn LoopSoundHost, entity: i32, name: &str, now: f64) {
        let start = |host: &mut dyn LoopSoundHost| host.emit(AudioEmit { entity, ..AudioEmit::new(name) });
        let at = self.loops.iter().position(|l| l.entity == entity);
        if let Some(i) = at {
            let cur = &mut self.loops[i];
            if cur.name == name {
                if let Some(h) = cur.handle {
                    // Playing, or started once and ended by itself (a wave with no loop points).
                    if host.playing(h) || !h.looping {
                        return;
                    }
                }
                if now - cur.tried < LOOP_RETRY_INTERVAL {
                    return;
                }
                cur.handle = start(host);
                cur.tried = now;
                return;
            }
            if let Some(h) = cur.handle {
                host.stop(h);
            }
        }
        if name.is_empty() {
            if let Some(i) = at {
                self.loops.remove(i);
            }
            return;
        }
        let next = EntityLoop { entity, name: name.to_owned(), handle: start(host), tried: now };
        match at {
            Some(i) => self.loops[i] = next,
            None => self.loops.push(next),
        }
    }
}

/// Seconds a stop is remembered for.
pub const LATE_START_MEMORY: f64 = 2.0;

pub struct LateStartFilter {
    tick_interval: f64,
    /// (entity, name) → the tick of the newest stop.
    stops: HashMap<(i32, String), i64>,
    last_prune: i64,
}

impl LateStartFilter {
    pub fn new(tick_interval: f64) -> Self {
        LateStartFilter { tick_interval, stops: HashMap::new(), last_prune: 0 }
    }

    /// Notes a stop that happened on server tick `tick`. No entity is 0.
    pub fn stopped(&mut self, entity: i32, name: &str, tick: i64) {
        let newest = self.stops.entry((entity, name.to_lowercase())).or_insert(tick);
        *newest = (*newest).max(tick);
        self.prune(tick);
    }

    /// Whether a start from server tick `tick` should still play.
    pub fn admits(&self, entity: i32, name: &str, tick: i64) -> bool {
        self.stops.get(&(entity, name.to_lowercase())).is_none_or(|&stop| tick >= stop)
    }

    pub fn clear(&mut self) {
        self.stops.clear();
    }

    fn prune(&mut self, tick: i64) {
        let keep = (LATE_START_MEMORY / self.tick_interval).ceil() as i64;
        if tick - self.last_prune < keep {
            return;
        }
        self.last_prune = tick;
        self.stops.retain(|_, t| tick - *t <= keep);
    }
}
