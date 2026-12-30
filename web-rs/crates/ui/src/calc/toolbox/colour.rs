//! `lib/toolbox/{contrast,color-tools,css-gen}.ts`.

use super::super::js_space;
use super::sums::round;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

fn parse_hex(input: &str) -> Option<Rgb> {
    let hex = input.strip_prefix('#').unwrap_or(input);
    if !matches!(hex.len(), 3 | 4 | 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let full: String =
        if hex.len() <= 4 { hex[..3].chars().flat_map(|c| [c, c]).collect() } else { hex[..6].to_owned() };
    let byte = |at: usize| u8::from_str_radix(&full[at..at + 2], 16).ok().map(f64::from);
    Some(Rgb { r: byte(0)?, g: byte(2)?, b: byte(4)? })
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `-?\d+(\.\d+)?`
fn plain_number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    match s.split_once('.') {
        Some((a, b)) => all_digits(a) && all_digits(b),
        None => all_digits(s),
    }
}

/// `Number.parseFloat`: the number the text begins with.
pub fn parse_float(text: &str) -> f64 {
    let s = text.trim_start_matches(js_space);
    let bytes = s.as_bytes();
    let mut end = 0;
    let (mut dot, mut exponent, mut digits) = (false, false, false);
    while end < bytes.len() {
        match bytes[end] {
            b'0'..=b'9' => digits = true,
            b'+' | b'-' if end == 0 => {}
            b'.' if !dot && !exponent => dot = true,
            b'e' | b'E' if digits && !exponent => {
                let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
                if !bytes.get(end + 1 + sign).is_some_and(u8::is_ascii_digit) {
                    break;
                }
                exponent = true;
                end += sign;
            }
            _ => break,
        }
        end += 1;
    }
    let head = &s[..end];
    if head.is_empty() && (s.starts_with("Infinity") || s.starts_with("+Infinity")) {
        return f64::INFINITY;
    }
    head.parse().unwrap_or(f64::NAN)
}

fn channel(part: &str) -> Option<f64> {
    if part.strip_suffix('%').is_some_and(plain_number) {
        return Some(round(parse_float(part) / 100.0 * 255.0).clamp(0.0, 255.0));
    }
    plain_number(part).then(|| round(parse_float(part)).clamp(0.0, 255.0))
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> Rgb {
    let hue = (h % 360.0 + 360.0) % 360.0;
    let sat = s.clamp(0.0, 1.0);
    let lig = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * lig - 1.0).abs()) * sat;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = lig - c / 2.0;
    let (r, g, b) = match hue {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Rgb { r: round((r + m) * 255.0), g: round((g + m) * 255.0), b: round((b + m) * 255.0) }
}

/// Hue in degrees, saturation and lightness from 0 to 1.
pub fn rgb_to_hsl(c: Rgb) -> (f64, f64, f64) {
    let (r, g, b) = (c.r / 255.0, c.g / 255.0, c.b / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

/// A hex, `rgb()` or `hsl()` colour.
pub fn parse_color(input: &str) -> Option<Rgb> {
    let text = input.trim_matches(js_space).to_lowercase();
    if text.is_empty() {
        return None;
    }
    let function = ["rgba(", "rgb(", "hsla(", "hsl("]
        .iter()
        .find_map(|name| text.strip_prefix(name)?.strip_suffix(')').map(|body| (name.starts_with("rgb"), body)));
    let Some((is_rgb, body)) = function else { return parse_hex(&text) };
    let colour = body.split('/').next().unwrap_or_default();
    let parts: Vec<&str> = colour.split(|c| js_space(c) || c == ',').filter(|p| !p.is_empty()).collect();
    let [a, b, c, ..] = parts[..] else { return None };
    if is_rgb {
        return Some(Rgb { r: channel(a)?, g: channel(b)?, b: channel(c)? });
    }
    let h = parse_float(a.strip_suffix("deg").unwrap_or(a));
    let (s, l) = (parse_float(b), parse_float(c));
    let good = [h, s, l].iter().all(|n| n.is_finite()) && b.ends_with('%') && c.ends_with('%');
    good.then(|| hsl_to_rgb(h, s / 100.0, l / 100.0))
}

fn byte(n: f64) -> u8 {
    round(n).clamp(0.0, 255.0) as u8
}

pub fn to_hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

fn linear(c: f64) -> f64 {
    let s = c / 255.0;
    if s <= 0.040_45 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

pub fn luminance(c: Rgb) -> f64 {
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The checks of WCAG 2.2 and the ratio each asks for.
pub const CHECKS: [(&str, f64); 5] =
    [("aa-normal", 4.5), ("aa-large", 3.0), ("aaa-normal", 7.0), ("aaa-large", 4.5), ("ui", 3.0)];

pub fn format_ratio(ratio: f64) -> String {
    format!("{:.2}", (ratio * 100.0).floor() / 100.0)
}

/// The same hue at the closest lightness that reaches `target` on `bg`.
pub fn suggest_foreground(fg: Rgb, bg: Rgb, target: f64) -> Option<Rgb> {
    if contrast_ratio(fg, bg) >= target {
        return Some(fg);
    }
    let (h, s, l) = rgb_to_hsl(fg);
    let mut best: Option<(Rgb, f64)> = None;
    for dir in [-1.0, 1.0] {
        for step in 1..=1000 {
            let next = l + dir * f64::from(step) / 1000.0;
            if !(0.0..=1.0).contains(&next) {
                break;
            }
            let colour = hsl_to_rgb(h, s, next);
            if contrast_ratio(colour, bg) >= target {
                let distance = (next - l).abs();
                if best.is_none_or(|(_, d)| distance < d) {
                    best = Some((colour, distance));
                }
                break;
            }
        }
    }
    best.map(|(colour, _)| colour)
}

/// Lightness, chroma and hue.
pub fn rgb_to_oklch(c: Rgb) -> (f64, f64, f64) {
    let (lr, lg, lb) = (linear(c.r), linear(c.g), linear(c.b));
    let l = (0.412_221_470_8 * lr + 0.536_332_536_3 * lg + 0.051_445_992_9 * lb).cbrt();
    let m = (0.211_903_498_2 * lr + 0.680_699_545_1 * lg + 0.107_396_956_6 * lb).cbrt();
    let s = (0.088_302_461_9 * lr + 0.281_718_837_6 * lg + 0.629_978_700_5 * lb).cbrt();
    let big = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    let chroma = a.hypot(b);
    let hue = if chroma < 1e-4 { 0.0 } else { (b.atan2(a) * 180.0 / std::f64::consts::PI + 360.0) % 360.0 };
    (big, chroma, hue)
}

pub fn oklch_to_rgb(big: f64, c: f64, h: f64) -> Rgb {
    let a = c * (h * std::f64::consts::PI / 180.0).cos();
    let b = c * (h * std::f64::consts::PI / 180.0).sin();
    let l = (big + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (big - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (big - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    let out = |x: f64| {
        let x = x.clamp(0.0, 1.0);
        let gamma = 255.0 * if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
        round(gamma).clamp(0.0, 255.0)
    };
    Rgb {
        r: out(4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s),
        g: out(-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s),
        b: out(-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s),
    }
}

/// `String(Number(n.toFixed(places)))`.
pub fn trim(n: f64, places: usize) -> String {
    let n: f64 = format!("{n:.places$}").parse().unwrap_or(n);
    if n == 0.0 { "0".to_owned() } else { n.to_string() }
}

pub fn rgb_string(c: Rgb) -> String {
    format!("rgb({}, {}, {})", round(c.r), round(c.g), round(c.b))
}

pub fn hsl_string(c: Rgb) -> String {
    let (h, s, l) = rgb_to_hsl(c);
    format!("hsl({}, {}%, {}%)", trim(h, 0), trim(s * 100.0, 0), trim(l * 100.0, 0))
}

pub fn oklch_string(c: Rgb) -> String {
    let (l, chroma, h) = rgb_to_oklch(c);
    format!("oklch({}% {} {})", trim(l * 100.0, 1), trim(chroma, 3), trim(h, 1))
}

/// [`parse_color`], and `oklch()` too.
pub fn parse_any_color(input: &str) -> Option<Rgb> {
    let text = input.trim_matches(js_space);
    let lower = text.to_ascii_lowercase();
    let body = lower.strip_prefix("oklch(").and_then(|b| b.strip_suffix(')'));
    if let Some(body) = body {
        let parts: Vec<&str> = body.split(js_space).filter(|p| !p.is_empty()).collect();
        let number = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        if let [l, c, rest @ ..] = &parts[..] {
            let h = match rest {
                [h] => Some(h.strip_suffix("deg").unwrap_or(h)),
                [h, "deg"] => Some(*h),
                _ => None,
            };
            let (l, percent) = l.strip_suffix('%').map_or((*l, false), |l| (l, true));
            if let Some(h) = h.filter(|h| number(l) && number(c) && number(h)) {
                let (l, c, h): (f64, f64, f64) = (l.parse().ok()?, c.parse().ok()?, h.parse().ok()?);
                return Some(oklch_to_rgb(if percent { l / 100.0 } else { l }, c, h));
            }
        }
    }
    parse_color(input)
}

/// Each scheme and the degrees it turns the hue by.
pub const HARMONIES: [(&str, &[f64]); 5] = [
    ("complementary", &[0.0, 180.0]),
    ("analogous", &[-30.0, 0.0, 30.0]),
    ("triadic", &[0.0, 120.0, 240.0]),
    ("tetradic", &[0.0, 90.0, 180.0, 270.0]),
    ("split", &[0.0, 150.0, 210.0]),
];

pub fn harmony(c: Rgb, kind: &str) -> Vec<Rgb> {
    let (h, s, l) = rgb_to_hsl(c);
    let offsets = HARMONIES.iter().find(|(k, _)| *k == kind).map_or(HARMONIES[2].1, |(_, o)| o);
    offsets.iter().map(|d| hsl_to_rgb((h + d + 360.0) % 360.0, s, l)).collect()
}

pub fn shades(rgb: Rgb) -> Vec<(u16, Rgb)> {
    let (_, c, h) = rgb_to_oklch(rgb);
    let steps = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];
    let lightness = [0.97, 0.93, 0.87, 0.78, 0.68, 0.58, 0.49, 0.41, 0.33, 0.26, 0.19];
    steps
        .iter()
        .zip(lightness)
        .map(|(&step, l): (&u16, f64)| (step, oklch_to_rgb(l, c * (1.0 - (l - 0.6).abs() * 0.9), h)))
        .collect()
}

pub fn with_opacity(color: &str, percent: f64) -> String {
    match parse_color(color) {
        Some(c) if percent < 100.0 => format!("rgba({}, {}, {}, {})", c.r, c.g, c.b, trim(percent / 100.0, 2)),
        _ => color.to_owned(),
    }
}

pub struct Shadow {
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub spread: f64,
    pub color: String,
    pub opacity: f64,
    pub inset: bool,
}

pub fn box_shadow(layers: &[Shadow]) -> String {
    if layers.is_empty() {
        return "none".to_owned();
    }
    let layers: Vec<String> = layers
        .iter()
        .map(|l| {
            let inset = if l.inset { "inset " } else { "" };
            let colour = with_opacity(&l.color, l.opacity);
            format!("{inset}{}px {}px {}px {}px {colour}", l.x, l.y, l.blur, l.spread)
        })
        .collect();
    layers.join(", ")
}

/// `linear`, `radial` or `conic`, of colours at positions.
pub fn gradient(kind: &str, angle: f64, stops: &[(String, f64)]) -> String {
    let mut stops: Vec<&(String, f64)> = stops.iter().collect();
    stops.sort_by(|a, b| a.1.total_cmp(&b.1));
    let list: Vec<String> = stops.iter().map(|(color, at)| format!("{color} {}%", trim(*at, 1))).collect();
    let list = list.join(", ");
    match kind {
        "radial" => format!("radial-gradient(circle, {list})"),
        "conic" => format!("conic-gradient(from {}deg, {list})", trim(angle, 1)),
        _ => format!("linear-gradient({}deg, {list})", trim(angle, 1)),
    }
}

/// Clockwise from the top left.
pub fn border_radius(corners: [f64; 4], unit: &str) -> String {
    let [tl, tr, br, bl] = corners.map(|n| format!("{}{}", trim(n, 4), if n == 0.0 { "" } else { unit }));
    if tl == tr && tr == br && br == bl {
        tl
    } else if tl == br && tr == bl {
        format!("{tl} {tr}")
    } else if tr == bl {
        format!("{tl} {tr} {br}")
    } else {
        format!("{tl} {tr} {br} {bl}")
    }
}

/// A size that grows with the window: `[min px, max px, min viewport, max viewport, root px]`.
pub fn fluid_clamp(v: [f64; 5]) -> Option<String> {
    let [min, max, min_vp, max_vp, root] = v;
    if !(max_vp > min_vp && root > 0.0) {
        return None;
    }
    let slope = (max - min) / (max_vp - min_vp);
    let intercept = min - slope * min_vp;
    let rem = |px: f64| format!("{}rem", trim(px / root, 4));
    let sign = if slope < 0.0 { '-' } else { '+' };
    let preferred = format!("{}rem {sign} {}vw", trim(intercept / root, 4), trim(slope.abs() * 100.0, 4));
    let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
    Some(format!("clamp({}, {preferred}, {})", rem(lo), rem(hi)))
}

/// `direction`, `wrap`, `justify`, `align` and the gap, leaving out what CSS does anyway.
pub fn flex_css(direction: &str, wrap: &str, justify: &str, align: &str, gap: f64) -> String {
    let mut lines = vec!["display: flex;".to_owned()];
    for (name, value, usual) in [
        ("flex-direction", direction, "row"),
        ("flex-wrap", wrap, "nowrap"),
        ("justify-content", justify, "flex-start"),
        ("align-items", align, "stretch"),
    ] {
        if value != usual {
            lines.push(format!("{name}: {value};"));
        }
    }
    if gap > 0.0 {
        lines.push(format!("gap: {}px;", trim(gap, 4)));
    }
    lines.join("\n")
}
