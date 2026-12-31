//! The washes' marks as pictures (`ui/weave.ts`): woven into the cloth, bold on it for who asks for that, and on the
//! bins with the wash's name in the reader's language.

use std::f64::consts::TAU;

use gl::Texture;
use web_sys::CanvasRenderingContext2d as Pen;

use crate::engine::data::Weave;

const TILE: u32 = 64;

fn dot(pen: &Pen, x: f64, y: f64, r: f64) {
    pen.begin_path();
    let _ = pen.arc(x, y, r, 0.0, TAU);
    pen.fill();
}

/// A repeating piece of cloth in greys, which its colour goes through.
pub fn cloth(weave: Weave) -> Texture {
    let tile = f64::from(TILE);
    Texture::drawn(TILE, TILE, |pen| {
        pen.set_fill_style_str("#ffffff");
        pen.fill_rect(0.0, 0.0, tile, tile);
        pen.set_fill_style_str("rgba(0,0,0,0.22)");
        match weave {
            Weave::Solid => {
                pen.set_line_width(2.0);
                pen.set_stroke_style_str("rgba(0,0,0,0.07)");
                for i in (-64..128).step_by(8) {
                    pen.begin_path();
                    pen.move_to(i.into(), 0.0);
                    pen.line_to(f64::from(i) + tile, tile);
                    pen.stroke();
                }
            }
            Weave::Stripe => {
                for y in (0..TILE).step_by(16) {
                    pen.fill_rect(0.0, y.into(), tile, 8.0);
                }
            }
            Weave::Check => {
                for i in (0..16).filter(|i| (i % 4 + i / 4) % 2 == 0) {
                    pen.fill_rect(f64::from(i % 4 * 16), f64::from(i / 4 * 16), 16.0, 16.0);
                }
            }
            Weave::Dot => {
                for i in 0..16 {
                    dot(pen, f64::from(i % 4 * 16 + 8), f64::from(i / 4 * 16 + 8), 4.5);
                }
            }
        }
    })
    .repeat()
    .anisotropy(4.0)
}

/// The mark alone, in the pen's colour.
fn mark(pen: &Pen, weave: Weave, x: f64, y: f64, r: f64) {
    match weave {
        Weave::Solid => dot(pen, x, y, r),
        Weave::Stripe => {
            for i in [-1.0, 0.0, 1.0] {
                pen.fill_rect(x - r, y + i * (r * 0.66) - r * 0.16, r * 2.0, r * 0.33);
            }
        }
        Weave::Check => {
            pen.fill_rect(x - r, y - r, r, r);
            pen.fill_rect(x, y, r, r);
        }
        Weave::Dot => {
            for (dx, dy) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                dot(pen, x + dx * r, y + dy * r, r * 0.34);
            }
        }
    }
}

/// One dark mark on white: a garment is told by it alone.
pub fn bold(weave: Weave) -> Texture {
    let tile = f64::from(TILE);
    Texture::drawn(TILE, TILE, |pen| {
        pen.set_fill_style_str("#ffffff");
        pen.fill_rect(0.0, 0.0, tile, tile);
        pen.set_fill_style_str("#3a3a3a");
        mark(pen, weave, tile / 2.0, tile / 2.0, tile * 0.34);
    })
    .repeat()
    .anisotropy(4.0)
}

/// A bin's front: the mark and the name, on its colour made darker so that both are read.
pub fn decal(name: &str, weave: Weave, color: &str, bold: bool) -> Texture {
    let (w, h) = (256.0, 128.0);
    Texture::drawn(256, 128, |pen| {
        pen.set_fill_style_str(color);
        pen.fill_rect(0.0, 0.0, w, h);
        pen.set_fill_style_str("rgba(0,0,0,0.32)");
        pen.fill_rect(0.0, 0.0, w, h);
        pen.set_fill_style_str("#ffffff");
        let (y, r) = if bold { (44.0, 32.0) } else { (46.0, 24.0) };
        mark(pen, weave, w / 2.0, y, r);
        pen.set_font("bold 30px system-ui, -apple-system, \"Segoe UI\", sans-serif");
        pen.set_text_align("center");
        pen.set_text_baseline("middle");
        let name: String = name.to_uppercase().chars().take(14).collect();
        let _ = pen.fill_text(&name, w / 2.0, 100.0);
    })
    .anisotropy(4.0)
}
