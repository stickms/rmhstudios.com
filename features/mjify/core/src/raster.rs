//! Nearest-seed rasterizer for GIF frames (design 7.6): for every output pixel, the seed at the smallest exact
//! Euclidean distance (ties go to the lower seed index), found by scanning the seed bin grid in growing rings and
//! stopping once a ring cannot hold anything closer than the best seed so far.

/// Seeds counting-sorted into an `n` x `n` grid of bins of side `space / n`, in contiguous per-bin runs.
pub struct Rasterizer {
    n: usize,
    space: f32,
    bin: f32,
    bin_of: Vec<u32>,
    /// Run offsets of every bin, `n * n + 2` entries (see `build`).
    bin_start: Vec<u32>,
    ids: Vec<u32>,
    xs: Vec<f32>,
    ys: Vec<f32>,
    col_bin: Vec<u32>,
}

impl Rasterizer {
    pub fn new(n: usize, space: f32) -> Self {
        let cells = n * n;
        Self {
            n,
            space,
            bin: space / n as f32,
            bin_of: vec![0; cells],
            bin_start: vec![0; cells + 2],
            ids: vec![0; cells],
            xs: vec![0.0; cells],
            ys: vec![0.0; cells],
            col_bin: Vec::new(),
        }
    }

    /// Sort `positions` (x, y per seed, `n * n` seeds) into the bin grid. Seeds outside the square land in the
    /// nearest edge bin, which keeps every ring's distance bound valid for pixels inside it.
    pub fn build(&mut self, positions: &[f32]) {
        let max_bin = self.n as f32 - 1.0;
        self.bin_start.fill(0);
        for (i, p) in positions.chunks_exact(2).enumerate() {
            let col = (p[0] / self.bin).floor().clamp(0.0, max_bin) as usize;
            let row = (p[1] / self.bin).floor().clamp(0.0, max_bin) as usize;
            let b = row * self.n + col;
            self.bin_of[i] = b as u32;
            // Counts sit one bin further along so the scatter can use each bin's offset as its own cursor.
            self.bin_start[b + 2] += 1;
        }
        let mut run = 0u32;
        for s in &mut self.bin_start {
            run += *s;
            *s = run;
        }
        for (i, p) in positions.chunks_exact(2).enumerate() {
            let cursor = &mut self.bin_start[self.bin_of[i] as usize + 1];
            let slot = *cursor as usize;
            *cursor += 1;
            self.ids[slot] = i as u32;
            self.xs[slot] = p[0];
            self.ys[slot] = p[1];
        }
    }

    /// Fill `out` (`out_side` x `out_side`, row-major) with the nearest seed index of each pixel. Pixel (px, py) is
    /// the point `(px, py) * space / out_side`.
    pub fn nearest(&mut self, out_side: usize, out: &mut [u32]) {
        let n = self.n;
        let scale = self.space / out_side as f32;
        let max_bin = n as f32 - 1.0;
        self.col_bin.clear();
        self.col_bin.extend((0..out_side).map(|p| ((p as f32 * scale) / self.bin).floor().clamp(0.0, max_bin) as u32));
        for py in 0..out_side {
            let y = py as f32 * scale;
            let by = self.col_bin[py] as usize;
            let row_out = &mut out[py * out_side..(py + 1) * out_side];
            for (px, o) in row_out.iter_mut().enumerate() {
                *o = self.search(px as f32 * scale, y, self.col_bin[px] as usize, by);
            }
        }
    }

    #[inline(always)]
    fn scan(&self, row: usize, c0: usize, c1: usize, x: f32, y: f32, best: &mut (f32, u32)) {
        let first = self.bin_start[row * self.n + c0] as usize;
        let last = self.bin_start[row * self.n + c1 + 1] as usize;
        let (xs, ys, ids) = (&self.xs[first..last], &self.ys[first..last], &self.ids[first..last]);
        for ((&sx, &sy), &id) in xs.iter().zip(ys).zip(ids) {
            let (dx, dy) = (sx - x, sy - y);
            let d2 = dx * dx + dy * dy;
            if d2 < best.0 || (d2 == best.0 && id < best.1) {
                *best = (d2, id);
            }
        }
    }

