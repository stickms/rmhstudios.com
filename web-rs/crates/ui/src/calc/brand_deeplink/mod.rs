//! RMH Deeplink's arithmetic (`components/deeplink/math/`), for the instrument, the overview's decoder and strip chart,
//! and the glossary's order. The page's first values are drawn at build time by the TypeScript itself; these answer when a
//! reader turns a dial, so they are held to the same numbers (`tests.rs`).

pub mod glossary;
pub mod kalman;
pub mod raster;
pub mod scene;
pub mod signal;

#[cfg(test)]
mod tests;

/// A number as JavaScript's `toFixed` writes it, for the values these pages have (no exponents).
pub fn fixed(value: f64, places: usize) -> String {
    if !value.is_finite() {
        return "NaN".to_owned();
    }
    let out = format!("{value:.places$}");
    // `toFixed` writes no sign for what rounds to nothing.
    if out.starts_with('-') && out.bytes().all(|b| matches!(b, b'-' | b'0' | b'.')) {
        return out[1..].to_owned();
    }
    out
}

/// `walkToS` of `clinic/stage/route.ts`: the path distance at `walk` rooms into the walk, a little slower as it comes to
/// each room. `rests` is where each room rests.
pub fn walk_to_s(walk: f64, rests: &[f64]) -> f64 {
    let Some(last) = rests.len().checked_sub(1) else { return 0.0 };
    let w = walk.clamp(0.0, last as f64);
    let i = (w.floor() as usize).min(last.saturating_sub(1));
    let x = w - i as f64;
    let k = x.clamp(0.0, 1.0);
    let eased = x + (k * k * (3.0 - 2.0 * k) - x) * 0.4;
    let a = rests.get(i).copied().unwrap_or(0.0);
    let b = rests.get((i + 1).min(last)).copied().unwrap_or(a);
    a + (b - a) * eased
}

/// `Math.round`.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}
