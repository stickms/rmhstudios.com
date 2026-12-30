//! `lib/adaptive-intelligence/agreement.ts`: whether two runs match, three ways.

use super::neuro::{Raster, mulberry32};

pub const COINCIDENCE_MS: f64 = 1.0;
pub const SPIKE_TIME_SHARE: f64 = 0.95;
pub const RATE_TOLERANCE: f64 = 0.3;
pub const CV_TOLERANCE: f64 = 0.1;

pub type Spikes = [(f64, usize)];

/// Each spike moved by up to `jitter` ms, in time order.
pub fn jitter_spikes(spikes: &Spikes, jitter: f64, total: f64) -> Vec<(f64, usize)> {
    if jitter <= 0.0 {
        return spikes.to_vec();
    }
    let mut state = 91;
    let mut moved: Vec<(f64, usize)> = spikes
        .iter()
        .map(|&(t, i)| (total.min((t + (mulberry32(&mut state) * 2.0 - 1.0) * jitter).max(0.0)), i))
        .collect();
    moved.sort_by(|a, b| a.0.total_cmp(&b.0));
    moved
}

fn by_neuron(spikes: &Spikes, n: usize) -> Vec<Vec<f64>> {
    let mut times = vec![Vec::new(); n];
    for &(t, i) in spikes {
        if let Some(list) = times.get_mut(i) {
            list.push(t);
        }
    }
    for list in &mut times {
        list.sort_by(f64::total_cmp);
    }
    times
}

fn near(times: &[f64], t: f64) -> bool {
    let at = times.partition_point(|x| *x < t);
    let close = |i: usize| times.get(i).is_some_and(|x| (x - t).abs() <= COINCIDENCE_MS);
    close(at) || (at > 0 && close(at - 1))
}

pub struct Verdicts {
    pub bit: bool,
    pub share: f64,
    pub spike_ok: bool,
    /// For each candidate spike, whether the reference has a partner for it.
    pub matched: Vec<bool>,
    pub stat_ok: bool,
    pub rates: (f64, f64),
    pub cvs: (f64, f64),
}

/// Firing rate and irregularity of the second half.
fn summary(spikes: &Spikes, n: usize, total: f64) -> (f64, f64) {
    let half = total / 2.0;
    let mut late = 0usize;
    let mut order = Vec::new();
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); n];
    for &(t, i) in spikes.iter().filter(|(t, i)| *t >= half && *i < n) {
        late += 1;
        if times[i].is_empty() {
            order.push(i);
        }
        times[i].push(t);
    }
    let rate = late as f64 / n as f64 / (half / 1000.0);
    let mut cvs = Vec::new();
    for i in order {
        let list = &mut times[i];
        if list.len() < 4 {
            continue;
        }
        list.sort_by(f64::total_cmp);
        let d: Vec<f64> = list.windows(2).map(|w| w[1] - w[0]).collect();
        let mean = d.iter().sum::<f64>() / d.len() as f64;
        cvs.push((d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / d.len() as f64).sqrt() / mean);
    }
    let cv = if cvs.is_empty() { f64::NAN } else { cvs.iter().sum::<f64>() / cvs.len() as f64 };
    (rate, cv)
}

pub fn judge(reference: &Raster, total: f64, candidate: &Spikes) -> Verdicts {
    let n = reference.n;
    let by_ref = by_neuron(&reference.spikes, n);
    let by_candidate = by_neuron(candidate, n);
    let matched = candidate.iter().map(|&(t, i)| by_ref.get(i).is_some_and(|times| near(times, t))).collect();
    let hits = reference.spikes.iter().filter(|&&(t, i)| by_candidate.get(i).is_some_and(|c| near(c, t))).count();
    let share = if reference.spikes.is_empty() { 1.0 } else { hits as f64 / reference.spikes.len() as f64 };
    let (r_rate, r_cv) = summary(&reference.spikes, n, total);
    let (c_rate, c_cv) = summary(candidate, n, total);
    let rate_ok = if r_rate > 0.0 { (c_rate - r_rate).abs() / r_rate <= RATE_TOLERANCE } else { c_rate == 0.0 };
    let cv_ok = r_cv.is_finite() && c_cv.is_finite() && (c_cv - r_cv).abs() <= CV_TOLERANCE;
    Verdicts {
        bit: reference.spikes.as_slice() == candidate,
        share,
        spike_ok: share >= SPIKE_TIME_SHARE,
        matched,
        stat_ok: rate_ok && cv_ok,
        rates: (r_rate, c_rate),
        cvs: (r_cv, c_cv),
    }
}
