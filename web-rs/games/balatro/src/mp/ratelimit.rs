//! Receiver-side rate limits (`mp/ratelimit.ts`): token buckets on a clock in ms the caller passes.

use std::rc::Rc;

#[derive(Clone, Copy, Debug)]
pub struct BucketSpec {
    /// Tokens added per second.
    pub rate: f64,
    pub burst: f64,
}

pub const PEER: BucketSpec = BucketSpec { rate: 40.0, burst: 100.0 };
pub const LOG: BucketSpec = BucketSpec { rate: 20.0, burst: 1024.0 };
pub const CHAT: BucketSpec = BucketSpec { rate: 1.0, burst: 5.0 };

pub type Clock = Rc<dyn Fn() -> f64>;

pub struct TokenBucket {
    spec: BucketSpec,
    now: Clock,
    tokens: f64,
    last: Option<f64>,
}

impl TokenBucket {
    pub fn new(spec: BucketSpec, now: Clock) -> Self {
        Self { spec, now, tokens: spec.burst, last: None }
    }

    fn refill(&mut self) {
        let t = (self.now)();
        if let Some(last) = self.last
            && t > last
        {
            self.tokens = self.spec.burst.min(self.tokens + ((t - last) / 1000.0) * self.spec.rate);
        }
        self.last = Some(t);
    }

    /// Takes `n` tokens; false, and nothing taken, when short.
    pub fn take(&mut self, n: f64) -> bool {
        self.refill();
        if self.tokens + 1e-9 < n {
            return false;
        }
        self.tokens -= n;
        true
    }

    pub fn available(&mut self) -> f64 {
        self.refill();
        self.tokens
    }
}

/// One bucket per sender, made on first use; the oldest goes when there are too many.
pub struct KeyedBuckets {
    spec: BucketSpec,
    now: Clock,
    max_keys: usize,
    buckets: Vec<(String, TokenBucket)>,
}

impl KeyedBuckets {
    pub fn new(spec: BucketSpec, now: Clock) -> Self {
        Self::with_max(spec, now, 64)
    }

    pub fn with_max(spec: BucketSpec, now: Clock, max_keys: usize) -> Self {
        Self { spec, now, max_keys, buckets: Vec::new() }
    }

    pub fn take(&mut self, key: &str, n: f64) -> bool {
        let at = match self.buckets.iter().position(|(k, _)| k == key) {
            Some(at) => at,
            None => {
                if self.buckets.len() >= self.max_keys && !self.buckets.is_empty() {
                    self.buckets.remove(0);
                }
                self.buckets.push((key.to_owned(), TokenBucket::new(self.spec, self.now.clone())));
                self.buckets.len() - 1
            }
        };
        self.buckets[at].1.take(n)
    }

    pub fn forget(&mut self, key: &str) {
        self.buckets.retain(|(k, _)| k != key);
    }
}

/// A peer link's limiter: the general bucket and the replay log's.
pub struct PeerLimiter {
    general: TokenBucket,
    log: TokenBucket,
    pub dropped: u64,
}

impl PeerLimiter {
    pub fn new(now: Clock) -> Self {
        Self { general: TokenBucket::new(PEER, now.clone()), log: TokenBucket::new(LOG, now), dropped: 0 }
    }

    pub fn allow(&mut self, kind: &str) -> bool {
        let ok = if kind == "log" { self.log.take(1.0) } else { self.general.take(1.0) };
        if !ok {
            self.dropped += 1;
        }
        ok
    }
}
