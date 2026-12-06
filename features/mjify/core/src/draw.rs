//! The drawing solver: obamify's `drawing_process_genetic` (design 7.5), one generation per `step`, always on the
//! 128 grid. Kept as the reference has it: each cell's cached cost is set once at the start (blank canvas plus the
//! stroke reward) and refreshed only when that cell swaps, while candidate costs read the live colors; the stroke
//! reward is read before the swap and stroke 0 counts as a stroke; the swap range is the constant `DRAW_RANGE`.

use crate::consts::*;
use crate::cost::heuristic;
use crate::rng::SplitMix64;

const SIDE: usize = DRAW_SIDE;
const CELLS: usize = SIDE * SIDE;
const BLANK: [u8; 3] = [255, 255, 255];

/// The source cell sitting on a place, its cached cost and its live color.
#[derive(Clone, Copy)]
struct Place {
    h: i64,
    src: u32,
    rgb: [u8; 3],
}

#[derive(Clone, Copy)]
struct Target {
    rgb: [u8; 3],
    w: u8,
}

pub struct DrawSolver {
    prox: i64,
    places: Vec<Place>,
    /// Stroke id of the source cell on each place, refreshed from the caller at the start of a step.
    stroke_at: Vec<u32>,
    tgt: Vec<Target>,
    rng: SplitMix64,
    assign: Vec<u32>,
}

#[inline(always)]
fn xy(i: usize) -> (u16, u16) {
    ((i % SIDE) as u16, (i / SIDE) as u16)
}

impl DrawSolver {
    /// `tgt`: 128*128*3 RGB. `weights`: 128*128. Identity assignment on a blank canvas.
    pub fn new(tgt: &[u8], weights: &[u8], prox: i32, seed: u32) -> Self {
        let prox = prox as i64;
        let targets: Vec<Target> =
            (0..CELLS).map(|i| Target { rgb: [tgt[i * 3], tgt[i * 3 + 1], tgt[i * 3 + 2]], w: weights[i] }).collect();
        let places = (0..CELLS)
            .map(|i| {
                let p = xy(i);
                let h = heuristic(p, p, BLANK, targets[i].rgb, targets[i].w as i64, prox) + STROKE_REWARD;
                Place { h, src: i as u32, rgb: BLANK }
            })
            .collect();
        Self {
            prox,
            places,
            stroke_at: vec![0; CELLS],
            tgt: targets,
            rng: SplitMix64::new(seed as u64),
            assign: (0..CELLS as u32).collect(),
        }
    }

    /// STROKE_REWARD when a 4-neighbor of `new_pos` holds a cell of the same stroke as the cell on `old_pos`.
    #[inline(always)]
    fn reward(stroke_at: &[u32], new_pos: usize, old_pos: usize) -> i64 {
        let id = stroke_at[old_pos];
        let (x, y) = (new_pos % SIDE, new_pos / SIDE);
        if (y > 0 && stroke_at[new_pos - SIDE] == id)
            || (x > 0 && stroke_at[new_pos - 1] == id)
            || (x + 1 < SIDE && stroke_at[new_pos + 1] == id)
            || (y + 1 < SIDE && stroke_at[new_pos + SIDE] == id)
        {
            STROKE_REWARD
        } else {
            0
        }
    }

