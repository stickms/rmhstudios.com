//! `lib/lights-out/{shapes,lights-out,solve}.ts`: the day's shape and board, a press, and the fewest presses that
//! clear it.

mod data;
mod tables;

use daily::seed::{Day, rng, shuffle};

use data::SHAPES;
pub use tables::Shape;

pub type Grid = Vec<Vec<bool>>;

/// A cell, by row and column.
pub type Cell = (usize, usize);

impl Shape {
    /// `getDailyShape`.
    pub fn of(seed: i64) -> &'static Self {
        &SHAPES[seed as usize % SHAPES.len()]
    }

    pub fn of_day(day: Day) -> &'static Self {
        Self::of(i64::from(day.seed()))
    }

    pub fn triangle(&self) -> bool {
        &*self.kind == "triangle"
    }

    pub fn custom(&self) -> bool {
        &*self.kind == "custom"
    }

    /// `getShapeLabel`.
    pub fn name(&self) -> String {
        match &*self.kind {
            "rect" => format!("{}×{}", self.rows, self.cols),
            "triangle" => format!("△{}", self.size),
            _ => self.label.0.to_owned(),
        }
    }

    /// The rows and columns of the box it sits in.
    fn frame(&self) -> (usize, usize) {
        if self.triangle() { (self.size, self.size) } else { (self.rows, self.cols) }
    }

    /// `isActiveCell`.
    pub fn active(&self, r: usize, c: usize) -> bool {
        match &*self.kind {
            "custom" => self.mask.get(r).and_then(|row| row.get(c)).copied().unwrap_or(false),
            "rect" => r < self.rows && c < self.cols,
            _ => r < self.size && c <= r,
        }
    }

    /// Every active cell, row by row.
    pub fn cells(&self) -> Vec<Cell> {
        let (rows, cols) = self.frame();
        (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).filter(|&(r, c)| self.active(r, c)).collect()
    }

    /// The cells one press flips.
    fn footprint(&self, r: usize, c: usize) -> Vec<Cell> {
        if self.triangle() {
            let size = self.size;
            let mut out = vec![(r, c)];
            if r > 0 && c > 0 {
                out.push((r - 1, c - 1));
            }
            if r > 0 && c < r {
                out.push((r - 1, c));
            }
            if c > 0 {
                out.push((r, c - 1));
            }
            if c < r {
                out.push((r, c + 1));
            }
            if r + 1 < size {
                out.push((r + 1, c));
                if c < r + 1 {
                    out.push((r + 1, c + 1));
                }
            }
            return out;
        }
        let around = [
            (Some(r), Some(c)),
            (r.checked_sub(1), Some(c)),
            (Some(r + 1), Some(c)),
            (Some(r), c.checked_sub(1)),
            (Some(r), Some(c + 1)),
        ];
        around.into_iter().filter_map(|(r, c)| Some((r?, c?))).filter(|&(r, c)| self.active(r, c)).collect()
    }

    /// `createEmptyGrid`.
    pub fn empty(&self) -> Grid {
        (0..self.frame().0).map(|r| vec![false; if self.triangle() { r + 1 } else { self.cols }]).collect()
    }

    fn flip(&self, grid: &mut Grid, r: usize, c: usize) {
        for (r, c) in self.footprint(r, c) {
            if let Some(light) = grid.get_mut(r).and_then(|row| row.get_mut(c)) {
                *light = !*light;
            }
        }
    }

    /// `toggleCellInGrid`.
    pub fn press(&self, grid: &Grid, r: usize, c: usize) -> Grid {
        let mut next = grid.clone();
        self.flip(&mut next, r, c);
        next
    }

    /// `isSolved`.
    pub fn dark(&self, grid: &Grid) -> bool {
        grid.iter()
            .enumerate()
            .all(|(r, row)| row.iter().enumerate().all(|(c, &on)| !on || self.custom() && !self.active(r, c)))
    }

    /// `solveMinimum`: the fewest presses that turn every light off, by Gauss-Jordan over GF(2) and a walk of the
    /// null space in Gray code, so that of equal answers it gives the TypeScript's.
    pub fn solve(&self, grid: &Grid) -> Option<Vec<Cell>> {
        let cells = self.cells();
        let n = cells.len();
        let mut rows = vec![0_u64; n];
        for (j, &(r, c)) in cells.iter().enumerate() {
            for cell in self.footprint(r, c) {
                if let Some(i) = cells.iter().position(|&had| had == cell) {
                    rows[i] ^= 1 << j;
                }
            }
        }
        for (i, &(r, c)) in cells.iter().enumerate() {
            if grid.get(r).and_then(|row| row.get(c)) == Some(&true) {
                rows[i] ^= 1 << n;
            }
        }
        let mut pivots: Vec<(usize, usize)> = Vec::new();
        for col in 0..n {
            let rank = pivots.len();
            let bit = 1_u64 << col;
            let Some(found) = (rank..n).find(|&i| rows[i] & bit != 0) else { continue };
            rows.swap(found, rank);
            let pivot = rows[rank];
            for (i, row) in rows.iter_mut().enumerate() {
                if i != rank && *row & bit != 0 {
                    *row ^= pivot;
                }
            }
            pivots.push((col, rank));
        }
        let rhs = 1_u64 << n;
        if rows[pivots.len()..].iter().any(|row| row & rhs != 0) {
            return None;
        }
        let particular =
            pivots.iter().filter(|&&(_, row)| rows[row] & rhs != 0).fold(0_u64, |v, &(col, _)| v | 1 << col);
        let basis: Vec<u64> = (0..n)
            .filter(|free| pivots.iter().all(|(col, _)| col != free))
            .map(|free| {
                let bit = 1_u64 << free;
                pivots.iter().filter(|&&(_, row)| rows[row] & bit != 0).fold(bit, |v, &(col, _)| v | 1 << col)
            })
            .collect();
        if basis.len() > 16 {
            return None;
        }
        let (mut best, mut current) = (particular, particular);
        for step in 1..1_u32 << basis.len() {
            current ^= basis[step.trailing_zeros() as usize];
            if current.count_ones() < best.count_ones() {
                best = current;
            }
        }
        Some(cells.into_iter().enumerate().filter(|(i, _)| best >> i & 1 != 0).map(|(_, cell)| cell).collect())
    }

    /// The solver the generator still asks (`legacyGenerationSolve`): presses among the first fifteen cells only.
    /// The day's board, and every stored replay, depend on what it says.
    fn legacy(&self, grid: &Grid) -> Option<usize> {
        let cells = self.cells();
        let mut best: Option<usize> = None;
        for mask in 1_u32..1 << cells.len().min(15) {
            let count = mask.count_ones() as usize;
            if best.is_some_and(|best| count >= best) {
                continue;
            }
            let mut next = grid.clone();
            for (i, &(r, c)) in cells.iter().enumerate().take(15) {
                if mask >> i & 1 != 0 {
                    self.flip(&mut next, r, c);
                }
            }
            if self.dark(&next) {
                best = Some(count);
            }
        }
        best
    }

    /// `generatePuzzle` with the day's seed.
    pub fn generate(&self, seed: i64) -> Grid {
        let mut dice = rng(seed);
        let cells = self.cells();
        let n = cells.len();
        let (least, most) = match n {
            0..=6 => (2, 4),
            7..=9 => (3, 5),
            10..=12 => (4, 7),
            _ => (5, 8),
        };
        for _ in 0..100 {
            let moves = least + (dice() * (most - least + 1) as f64).floor() as usize;
            let chosen = shuffle(&cells, &mut dice);
            let mut grid = self.empty();
            for &(r, c) in chosen.iter().take(moves) {
                self.flip(&mut grid, r, c);
            }
            if !self.dark(&grid) && self.legacy(&grid).is_some_and(|len| len >= least) {
                return grid;
            }
        }
        let mut grid = self.empty();
        for &(r, c) in cells.iter().take(least) {
            self.flip(&mut grid, r, c);
        }
        grid
    }

    /// `getOptimalMoves`.
    pub fn optimal(&self, grid: &Grid) -> Option<usize> {
        self.solve(grid).map(|presses| presses.len())
    }
}
