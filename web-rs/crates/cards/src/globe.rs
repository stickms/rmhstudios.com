//! The still lightning globe (docs/design/navigation.md) as the picture at the end of a card's sheet: the glass at
//! night, its core, and limbs of light forking to the places a tree has them. The sums of a limb are those of
//! `web-rs/crates/ui/src/shell/tree.rs`, which draws the same globe on the pages.

use std::fmt::Write;

use crate::html::svg_uri;
use crate::theme::SCALE;
use site_ui::shell::tree::{self, Shape};

const PLANET: f64 = 180.0 * SCALE;
const NIGHT: &str = "#0b0c10";
const TONES: [&str; 4] = ["#ff6b2c", "#ff9a63", "#b9a7ff", "#8fd3ff"];

pub fn picture() -> String {
    let (w, h) = (PLANET, PLANET * 2.6);
    // The sheet shows the glass's near side: its middle stands past the card's end.
    let r = PLANET * 0.98;
    let (cx, cy) = (PLANET * 0.2 + r, h / 2.0);
    let at = |(x, y): tree::Point| format!("{:.1} {:.1}", cx + x * r, cy + y * r);

    // Places for the limbs, fanned round the near side.
    let knots: Vec<tree::Point> = [-58.0f64, -30.0, -6.0, 18.0, 44.0, 66.0]
        .iter()
        .enumerate()
        .map(|(i, degrees)| {
            let angle = degrees.to_radians();
            let reach = if i % 2 == 0 { 0.74 } else { 0.62 };
            (-angle.cos() * reach, angle.sin() * reach)
        })
        .collect();
    let shape = Shape::Column;
    let core = shape.core();
    let limbs = tree::limbs(shape, &knots);
    let mut strands = String::new();
    let mut tips = String::new();
    for (i, limb) in limbs.iter().enumerate() {
        let tone = TONES[tree::tone_of(i, limbs.len())];
        for strand in tree::STRANDS {
            let mut path = String::new();
            for step in 0..=28 {
                let p = tree::strand(core, *limb, i, strand, f64::from(step) / 28.0, 1.0);
                let _ = write!(path, "{}{}", if step == 0 { "M" } else { "L" }, at(p));
            }
            let _ = write!(
                strands,
                "<path d=\"{path}\" fill=\"none\" stroke=\"{tone}\" stroke-opacity=\".22\" stroke-width=\"{:.1}\" stroke-linecap=\"round\"/><path d=\"{path}\" fill=\"none\" stroke=\"#f6f1ff\" stroke-opacity=\".8\" stroke-width=\"{:.1}\" stroke-linecap=\"round\"/>",
                4.0 * SCALE,
                0.8 * SCALE
            );
        }
        for n in 0..4 {
            let mut path = String::new();
            for step in 0..=8 {
                let p = tree::twig(core, *limb, i, n, f64::from(step) / 8.0);
                let _ = write!(path, "{}{}", if step == 0 { "M" } else { "L" }, at(p));
            }
            let _ = write!(
                strands,
                "<path d=\"{path}\" fill=\"none\" stroke=\"{tone}\" stroke-opacity=\".55\" stroke-width=\"{:.1}\" stroke-linecap=\"round\"/>",
                0.6 * SCALE
            );
        }
        let (x, y) = limb.end;
        let _ = write!(
            tips,
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{}\" fill=\"{tone}\" fill-opacity=\".3\"/><circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{}\" fill=\"#fff\"/>",
            cx + x * r,
            cy + y * r,
            5.0 * SCALE,
            cx + x * r,
            cy + y * r,
            1.7 * SCALE
        );
    }
    let (kx, ky) = (cx + core.0 * r, cy + core.1 * r);
    let picture = format!(
        "<defs><radialGradient id=\"g\" gradientUnits=\"userSpaceOnUse\" cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\"><stop offset=\"0\" stop-color=\"#1d1730\"/><stop offset=\".7\" stop-color=\"{NIGHT}\"/><stop offset=\".955\" stop-color=\"#1b1830\"/><stop offset=\".985\" stop-color=\"#5b4a86\"/><stop offset=\"1\" stop-color=\"#8a5a6a\"/></radialGradient><radialGradient id=\"k\"><stop offset=\"0\" stop-color=\"#ffffff\"/><stop offset=\".25\" stop-color=\"#ffd9c2\"/><stop offset=\".6\" stop-color=\"{}\" stop-opacity=\".5\"/><stop offset=\"1\" stop-color=\"{}\" stop-opacity=\"0\"/></radialGradient></defs><circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"url(#g)\"/>{strands}{tips}<circle cx=\"{kx}\" cy=\"{ky}\" r=\"{}\" fill=\"url(#k)\"/>",
        TONES[0],
        TONES[0],
        r * 0.16
    );
    svg_uri(w, h, &picture)
}
