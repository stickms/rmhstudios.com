use super::{Blocker, ROAD_STEP_COST, adjacent_move, gap_move, walkable};
use crate::engine::ids::MoveKind;
use crate::engine::types::{PathStep, World};

pub struct PathResult {
    pub steps: Vec<PathStep>,
    pub cost: f64,
}

pub struct PathOptions<'a> {
    /// Stop once within this many tiles of the goal.
    pub stop_within: i64,
    pub max_expansions: usize,
    pub blocked: Blocker<'a>,
}

impl Default for PathOptions<'_> {
    fn default() -> Self {
        Self { stop_within: 0, max_expansions: 6000, blocked: None }
    }
}

pub const DIRS8: [(i64, i64); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
const GAPS: [(i64, i64); 4] = [(0, -2), (2, 0), (0, 2), (-2, 0)];

/// A min-heap over (f, h, tile): all three, so ties break the same way everywhere.
#[derive(Default)]
struct Heap(Vec<(f64, f64, usize)>);

impl Heap {
    fn less(&self, a: usize, b: usize) -> bool {
        let (a, b) = (self.0[a], self.0[b]);
        a.0 < b.0 || (a.0 == b.0 && (a.1 < b.1 || (a.1 == b.1 && a.2 < b.2)))
    }
    fn push(&mut self, one: (f64, f64, usize)) {
        self.0.push(one);
        let mut i = self.0.len() - 1;
        while i > 0 {
            let p = (i - 1) >> 1;
            if !self.less(i, p) {
                break;
            }
            self.0.swap(i, p);
            i = p;
        }
    }
    fn pop(&mut self) -> Option<usize> {
        if self.0.is_empty() {
            return None;
        }
        let top = self.0.swap_remove(0).2;
        let mut i = 0;
        loop {
            let (l, r) = (2 * i + 1, 2 * i + 2);
            let mut m = i;
            if l < self.0.len() && self.less(l, m) {
                m = l;
            }
            if r < self.0.len() && self.less(r, m) {
                m = r;
            }
            if m == i {
                break;
            }
            self.0.swap(i, m);
            i = m;
        }
        Some(top)
    }
}

/// The cheapest route on an open flat map.
pub fn octile(dx: i64, dz: i64) -> f64 {
    let (a, b) = (dx.abs(), dz.abs());
    a.max(b) as f64 + (std::f64::consts::SQRT_2 - 1.0) * a.min(b) as f64
}

/// The cheapest route from one tile to another under the movement rules, or None.
pub fn find_path(w: &World, from: (i64, i64), to: (i64, i64), opts: &PathOptions) -> Option<PathResult> {
    let n = w.size;
    let ((sx, sz), (gx, gz)) = (from, to);
    let in_map = |x: i64, z: i64| x >= 0 && z >= 0 && x < n && z < n;
    if !in_map(sx, sz) || !in_map(gx, gz) {
        return None;
    }
    // Starting on a blocked tile is allowed; the goal must be reachable if exact.
    if opts.stop_within == 0 && !walkable(w, gx, gz, opts.blocked) {
        return None;
    }
    let tiles = (n * n) as usize;
    let mut g = vec![f64::INFINITY; tiles];
    let mut parent = vec![usize::MAX; tiles];
    let mut kind = vec![MoveKind::Walk; tiles];
    let mut closed = vec![false; tiles];
    let start = (sz * n + sx) as usize;
    g[start] = 0.0;
    let mut heap = Heap::default();
    // Roads make a step cheaper than 1, so the straight-line estimate shrinks with them.
    let h_scale = if w.city.road_count > 0 { ROAD_STEP_COST } else { 1.0 };
    let h0 = octile(gx - sx, gz - sz) * h_scale;
    heap.push((h0, h0, start));
    let mut expansions = 0;
    while let Some(cur) = heap.pop() {
        if closed[cur] {
            continue;
        }
        closed[cur] = true;
        let (cx, cz) = (cur as i64 % n, cur as i64 / n);
        if (cx - gx).abs().max((cz - gz).abs()) <= opts.stop_within {
            let mut steps = Vec::new();
            let mut i = cur;
            while i != start {
                steps.push(PathStep { x: i as i64 % n, z: i as i64 / n, kind: kind[i] });
                i = parent[i];
            }
            steps.reverse();
            return Some(PathResult { steps, cost: g[cur] });
        }
        expansions += 1;
        if expansions > opts.max_expansions {
            return None;
        }
        for (gap, (dx, dz)) in DIRS8.iter().map(|d| (false, *d)).chain(GAPS.iter().map(|d| (true, *d))) {
            let (nx, nz) = (cx + dx, cz + dz);
            if !in_map(nx, nz) {
                continue;
            }
            let step = if gap {
                gap_move(w, cx, cz, nx, nz, opts.blocked)
            } else {
                adjacent_move(w, cx, cz, nx, nz, opts.blocked)
            };
            let Some(step) = step else { continue };
            let ni = (nz * n + nx) as usize;
            if closed[ni] {
                continue;
            }
            let ng = g[cur] + step.cost;
            if ng < g[ni] {
                g[ni] = ng;
                parent[ni] = cur;
                kind[ni] = step.kind;
                let h = octile(gx - nx, gz - nz) * h_scale;
                heap.push((ng + h, h, ni));
            }
        }
    }
    None
}
