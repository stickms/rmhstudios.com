//! `lib/rmhmusic/learn/input/echo-window.ts`: when the microphone must not be believed, because the page itself is
//! sounding. A note dropped in that window and still sounding a moment after it is handed back, being the learner's.

use super::events::{NoteEvent, Source};

pub const ECHO_TAIL_MS: f64 = 400.0;
pub const REPLAY_CONFIRM_MS: f64 = 250.0;

#[derive(Clone, Debug, Default)]
pub struct EchoGuard {
    hint_until: f64,
    keys_until: f64,
    held: Vec<(Source, i32)>,
    pending: Option<NoteEvent>,
}

impl EchoGuard {
    fn until(&self) -> f64 {
        self.hint_until.max(self.keys_until)
    }

    /// Feed every note. False: a mic note inside the window, kept for [`Self::take_replay`]. `release_ms` is how long
    /// a released key of the sound in use now keeps sounding (`device::release_ms`).
    pub fn admit(&mut self, e: &NoteEvent, release_ms: f64) -> bool {
        match e.source {
            Source::Screen | Source::Keys => {
                let key = (e.source, e.midi);
                if e.on {
                    if !self.held.contains(&key) {
                        self.held.push(key);
                    }
                } else {
                    self.held.retain(|k| *k != key);
                    self.keys_until = self.keys_until.max(e.time + release_ms + ECHO_TAIL_MS);
                }
                true
            }
            Source::Midi => true,
            Source::Mic => {
                if !e.on {
                    if self.pending.is_some_and(|p| p.midi == e.midi) {
                        self.pending = None;
                    }
                    return true;
                }
                let deaf = !self.held.is_empty() || e.time < self.until();
                self.pending = deaf.then_some(*e);
                !deaf
            }
        }
    }

    /// A hint of `ms` starts sounding at `now`.
    pub fn hint(&mut self, now: f64, ms: f64) {
        self.hint_until = self.hint_until.max(now + ms + ECHO_TAIL_MS);
    }

    /// Every hint was released at `now`.
    pub fn hint_stopped(&mut self, now: f64) {
        self.hint_until = self.hint_until.min(now + ECHO_TAIL_MS);
    }

    /// A new target: the dropped note belonged to the last one.
    pub fn forget_pending(&mut self) {
        self.pending = None;
    }

    /// Ms until a dropped note can be replayed, to arm a timer with; none when nothing waits or a key is held.
    pub fn wait_ms(&self, now: f64) -> Option<f64> {
        (self.pending.is_some() && self.held.is_empty()).then(|| (self.until() + REPLAY_CONFIRM_MS - now).max(0.0))
    }

    /// The dropped note to treat as played now.
    pub fn take_replay(&mut self, now: f64) -> Option<NoteEvent> {
        if !self.held.is_empty() || now < self.until() + REPLAY_CONFIRM_MS {
            return None;
        }
        self.pending.take().map(|note| NoteEvent { time: now, ..note })
    }
}

