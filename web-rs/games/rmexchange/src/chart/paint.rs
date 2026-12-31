//! The chart on its canvas. The theme's colours are read from the page each time, so a theme's change is seen at the
//! next draw.

use kit::browser::{Canvas, document, window};
use web_sys::CanvasRenderingContext2d as Ctx;

use super::{AXIS_H, AXIS_W, Chart, Scale, Scene, Tool};
use crate::engine::decimal::{fixed, number};
use crate::engine::drawings::{FIB_LEVELS, Kind, Projected, Pt, fib_price, text_box};
use crate::engine::indicators::Point;
use crate::store::Store;
use crate::when;

struct Colours {
    bg: String,
    text: String,
    border: String,
    ink: String,
    accent: String,
    up: String,
    down: String,
    font: String,
}

/// The computed colour of the hidden swatch for a token (`ui/trade.rs`), which is a colour a canvas can read whatever
/// the theme writes.
fn colour(name: &str, or: &str) -> String {
    let found = document().query_selector(&["[data-swatch='", name, "']"].concat()).ok().flatten();
    found
        .and_then(|el| window().get_computed_style(&el).ok().flatten())
        .and_then(|style| style.get_property_value("color").ok())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| or.to_owned())
}

fn colours(canvas: &Canvas) -> Colours {
    let font = window()
        .get_computed_style(&canvas.element)
        .ok()
        .flatten()
        .and_then(|style| style.get_property_value("font-family").ok())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "sans-serif".into());
    Colours {
        bg: colour("bg", "#fff"),
        text: colour("muted", "#666"),
        border: colour("border", "#ddd"),
        ink: colour("ink", "#111"),
        accent: colour("accent", "#2563eb"),
        up: colour("up", "#0a0"),
        down: colour("down", "#a00"),
        font,
    }
}

fn line(c: &Ctx, from: (f64, f64), to: (f64, f64)) {
    c.begin_path();
    c.move_to(from.0, from.1);
    c.line_to(to.0, to.1);
    c.stroke();
}

fn dash(c: &Ctx, pattern: &[f64]) {
    let list = js_sys::Array::new();
    for n in pattern {
        list.push(&(*n).into());
    }
    let _ = c.set_line_dash(&list);
}

fn path(c: &Ctx, points: impl Iterator<Item = (f64, f64)>) {
    c.begin_path();
    for (i, (x, y)) in points.enumerate() {
        if i == 0 {
            c.move_to(x, y);
        } else {
            c.line_to(x, y);
        }
    }
    c.stroke();
}

fn series(c: &Ctx, scene: &Scene, scale: &Scale, points: &[Point]) {
    let seen = points.iter().filter(|p| p.at + 1 >= scene.from && p.at <= scene.to);
    path(c, seen.map(|p| (scene.x(p.at as f64), scale.y(p.value))));
}

/// Round steps that leave about `room` pixels between them.
fn ticks(scale: &Scale, room: f64) -> (f64, Vec<f64>) {
    let wanted = (scale.max - scale.min) / (scale.height / room).max(1.0);
    let magnitude = 10f64.powf(wanted.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * magnitude)
        .find(|s| *s >= wanted)
        .unwrap_or(10.0 * magnitude)
        .max(0.01);
    let mut out = Vec::new();
    let mut v = (scale.min / step).ceil() * step;
    while v <= scale.max && out.len() < 40 {
        out.push(v);
        v += step;
    }
    (step, out)
}

fn tag(c: &Ctx, x: f64, y: f64, w: f64, text: &str, fill: &str, ink: &str) {
    c.set_fill_style_str(fill);
    c.fill_rect(x, y - 9.0, w, 18.0);
    c.set_fill_style_str(ink);
    let _ = c.fill_text(text, x + 6.0, y);
}

