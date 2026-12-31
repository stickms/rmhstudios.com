//! "Favourite times" (`features/medschools/engine/release-times.ts`): when in the day a school usually sends each kind
//! of result. The exponential and the power are those of the JavaScript engine (`libm` is the same fdlibm), so that
//! the windows are the same ones.

use serde::Serialize;

const DAY_MINUTES: i64 = 1440;
const MIN_REPORTS: i64 = 10;
const MIN_DAYS: usize = 2;
const WINDOW_MIN_REPORTS: i64 = 3;
const MIN_WINDOW_SHARE: f64 = 0.1;
const HDR_MASS: f64 = 0.5;
const MAX_SPREAD: usize = 6 * 60;
const MERGE_GAP: i64 = 20;
const EDGE_LEVEL: f64 = 0.25;
const EDGE_REACH: i64 = 120;
const CORE_MASS: f64 = 0.8;
const MAX_WINDOWS: usize = 3;

/// One calendar day on the school's clock, a minute of it, and how many reported it.
pub struct Group {
    pub day: String,
    pub minute: i64,
    pub n: i64,
}

#[derive(Serialize)]
pub struct Window {
    start: i64,
    end: i64,
    peak: i64,
    reports: i64,
    days: usize,
    share: f64,
}

#[derive(Serialize)]
pub struct Estimate {
    reports: i64,
    days: usize,
    verdict: &'static str,
    windows: Vec<Window>,
}

fn wrap(minute: i64) -> i64 {
    minute.rem_euclid(DAY_MINUTES)
}

/// Minutes from `a` forward to `b` on the circle.
fn forward(a: i64, b: i64) -> i64 {
    wrap(b - a)
}

fn in_window(minute: i64, start: i64, end: i64) -> bool {
    forward(start, minute) <= forward(start, end)
}

fn at(values: &[f64], minute: i64) -> f64 {
    values[wrap(minute) as usize]
}

fn kde(hist: &[f64], bandwidth: f64) -> Vec<f64> {
    let reach = (4.0 * bandwidth).ceil() as i64;
    let kernel: Vec<f64> = (0..=2 * reach)
        .map(|i| {
            let x = (i - reach) as f64 / bandwidth;
            libm::exp(-0.5 * (x * x))
        })
        .collect();
    let mut out = vec![0.0; DAY_MINUTES as usize];
    for (minute, weight) in hist.iter().enumerate() {
        if *weight == 0.0 {
            continue;
        }
        for k in -reach..=reach {
            out[wrap(minute as i64 + k) as usize] += weight * kernel[(k + reach) as usize];
        }
    }
    let sum = out.iter().fold(0.0, |a, b| a + b);
    if sum > 0.0 {
        out.iter_mut().for_each(|v| *v /= sum);
    }
    out
}

/// The minutes of the highest-density region that holds `mass`.
fn hdr(density: &[f64], mass: f64) -> Vec<bool> {
    let mut order: Vec<usize> = (0..density.len()).collect();
    order.sort_by(|a, b| density[*b].total_cmp(&density[*a]).then(a.cmp(b)));
    let mut mask = vec![false; density.len()];
    let mut held = 0.0;
    for i in order {
        if held >= mass || density[i] <= 0.0 {
            break;
        }
        mask[i] = true;
        held += density[i];
    }
    mask
}

/// The mask's stretches on the circle, gaps shorter than `gap` closed.
fn stretches(mask: &[bool], gap: i64) -> Vec<(i64, i64)> {
    let n = mask.len();
    let mut filled = mask.to_vec();
    if filled.iter().all(|v| *v) {
        return vec![(0, n as i64 - 1)];
    }
    let Some(origin) = filled.iter().position(|v| *v) else { return Vec::new() };
    let mut i = 0;
    while i < n {
        if filled[(origin + i) % n] {
            i += 1;
            continue;
        }
        let mut len = 0;
        while len < n && !filled[(origin + i + len) % n] {
            len += 1;
        }
        if (len as i64) < gap {
            for k in 0..len {
                filled[(origin + i + k) % n] = true;
            }
        }
        i += len;
    }
    if filled.iter().all(|v| *v) {
        return vec![(0, n as i64 - 1)];
    }
    let first = (0..n).find(|m| filled[*m] && !filled[(m + n - 1) % n]).unwrap_or(0);
    let mut out = Vec::new();
    for k in 0..n {
        let m = (first + k) % n;
        if !filled[m] || filled[(m + n - 1) % n] {
            continue;
        }
        let mut end = m;
        while filled[(end + 1) % n] && (end + 1) % n != m {
            end = (end + 1) % n;
        }
        out.push((m as i64, end as i64));
    }
    out
}

