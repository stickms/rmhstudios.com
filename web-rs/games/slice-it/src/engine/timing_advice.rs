//! Is a timing bias real, and which way should the offset move (`timing-advice.ts`)?

use super::integrity::TimingSummary;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffsetAdvice {
    /// Ms to add to the audio offset.
    pub suggested_delta_ms: f64,
    /// The bias is large against the spread.
    pub confident: bool,
    pub spread_ms: f64,
}

/// None when there are too few hits to say anything.
pub fn offset_advice(timing: Option<&TimingSummary>) -> Option<OffsetAdvice> {
    let timing = timing.filter(|t| t.samples >= 30 && t.mean_ms.is_finite() && t.std_dev_ms.is_finite())?;
    let standard_error = timing.std_dev_ms / f64::from(timing.samples).sqrt();
    let round = |x: f64| (x + 0.5).floor();
    Some(OffsetAdvice {
        // Late hits (a positive mean) move the offset the other way.
        suggested_delta_ms: -round(timing.mean_ms),
        confident: timing.mean_ms.abs() > 2.0 * standard_error && timing.mean_ms.abs() >= 8.0,
        spread_ms: round(timing.std_dev_ms),
    })
}