pub fn draw(chart: &mut Chart, store: &Store, on: &Canvas) {
    chart.width = on.width;
    chart.height = on.height;
    let Some(c) = on.flat() else { return };
    let k = colours(on);
    let scene = Scene::of(chart, store);
    let w = scene.plot_w;
    let bottom = (on.height - AXIS_H).max(0.0);
    c.set_fill_style_str(&k.bg);
    c.fill_rect(0.0, 0.0, on.width, on.height);
    c.set_font(&["12px ", &k.font].concat());
    c.set_text_baseline("middle");
    c.set_line_width(1.0);
    // Grid and price axes.
    for scale in [Some(scene.main), scene.rsi, scene.macd].into_iter().flatten() {
        let (_, at) = ticks(&scale, 48.0);
        for v in at {
            let y = scale.y(v);
            if y < scale.top + 6.0 || y > scale.top + scale.height - 6.0 {
                continue;
            }
            c.set_stroke_style_str(&k.border);
            line(&c, (0.0, y), (w, y));
            c.set_fill_style_str(&k.text);
            let _ = c.fill_text(&fixed(v, 2), w + 6.0, y);
        }
    }
    let every = (90.0 / chart.bar_w).ceil().max(1.0) as usize;
    let mut i = scene.from.next_multiple_of(every);
    while i < scene.to {
        let x = scene.x(i as f64);
        if x >= 0.0 && x <= w {
            c.set_stroke_style_str(&k.border);
            line(&c, (x, 0.0), (x, bottom));
            c.set_fill_style_str(&k.text);
            c.set_text_align("center");
            let _ = c.fill_text(&when::axis(scene.times[i], scene.seconds), x, bottom + AXIS_H / 2.0);
            c.set_text_align("left");
        }
        i += every;
    }
    c.set_stroke_style_str(&k.border);
    line(&c, (w, 0.0), (w, bottom));
    line(&c, (0.0, bottom), (on.width, bottom));
    for scale in [scene.rsi, scene.macd].into_iter().flatten() {
        line(&c, (0.0, scale.top), (on.width, scale.top));
    }

    c.save();
    c.begin_path();
    c.rect(0.0, 0.0, w, bottom);
    c.clip();
    let body = (chart.bar_w * 0.8).max(1.0);
    // Volume under the bars, in the foot of the price pane.
    if !scene.volume.is_empty() && scene.volume_max > 0.0 {
        c.set_fill_style_str(&k.border);
        let room = scene.main.height * 0.18;
        for (i, v) in scene.volume.iter().enumerate().take(scene.to).skip(scene.from) {
            let h = v / scene.volume_max * room;
            c.fill_rect(scene.x(i as f64) - body / 2.0, scene.main.height - h, body, h);
        }
    }
    let mut last = None;
    if scene.tick {
        c.set_stroke_style_str(&k.ink);
        c.set_line_width(2.0);
        path(&c, (scene.from..scene.to).map(|i| (scene.x(i as f64), scene.main.y(scene.values[i]))));
        c.set_line_width(1.0);
        last = scene.values.last().map(|v| (*v, k.ink.clone()));
    } else {
        for (i, bar) in store.candles.iter().enumerate().take(scene.to).skip(scene.from) {
            let (open, close) = (number(&bar.o), number(&bar.c));
            let tone = if close >= open { &k.up } else { &k.down };
            c.set_fill_style_str(tone);
            let x = scene.x(i as f64);
            let (high, low) = (scene.main.y(number(&bar.h)), scene.main.y(number(&bar.l)));
            c.fill_rect(x - 0.5, high, 1.0, (low - high).max(1.0));
            let (a, b) = (scene.main.y(open), scene.main.y(close));
            c.fill_rect(x - body / 2.0, a.min(b), body, (a - b).abs().max(1.0));
        }
        if let Some(bar) = store.candles.last() {
            let tone = if number(&bar.c) >= number(&bar.o) { &k.up } else { &k.down };
            last = Some((number(&bar.c), tone.clone()));
        }
    }
    c.set_stroke_style_str(&k.ink);
    series(&c, &scene, &scene.main, &scene.ma);
    dash(&c, &[6.0, 4.0]);
    series(&c, &scene, &scene.main, &scene.ema);
    c.set_stroke_style_str(&k.text);
    dash(&c, &[2.0, 3.0]);
    series(&c, &scene, &scene.main, &scene.vwap);
    let band = |pick: fn(&crate::engine::indicators::Band) -> f64| {
        scene.bb.iter().map(|b| Point { at: b.at, value: pick(b) }).collect::<Vec<_>>()
    };
    series(&c, &scene, &scene.main, &band(|b| b.middle));
    dash(&c, &[6.0, 4.0]);
    series(&c, &scene, &scene.main, &band(|b| b.upper));
    series(&c, &scene, &scene.main, &band(|b| b.lower));
    dash(&c, &[]);
    if let Some(scale) = &scene.rsi {
        c.set_stroke_style_str(&k.border);
        dash(&c, &[6.0, 4.0]);
        for level in [70.0, 30.0] {
            line(&c, (0.0, scale.y(level)), (w, scale.y(level)));
        }
        dash(&c, &[]);
        c.set_stroke_style_str(&k.ink);
        series(&c, &scene, scale, &scene.rsi_points);
        c.set_fill_style_str(&k.text);
        let _ = c.fill_text("RSI (14)", 6.0, scale.top + 10.0);
    }
    if let Some(scale) = &scene.macd {
        let zero = scale.y(0.0);
        for m in scene.macd_points.iter().filter(|m| m.at >= scene.from && m.at < scene.to) {
            c.set_fill_style_str(if m.hist >= 0.0 { &k.up } else { &k.down });
            let y = scale.y(m.hist);
            c.fill_rect(scene.x(m.at as f64) - body / 2.0, y.min(zero), body, (y - zero).abs().max(1.0));
        }
        c.set_stroke_style_str(&k.ink);
        series(
            &c,
            &scene,
            scale,
            &scene.macd_points.iter().map(|m| Point { at: m.at, value: m.macd }).collect::<Vec<_>>(),
        );
        c.set_stroke_style_str(&k.text);
        series(
            &c,
            &scene,
            scale,
            &scene.macd_points.iter().map(|m| Point { at: m.at, value: m.signal }).collect::<Vec<_>>(),
        );
        c.set_fill_style_str(&k.text);
        let _ = c.fill_text("MACD (12, 26, 9)", 6.0, scale.top + 10.0);
    }
    if let Some((value, tone)) = &last {
        c.set_stroke_style_str(tone);
        dash(&c, &[1.0, 2.0]);
        let y = scene.main.y(*value);
        line(&c, (0.0, y), (w, y));
        dash(&c, &[]);
    }
    if !scene.tick {
        c.save();
        c.begin_path();
        c.rect(0.0, 0.0, w, scene.main.height);
        c.clip();
        drawings(&c, chart, &scene, &k);
        c.restore();
    }
    c.restore();

    if let Some((value, tone)) = &last {
        tag(&c, w + 1.0, scene.main.y(*value), AXIS_W - 1.0, &fixed(*value, 2), tone, &k.bg);
    }
    // The crosshair and what it points at.
    if let Some((x, y)) = chart.hover
        && scene.count > 0
    {
        let i = (scene.logical(x) + 0.5).floor().clamp(0.0, (scene.count - 1) as f64) as usize;
        let at = scene.x(i as f64);
        c.set_stroke_style_str(&k.text);
        dash(&c, &[4.0, 4.0]);
        line(&c, (at, 0.0), (at, bottom));
        if y <= bottom {
            line(&c, (0.0, y), (w, y));
        }
        dash(&c, &[]);
        let scale = [Some(scene.main), scene.rsi, scene.macd]
            .into_iter()
            .flatten()
            .find(|s| y >= s.top && y <= s.top + s.height);
        if let Some(scale) = scale {
            tag(&c, w + 1.0, y, AXIS_W - 1.0, &fixed(scale.value(y), 2), &k.ink, &k.bg);
        }
        let text = when::full(scene.times[i], scene.seconds);
        let width = c.measure_text(&text).map_or(120.0, |m| m.width()) + 12.0;
        let left = (at - width / 2.0).clamp(0.0, (w - width).max(0.0));
        tag(&c, left, bottom + AXIS_H / 2.0, width, &text, &k.ink, &k.bg);
    }
}

