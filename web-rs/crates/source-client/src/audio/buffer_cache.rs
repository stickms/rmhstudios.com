//! Decoded sounds, cached by content hash under a byte budget, least recently used first out (audio/buffer-cache.ts).
//! A buffer some voice plays is pinned and never evicted. The backend fetches and decodes; [`BufferCache::begin`]
//! keeps concurrent requests for one sound to one fetch, and a failed one is not remembered.

use std::collections::{HashMap, HashSet};

struct Slot<B> {
    buffer: B,
    bytes: usize,
    pins: u32,
    used: u64,
}

pub struct BufferCache<B> {
    max_bytes: usize,
    slots: HashMap<String, Slot<B>>,
    pending: HashSet<String>,
    total: usize,
    clock: u64,
}

/// Bytes of decoded PCM (32-bit float samples).
pub fn decoded_bytes(frames: usize, channels: usize) -> usize {
    frames * channels * 4
}

impl<B> BufferCache<B> {
    pub fn new(max_bytes: usize) -> Self {
        BufferCache { max_bytes, slots: HashMap::new(), pending: HashSet::new(), total: 0, clock: 0 }
    }

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// Bytes of decoded audio held now.
    pub fn bytes(&self) -> usize {
        self.total
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn has(&self, sha: &str) -> bool {
        self.slots.contains_key(sha)
    }

    /// The buffer if it is decoded already (marks it recently used).
    pub fn peek(&mut self, sha: &str) -> Option<&B> {
        self.clock += 1;
        let clock = self.clock;
        self.slots.get_mut(sha).map(|slot| {
            slot.used = clock;
            &slot.buffer
        })
    }

    /// Whether the caller is to start fetching `sha`: it is neither here nor on its way.
    pub fn begin(&mut self, sha: &str) -> bool {
        !self.slots.contains_key(sha) && self.pending.insert(sha.to_owned())
    }

    pub fn is_pending(&self, sha: &str) -> bool {
        self.pending.contains(sha)
    }

    /// The fetch of `sha` ended, with the decoded buffer and its size or with nothing.
    pub fn finish(&mut self, sha: &str, loaded: Option<(B, usize)>) {
        self.pending.remove(sha);
        let Some((buffer, bytes)) = loaded else { return };
        self.clock += 1;
        if let Some(slot) = self.slots.get_mut(sha) {
            slot.used = self.clock;
            return;
        }
        self.slots.insert(sha.to_owned(), Slot { buffer, bytes, pins: 0, used: self.clock });
        self.total += bytes;
        self.evict(Some(sha));
    }

    /// Pin a buffer while a voice plays it.
    pub fn retain(&mut self, sha: &str) {
        if let Some(slot) = self.slots.get_mut(sha) {
            slot.pins += 1;
        }
    }

    /// Unpin it; the cache may evict it again once nothing plays it.
    pub fn release(&mut self, sha: &str) {
        let Some(slot) = self.slots.get_mut(sha) else { return };
        if slot.pins > 0 {
            slot.pins -= 1;
            if slot.pins == 0 {
                self.evict(None);
            }
        }
    }

    /// Drops everything nothing plays.
    pub fn clear(&mut self) {
        let total = &mut self.total;
        self.slots.retain(|_, slot| {
            let keep = slot.pins > 0;
            if !keep {
                *total -= slot.bytes;
            }
            keep
        });
    }

    /// Drops least recently used, unpinned buffers until under budget (never `keep`).
    fn evict(&mut self, keep: Option<&str>) {
        while self.total > self.max_bytes {
            let oldest = self
                .slots
                .iter()
                .filter(|(sha, slot)| slot.pins == 0 && Some(sha.as_str()) != keep)
                .min_by_key(|(_, slot)| slot.used)
                .map(|(sha, _)| sha.clone());
            let Some(sha) = oldest else { break };
            if let Some(slot) = self.slots.remove(&sha) {
                self.total -= slot.bytes;
            }
        }
    }
}
