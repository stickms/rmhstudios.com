//! The physics sim: obamify's `morph_sim` (design 7.4). One `step` is one reference `update`.
//!
//! Layout: positions are one contiguous `f32` array indexed by SOURCE cell (the renderer reads it). Each step
//! counting-sorts the cells into the bin grid and copies position, velocity and stroke into bin order, so the 3x3
//! neighbor scan reads three contiguous runs; every cell then reads that snapshot and writes only its own state.
//! The reference accumulates acceleration in a field that is zero at the start of every update, so it is a local.
//!
//! The scan is two passes per cell because the distance test is unpredictable (about one candidate in four is in
//! range): the first pass records the in-range slots without branching on the outcome, the second does the force
//! arithmetic over just those, in the same order the reference visits them, so the float results are identical.

use crate::consts::*;
use crate::rng::SplitMix64;

#[derive(Clone, Copy)]
struct Cell {
    vx: f32,
    vy: f32,
    /// Where the cell is heading in the current direction.
    dx: f32,
    dy: f32,
    dst_force: f32,
    age: u32,
    stroke: u32,
}

/// A cell's state at the start of a step, stored in bin order.
#[derive(Clone, Copy)]
struct Slot {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    stroke: u32,
}

pub struct Sim {
    n: usize,
    cells: usize,
    space: f32,
    /// Side of one cell in sim units (the reference's `pixel_size`).
    cell_size: f32,
    pos: Vec<f32>,
    state: Vec<Cell>,
    /// Forward destination by source cell, independent of the play direction.
    target: Vec<f32>,
    /// Mean distance to destination at the last `prepare_play`.
    baseline: f64,
    bin_of: Vec<u32>,
    /// Each cell's bin column and row before clamping (capped at `n`), as the reference derives them.
    raw_cr: Vec<(u16, u16)>,
    /// Offsets of every bin in `slots`, `cells + 2` entries (see `bin`).
    bin_start: Vec<u32>,
    slot_of: Vec<u32>,
    slots: Vec<Slot>,
}

/// In-range neighbors recorded per pass; a bin run longer than this is scanned in pieces.
const NEAR_CAP: usize = 32;

/// What the neighbors of one cell add up to.
struct Pull {
    ax: f32,
    ay: f32,
    avg_x: f32,
    avg_y: f32,
    count: f32,
}

/// The reference's `apply_neighbour_force`, stroke attraction and alignment sums for each slot of `near`, in order.
/// Pairs at or beyond `personal` have a non-positive weight in the reference and contribute nothing.
#[inline(always)]
fn accumulate(near: &[u32], slots: &[Slot], x: f32, y: f32, personal: f32, stroke: u32, pull: &mut Pull) {
    for &idx in near {
        let o = &slots[idx as usize];
        let (ox, oy) = (o.x - x, o.y - y);
        let d = (ox * ox + oy * oy).sqrt();
        if d > 0.0 && d < personal {
            let weight = (1.0 / d) * (personal - d) / personal;
            pull.ax -= ox * weight;
            pull.ay -= oy * weight;
            if o.stroke == stroke {
                pull.ax += ox * weight * STROKE_ATTRACTION;
                pull.ay += oy * weight * STROKE_ATTRACTION;
            }
            pull.avg_x += o.vx * weight;
            pull.avg_y += o.vy * weight;
            pull.count += weight;
        } else if d == 0.0 {
            // Exactly on top of each other: the reference's random push, and no weight (its infinite weight would
            // poison every velocity it touches).
            let seed = (x.to_bits() as u64) ^ ((y.to_bits() as u64) << 32);
            let mut rng = SplitMix64::new(seed);
            pull.ax += (rng.next_unit() - 0.5) * COINCIDENT_NUDGE;
            pull.ay += (rng.next_unit() - 0.5) * COINCIDENT_NUDGE;
        }
    }
}

#[inline(always)]
fn factor_curve(x: f32) -> f32 {
    (x * x * x).min(FACTOR_CAP)
}

