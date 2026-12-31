//! Minesweeper, function for function as `os/apps/MinesweeperApp.tsx` has it: the field, the moves, the end of a game
//! and what it does to the statistics. `tests/games.rs` holds it to the TypeScript.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::apps::cards::deck::shuffle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dims {
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
}

pub const LEVELS: [(&str, Dims); 3] = [
    ("beginner", Dims { rows: 9, cols: 9, mines: 10 }),
    ("intermediate", Dims { rows: 16, cols: 16, mines: 40 }),
    ("expert", Dims { rows: 16, cols: 30, mines: 99 }),
];

pub fn max_mines(rows: usize, cols: usize) -> usize {
    668.min((rows - 1) * (cols - 1))
}

/// A custom field's size, if it is one. The numbers are what `Number` made of the text.
pub fn valid_dims(rows: f64, cols: f64, mines: f64) -> Option<Dims> {
    if [rows, cols, mines].iter().any(|n| !n.is_finite() || n.fract() != 0.0) {
        return None;
    }
    if !(9.0..=24.0).contains(&rows) || !(9.0..=30.0).contains(&cols) {
        return None;
    }
    let dims = Dims { rows: rows as usize, cols: cols as usize, mines: mines.max(0.0) as usize };
    (mines >= 10.0 && dims.mines <= max_mines(dims.rows, dims.cols)).then_some(dims)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellState {
    #[default]
    #[serde(rename = "hidden")]
    Hidden,
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "flag")]
    Flag,
    #[serde(rename = "q")]
    Question,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub mine: bool,
    pub adj: u8,
    pub state: CellState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Ready,
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
    pub cells: Vec<Cell>,
    pub status: Status,
    pub placed: bool,
    pub exploded: i32,
}

/// The statistics, by level's name.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Record {
    pub best: BTreeMap<String, f64>,
    pub played: BTreeMap<String, f64>,
    pub won: BTreeMap<String, f64>,
}

/// What the finished game's dialog says.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub time: f64,
    pub best: Option<f64>,
    pub is_best: bool,
}

/// What a move is heard as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    Tick,
    Pop,
    Bloop,
    Undo,
    /// A game just lost, which is heard as a pop too.
    Lost,
    Won,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub game: Game,
    /// `beginner`, `intermediate`, `expert` or `custom`.
    pub level: String,
    /// Allow question marks.
    pub marks: bool,
    pub record: Record,
    pub elapsed: f64,
    pub started_at: f64,
    pub last: Outcome,
}

pub fn neighbours(i: usize, rows: usize, cols: usize) -> impl Iterator<Item = usize> {
    let (r, c) = ((i / cols) as isize, (i % cols) as isize);
    (-1..=1isize).flat_map(move |dr| {
        (-1..=1isize).filter_map(move |dc| {
            let (rr, cc) = (r + dr, c + dc);
            let inside = rr >= 0 && rr < rows as isize && cc >= 0 && cc < cols as isize;
            ((dr != 0 || dc != 0) && inside).then(|| (rr * cols as isize + cc) as usize)
        })
    })
}

impl Game {
    pub fn empty(d: Dims) -> Self {
        Self {
            rows: d.rows,
            cols: d.cols,
            mines: d.mines,
            cells: vec![Cell::default(); d.rows * d.cols],
            status: Status::Ready,
            placed: false,
            exploded: -1,
        }
    }

    pub fn over(&self) -> bool {
        matches!(self.status, Status::Won | Status::Lost)
    }

    /// Mines away from the first cell, and from its neighbours when there is room.
    fn place(&mut self, safe: usize, rand: &mut dyn FnMut() -> f64) {
        let total = self.rows * self.cols;
        let around: Vec<usize> = neighbours(safe, self.rows, self.cols).collect();
        let spare = total as isize - around.len() as isize - 1 >= self.mines as isize;
        let mut pool: Vec<usize> = (0..total).filter(|&i| i != safe && !(spare && around.contains(&i))).collect();
        shuffle(&mut pool, rand);
        self.cells.iter_mut().for_each(|c| (c.mine, c.adj) = (false, 0));
        pool.iter().take(self.mines).for_each(|&i| self.cells[i].mine = true);
        for i in 0..total {
            let adj = neighbours(i, self.rows, self.cols).filter(|&n| self.cells[n].mine).count();
            self.cells[i].adj = adj as u8;
        }
    }

    /// Opens these cells, flooding from zeros. The first mine hit, or -1, and how many opened.
    fn open(&mut self, start: Vec<usize>) -> (i32, usize) {
        let (mut hit, mut opened) = (-1, 0);
        let mut stack = start;
        while let Some(i) = stack.pop() {
            let cell = &mut self.cells[i];
            if matches!(cell.state, CellState::Open | CellState::Flag) {
                continue;
            }
            cell.state = CellState::Open;
            opened += 1;
            if cell.mine {
                if hit < 0 {
                    hit = i as i32;
                }
                continue;
            }
            if cell.adj == 0 {
                let shut = |&n: &usize| !matches!(self.cells[n].state, CellState::Open | CellState::Flag);
                stack.extend(neighbours(i, self.rows, self.cols).filter(shut));
            }
        }
        (hit, opened)
    }
}

