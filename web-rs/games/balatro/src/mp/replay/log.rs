//! Replay logs (REP-01/02, D-34): one player's input log assembled from `log` batches (`log.ts`). Events are filed by
//! index; only the contiguous prefix is playable; a reload rejoin's marker drops what it replaces.

use super::super::bridge_protocol::MatchOutcome;
use super::super::types::{ReplayEvent, ReplayOp};
use super::super::value::{Value, from_value};
use super::canonical_hash::event_json;

pub mod replay_limits {
    /// D-34: events per player per match.
    pub const MAX_EVENTS: usize = 20_000;
    /// D-34: encoded bytes per player per match.
    pub const MAX_BYTES: usize = 1024 * 1024;
    /// Events per wire batch.
    pub const BATCH_EVENTS: usize = 50;
    /// About 12 KB per wire batch.
    pub const BATCH_BYTES: usize = 12 * 1024;
    /// D-34: matches kept in My Replays.
    pub const KEEP_MATCHES: usize = 30;
}
use replay_limits as cap;

/// `isReplayEvent` over a stored or received value, then typed. Unknown keys are dropped.
pub fn event_from_value(v: &Value) -> Option<ReplayEvent> {
    let o = v.as_object()?;
    let i = o.get("i")?.as_f64()?;
    let t = o.get("t")?.as_f64()?;
    if !(i.is_finite() && i.fract() == 0.0 && i >= 0.0 && t.is_finite() && t >= 0.0) {
        return None;
    }
    let op: ReplayOp = from_value(o.get("op")?)?;
    let d = o.get("d")?.as_object()?.clone();
    // An index past what a u64 holds stays past every cap.
    Some(ReplayEvent { i: i as u64, t, op, d })
}

/// The part of `isReplayEvent` a typed event can still fail.
fn is_replay_event(e: &ReplayEvent) -> bool {
    e.t.is_finite() && e.t >= 0.0
}

