//! The three views in space (`DebtSurface3D.tsx`, `HyperCube4D.tsx`, `DebtGlobe.tsx`): their state, which the canvas
//! loop (`stage`) draws from, and their markup. A tab that is left forgets it, as React's does.

use kit::{Html, Pointing, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::parts::{self, icon, icons, money_row, readout, row, swatch};
use super::{Msg, words};
use crate::engine::debt::{category_index, fixed, format_compact, format_debt, format_month, n};
use crate::engine::space::{self, Datum};
use crate::engine::stats::{self, Cell, Grid, Stats, value_now};

const ROT_PER_PX: f64 = 0.42;

#[derive(Serialize, Deserialize)]
pub enum Act {
    /// Down, move, up or leave, at so many pixels from the middle of the canvas.
    Pointer {
        what: u8,
        id: i32,
        x: f64,
        y: f64,
    },
    Spin,
    ByCount,
    Frame,
    Reset,
    Zoom(String),
    Binding(u8, String),
    Plane(u8, String),
}

pub fn what(pointing: Pointing) -> Option<u8> {
    match pointing {
        Pointing::Down => Some(0),
        Pointing::Move => Some(1),
        Pointing::Up | Pointing::Cancel => Some(2),
        Pointing::Leave => Some(3),
        Pointing::Wheel => None,
    }
}

/// A thing on the canvas, as the last frame drew it.
#[derive(Clone, Copy, Default)]
pub struct Spot {
    pub at: usize,
    pub x: f64,
    pub y: f64,
    pub depth: f64,
    pub w: f64,
    pub radius: f64,
}

#[derive(Default)]
pub struct Scene {
    /// 3 the terrain, 4 the four dimensions, 5 the globe; anything else nothing.
    pub tab: usize,
    pub grid: Grid,
    pub data: Vec<Datum>,
    pub now: f64,
    pub filter: [bool; 8],
    /// Something changed since the last frame.
    pub dirty: bool,
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
    pub spinning: bool,
    pub by_count: bool,
    pub rotation: [f64; 6],
    pub binding: [usize; 4],
    pub tesseract: bool,
    pub hover: Option<usize>,
    /// The finger that drags: its id, where it was, and when.
    pub drag: Option<(i32, f64, f64, f64)>,
    pub velocity: (f64, f64),
    pub touched: bool,
    /// Where a wave began on the ball, and when.
    pub ripples: Vec<([f64; 3], f64)>,
    pub spots: Vec<Spot>,
    pub radius: f64,
}

impl Scene {
    pub fn new(tab: usize) -> Self {
        let (yaw, pitch) = if tab == 3 { (-32.0, 26.0) } else { (12.0, -8.0) };
        Self {
            tab,
            yaw,
            pitch,
            zoom: 1.0,
            spinning: tab == 4 || tab == 5,
            binding: space::BINDING,
            tesseract: true,
            radius: 1.0,
            dirty: true,
            ..Self::default()
        }
    }

    pub fn load(&mut self, books: &Stats, now: f64) {
        self.now = now;
        if (3..=5).contains(&self.tab) {
            self.grid = stats::grid(&books.grid);
            self.data = space::hyper_data(&self.grid, now);
            self.dirty = true;
        }
    }

    pub fn filtered(&self, category: &str) -> bool {
        self.filter.iter().any(|on| *on) && !self.filter[category_index(category)]
    }

    /// Whether it moves by itself.
    pub fn animating(&self) -> bool {
        match self.tab {
            5 => {
                self.spinning && !self.touched
                    || self.velocity.0.abs() > 0.5
                    || self.velocity.1.abs() > 0.5
                    || !self.ripples.is_empty()
            }
            _ => self.spinning,
        }
    }

    fn pick(&self, x: f64, y: f64) -> Option<usize> {
        let mut best = None;
        let mut deepest = f64::NEG_INFINITY;
        for spot in &self.spots {
            if self.tab == 5 && spot.depth <= 0.02 {
                continue;
            }
            let reach = match self.tab {
                3 => 18.0,
                4 => spot.radius + 10.0,
                _ => 12.0,
            };
            let (dx, dy) = (spot.x - x, spot.y - y);
            if dx * dx + dy * dy <= reach * reach && spot.depth > deepest {
                deepest = spot.depth;
                best = Some(spot.at);
            }
        }
        best
    }

    pub fn act(&mut self, act: Act, now: f64) {
        self.dirty = true;
        match act {
            Act::Pointer { what: 0, id, x, y } => {
                self.drag = Some((id, x, y, now));
                if self.tab == 5 {
                    self.touched = true;
                    self.velocity = (0.0, 0.0);
                    if let Some(hit) = space::unproject(x / self.radius, y / self.radius) {
                        self.ripples.push((space::unrotate(hit, self.yaw, self.pitch), now));
                        if self.ripples.len() > 3 {
                            self.ripples.remove(0);
                        }
                    }
                }
            }
            Act::Pointer { what: 1, id, x, y } => match self.drag.filter(|d| d.0 == id) {
                Some((_, was_x, was_y, was)) => {
                    let (dx, dy) = (x - was_x, y - was_y);
                    self.drag = Some((id, x, y, now));
                    match self.tab {
                        3 => {
                            self.yaw += dx * 0.4;
                            self.pitch = (self.pitch + dy * 0.3).clamp(4.0, 78.0);
                        }
                        4 => {
                            self.spinning = false;
                            self.rotation[1] += dx * 0.006;
                            self.rotation[2] += dy * 0.006;
                        }
                        _ => {
                            let dt = ((now - was) / 1000.0).max(0.008);
                            let limit = space::PITCH_LIMIT;
                            self.yaw += dx * ROT_PER_PX;
                            self.pitch = (self.pitch - dy * ROT_PER_PX).clamp(-limit, limit);
                            self.velocity = (
                                (dx * ROT_PER_PX / dt).clamp(-720.0, 720.0),
                                (-dy * ROT_PER_PX / dt).clamp(-720.0, 720.0),
                            );
                        }
                    }
                }
                None => self.hover = self.pick(x, y),
            },
            Act::Pointer { what: 2, id, .. } => {
                if self.drag.is_some_and(|d| d.0 == id) {
                    self.drag = None;
                }
            }
            Act::Pointer { .. } => self.hover = None,
            Act::Spin => {
                self.spinning = !self.spinning;
                if self.spinning {
                    self.touched = false;
                }
            }
            Act::ByCount => self.by_count = !self.by_count,
            Act::Frame => self.tesseract = !self.tesseract,
            Act::Reset => (self.yaw, self.pitch, self.zoom) = (-32.0, 26.0, 1.0),
            Act::Zoom(value) => self.zoom = value.parse::<u32>().map_or(1.0, |v| f64::from(v) / 100.0),
            Act::Binding(axis, value) => {
                if let (Some(at), Ok(measure)) = (self.binding.get_mut(usize::from(axis)), value.parse()) {
                    *at = measure;
                }
            }
            Act::Plane(plane, value) => {
                self.spinning = false;
                if let (Some(at), Ok(degrees)) = (self.rotation.get_mut(usize::from(plane)), value.parse::<u32>()) {
                    *at = f64::from(degrees).to_radians();
                }
            }
        }
    }

    fn canvas(&self, key: &str, label: &str, stage: &str) -> Html {
        let dragging = self.drag.is_some() && self.tab != 4;
        html! {
            div class=(stage) {
                canvas data-key=(key) id="kd-canvas" data-pointer="stage" role="img" aria-label=(label)
                    class=(if dragging { "kd-canvas kd-canvas--dragging" } else { "kd-canvas" }) {}
                @if let Some(at) = self.hover { (self.reading(at)) }
            }
        }
    }

    fn cell_reading(&self, cell: &Cell, y: f64) -> Html {
        let t = use_t("c-kaikai-debt");
        let category = category_index(&cell.category);
        readout(
            0.5,
            y,
            html! {
                p class="mb-1 flex items-center gap-1.5 font-medium text-site-text" {
                    (swatch(category)) (words::category(t, category)) " · " (format_month(cell.start_ms))
                }
                (money_row(t.s("stats.readout.worthNow", "Worth now"), value_now(cell.basis_cents, self.now)))
                (row(None, t.s("stats.readout.faceValue", "Face value"), &format_compact(cell.principal_cents)))
                (row(None, t.s("stats.readout.lines", "Lines"), &number(cell.count)))
            },
        )
    }

    fn reading(&self, at: usize) -> Html {
        let t = use_t("c-kaikai-debt");
        if self.tab != 4 {
            let y = if self.tab == 3 { 0.08 } else { 0.06 };
            return self.grid.cells.get(at).map_or_else(|| html! {}, |cell| self.cell_reading(cell, y));
        }
        let (Some(datum), Some(spot)) = (self.data.get(at), self.spots.iter().find(|s| s.at == at)) else {
            return html! {};
        };
        readout(
            0.5,
            0.08,
            html! {
                p class="mb-1 flex items-center gap-1.5 font-medium text-site-text" {
                    (swatch(datum.category)) (words::category(t, datum.category)) " · " (format_month(datum.start_ms))
                }
                (row(None, t.s("stats.readout.worthNow", "Worth now"), &format_debt(datum.accrued)))
                (row(None, t.s("stats.readout.faceValue", "Face value"), &format_compact(datum.principal)))
                (row(None, t.s("stats.readout.lines", "Lines"), &number(datum.count)))
                (row(None, t.s("stats.hyper.wDepth", "Depth in W"), &fixed(spot.w, 2)))
            },
        )
    }

    fn by_value(&self) -> Html {
        let t = use_t("c-kaikai-debt");
        parts::toggle(
            self.by_count,
            None,
            &Msg::Space(Act::ByCount),
            html! {
                (if self.by_count { t.s("stats.control.byCount", "By line count") } else { t.s("stats.control.byValue", "By value") })
            },
        )
    }

    fn auto(&self) -> Html {
        let t = use_t("c-kaikai-debt");
        let spin = t.s("stats.control.spin", "Auto-rotate");
        parts::toggle(
            self.spinning,
            Some(spin),
            &Msg::Space(Act::Spin),
            html! { (icon(icons::ROTATE_CW, "size-3.5")) (spin) },
        )
    }

    pub fn view(&self) -> Html {
        match self.tab {
            3 => self.terrain(),
            4 => self.hyper(),
            _ => self.globe(),
        }
    }

    fn terrain(&self) -> Html {
        let t = use_t("c-kaikai-debt");
        let zoom = t.s("stats.control.zoom", "Zoom");
        let controls = html! { (self.by_value()) (self.auto()) };
        let footer = html! {
            div class="flex items-center gap-3" {
                label class="shrink-0 text-xs text-site-text-muted" for="kd-terrain-zoom" { (zoom) }
                (parts::slider(zoom, Some("kd-terrain-zoom"), (self.zoom * 100.0).round(), 60.0, 220.0, 1.0, "max-w-56", &Msg::Space(Act::Zoom("$value".into()))))
                button type="button" data-do=(act(&Msg::Space(Act::Reset)))
                    class="ml-auto shrink-0 rounded-site-sm border border-site-border px-2 py-1 text-xs text-site-text-muted transition-colors hover:text-site-text" {
                    (t.s("stats.control.reset", "Reset view"))
                }
            }
        };
        let body = self.canvas("terrain", t.s("stats.terrain.desc", "A three-dimensional bar field of the debt by month and category. The same figures are in the table below."), "kd-stage");
        parts::card(t.s("stats.terrain.title", "The debt terrain (3D)"),
            Some(t.s("stats.terrain.hint", "Time runs left to right, the eight categories run back into the screen, and every column’s height is what that month of that category is worth right now. Drag to orbit it.")),
            Some(controls), body, Some(footer))
    }

    fn hyper(&self) -> Html {
        let t = use_t("c-kaikai-debt");
        let measures = [
            t.s("stats.measure.time", "When"),
            t.s("stats.measure.category", "Category"),
            t.s("stats.measure.count", "Line count"),
            t.s("stats.measure.principal", "Face value"),
            t.s("stats.measure.accrued", "Compounded value"),
            t.s("stats.measure.average", "Average line"),
        ];
        let axes = [
            t.s("stats.hyper.axisX", "X (across)"),
            t.s("stats.hyper.axisY", "Y (up)"),
            t.s("stats.hyper.axisZ", "Z (depth)"),
            t.s("stats.hyper.axisW", "W (the fourth)"),
        ];
        let controls = html! {
            (parts::toggle(self.spinning, None, &Msg::Space(Act::Spin), html! {
                (icon(if self.spinning { icons::PAUSE } else { icons::PLAY }, "size-3.5"))
                (t.s("stats.hyper.spin", "Rotate through W"))
            }))
            (parts::toggle(self.tesseract, None, &Msg::Space(Act::Frame), html! { (t.s("stats.hyper.frame", "Tesseract")) }))
        };
        let footer = html! {
            div class="flex flex-col gap-3" {
                div class="grid grid-cols-2 gap-2 sm:grid-cols-4" {
                    @for (axis, name) in axes.iter().enumerate() {
                        label class="flex flex-col gap-1 text-xs text-site-text-muted" {
                            (name)
                            span class="relative block" data-slot="select-control" {
                                select data-slot="select" data-change=(act(&Msg::Space(Act::Binding(axis as u8, "$value".into()))))
                                    class="flex w-full cursor-pointer appearance-none items-center justify-between gap-2 transition-colors duration-(--m1) ease-[ease] h-9 px-3 py-1 pe-9 rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm" {
                                    @for (i, measure) in measures.iter().enumerate() {
                                        option value=(i) selected[self.binding[axis] == i] { (measure) }
                                    }
                                }
                                (icon(icons::CHEVRON_DOWN, "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted"))
                            }
                        }
                    }
                }
                div class="grid grid-cols-1 gap-x-4 gap-y-2 sm:grid-cols-2 lg:grid-cols-3" {
                    @for (i, (plane, _, _)) in space::PLANES.iter().enumerate() {
                        @let name = plane.to_ascii_uppercase();
                        @let degrees = self.rotation[i].to_degrees().rem_euclid(360.0).round();
                        div data-key=(plane) class="flex items-center gap-2" {
                            span class={ "w-8 shrink-0 font-mono text-xs " (if i > 2 { "text-site-accent" } else { "text-site-text-muted" }) } { (name) }
                            (parts::slider(&t.with("stats.hyper.planeLabel", "Rotation in the {{plane}} plane", &[("plane", &name)]), None, degrees, 0.0, 360.0, 1.0, "", &Msg::Space(Act::Plane(i as u8, "$value".into()))))
                            span class="w-9 shrink-0 text-right text-xs text-site-text-muted tabular-nums" { (n(degrees)) "°" }
                        }
                    }
                }
                p class="text-xs text-site-text-muted" {
                    (t.s("stats.hyper.note", "XY, XZ and YZ are the rotations you already know — they leave W alone. XW, YW and ZW trade a visible axis for the invisible one, which is why the shape appears to turn inside out without anything actually deforming."))
                }
            }
        };
        let body = self.canvas("hyper", t.s("stats.hyper.desc", "A four-dimensional scatter plot of the debt ledger, projected to the screen. The same figures are in the table below."), "kd-stage");
        parts::card(t.s("stats.hyper.title", "The ledger in four dimensions"),
            Some(t.s("stats.hyper.hint", "Each dot is one month of one category, placed in 4D by the four measures you pick, then projected twice to get here. Dots nearer along W are bigger and brighter. Drag to turn it in the ordinary planes; use the sliders for the three that have no ordinary equivalent.")),
            Some(controls), body, Some(footer))
    }

    fn globe(&self) -> Html {
        let t = use_t("c-kaikai-debt");
        let controls = html! { (self.by_value()) (self.auto()) };
        let footer = html! {
            p class="text-xs text-site-text-muted" {
                (t.s("stats.globe.legend", "Newest month faces you at rest; the archive runs backwards round the far side. Faint spikes are on the hemisphere you cannot see yet."))
            }
        };
        let body = self.canvas("globe", t.s("stats.globe.desc", "A globe with the debt ledger plotted on it: categories by latitude, time by longitude, value by height. The same figures are in the table below."), "kd-stage kd-stage--globe");
        parts::card(t.s("stats.globe.title", "The debt globe"),
            Some(t.s("stats.globe.hint", "The whole archive on one sphere: latitude is the category, longitude is time, and each spike stands off the surface by what that bucket is worth. Drag to spin it — and poke it, it ripples.")),
            Some(controls), body, Some(footer))
    }
}