    /// One generation. `colors`: live painted RGB by source cell. `strokes`: stroke id by source cell.
    /// Returns the number of swaps.
    pub fn step(&mut self, colors: &[u8], strokes: &[u32]) -> u32 {
        for (pl, sa) in self.places.iter_mut().zip(self.stroke_at.iter_mut()) {
            let s = pl.src as usize;
            pl.rgb = [colors[s * 3], colors[s * 3 + 1], colors[s * 3 + 2]];
            *sa = strokes[s];
        }
        let md = DRAW_RANGE as i32;
        let range = 2 * DRAW_RANGE + 1;
        let limit = SIDE as i32 - 1;
        let prox = self.prox;
        let places = &mut self.places[..];
        let stroke_at = &mut self.stroke_at[..];
        let tgt = &self.tgt[..];
        let mut rng = self.rng.clone();
        let mut swaps = 0u32;
        for _ in 0..DRAW_SWAPS_PER_PIXEL as usize * CELLS {
            let z = rng.next();
            let a = (((z >> 32) * CELLS as u64) >> 32) as usize;
            let dx = ((((z & 0xFFFF) as u32 * range) >> 16) as i32) - md;
            let dy = (((((z >> 16) & 0xFFFF) as u32 * range) >> 16) as i32) - md;
            let (ax, ay) = (a % SIDE, a / SIDE);
            let bx = (ax as i32 + dx).clamp(0, limit) as usize;
            let by = (ay as i32 + dy).clamp(0, limit) as usize;
            let b = by * SIDE + bx;

            let (pa, pb) = (places[a], places[b]);
            let (ta, tb) = (tgt[a], tgt[b]);
            let a_pos = xy(pa.src as usize);
            let b_pos = xy(pb.src as usize);
            let a_on_b = heuristic(a_pos, (bx as u16, by as u16), pa.rgb, tb.rgb, tb.w as i64, prox)
                + Self::reward(stroke_at, b, a);
            let b_on_a = heuristic(b_pos, (ax as u16, ay as u16), pb.rgb, ta.rgb, ta.w as i64, prox)
                + Self::reward(stroke_at, a, b);
            if (pa.h - b_on_a) + (pb.h - a_on_b) > 0 {
                places[a] = Place { h: b_on_a, ..pb };
                places[b] = Place { h: a_on_b, ..pa };
                stroke_at.swap(a, b);
                swaps += 1;
            }
        }
        self.rng = rng;
        swaps
    }

    /// Target cell -> source cell.
    pub fn assignments(&mut self) -> &[u32] {
        for (a, p) in self.assign.iter_mut().zip(&self.places) {
            *a = p.src;
        }
        &self.assign
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::fixtures::is_permutation;

    fn half_and_half() -> (Vec<u8>, Vec<u8>) {
        // Target: the top half black, the bottom half white.
        let mut tgt = vec![255u8; CELLS * 3];
        for v in &mut tgt[..CELLS * 3 / 2] {
            *v = 0;
        }
        (tgt, vec![255u8; CELLS])
    }

    #[test]
    fn black_sources_move_onto_black_targets() {
        let (tgt, weights) = half_and_half();
        let mut solver = DrawSolver::new(&tgt, &weights, 0, 12345);
        // Black paint on the left half's sources, blank elsewhere.
        let mut colors = vec![255u8; CELLS * 3];
        let mut black = vec![false; CELLS];
        for i in 0..CELLS {
            if i % SIDE < SIDE / 2 {
                colors[i * 3..i * 3 + 3].fill(0);
                black[i] = true;
            }
        }
        let strokes = vec![0u32; CELLS];
        let on_black = |a: &[u32]| (0..CELLS / 2).filter(|&t| black[a[t] as usize]).count();
        let before = on_black(solver.assignments());
        for _ in 0..20 {
            solver.step(&colors, &strokes);
            assert!(is_permutation(solver.assignments()));
        }
        let after = on_black(solver.assignments());
        let total_black = black.iter().filter(|&&b| b).count();
        assert!(after > before, "{before} -> {after}");
        assert!(after * 2 > total_black, "only {after} of {total_black} black sources on black targets");
    }

    #[test]
    fn reward_sees_same_stroke_neighbors_including_itself() {
        let mut strokes = vec![0u32; CELLS];
        strokes[5 * SIDE + 5] = 7;
        strokes[5 * SIDE + 6] = 7;
        // The cell on (5, 5) moving to (6, 5) counts itself as that place's neighbor: it has not left yet.
        assert_eq!(DrawSolver::reward(&strokes, 5 * SIDE + 6, 5 * SIDE + 5), STROKE_REWARD);
        // A stroke-7 cell moving next to nothing of stroke 7 earns nothing.
        assert_eq!(DrawSolver::reward(&strokes, 20 * SIDE + 20, 5 * SIDE + 5), 0);
        // Stroke 0 counts as a stroke.
        assert_eq!(DrawSolver::reward(&strokes, 0, 1), STROKE_REWARD);
        // Corners have no neighbors outside the grid.
        let mut lone = vec![1u32; CELLS];
        lone[0] = 9;
        assert_eq!(DrawSolver::reward(&lone, 0, 0), 0);
    }

    #[test]
    fn deterministic() {
        let (tgt, weights) = half_and_half();
        let colors = vec![200u8; CELLS * 3];
        let strokes = vec![0u32; CELLS];
        let run = || {
            let mut s = DrawSolver::new(&tgt, &weights, 13, 12345);
            s.step(&colors, &strokes);
            s.assignments().to_vec()
        };
        assert_eq!(run(), run());
    }
}
