//! `audio/instruments/load-machine.ts`: idle, loading, ready or failed; and when a failed load is tried again.

/// After this long without finishing, a session gives up on the samples.
pub const SLOW_MS: f64 = 2500.0;
pub const RETRY_AFTER_MS: f64 = 60_000.0;
pub const MAX_AUTO_ATTEMPTS: u32 = 3;
/// Fetches at a time, the waits before a network failure's two retries, and how long one request may take.
pub const CONCURRENCY: usize = 4;
pub const RETRY_DELAYS_MS: [i32; 2] = [400, 1200];
pub const ZONE_TIMEOUT_MS: i32 = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Load {
    #[default]
    Idle,
    Loading {
        attempts: u32,
    },
    Ready,
    /// `network`: it may be tried again by itself.
    Failed {
        network: bool,
        attempts: u32,
        at: f64,
    },
}

impl Load {
    /// Whether to fetch the zones now. `user`: the learner asked (a lesson, the Sound picker).
    pub fn request(&mut self, now: f64, user: bool) -> bool {
        let attempts = match *self {
            Load::Loading { .. } | Load::Ready => return false,
            Load::Idle => 0,
            Load::Failed { network, attempts, at } => {
                let auto = network && now - at >= RETRY_AFTER_MS && attempts < MAX_AUTO_ATTEMPTS;
                if !user && !auto {
                    return false;
                }
                attempts
            }
        };
        *self = Load::Loading { attempts };
        true
    }

    /// The fetch is over: `covered` when every note of the range can be played.
    pub fn settled(&mut self, covered: bool, network: bool, now: f64) {
        if let Load::Loading { attempts } = *self {
            *self = if covered { Load::Ready } else { Load::Failed { network, attempts: attempts + 1, at: now } };
        }
    }

    /// The buffers are freed.
    pub fn dispose(&mut self) {
        if matches!(self, Load::Ready | Load::Failed { .. }) {
            *self = Load::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_flight_and_retries() {
        let mut l = Load::default();
        assert!(l.request(0.0, false));
        assert!(!l.request(0.0, true));
        l.settled(false, true, 100.0);
        assert!(!l.request(200.0, false));
        assert!(l.request(200.0, true));
        l.settled(false, true, 300.0);
        assert!(l.request(300.0 + RETRY_AFTER_MS, false));
        l.settled(false, true, 400.0);
        assert!(!l.request(400.0 + RETRY_AFTER_MS, false), "three tries are enough");
        assert!(l.request(500.0, true));
        l.settled(true, false, 600.0);
        assert_eq!(l, Load::Ready);
        l.dispose();
        assert_eq!(l, Load::Idle);
        l.request(0.0, false);
        l.settled(false, false, 1.0);
        assert!(!l.request(1e9, false), "a decoding failure is not tried again by itself");
    }
}
