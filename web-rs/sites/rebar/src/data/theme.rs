//! `lib/rebar-rutabaga/theme.ts`: the palette of each course page, one set per dish.

#[derive(Clone, Copy, Debug)]
pub struct CourseTheme {
    pub bg: &'static str,
    pub ink: &'static str,
    pub accent: &'static str,
    pub muted: &'static str,
    pub ground: &'static str,
    pub field: &'static str,
    pub field_ink: &'static str,
    pub field2: &'static str,
    pub field2_ink: &'static str,
    pub hot: [&'static str; 3],
}

pub const COURSE_THEME: [(&str, CourseTheme); 9] = [
    (
        "birch-caviar",
        CourseTheme {
            bg: "#1238c9",
            ink: "#f2ffd6",
            accent: "#d6f08a",
            muted: "#c9d6ff",
            ground: "#ff2f92",
            field: "#f4ffd0",
            field_ink: "#0f1a6b",
            field2: "#ff8a1c",
            field2_ink: "#1d0b00",
            hot: ["#00e5c3", "#7b2cff", "#c6f53b"],
        },
    ),
    (
        "rye-espuma",
        CourseTheme {
            bg: "#5b1fd6",
            ink: "#fff1c4",
            accent: "#e0b44a",
            muted: "#e2d3ff",
            ground: "#e0213b",
            field: "#2b0f4a",
            field_ink: "#fff1c4",
            field2: "#2ee6a6",
            field2_ink: "#10002a",
            hot: ["#ff3dcf", "#0a7cff", "#f0b323"],
        },
    ),
    (
        "oyster-reverse",
        CourseTheme {
            bg: "#0b2a6e",
            ink: "#e9fbff",
            accent: "#9fd0d6",
            muted: "#b8d4ef",
            ground: "#ff5a4e",
            field: "#eafff8",
            field_ink: "#0b2a6e",
            field2: "#f7ff3c",
            field2_ink: "#1b1b00",
            hot: ["#ff2fa0", "#00a86b", "#9d4dff"],
        },
    ),
    (
        "rutabaga-400",
        CourseTheme {
            bg: "#3a0050",
            ink: "#ffe7a8",
            accent: "#e8c27a",
            muted: "#e6c8f0",
            ground: "#00e08a",
            field: "#ffe7a8",
            field_ink: "#3a0050",
            field2: "#ff4d00",
            field2_ink: "#1a0026",
            hot: ["#00c2ff", "#ff2bd6", "#c8ff00"],
        },
    ),
    (
        "cod-nitro",
        CourseTheme {
            bg: "#0a1f63",
            ink: "#f0fbff",
            accent: "#8fc4ff",
            muted: "#bcd2f5",
            ground: "#ff6a00",
            field: "#fff0f6",
            field_ink: "#0a1f63",
            field2: "#ff3fb4",
            field2_ink: "#1a0012",
            hot: ["#ffe500", "#00d68f", "#6cc4ff"],
        },
    ),
    (
        "marrow-pearls",
        CourseTheme {
            bg: "#4a0010",
            ink: "#fff4d1",
            accent: "#ff9a8c",
            muted: "#f2c4c4",
            ground: "#00c7b7",
            field: "#fff4d1",
            field_ink: "#4a0010",
            field2: "#2b0a6b",
            field2_ink: "#ffd7e0",
            hot: ["#c6ff2e", "#ff8a00", "#e3122f"],
        },
    ),
    (
        "reindeer-smoke",
        CourseTheme {
            bg: "#1d1240",
            ink: "#f6f0ff",
            accent: "#b9a7d9",
            muted: "#cbbff0",
            ground: "#ff5b00",
            field: "#102a12",
            field_ink: "#e6ffd8",
            field2: "#ffe14d",
            field2_ink: "#2a0e45",
            hot: ["#00f0ff", "#ff2a6d", "#9cff00"],
        },
    ),
    (
        "cloudberry-frozen",
        CourseTheme {
            bg: "#3b0a52",
            ink: "#fff0d0",
            accent: "#ffc24d",
            muted: "#e8c9f2",
            ground: "#00a3ff",
            field: "#fff0d0",
            field_ink: "#3b0a52",
            field2: "#ff3d8b",
            field2_ink: "#1c0010",
            hot: ["#7dff5a", "#ff6f00", "#00ffd5"],
        },
    ),
    (
        "gravel",
        CourseTheme {
            bg: "#1b1b21",
            ink: "#f3f0ea",
            accent: "#cfcac2",
            muted: "#c4c0b8",
            ground: "#00ff9d",
            field: "#1b1b21",
            field_ink: "#f3f0ea",
            field2: "#ff3b1f",
            field2_ink: "#160500",
            hot: ["#ff00e5", "#ffd400", "#4d5bff"],
        },
    ),
];

/// Five more colours a course, each clashing with its stage.
pub const COURSE_CLASH: [(&str, [&str; 5]); 9] = [
    ("birch-caviar", ["#ff6b00", "#00b3ff", "#ffd400", "#9b00ff", "#00c46a"]),
    ("rye-espuma", ["#ff5f00", "#00d1ff", "#c4ff00", "#ff2a55", "#7a4dff"]),
    ("oyster-reverse", ["#ff8a00", "#e100ff", "#00ffd0", "#ffd000", "#ff2f6d"]),
    ("rutabaga-400", ["#ff8a00", "#2f5bff", "#ffe600", "#ff3b6b", "#00ffd5"]),
    ("cod-nitro", ["#ff2bd6", "#b6ff00", "#7d3cff", "#ff5050", "#00e1ff"]),
    ("marrow-pearls", ["#ff00a8", "#00e6ff", "#ffe100", "#3d5cff", "#7bff6b"]),
    ("reindeer-smoke", ["#ff00c8", "#ffd000", "#00ff85", "#ff4500", "#3a7bff"]),
    ("cloudberry-frozen", ["#ff0066", "#b4ff00", "#2be4ff", "#8a2bff", "#ffe500"]),
    ("gravel", ["#00e5ff", "#ff7a00", "#c8ff2e", "#ff2d6f", "#a64dff"]),
];

pub fn course_theme(id: &str) -> Option<&'static CourseTheme> {
    COURSE_THEME.iter().find(|(course, _)| *course == id).map(|(_, theme)| theme)
}

