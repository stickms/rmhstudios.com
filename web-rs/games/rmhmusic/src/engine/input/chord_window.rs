//! `lib/rmhmusic/learn/input/chord-window.ts`: the notes of one chord arrive apart; the first opens a window of
//! 600 ms. Keys still held when it opens are part of the chord. The microphone hears one note at a time and is
//! ignored. The timer is the screen's: on `Push::Opened`, `cx.later(CHORD_WINDOW_MS, ..)` with
//! [`ChordWindow::opened`], and [`ChordWindow::close`] when it comes.

use super::events::{NoteEvent, Source};

pub const CHORD_WINDOW_MS: f64 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    Opened,
    Added,
    Late,
    Ignored,
}

/// What a closed window held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closed {
    /// Three pitch classes or more: grade it.
    Attempt(Vec<i32>),
    /// A lone tap: not graded, the prompt stays.
    TooFew(Vec<i32>),
}

#[derive(Clone, Debug, Default)]
pub struct ChordWindow {
    held: Vec<(Source, i32)>,
    start: Option<f64>,
    carried: Vec<i32>,
    pressed: Vec<i32>,
    opened: u32,
}

impl ChordWindow {
    /// Feed every note, also while the screen is not listening (`collect: false`), so held keys stay known.
    pub fn push(&mut self, e: &NoteEvent, collect: bool) -> Push {
        if e.source == Source::Mic {
            return Push::Ignored;
        }
        let key = (e.source, e.midi);
        if !e.on {
            self.held.retain(|k| *k != key);
            return Push::Ignored;
        }
        if !e.time.is_finite() {
            return Push::Ignored;
        }
        let mut before = Vec::new();
        for &(_, midi) in &self.held {
            if midi != e.midi && !before.contains(&midi) {
                before.push(midi);
            }
        }
        if !self.held.contains(&key) {
            self.held.push(key);
        }
        if !collect {
            return Push::Ignored;
        }
        let Some(start) = self.start else {
            (self.start, self.carried, self.pressed) = (Some(e.time), before, vec![e.midi]);
            self.opened += 1;
            return Push::Opened;
        };
        if e.time - start >= CHORD_WINDOW_MS {
            return Push::Late;
        }
        if !self.pressed.contains(&e.midi) {
            self.pressed.push(e.midi);
        }
        Push::Added
    }

    /// Which window is open, for the timer to name.
    pub fn opened(&self) -> u32 {
        self.opened
    }

    /// The chord (carried holds still down, then the notes pressed), and closes the window.
    pub fn take(&mut self) -> Vec<i32> {
        let mut out: Vec<i32> =
            self.carried.iter().copied().filter(|m| self.held.iter().any(|(_, h)| h == m)).collect();
        out.append(&mut self.pressed);
        self.reset();
        out
    }

    /// The timer of window `opened` came: what it held, or none when that window is gone already.
    pub fn close(&mut self, opened: u32) -> Option<Closed> {
        if self.start.is_none() || opened != self.opened {
            return None;
        }
        let notes = self.take();
        let mut classes: Vec<i32> = notes.iter().map(|m| m.rem_euclid(12)).collect();
        classes.sort_unstable();
        classes.dedup();
        Some(if classes.len() >= 3 { Closed::Attempt(notes) } else { Closed::TooFew(notes) })
    }

    /// Forgets the open window; keys held stay held.
    pub fn reset(&mut self) {
        self.start = None;
        self.carried.clear();
        self.pressed.clear();
    }

    /// Forgets the held keys too (the input changed, so their letting go may never come).
    pub fn release_all(&mut self) {
        self.held.clear();
        self.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(on: bool, midi: i32, time: f64, source: Source) -> NoteEvent {
        NoteEvent { on, midi, velocity: 0.8, time, source, cents: None }
    }
    fn on(midi: i32, time: f64) -> NoteEvent {
        ev(true, midi, time, Source::Midi)
    }
    fn off(midi: i32, time: f64) -> NoteEvent {
        ev(false, midi, time, Source::Midi)
    }

    #[test]
    fn six_hundred_milliseconds_from_the_first() {
        let mut w = ChordWindow::default();
        assert_eq!(w.push(&on(60, 1000.0), true), Push::Opened);
        assert_eq!(w.push(&on(64, 1200.0), true), Push::Added);
        assert_eq!(w.push(&on(67, 1599.0), true), Push::Added);
        assert_eq!(w.push(&on(72, 1600.0), true), Push::Late);
        assert_eq!(w.take(), [60, 64, 67]);
    }

    #[test]
    fn ignores_offs_and_the_mic() {
        let mut w = ChordWindow::default();
        assert_eq!(w.push(&off(60, 0.0), true), Push::Ignored);
        assert_eq!(w.push(&ev(true, 60, 0.0, Source::Mic), true), Push::Ignored);
        assert_eq!(w.push(&on(60, f64::NAN), true), Push::Ignored);
        assert!(w.take().is_empty());
    }

    #[test]
    fn held_keys_are_part_of_the_next_chord() {
        let mut w = ChordWindow::default();
        for (m, t) in [(60, 0.0), (64, 20.0), (67, 40.0)] {
            w.push(&on(m, t), true);
        }
        w.take();
        w.push(&off(64, 3000.0), true);
        w.push(&off(67, 3010.0), true);
        assert_eq!(w.push(&on(65, 4000.0), true), Push::Opened);
        w.push(&on(69, 4050.0), true);
        assert_eq!(w.take(), [60, 65, 69]);
    }

    #[test]
    fn per_source_and_let_go_while_open() {
        let mut w = ChordWindow::default();
        w.push(&ev(true, 60, 0.0, Source::Keys), true);
        w.push(&on(60, 10.0), true);
        w.take();
        w.push(&ev(false, 60, 500.0, Source::Keys), true);
        w.push(&on(65, 4000.0), true);
        w.push(&off(60, 4100.0), true);
        w.push(&on(69, 4120.0), true);
        w.push(&off(69, 4180.0), true);
        assert_eq!(w.take(), [65, 69]);
    }

    #[test]
    fn a_lone_tap_is_not_an_answer_and_a_stale_timer_is_nothing() {
        let mut w = ChordWindow::default();
        w.push(&on(60, 0.0), true);
        w.push(&on(72, 50.0), true);
        assert_eq!(w.close(w.opened()), Some(Closed::TooFew(vec![60, 72])));
        assert_eq!(w.close(w.opened()), None);
        w.release_all();
        for m in [64, 67, 72] {
            w.push(&on(m, 2000.0), true);
        }
        assert_eq!(w.close(w.opened() - 1), None);
        assert_eq!(w.close(w.opened()), Some(Closed::Attempt(vec![64, 67, 72])));
    }

    #[test]
    fn not_collecting_still_tracks() {
        let mut w = ChordWindow::default();
        assert_eq!(w.push(&on(60, 0.0), false), Push::Ignored);
        assert!(w.take().is_empty());
        w.push(&on(65, 4000.0), true);
        assert_eq!(w.take(), [60, 65]);
    }
}
