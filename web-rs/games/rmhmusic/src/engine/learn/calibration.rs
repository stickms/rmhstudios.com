//! `learn/calibration.ts`: latency calibration.

const MATCH_WINDOW_MS: f64 = 400.0;
const MIN_PAIRS: usize = 4;

/// Median offset, in whole ms, of each response from its nearest click; None when fewer than four match.
pub fn median_offset(click_times_ms: &[f64], response_times_ms: &[f64]) -> Option<f64> {
    let clicks: Vec<f64> = click_times_ms.iter().copied().filter(|c| c.is_finite()).collect();
    if clicks.is_empty() {
        return None;
    }
    let mut offsets = Vec::new();
    for &response in response_times_ms.iter().filter(|r| r.is_finite()) {
        let mut best: Option<f64> = None;
        for &click in &clicks {
            let d = response - click;
            if d.abs() <= MATCH_WINDOW_MS && best.is_none_or(|b| d.abs() < b.abs()) {
                best = Some(d);
            }
        }
        offsets.extend(best);
    }
    if offsets.len() < MIN_PAIRS {
        return None;
    }
    offsets.sort_by(f64::total_cmp);
    let mid = offsets.len() >> 1;
    let median = if offsets.len() % 2 == 1 { offsets[mid] } else { (offsets[mid - 1] + offsets[mid]) / 2.0 };
    Some((median + 0.5).floor() + 0.0)
}
