//! The drawing buffer's size (`renderSize` of `engine/runtime.ts`) and the governor that lowers it when frames stay
//! slow (`engine/render-governor.ts`).

/// Rendering above this many pixels costs frame time and looks no sharper.
const MAX_PIXELS: f64 = 2560.0 * 1440.0;

#[derive(Debug, PartialEq)]
pub struct Size {
    pub w: f64,
    pub h: f64,
    pub ratio: f64,
}

fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// The window size (CSS pixels) and the pixel ratio the drawing buffer uses.
pub fn render_size(css_w: f64, css_h: f64, dpr: f64, scale: f64) -> Size {
    let w = f64::max(1.0, round(css_w));
    let h = f64::max(1.0, round(css_h));
    let device = if dpr > 0.0 { dpr } else { 1.0 };
    let ratio = device.min(1.0).max(device.min(2.0).min((MAX_PIXELS / (w * h)).sqrt()));
    // The scale may take the ratio down to 1 and no lower. Below it SDL snaps the window back to the canvas's CSS size
    // and the platform layer fights it.
    let floor = device.min(1.0);
    if scale >= 1.0 {
        return Size { w, h, ratio: round(ratio * 1000.0) / 1000.0 };
    }
    // A lowered ratio snaps to quarter steps: odd fractions trip over LÖVE's pixels / dpi-scale rounding.
    Size { w, h, ratio: floor.max(round(ratio * scale * 4.0) / 4.0) }
}

/// Median frame time above this (under ~44 fps) is slow.
pub const SLOW_FRAME_MS: f64 = 22.5;
/// Consecutive slow windows before a step down.
pub const SLOW_WINDOWS: u32 = 2;
pub const WINDOW_MS: f64 = 1000.0;
/// Ignored after boot and after every change: the canvas rebuild and shader compiles are not load.
pub const WARMUP_MS: f64 = 4000.0;
pub const STEP: f64 = 0.8;
/// Median frame time above this (under ~12 fps) takes the big step.
pub const CRAWL_MS: f64 = 80.0;
pub const CRAWL_STEP: f64 = 0.5;
pub const MIN_SCALE: f64 = 0.5;

pub struct Governor {
    pub scale: f64,
    warm: f64,
    window_ms: f64,
    frames: Vec<f64>,
    slow: u32,
}

impl Default for Governor {
    fn default() -> Self {
        Self { scale: 1.0, warm: WARMUP_MS, window_ms: 0.0, frames: Vec::new(), slow: 0 }
    }
}

impl Governor {
    /// Forget the window in progress and wait out a warm-up (a resize, a tab switch).
    pub fn hold(&mut self) {
        self.warm = WARMUP_MS;
        self.window_ms = 0.0;
        self.frames.clear();
        self.slow = 0;
    }

    /// One frame interval in ms; the new scale when it should change.
    pub fn push(&mut self, dt: f64) -> Option<f64> {
        if self.warm > 0.0 {
            self.warm -= dt;
            return None;
        }
        self.frames.push(dt);
        self.window_ms += dt;
        if self.window_ms < WINDOW_MS {
            return None;
        }
        let typical = median(&mut self.frames);
        self.frames.clear();
        self.window_ms = 0.0;
        self.slow = if typical > SLOW_FRAME_MS { self.slow + 1 } else { 0 };
        if self.slow < SLOW_WINDOWS || self.scale <= MIN_SCALE {
            return None;
        }
        let step = if typical > CRAWL_MS { CRAWL_STEP } else { STEP };
        self.scale = f64::max(MIN_SCALE, round(self.scale * step * 1000.0) / 1000.0);
        self.hold();
        Some(self.scale)
    }
}

fn median(frames: &mut [f64]) -> f64 {
    frames.sort_unstable_by(f64::total_cmp);
    frames.get(frames.len() / 2).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(governor: &mut Governor, dt: f64, ms: f64) -> Vec<f64> {
        (0..(ms / dt).ceil() as usize).filter_map(|_| governor.push(dt)).collect()
    }

    #[test]
    fn a_ratio_is_capped_and_floored() {
        assert_eq!(render_size(800.4, 600.5, 3.0, 1.0), Size { w: 800.0, h: 601.0, ratio: 2.0 });
        assert_eq!(render_size(2560.0, 1440.0, 2.0, 1.0).ratio, 1.0);
        assert_eq!(render_size(0.0, 0.0, 0.0, 1.0), Size { w: 1.0, h: 1.0, ratio: 1.0 });
        assert_eq!(render_size(800.0, 600.0, 2.0, 0.8).ratio, 1.5);
        assert_eq!(render_size(800.0, 600.0, 2.0, 0.1).ratio, 1.0);
        assert_eq!(render_size(800.0, 600.0, 0.75, 0.5).ratio, 0.75);
    }

    #[test]
    fn a_smooth_machine_is_left_alone() {
        let mut governor = Governor::default();
        assert!(run(&mut governor, 16.7, 20_000.0).is_empty());
    }

    #[test]
    fn a_slow_one_steps_down_to_the_floor() {
        let mut governor = Governor::default();
        assert!(run(&mut governor, 33.0, WARMUP_MS + 1_000.0).is_empty(), "one slow window is not enough");
        assert_eq!(run(&mut governor, 33.0, 1_100.0), [0.8]);
        assert_eq!(run(&mut governor, 200.0, 30_000.0), [0.5]);
        assert_eq!(governor.scale, MIN_SCALE);
    }
}