impl Sim {
    /// `n*n` cells at their home positions in a `space` x `space` square, identity assignment, dst_force 0.
    pub fn new(n: usize, space: f32) -> Self {
        let cells = n * n;
        let cell_size = space / n as f32;
        let mut pos = Vec::with_capacity(cells * 2);
        for i in 0..cells {
            pos.push(((i % n) as f32 + 0.5) * cell_size);
            pos.push(((i / n) as f32 + 0.5) * cell_size);
        }
        let state = (0..cells)
            .map(|i| Cell { vx: 0.0, vy: 0.0, dx: pos[i * 2], dy: pos[i * 2 + 1], dst_force: 0.0, age: 0, stroke: 0 })
            .collect();
        Self {
            n,
            cells,
            space,
            cell_size,
            target: pos.clone(),
            pos,
            state,
            baseline: 0.0,
            bin_of: vec![0; cells],
            raw_cr: vec![(0, 0); cells],
            bin_start: vec![0; cells + 2],
            slot_of: vec![0; cells],
            slots: vec![Slot { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, stroke: 0 }; cells],
        }
    }

    pub fn cells(&self) -> usize {
        self.cells
    }

    pub fn positions(&self) -> &[f32] {
        &self.pos
    }

    #[inline]
    fn home(&self, i: usize) -> (f32, f32) {
        (((i % self.n) as f32 + 0.5) * self.cell_size, ((i / self.n) as f32 + 0.5) * self.cell_size)
    }

    /// Each cell's destination becomes its target-cell center and its velocity is zeroed; position, age, stroke id
    /// and dst_force stay. Entries that are not cell indices are skipped.
    pub fn set_assignments(&mut self, assignments: &[u32]) {
        for (dst_idx, &src) in assignments.iter().enumerate().take(self.cells) {
            let src = src as usize;
            if src >= self.cells {
                continue;
            }
            let (tx, ty) = self.home(dst_idx);
            self.target[src * 2] = tx;
            self.target[src * 2 + 1] = ty;
            let c = &mut self.state[src];
            c.dx = tx;
            c.dy = ty;
            c.vx = 0.0;
            c.vy = 0.0;
        }
    }

    pub fn set_dst_force(&mut self, force: f32) {
        for c in &mut self.state {
            c.dst_force = force;
        }
    }

    /// Drawing mode: a painted cell restarts its age and takes the stroke's force and id.
    pub fn paint(&mut self, index: usize, dst_force: f32, stroke_id: u32) {
        if let Some(c) = self.state.get_mut(index) {
            c.age = 0;
            c.dst_force = dst_force;
            c.stroke = stroke_id;
        }
    }

    /// The reference's `reset_sim` + `prepare_play`: every cell at the start of the direction, at rest and age 0.
    pub fn prepare_play(&mut self, reverse: bool) {
        for i in 0..self.cells {
            let (hx, hy) = self.home(i);
            let (tx, ty) = (self.target[i * 2], self.target[i * 2 + 1]);
            let ((sx, sy), (ex, ey)) = if reverse { ((tx, ty), (hx, hy)) } else { ((hx, hy), (tx, ty)) };
            self.pos[i * 2] = sx;
            self.pos[i * 2 + 1] = sy;
            let c = &mut self.state[i];
            c.dx = ex;
            c.dy = ey;
            c.vx = 0.0;
            c.vy = 0.0;
            c.age = 0;
        }
        self.baseline = self.mean_distance();
    }

    fn mean_distance(&self) -> f64 {
        let mut sum = 0.0f64;
        for (p, c) in self.pos.chunks_exact(2).zip(&self.state) {
            let (dx, dy) = (c.dx - p[0], c.dy - p[1]);
            sum += (dx * dx + dy * dy).sqrt() as f64;
        }
        sum / self.cells as f64
    }

    /// 1 - mean distance / baseline, clamped to 0..1; 1 when the baseline was 0.
    pub fn progress(&self) -> f32 {
        if self.baseline <= 0.0 {
            return 1.0;
        }
        (1.0 - self.mean_distance() / self.baseline).clamp(0.0, 1.0) as f32
    }

