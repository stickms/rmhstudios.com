//! One typed run and its counts (`lib/rmhtype/typing-run.ts`, `keystats.ts`, `ghost.ts`, `sources.ts`).

use serde::{Deserialize, Serialize};

use super::{ORDER, char_at, len, round, round1, space, units};

pub const MAX_WPM: f64 = 250.0;
pub const GHOST_STEP_MS: f64 = 250.0;
const MAX_GHOST_SAMPLES: f64 = 2400.0;
pub const MIN_GHOST_ACCURACY: f64 = 90.0;
const MAX_KEYS: usize = 128;
const MAX_ATTEMPTS: f64 = 5_000.0;
const MAX_KEY_MS: f64 = 2_000.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stat {
    pub key: String,
    pub attempts: f64,
    pub errors: f64,
    pub total_ms: f64,
}

/// `normalizeKey`.
pub fn normalize_key(raw: &str) -> Option<String> {
    let mut points = raw.chars();
    let c = points.next()?;
    if points.next().is_some() {
        return None;
    }
    if space(c) {
        return Some(" ".into());
    }
    if (c as u32) < 0x20 {
        return None;
    }
    Some(c.to_lowercase().collect())
}

/// Where `localeCompare` puts a key: by the table's order, what it lacks after it.
fn rank(key: &str) -> (usize, u32) {
    let c = key.chars().next().unwrap_or_default();
    let at = ORDER.chars().position(|known| known == c);
    (at.unwrap_or(usize::MAX), c as u32)
}

/// The counts per key, in the order the keys first came.
#[derive(Clone, Debug, Default)]
pub struct Stats(pub Vec<Stat>);

impl Stats {
    pub fn record(&mut self, raw: &str, elapsed: f64, correct: bool) {
        let Some(key) = normalize_key(raw) else { return };
        let at = self.0.iter().position(|stat| stat.key == key);
        if self.0.len() >= MAX_KEYS && at.is_none() {
            return;
        }
        let ms = if elapsed.is_finite() { round(elapsed).clamp(0.0, MAX_KEY_MS) } else { 0.0 };
        let at = at.unwrap_or_else(|| {
            self.0.push(Stat { key, ..Stat::default() });
            self.0.len() - 1
        });
        let stat = &mut self.0[at];
        stat.attempts += 1.0;
        if !correct {
            stat.errors += 1.0;
        }
        stat.total_ms += ms;
    }
}

/// `sanitizeAggregates`.
pub fn sanitize(input: &[Stat]) -> Vec<Stat> {
    let mut out: Vec<Stat> = Vec::new();
    let mut kept = 0;
    for stat in input {
        if kept >= MAX_KEYS {
            break;
        }
        let Some(key) = normalize_key(&stat.key) else { continue };
        let whole = |x: f64| if x.is_nan() { 0.0 } else { x.trunc() };
        let attempts = whole(stat.attempts).clamp(0.0, MAX_ATTEMPTS);
        if attempts == 0.0 {
            continue;
        }
        let errors = whole(stat.errors).max(0.0).min(attempts);
        let total_ms = whole(stat.total_ms).max(0.0).min(attempts * MAX_KEY_MS);
        kept += 1;
        match out.iter_mut().find(|had| had.key == key) {
            Some(had) => {
                had.attempts += attempts;
                had.errors += errors;
                had.total_ms += total_ms;
            }
            None => out.push(Stat { key, attempts, errors, total_ms }),
        }
    }
    out
}

/// What `POST /api/rmhtype/keystats` is sent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KeyStatsBody {
    pub layout: String,
    pub keys: Vec<Stat>,
}

