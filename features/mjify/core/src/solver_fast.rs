//! The fast solver: obamify's `process_genetic` (design 7.2), stepped one generation at a time.

use crate::consts::*;
use crate::cost::heuristic;
use crate::rng::SplitMix64;

/// A source pixel and its cached cost at its current place. 16 bytes so two of them share a cache line.
#[derive(Clone, Copy)]
struct Pix {
    h: i64,
    sx: u16,
    sy: u16,
    rgb: [u8; 3],
}

/// A target cell: color and weight.
#[derive(Clone, Copy)]
struct Tgt {
    rgb: [u8; 3],
    w: u8,
}

pub struct FastSolver {
    n: usize,
    prox: i64,
    attempts: usize,
    pix: Vec<Pix>,
    tgt: Vec<Tgt>,
    rng: SplitMix64,
    max_dist: u32,
    /// The `max_dist` the last generation ran with (the reference reports progress before it decays).
    last_dist: u32,
    started: bool,
    done: bool,
    assign: Vec<u32>,
}

impl FastSolver {
    /// `src`, `tgt`: n*n*3 RGB. `weights`: n*n. Starts from the identity assignment.
    pub fn new(n: usize, src: &[u8], tgt: &[u8], weights: &[u8], prox: i32, swaps_per_pixel: u32, seed: u32) -> Self {
        let cells = n * n;
        let prox = prox as i64;
        let tgts: Vec<Tgt> =
            (0..cells).map(|i| Tgt { rgb: [tgt[i * 3], tgt[i * 3 + 1], tgt[i * 3 + 2]], w: weights[i] }).collect();
        let pix = (0..cells)
            .map(|i| {
                let (x, y) = ((i % n) as u16, (i / n) as u16);
                let rgb = [src[i * 3], src[i * 3 + 1], src[i * 3 + 2]];
                let h = heuristic((x, y), (x, y), rgb, tgts[i].rgb, tgts[i].w as i64, prox);
                Pix { h, sx: x, sy: y, rgb }
            })
            .collect();
        Self {
            n,
            prox,
            attempts: swaps_per_pixel as usize * cells,
            pix,
            tgt: tgts,
            rng: SplitMix64::new(seed as u64),
            max_dist: n as u32,
            last_dist: n as u32,
            started: false,
            done: false,
            assign: vec![0; cells],
        }
    }

