//! The mini chart of a shared trade and its numbers (`lib/exchange/trade-share.ts`).

/// The close line as an SVG path, and the two marked points, in a `w` by `h` box. The price range includes both marks,
/// so they are never off the chart.
pub struct Spark {
    pub line: String,
    pub entry: (f64, f64),
    pub exit: (f64, f64),
}

pub fn spark(points: &[(f64, f64)], entry: (f64, f64), exit: (f64, f64), w: f64, h: f64) -> Spark {
    const PAD: f64 = 6.0;
    let all = points.iter().copied().chain([entry, exit]);
    let (mut t0, mut t1, mut p0, mut p1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (t, p) in all {
        (t0, t1, p0, p1) = (t0.min(t), t1.max(t), p0.min(p), p1.max(p));
    }
    let span = |d: f64| if d == 0.0 { 1.0 } else { d };
    let round = |n: f64| (n * 10.0).round() / 10.0;
    let at = |(t, p): (f64, f64)| {
        (
            round(PAD + (t - t0) / span(t1 - t0) * (w - 2.0 * PAD)),
            round(h - PAD - (p - p0) / span(p1 - p0) * (h - 2.0 * PAD)),
        )
    };
    let line = points
        .iter()
        .enumerate()
        .map(|(i, point)| {
            let (x, y) = at(*point);
            format!("{}{x} {y}", if i == 0 { "M" } else { "L" })
        })
        .collect::<Vec<_>>()
        .join(" ");
    Spark { line, entry: at(entry), exit: at(exit) }
}

/// Thousands separators on a decimal string, without passing through a float.
pub fn grouped(decimal: &str) -> String {
    let (sign, digits) = match decimal.strip_prefix('-') {
        Some(rest) => ("\u{2212}", rest),
        None => ("", decimal),
    };
    let (whole, part) = digits.split_once('.').map_or((digits, None), |(a, b)| (a, Some(b)));
    let mut out = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if let Some(part) = part {
        out.push('.');
        out.push_str(part);
    }
    out
}

/// Basis points as a signed percent with two places.
pub fn percent(bp: i64) -> String {
    let sign = if bp < 0 { "-" } else { "+" };
    format!("{sign}{}.{:02}%", bp.unsigned_abs() / 100, bp.unsigned_abs() % 100)
}

/// How long a position was held: `45m`, `3h 20m`, `2d 4h`.
pub fn held(ms: i64) -> String {
    let m = (ms / 60_000).max(0);
    if m < 60 {
        return format!("{m}m");
    }
    let h = m / 60;
    if h < 48 {
        return if m % 60 == 0 { format!("{h}h") } else { format!("{h}h {}m", m % 60) };
    }
    if h % 24 == 0 { format!("{}d", h / 24) } else { format!("{}d {}h", h / 24, h % 24) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_react_writes_them() {
        assert_eq!(grouped("-1234567.50"), "\u{2212}1,234,567.50");
        assert_eq!((percent(1234), percent(-5), percent(0)), ("+12.34%".into(), "-0.05%".into(), "+0.00%".into()));
        assert_eq!(
            (held(45 * 60_000), held(200 * 60_000), held(52 * 3_600_000)),
            ("45m".into(), "3h 20m".into(), "2d 4h".into())
        );
    }

    #[test]
    fn a_flat_line_still_has_its_marks_on_the_chart() {
        let drawn = spark(&[(0.0, 5.0), (10.0, 5.0)], (0.0, 5.0), (10.0, 5.0), 320.0, 88.0);
        assert_eq!(drawn.line, "M6 82 L314 82");
        assert_eq!(drawn.exit, (314.0, 82.0));
    }
}
