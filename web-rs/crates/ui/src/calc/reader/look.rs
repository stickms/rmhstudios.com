//! How a book looks (`lib/library/reader-look.ts`, `book-style.ts`, `page-ambience.ts`): the saved choices under
//! `rmh-reader-look`, the colours they give the page and what surrounds it.

use serde_json::{Map, Value};

pub const LOOK_KEY: &str = "rmh-reader-look";
pub const OLD_THEME_KEY: &str = "rmh-epub-theme";

/// Lightest first. `original` leaves a book its own colours.
pub const THEMES: [(&str, &str, &str); 10] = [
    ("original", "#ffffff", "#1a1a1a"),
    ("cream", "#fbf5e6", "#2f2a22"),
    ("sepia", "#f4ecd8", "#3a2f23"),
    ("nature", "#dfe9d8", "#20301f"),
    ("rose", "#f8e7e4", "#3b2526"),
    ("mist", "#e4eaf0", "#1f2b37"),
    ("dusk", "#363a43", "#eceae4"),
    ("forest", "#14201b", "#cfdcd0"),
    ("dark", "#15151a", "#d7d7db"),
    ("black", "#000000", "#c9c9c9"),
];
pub const AROUNDS: [&str; 5] = ["site", "page", "average", "blur", "custom"];
pub const LINES: [f64; 4] = [0.0, 1.4, 1.6, 1.8];
pub const SIZE_MIN: f64 = 0.7;
pub const SIZE_MAX: f64 = 1.8;
/// `TEXT_FONT_IDS` (`lib/appearance/fonts.ts`).
pub const FONTS: [&str; 13] = [
    "neue-montreal",
    "dm-sans",
    "inter",
    "geist",
    "ibm-plex-sans",
    "public-sans",
    "charter",
    "source-serif-4",
    "literata",
    "newsreader",
    "lora",
    "merriweather",
    "spectral",
];

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub theme: String,
    pub page: String,
    pub text: String,
    /// `book` or one of [`FONTS`].
    pub font: String,
    pub size: f64,
    pub line: f64,
    pub around: String,
    pub around_color: String,
}

/// An EPUB opens dark, a PDF as it was printed.
pub fn default_look(epub: bool) -> Look {
    Look {
        theme: if epub { "dark" } else { "original" }.into(),
        page: "#fbf5e6".into(),
        text: "#2f2a22".into(),
        font: "book".into(),
        size: 1.0,
        line: 0.0,
        around: "site".into(),
        around_color: "#2b2f36".into(),
    }
}

