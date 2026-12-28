//! How the Web Vitals are counted, as `web-vitals` 6 counts them, and the device buckets of `lib/rum.ts`.

/// The site's breakpoints.
pub fn width_bucket(width: f64) -> u32 {
    [1920, 1440, 1280, 1024, 768].into_iter().find(|&edge| width >= f64::from(edge)).unwrap_or(360)
}

pub fn rating(value: f64, good: f64, poor: f64) -> &'static str {
    if value > poor {
        "poor"
    } else if value > good {
        "needs-improvement"
    } else {
        "good"
    }
}

/// CLS: shifts under 1s apart, in a window of under 5s, add up; the largest window is the score.
#[derive(Default)]
pub struct Shifts {
    pub sum: f64,
    first: f64,
    last: f64,
    /// The window's largest shift.
    largest: f64,
    pub moved: Option<String>,
}

impl Shifts {
    /// True if `value` is now the window's largest, so `moved` is to name what it moved.
    pub fn add(&mut self, start: f64, value: f64) -> bool {
        if self.sum > 0.0 && start - self.last < 1000.0 && start - self.first < 5000.0 {
            self.sum += value;
        } else {
            *self = Shifts { sum: value, first: start, ..Shifts::default() };
        }
        self.last = start;
        let larger = value > self.largest;
        if larger {
            self.largest = value;
            self.moved = None;
        }
        larger
    }
}

/// Events presented in one frame.
#[derive(Clone, Copy)]
pub struct Frame {
    pub id: u32,
    pub start: f64,
    pub processing_start: f64,
    pub processing_end: f64,
    render: f64,
}

/// One interaction: its longest event.
#[derive(Clone)]
pub struct Interaction {
    id: f64,
    pub start: f64,
    pub duration: f64,
    pub key: bool,
    pub frame: u32,
    pub target: Option<String>,
}

/// INP: the ten longest interactions and the frames they were presented in.
#[derive(Default)]
pub struct Interactions {
    pub longest: Vec<Interaction>,
    pub frames: Vec<Frame>,
    next_frame: u32,
}

pub struct Event {
    /// 0 for an event that is no interaction's.
    pub id: f64,
    pub start: f64,
    pub duration: f64,
    pub processing_start: f64,
    pub processing_end: f64,
    pub key: bool,
}

impl Interactions {
    fn frame(&mut self, event: &Event) -> u32 {
        let render = event.start + event.duration;
        // Within 8ms is the same frame: durations are rounded to that.
        if let Some(frame) = self.frames.iter_mut().rev().find(|f| (render - f.render).abs() <= 8.0) {
            frame.start = frame.start.min(event.start);
            frame.processing_start = frame.processing_start.min(event.processing_start);
            frame.processing_end = frame.processing_end.max(event.processing_end);
            return frame.id;
        }
        self.next_frame += 1;
        let id = self.next_frame;
        self.frames.push(Frame {
            id,
            start: event.start,
            processing_start: event.processing_start,
            processing_end: event.processing_end,
            render,
        });
        id
    }

    /// Takes one event. Returns the interaction to give a target, if this one is among the longest.
    pub fn add(&mut self, event: &Event) -> Option<&mut Interaction> {
        let frame = self.frame(event);
        if event.id == 0.0 {
            return None;
        }
        let found = self.longest.iter().position(|i| i.id == event.id);
        match found {
            Some(at) => {
                let i = &mut self.longest[at];
                if event.duration > i.duration {
                    (i.start, i.duration, i.key, i.frame) = (event.start, event.duration, event.key, frame);
                }
            }
            None if self.longest.len() < 10 || self.longest.last().is_some_and(|i| event.duration > i.duration) => {
                self.longest.push(Interaction {
                    id: event.id,
                    start: event.start,
                    duration: event.duration,
                    key: event.key,
                    frame,
                    target: None,
                });
            }
            None => return None,
        }
        // Longest first: only the one just changed can be out of place.
        for at in (1..self.longest.len()).rev() {
            if self.longest[at].duration > self.longest[at - 1].duration {
                self.longest.swap(at - 1, at);
            }
        }
        self.longest.truncate(10);
        self.prune();
        self.longest.iter_mut().find(|i| i.id == event.id)
    }

    fn prune(&mut self) {
        let keep = self.frames.len().saturating_sub(10);
        let longest = &self.longest;
        let mut at = 0;
        self.frames.retain(|frame| {
            at += 1;
            at > keep || longest.iter().any(|i| i.frame == frame.id)
        });
    }

    /// The 98th percentile: of the longest, one is passed over for every 50 interactions.
    pub fn p98(&self, count: f64) -> Option<&Interaction> {
        let at = ((count / 50.0).floor() as usize).min(self.longest.len().checked_sub(1)?);
        self.longest.get(at)
    }

    /// Input delay, processing and presentation of an interaction.
    pub fn phases(&self, of: &Interaction) -> Option<[f64; 3]> {
        let frame = self.frames.iter().find(|f| f.id == of.frame)?;
        let from = frame.processing_start.max(of.start);
        let paint = (of.start + of.duration).max(from);
        let done = frame.processing_end.min(paint);
        Some([from - of.start, done - from, paint - done])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_falls_to_the_breakpoint_below() {
        assert_eq!([320.0, 390.0, 768.0, 1279.0, 1280.0, 3000.0].map(width_bucket), [360, 360, 768, 1024, 1280, 1920]);
    }

    #[test]
    fn layout_shifts_add_up_in_windows() {
        let mut shifts = Shifts::default();
        assert!(shifts.add(0.0, 0.1));
        assert!(!shifts.add(500.0, 0.05));
        assert!((shifts.sum - 0.15).abs() < 1e-9);
        // A second of quiet starts a new window.
        assert!(shifts.add(1600.0, 0.02));
        assert_eq!(shifts.sum, 0.02);
        for start in 1..10 {
            shifts.add(1600.0 + f64::from(start) * 900.0, 0.01);
        }
        assert!(shifts.sum < 0.05, "no window is longer than 5s");
    }

    fn event(id: f64, start: f64, duration: f64) -> Event {
        Event { id, start, duration, processing_start: start + 8.0, processing_end: start + 24.0, key: false }
    }

    #[test]
    fn inp_is_the_longest_interaction_until_there_are_fifty() {
        let mut all = Interactions::default();
        for n in 1..=12 {
            all.add(&event(f64::from(n), f64::from(n) * 1000.0, f64::from(n) * 16.0));
        }
        assert_eq!(all.longest.len(), 10);
        assert_eq!(all.p98(12.0).map(|i| i.duration), Some(192.0));
        assert_eq!(all.p98(100.0).map(|i| i.duration), Some(160.0));
        assert_eq!(all.p98(9_999.0).map(|i| i.duration), Some(48.0));
        assert_eq!(all.phases(all.p98(1.0).unwrap()), Some([8.0, 16.0, 168.0]));
        assert!(Interactions::default().p98(1.0).is_none());
    }

    #[test]
    fn the_events_of_a_frame_are_one() {
        let mut all = Interactions::default();
        all.add(&Event { id: 0.0, ..event(0.0, 0.0, 100.0) });
        all.add(&event(1.0, 40.0, 64.0));
        // The delay is to the frame's first handler, never before the interaction began.
        assert_eq!(all.phases(all.p98(1.0).unwrap()), Some([0.0, 24.0, 40.0]));
    }
}
