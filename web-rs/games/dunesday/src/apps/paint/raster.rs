//! Paint's picture and the strokes on it, as the 2D canvas of the React page draws them: soft edges one pixel wide,
//! round joins, and a flood fill with the same tolerance. Every pixel is opaque.

pub type Rgb = [u8; 3];
pub type Point = (f64, f64);

/// How a line ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cap {
    Round,
    Square,
    Butt,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel, row after row.
    pub rgba: Vec<u8>,
}

/// `#rrggbb`; black for what is not that.
pub fn rgb(hex: &str) -> Rgb {
    let n = hex.get(1..7).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

pub fn hex([r, g, b]: Rgb) -> String {
    let mut out = String::from("#");
    for part in [r, g, b] {
        for digit in [part >> 4, part & 15] {
            out.extend(char::from_digit(u32::from(digit), 16));
        }
    }
    out
}

impl Bitmap {
    /// A white sheet.
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, rgba: vec![255; width as usize * height as usize * 4] }
    }

    /// A read picture laid over white. White alone if the bytes are not as many as the size says.
    pub fn over_white(width: u32, height: u32, from: &[u8]) -> Self {
        let mut all = Self::new(width, height);
        if from.len() == all.rgba.len() {
            for (to, from) in all.rgba.as_chunks_mut::<4>().0.iter_mut().zip(from.as_chunks::<4>().0) {
                let alpha = u32::from(from[3]);
                for i in 0..3 {
                    to[i] = ((u32::from(from[i]) * alpha + 255 * (255 - alpha) + 127) / 255) as u8;
                }
            }
        }
        all
    }

    pub fn clear(&mut self) {
        self.rgba.fill(255);
    }

    /// The colour at a point, or at the nearest pixel of the sheet.
    pub fn at(&self, (x, y): Point) -> Rgb {
        let x = (x.floor().max(0.0) as usize).min(self.width as usize - 1);
        let y = (y.floor().max(0.0) as usize).min(self.height as usize - 1);
        let i = (y * self.width as usize + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }

    /// Lays `colour` over each pixel of the box, as much as `cover` says of its middle: 0 to 1.
    fn paint(&mut self, from: Point, to: Point, colour: Rgb, cover: impl Fn(f64, f64) -> f64) {
        let span = |a: f64, b: f64, most: u32| {
            let low = (a.floor().max(0.0) as usize).min(most as usize);
            let high = (b.ceil().max(0.0) as usize).min(most as usize);
            low..high
        };
        for y in span(from.1, to.1, self.height) {
            for x in span(from.0, to.0, self.width) {
                let much = cover(x as f64 + 0.5, y as f64 + 0.5).clamp(0.0, 1.0);
                if much <= 0.0 {
                    continue;
                }
                let i = (y * self.width as usize + x) * 4;
                for (c, &new) in colour.iter().enumerate() {
                    let old = f64::from(self.rgba[i + c]);
                    self.rgba[i + c] = (old + (f64::from(new) - old) * much).round() as u8;
                }
            }
        }
    }

    pub fn line(&mut self, a: Point, b: Point, width: f64, cap: Cap, colour: Rgb) {
        let r = width / 2.0;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        let (ux, uy) = if length > 0.0 { (dx / length, dy / length) } else { (1.0, 0.0) };
        // A square cap's corner reaches further than the line's half width.
        let pad = r * 1.5 + 1.0;
        let from = (a.0.min(b.0) - pad, a.1.min(b.1) - pad);
        let to = (a.0.max(b.0) + pad, a.1.max(b.1) + pad);
        self.paint(from, to, colour, |x, y| {
            let (u, v) = ((x - a.0) * ux + (y - a.1) * uy, ((y - a.1) * ux - (x - a.0) * uy).abs());
            let past = (-u).max(u - length);
            let outside = match cap {
                Cap::Round => past.max(0.0).hypot(v) - r,
                Cap::Square => (v - r).max(past - r),
                Cap::Butt => (v - r).max(past),
            };
            0.5 - outside
        });
    }

    /// The box between two corners: filled, if a colour is given, then outlined with round joins.
    pub fn rect(&mut self, a: Point, b: Point, width: f64, colour: Rgb, fill: Option<Rgb>) {
        let (low, high) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
        // How far a point is outside the box, less than 0 inside.
        let away = |x: f64, y: f64| {
            let (dx, dy) = ((low.0 - x).max(x - high.0), (low.1 - y).max(y - high.1));
            if dx > 0.0 || dy > 0.0 { dx.max(0.0).hypot(dy.max(0.0)) } else { dx.max(dy) }
        };
        if let Some(fill) = fill {
            self.paint(low, high, fill, |x, y| 0.5 - away(x, y));
        }
        let pad = width / 2.0 + 1.0;
        self.paint((low.0 - pad, low.1 - pad), (high.0 + pad, high.1 + pad), colour, |x, y| {
            0.5 - (away(x, y).abs() - width / 2.0)
        });
    }

    /// The oval in the box between two corners.
    pub fn ellipse(&mut self, a: Point, b: Point, width: f64, colour: Rgb, fill: Option<Rgb>) {
        let (cx, cy) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let (rx, ry) = ((a.0 - b.0).abs() / 2.0, (a.1 - b.1).abs() / 2.0);
        if rx < 0.5 || ry < 0.5 {
            self.line((cx - rx, cy - ry), (cx + rx, cy + ry), width, Cap::Butt, colour);
            return;
        }
        // Near enough the distance to the oval, less than 0 inside.
        let away = |x: f64, y: f64| {
            let (px, py) = (x - cx, y - cy);
            let k0 = (px / rx).hypot(py / ry);
            let k1 = (px / (rx * rx)).hypot(py / (ry * ry));
            if k1 > 0.0 { k0 * (k0 - 1.0) / k1 } else { -rx.min(ry) }
        };
        if let Some(fill) = fill {
            self.paint((cx - rx, cy - ry), (cx + rx, cy + ry), fill, |x, y| 0.5 - away(x, y));
        }
        let pad = width / 2.0 + 1.0;
        self.paint((cx - rx - pad, cy - ry - pad), (cx + rx + pad, cy + ry + pad), colour, |x, y| {
            0.5 - (away(x, y).abs() - width / 2.0)
        });
    }

    /// Scanline flood fill with a little tolerance for soft edges. False where there is nothing to change.
    pub fn flood(&mut self, x: i64, y: i64, colour: Rgb) -> bool {
        const TOLERANCE: u8 = 40;
        let (width, height) = (self.width as usize, self.height as usize);
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return false };
        if x >= width || y >= height {
            return false;
        }
        let fill = [colour[0], colour[1], colour[2], 255];
        let start = (y * width + x) * 4;
        let target = [0, 1, 2, 3].map(|i| self.rgba[start + i]);
        if target == fill {
            return false;
        }
        let mut seen = vec![false; width * height];
        let like = |rgba: &[u8], seen: &[bool], x: usize, y: usize| {
            let p = y * width + x;
            !seen[p] && (0..4).all(|i| rgba[p * 4 + i].abs_diff(target[i]) <= TOLERANCE)
        };
        let mut stack = vec![(x, y)];
        while let Some((x, y)) = stack.pop() {
            if !like(&self.rgba, &seen, x, y) {
                continue;
            }
            let (mut left, mut right) = (x, x);
            while left > 0 && like(&self.rgba, &seen, left - 1, y) {
                left -= 1;
            }
            while right + 1 < width && like(&self.rgba, &seen, right + 1, y) {
                right += 1;
            }
            let (mut above, mut below) = (false, false);
            for i in left..=right {
                let p = y * width + i;
                seen[p] = true;
                self.rgba[p * 4..p * 4 + 4].copy_from_slice(&fill);
                if y > 0 {
                    let on = like(&self.rgba, &seen, i, y - 1);
                    if on && !above {
                        stack.push((i, y - 1));
                    }
                    above = on;
                }
                if y + 1 < height {
                    let on = like(&self.rgba, &seen, i, y + 1);
                    if on && !below {
                        stack.push((i, y + 1));
                    }
                    below = on;
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = [255, 0, 0];
    const WHITE: Rgb = [255, 255, 255];

    #[test]
    fn lines_shapes_and_the_bucket() {
        let mut sheet = Bitmap::new(40, 30);
        sheet.line((5.0, 5.5), (20.0, 5.5), 1.0, Cap::Butt, RED);
        assert_eq!((sheet.at((10.0, 5.0)), sheet.at((10.0, 7.0)), sheet.at((3.0, 5.0))), (RED, WHITE, WHITE));
        sheet.clear();
        sheet.rect((5.0, 5.0), (25.0, 25.0), 3.0, RED, None);
        assert_eq!((sheet.at((15.0, 5.0)), sheet.at((15.0, 15.0))), (RED, WHITE));
        assert!(sheet.flood(15, 15, [0, 0, 255]));
        assert_eq!((sheet.at((15.0, 15.0)), sheet.at((0.0, 0.0))), ([0, 0, 255], WHITE));
        assert!(!sheet.flood(15, 15, [0, 0, 255]) && !sheet.flood(99, 0, RED));
        sheet.clear();
        sheet.ellipse((0.0, 0.0), (20.0, 20.0), 1.0, RED, Some([0, 255, 0]));
        assert_eq!((sheet.at((10.0, 10.0)), sheet.at((1.0, 1.0))), ([0, 255, 0], WHITE));
        assert_eq!((hex(rgb("#7f00ff")), rgb("nonsense")), ("#7f00ff".to_owned(), [0, 0, 0]));
        assert_eq!(Bitmap::over_white(1, 1, &[0, 0, 0, 0]).rgba, [255; 4]);
    }
}