    fn search(&self, x: f32, y: f32, bx: usize, by: usize) -> u32 {
        let n = self.n;
        let mut best = (f32::INFINITY, u32::MAX);
        // Rings 0 and 1 are the 3x3 block around the pixel's bin; they are always scanned.
        let (c0, c1) = (bx.saturating_sub(1), (bx + 1).min(n - 1));
        for row in by.saturating_sub(1)..=(by + 1).min(n - 1) {
            self.scan(row, c0, c1, x, y, &mut best);
        }
        // Seeds in ring r are at least (r - 1) bins away; the margin absorbs the rounding of the bin assignment.
        let margin = self.bin * 1e-4;
        for r in 2..n {
            let reach = (r - 1) as f32 * self.bin - margin;
            if reach * reach > best.0 {
                break;
            }
            let (c0, c1) = (bx.saturating_sub(r), (bx + r).min(n - 1));
            if by >= r {
                self.scan(by - r, c0, c1, x, y, &mut best);
            }
            if by + r < n {
                self.scan(by + r, c0, c1, x, y, &mut best);
            }
            let (r0, r1) = ((by + 1).saturating_sub(r), (by + r - 1).min(n - 1));
            if bx >= r {
                for row in r0..=r1 {
                    self.scan(row, bx - r, bx - r, x, y, &mut best);
                }
            }
            if bx + r < n {
                for row in r0..=r1 {
                    self.scan(row, bx + r, bx + r, x, y, &mut best);
                }
            }
        }
        best.1
    }
}

/// One-shot form of `Rasterizer`: `positions` holds `n * n` seeds, `out` is `out_side * out_side` indices.
pub fn nearest_seed_indices(positions: &[f32], n: usize, space: f32, out_side: usize, out: &mut [u32]) {
    let mut r = Rasterizer::new(n, space);
    r.build(positions);
    r.nearest(out_side, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::SplitMix64;

    fn brute(positions: &[f32], space: f32, out_side: usize) -> Vec<u32> {
        let scale = space / out_side as f32;
        let mut out = Vec::new();
        for py in 0..out_side {
            for px in 0..out_side {
                let (x, y) = (px as f32 * scale, py as f32 * scale);
                let mut best = (f32::INFINITY, u32::MAX);
                for (i, p) in positions.chunks_exact(2).enumerate() {
                    let (dx, dy) = (p[0] - x, p[1] - y);
                    let d2 = dx * dx + dy * dy;
                    if d2 < best.0 {
                        best = (d2, i as u32);
                    }
                }
                out.push(best.1);
            }
        }
        out
    }

    fn random_seeds(n: usize, space: f32, seed: u64, spread: f32) -> Vec<f32> {
        let mut rng = SplitMix64::new(seed);
        (0..n * n * 2).map(|_| (rng.next_unit() * (1.0 + 2.0 * spread) - spread) * space).collect()
    }

    #[test]
    fn equals_brute_force_on_random_seeds() {
        // 14 x 14 = 196 seeds (about 200); some runs let seeds wander outside the square.
        for (case, spread) in [(1u64, 0.0f32), (2, 0.0), (3, 0.1), (4, 0.3)] {
            let (n, space) = (14, 400.0);
            let positions = random_seeds(n, space, case, spread);
            let mut got = vec![0u32; 64 * 64];
            nearest_seed_indices(&positions, n, space, 64, &mut got);
            assert_eq!(got, brute(&positions, space, 64), "case {case}");
        }
    }

    #[test]
    fn equals_brute_force_on_clumped_and_tiny_grids() {
        for n in [2usize, 3, 8] {
            let space = 100.0;
            let mut positions = random_seeds(n, space, 40 + n as u64, 0.0);
            // Clump half of the seeds into one corner so most pixels are far from their own bin's seeds.
            for p in positions.chunks_exact_mut(2).take(n * n / 2) {
                p[0] *= 0.1;
                p[1] *= 0.1;
            }
            let mut got = vec![0u32; 32 * 32];
            nearest_seed_indices(&positions, n, space, 32, &mut got);
            assert_eq!(got, brute(&positions, space, 32), "n {n}");
        }
    }

    #[test]
    fn identical_seeds_pick_the_lowest_index() {
        let n = 4;
        let positions = vec![50.0f32; n * n * 2];
        let mut got = vec![9u32; 16 * 16];
        nearest_seed_indices(&positions, n, 100.0, 16, &mut got);
        assert!(got.iter().all(|&v| v == 0));
    }

    #[test]
    fn rebuild_reuses_buffers() {
        let (n, space) = (6, 60.0);
        let mut r = Rasterizer::new(n, space);
        for seed in 1..4 {
            let positions = random_seeds(n, space, seed, 0.0);
            r.build(&positions);
            let mut got = vec![0u32; 20 * 20];
            r.nearest(20, &mut got);
            assert_eq!(got, brute(&positions, space, 20));
        }
    }
}
