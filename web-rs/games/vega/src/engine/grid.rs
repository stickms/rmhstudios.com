//! The board of one map (`GridManager.ts`, `Pathfinder.ts`): benches, corridor and the lanes the specimens walk.

use serde::{Deserialize, Serialize};

use super::data::{self, CELL, COLS, MapId, ROWS, hypot};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellKind {
    Bench,
    Corridor,
    Fixture,
}

pub type Cell = (i32, i32);

/// A route through the corridor as a pixel polyline with its lengths.
#[derive(Debug)]
pub struct Lane {
    pub cells: Vec<Cell>,
    pub points: Vec<Point>,
    cum: Vec<f64>,
    pub length: f64,
}

#[derive(Debug)]
pub struct Grid {
    kinds: Vec<CellKind>,
    pub lanes: Vec<Lane>,
    pub entries: Vec<Cell>,
    pub exit: Cell,
}

fn at(x: i32, y: i32) -> usize {
    (y * COLS + x) as usize
}

pub fn valid(x: i32, y: i32) -> bool {
    (0..COLS).contains(&x) && (0..ROWS).contains(&y)
}

pub fn centre(x: i32, y: i32) -> Point {
    Point { x: f64::from(x) * CELL + CELL / 2.0, y: f64::from(y) * CELL + CELL / 2.0 }
}

/// A* over the corridor (4 neighbours, Manhattan).
fn find_path(kinds: &[CellKind], start: Cell, end: Cell) -> Option<Vec<Cell>> {
    let cells = kinds.len();
    let mut open = vec![start];
    let mut came: Vec<Option<Cell>> = vec![None; cells];
    let mut g = vec![f64::INFINITY; cells];
    let mut f = vec![f64::INFINITY; cells];
    let far = |a: Cell| f64::from((a.0 - end.0).abs() + (a.1 - end.1).abs());
    g[at(start.0, start.1)] = 0.0;
    f[at(start.0, start.1)] = far(start);
    while !open.is_empty() {
        let mut current = open[0];
        let mut lowest = f[at(current.0, current.1)];
        for &node in &open {
            if f[at(node.0, node.1)] < lowest {
                lowest = f[at(node.0, node.1)];
                current = node;
            }
        }
        if current == end {
            let mut path = vec![current];
            while let Some(before) = came[at(current.0, current.1)] {
                current = before;
                path.insert(0, current);
            }
            return Some(path);
        }
        if let Some(i) = open.iter().position(|&n| n == current) {
            open.remove(i);
        }
        for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            let next = (current.0 + dx, current.1 + dy);
            if !valid(next.0, next.1) || kinds[at(next.0, next.1)] != CellKind::Corridor {
                continue;
            }
            let tentative = g[at(current.0, current.1)] + 1.0;
            let i = at(next.0, next.1);
            if tentative < g[i] {
                came[i] = Some(current);
                g[i] = tentative;
                f[i] = tentative + far(next);
                if !open.contains(&next) {
                    open.push(next);
                }
            }
        }
    }
    None
}

fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn lane(cells: Vec<Cell>) -> Lane {
    let mut points: Vec<Point> = cells.iter().map(|&(x, y)| centre(x, y)).collect();
    // Enter from off the board, so a specimen walks in rather than appearing on the first tile.
    let first = points[0];
    let second = points.get(1).copied().unwrap_or(first);
    let (dx, dy) = (sign(second.x - first.x), sign(second.y - first.y));
    points.insert(0, Point { x: first.x - dx * CELL, y: first.y - dy * CELL });
    let last = points[points.len() - 1];
    let prev = points.get(points.len().wrapping_sub(2)).copied().unwrap_or(last);
    points.push(Point { x: last.x + sign(last.x - prev.x) * CELL, y: last.y + sign(last.y - prev.y) * CELL });
    let mut cum = vec![0.0];
    for i in 1..points.len() {
        let (a, b) = (points[i - 1], points[i]);
        cum.push(cum[i - 1] + hypot(b.x - a.x, b.y - a.y));
    }
    let length = cum[cum.len() - 1];
    Lane { cells, points, cum, length }
}

impl Lane {
    /// The point `dist` px along.
    pub fn position(&self, dist: f64) -> Point {
        if dist <= 0.0 {
            return self.points[0];
        }
        if dist >= self.length {
            return self.points[self.points.len() - 1];
        }
        let (mut lo, mut hi) = (0, self.cum.len() - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.cum[mid] <= dist {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (a, b) = (self.points[lo], self.points[hi]);
        let span = self.cum[hi] - self.cum[lo];
        let t = (dist - self.cum[lo]) / if span == 0.0 { 1.0 } else { span };
        Point { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
    }
}

impl Grid {
    pub fn new(map: MapId) -> Self {
        let layout = data::map(map).layout;
        let mut kinds = vec![CellKind::Bench; (COLS * ROWS) as usize];
        let (mut entries, mut exit) = (Vec::new(), (0, 0));
        for y in 0..ROWS {
            let row = layout.0.get(y as usize).map_or("", |row| row.0).as_bytes();
            for x in 0..COLS {
                let c = row.get(x as usize).copied().unwrap_or(b'.');
                kinds[at(x, y)] = match c {
                    b'#' | b'S' | b'E' => CellKind::Corridor,
                    b'x' => CellKind::Fixture,
                    _ => CellKind::Bench,
                };
                if c == b'S' {
                    entries.push((x, y));
                }
                if c == b'E' {
                    exit = (x, y);
                }
            }
        }
        // Every map of the tables has its routes: a test walks them.
        let lanes = entries.iter().filter_map(|&entry| find_path(&kinds, entry, exit)).map(lane).collect();
        Self { kinds, lanes, entries, exit }
    }

    pub fn kind(&self, x: i32, y: i32) -> Option<CellKind> {
        valid(x, y).then(|| self.kinds[at(x, y)])
    }

    /// Every bench cell, in reading order.
    pub fn benches(&self) -> impl Iterator<Item = Cell> + '_ {
        (0..ROWS)
            .flat_map(|y| (0..COLS).map(move |x| (x, y)))
            .filter(|&(x, y)| self.kind(x, y) == Some(CellKind::Bench))
    }

    /// How many corridor samples (every 10 px of every lane) lie within `range` cells of a cell's centre.
    pub fn coverage(&self, x: i32, y: i32, range: f64) -> u32 {
        let c = centre(x, y);
        let r = range * CELL;
        let mut n = 0;
        for lane in &self.lanes {
            let mut d = 0.0;
            while d < lane.length {
                let p = lane.position(d);
                if hypot(p.x - c.x, p.y - c.y) <= r {
                    n += 1;
                }
                d += 10.0;
            }
        }
        n
    }
}
