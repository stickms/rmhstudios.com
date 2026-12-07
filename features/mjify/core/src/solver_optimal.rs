//! The optimal solver: obamify's `process_optimal`, the Kuhn-Munkres loop of `pathfinding` inlined (design 7.3).
//! The matrix is never stored: `at(row, col)` is the negated placement cost of source `col` on target `row`.
//! `new` only keeps the input; the first `step` computes the starting labels (one pass over the whole matrix).

use crate::cost::heuristic;

const NONE: u32 = u32::MAX;

/// A cell's position and color; targets also carry their weight in `Optimal::weights`.
#[derive(Clone, Copy)]
struct Px {
    x: u16,
    y: u16,
    rgb: [u8; 3],
}

pub struct OptimalSolver {
    cells: usize,
    prox: i64,
    src: Vec<Px>,
    tgt: Vec<Px>,
    weights: Vec<i64>,
    labels_ready: bool,
    /// Rows (roots) matched so far.
    rows_done: usize,
    xy: Vec<u32>,
    yx: Vec<u32>,
    lx: Vec<i64>,
    ly: Vec<i64>,
    slack: Vec<i64>,
    slackx: Vec<u32>,
    alternating: Vec<u32>,
    /// The x nodes of the current alternating tree, in insertion order.
    tree: Vec<u32>,
    assign: Vec<u32>,
}

