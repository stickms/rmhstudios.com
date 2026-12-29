//! A theme's colours as the site's variables, and the contrast check a theme passes before it is sold
//! (`lib/themes/tokens.ts`). `theme_cases.json` holds the two together: `scripts/web-rs/__tests__` writes what
//! TypeScript makes of each case, and the test here makes the same.

use serde::{Deserialize, Serialize};

/// `ThemeTokens`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tokens {
    pub v: u8,
    pub canvas_base: String,
    pub glow1: String,
    pub glow2: String,
    pub glow3: String,
    pub tint: String,
    pub tint_alpha: f64,
    pub glint_strength: f64,
    pub text: String,
    pub text_muted: String,
    pub border: String,
    pub accent: String,
    pub accent_fg: String,
    pub radius: f64,
}

impl Default for Tokens {
    /// `DEFAULT_THEME_TOKENS`.
    fn default() -> Self {
        let own = str::to_owned;
        Tokens {
            v: 2,
            canvas_base: own("#0d1b2e"),
            glow1: own("#568cff"),
            glow2: own("#aa6cff"),
            glow3: own("#34d0bc"),
            tint: own("#ffffff"),
            tint_alpha: 0.1,
            glint_strength: 1.0,
            text: own("#f4f8ff"),
            text_muted: own("#c4d2ea"),
            border: own("#2b3d59"),
            accent: own("#6cc9ff"),
            accent_fg: own("#042a41"),
            radius: 18.0,
        }
    }
}

type Rgb = [f64; 3];

/// `#rrggbb`; black for anything else.
fn parse(hex: &str) -> Rgb {
    let n = hex.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0);
    [f64::from((n >> 16) & 255), f64::from((n >> 8) & 255), f64::from(n & 255)]
}

/// Whether `hex` is a colour a theme may hold.
pub fn is_colour(hex: &str) -> bool {
    hex.strip_prefix('#').is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn byte(value: f64) -> u8 {
    (value + 0.5).floor().clamp(0.0, 255.0) as u8
}

fn hex(colour: Rgb) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::from("#");
    for part in colour {
        let n = byte(part);
        out.push(char::from(DIGITS[usize::from(n >> 4)]));
        out.push(char::from(DIGITS[usize::from(n & 15)]));
    }
    out
}

fn over(top: &str, alpha: f64, bottom: &str) -> String {
    let (t, b, k) = (parse(top), parse(bottom), alpha.clamp(0.0, 1.0));
    hex([0, 1, 2].map(|at| t[at] * k + b[at] * (1.0 - k)))
}

