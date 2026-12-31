//! The plot (`GraphPlot.tsx`, `PlotReticle.tsx`): the model's points drawn on the sheet, and read off it by a
//! pointer or the arrows. No mathematics about the functions.

use std::fmt::Write;

use kit::{Cx, Html, act, html, use_t};
use serde::{Deserialize, Serialize};

use super::Msg as Up;
use super::graph;
use super::sci::echo;
use crate::engine::types::Graph;
use crate::engine::{js, plot as geometry};

const DASH: [&str; 4] = ["none", "8 5", "2 4", "10 4 2 4"];
const PEN: [&str; 4] = ["var(--calc-pen-1)", "var(--calc-pen-2)", "var(--calc-pen-3)", "var(--calc-pen-4)"];
/// Geist Mono's advance, in ems: the width of one character of a tick label.
const ADVANCE: f64 = 0.6;
const LEADING: f64 = 1.45;
const TAG: f64 = 14.0;
const FIRST_PEN_MS: f64 = 150.0;
const DRAW_MS: f64 = 2400.0;
const DRAW_RUNS_MS: f64 = 1600.0;
const PEN_STAGGER_MS: f64 = 200.0;
const ANNOUNCE_MS: f64 = 150.0;
const OFFSET: f64 = 14.0;
const EDGE: f64 = 2.0;

pub struct Plot {
    width: f64,
    height: f64,
    label: f64,
    /// Which graph this is: a late message is for another.
    number: u32,
    drawing: bool,
    /// The point the arrows are on.
    cursor: Option<(usize, usize)>,
    /// What the reticle shows: a point, and the hairline's x.
    shown: Option<((usize, usize), f64)>,
    inside: bool,
    keyboard: bool,
    announced: String,
    keys: u32,
}

