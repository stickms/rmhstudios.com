//! The encoder half of the datamosh (`features/mjify/idle/mosh-plan.ts`): which macroblocks keep what they show, which
//! are carried along the scroll and which give way to the live page.

pub const SKIP: u8 = 0;
pub const MOVE: u8 = 1;
pub const INTRA: u8 = 2;
/// Carried along the scroll with no change drawn: the page under the block is beyond what the encoder has seen.
pub const DRAG: u8 = 3;

/// A luma picture of the capture.
pub struct Luma {
    pub side: usize,
    pub data: Vec<u8>,
}

/// Rec. 601 luma of an RGBA buffer.
pub fn luma_of(rgba: &[u8], side: usize) -> Luma {
    let data = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .take(side * side)
        .map(|p| ((u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8) as u8)
        .collect();
    Luma { side, data }
}

/// A fixed hash in [0, 1) of a block index.
fn hash01(n: u32) -> f64 {
    let mut h = (n ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    f64::from(h) / 4_294_967_296.0
}

pub struct Blocks {
    /// Blocks a side.
    pub side: usize,
    /// Samples a block side.
    pub samples: usize,
    damage: Vec<f32>,
    alive: Vec<u8>,
    still: Vec<u8>,
    jitter: Vec<f32>,
    pub modes: Vec<u8>,
    next_alive: Vec<u8>,
}

/// In CSS pixels from the square's corner.
#[derive(Clone, Copy)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

pub struct Thresholds {
    pub skip: f64,
    pub skip_full: f64,
    pub reset: f64,
    pub drag: f64,
}

impl Blocks {
    pub fn new(size_css: f64, block_css: f64, sample_css: f64, still: &[Rect], jitter: (f64, f64)) -> Self {
        let side = (size_css / block_css).ceil() as usize;
        let n = side * side;
        let mut blocks = Self {
            side,
            samples: ((block_css / sample_css).round() as usize).max(1),
            damage: vec![0.0; n],
            alive: vec![1; n],
            still: vec![0; n],
            jitter: (0..n).map(|i| (jitter.0 + jitter.1 * hash01(i as u32)) as f32).collect(),
            modes: vec![0; n],
            next_alive: vec![0; n],
        };
        blocks.set_still(block_css, still);
        blocks
    }

    /// Marks the blocks that lie wholly inside one of `rects` as still.
    pub fn set_still(&mut self, block_css: f64, rects: &[Rect]) {
        self.still.fill(0);
        for r in rects {
            let low = |v: f64| (v / block_css).ceil().max(0.0) as usize;
            let high = |v: f64| ((v / block_css).floor().max(0.0) as usize).min(self.side);
            for by in low(r.top)..high(r.top + r.height) {
                for bx in low(r.left)..high(r.left + r.width) {
                    self.still[by * self.side + bx] = 1;
                }
            }
        }
    }

    pub fn any_alive(&self) -> bool {
        self.alive.contains(&1)
    }

    /// One step of the encoder. `before` seen at sample offset `before_off` is what each block showed of the page;
    /// `after` at `after_off` is what it shows now. `moved` is the scroll of this step in whole blocks, `distance` its
    /// length in CSS pixels. The answer is `self.modes`.
    #[allow(clippy::too_many_arguments)]
    pub fn classify(
        &mut self,
        before: &Luma,
        before_off: (i64, i64),
        after: &Luma,
        after_off: (i64, i64),
        moved: (i64, i64),
        distance: f64,
        thresholds: &Thresholds,
        use_still: bool,
    ) {
        let (side, samples) = (self.side as i64, self.samples as i64);
        self.next_alive.fill(0);
        let count = (samples * samples) as f64;
        let skip =
            if distance > 0.0 { thresholds.skip * (distance / thresholds.skip_full).min(1.0) } else { thresholds.skip };
        let inside = |x: i64, y: i64, luma: &Luma| {
            x >= 0 && y >= 0 && x + samples <= luma.side as i64 && y + samples <= luma.side as i64
        };
        for by in 0..side {
            for bx in 0..side {
                let b = (by * side + bx) as usize;
                if use_still && self.still[b] != 0 {
                    self.modes[b] = SKIP;
                    self.next_alive[b] = self.alive[b];
                    continue;
                }
                // A carried block may bring the picture in from its neighbor, or keep its own.
                let (fx, fy) = (bx + moved.0, by + moved.1);
                let from = if fx >= 0 && fy >= 0 && fx < side && fy < side {
                    self.alive[(fy * side + fx) as usize]
                } else {
                    0
                };
                let carried = self.alive[b] | from;
                let (sx, sy) = (bx * samples, by * samples);
                let known = inside(sx + before_off.0, sy + before_off.1, before)
                    && inside(sx + after_off.0, sy + after_off.1, after);
                if !known {
                    self.damage[b] += (distance * thresholds.drag) as f32;
                    if f64::from(self.damage[b]) >= thresholds.reset * f64::from(self.jitter[b]) {
                        self.modes[b] = INTRA;
                        self.damage[b] = 0.0;
                        continue;
                    }
                    self.modes[b] = DRAG;
                    self.next_alive[b] = carried;
                    continue;
                }
                let mut sum = 0u32;
                for y in 0..samples {
                    let rb = ((sy + y + before_off.1) * before.side as i64 + sx + before_off.0) as usize;
                    let ra = ((sy + y + after_off.1) * after.side as i64 + sx + after_off.0) as usize;
                    let n = samples as usize;
                    for (a, z) in after.data[ra..ra + n].iter().zip(&before.data[rb..rb + n]) {
                        sum += u32::from(a.abs_diff(*z));
                    }
                }
                let change = f64::from(sum) / count;
                if change < skip {
                    self.modes[b] = SKIP;
                    self.next_alive[b] = self.alive[b];
                    continue;
                }
                self.damage[b] += change as f32;
                if f64::from(self.damage[b]) >= thresholds.reset * f64::from(self.jitter[b]) {
                    self.modes[b] = INTRA;
                    self.damage[b] = 0.0;
                    continue;
                }
                self.modes[b] = MOVE;
                self.next_alive[b] = carried;
            }
        }
        self.alive.copy_from_slice(&self.next_alive);
    }
}

/// `Math.round`: halves go up.
pub fn round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    // A 64 CSS px square, blocks of 16 at a sample every 2: 4 x 4 blocks of 8 x 8 samples on a 32-sample grid.
    const T: Thresholds = Thresholds { skip: 1.5, skip_full: 8.0, reset: 40.0, drag: 1.0 };

    fn blocks(still: &[Rect]) -> Blocks {
        Blocks::new(64.0, 16.0, 2.0, still, (0.6, 0.8))
    }

    fn grid(side: usize, fill: impl Fn(usize, usize) -> u8) -> Luma {
        Luma { side, data: (0..side * side).map(|i| fill(i % side, i / side)).collect() }
    }

    fn at(blocks: &Blocks, bx: usize, by: usize) -> u8 {
        blocks.modes[by * 4 + bx]
    }

    #[test]
    fn keeps_every_block_where_the_page_does_not_change() {
        let mut b = blocks(&[]);
        let flat = grid(40, |_, _| 200);
        b.classify(&flat, (0, 0), &flat, (0, 4), (0, 1), 8.0, &T, true);
        assert!(b.modes.iter().all(|&m| m == SKIP));
        assert!(b.any_alive());
    }

    #[test]
    fn drags_blocks_that_read_outside_the_capture_until_they_wear_out() {
        let mut b = blocks(&[]);
        let flat = grid(32, |_, _| 200);
        b.classify(&flat, (0, 0), &flat, (0, 8), (0, 1), 16.0, &T, true);
        for bx in 0..4 {
            assert_eq!((at(&b, bx, 0), at(&b, bx, 3)), (SKIP, DRAG));
        }
        b.classify(&flat, (0, 8), &flat, (0, 32), (0, 3), 48.0, &T, true);
        for bx in 0..4 {
            assert_eq!(at(&b, bx, 3), INTRA);
        }
    }

    #[test]
    fn scales_the_skip_threshold_down_for_a_short_step() {
        let (a, c) = (grid(40, |_, _| 100), grid(40, |_, _| 101));
        let mut long = blocks(&[]);
        long.classify(&a, (0, 0), &c, (0, 4), (0, 0), 8.0, &T, true);
        let mut short = blocks(&[]);
        short.classify(&a, (0, 0), &c, (0, 1), (0, 0), 2.0, &T, true);
        assert_eq!((at(&long, 0, 0), at(&short, 0, 0)), (SKIP, MOVE));
    }

    #[test]
    fn carries_a_block_that_changes_a_little_and_resets_it_past_the_threshold() {
        let mut b = blocks(&[]);
        let ramp = grid(64, |_, y| (y * 4) as u8);
        let mut seen = Vec::new();
        for off in 0..30 {
            b.classify(&ramp, (0, off), &ramp, (0, off + 1), (0, 0), 2.0, &T, true);
            seen.push(at(&b, 0, 0));
            if at(&b, 0, 0) == INTRA {
                break;
            }
        }
        assert_eq!((seen[0], *seen.last().unwrap()), (MOVE, INTRA));
        assert!((6..=15).contains(&seen.len()));
    }

    #[test]
    fn holds_still_blocks() {
        let mut b = blocks(&[Rect { left: 0.0, top: 0.0, width: 64.0, height: 20.0 }]);
        let noise = grid(64, |x, y| ((x * 37 + y * 91) % 251) as u8);
        b.classify(&noise, (0, 0), &noise, (0, 3), (0, 0), 6.0, &T, true);
        for bx in 0..4 {
            assert_eq!(at(&b, bx, 0), SKIP);
            assert_ne!(at(&b, bx, 1), SKIP);
        }
    }

    #[test]
    fn is_spent_once_every_block_has_reset() {
        let mut b = blocks(&[]);
        let flat = grid(32, |_, _| 0);
        b.classify(&flat, (0, 0), &flat, (0, 40), (0, 5), 80.0, &T, true);
        assert!(!b.any_alive());
    }

    #[test]
    fn rounds_as_script_does_and_reads_luma() {
        assert_eq!((round(2.5), round(-2.5), round(-2.6)), (3, -2, -3));
        assert_eq!(luma_of(&[255, 255, 255, 255, 0, 0, 0, 255], 1).data, [255]);
    }
}
