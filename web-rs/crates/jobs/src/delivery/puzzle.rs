//! The day's puzzle of Lights Out, as far as the recap says it (`computePuzzleMeta`): the shape's name and the fewest
//! presses that solve it. `lib/lights-out/seed.ts`, `shapes.ts` and `generatePuzzle`. A board has at most 16 cells, so
//! a board and a set of presses are each the bits of a `u32`, and every set is tried.

enum Shape {
    Rect(usize, usize),
    Triangle(usize),
    /// The rows of the mask (`#` is a cell) and its name.
    Custom(&'static [&'static str], &'static str),
}

use Shape::{Custom, Rect, Triangle};

/// In the order of `SHAPES`: the seed picks by place.
const SHAPES: [Shape; 16] = [
    Rect(3, 3),
    Rect(3, 4),
    Rect(4, 3),
    Rect(4, 4),
    Rect(3, 5),
    Rect(5, 3),
    Triangle(4),
    Triangle(5),
    Custom(&["..#..", ".###.", "#####", ".###.", "..#.."], "◇ Diamond"),
    Custom(&["..#..", "..#..", "#####", "..#..", "..#.."], "✚ Plus"),
    Custom(&["#.#", "#.#", "###", "#.#", "#.#"], "H-Shape"),
    Custom(&["####", "#..#", "#..#", "####"], "◻ Ring"),
    Custom(&["..#..", ".###.", "#####", "..#..", "..#.."], "↑ Arrow"),
    Custom(&["#.#", "#.#", "#.#", "###"], "U-Shape"),
    Custom(&["#...#", "##.##", "..#..", "##.##", "#...#"], "⦿ Butterfly"),
    Custom(&["#####", "..#..", "..#..", "..#.."], "T-Shape"),
];

fn label(shape: &Shape) -> String {
    match shape {
        Rect(rows, cols) => format!("{rows}×{cols}"),
        Triangle(size) => format!("△{size}"),
        Custom(_, name) => (*name).to_owned(),
    }
}

fn cells(shape: &Shape) -> Vec<(i32, i32)> {
    let (rows, cols) = match shape {
        Rect(rows, cols) => (*rows, *cols),
        Triangle(size) => (*size, *size),
        Custom(mask, _) => (mask.len(), mask[0].len()),
    };
    let active = |r: usize, c: usize| match shape {
        Rect(..) => true,
        Triangle(_) => c <= r,
        Custom(mask, _) => mask[r].as_bytes()[c] == b'#',
    };
    (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (r, c)))
        .filter(|&(r, c)| active(r, c))
        .map(|(r, c)| (r as i32, c as i32))
        .collect()
}

/// What pressing each cell flips.
fn footprints(shape: &Shape, cells: &[(i32, i32)]) -> Vec<u32> {
    let steps: &[(i32, i32)] = match shape {
        Triangle(_) => &[(0, 0), (-1, -1), (-1, 0), (0, -1), (0, 1), (1, 0), (1, 1)],
        _ => &[(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)],
    };
    cells
        .iter()
        .map(|&(r, c)| {
            steps
                .iter()
                .filter_map(|(dr, dc)| cells.iter().position(|&cell| cell == (r + dr, c + dc)))
                .fold(0, |bits, at| bits | 1 << at)
        })
        .collect()
}

/// `createSeededRng` (Mulberry32).
fn random(seed: &mut u32) -> f64 {
    *seed = seed.wrapping_add(0x6d2b_79f5);
    let mut t = *seed;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
}

fn flips(presses: u32, footprints: &[u32]) -> u32 {
    footprints.iter().enumerate().filter(|(at, _)| presses & (1 << at) != 0).fold(0, |board, (_, f)| board ^ f)
}

/// The fewest presses below `limit` that make `board`.
fn fewest(board: u32, footprints: &[u32], limit: u32) -> Option<u32> {
    (0..limit).filter(|&presses| flips(presses, footprints) == board).map(u32::count_ones).min()
}

fn optimal(seed: u32, shape: &Shape) -> Option<u32> {
    let cells = cells(shape);
    let n = cells.len();
    let footprints = footprints(shape, &cells);
    let (least, most) = match n {
        0..=6 => (2, 4),
        7..=9 => (3, 5),
        10..=12 => (4, 7),
        _ => (5, 8),
    };
    let mut state = seed;
    let all = 1u32 << n;
    for _ in 0..100 {
        let presses = least + (random(&mut state) * (most - least + 1) as f64).floor() as usize;
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, (random(&mut state) * (i + 1) as f64).floor() as usize);
        }
        let board = order.iter().take(presses).fold(0, |board, &at| board ^ footprints[at]);
        if board == 0 {
            continue;
        }
        // Node looks for a solution among the first 2^15 sets of presses only.
        if fewest(board, &footprints, all.min(1 << 15)).is_some_and(|found| found >= least as u32) {
            return fewest(board, &footprints, all);
        }
    }
    let board = footprints.iter().take(least.min(n)).fold(0, |board, f| board ^ f);
    fewest(board, &footprints, all)
}

/// The shape's name and the optimal count for a `YYYY-MM-DD`. A key that is no date has no puzzle.
pub fn meta(date: &str) -> (String, Option<u32>) {
    let parts: Vec<u32> = date.split('-').filter_map(|part| part.parse().ok()).collect();
    let [year, month, day] = parts[..] else { return (date.to_owned(), None) };
    if !(1000..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return (date.to_owned(), None);
    }
    // `new Date(y, m - 1, d)` carries a day past the month's end into the next.
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let long = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month as usize - 1];
    let (year, month, day) = match (day > long, month) {
        (false, _) => (year, month, day),
        (true, 12) => (year + 1, 1, day - long),
        (true, _) => (year, month + 1, day - long),
    };
    let seed = year * 10_000 + month * 100 + day;
    let shape = &SHAPES[seed as usize % SHAPES.len()];
    (label(shape), optimal(seed, shape))
}