fn is_hex(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A look from untrusted parts: anything that is not a valid value is the default's (`normalizeLook`).
pub fn normalize(raw: &Value, epub: bool) -> Look {
    let d = default_look(epub);
    let one = |key: &str, ok: &dyn Fn(&str) -> bool, or: &String| {
        raw[key].as_str().filter(|v| ok(v)).map_or_else(|| or.clone(), str::to_owned)
    };
    let hex =
        |key: &str, or: &String| raw[key].as_str().filter(|v| is_hex(v)).map_or_else(|| or.clone(), str::to_lowercase);
    let number = |key: &str| raw[key].as_f64().or_else(|| raw[key].as_str()?.trim().parse().ok());
    let size = number("size")
        .filter(|s| s.is_finite() && *s > 0.0)
        .map_or(d.size, |s| ((s * 10.0).round() / 10.0).clamp(SIZE_MIN, SIZE_MAX));
    Look {
        theme: one("theme", &|v| v == "custom" || THEMES.iter().any(|t| t.0 == v), &d.theme),
        page: hex("page", &d.page),
        text: hex("text", &d.text),
        font: one("font", &|v| v == "book" || FONTS.contains(&v), &d.font),
        size,
        line: raw["line"].as_f64().filter(|l| LINES.contains(l)).unwrap_or(d.line),
        around: one("around", &|v| AROUNDS.contains(&v), &d.around),
        around_color: hex("aroundColor", &d.around_color),
    }
}

impl Look {
    pub fn value(&self) -> Value {
        // Whole numbers are written as the TypeScript writes them.
        let number = |n: f64| if n.fract() == 0.0 { Value::from(n as i64) } else { Value::from(n) };
        let mut map = Map::new();
        for (key, value) in [
            ("theme", Value::from(self.theme.clone())),
            ("page", self.page.clone().into()),
            ("text", self.text.clone().into()),
            ("font", self.font.clone().into()),
            ("size", number(self.size)),
            ("line", number(self.line)),
            ("around", self.around.clone().into()),
            ("aroundColor", self.around_color.clone().into()),
        ] {
            map.insert(key.into(), value);
        }
        Value::Object(map)
    }

    /// The page and text colours.
    pub fn colors(&self) -> (String, String) {
        match THEMES.iter().find(|t| t.0 == self.theme) {
            Some((_, page, text)) => ((*page).into(), (*text).into()),
            None => (self.page.clone(), self.text.clone()),
        }
    }

    /// What in a look moves where lines break (`layoutPart`), written as JavaScript writes it.
    pub fn layout_part(&self) -> String {
        format!("{}/{}/{}", self.font, self.size, self.line)
    }
}

pub type Rgb = [f64; 3];

pub fn parse_hex(hex: &str) -> Rgb {
    let n = u32::from_str_radix(hex.trim().trim_start_matches('#'), 16).unwrap_or(0);
    [((n >> 16) & 255) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64]
}

pub fn to_hex(rgb: Rgb) -> String {
    let [r, g, b] = rgb.map(|v| v.round().clamp(0.0, 255.0) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn luminance(hex: &str) -> f64 {
    let [r, g, b] = parse_hex(hex).map(|c| {
        let s = c / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn readable(hex: &str) -> &'static str {
    if contrast(hex, "#ffffff") >= contrast(hex, "#111111") { "#ffffff" } else { "#111111" }
}

pub fn mix(a: &str, b: &str, t: f64) -> String {
    let (from, to) = (parse_hex(a), parse_hex(b));
    to_hex([0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t))
}

/// Ink for a ground of any colour, 4.5:1 always (`inkOn`).
pub fn ink_on(ground: &str) -> String {
    let ink = readable(ground);
    if contrast(ink, ground) >= 4.5 {
        ink.into()
    } else if contrast("#000000", ground) > contrast("#ffffff", ground) {
        "#000000".into()
    } else {
        "#ffffff".into()
    }
}

/// A text colour that reads on `page` (`textFor`).
pub fn text_for(page: &str) -> String {
    let soft = if readable(page) == "#ffffff" { "#ececec" } else { "#1a1a1a" };
    if contrast(soft, page) >= 4.5 { soft.into() } else { ink_on(page) }
}

/// The site's tokens on a ground of one colour (`groundTokens`), and the colour scheme, as an inline style.
pub fn ground_style(ground: &str, ink: Option<&str>) -> Vec<(&'static str, String)> {
    let ink = ink.filter(|ink| contrast(ink, ground) >= 7.0).map_or_else(|| ink_on(ground), str::to_owned);
    let away = if ink == "#ffffff" || luminance(&ink) > 0.4 { "#000000" } else { "#ffffff" };
    let shade = |amount: f64| {
        let near = mix(ground, &ink, amount);
        if contrast(&near, &ink) >= 7.0 { near } else { mix(ground, away, amount * 1.6) }
    };
    let subtle = shade(0.09);
    let surface = shade(0.04);
    let grounds = [ground.to_owned(), surface.clone(), subtle.clone()];
    let first_of = |choices: Vec<String>, ratio: f64| {
        choices
            .into_iter()
            .find(|choice| grounds.iter().all(|g| contrast(choice, g) >= ratio))
            .unwrap_or_else(|| ink.clone())
    };
    let softer = |amounts: &[f64]| amounts.iter().map(|t| mix(&ink, ground, *t)).collect::<Vec<_>>();
    let scheme = if luminance(ground) < 0.5 { "dark" } else { "light" };
    vec![
        ("--site-bg", ground.to_owned()),
        ("--site-surface", surface),
        ("--site-bg-subtle", subtle.clone()),
        ("--site-surface-hover", subtle),
        ("--site-border", mix(ground, &ink, 0.24)),
        ("--site-edge", first_of(softer(&[0.5, 0.4, 0.3, 0.2, 0.1]), 3.0)),
        ("--site-text", ink.clone()),
        ("--site-text-muted", first_of(softer(&[0.38, 0.28, 0.18, 0.08]), 4.5)),
        ("--site-accent", ink.clone()),
        ("--site-accent-fg", ground.to_owned()),
        ("--site-danger", first_of(["#c40016", "#ff8d90", "#ffc9ca", "#7a000e"].map(str::to_owned).into(), 4.5)),
        ("color-scheme", scheme.to_owned()),
    ]
}

/// How much of a coloured pixel's own colour stays when a page is re-inked.
pub const INK_KEEP: f64 = 0.85;

/// A picture on a page, as fractions of it: left, top, right, bottom.
pub type PictureBox = [f64; 4];
pub const MAX_PICTURES: usize = 8;

/// The pictures on a PDF page, from pdf.js's `imageCoordinates` (`pictureBoxes`).
pub fn picture_boxes(corners: &[f64]) -> Vec<PictureBox> {
    let mut boxes: Vec<(PictureBox, f64)> = corners
        .as_chunks::<6>()
        .0
        .iter()
        .map(|c| {
            let xs = [c[0], c[2], c[4], c[2] + c[4] - c[0]];
            let ys = [c[1], c[3], c[5], c[3] + c[5] - c[1]];
            let low = |v: [f64; 4]| v.into_iter().fold(f64::MAX, f64::min).clamp(0.0, 1.0);
            let high = |v: [f64; 4]| v.into_iter().fold(f64::MIN, f64::max).clamp(0.0, 1.0);
            let b = [low(xs), low(ys), high(xs), high(ys)];
            (b, (b[2] - b[0]) * (b[3] - b[1]))
        })
        .collect();
    // Pictures over most of a page are the page: a scan, re-inked like any other.
    if boxes.iter().map(|b| b.1).sum::<f64>() > 0.6 {
        return Vec::new();
    }
    boxes.retain(|b| b.1 > 0.004);
    boxes.sort_by(|a, b| b.1.total_cmp(&a.1));
    boxes.into_iter().take(MAX_PICTURES).map(|b| b.0).collect()
}

/// Pixels from the top left, four bytes each.
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// Re-inks a page in place, as the page shader does (`inkPixels`).
pub fn ink_pixels(pixels: &mut Pixels, page: &str, text: &str, pictures: &[PictureBox]) {
    let (paper, from) = (parse_hex(page), parse_hex(text));
    let light_page = luminance(page) > 0.4;
    let (width, height) = (pixels.width, pixels.height);
    for (at, px) in pixels.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = ((at % width) as f64 + 0.5) / width as f64;
        let y = ((at / width) as f64 + 0.5) / height as f64;
        let own = [px[0], px[1], px[2]].map(f64::from);
        let out = if !pictures.iter().any(|b| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3]) {
            let light = (0.2126 * own[0] + 0.7152 * own[1] + 0.0722 * own[2]) / 255.0;
            [0, 1, 2].map(|k| {
                (from[k] + (paper[k] - from[k]) * light + (own[k] - light * 255.0) * INK_KEEP).clamp(0.0, 255.0)
            })
        } else if light_page {
            [0, 1, 2].map(|k| own[k] * paper[k] / 255.0)
        } else {
            continue;
        };
        for k in 0..3 {
            px[k] = out[k].round() as u8;
        }
    }
}

pub fn average(pages: &[Pixels]) -> Option<String> {
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    for page in pages {
        for px in page.data.as_chunks::<4>().0 {
            for k in 0..3 {
                sum[k] += f64::from(px[k]);
            }
            count += 1.0;
        }
    }
    (count > 0.0).then(|| to_hex(sum.map(|s| s / count)))
}

pub const BACKDROP: (usize, usize) = (48, 30);

fn blur_line(from: &[f64], to: &mut [f64], start: usize, step: usize, count: usize, radius: isize) {
    for i in 0..count {
        let sum: f64 = (-radius..=radius)
            .map(|d| from[start + (i as isize + d).clamp(0, count as isize - 1) as usize * step])
            .sum();
        to[start + i * step] = sum / (radius * 2 + 1) as f64;
    }
}

/// The pages side by side, stretched and blurred, every pixel held where ink on `average` reads (`blurredBackdrop`).
pub fn backdrop(pages: &[Pixels], average: &str) -> Pixels {
    let (width, height) = BACKDROP;
    let channels = [0, 1, 2].map(|channel| {
        let mut line = vec![0.0; width * height];
        for y in 0..height {
            for x in 0..width {
                let across = (x as f64 + 0.5) / width as f64 * pages.len() as f64;
                let page = &pages[(across.floor() as usize).min(pages.len() - 1)];
                let px = (((across % 1.0) * page.width as f64).floor() as usize).min(page.width - 1);
                let py =
                    ((((y as f64 + 0.5) / height as f64) * page.height as f64).floor() as usize).min(page.height - 1);
                line[y * width + x] = f64::from(page.data[(py * page.width + px) * 4 + channel]);
            }
        }
        let mut other = vec![0.0; line.len()];
        for _ in 0..3 {
            for y in 0..height {
                blur_line(&line, &mut other, y * width, 1, width, 4);
            }
            std::mem::swap(&mut line, &mut other);
            for x in 0..width {
                blur_line(&line, &mut other, x, width, height, 3);
            }
            std::mem::swap(&mut line, &mut other);
        }
        line
    });
    let mean = parse_hex(average);
    let ink = luminance(&ink_on(average));
    let mut data = vec![0u8; width * height * 4];
    for i in 0..width * height {
        let own = [channels[0][i], channels[1][i], channels[2][i]];
        let towards = |t: f64| [0, 1, 2].map(|k| own[k] + (mean[k] - own[k]) * t);
        let reads = |color: Rgb| {
            let light = luminance(&to_hex(color));
            (light.max(ink) + 0.05) / (light.min(ink) + 0.05) >= 4.5
        };
        let mut color = own;
        if !reads(own) {
            let (mut less, mut enough) = (0.0, 1.0);
            for _ in 0..6 {
                let t = (less + enough) / 2.0;
                if reads(towards(t)) { enough = t } else { less = t }
            }
            color = towards(enough);
        }
        for k in 0..3 {
            data[i * 4 + k] = color[k].round().clamp(0.0, 255.0) as u8;
        }
        data[i * 4 + 3] = 255;
    }
    Pixels { width, height, data }
}

/// The stylesheet written into an EPUB's sections (`bookCss`).
pub fn book_css(look: &Look, family: Option<&str>) -> String {
    let (page, text) = look.colors();
    let mut rules = vec![format!("html, body {{ background: {page} !important; color: {text} !important; }}")];
    if look.theme != "original" {
        rules.push(format!(
            "body *:not(svg):not(body svg *) {{ color: {text} !important; -webkit-text-fill-color: {text} !important; background-color: transparent !important; }}"
        ));
        rules.push("a[href] { text-decoration: underline !important; }".into());
    }
    if luminance(&page) < 0.2 {
        rules.push("img, body svg:not(:has(image)) { background-color: #f4f1ea !important; }".into());
    }
    if let Some(family) = family {
        let set: String = ["pre", "code", "kbd", "samp", "tt", "math", "svg"]
            .iter()
            .map(|tag| format!(":not({tag}):not(body {tag} *)"))
            .collect();
        rules.push(format!("body, body *{set} {{ font-family: {family} !important; }}"));
    }
    if look.line != 0.0 {
        rules.push(format!(
            "body, body :is(p, li, dd, dt, blockquote, div, span) {{ line-height: {} !important; }}",
            look.line
        ));
    }
    rules.join("\n")
}

/// The `@font-face` blocks of a sheet.
pub fn face_rules(css: &str) -> impl Iterator<Item = &str> {
    css.match_indices("@font-face").filter_map(|(at, _)| {
        let rest = &css[at..];
        Some(&rest[..=rest.find('}')?])
    })
}

/// Of a sheet of `@font-face` rules, the ones that hold a letter of `text` (`facesFor`).
pub fn faces_for(css: &str, text: &str, italic: bool) -> String {
    let letters: std::collections::BTreeSet<u32> = text.chars().map(u32::from).collect();
    let value = |rule: &'_ str, name: &str| {
        let at = rule.find(name)? + name.len();
        Some(rule[at..].split([';', '}']).next()?.trim().to_owned())
    };
    face_rules(css)
        .filter(|rule| {
            italic || !value(rule, "font-style:").is_some_and(|v| v.starts_with("italic") || v.starts_with("oblique"))
        })
        .filter(|rule| {
            let Some(ranges) = value(rule, "unicode-range:") else { return true };
            ranges.split(',').any(|range| {
                let range = range.trim().trim_start_matches("U+").trim_start_matches("u+");
                let (from, to) = range.split_once('-').unwrap_or((range, range));
                let hex = |t: &str, q: char| u32::from_str_radix(&t.trim().replace('?', &q.to_string()), 16).ok();
                match (hex(from, '0'), hex(to, 'F')) {
                    (Some(low), Some(high)) if low <= high => letters.range(low..=high).next().is_some(),
                    _ => false,
                }
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_saved_look_is_read_as_the_typescript_reads_it() {
        assert_eq!(normalize(&Value::Null, true).theme, "dark");
        let look = normalize(&json!({ "theme": "nope", "size": 9, "line": 1.6, "page": "#ABCDEF" }), false);
        assert_eq!((look.theme.as_str(), look.size, look.line, look.page.as_str()), ("original", 1.8, 1.6, "#abcdef"));
        assert_eq!(look.layout_part(), "book/1.8/1.6");
        assert_eq!(default_look(true).value()["size"].to_string(), "1");
        for (_, page, text) in THEMES {
            assert!(contrast(page, text) >= 7.0);
            for (name, value) in ground_style(page, Some(text)) {
                if name == "--site-text-muted" {
                    assert!(contrast(&value, page) >= 4.5);
                }
            }
        }
    }

    #[test]
    fn faces_are_cut_to_the_letters() {
        let css = "@font-face { unicode-range: U+0000-00FF; a:1 } @font-face { unicode-range: U+4??; a:2 }";
        assert!(faces_for(css, "abc", false).contains("a:1") && !faces_for(css, "abc", false).contains("a:2"));
    }
}