/// UTF-16 length of the event's JSON: the byte cap's measure.
pub fn event_size(e: &ReplayEvent) -> usize {
    let mut text = String::new();
    event_json(e, &mut text);
    text.encode_utf16().count()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AddResult {
    pub added: u32,
    pub duplicate: u32,
    /// Malformed, over a cap, or past the end.
    pub dropped: u32,
    /// A rejoin marker dropped the events held from this index on.
    pub rewound: Option<u64>,
}

/// A reload rejoin's marker (`manifest {rejoin}`).
pub fn is_rejoin_marker(e: &ReplayEvent) -> bool {
    e.op == ReplayOp::Manifest && e.d.get("rejoin") == Some(&Value::Bool(true))
}

/// Two copies of one event, as opposed to two events at one index.
fn same_event(a: &ReplayEvent, b: &ReplayEvent) -> bool {
    a.op == b.op && a.t == b.t && ["seg", "mount", "restore"].iter().all(|k| a.d.get(k) == b.d.get(k))
}

/// One player's log, filed by event index.
pub struct PlayerLog {
    slots: Vec<Option<ReplayEvent>>,
    /// Length of the contiguous prefix.
    pub contiguous: usize,
    /// Events held (contiguous or not).
    pub count: usize,
    pub bytes: usize,
    pub truncated: bool,
    pub id: String,
    max_events: usize,
    max_bytes: usize,
}

impl PlayerLog {
    pub fn new(id: impl Into<String>) -> Self {
        Self::with_limits(id, cap::MAX_EVENTS, cap::MAX_BYTES)
    }

    pub fn with_limits(id: impl Into<String>, max_events: usize, max_bytes: usize) -> Self {
        let id = id.into();
        Self { slots: Vec::new(), contiguous: 0, count: 0, bytes: 0, truncated: false, id, max_events, max_bytes }
    }

    pub fn add(&mut self, batch: &[ReplayEvent]) -> AddResult {
        let mut r = AddResult::default();
        for raw in batch {
            self.file(raw, &mut r);
        }
        self.advance();
        r
    }

    /// `add` over unchecked values.
    pub fn add_values(&mut self, batch: &[Value]) -> AddResult {
        let mut r = AddResult::default();
        for raw in batch {
            match event_from_value(raw) {
                Some(e) => self.file(&e, &mut r),
                None => r.dropped += 1,
            }
        }
        self.advance();
        r
    }

    fn advance(&mut self) {
        while self.get(self.contiguous as u64).is_some() {
            self.contiguous += 1;
        }
    }

    fn file(&mut self, raw: &ReplayEvent, r: &mut AddResult) {
        if !is_replay_event(raw) {
            r.dropped += 1;
            return;
        }
        if raw.i >= self.max_events as u64 {
            r.dropped += 1;
            self.truncated = true;
            return;
        }
        let at = raw.i as usize;
        if let Some(held) = self.get(raw.i) {
            if !is_rejoin_marker(raw) || same_event(held, raw) {
                r.duplicate += 1;
                return;
            }
            // A reload rejoin continues this log at the host's count of it; what is held from there on was lost.
            self.cut(at);
            r.rewound = Some(r.rewound.map_or(raw.i, |x| x.min(raw.i)));
        }
        let size = event_size(raw);
        if self.bytes + size > self.max_bytes {
            self.truncated = true;
            r.dropped += 1;
            return;
        }
        if self.slots.len() <= at {
            self.slots.resize_with(at + 1, || None);
        }
        self.slots[at] = Some(raw.clone());
        self.bytes += size;
        self.count += 1;
        r.added += 1;
    }

    /// Drop every event from index `from` on.
    fn cut(&mut self, from: usize) {
        for e in self.slots.iter().skip(from).flatten() {
            self.bytes -= event_size(e);
            self.count -= 1;
        }
        self.slots.truncate(from);
        self.contiguous = self.contiguous.min(from);
    }

    /// The contiguous events.
    pub fn events(&self) -> Vec<ReplayEvent> {
        self.events_from(0)
    }

    pub fn events_from(&self, from: usize) -> Vec<ReplayEvent> {
        let from = from.min(self.contiguous);
        self.slots[from..self.contiguous].iter().flatten().cloned().collect()
    }

    pub fn get(&self, i: u64) -> Option<&ReplayEvent> {
        self.slots.get(usize::try_from(i).ok()?)?.as_ref()
    }

    /// The `end` event, when the contiguous prefix holds one.
    pub fn ended(&self) -> Option<&ReplayEvent> {
        self.slots[..self.contiguous].iter().rev().flatten().find(|e| e.op == ReplayOp::End)
    }

    /// The `chk` event, if it closes the prefix.
    pub fn chk(&self) -> Option<&ReplayEvent> {
        self.slots[..self.contiguous].last()?.as_ref().filter(|e| e.op == ReplayOp::Chk)
    }
}

/// Split events into batches of at most `max_events` and about `max_bytes` each (one oversized event alone).
pub fn chunk_events_to(events: &[ReplayEvent], max_events: usize, max_bytes: usize) -> Vec<Vec<ReplayEvent>> {
    let mut out = Vec::new();
    let mut cur: Vec<ReplayEvent> = Vec::new();
    let mut bytes = 0;
    for e in events {
        let n = event_size(e);
        if !cur.is_empty() && (cur.len() >= max_events || bytes + n > max_bytes) {
            out.push(std::mem::take(&mut cur));
            bytes = 0;
        }
        cur.push(e.clone());
        bytes += n;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Wire batches.
pub fn chunk_events(events: &[ReplayEvent]) -> Vec<Vec<ReplayEvent>> {
    chunk_events_to(events, cap::BATCH_EVENTS, cap::BATCH_BYTES)
}

/// The list result of a player's `end {result}`.
pub fn result_of(end: Option<&ReplayEvent>) -> Option<MatchOutcome> {
    match end?.d.get("result")?.as_str()? {
        "win" => Some(MatchOutcome::Win),
        "lose" | "eliminated" => Some(MatchOutcome::Lose),
        "draw" => Some(MatchOutcome::Draw),
        _ => None,
    }
}