/// WCAG relative luminance.
pub fn luminance(colour: &str) -> f64 {
    let [r, g, b] = parse(colour).map(|c| {
        let s = c / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The most body a tint may have over this ground (`maxTintAlpha`).
pub fn max_tint(canvas: &str) -> f64 {
    if luminance(canvas) >= 0.5 { 0.65 } else { 0.3 }
}

pub const MIN_TINT: f64 = 0.04;

/// A whole number as it is written, `.66` of a radius rounded as `Math.round` does.
fn px(value: f64) -> String {
    [((value + 0.5).floor() as i64).to_string().as_str(), "px"].concat()
}

/// `lightness`: how light a colour is to the eye, the L of OKLCH.
fn lightness(colour: &str) -> f64 {
    let [r, g, b] = parse(colour).map(|byte| {
        let s = byte / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s
}

/// `groundLightness`.
fn ground_lightness(canvas: &str) -> f64 {
    let l = lightness(canvas);
    0.36 + if l < 0.5 { 0.3 } else { 0.46 } * l
}

/// `toFixed(3)` of a number between 0 and 1, without the float formatter's weight.
fn thousandths(value: f64) -> String {
    let n = (value * 1000.0 + 0.5).floor() as i64;
    let digits = (1000 + n % 1000).to_string();
    [(n / 1000).to_string().as_str(), ".", &digits[1..]].concat()
}

/// `themeCssVars`.
pub fn css_vars(t: &Tokens) -> Vec<(&'static str, String)> {
    let surface = over(&t.tint, t.tint_alpha, &t.canvas_base);
    let hover = over(&t.tint, (t.tint_alpha * 1.7).min(0.9), &t.canvas_base);
    let active = over(&t.tint, (t.tint_alpha * 2.4).min(0.95), &t.canvas_base);
    let tinted = over(&t.tint, 0.08, &t.canvas_base);
    let inked = over(&t.text, 0.05, &t.canvas_base);
    let subtle = if contrast(&tinted, &t.canvas_base) >= contrast(&inked, &t.canvas_base) { tinted } else { inked };
    let glow = |colour: &str, alpha: &str, shape: &str| {
        let [r, g, b] = parse(colour).map(|c| byte(c).to_string());
        ["radial-gradient(", shape, ", rgba(", &r, ", ", &g, ", ", &b, ", ", alpha, "), transparent 70%)"].concat()
    };
    let wash = [
        glow(&t.glow1, "0.22", "60% 55% at 0% 0%"),
        glow(&t.glow2, "0.18", "55% 50% at 100% 0%"),
        glow(&t.glow3, "0.12", "70% 45% at 50% 100%"),
    ]
    .join(", ");
    let end = over(&t.glow2, 0.35, &t.accent);
    let fill = if contrast(&t.accent_fg, &end) < 4.5 {
        "none".to_owned()
    } else {
        ["linear-gradient(135deg, ", &t.accent, ", ", &end, ")"].concat()
    };
    let ramp = |to: &str| ["linear-gradient(to ", to, ", ", &t.canvas_base, ", transparent)"].concat();
    vec![
        ("--site-bg", t.canvas_base.clone()),
        ("--site-bg-subtle", subtle),
        ("--site-surface", surface),
        ("--site-surface-hover", hover),
        ("--site-surface-active", active),
        ("--site-border", t.border.clone()),
        ("--site-text", t.text.clone()),
        ("--site-text-muted", t.text_muted.clone()),
        ("--site-accent", t.accent.clone()),
        ("--site-accent-fg", t.accent_fg.clone()),
        ("--site-accent-hover", ["color-mix(in oklab, ", &t.accent, " 82%, #000)"].concat()),
        ("--site-radius", px(t.radius)),
        ("--site-radius-sm", px((t.radius * 0.66 + 0.5).floor())),
        ("--site-theme-wash", wash),
        ("--site-accent-fill", fill),
        ("--site-theme-edge", t.canvas_base.clone()),
        ("--site-theme-ramp-top", ramp("bottom")),
        ("--site-theme-ramp-bottom", ramp("top")),
        ("--site-glow-1", t.glow1.clone()),
        ("--site-glow-2", t.glow2.clone()),
        ("--site-glow-3", t.glow3.clone()),
        ("--site-glow-4", t.accent.clone()),
        ("--site-ground-l", thousandths(ground_lightness(&t.canvas_base))),
    ]
}

/// One pair of the check: its name in the words of `components/themes/contrast-labels.ts`, what it measures to one
/// decimal, and what it has to.
#[derive(Debug, PartialEq)]
pub struct Pair {
    pub pair: &'static str,
    pub ratio: f64,
    pub need: f64,
}

impl Pair {
    pub fn passes(&self) -> bool {
        self.ratio >= self.need
    }
}

/// `lintThemeContrast`, with the pairs that pass as well.
pub fn check(t: &Tokens) -> [Pair; 3] {
    let brightest =
        [&t.glow2, &t.glow3].into_iter().fold(&t.glow1, |a, b| if luminance(b) > luminance(a) { b } else { a });
    let lit = over(brightest, 0.3, &t.canvas_base);
    let backdrop = over(&t.tint, t.tint_alpha, &lit);
    let pair = |pair, a: &str, b: &str, need| Pair { pair, ratio: (contrast(a, b) * 10.0 + 0.5).floor() / 10.0, need };
    [
        pair("text-on-glass", &t.text, &backdrop, 4.5),
        pair("muted-on-glass", &t.text_muted, &backdrop, 3.0),
        pair("accentFg-on-accent", &t.accent_fg, &t.accent, 4.5),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_what_typescript_makes() {
        let cases: serde_json::Value = serde_json::from_str(include_str!("theme_cases.json")).unwrap();
        let cases = cases.as_array().unwrap();
        assert!(cases.len() >= 5);
        for case in cases {
            let tokens: Tokens = serde_json::from_value(case["tokens"].clone()).unwrap();
            for (name, value) in css_vars(&tokens) {
                assert_eq!(case["vars"][name].as_str(), Some(value.as_str()), "{name} of {}", case["tokens"]);
            }
            assert_eq!(case["vars"].as_object().unwrap().len(), css_vars(&tokens).len());
            let failing: Vec<_> = check(&tokens).into_iter().filter(|p| !p.passes()).collect();
            let want = case["issues"].as_array().unwrap();
            assert_eq!(failing.len(), want.len(), "{}", case["tokens"]);
            for (got, want) in failing.iter().zip(want) {
                assert_eq!(want["pair"].as_str(), Some(got.pair));
                assert_eq!(want["ratio"].as_f64(), Some(got.ratio));
                assert_eq!(want["need"].as_f64(), Some(got.need));
            }
        }
    }
}
