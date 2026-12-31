//! How much a device is asked to draw, and giving way when it is too much. The steps are those of
//! `lib/render/tier.ts` and `components/render/AdaptiveQuality.tsx`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// Pixels drawn for one of CSS, at most. A game returns it from `Game::sharpness`.
    pub scale: f64,
    /// Samples a pixel, against jagged edges: 0 or 4.
    pub samples: i32,
    pub shadows: bool,
    pub shadow_size: u32,
    /// Bloom and the like.
    pub post: bool,
    /// How many of a crowd, of drops of rain: 0 to 1.
    pub density: f32,
}

impl Quality {
    pub const LOW: Self = Self { scale: 1.0, samples: 0, shadows: false, shadow_size: 512, post: false, density: 0.35 };
    pub const MEDIUM: Self =
        Self { scale: 1.25, samples: 0, shadows: true, shadow_size: 1024, post: false, density: 0.6 };
    pub const HIGH: Self = Self { scale: 1.5, samples: 4, shadows: true, shadow_size: 2048, post: true, density: 1.0 };
    pub const ULTRA: Self = Self { scale: 2.0, ..Self::HIGH };

    const STEPS: [Self; 4] = [Self::LOW, Self::MEDIUM, Self::HIGH, Self::ULTRA];
}

/// Measures the frames and steps down when they come too late, never up by itself.
pub struct Governor {
    /// Which of the four steps, 0 the lowest.
    step: usize,
    /// How often it stepped down.
    given: usize,
    last: Option<f64>,
    times: Vec<f64>,
    /// The quickest a frame came: how fast the screen is.
    beat: f64,
    slow: f64,
}

/// What is left of the pixels after each step down.
const SHRINK: [f64; 4] = [1.0, 0.8, 0.65, 0.5];
const WINDOW: usize = 90;

impl Governor {
    pub fn new(start: Quality) -> Self {
        let step = Quality::STEPS.iter().position(|q| *q == start).unwrap_or(2);
        Self { step, given: 0, last: None, times: Vec::new(), beat: 1000.0 / 60.0, slow: 0.0 }
    }

    /// Begins where this device should: low without a graphics card, medium on a phone.
    #[cfg(target_arch = "wasm32")]
    pub fn for_device() -> Self {
        Self::new(crate::render::probe())
    }

    pub fn quality(&self) -> Quality {
        let mut now = Quality::STEPS[self.step];
        now.scale = (now.scale * SHRINK[self.given.min(3)]).max(0.5);
        now
    }

    /// Once a frame, with `cx.now`. True when it has just stepped down.
    pub fn tick(&mut self, now: f64) -> bool {
        let Some(last) = self.last.replace(now) else { return false };
        // A tab that slept, a file that was decoded: no sign of a slow card.
        let took = (now - last).min(100.0);
        self.times.push(took);
        let real = (now - last).min(1000.0);
        self.slow = if took > self.budget() { self.slow + real } else { (self.slow - took).max(0.0) };
        let full = self.times.len() >= WINDOW;
        let average = self.times.iter().sum::<f64>() / self.times.len() as f64;
        let late = (full && average > self.budget()) || self.slow > 2500.0;
        if full {
            self.times.sort_unstable_by(f64::total_cmp);
            self.beat = self.times[WINDOW / 4].clamp(1000.0 / 144.0, 1000.0 / 60.0).min(self.beat);
        }
        if full || late {
            self.times.clear();
        }
        if !late || (self.step == 0 && self.given >= 3) {
            return false;
        }
        self.slow = 0.0;
        self.given += 1;
        self.step = self.step.saturating_sub(1);
        true
    }

    /// What was drawn on purpose at another pace (a menu over a still scene) says nothing.
    pub fn rest(&mut self) {
        self.last = None;
        self.times.clear();
        self.slow = 0.0;
    }

    fn budget(&self) -> f64 {
        self.beat / 0.75
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_device_gets_less_and_a_quick_one_keeps_all() {
        let run = |ms: f64, secs: f64| {
            let mut governor = Governor::new(Quality::ULTRA);
            for i in 0..(secs * 1000.0 / ms) as usize {
                governor.tick(i as f64 * ms);
            }
            governor.quality()
        };
        assert_eq!(run(16.7, 60.0), Quality::ULTRA);
        let slow = run(50.0, 60.0);
        assert!(!slow.shadows && slow.scale <= 0.5, "{slow:?}");
        assert!(run(250.0, 4.0) != Quality::ULTRA);
    }
}