    /// Advance `steps` steps; returns the rest metric after the last one.
    pub fn step(&mut self, steps: u32) -> f32 {
        for _ in 0..steps {
            self.step_once();
        }
        self.rest_metric()
    }

    /// The larger of the largest stored speed and the largest distance to destination.
    pub fn rest_metric(&self) -> f32 {
        let mut worst = 0.0f32;
        for (p, c) in self.pos.chunks_exact(2).zip(&self.state) {
            let speed = (c.vx * c.vx + c.vy * c.vy).sqrt();
            let (dx, dy) = (c.dx - p[0], c.dy - p[1]);
            let dist = (dx * dx + dy * dy).sqrt();
            worst = worst.max(speed).max(dist);
        }
        worst
    }

    /// Move every cell the fraction `k` (clamped to 0..1) of the way to its source position at rest; returns the
    /// largest remaining distance. A step too small to move a coordinate lands it, so the distance always falls to
    /// exactly 0.
    pub fn return_step(&mut self, k: f32) -> f32 {
        let k = if k.is_nan() { 0.0 } else { k.clamp(0.0, 1.0) };
        let mut worst = 0.0f32;
        for i in 0..self.cells {
            let (hx, hy) = self.home(i);
            let (x, y) = (self.pos[i * 2], self.pos[i * 2 + 1]);
            let (nx, ny) = if k >= 1.0 {
                (hx, hy)
            } else if k > 0.0 {
                let mx = x + (hx - x) * k;
                let my = y + (hy - y) * k;
                (if mx == x { hx } else { mx }, if my == y { hy } else { my })
            } else {
                (x, y)
            };
            self.pos[i * 2] = nx;
            self.pos[i * 2 + 1] = ny;
            let c = &mut self.state[i];
            c.vx = 0.0;
            c.vy = 0.0;
            let (rx, ry) = (hx - nx, hy - ny);
            worst = worst.max((rx * rx + ry * ry).sqrt());
        }
        worst
    }

    /// Counting sort of the cells into bins, plus the bin-ordered snapshot of their state.
    fn bin(&mut self) {
        let n = self.n;
        let ps = self.cell_size;
        self.bin_start.fill(0);
        let bin_start = &mut self.bin_start[..];
        for ((p, cr), bin_of) in self.pos.chunks_exact(2).zip(&mut self.raw_cr).zip(&mut self.bin_of) {
            let col = (p[0] / ps) as usize;
            let row = (p[1] / ps) as usize;
            *cr = (col.min(n) as u16, row.min(n) as u16);
            let b = row.min(n - 1) * n + col.min(n - 1);
            *bin_of = b as u32;
            // Counts go one bin further along so the scatter below can use the offset itself as its cursor.
            bin_start[b + 2] += 1;
        }
        let mut run = 0u32;
        for s in bin_start.iter_mut() {
            run += *s;
            *s = run;
        }
        let slots = &mut self.slots[..];
        for (((p, c), &b), slot_of) in
            self.pos.chunks_exact(2).zip(&self.state).zip(&self.bin_of).zip(&mut self.slot_of)
        {
            let cursor = &mut bin_start[b as usize + 1];
            let slot = *cursor as usize;
            *cursor += 1;
            *slot_of = slot as u32;
            slots[slot] = Slot { x: p[0], y: p[1], vx: c.vx, vy: c.vy, stroke: c.stroke };
        }
    }