impl Field {
    pub fn new(level: &str, custom: Dims, marks: bool, record: Record) -> Self {
        let dims = LEVELS.iter().find(|l| l.0 == level).map_or(custom, |l| l.1);
        Self {
            game: Game::empty(dims),
            level: level.to_owned(),
            marks,
            record,
            elapsed: 0.0,
            started_at: 0.0,
            last: Outcome::default(),
        }
    }

    /// The level whose statistics a game counts towards.
    fn standard(&self) -> Option<String> {
        LEVELS.iter().any(|l| l.0 == self.level).then(|| self.level.clone())
    }

    fn count(record: &mut BTreeMap<String, f64>, level: &str) {
        *record.entry(level.to_owned()).or_insert(0.0) += 1.0;
    }

    fn finish(&mut self, hit: i32, now_ms: f64, sound: Heard) -> Heard {
        let time = ((now_ms - self.started_at) / 1000.0).ceil().clamp(1.0, 999.0);
        let level = self.standard();
        let g = &mut self.game;
        if hit >= 0 {
            for c in &mut g.cells {
                if c.mine && c.state != CellState::Flag {
                    c.state = CellState::Open;
                }
            }
            (g.status, g.exploded, g.placed) = (Status::Lost, hit, true);
            self.elapsed = time;
            if let Some(level) = &level {
                Self::count(&mut self.record.played, level);
            }
            let best = level.and_then(|l| self.record.best.get(&l).copied());
            self.last = Outcome { time, best, is_best: false };
            return Heard::Lost;
        }
        let hidden = g.cells.iter().filter(|c| c.state != CellState::Open).count();
        if hidden == g.mines {
            g.cells.iter_mut().filter(|c| c.mine).for_each(|c| c.state = CellState::Flag);
            (g.status, g.placed) = (Status::Won, true);
            self.elapsed = time;
            let previous = level.as_ref().and_then(|l| self.record.best.get(l).copied());
            let is_best = level.is_some() && previous.is_none_or(|p| time < p);
            if let Some(level) = &level {
                Self::count(&mut self.record.played, level);
                Self::count(&mut self.record.won, level);
                if is_best {
                    self.record.best.insert(level.clone(), time);
                }
            }
            let best = level.and_then(|_| if is_best { Some(time) } else { previous });
            self.last = Outcome { time, best, is_best };
            return Heard::Won;
        }
        (g.status, g.placed) = (Status::Playing, true);
        sound
    }

    /// A number whose flags are all set opens its other neighbours.
    pub fn chord(&mut self, i: usize, now_ms: f64) -> Option<Heard> {
        let g = &self.game;
        let c = *g.cells.get(i)?;
        if g.over() || c.state != CellState::Open || c.adj == 0 {
            return None;
        }
        let around: Vec<usize> = neighbours(i, g.rows, g.cols).collect();
        let flags = around.iter().filter(|&&n| g.cells[n].state == CellState::Flag).count();
        if flags != usize::from(c.adj) {
            return None;
        }
        let shut = |&n: &usize| matches!(g.cells[n].state, CellState::Hidden | CellState::Question);
        let targets: Vec<usize> = around.into_iter().filter(shut).collect();
        if targets.is_empty() {
            return None;
        }
        let (hit, opened) = self.game.open(targets);
        Some(self.finish(hit, now_ms, if opened > 3 { Heard::Pop } else { Heard::Tick }))
    }

    pub fn reveal(&mut self, i: usize, now_ms: f64, rand: &mut dyn FnMut() -> f64) -> Option<Heard> {
        let c = *self.game.cells.get(i)?;
        if self.game.over() {
            return None;
        }
        if c.state == CellState::Open {
            return self.chord(i, now_ms);
        }
        if c.state == CellState::Flag {
            return None;
        }
        if !self.game.placed {
            self.game.place(i, rand);
            self.started_at = now_ms;
            self.elapsed = 1.0;
        }
        let (hit, opened) = self.game.open(vec![i]);
        Some(self.finish(hit, now_ms, if opened > 1 { Heard::Pop } else { Heard::Tick }))
    }

    pub fn flag(&mut self, i: usize) -> Option<Heard> {
        if self.game.over() {
            return None;
        }
        let marks = self.marks;
        let c = self.game.cells.get_mut(i)?;
        if c.state == CellState::Open {
            return None;
        }
        c.state = match c.state {
            CellState::Hidden => CellState::Flag,
            CellState::Flag if marks => CellState::Question,
            _ => CellState::Hidden,
        };
        Some(if c.state == CellState::Flag { Heard::Bloop } else { Heard::Undo })
    }
}
