//! Colours for the picker: by hue, as people type them, and how well one is read on another.

use crate::js::{is_space, round, show, trim, words};
use crate::scheme::Rgba;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsv {
    /// To 360.
    pub h: f64,
    /// To 1.
    pub s: f64,
    /// To 1.
    pub v: f64,
}

fn byte(n: f64) -> f64 {
    round(n).clamp(0.0, 255.0)
}

fn bytes([r, g, b]: [f64; 3], a: f64) -> Rgba {
    Rgba { r: byte(r), g: byte(g), b: byte(b), a: byte(a) }
}

/// A number as it is typed: digits, and digits after a point. `bare` lets it begin with the point.
fn number(text: &str, bare: bool) -> Option<f64> {
    let (whole, after) = text.split_once('.').map_or((text, None), |(whole, after)| (whole, Some(after)));
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let fits = digits(whole) && (!whole.is_empty() || bare && after.is_some());
    (fits && after.is_none_or(|after| !after.is_empty() && digits(after))).then(|| text.parse().ok())?
}

impl Rgba {
    pub fn hsv(self) -> Hsv {
        let [r, g, b] = [self.r, self.g, self.b].map(|n| n / 255.0);
        let max = r.max(g).max(b);
        let d = max - r.min(g).min(b);
        let h = match d {
            0.0 => 0.0,
            _ if max == r => ((g - b) / d) % 6.0,
            _ if max == g => (b - r) / d + 2.0,
            _ => (r - g) / d + 4.0,
        } * 60.0;
        Hsv { h: if h < 0.0 { h + 360.0 } else { h }, s: if max == 0.0 { 0.0 } else { d / max }, v: max }
    }

    pub fn from_hsv(Hsv { h, s, v }: Hsv, a: f64) -> Self {
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let rgb = match h {
            _ if h < 60.0 => [c, x, 0.0],
            _ if h < 120.0 => [x, c, 0.0],
            _ if h < 180.0 => [0.0, c, x],
            _ if h < 240.0 => [0.0, x, c],
            _ if h < 300.0 => [x, 0.0, c],
            _ => [c, 0.0, x],
        };
        bytes(rgb.map(|n| (n + (v - c)) * 255.0), a)
    }

    /// `#rrggbb`, or `#rrggbbaa`.
    pub fn hex(self, with_alpha: bool) -> String {
        let all = [self.r, self.g, self.b, self.a];
        let mut out = String::from("#");
        for n in &all[..if with_alpha { 4 } else { 3 }] {
            let n = byte(*n) as u32;
            out.extend([n / 16, n % 16].map(|digit| char::from_digit(digit, 16).unwrap_or('0')));
        }
        out
    }

    /// As the game's files write it: `235 227 203 255`.
    pub fn literal(self) -> String {
        [self.r, self.g, self.b, self.a].map(|n| show(byte(n))).join(" ")
    }

    /// `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(r, g, b)`, `rgba(r, g, b, a)` with `a` to 1, or the game's own
    /// numbers with blanks between.
    pub fn typed(text: &str) -> Option<Self> {
        let text = trim(text);
        if let Some(hex) = text.strip_prefix('#') {
            let digits: Option<Vec<u32>> = hex.chars().map(|c| c.to_digit(16)).collect();
            let digits = digits?;
            let pairs: Vec<f64> = match digits.len() {
                3 | 4 => digits.iter().map(|n| f64::from(n * 17)).collect(),
                6 | 8 => digits.chunks(2).map(|pair| f64::from(pair[0] * 16 + pair[1])).collect(),
                _ => return None,
            };
            return Some(bytes([pairs[0], pairs[1], pairs[2]], pairs.get(3).copied().unwrap_or(255.0)));
        }
        if let Some((name, rest)) = text.split_once('(') {
            if !name.eq_ignore_ascii_case("rgb") && !name.eq_ignore_ascii_case("rgba") {
                return None;
            }
            return functional(rest.strip_suffix(')')?);
        }
        let parts = words(text);
        let all: Option<Vec<f64>> = parts.iter().map(|part| number(part, false)).collect();
        match *all? {
            [r, g, b] => Some(bytes([r, g, b], 255.0)),
            [r, g, b, a] => Some(bytes([r, g, b], a)),
            _ => None,
        }
    }

    /// How bright it is, as WCAG reckons it.
    pub fn luminance(self) -> f64 {
        let [r, g, b] = [self.r, self.g, self.b].map(|n| {
            let c = n / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// From 1 to 21, of two that let nothing through.
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// What is seen of it on `under`, which lets nothing through.
    pub fn over(self, under: Self) -> Self {
        let a = self.a / 255.0;
        let mix = |top: f64, below: f64| top * a + below * (1.0 - a);
        bytes([mix(self.r, under.r), mix(self.g, under.g), mix(self.b, under.b)], 255.0)
    }
}

/// What stands in `rgb(…)`: three numbers with a comma or a space between, and after a comma or a slash the alpha.
fn functional(inside: &str) -> Option<Rgba> {
    let mut rest = inside.trim_start_matches(is_space);
    let mut color = [0.0; 3];
    for (i, to) in color.iter_mut().enumerate() {
        if i > 0 {
            let next = rest.trim_start_matches(|c: char| is_space(c) || c == ',');
            let between = &rest[..rest.len() - next.len()];
            let commas = between.matches(',').count();
            if commas > 1 || commas == 0 && !between.contains(' ') {
                return None;
            }
            rest = next;
        }
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        *to = number(&rest[..end], false)?;
        rest = &rest[end..];
    }
    let rest = trim(rest);
    let alpha = match rest.strip_prefix([',', '/']) {
        Some(alpha) => number(trim(alpha), true)? * 255.0,
        None if rest.is_empty() => 255.0,
        None => return None,
    };
    Some(bytes(color, alpha))
}