/// `buildKeyStatsBody` of a finished run: none when the member turned it off or nothing was typed.
pub fn key_stats_body(enabled: bool, layout: &str, stats: &[Stat]) -> Option<KeyStatsBody> {
    let keys = sanitize(stats);
    (enabled && !keys.is_empty()).then(|| KeyStatsBody { layout: layout.into(), keys })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Missed {
    pub key: String,
    pub errors: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Result {
    pub wpm: f64,
    pub accuracy: f64,
    pub correct_chars: f64,
    pub keystrokes: f64,
    pub error_keystrokes: f64,
    pub backspaces: f64,
    pub elapsed_ms: f64,
    pub key_stats: Vec<Stat>,
    pub missed: Vec<Missed>,
}

/// `createTypingRun`: a run typed key by key, with mistakes mended by Backspace (lessons and the daily passage).
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub text: Vec<u16>,
    pub typed: Vec<String>,
    stats: Stats,
    started: Option<f64>,
    last: f64,
    keystrokes: f64,
    errors: f64,
    backspaces: f64,
}

impl Run {
    pub fn new(text: &str) -> Self {
        Self { text: units(text), ..Self::default() }
    }

    pub fn done(&self) -> bool {
        self.typed.len() >= self.text.len()
    }

    pub fn type_key(&mut self, key: &str, at: f64) {
        if self.done() {
            return;
        }
        let expected = char_at(&self.text, self.typed.len());
        let correct = key == expected;
        let gap = self.started.map_or(0.0, |_| at - self.last);
        self.started.get_or_insert(at);
        self.last = at;
        self.keystrokes += 1.0;
        if !correct {
            self.errors += 1.0;
        }
        self.typed.push(key.into());
        self.stats.record(&expected, gap, correct);
    }

    pub fn backspace(&mut self, at: f64) {
        if self.typed.is_empty() || self.done() {
            return;
        }
        if self.started.is_some() {
            self.last = at;
        }
        self.typed.pop();
        self.backspaces += 1.0;
    }

    pub fn accuracy(&self) -> f64 {
        if self.keystrokes == 0.0 { 100.0 } else { round1((self.keystrokes - self.errors) / self.keystrokes * 100.0) }
    }

    pub fn result(&self) -> Result {
        let right = self.typed.iter().enumerate().filter(|(i, c)| **c == char_at(&self.text, *i)).count() as f64;
        let elapsed_ms = self.started.map_or(0.0, |start| (self.last - start).max(0.0));
        let minutes = elapsed_ms / 60_000.0;
        let wpm = if minutes > 0.0 { round1(right / 5.0 / minutes).min(MAX_WPM) } else { 0.0 };
        let mut missed: Vec<&Stat> = self.stats.0.iter().filter(|stat| stat.errors > 0.0).collect();
        kit::js::sort_few(&mut missed, |stat| (-(stat.errors as i64), rank(&stat.key)));
        Result {
            wpm,
            accuracy: self.accuracy(),
            correct_chars: right,
            keystrokes: self.keystrokes,
            error_keystrokes: self.errors,
            backspaces: self.backspaces,
            elapsed_ms,
            key_stats: self.stats.0.clone(),
            missed: missed.iter().take(5).map(|s| Missed { key: s.key.clone(), errors: s.errors }).collect(),
        }
    }
}

/// `buildSamples`: the place reached at the end of each quarter second.
pub fn build_samples(marks: &[(f64, f64)], time_ms: f64) -> Vec<f64> {
    let steps = (time_ms / GHOST_STEP_MS).ceil().clamp(1.0, MAX_GHOST_SAMPLES) as usize;
    let mut out = Vec::with_capacity(steps);
    let (mut i, mut at) = (0, 0.0);
    for k in 1..=steps {
        let until = k as f64 * GHOST_STEP_MS;
        while i < marks.len() && marks[i].0 <= until {
            at = marks[i].1;
            i += 1;
        }
        out.push(at);
    }
    out[steps - 1] = marks.last().map_or(0.0, |mark| mark.1);
    out
}

/// `ghostPositionAt`.
pub fn ghost_position(samples: &[f64], elapsed: f64) -> f64 {
    if samples.is_empty() || elapsed.is_nan() || elapsed <= 0.0 {
        return 0.0;
    }
    let exact = elapsed / GHOST_STEP_MS;
    if exact >= samples.len() as f64 {
        return samples[samples.len() - 1];
    }
    let lower = exact.floor() as usize;
    let from = if lower == 0 { 0.0 } else { samples[lower - 1] };
    from + (samples[lower] - from) * (exact - lower as f64)
}

/// `autoIndent`.
pub fn auto_indent(passage: &[u16], typed: &str) -> String {
    let mut out = typed.to_owned();
    let n = len(typed);
    if !typed.ends_with('\n') || passage.get(n - 1) != Some(&10) {
        return out;
    }
    let mut at = n;
    while passage.get(at) == Some(&32) {
        out.push(' ');
        at += 1;
    }
    out
}

/// `backspaceIndent`.
pub fn backspace_indent(passage: &[u16], prev: &str, next: &str) -> String {
    if len(next) >= len(prev) || passage.get(len(next)) != Some(&32) {
        return next.to_owned();
    }
    let start = next.rfind('\n').map_or(0, |at| at + 1);
    if start == 0 || !next[start..].chars().all(space) {
        return next.to_owned();
    }
    next[..start].to_owned()
}