pub fn course_clash(id: &str) -> Option<&'static [&'static str; 5]> {
    COURSE_CLASH.iter().find(|(course, _)| *course == id).map(|(_, clash)| clash)
}

const DARK_INK: &str = "#0b0b12";
const LIGHT_INK: &str = "#fffdf5";

fn channels(hex: &str) -> [f64; 3] {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    [16, 8, 0].map(|shift| f64::from((n >> shift) & 255) / 255.0)
}

/// Relative luminance of a `#rrggbb` colour (WCAG).
pub fn luminance(hex: &str) -> f64 {
    let [r, g, b] = channels(hex).map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG contrast of two `#rrggbb` colours.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The ink for words on a clash colour: whichever of a near-black and a near-white reads better.
pub fn clash_ink(bg: &str) -> &'static str {
    if contrast(bg, DARK_INK) >= contrast(bg, LIGHT_INK) { DARK_INK } else { LIGHT_INK }
}

/// The darkest grey of a paper or fabric scan as it is built.
pub const PAPER_LO: u8 = 0x8a;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Paper {
    /// `multiply`, `screen` or `normal`.
    pub blend: &'static str,
    pub alpha: f64,
    pub grain: f64,
}

/// How a paper scan lies on a field: the blend and opacity with the most grain that keeps the words at 4.5:1.
pub fn paper_on(field: &str, ink: &str) -> Paper {
    let lo = f64::from(PAPER_LO) / 255.0;
    let f = channels(field);
    let hex = |c: [f64; 3]| {
        let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let mut best = Paper { blend: "normal", alpha: 0.0, grain: 0.0 };
    for blend in ["multiply", "screen", "normal"] {
        let mix = |a: f64, p: f64| {
            f.map(|c| {
                let b = match blend {
                    "multiply" => c * p,
                    "screen" => 1.0 - (1.0 - c) * (1.0 - p),
                    _ => p,
                };
                c * (1.0 - a) + b * a
            })
        };
        for k in 1..=8 {
            let a = f64::from(k) / 20.0;
            let (dark, light) = (mix(a, lo), mix(a, 1.0));
            if contrast(&hex(dark), ink) < 4.6 || contrast(&hex(light), ink) < 4.6 {
                break;
            }
            let grain = dark.iter().zip(light).map(|(d, l)| (d - l).abs()).fold(0.0, f64::max) * 255.0;
            if grain > best.grain + 0.5 {
                best = Paper { blend, alpha: a, grain: grain.round() };
            }
        }
    }
    best
}

/// The CSS custom properties a course page puts on its root, in the order the TypeScript has them.
pub fn course_theme_vars(id: &str) -> Vec<(String, String)> {
    let (Some(t), Some(x)) = (course_theme(id), course_clash(id)) else { return Vec::new() };
    let p1 = paper_on(t.field, t.field_ink);
    let p2 = paper_on(t.field2, t.field2_ink);
    let var = |name: &str, value: &str| (name.to_string(), value.to_string());
    let mut vars = vec![
        var("--c-paper-blend", p1.blend),
        var("--c-paper-a", &p1.alpha.to_string()),
        var("--c-paper2-blend", p2.blend),
        var("--c-paper2-a", &p2.alpha.to_string()),
    ];
    for (i, c) in x.iter().enumerate() {
        let n = i + 1;
        let ink = clash_ink(c);
        vars.push(var(&format!("--c-x{n}"), c));
        vars.push(var(&format!("--c-x{n}-ink"), ink));
        vars.push(var(&format!("--c-x{n}-blend"), if ink == DARK_INK { "screen" } else { "multiply" }));
    }
    for (name, value) in [
        ("--c-bg", t.bg),
        ("--c-ink", t.ink),
        ("--c-accent", t.accent),
        ("--c-muted", t.muted),
        ("--c-ground", t.ground),
        ("--c-field", t.field),
        ("--c-field-ink", t.field_ink),
        ("--c-field2", t.field2),
        ("--c-field2-ink", t.field2_ink),
        ("--c-hot1", t.hot[0]),
        ("--c-hot2", t.hot[1]),
        ("--c-hot3", t.hot[2]),
    ] {
        vars.push(var(name, value));
    }
    vars
}
