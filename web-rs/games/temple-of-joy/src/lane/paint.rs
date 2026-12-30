//! Puts the picture on the game's canvas, in the temple's own colours as they stand on it (Dawn's before they do).

use kit::browser::web_sys::CanvasRenderingContext2d;
use kit::browser::{Canvas, window};

use super::alley::Lane;
use super::picture::{Paint, Shape};

/// The tokens, in `Paint`'s order, with Dawn's values.
const TOKENS: [(&str, &str); 6] = [
    ("--toj-ground-deep", "#f2eee3"),
    ("--toj-gold-wash", "#f6efd9"),
    ("--toj-rule-strong", "#d6cbb2"),
    ("--toj-surface", "#ffffff"),
    ("--toj-gold", "#b8912a"),
    ("--toj-gold-bright", "#e0bb54"),
];

impl Lane {
    pub fn draw(&mut self, on: &Canvas) {
        self.view = (on.width.max(1.0), on.height.max(1.0));
        let Some(g) = on.flat() else { return };
        let style = window().get_computed_style(&on.element).ok().flatten();
        let colors = TOKENS.map(|(name, dawn)| {
            let read = style.as_ref().and_then(|style| style.get_property_value(name).ok()).unwrap_or_default();
            if read.trim().is_empty() { dawn.to_owned() } else { read.trim().to_owned() }
        });
        g.set_line_cap("round");
        g.set_line_join("round");
        for shape in self.picture(on.width, on.height) {
            paint(&g, &colors, &shape);
        }
        g.set_global_alpha(1.0);
    }
}

fn paint(g: &CanvasRenderingContext2d, colors: &[String; 6], shape: &Shape) {
    let color = |paint: Paint| colors.get(paint as usize).map_or("#000000", String::as_str);
    let path = |points: &[(f64, f64)]| {
        g.begin_path();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 { g.move_to(*x, *y) } else { g.line_to(*x, *y) }
        }
    };
    match shape {
        Shape::Fill { points, paint, alpha } => {
            g.set_global_alpha(*alpha);
            g.set_fill_style_str(color(*paint));
            path(points);
            g.close_path();
            g.fill();
        }
        Shape::Stroke { points, paint, alpha, width } => {
            g.set_global_alpha(*alpha);
            g.set_stroke_style_str(color(*paint));
            g.set_line_width(width.max(0.5));
            path(points);
            g.stroke();
        }
        Shape::Disc { at, radius, paint, alpha } => {
            g.set_global_alpha(*alpha);
            g.set_fill_style_str(color(*paint));
            g.begin_path();
            if g.arc(at.0, at.1, *radius, 0.0, std::f64::consts::TAU).is_ok() {
                g.fill();
            }
        }
    }
}
