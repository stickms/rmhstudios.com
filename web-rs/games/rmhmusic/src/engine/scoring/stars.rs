//! `scoring/stars.ts`.

/// Stars for a 0..100 score.
pub fn stars_for(score: f64) -> u8 {
    if score >= 95.0 {
        3
    } else if score >= 80.0 {
        2
    } else if score >= 60.0 {
        1
    } else {
        0
    }
}

/// Percent correct, rounded, in 0..100.
pub fn score_from(correct: f64, total: f64) -> f64 {
    if !total.is_finite() || !correct.is_finite() || total <= 0.0 || correct <= 0.0 {
        return 0.0;
    }
    (correct / total * 100.0 + 0.5).floor().min(100.0)
}

/// The mean of per-question points, rounded as `score_from` rounds.
pub fn score_from_points(points: &[f64]) -> f64 {
    if points.is_empty() {
        return 0.0;
    }
    let sum = points.iter().fold(0.0, |sum, &p| sum + if p.is_finite() { p.clamp(0.0, 100.0) } else { 0.0 });
    (sum / points.len() as f64 + 0.5).floor().min(100.0)
}