fn handle(c: &Ctx, q: Pt, k: &Colours) {
    c.save();
    c.begin_path();
    let _ = c.arc(q.x, q.y, 5.0, 0.0, std::f64::consts::PI * 2.0);
    c.set_fill_style_str(&k.bg);
    c.fill();
    c.set_stroke_style_str(&k.accent);
    c.set_line_width(2.0);
    c.stroke();
    c.restore();
}

fn drawings(c: &Ctx, chart: &Chart, scene: &Scene, k: &Colours) {
    c.set_line_width(1.5);
    for d in &chart.drawings {
        let Some(p) = scene.project(&d.id, d.kind, &d.points, d.text.as_deref().unwrap_or("")) else { continue };
        shape(c, &p, &d.points, scene.plot_w, chart.selected.as_deref() == Some(&d.id), k);
    }
    if let Some(pending) = &chart.pending
        && chart.tool != Tool::Select
    {
        let mut points = pending.points.clone();
        points.extend(pending.hover);
        if (points.len() == 2 || points.len() == 1 && pending.kind == Kind::Hline)
            && let Some(p) = scene.project("", pending.kind, &points, "")
        {
            shape(c, &p, &points, scene.plot_w, false, k);
        }
        for a in &pending.points {
            if let Some(q) = scene.point(*a) {
                handle(c, q, k);
            }
        }
    }
    c.set_line_width(1.0);
}