/// The shortest window from `origin` that holds at least `need` of the reports.
fn shorth(points: &[&Group], origin: i64, need: i64) -> (i64, i64) {
    let mut offsets: Vec<i64> = Vec::new();
    for p in points {
        offsets.extend(std::iter::repeat_n(forward(origin, p.minute), p.n as usize));
    }
    offsets.sort_unstable();
    let k = need.min(offsets.len() as i64).max(1) as usize;
    let mut best = (offsets[0], offsets[offsets.len() - 1]);
    for i in 0..=offsets.len() - k {
        let (low, high) = (offsets[i], offsets[i + k - 1]);
        if high - low < best.1 - best.0 {
            best = (low, high);
        }
    }
    (wrap(origin + best.0), wrap(origin + best.1))
}

/// `estimateReleaseTimes`.
pub fn estimate(groups: &[Group]) -> Estimate {
    let clean: Vec<&Group> =
        groups.iter().filter(|g| (0..DAY_MINUTES).contains(&g.minute) && g.n > 0 && !g.day.is_empty()).collect();
    let mut per_day: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();
    for g in &clean {
        *per_day.entry(g.day.as_str()).or_default() += g.n;
    }
    let reports: i64 = clean.iter().map(|g| g.n).sum();
    let days = per_day.len();
    let none = |verdict| Estimate { reports, days, verdict, windows: Vec::new() };
    if reports < MIN_REPORTS || days < MIN_DAYS {
        return none("thin");
    }
    let mut hist = vec![0.0; DAY_MINUTES as usize];
    let (mut sum, mut squares) = (0.0, 0.0);
    for g in &clean {
        let weight = 1.0 / (per_day[g.day.as_str()] as f64).sqrt();
        let n = g.n as f64;
        hist[g.minute as usize] += weight * n;
        sum += weight * n;
        squares += weight * weight * n;
    }
    let effective = (sum * sum) / squares;
    let bandwidth = if effective > 0.0 { (60.0 * libm::pow(effective, -0.2)).clamp(10.0, 30.0) } else { 30.0 };
    let density = kde(&hist, bandwidth);
    let mask = hdr(&density, HDR_MASS);
    if mask.iter().filter(|v| **v).count() > MAX_SPREAD {
        return none("spread");
    }
    let mut grown = mask.clone();
    for (start, end) in stretches(&mask, MERGE_GAP) {
        let top = (0..=forward(start, end)).fold(0.0_f64, |top, k| top.max(at(&density, start + k)));
        let floor = top * EDGE_LEVEL;
        let mut k = 1;
        while k <= EDGE_REACH && at(&density, start - k) >= floor {
            grown[wrap(start - k) as usize] = true;
            k += 1;
        }
        let mut k = 1;
        while k <= EDGE_REACH && at(&density, end + k) >= floor {
            grown[wrap(end + k) as usize] = true;
            k += 1;
        }
    }
    let mut windows = Vec::new();
    for (from, to) in stretches(&grown, MERGE_GAP) {
        let inside: Vec<&Group> = clean.iter().copied().filter(|g| in_window(g.minute, from, to)).collect();
        let count: i64 = inside.iter().map(|g| g.n).sum();
        if count == 0 {
            continue;
        }
        let (start, end) = shorth(&inside, from, (CORE_MASS * count as f64).ceil() as i64);
        let core: Vec<&&Group> = inside.iter().filter(|g| in_window(g.minute, start, end)).collect();
        let held: i64 = core.iter().map(|g| g.n).sum();
        let core_days = core.iter().map(|g| g.day.as_str()).collect::<std::collections::HashSet<_>>().len();
        let mut peak = start;
        for k in 0..=forward(start, end) {
            let minute = wrap(start + k);
            if at(&density, minute) > at(&density, peak) {
                peak = minute;
            }
        }
        let part = held as f64 / reports as f64;
        if held < WINDOW_MIN_REPORTS || core_days < MIN_DAYS || part < MIN_WINDOW_SHARE {
            continue;
        }
        let share = (part * 100.0 + 0.5).floor() / 100.0;
        windows.push(Window { start, end, peak, reports: held, days: core_days, share });
    }
    windows.sort_by(|a, b| b.reports.cmp(&a.reports).then(a.start.cmp(&b.start)));
    windows.truncate(MAX_WINDOWS);
    let verdict = if windows.is_empty() { "spread" } else { "windows" };
    Estimate { reports, days, verdict, windows }
}
