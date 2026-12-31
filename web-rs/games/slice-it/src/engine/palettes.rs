//! A3: lane palettes that survive colour-blindness (`palettes.ts`). Bombs are also a different shape, so colour is never
//! the only signal.

pub struct LanePalette {
    pub id: &'static str,
    /// Per lane. A chart with more lanes than this wraps.
    pub lanes: [&'static str; 6],
    pub bomb: &'static str,
}

/// `LANE_PALETTES`, in the order the settings offer them; the first is the default.
pub static LANE_PALETTES: [LanePalette; 4] = [
    LanePalette {
        id: "default",
        lanes: ["#2db3f0", "#f4509f", "#22c55e", "#eab308", "#a855f7", "#f97316"],
        bomb: "#f0f1f6",
    },
    LanePalette {
        id: "deuteranopia",
        lanes: ["#0072b2", "#e69f00", "#009e73", "#f0e442", "#cc79a7", "#56b4e9"],
        bomb: "#000000",
    },
    LanePalette {
        id: "tritanopia",
        lanes: ["#ffb01f", "#00524d", "#cc79a7", "#f5f5f5", "#8a3d00", "#999999"],
        bomb: "#000000",
    },
    LanePalette {
        id: "monochrome",
        lanes: ["#f5f5f5", "#4a4a4a", "#c8c8c8", "#7a7a7a", "#e0e0e0", "#2a2a2a"],
        bomb: "#000000",
    },
];

/// `LANE_PALETTE_IDS`.
pub static LANE_PALETTE_IDS: [&str; 4] = ["default", "deuteranopia", "tritanopia", "monochrome"];

/// A stored setting as a palette; anything unknown is the default.
pub fn resolve_palette(id: &str) -> &'static LanePalette {
    LANE_PALETTES.iter().find(|palette| palette.id == id).unwrap_or(&LANE_PALETTES[0])
}

pub fn lane_color(palette: &LanePalette, lane: usize) -> &'static str {
    palette.lanes[lane % palette.lanes.len()]
}

/// WCAG relative luminance of `#rrggbb`.
pub fn relative_luminance(hex: &str) -> f64 {
    let channel = |from: usize| {
        let value = hex.get(from..from + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok());
        let c = value.map_or(f64::NAN, f64::from) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}