impl Default for Plot {
    fn default() -> Self {
        Self {
            width: 660.0,
            height: 440.0,
            label: 13.0,
            number: 0,
            drawing: false,
            cursor: None,
            shown: None,
            inside: false,
            keyboard: false,
            announced: String::new(),
            keys: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Msg {
    Size(String),
    Pointer(String),
    Key(String),
    Announce(u32),
    Drawn(u32),
}

fn up(msg: Msg) -> Up {
    Up::Graph(graph::Msg::Plotted(msg))
}

/// Where everything stands on a drawing of this size.
struct Layout {
    scale: geometry::Scale,
    x_ticks: Vec<f64>,
    y_ticks: Vec<f64>,
    x_labels: Vec<String>,
    y_labels: Vec<String>,
    label_line: f64,
}

struct SeriesOf {
    paths: Vec<String>,
    eased: bool,
    timing: Vec<geometry::Timing>,
    start: f64,
    end: f64,
    last: Option<geometry::RunPoint>,
}

impl Plot {
    pub fn land(&mut self, graph: &Graph, still: bool, cx: &mut Cx<Up>) {
        self.number += 1;
        self.drawing = !still;
        self.cursor = None;
        self.shown = None;
        self.announced.clear();
        if self.drawing {
            let end = self.series(graph, &self.layout(graph)).iter().fold(0.0_f64, |end, s| end.max(s.end));
            cx.later(end + 240.0, up(Msg::Drawn(self.number)));
        }
    }

    fn layout(&self, graph: &Graph) -> Layout {
        let v = graph.view;
        let x_ticks = geometry::ticks_in_view(&graph.x_ticks, v.x_min, v.x_max);
        let y_ticks = geometry::ticks_in_view(&graph.y_ticks, v.y_min, v.y_max);
        let x_labels: Vec<String> = x_ticks.iter().map(|x| geometry::format_tick(*x)).collect();
        let y_labels: Vec<String> = y_ticks.iter().map(|y| geometry::format_tick(*y)).collect();
        let label_char = ADVANCE * self.label;
        let label_line = LEADING * self.label;
        let y_chars = y_labels.iter().map(|l| js::length(l)).max().unwrap_or(1).max(1);
        let last_x = x_labels.last().map_or(1, |l| js::length(l));
        let frame = geometry::Frame {
            width: self.width,
            height: self.height,
            left: (y_chars as f64 * label_char + 14.0).ceil(),
            right: (TAG + 4.0).max((last_x as f64 * label_char / 2.0 + 4.0).ceil()),
            top: 12.0,
            bottom: (label_line + 12.0).ceil(),
        };
        Layout { scale: geometry::Scale::new(v, frame), x_ticks, y_ticks, x_labels, y_labels, label_line }
    }

    fn series(&self, graph: &Graph, layout: &Layout) -> Vec<SeriesOf> {
        graph
            .series
            .iter()
            .enumerate()
            .map(|(si, s)| {
                let runs = geometry::runs(&s.points);
                let (eased, timing) = geometry::timings(&runs, graph.view, DRAW_MS, DRAW_RUNS_MS);
                let start = FIRST_PEN_MS + si as f64 * PEN_STAGGER_MS;
                let end = start + timing.iter().fold(0.0_f64, |most, t| most.max(t.delay + t.dur));
                let paths = runs.iter().map(|run| geometry::run_path(run, &layout.scale)).collect();
                let last = geometry::last_in_view(&s.points, graph.view);
                SeriesOf { paths, eased, timing, start, end, last }
            })
            .collect()
    }

    fn placed(&self, graph: &Graph, layout: &Layout) -> Vec<Vec<geometry::Placed>> {
        geometry::placed(graph.series.iter().map(|s| s.points.as_slice()), graph.view, &layout.scale)
    }

    fn reading(p: &geometry::Placed) -> String {
        use_t("calc-graphs")
            .with(
                "point",
                "{{fn}} at x {{x}}, y {{y}}",
                &[
                    ("fn", &format!("y{}", p.s + 1)),
                    ("x", &geometry::format_value(p.x)),
                    ("y", &geometry::format_value(p.y)),
                ],
            )
            .into_owned()
    }

    /// The reticle goes back to the keyboard's point, or away.
    fn rest(&mut self, graph: &Graph) {
        let placed = self.placed(graph, &self.layout(graph));
        self.shown = self.cursor.filter(|_| self.keyboard).and_then(|at| Some((at, placed.get(at.0)?.get(at.1)?.px)));
    }

    pub fn update(&mut self, graph: &Graph, msg: Msg, cx: &mut Cx<Up>) {
        match msg {
            Msg::Size(size) => {
                let mut parts = size.split(',').map(|p| p.parse::<f64>().unwrap_or_default());
                let (w, h) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                let font = parts.nth(1).unwrap_or_default();
                if w > 0.0 && h > 0.0 {
                    (self.width, self.height) = (w, h);
                }
                if font > 0.0 {
                    self.label = font;
                }
                self.rest(graph);
            }
            Msg::Pointer(what) => {
                let mut parts = what.split(',');
                let kind = parts.next().unwrap_or_default();
                let x: f64 = parts.next().and_then(|p| p.parse().ok()).unwrap_or_default();
                let y: f64 = parts.next().and_then(|p| p.parse().ok()).unwrap_or_default();
                let by = parts.next().unwrap_or_default();
                let held = parts.next().is_some_and(|b| b != "0");
                match kind {
                    "move" | "down" => {
                        // A finger reads only while it is down.
                        if by == "touch" && kind == "move" && !held {
                            return;
                        }
                        self.inside = true;
                        self.keyboard = false;
                        let layout = self.layout(graph);
                        let placed = self.placed(graph, &layout);
                        if let Some(at) = geometry::nearest(&placed, x, y) {
                            let scale = layout.scale;
                            self.shown = Some((at, x.clamp(scale.x0, scale.x0 + scale.w)));
                        }
                    }
                    "leave" => {
                        if by != "touch" {
                            self.inside = false;
                            self.rest(graph);
                        }
                    }
                    "focus" => {
                        if by == "key" {
                            self.keyboard = true;
                            let placed = self.placed(graph, &self.layout(graph));
                            let first = placed.iter().position(|list| !list.is_empty()).map(|s| (s, 0));
                            self.cursor = self.cursor.or(first);
                            self.rest(graph);
                        }
                    }
                    "blur" => {
                        self.keyboard = false;
                        self.shown = None;
                        self.inside = false;
                    }
                    _ => {}
                }
            }
            Msg::Key(key) => {
                let layout = self.layout(graph);
                let placed = self.placed(graph, &layout);
                let first = placed.iter().position(|list| !list.is_empty()).map(|s| (s, 0));
                let Some(at) = self.cursor.or(first) else { return };
                let Some(next) = geometry::step(&placed, at, &key) else { return };
                self.cursor = Some(next);
                self.keyboard = true;
                if let Some(p) = placed.get(next.0).and_then(|s| s.get(next.1)) {
                    self.shown = Some((next, p.px));
                    self.keys += 1;
                    cx.later(ANNOUNCE_MS, up(Msg::Announce(self.keys)));
                }
            }
            Msg::Announce(n) => {
                if n == self.keys {
                    let placed = self.placed(graph, &self.layout(graph));
                    if let Some(p) = self.cursor.and_then(|(s, k)| placed.get(s)?.get(k)) {
                        self.announced = Self::reading(p);
                    }
                }
            }
            Msg::Drawn(n) => {
                if n == self.number {
                    self.drawing = false;
                }
            }
        }
    }

    fn reticle(&self, graph: &Graph, layout: &Layout) -> Html {
        let scale = layout.scale;
        let placed = self.placed(graph, layout);
        let at = self.shown.and_then(|((s, k), hair)| Some((*placed.get(s)?.get(k)?, hair)));
        let Some((p, hair)) = at else {
            return html! { div class="rmhcalc-reticle" dir="ltr" aria-hidden="true" {} };
        };
        let text = Self::reading(&p);
        // The readout is mono text: its size is known without asking the page.
        let width = (js::length(&text) as f64 * ADVANCE * self.label + 18.0).min(268.0);
        let height = layout.label_line + 10.0;
        let after = p.px + OFFSET;
        let before = p.px - OFFSET - width;
        let clamp = |v: f64, lo: f64, hi: f64| v.max(lo).min(hi);
        let (place, x, y) = if after + width <= self.width - EDGE || before >= EDGE {
            let fits = after + width <= self.width - EDGE;
            let y = clamp(p.py - height / 2.0, EDGE, EDGE.max(self.height - height - EDGE));
            (if fits { "after" } else { "before" }, if fits { after } else { before }, y)
        } else {
            let over = p.py - OFFSET - height;
            let x = clamp(p.px - width / 2.0, EDGE, EDGE.max(self.width - width - EDGE));
            if over >= EDGE { ("above", x, over) } else { ("below", x, p.py + OFFSET) }
        };
        let fix = |n: f64| js::fixed(n, 1);
        html! {
            div class="rmhcalc-reticle" dir="ltr" aria-hidden="true" data-shown="" {
                span class="rmhcalc-reticle__hair" style={ "inset-block-start:" (scale.y0) "px;block-size:" (fix(scale.h)) "px;transform:translateX(" (fix(hair)) "px)" } {}
                span class="rmhcalc-reticle__ring" data-pen=(p.s + 1) style={ "transform:translate(" (fix(p.px)) "px, " (fix(p.py)) "px)" } {}
                span class="rmhcalc-reticle__readout" data-place=(place)
                    style={ "transform:translate(" (fix(x)) "px, " (fix(y)) "px);--lead:" (fix(p.py - (y + height / 2.0))) "px;--lead-x:" (fix(p.px - x)) "px" } {
                    span class="rmhcalc-reticle__leader" {}
                    span class="rmhcalc-reticle__text rmhcalc-t-data" dir="auto" { (text) }
                }
            }
        }
    }

    pub fn view(&self, graph: &Graph, pulsing: bool) -> Html {
        let t = use_t("c-rmhcalculator");
        let c = use_t("calc-graphs");
        let layout = self.layout(graph);
        let geometry::Scale { x0, y0, w: pw, h: ph, .. } = layout.scale;
        let scale = layout.scale;
        let v = graph.view;
        let series = self.series(graph, &layout);
        let crisp = |n: f64| crate::engine::math::round(n) + 0.5;
        let grid = |xs: &[f64], ys: &[f64]| {
            let mut d = String::new();
            for x in xs {
                let _ = write!(d, "M{} {}V{}", js::number(crisp(scale.sx(*x))), js::number(y0), js::number(y0 + ph));
            }
            for y in ys {
                let _ = write!(d, "M{} {}H{}", js::number(x0), js::number(crisp(scale.sy(*y))), js::number(x0 + pw));
            }
            d
        };
        let minor = grid(
            &geometry::minor_ticks(&graph.x_ticks, v.x_min, v.x_max),
            &geometry::minor_ticks(&graph.y_ticks, v.y_min, v.y_max),
        );
        let major = grid(&layout.x_ticks, &layout.y_ticks);
        let positions: Vec<f64> = layout.x_ticks.iter().map(|x| scale.sx(*x)).collect();
        let widths: Vec<f64> = layout.x_labels.iter().map(|l| js::length(l) as f64 * ADVANCE * self.label).collect();
        let x_kept = geometry::fitting_labels(&positions, &widths, 6.0);
        let y_positions: Vec<f64> = layout.y_ticks.iter().map(|y| scale.sy(*y)).collect();
        let y_kept = geometry::fitting_labels(&y_positions, &vec![layout.label_line; y_positions.len()], 2.0);
        let y_axis = v.x_min <= 0.0 && v.x_max >= 0.0;
        let x_axis = v.y_min <= 0.0 && v.y_max >= 0.0;
        let tagged: Vec<(usize, f64, f64)> = series
            .iter()
            .enumerate()
            .filter_map(|(si, s)| s.last.map(|p| (si, scale.sx(p.x), scale.sy(p.y))))
            .collect();
        let wanted: Vec<f64> = tagged.iter().map(|t| t.2).collect();
        let nudged = geometry::nudge_apart(&wanted, TAG, y0 + TAG / 2.0, y0 + ph - TAG / 2.0);
        let names = graph.series.iter().map(|s| s.expression.as_str()).collect::<Vec<_>>().join(", ");
        // New for each graph, so that its draw starts anew.
        let n = self.number;
        let n0 = js::number;
        html! {
            figure class="rmhcalc-plot" data-draw=[self.drawing.then_some("")] data-key={ "plot-" (n) } {
                div class="rmhcalc-plot__frame" {
                    div class="rmhcalc-plot__area" role="application" aria-roledescription=(c.s("graph-role", "graph"))
                        aria-label=(t.with("graph-aria", "Graph of {{fns}}", &[("fns", &names)]))
                        aria-describedby="rmhcalc-plot-keys" tabindex="0"
                        data-measure=(act(&up(Msg::Size("$value".into()))))
                        data-pointer=(act(&up(Msg::Pointer("$value".into()))))
                        data-keys="ArrowLeft ArrowRight ArrowUp ArrowDown PageUp PageDown Home End"
                        data-onkey=(act(&up(Msg::Key("$value".into())))) {
                        svg class="rmhcalc-plot__svg" viewBox={ "0 0 " (n0(self.width)) " " (n0(self.height)) } width=(n0(self.width))
                            height=(n0(self.height)) direction="ltr" aria-hidden="true" focusable="false" {
                            defs {
                                clipPath id="rmhcalc-clip" { rect x=(n0(x0)) y=(n0(y0)) width=(n0(pw)) height=(n0(ph)) {} }
                                @if self.drawing {
                                    @for (si, s) in series.iter().enumerate() {
                                        mask id={ "rmhcalc-mask-" (si) } maskUnits="userSpaceOnUse" x="0" y="0" width=(n0(self.width)) height=(n0(self.height)) {
                                            @for (k, d) in s.paths.iter().enumerate() {
                                                path class="rmhcalc-plot__ink" d=(d) pathLength="1" data-eased=[s.eased.then_some("")]
                                                    style={ "--delay:" (n0(s.start + s.timing[k].delay)) "ms;--dur:" (n0(s.timing[k].dur)) "ms" } {}
                                            }
                                        }
                                    }
                                }
                            }
                            g class="rmhcalc-plot__grid" {
                                path class="rmhcalc-plot__minor" d=(minor) {}
                                path class="rmhcalc-plot__major" d=(major) {}
                                rect class="rmhcalc-plot__edge" x=(n0(x0 + 0.5)) y=(n0(y0 + 0.5)) width=(n0(pw - 1.0)) height=(n0(ph - 1.0)) {}
                            }
                            @if x_axis { line class="rmhcalc-plot__axis" x1=(n0(x0)) y1=(n0(scale.sy(0.0))) x2=(n0(x0 + pw)) y2=(n0(scale.sy(0.0))) pathLength="1" {} }
                            @if y_axis { line class="rmhcalc-plot__axis" x1=(n0(scale.sx(0.0))) y1=(n0(y0 + ph)) x2=(n0(scale.sx(0.0))) y2=(n0(y0)) pathLength="1" {} }
                            g class="rmhcalc-plot__ticks" data-font="" {
                                @for &k in &x_kept { text x=(n0(positions[k])) y=(n0(y0 + ph + layout.label_line)) text-anchor="middle" { (layout.x_labels[k]) } }
                                @for &k in &y_kept { text x=(n0(x0 - 8.0)) y=(n0(y_positions[k])) text-anchor="end" dominant-baseline="central" { (layout.y_labels[k]) } }
                            }
                            @if x_axis { text class="rmhcalc-plot__letter" x=(n0(x0 + pw + 4.0)) y=(n0(scale.sy(0.0))) dominant-baseline="central" { "\u{1d465}" } }
                            @if y_axis { text class="rmhcalc-plot__letter" x=(n0(scale.sx(0.0) + 8.0)) y=(n0(y0 + 16.0)) { "\u{1d466}" } }
                            g clip-path="url(#rmhcalc-clip)" {
                                @for (si, s) in series.iter().enumerate() {
                                    g class="rmhcalc-plot__series" data-dashed=[(si % 4 != 0).then_some("")]
                                        mask=[self.drawing.then(|| format!("url(#rmhcalc-mask-{si})"))] {
                                        @for (k, d) in s.paths.iter().enumerate() {
                                            path id={ "rmhcalc-run-" (si) "-" (k) } class="rmhcalc-plot__line" d=(d) stroke-dasharray=(DASH[si % 4])
                                                style={ "stroke:" (PEN[si % 4]) } {}
                                        }
                                    }
                                }
                                @if pulsing {
                                    @for (si, s) in series.iter().enumerate() {
                                        @for (k, d) in s.paths.iter().enumerate() {
                                            path class="rmhcalc-pulse" data-phase=[((si + k) % 2 == 1).then_some("b")] d=(d) {}
                                        }
                                    }
                                }
                            }
                            @for (&(si, px, _), &ny) in tagged.iter().zip(&nudged) {
                                // After the point, or before it near the plot's end edge.
                                @let tx = if px + 6.0 + TAG <= x0 + pw { px + 6.0 } else { px - 6.0 - TAG };
                                @let ty = ny - TAG / 2.0;
                                g class="rmhcalc-plot__tag" style={ "--tag-at:" (n0(series[si].end)) "ms" } {
                                    rect x=(n0(tx + 0.5)) y=(n0(ty + 0.5)) width=(n0(TAG - 1.0)) height=(n0(TAG - 1.0)) style={ "stroke:" (PEN[si % 4]) } {}
                                    text x=(n0(tx + TAG / 2.0)) y=(n0(ty + TAG / 2.0)) text-anchor="middle" dominant-baseline="central" { (si + 1) }
                                }
                            }
                        }
                        (self.reticle(graph, &layout))
                    }
                    p id="rmhcalc-plot-keys" class="sr-only" { (c.s("plot-keys", "Arrow keys step through the points. Page Up and Page Down jump further.")) }
                    p class="sr-only" role="status" { (self.announced) }
                }
                figcaption class="rmhcalc-plot__legend" dir="ltr" {
                    ol class="rmhcalc-plot__keys" {
                        @for (i, s) in graph.series.iter().enumerate() {
                            li class="rmhcalc-plot__key" { (pen_sample(i, "")) (echo(&s.expression, false, true, "rmhcalc-plot__fn")) }
                        }
                    }
                }
            }
        }
    }
}

/// A series' sample: its pen, its dash and its number.
pub fn pen_sample(index: usize, class: &str) -> Html {
    html! {
        span class={ "rmhcalc-pen " (class) } aria-hidden="true" {
            span class="rmhcalc-pen__n rmhcalc-t-label" { (index + 1) }
            svg class="rmhcalc-pen__line" width="24" height="12" viewBox="0 0 24 12" focusable="false" {
                line x1="0" y1="6" x2="24" y2="6" stroke-dasharray=(DASH[index % 4]) style={ "stroke:" (PEN[index % 4]) } {}
            }
        }
    }
}

/// The paper before the first plot: a pen parked on two guides, with pulses while the first graph is computed.
pub fn parked_pen(pulsing: bool) -> Html {
    html! {
        svg class="rmhcalc-parked" aria-hidden="true" focusable="false" {
            line class="rmhcalc-parked__guide" x1="0" y1="50%" x2="100%" y2="50%" {}
            line class="rmhcalc-parked__guide" x1="50%" y1="0" x2="50%" y2="100%" {}
            @if pulsing {
                line class="rmhcalc-pulse" x1="0" y1="50%" x2="100%" y2="50%" {}
                line class="rmhcalc-pulse" data-phase="b" x1="50%" y1="0" x2="50%" y2="100%" {}
            }
            svg x="50%" y="50%" overflow="visible" {
                circle class="rmhcalc-parked__ring" r="6" {}
                path class="rmhcalc-parked__cross" d="M-14 0H-8M8 0H14M0 -14V-8M0 8V14" {}
            }
        }
    }
}