fn shape(c: &Ctx, p: &Projected, anchors: &[crate::engine::drawings::Anchor], width: f64, selected: bool, k: &Colours) {
    let (Some(a), Some(b)) = (p.pts.first().copied(), p.pts.last().copied()) else { return };
    let tone = if selected { &k.accent } else { &k.ink };
    c.set_stroke_style_str(tone);
    c.set_fill_style_str(tone);
    match p.kind {
        Kind::Trend => line(c, (a.x, a.y), (b.x, b.y)),
        Kind::Ray => {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            // On past the right (or left) edge along the direction a to b.
            let far = if dx == 0.0 { 1e4 } else { ((if dx > 0.0 { width - a.x } else { -a.x }) / dx).max(1.0) };
            line(c, (a.x, a.y), (a.x + dx * far, a.y + dy * far));
        }
        Kind::Hline => {
            line(c, (0.0, a.y), (width, a.y));
            let _ = c.fill_text(&fixed(anchors[0].p, 2), 4.0, a.y - 8.0);
        }
        Kind::Rect => {
            c.begin_path();
            c.rect(a.x.min(b.x), a.y.min(b.y), (b.x - a.x).abs(), (b.y - a.y).abs());
            c.stroke();
            c.set_global_alpha(0.08);
            c.fill();
            c.set_global_alpha(1.0);
        }
        Kind::Fib => {
            let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
            for (level, y) in FIB_LEVELS.iter().zip(&p.levels) {
                c.set_global_alpha(if *level == 0.0 || *level == 1.0 { 1.0 } else { 0.7 });
                line(c, (x0, *y), (x1, *y));
                let said = [&level.to_string(), " (", &fixed(fib_price(anchors, *level), 2), ")"].concat();
                let _ = c.fill_text(&said, x0 + 4.0, y - 7.0);
            }
            c.set_global_alpha(1.0);
        }
        Kind::Text => {
            let (x, y, w, h) = text_box(a, &p.text);
            if selected {
                c.stroke_rect(x, y, w, h);
            }
            let _ = c.fill_text(if p.text.is_empty() { "…" } else { &p.text }, x + 4.0, y + h / 2.0);
        }
    }
    if selected {
        for q in &p.pts {
            handle(c, *q, k);
        }
    }
}