    fn step_once(&mut self) {
        self.bin();
        let n = self.n;
        let space = self.space;
        let ps = self.cell_size;
        let personal = ps * PERSONAL_SPACE;
        // The cheap squared test only has to be sure a pair is out of range; the margin keeps it from disagreeing
        // with the exact `d < personal` of `accumulate` at the boundary.
        let skip_sq = personal * personal * 1.0001;
        let wall = ps * PERSONAL_SPACE * WALL_MARGIN_FACTOR;
        let wall_hi = space - wall;
        let slots = &mut self.slots[..];
        let bin_start = &self.bin_start[..];
        let mut near = [0u32; NEAR_CAP + 1];

        for (((pos, c), cr), &my_slot) in
            self.pos.chunks_exact_mut(2).zip(self.state.iter_mut()).zip(&self.raw_cr).zip(&self.slot_of)
        {
            let (x, y) = (pos[0], pos[1]);
            let my_slot = my_slot as usize;
            let mut pull = Pull { ax: 0.0, ay: 0.0, avg_x: 0.0, avg_y: 0.0, count: 0.0 };

            if x < wall {
                pull.ax += (wall - x) / wall;
            } else if x > wall_hi {
                pull.ax -= (x - wall_hi) / wall;
            }
            if y < wall {
                pull.ay += (wall - y) / wall;
            } else if y > wall_hi {
                pull.ay -= (y - wall_hi) / wall;
            }

            let elapsed = c.age as f32 / AGE_RATE;
            let factor = if c.dst_force == 0.0 { ZERO_FORCE_FACTOR } else { factor_curve(elapsed * c.dst_force) };
            let (ddx, ddy) = (c.dx - x, c.dy - y);
            let dist = (ddx * ddx + ddy * ddy).sqrt();
            pull.ax += (ddx * dist * factor) / space;
            pull.ay += (ddy * dist * factor) / space;

            // The reference's 3x3 bin scan around the truncated bin of the cell: it never reads a bin whose index
            // reaches the grid side (so the last row and column of bins are never visited) and skips row and
            // column 0 as a left/top neighbor of itself. Each row of bins is one contiguous run of slots.
            let (col, row) = (cr.0 as usize, cr.1 as usize);
            if col < n && row < n {
                let c_lo = usize::from(col == 0);
                let c_hi = (n - 1 - col).min(2);
                let r_lo = usize::from(row == 0);
                let r_hi = (n - 1 - row).min(2);
                // The cell must not see itself: park it out of range while its neighbors are scanned.
                let own_x = slots[my_slot].x;
                slots[my_slot].x = f32::INFINITY;
                let mut m = 0;
                for nrow in (row + r_lo - 1)..=(row + r_hi - 1) {
                    let first = bin_start[nrow * n + col + c_lo - 1] as usize;
                    let last = bin_start[nrow * n + col + c_hi] as usize;
                    if m + (last - first) > NEAR_CAP {
                        accumulate(&near[..m], slots, x, y, personal, c.stroke, &mut pull);
                        m = 0;
                    }
                    if last - first <= NEAR_CAP {
                        for (k, o) in slots[first..last].iter().enumerate() {
                            let (ox, oy) = (o.x - x, o.y - y);
                            near[m] = (first + k) as u32;
                            m += usize::from(ox * ox + oy * oy < skip_sq);
                        }
                    } else {
                        for (start, piece) in (first..last).step_by(NEAR_CAP).zip(slots[first..last].chunks(NEAR_CAP)) {
                            for (k, o) in piece.iter().enumerate() {
                                let (ox, oy) = (o.x - x, o.y - y);
                                near[m] = (start + k) as u32;
                                m += usize::from(ox * ox + oy * oy < skip_sq);
                            }
                            accumulate(&near[..m], slots, x, y, personal, c.stroke, &mut pull);
                            m = 0;
                        }
                    }
                }
                accumulate(&near[..m], slots, x, y, personal, c.stroke, &mut pull);
                slots[my_slot].x = own_x;
            }
            if pull.count > 0.0 {
                pull.avg_x /= pull.count;
                pull.avg_y /= pull.count;
                pull.ax += (pull.avg_x - c.vx) * ALIGNMENT_FACTOR;
                pull.ay += (pull.avg_y - c.vy) * ALIGNMENT_FACTOR;
            }

            let mut vx = c.vx + pull.ax;
            let mut vy = c.vy + pull.ay;
            vx *= DAMPING;
            vy *= DAMPING;
            pos[0] = x + vx.clamp(-MAX_VELOCITY, MAX_VELOCITY);
            pos[1] = y + vy.clamp(-MAX_VELOCITY, MAX_VELOCITY);
            c.vx = vx;
            c.vy = vy;
            c.age += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cell size 8, the same scale as 128 cells in 1024 units.
    const SPACE16: f32 = 128.0;
    const IDLE_FORCE: f32 = 0.2;

    fn max_home_error(sim: &Sim) -> f32 {
        let mut worst = 0.0f32;
        for i in 0..sim.cells {
            let (hx, hy) = sim.home(i);
            worst = worst.max((sim.pos[i * 2] - hx).abs()).max((sim.pos[i * 2 + 1] - hy).abs());
        }
        worst
    }

    fn identity(n: usize) -> Vec<u32> {
        (0..(n * n) as u32).collect()
    }

    fn reversed(n: usize) -> Vec<u32> {
        (0..(n * n) as u32).map(|t| (n * n) as u32 - 1 - t).collect()
    }

    #[test]
    fn rest_stays_at_rest() {
        let mut sim = Sim::new(16, SPACE16);
        sim.set_assignments(&identity(16));
        sim.prepare_play(false);
        for _ in 0..600 {
            sim.step(1);
            assert!(max_home_error(&sim) < 1e-3);
        }
    }

    #[test]
    fn reversed_rows_settle() {
        let n = 16;
        let mut sim = Sim::new(n, SPACE16);
        let assign: Vec<u32> = (0..n * n).map(|t| ((n - 1 - t / n) * n + t % n) as u32).collect();
        sim.set_assignments(&assign);
        sim.set_dst_force(APP_DST_FORCE);
        sim.prepare_play(false);
        let mut metric = f32::MAX;
        for _ in 0..30 {
            metric = sim.step(100);
        }
        assert!(metric < 0.5, "rest metric {metric}");
        assert!(sim.progress() > 0.99);
    }

    #[test]
    fn coincident_cells_stay_finite() {
        let mut sim = Sim::new(16, SPACE16);
        sim.set_assignments(&identity(16));
        sim.prepare_play(false);
        let (x, y) = (sim.pos[2 * 17], sim.pos[2 * 17 + 1]);
        sim.pos[2 * 18] = x;
        sim.pos[2 * 18 + 1] = y;
        sim.step(10);
        assert!(sim.positions().iter().all(|v| v.is_finite()));
        assert!(sim.state.iter().all(|c| c.vx.is_finite() && c.vy.is_finite()));
    }

    #[test]
    fn return_step_converges_monotonically() {
        let n = 16;
        let mut sim = Sim::new(n, SPACE16);
        sim.set_assignments(&reversed(n));
        sim.set_dst_force(IDLE_FORCE);
        sim.prepare_play(false);
        sim.step(200);
        let mut last = f32::MAX;
        let mut steps = 0;
        loop {
            let d = sim.return_step(0.22);
            assert!(d < last, "{d} did not fall below {last}");
            if d == 0.0 {
                break;
            }
            last = d;
            steps += 1;
            assert!(steps < 400, "did not converge");
        }
        assert_eq!(max_home_error(&sim), 0.0);
    }

    #[test]
    fn return_step_zero_only_stops_the_cells() {
        let n = 16;
        let mut sim = Sim::new(n, SPACE16);
        sim.set_assignments(&reversed(n));
        sim.set_dst_force(APP_DST_FORCE);
        sim.prepare_play(false);
        sim.step(50);
        let before = sim.positions().to_vec();
        let d = sim.return_step(0.0);
        assert!(d > 0.0);
        assert_eq!(before, sim.positions());
        assert!(sim.state.iter().all(|c| c.vx == 0.0 && c.vy == 0.0));
        assert_eq!(sim.return_step(f32::NAN), d);
    }

    #[test]
    fn return_step_one_snaps() {
        let n = 16;
        let mut sim = Sim::new(n, SPACE16);
        sim.set_assignments(&reversed(n));
        sim.set_dst_force(APP_DST_FORCE);
        sim.prepare_play(false);
        sim.step(100);
        assert_eq!(sim.return_step(1.0), 0.0);
        assert_eq!(max_home_error(&sim), 0.0);
        assert!(sim.state.iter().all(|c| c.vx == 0.0 && c.vy == 0.0));
    }

    #[test]
    fn progress_starts_at_zero_and_is_one_without_distance() {
        let n = 16;
        let mut sim = Sim::new(n, SPACE16);
        sim.set_assignments(&reversed(n));
        sim.prepare_play(false);
        assert_eq!(sim.progress(), 0.0);
        sim.set_assignments(&identity(n));
        sim.prepare_play(false);
        assert_eq!(sim.progress(), 1.0);
    }

    #[test]
    fn reverse_starts_at_targets_and_heads_home() {
        let n = 16;
        let mut sim = Sim::new(n, SPACE16);
        sim.set_assignments(&reversed(n));
        sim.prepare_play(true);
        // Source cell 0 sits on target cell 255 and heads to its own home.
        let (hx, hy) = sim.home(n * n - 1);
        assert_eq!((sim.pos[0], sim.pos[1]), (hx, hy));
        let (h0x, h0y) = sim.home(0);
        assert_eq!((sim.state[0].dx, sim.state[0].dy), (h0x, h0y));
    }

    #[test]
    fn set_assignments_keeps_position_age_stroke_force() {
        let n = 16;
        let mut sim = Sim::new(n, SPACE16);
        sim.set_dst_force(0.3);
        sim.paint(5, 0.07, 9);
        sim.step(3);
        let pos5 = (sim.pos[10], sim.pos[11]);
        let age5 = sim.state[5].age;
        sim.state[5].vx = 2.0;
        sim.set_assignments(&identity(n));
        assert_eq!((sim.pos[10], sim.pos[11]), pos5);
        assert_eq!(sim.state[5].age, age5);
        assert_eq!(sim.state[5].stroke, 9);
        assert_eq!(sim.state[5].dst_force, 0.07);
        assert_eq!(sim.state[5].vx, 0.0);
    }

    /// A literal transcription of the reference `update` (Vec of Vec bins, field accumulators), used to check the
    /// restructured step. Cells never coincide in the test, so the nudge branch is not exercised.
    #[allow(clippy::needless_range_loop)]
    fn reference_update(sim: &mut Sim) {
        let grid = (sim.cells as f32).sqrt();
        let ps = sim.space / grid;
        let mut bins = vec![vec![]; sim.cells];
        for i in 0..sim.cells {
            let x = sim.pos[i * 2] / ps;
            let y = sim.pos[i * 2 + 1] / ps;
            let index =
                (y.floor().clamp(0.0, grid - 1.0) * grid) as usize + (x.floor().clamp(0.0, grid - 1.0) as usize);
            bins[index].push(i);
        }
        let mut acc = vec![(0.0f32, 0.0f32); sim.cells];
        let personal = ps * PERSONAL_SPACE;
        for i in 0..sim.cells {
            let (x, y) = (sim.pos[i * 2], sim.pos[i * 2 + 1]);
            let wallm = ps * PERSONAL_SPACE * 0.5;
            let a = &mut acc[i];
            if x < wallm {
                a.0 += (wallm - x) / wallm;
            } else if x > sim.space - wallm {
                a.0 -= (x - (sim.space - wallm)) / wallm;
            }
            if y < wallm {
                a.1 += (wallm - y) / wallm;
            } else if y > sim.space - wallm {
                a.1 -= (y - (sim.space - wallm)) / wallm;
            }
            let c = sim.state[i];
            let elapsed = c.age as f32 / 60.0;
            let factor = if c.dst_force == 0.0 { 0.1 } else { factor_curve(elapsed * c.dst_force) };
            let (dx, dy) = (c.dx - x, c.dy - y);
            let dist = (dx * dx + dy * dy).sqrt();
            a.0 += (dx * dist * factor) / sim.space;
            a.1 += (dy * dist * factor) / sim.space;
        }
        for i in 0..sim.cells {
            let (x, y) = (sim.pos[i * 2], sim.pos[i * 2 + 1]);
            let col = (x / ps) as usize;
            let row = (y / ps) as usize;
            let (mut avx, mut avy, mut count) = (0.0f32, 0.0f32, 0.0f32);
            for dy in 0..=2usize {
                for dx in 0..=2usize {
                    if col + dx == 0 || row + dy == 0 || col + dx >= grid as usize || row + dy >= grid as usize {
                        continue;
                    }
                    let nindex = (row + dy - 1) * (grid as usize) + (col + dx - 1);
                    for &o in &bins[nindex] {
                        if o == i {
                            continue;
                        }
                        let (ox, oy) = (sim.pos[o * 2] - x, sim.pos[o * 2 + 1] - y);
                        let d = (ox * ox + oy * oy).sqrt();
                        let weight = (1.0 / d) * (personal - d) / personal;
                        if d > 0.0 && d < personal {
                            acc[i].0 -= ox * weight;
                            acc[i].1 -= oy * weight;
                        }
                        let w = weight.max(0.0);
                        if sim.state[i].stroke == sim.state[o].stroke {
                            acc[i].0 += ox * w * 0.8;
                            acc[i].1 += oy * w * 0.8;
                        }
                        avx += sim.state[o].vx * w;
                        avy += sim.state[o].vy * w;
                        count += w;
                    }
                }
            }
            if count > 0.0 {
                avx /= count;
                avy /= count;
                acc[i].0 += (avx - sim.state[i].vx) * 0.8;
                acc[i].1 += (avy - sim.state[i].vy) * 0.8;
            }
        }
        for i in 0..sim.cells {
            let c = &mut sim.state[i];
            c.vx += acc[i].0;
            c.vy += acc[i].1;
            c.vx *= 0.97;
            c.vy *= 0.97;
            sim.pos[i * 2] += c.vx.clamp(-6.0, 6.0);
            sim.pos[i * 2 + 1] += c.vy.clamp(-6.0, 6.0);
            c.age += 1;
        }
    }

    #[test]
    fn matches_a_literal_transcription_of_the_reference() {
        let n = 16;
        let mut rng = SplitMix64::new(99);
        let mut assign = identity(n);
        for i in (1..assign.len()).rev() {
            assign.swap(i, (rng.next() % (i as u64 + 1)) as usize);
        }
        let build = || {
            let mut sim = Sim::new(n, SPACE16);
            sim.set_assignments(&assign);
            sim.set_dst_force(APP_DST_FORCE);
            sim.paint(3, 0.2, 1);
            sim.paint(4, 0.2, 1);
            sim.prepare_play(false);
            sim
        };
        let (mut fast, mut slow) = (build(), build());
        for step in 0..120 {
            fast.step_once();
            reference_update(&mut slow);
            assert_eq!(fast.pos, slow.pos, "step {step}");
        }
    }

    #[test]
    fn a_crowded_bin_matches_the_reference_too() {
        // More cells in one neighborhood than a single in-range pass records, scattered with no two coincident.
        let n = 16;
        let mut rng = SplitMix64::new(5);
        let build = |rng: &mut SplitMix64| {
            let mut sim = Sim::new(n, SPACE16);
            sim.set_assignments(&identity(n));
            sim.set_dst_force(APP_DST_FORCE);
            sim.prepare_play(false);
            for i in 0..90 {
                sim.pos[i * 2] = 60.0 + rng.next_unit() * 7.0;
                sim.pos[i * 2 + 1] = 60.0 + rng.next_unit() * 7.0;
            }
            sim
        };
        let mut a = build(&mut rng);
        let mut b = Sim::new(n, SPACE16);
        b.pos.clone_from(&a.pos);
        b.set_assignments(&identity(n));
        b.set_dst_force(APP_DST_FORCE);
        b.prepare_play(false);
        b.pos.clone_from(&a.pos);
        for step in 0..40 {
            a.step_once();
            reference_update(&mut b);
            assert_eq!(a.pos, b.pos, "step {step}");
        }
    }

    #[test]
    fn binning_is_complete() {
        let mut sim = Sim::new(16, SPACE16);
        sim.bin();
        let mut seen = vec![false; 256];
        for i in 0..256 {
            let s = sim.slot_of[i] as usize;
            assert!(!seen[s]);
            seen[s] = true;
        }
        assert_eq!(sim.bin_start[256] as usize, 256);
        assert_eq!(sim.bin_start[0], 0);
    }
}
