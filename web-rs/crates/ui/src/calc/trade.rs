//! A trade card's numbers and its little chart (`lib/exchange/trade-share.ts`).

/// "45m", "3h 20m", "2d 4h".
pub fn hold(ms: i64) -> String {
    let m = (ms / 60_000).max(0);
    let h = m / 60;
    if m < 60 {
        format!("{m}m")
    } else if h < 48 {
        if m % 60 > 0 { format!("{h}h {}m", m % 60) } else { format!("{h}h") }
    } else if h % 24 > 0 {
        format!("{}d {}h", h / 24, h % 24)
    } else {
        format!("{}d", h / 24)
    }
}

/// Basis points as a signed percentage with two places: 1234 is "+12.34%".
pub fn percent(bp: i64) -> String {
    let sign = if bp < 0 { "-" } else { "+" };
    let size = bp.unsigned_abs();
    format!("{sign}{}.{:02}%", size / 100, size % 100)
}

/// Thousands separators on a decimal string, without passing through a float.
pub fn grouped(dec: &str) -> String {
    let (minus, dec) = dec.strip_prefix('-').map_or(("", dec), |rest| ("\u{2212}", rest));
    let (whole, fraction) = dec.split_once('.').map_or((dec, None), |(w, f)| (w, Some(f)));
    let mut out = minus.to_owned();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if let Some(fraction) = fraction {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

pub struct Spark {
    /// The path of the closes. Empty when there is nothing to draw.
    pub path: String,
    pub entry: (f64, f64),
    pub exit: (f64, f64),
}

/// The close line and the two markers in a `w` by `h` box. The price range holds both markers.
pub fn spark(points: &[(f64, f64)], entry: (f64, f64), exit: (f64, f64), w: f64, h: f64) -> Spark {
    const PAD: f64 = 6.0;
    let all = || points.iter().copied().chain([entry, exit]);
    let range = |pick: fn((f64, f64)) -> f64| {
        all().map(pick).fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| (low.min(v), high.max(v)))
    };
    let ((t0, t1), (p0, p1)) = (range(|p| p.0), range(|p| p.1));
    let span = |a: f64, b: f64| if b > a { b - a } else { 1.0 };
    let round = |n: f64| (n * 10.0).round() / 10.0;
    let at = |(t, p): (f64, f64)| {
        let x = PAD + (t - t0) / span(t0, t1) * (w - 2.0 * PAD);
        let y = h - PAD - (p - p0) / span(p0, p1) * (h - 2.0 * PAD);
        (round(x), round(y))
    };
    let path: Vec<String> = points
        .iter()
        .enumerate()
        .map(|(i, point)| {
            let (x, y) = at(*point);
            format!("{}{x} {y}", if i > 0 { "L" } else { "M" })
        })
        .collect();
    Spark { path: path.join(" "), entry: at(entry), exit: at(exit) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trade_is_said_as_the_site_says_it() {
        assert_eq!(
            (percent(1234).as_str(), percent(-5).as_str(), percent(0).as_str()),
            ("+12.34%", "-0.05%", "+0.00%")
        );
        assert_eq!(grouped("-1234567.50"), "\u{2212}1,234,567.50");
        assert_eq!(grouped("999"), "999");
        assert_eq!(hold(45 * 60_000), "45m");
        assert_eq!(hold(200 * 60_000), "3h 20m");
        assert_eq!(hold(52 * 3_600_000), "2d 4h");
    }

    #[test]
    fn the_markers_are_in_the_chart() {
        let drawn = spark(&[(0.0, 10.0), (100.0, 20.0)], (0.0, 0.0), (100.0, 30.0), 320.0, 88.0);
        assert_eq!(drawn.entry, (6.0, 82.0));
        assert_eq!(drawn.exit, (314.0, 6.0));
        assert_eq!(drawn.path, "M6 56.7 L314 31.3");
    }
}