impl OptimalSolver {
    pub fn new(n: usize, src: &[u8], tgt: &[u8], weights: &[u8], prox: i32) -> Self {
        let cells = n * n;
        let px = |rgb: &[u8], i: usize| Px {
            x: (i % n) as u16,
            y: (i / n) as u16,
            rgb: [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]],
        };
        Self {
            cells,
            prox: prox as i64,
            src: (0..cells).map(|i| px(src, i)).collect(),
            tgt: (0..cells).map(|i| px(tgt, i)).collect(),
            weights: weights[..cells].iter().map(|&w| w as i64).collect(),
            labels_ready: false,
            rows_done: 0,
            xy: vec![NONE; cells],
            yx: vec![NONE; cells],
            lx: vec![0; cells],
            ly: vec![0; cells],
            slack: vec![0; cells],
            slackx: vec![0; cells],
            alternating: vec![NONE; cells],
            tree: Vec::with_capacity(cells),
            assign: vec![0; cells],
        }
    }

    #[inline(always)]
    fn at(&self, row: usize, col: usize) -> i64 {
        let t = &self.tgt[row];
        let s = &self.src[col];
        -heuristic((t.x, t.y), (s.x, s.y), t.rgb, s.rgb, self.weights[row], self.prox)
    }

    pub fn cells(&self) -> usize {
        self.cells
    }

    pub fn is_done(&self) -> bool {
        self.rows_done == self.cells
    }

    pub fn progress(&self) -> f32 {
        self.rows_done as f32 / self.cells as f32
    }

    /// Run `budget` rows (the first call also computes the starting labels). Returns whether the solve is complete.
    pub fn step(&mut self, budget: u32) -> bool {
        if !self.labels_ready {
            for row in 0..self.cells {
                let best = (0..self.cells).map(|col| self.at(row, col)).max().unwrap_or(0);
                self.lx[row] = best;
            }
            self.labels_ready = true;
        }
        let mut left = budget;
        while left > 0 && !self.is_done() {
            self.match_root(self.rows_done);
            self.rows_done += 1;
            left -= 1;
        }
        self.is_done()
    }

    /// Augment the matching by one root row.
    fn match_root(&mut self, root: usize) {
        let ny = self.cells;
        self.alternating.fill(NONE);
        self.tree.clear();
        self.tree.push(root as u32);
        for y in 0..ny {
            self.slack[y] = self.lx[root] + self.ly[y] - self.at(root, y);
        }
        self.slackx.fill(root as u32);

        let end = loop {
            let mut delta = i64::MAX;
            let mut x = 0u32;
            let mut y = 0usize;
            for (yy, (&alt, &sl)) in self.alternating.iter().zip(&self.slack).enumerate() {
                if alt == NONE && sl < delta {
                    delta = sl;
                    x = self.slackx[yy];
                    y = yy;
                }
            }
            if delta > 0 {
                for &xt in &self.tree {
                    self.lx[xt as usize] -= delta;
                }
                for ((&alt, ly), sl) in self.alternating.iter().zip(&mut self.ly).zip(&mut self.slack) {
                    if alt != NONE {
                        *ly += delta;
                    } else {
                        *sl -= delta;
                    }
                }
            }
            self.alternating[y] = x;
            if self.yx[y] == NONE {
                break y;
            }
            let xm = self.yx[y] as usize;
            self.tree.push(xm as u32);
            let lxm = self.lx[xm];
            for yy in 0..ny {
                if self.alternating[yy] == NONE {
                    let alt_slack = lxm + self.ly[yy] - self.at(xm, yy);
                    if self.slack[yy] > alt_slack {
                        self.slack[yy] = alt_slack;
                        self.slackx[yy] = xm as u32;
                    }
                }
            }
        };

        // Invert the edges along the augmenting path.
        let mut y = end as u32;
        while y != NONE {
            let x = self.alternating[y as usize] as usize;
            let previous = self.xy[x];
            self.yx[y as usize] = x as u32;
            self.xy[x] = y;
            y = previous;
        }
    }

    /// Target cell -> source cell. Targets not matched yet hold 0.
    pub fn assignments(&mut self) -> &[u32] {
        for (a, &y) in self.assign.iter_mut().zip(&self.xy) {
            *a = if y == NONE { 0 } else { y };
        }
        &self.assign
    }

    /// The image so far: target order, source colors (unmatched targets show source cell 0).
    pub fn preview(&self, out: &mut [u8]) {
        for (o, &y) in out.chunks_exact_mut(3).zip(&self.xy) {
            o.copy_from_slice(&self.src[if y == NONE { 0 } else { y as usize }].rgb);
        }
    }

    /// Cost of the matched targets; the rest count as source cell 0 like the assignment does.
    pub fn total_cost(&self) -> f64 {
        let mut sum = 0.0;
        for (row, &y) in self.xy.iter().enumerate() {
            sum -= self.at(row, if y == NONE { 0 } else { y as usize }) as f64;
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::fixtures::{is_permutation, rgb, weights};
    use crate::solver_fast::FastSolver;

    fn cost_of(s: &OptimalSolver, perm: &[usize]) -> i64 {
        perm.iter().enumerate().map(|(row, &col)| -s.at(row, col)).sum()
    }

    fn permutations(items: &mut Vec<usize>, k: usize, best: &mut i64, s: &OptimalSolver) {
        if k == items.len() {
            *best = (*best).min(cost_of(s, items));
            return;
        }
        for i in k..items.len() {
            items.swap(k, i);
            permutations(items, k + 1, best, s);
            items.swap(k, i);
        }
    }

    #[test]
    fn matches_brute_force_on_3x3() {
        for seed in 1..=4u64 {
            let mut s = OptimalSolver::new(3, &rgb(3, seed), &rgb(3, seed + 10), &weights(3, seed + 20), 13);
            while !s.step(4) {}
            let got = s.assignments().to_vec();
            assert!(is_permutation(&got));
            let got_cost = cost_of(&s, &got.iter().map(|&v| v as usize).collect::<Vec<_>>());
            let mut best = i64::MAX;
            permutations(&mut (0..9).collect(), 0, &mut best, &s);
            assert_eq!(got_cost, best, "seed {seed}");
            assert_eq!(s.total_cost() as i64, best);
        }
    }

    #[test]
    fn beats_or_ties_the_fast_solver_on_8x8() {
        let (src, tgt, w) = (rgb(8, 5), rgb(8, 6), weights(8, 7));
        let mut opt = OptimalSolver::new(8, &src, &tgt, &w, 13);
        while !opt.step(16) {}
        let mut fast = FastSolver::new(8, &src, &tgt, &w, 13, 64, 12345);
        while !fast.step(16) {}
        assert!(is_permutation(opt.assignments()));
        assert!(opt.total_cost() <= fast.total_cost());
    }

    #[test]
    fn progress_counts_rows_and_unmatched_targets_read_zero() {
        let mut s = OptimalSolver::new(4, &rgb(4, 1), &rgb(4, 2), &weights(4, 3), 13);
        assert_eq!(s.progress(), 0.0);
        assert!(!s.step(4));
        assert_eq!(s.progress(), 0.25);
        let a = s.assignments().to_vec();
        let matched = s.xy.iter().filter(|&&y| y != NONE).count();
        assert_eq!(matched, 4);
        assert!(a.iter().all(|&v| (v as usize) < 16));
        let unmatched: Vec<u32> = s.xy.iter().zip(&a).filter(|(&y, _)| y == NONE).map(|(_, &v)| v).collect();
        assert!(unmatched.iter().all(|&v| v == 0));
    }
}