/// Whether a Hear it that waited for sound should still sound. No target is `None`.
pub fn hear_still_wanted(asked: Option<usize>, current: Option<usize>) -> bool {
    asked.is_some() && asked == current
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: f64 = 250.0;

    fn ev(on: bool, midi: i32, time: f64, source: Source) -> NoteEvent {
        NoteEvent { on, midi, velocity: 0.8, time, source, cents: None }
    }
    fn mic(g: &mut EchoGuard, on: bool, midi: i32, time: f64) -> bool {
        g.admit(&ev(on, midi, time, Source::Mic), RELEASE)
    }
    fn key(g: &mut EchoGuard, on: bool, midi: i32, time: f64, source: Source) {
        assert!(g.admit(&ev(on, midi, time, source), RELEASE));
    }

    #[test]
    fn the_hint_window() {
        let mut g = EchoGuard::default();
        assert!(mic(&mut g, true, 60, 100.0));
        g.hint(1000.0, 900.0);
        let end = 1900.0 + ECHO_TAIL_MS;
        assert!(!mic(&mut g, true, 60, 1000.0));
        assert!(!mic(&mut g, true, 60, end - 1.0));
        assert!(mic(&mut g, true, 60, end));
        assert!(g.admit(&ev(true, 60, 1100.0, Source::Midi), RELEASE));
        let mut s = EchoGuard::default();
        s.hint(1000.0, 900.0);
        s.hint_stopped(1200.0);
        assert!(!mic(&mut s, true, 60, 1200.0 + ECHO_TAIL_MS - 1.0));
        assert!(mic(&mut s, true, 62, 1200.0 + ECHO_TAIL_MS));
        let mut h = EchoGuard::default();
        h.hint(1000.0, 100.0);
        h.hint_stopped(5000.0);
        assert!(mic(&mut h, true, 60, 1100.0 + ECHO_TAIL_MS));
    }

    #[test]
    fn deaf_while_a_key_sounds() {
        let mut g = EchoGuard::default();
        key(&mut g, true, 64, 1000.0, Source::Screen);
        key(&mut g, true, 64, 1010.0, Source::Keys);
        key(&mut g, false, 64, 1100.0, Source::Screen);
        assert!(!mic(&mut g, true, 64, 60_000.0));
        key(&mut g, false, 64, 9100.0, Source::Keys);
        let end = 9100.0 + RELEASE + ECHO_TAIL_MS;
        assert!(!mic(&mut g, true, 64, end - 1.0));
        assert!(mic(&mut g, true, 64, end));
    }

    #[test]
    fn a_held_note_is_replayed_once() {
        let mut g = EchoGuard::default();
        g.hint(1000.0, 900.0);
        let note = NoteEvent { cents: Some(12.0), ..ev(true, 60, 1800.0, Source::Mic) };
        assert!(!g.admit(&note, RELEASE));
        let end = 1900.0 + ECHO_TAIL_MS + REPLAY_CONFIRM_MS;
        assert_eq!(g.wait_ms(1800.0), Some(end - 1800.0));
        assert_eq!(g.take_replay(end - 1.0), None);
        assert_eq!(g.take_replay(end), Some(NoteEvent { time: end, ..note }));
        assert_eq!(g.take_replay(end + 1.0), None);
        assert_eq!(g.wait_ms(end + 1.0), None);
    }

    #[test]
    fn an_echo_that_ends_is_forgotten() {
        let mut g = EchoGuard::default();
        g.hint(1000.0, 900.0);
        mic(&mut g, true, 60, 1100.0);
        assert!(mic(&mut g, false, 60, 1500.0));
        assert_eq!(g.take_replay(9000.0), None);
        mic(&mut g, true, 60, 1100.0);
        mic(&mut g, false, 62, 1500.0);
        mic(&mut g, true, 62, 1600.0);
        assert_eq!(g.take_replay(9000.0).map(|n| n.midi), Some(62));
        mic(&mut g, true, 60, 1100.0);
        g.forget_pending();
        assert_eq!(g.take_replay(9000.0), None);
        mic(&mut g, true, 60, 1100.0);
        assert!(mic(&mut g, true, 62, 9000.0));
        assert_eq!(g.take_replay(19000.0), None);
    }

    #[test]
    fn waits_for_a_held_key() {
        let mut g = EchoGuard::default();
        key(&mut g, true, 64, 1000.0, Source::Screen);
        mic(&mut g, true, 64, 1200.0);
        assert_eq!(g.wait_ms(1300.0), None);
        assert_eq!(g.take_replay(99_000.0), None);
        key(&mut g, false, 64, 1400.0, Source::Screen);
        let end = 1400.0 + RELEASE + ECHO_TAIL_MS + REPLAY_CONFIRM_MS;
        assert_eq!(g.wait_ms(1400.0), Some(end - 1400.0));
        assert_eq!(g.take_replay(end).map(|n| n.midi), Some(64));
    }

    #[test]
    fn hear_it_only_for_its_own_target() {
        assert!(hear_still_wanted(Some(3), Some(3)));
        assert!(!hear_still_wanted(Some(3), Some(4)));
        assert!(!hear_still_wanted(Some(3), None));
        assert!(!hear_still_wanted(None, None));
    }
}
