//! `lib/neon-driftway/ghost.ts`: a 10 Hz trace of a solo run, and its playing back. It is only looked at: a ghost never
//! collides and never scores.

use serde::{Deserialize, Serialize};

use super::game::{Remote, round};

pub const SAMPLE_MS: f64 = 100.0;
pub const MAX_SAMPLES: usize = 6_000;
pub const GHOST_ID: &str = "__ghost__";
pub const MODE_KEY: &str = "ndw-ghost-mode";
pub const FRIEND_KEY: &str = "ndw-ghost-friend";

/// `[elapsedMs, x, distance]`.
pub type Sample = [f64; 3];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub level: u8,
    pub samples: Vec<Sample>,
}

kit::names! {
    /// `GhostMode`, in the order the button goes round.
    #[derive(Default)]
    Mode {
        Off = "off",
        #[default]
        Pb = "pb",
        Top = "top",
        Friend = "friend",
    }
}

impl Mode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Pb,
            Self::Pb => Self::Top,
            Self::Top => Self::Friend,
            Self::Friend => Self::Off,
        }
    }

    /// A stored value; anything else is your best.
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("off") => Self::Off,
            Some("top") => Self::Top,
            Some("friend") => Self::Friend,
            _ => Self::Pb,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    #[serde(default)]
    pub user_id: String,
    #[serde(default)]
    pub name: String,
}

/// The friend remembered for each level (`ndw-ghost-friend`). A hand-edited entry never reaches a request.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Friends {
    #[serde(rename = "1", default, skip_serializing_if = "Option::is_none")]
    one: Option<Friend>,
    #[serde(rename = "2", default, skip_serializing_if = "Option::is_none")]
    two: Option<Friend>,
    #[serde(rename = "3", default, skip_serializing_if = "Option::is_none")]
    three: Option<Friend>,
}

impl Friends {
    pub fn read(text: Option<&str>) -> Self {
        let mut all: Self = text.and_then(kit::json::read).unwrap_or_default();
        for slot in [&mut all.one, &mut all.two, &mut all.three] {
            if slot.as_ref().is_some_and(|f| f.user_id.is_empty() || f.user_id.encode_utf16().count() > 64) {
                *slot = None;
            }
            if let Some(friend) = slot {
                friend.name = friend.name.chars().take(80).collect();
            }
        }
        all
    }

    pub fn get(&self, level: u8) -> Option<&Friend> {
        match level {
            1 => self.one.as_ref(),
            2 => self.two.as_ref(),
            _ => self.three.as_ref(),
        }
    }

    pub fn set(&mut self, level: u8, friend: Option<Friend>) {
        match level {
            1 => self.one = friend,
            2 => self.two = friend,
            _ => self.three = friend,
        }
    }
}

/// Records the player's own run.
#[derive(Clone, Debug, Default)]
pub struct Recorder {
    samples: Vec<Sample>,
    next_at: f64,
}

impl Recorder {
    pub fn reset(&mut self) {
        self.samples.clear();
        self.next_at = 0.0;
    }

    pub fn sample(&mut self, elapsed_ms: f64, x: f64, distance: f64) {
        // The run clock went backwards: a restart.
        if self.samples.last().is_some_and(|last| elapsed_ms + SAMPLE_MS < last[0]) {
            self.reset();
        }
        if elapsed_ms < self.next_at || self.samples.len() >= MAX_SAMPLES {
            return;
        }
        self.samples.push([round(elapsed_ms), round(x * 100.0) / 100.0, round(distance * 10.0) / 10.0]);
        self.next_at = elapsed_ms + SAMPLE_MS;
    }

    pub fn trace(&self, level: u8) -> Option<Trace> {
        (self.samples.len() >= 10).then(|| Trace { level, samples: self.samples.clone() })
    }
}

/// Plays a trace back as one more car on the road.
#[derive(Clone, Debug)]
pub struct Player {
    trace: Trace,
    name: String,
    cursor: usize,
}

impl Player {
    pub fn new(trace: Trace, name: String) -> Self {
        Self { trace, name, cursor: 0 }
    }

    /// Where the ghost is at `elapsed_ms`, or None once its run has ended.
    fn at(&mut self, elapsed_ms: f64) -> Option<(f64, f64)> {
        let s = &self.trace.samples;
        let last = s.last()?;
        if elapsed_ms > last[0] {
            return None;
        }
        // A restart rewinds the clock; everything else only moves forward.
        if self.cursor >= s.len() || self.cursor > 0 && elapsed_ms < s[self.cursor][0] {
            self.cursor = 0;
        }
        while self.cursor + 2 < s.len() && s[self.cursor + 1][0] <= elapsed_ms {
            self.cursor += 1;
        }
        let a = s[self.cursor];
        let b = s[(self.cursor + 1).min(s.len() - 1)];
        let span = b[0] - a[0];
        let k = if span > 0.0 { ((elapsed_ms - a[0]) / span).clamp(0.0, 1.0) } else { 0.0 };
        Some((a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k))
    }

    /// Writes this frame's ghost among the other cars, or takes it off when the run it recorded is over.
    pub fn apply(&mut self, elapsed_ms: f64, clock: f64, remote: &mut Vec<Remote>) {
        let had = remote.iter().position(|car| car.id == GHOST_ID);
        let Some((x, distance)) = self.at(elapsed_ms) else {
            if let Some(had) = had {
                remote.remove(had);
            }
            return;
        };
        let at = had.unwrap_or_else(|| {
            remote.push(Remote { id: GHOST_ID.into(), name: self.name.clone(), ..Remote::default() });
            remote.len() - 1
        });
        let car = &mut remote[at];
        (car.x, car.prev_x, car.target_x) = (x, x, x);
        (car.distance, car.prev_distance, car.target_distance) = (distance, distance, distance);
        car.last_update = clock;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same numbers as `ghost.ts` writes and plays.
    #[test]
    fn a_run_is_recorded_at_ten_a_second_and_played_back() {
        let mut recorder = Recorder::default();
        for i in 0..40 {
            recorder.sample(f64::from(i) * 50.0, 1.2345, f64::from(i) * 2.55);
        }
        let trace = recorder.trace(2).expect("enough samples");
        assert_eq!(trace.samples.len(), 20);
        assert_eq!(trace.samples[1], [100.0, 1.23, 5.1]);
        let mut player = Player::new(trace, "x".into());
        let mut road = Vec::new();
        player.apply(150.0, 0.0, &mut road);
        assert!((road[0].distance - 7.65).abs() < 1e-9);
        player.apply(1e9, 0.0, &mut road);
        assert!(road.is_empty());
    }

    #[test]
    fn a_friend_that_is_no_friend_is_left_out() {
        let friends = Friends::read(Some(r#"{"1":{"userId":"","name":"a"},"2":{"userId":"u","name":"b"},"9":1}"#));
        assert!(friends.get(1).is_none());
        assert_eq!(friends.get(2).map(|f| f.name.as_str()), Some("b"));
    }
}
