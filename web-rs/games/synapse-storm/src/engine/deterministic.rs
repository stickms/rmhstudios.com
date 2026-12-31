//! The stream of a match (`deterministic.ts`): its seed and a number name each puzzle, when it comes and where.

use kit::js::mulberry32;

use super::dice::Dice;
use super::generator;
use super::types::{Category, Position, Puzzle};

/// `SeededRNG`.
fn seeded<T>(seed: i32, with: impl FnOnce(&mut Dice) -> T) -> T {
    let mut state = seed;
    let mut next = || mulberry32(&mut state);
    with(&mut Dice(&mut next))
}

/// `matchSeed ^ (spawnIndex * 2654435761)`, as script's 32 bits have it.
fn spawn_seed(seed: i64, index: i64) -> i32 {
    seed as i32 ^ index.wrapping_mul(2_654_435_761) as i32
}

/// When puzzle `index` of a match that began at `start` comes, in milliseconds.
pub fn spawn_time(index: i64, start: f64) -> f64 {
    seeded(index.wrapping_mul(7919) as i32, |dice| {
        let mut elapsed = 1000.0;
        for i in 0..index {
            let progress = (i as f64 / 80.0).min(1.0);
            let difficulty = 1.0 + progress * 9.0;
            let interval = 600f64.max(3000.0 - difficulty * 200.0);
            let jitter = (dice.draw() - 0.5) * 400.0;
            elapsed += interval + jitter;
        }
        start + elapsed
    })
}

/// `getDifficultyAtTime`.
pub fn difficulty_at(seconds: f64, solved: f64) -> f64 {
    let scalar = (solved / 80.0).min(1.0).max((seconds / 300.0).min(1.0));
    (1.0 + scalar * 9.0).min(10.0)
}

/// `CATEGORIES_ORDER`.
const ORDER: [Category; 9] = [
    Category::Math,
    Category::Pattern,
    Category::Language,
    Category::Spatial,
    Category::Reaction,
    Category::Memory,
    Category::Minigame,
    Category::Fling,
    Category::Meta,
];

/// `generatePuzzleDeterministic`.
pub fn puzzle(seed: i64, index: i64, difficulty: f64) -> Puzzle {
    let d = generator::clamped(difficulty);
    let mut puzzle = seeded(spawn_seed(seed, index), |dice| {
        let category = if index >= 10 && index % 15 == 0 {
            Category::Powerup
        } else {
            // No memory puzzle right after another.
            let before =
                seeded(spawn_seed(seed, index - 1), |dice| ORDER[(dice.draw() * ORDER.len() as f64).floor() as usize]);
            let available: Vec<Category> =
                ORDER.iter().copied().filter(|&c| !(before == Category::Memory && c == Category::Memory)).collect();
            dice.pick(&available)
        };
        generator::make(dice, category, d, None)
    });
    puzzle.id = format!("m-{index}");
    puzzle
}

/// Its place on a grid of 5 by 4.
pub fn position(index: i64) -> Position {
    let cell = index % 20;
    let (column, row) = (cell % 5, cell / 5);
    Position { x: 10.0 + (column as f64 + 0.5) * (75.0 / 5.0), y: 10.0 + (row as f64 + 0.5) * (65.0 / 4.0) }
}
