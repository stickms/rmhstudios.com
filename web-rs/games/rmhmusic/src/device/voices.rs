//! `audio/instruments/voice-pool.ts`: which voices to let go of when a new one starts. A released voice is stolen
//! before a held one, the oldest first; a mono instrument hands over legato.

#[derive(Debug)]
struct Entry {
    id: u32,
    started: f64,
    released: bool,
}

#[derive(Debug)]
pub struct Pool {
    max: usize,
    mono: bool,
    voices: Vec<Entry>,
}

impl Pool {
    pub fn new(max: usize, mono: bool) -> Self {
        Self { max: max.max(1), mono, voices: Vec::new() }
    }

    /// Registers voice `id`; returns the voices to release now.
    pub fn start(&mut self, id: u32, at: f64) -> Vec<u32> {
        let mut release = Vec::new();
        if self.voices.iter().any(|v| v.id == id) {
            return release;
        }
        if self.mono {
            for v in self.voices.iter_mut().filter(|v| !v.released) {
                v.released = true;
                release.push(v.id);
            }
        }
        while self.voices.len() >= self.max {
            let victim = (0..self.voices.len()).min_by(|&a, &b| {
                let (a, b) = (&self.voices[a], &self.voices[b]);
                b.released.cmp(&a.released).then(a.started.total_cmp(&b.started))
            });
            let Some(victim) = victim else { break };
            let gone = self.voices.remove(victim).id;
            if !release.contains(&gone) {
                release.push(gone);
            }
        }
        self.voices.push(Entry { id, started: at, released: false });
        release
    }

    pub fn release(&mut self, id: u32) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.released = true;
        }
    }

    /// The voice is silent and gone.
    pub fn ended(&mut self, id: u32) {
        self.voices.retain(|v| v.id != id);
    }

    pub fn len(&self) -> usize {
        self.voices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.voices.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn released_voices_go_first_then_the_oldest() {
        let mut p = Pool::new(2, false);
        assert!(p.start(1, 0.0).is_empty() && p.start(2, 1.0).is_empty());
        p.release(2);
        assert_eq!(p.start(3, 2.0), [2]);
        assert_eq!(p.start(4, 3.0), [1]);
        assert_eq!(p.len(), 2);
        p.ended(3);
        assert_eq!(p.len(), 1);
        assert!(p.start(4, 5.0).is_empty());
    }

    #[test]
    fn mono_hands_over() {
        let mut p = Pool::new(1, true);
        p.start(1, 0.0);
        assert_eq!(p.start(2, 1.0), [1]);
        assert_eq!(p.len(), 1);
    }
}
