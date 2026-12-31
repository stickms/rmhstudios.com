//! `learn/xp.ts`.

const XP_PER_STAR: i32 = 10;

pub fn xp_for_completion(prev_stars: u8, next_stars: u8) -> i32 {
    XP_PER_STAR * (i32::from(next_stars) - i32::from(prev_stars)).max(0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StoredResult {
    pub stars: u8,
    pub best_score: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MergedResult {
    pub stars: u8,
    pub best_score: f64,
    pub xp_awarded: i32,
}

/// Fold a new attempt into what is stored.
pub fn merge_lesson_result(prev: Option<StoredResult>, stars: u8, score: f64) -> MergedResult {
    let prev_stars = prev.map_or(0, |p| p.stars);
    MergedResult {
        stars: prev_stars.max(stars),
        best_score: prev.map_or(0.0, |p| p.best_score).max(score),
        xp_awarded: xp_for_completion(prev_stars, stars),
    }
}