    pub fn cells(&self) -> usize {
        self.n * self.n
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// `1 - max_dist / n` of the last generation (0 before the first).
    pub fn progress(&self) -> f32 {
        if !self.started {
            return 0.0;
        }
        1.0 - self.last_dist as f32 / self.n as f32
    }

    /// Run `budget` generations (stops early when done). Returns whether the solve is complete.
    pub fn step(&mut self, budget: u32) -> bool {
        let mut left = budget;
        while left > 0 && !self.done {
            self.generation();
            left -= 1;
        }
        self.done
    }

    /// One generation: `attempts` swap tries, then the stop test and the `max_dist` decay.
    pub fn generation(&mut self) -> u32 {
        if self.done {
            return 0;
        }
        let swaps = self.run_attempts();
        self.started = true;
        self.last_dist = self.max_dist;
        if self.max_dist < DONE_MAX_DIST && swaps < DONE_SWAPS {
            self.done = true;
        } else {
            self.max_dist = ((self.max_dist as f32 * MAX_DIST_DECAY).max(MAX_DIST_FLOOR)) as u32;
        }
        swaps
    }

    fn run_attempts(&mut self) -> u32 {
        let n = self.n;
        let cells = (n * n) as u64;
        let md = self.max_dist as i32;
        let range = 2 * self.max_dist + 1;
        let limit = n as i32 - 1;
        let prox = self.prox;
        let pix = &mut self.pix[..];
        let tgt = &self.tgt[..];
        let mut rng = self.rng.clone();
        let mut swaps = 0u32;
        for _ in 0..self.attempts {
            let z = rng.next();
            let a = (((z >> 32) * cells) >> 32) as usize;
            let dx = ((((z & 0xFFFF) as u32 * range) >> 16) as i32) - md;
            let dy = (((((z >> 16) & 0xFFFF) as u32 * range) >> 16) as i32) - md;
            let (ay, ax) = (a / n, a % n);
            let bx = (ax as i32 + dx).clamp(0, limit) as usize;
            let by = (ay as i32 + dy).clamp(0, limit) as usize;
            let b = by * n + bx;

            // SAFETY: `a < cells` by the multiply-shift above, `b < cells` because both coordinates are clamped into
            // the grid, and `pix` and `tgt` both hold `cells` entries. Four bounds checks here cost about 12 %.
            let (pa, pb, ta, tb) =
                unsafe { (*pix.get_unchecked(a), *pix.get_unchecked(b), *tgt.get_unchecked(a), *tgt.get_unchecked(b)) };
            let a_on_b = heuristic((pa.sx, pa.sy), (bx as u16, by as u16), pa.rgb, tb.rgb, tb.w as i64, prox);
            let b_on_a = heuristic((pb.sx, pb.sy), (ax as u16, ay as u16), pb.rgb, ta.rgb, ta.w as i64, prox);
            if (pa.h - b_on_a) + (pb.h - a_on_b) > 0 {
                // SAFETY: the same indices as above.
                unsafe {
                    *pix.get_unchecked_mut(a) = Pix { h: b_on_a, ..pb };
                    *pix.get_unchecked_mut(b) = Pix { h: a_on_b, ..pa };
                }
                swaps += 1;
            }
        }
        self.rng = rng;
        swaps
    }

    /// The assignment (target cell -> source cell), always a permutation.
    pub fn assignments(&mut self) -> &[u32] {
        let n = self.n;
        for (out, p) in self.assign.iter_mut().zip(&self.pix) {
            *out = p.sy as u32 * n as u32 + p.sx as u32;
        }
        &self.assign
    }

    /// The image so far: target order, source colors.
    pub fn preview(&self, out: &mut [u8]) {
        for (o, p) in out.chunks_exact_mut(3).zip(&self.pix) {
            o.copy_from_slice(&p.rgb);
        }
    }

    pub fn total_cost(&self) -> f64 {
        self.pix.iter().map(|p| p.h as f64).sum()
    }

    /// Recompute every cached cost from scratch (tests: the cache never drifts).
    #[cfg(test)]
    fn recomputed_cost(&self) -> i64 {
        let n = self.n;
        self.pix
            .iter()
            .zip(&self.tgt)
            .enumerate()
            .map(|(i, (p, t))| {
                heuristic((p.sx, p.sy), ((i % n) as u16, (i / n) as u16), p.rgb, t.rgb, t.w as i64, self.prox)
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::fixtures::{is_permutation, rgb, weights};

    fn solver(n: usize, spp: u32) -> FastSolver {
        FastSolver::new(n, &rgb(n, 1), &rgb(n, 2), &weights(n, 3), 13, spp, 12345)
    }

    #[test]
    fn permutation_and_monotone_cost_every_generation() {
        let mut s = solver(16, 8);
        let mut last = s.total_cost();
        for _ in 0..40 {
            s.generation();
            assert!(is_permutation(s.assignments()), "not a permutation");
            let cost = s.total_cost();
            assert!(cost <= last, "cost rose {last} -> {cost}");
            assert_eq!(cost as i64, s.recomputed_cost(), "cached cost drifted");
            last = cost;
        }
    }

    #[test]
    fn two_runs_are_identical() {
        let run = || {
            let mut s = solver(16, 8);
            while !s.step(5) {}
            s.assignments().to_vec()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn solving_beats_identity() {
        let mut s = solver(16, 16);
        let before = s.total_cost();
        while !s.step(10) {}
        assert!(s.total_cost() < before * 0.8);
        assert!(s.is_done());
    }

    #[test]
    fn max_dist_decays_like_the_reference() {
        let mut s = solver(16, 1);
        let mut seen = vec![s.max_dist];
        for _ in 0..6 {
            s.generation();
            seen.push(s.max_dist);
        }
        // trunc(max(d * 0.99, 2)): 16, 15, 14, 13, 12, 11, 10
        assert_eq!(seen, vec![16, 15, 14, 13, 12, 11, 10]);
    }

    #[test]
    fn budget_stops_early_and_progress_grows() {
        let mut s = solver(16, 4);
        assert_eq!(s.progress(), 0.0);
        assert!(!s.step(3));
        assert!(s.progress() > 0.0);
    }

    #[test]
    fn preview_shows_source_colors_in_target_order() {
        let mut s = solver(8, 4);
        s.generation();
        let src = rgb(8, 1);
        let assign = s.assignments().to_vec();
        let mut out = vec![0u8; 8 * 8 * 3];
        s.preview(&mut out);
        for (t, &a) in assign.iter().enumerate() {
            assert_eq!(&out[t * 3..t * 3 + 3], &src[a as usize * 3..a as usize * 3 + 3]);
        }
    }
}
