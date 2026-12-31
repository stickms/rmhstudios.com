//! Where `components/rmhtech/plot.tsx` puts a point.

/// A figure's size and domains.
pub struct Plot {
    pub width: f64,
    pub height: f64,
    pub x: (f64, f64),
    pub y: (f64, f64),
}

const LEFT: f64 = 60.0;
const RIGHT: f64 = 12.0;
const TOP: f64 = 12.0;
const BOTTOM: f64 = 44.0;

/// A number rounded to one decimal, written as JavaScript writes `Math.round(n * 10) / 10`.
pub fn tenth(value: f64) -> String {
    let tenths = (value * 10.0 + 0.5).floor() as i64;
    let sign = if tenths < 0 { "-" } else { "" };
    let (whole, part) = (tenths.unsigned_abs() / 10, tenths.unsigned_abs() % 10);
    if part == 0 { format!("{sign}{whole}") } else { format!("{sign}{whole}.{part}") }
}

impl Plot {
    pub fn px(&self, v: f64) -> String {
        tenth(LEFT + ((v - self.x.0) / (self.x.1 - self.x.0)) * (self.width - LEFT - RIGHT))
    }

    pub fn py(&self, v: f64) -> String {
        tenth(self.height - BOTTOM - ((v - self.y.0) / (self.y.1 - self.y.0)) * (self.height - TOP - BOTTOM))
    }

    /// The `d` of a series.
    pub fn path(&self, x: &[f64], y: &[f64]) -> String {
        let mut d = String::from("M");
        for (i, (x, y)) in x.iter().zip(y).enumerate() {
            if i > 0 {
                d.push('L');
            }
            d.push_str(&self.px(*x));
            d.push(' ');
            d.push_str(&self.py(*y));
        }
        d
    }
}
