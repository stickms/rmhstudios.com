//! The planet's colours, read from the site's tokens so every theme reaches the globe (`lib/globe/palette.ts`). Twelve
//! vec3: ink, lit, shade, rim, accent, halo, (land, sea, graticule alpha), (ring, halo alpha, sheen), the halftone
//! rows (the view's), then the three pastels the dots are inked in.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element};

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn luma(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Any CSS colour (a token's computed value) as sRGB, read back off a one-pixel canvas.
fn rgb(probe: &CanvasRenderingContext2d, css: &str) -> Option<Rgb> {
    let value = css.trim();
    if value.is_empty() {
        return None;
    }
    probe.clear_rect(0.0, 0.0, 1.0, 1.0);
    probe.set_fill_style_str("#000");
    probe.set_fill_style_str(value);
    probe.fill_rect(0.0, 0.0, 1.0, 1.0);
    let d = probe.get_image_data(0.0, 0.0, 1.0, 1.0).ok()?.data();
    Some([d[0], d[1], d[2]].map(|c| f32::from(c) / 255.0))
}

fn probe() -> Option<CanvasRenderingContext2d> {
    let canvas: web_sys::HtmlCanvasElement = document().create_element("canvas").ok()?.unchecked_into();
    canvas.set_width(1);
    canvas.set_height(1);
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"willReadFrequently".into(), &true.into());
    canvas.get_context_with_context_options("2d", &options).ok()?.map(JsCast::unchecked_into)
}

/// Fills `out` from the tokens as they apply to `el`, leaving the rows alone.
pub fn read(el: &Element, out: &mut [f32; 36]) {
    let (Some(probe), Some(style)) = (probe(), window().get_computed_style(el).ok().flatten()) else { return };
    let token = |name: &str, fallback: Rgb| {
        rgb(&probe, &style.get_property_value(name).unwrap_or_default()).unwrap_or(fallback)
    };
    // The fallbacks are the Orbit tokens' Day values.
    let text = token("--site-text", [0.059, 0.063, 0.071]);
    let bg = token("--site-bg", [0.937, 0.933, 0.918]);
    let surface = token("--site-surface", [1.0; 3]);
    let accent = token("--site-accent", [0.702, 0.208, 0.027]);
    let night = luma(bg) < luma(text);
    let lilac = token("--pastel-lilac", [0.769, 0.69, 0.91]);
    let rose = token("--pastel-rose", [0.941, 0.714, 0.769]);
    let peach = token("--pastel-peach", [0.941, 0.8, 0.667]);
    let cream = token("--pastel-cream", [1.0, 0.957, 0.894]);
    // By day the pastels are taken a shade toward the ink so a dot holds on the pale body.
    let dot = |c: Rgb| if night { c } else { mix(c, text, 0.3) };
    let white = [1.0; 3];
    let body = if night {
        [
            mix(mix(bg, text, 0.11), lilac, 0.12),
            mix(mix(bg, [0.0; 3], 0.45), lilac, 0.06),
            mix(bg, text, 0.36),
            accent,
            mix(bg, text, 0.3),
            [0.95, 0.24, 0.1],
            [0.38, 0.3, 0.035],
        ]
    } else {
        [
            mix(mix(surface, white, 0.5), cream, 0.5),
            mix(mix(surface, text, 0.12), lilac, 0.3),
            mix(mix(surface, text, 0.2), lilac, 0.4),
            accent,
            mix(surface, white, 0.5),
            [0.92, 0.26, 0.13],
            [0.42, 0.75, 0.05],
        ]
    };
    out[..3].copy_from_slice(&text);
    out[3..24].copy_from_slice(body.as_flattened());
    out[27..].copy_from_slice([dot(lilac), dot(rose), dot(peach)].as_flattened());
}
