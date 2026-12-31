//! Puts the picture on the game's canvas, in Dawn's colours whatever the theme: the React lane reads its tokens before
//! its card stands (`BowlOverlay.tsx`), so it is painted by `FALLBACK_PALETTE` in Vespers too.

use kit::browser::Canvas;
use kit::browser::web_sys::CanvasRenderingContext2d;

use super::alley::Lane;
use super::picture::{Paint, Shape};

/// In `Paint`'s order: ground, gold wash, rule, surface, gold, bright gold, shade.
const COLORS: [&str; 7] = ["#f2eee3", "#f6efd9", "#d6cbb2", "#ffffff", "#b8912a", "#e0bb54", "#000000"];

impl Lane {
    pub fn draw(&mut self, on: &Canvas) {
        self.view = (on.width.max(1.0), on.height.max(1.0));
        let Some(g) = on.flat() else { return };
        g.set_line_cap("round");
        g.set_line_join("round");
        for shape in self.picture(on.width, on.height) {
            paint(&g, &shape);
        }
        g.set_global_alpha(1.0);
        let _ = g.set_global_composite_operation("source-over");
    }
}

fn paint(g: &CanvasRenderingContext2d, shape: &Shape) {
    let color = |paint: Paint| match paint {
        Paint::Warm => "#c7b285",
        Paint::Stone => "#a09680",
        _ => COLORS.get(paint as usize).copied().unwrap_or("#000000"),
    };
    let how = match shape {
        Shape::Fill { paint, .. } | Shape::Stroke { paint, .. } | Shape::Disc { paint, .. } => match paint {
            Paint::Warm | Paint::Stone => "multiply",
            _ => "source-over",
        },
    };
    let _ = g.set_global_composite_operation(how);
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
