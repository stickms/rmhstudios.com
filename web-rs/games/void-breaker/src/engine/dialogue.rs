//! The story as it is told during a run (`engine/dialogueManager.ts`).

use std::collections::VecDeque;

use super::data::DIALOGUE;
use super::tables::Line;

#[derive(Clone, Copy, Debug)]
pub struct Active {
    pub line: &'static Line,
    pub timer: f64,
    pub progress: f64,
}

const SPEED: f64 = 26.0;

#[derive(Clone, Debug, Default)]
pub struct Dialogue {
    fired: Vec<bool>,
    pub active: Option<Active>,
    queue: VecDeque<&'static Line>,
}

impl Dialogue {
    pub fn reset(&mut self) {
        *self = Self { fired: vec![false; DIALOGUE.len()], ..Self::default() };
    }

    pub fn check_triggers(&mut self, wave: i32, killed: i32, total: i32) {
        let fraction = if total > 0 { f64::from(killed) / f64::from(total) } else { 0.0 };
        self.fired.resize(DIALOGUE.len(), false);
        for (t, fired) in DIALOGUE.iter().zip(&mut self.fired) {
            if *fired || t.wave != wave {
                continue;
            }
            if fraction >= t.at {
                *fired = true;
                self.queue.extend(&t.lines);
            }
        }
    }

    /// `hold` keeps the line up until it is dismissed (assist: no timed input).
    pub fn update(&mut self, dt: f64, hold: bool) {
        if let Some(active) = &mut self.active {
            if !hold {
                active.timer -= dt;
            }
            let length = active.line.text.encode_utf16().count() as f64;
            active.progress = 1.0_f64.min(active.progress + (dt * SPEED) / length);
            if active.timer <= 0.0 {
                self.active = None;
            }
        }
        if self.active.is_none()
            && let Some(line) = self.queue.pop_front()
        {
            self.active = Some(Active { line, timer: line.duration, progress: 0.0 });
        }
    }

    /// As much of the line as has been typed.
    pub fn text(&self) -> String {
        let Some(active) = &self.active else { return String::new() };
        let length = active.line.text.encode_utf16().count() as f64;
        let shown = (active.progress * length).ceil() as usize;
        let mut units = 0;
        active
            .line
            .text
            .chars()
            .take_while(|c| {
                units += c.len_utf16();
                units <= shown
            })
            .collect()
    }

    pub fn dismiss(&mut self) {
        self.active = None;
    }
}
