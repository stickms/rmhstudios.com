//! The price chart, drawn by this crate on its canvas: candles, tick-count bars or a line of every trade, the
//! indicators, and the drawings (`ui/chart-engine.ts`, `ui/chart/`). This file has the geometry and what the hands do;
//! `paint.rs` puts it on the canvas.

pub mod interact;
#[cfg(target_arch = "wasm32")]
pub mod paint;

use kit::json::{Loose, read, write};
use serde::{Deserialize, Serialize};

use crate::engine::decimal::number;
use crate::engine::drawings::{
    Anchor, Drawing, FIB_LEVELS, Kind, Projected, Pt, fib_price, logical_to_time, time_to_logical,
};
use crate::engine::indicators::{self, Point};
use crate::engine::types::Candle;
use crate::store::Store;

pub const INDICATORS_KEY: &str = "rmexchange.indicators";
pub const DRAWINGS_PREFIX: &str = "rmexchange.drawings.";
pub const PERIOD_MIN: i64 = 2;
pub const PERIOD_MAX: i64 = 200;
/// The price axis' width and the time axis' height, in CSS pixels.
pub const AXIS_W: f64 = 64.0;
pub const AXIS_H: f64 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Switch {
    pub on: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Average {
    pub on: bool,
    pub period: i64,
}

/// The indicator settings, in the shape the React screen keeps them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prefs {
    pub ma: Average,
    pub ema: Average,
    pub vwap: Switch,
    pub bb: Switch,
    pub volume: Switch,
    pub rsi: Switch,
    pub macd: Switch,
}

impl Default for Prefs {
    fn default() -> Self {
        let off = Switch { on: false };
        let average = Average { on: false, period: 20 };
        Self { ma: average, ema: average, vwap: off, bb: off, volume: Switch { on: true }, rsi: off, macd: off }
    }
}

pub const INDICATORS: [&str; 7] = ["ma", "ema", "vwap", "bb", "volume", "rsi", "macd"];

pub fn clamp_period(n: f64) -> i64 {
    if n.is_finite() { ((n + 0.5).floor() as i64).clamp(PERIOD_MIN, PERIOD_MAX) } else { 20 }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SavedOne {
    on: Loose,
    period: Loose,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Saved {
    ma: Option<kit::json::Raw>,
    ema: Option<kit::json::Raw>,
    vwap: Option<kit::json::Raw>,
    bb: Option<kit::json::Raw>,
    volume: Option<kit::json::Raw>,
    rsi: Option<kit::json::Raw>,
    macd: Option<kit::json::Raw>,
}

impl Prefs {
    pub fn on(&self, which: &str) -> bool {
        match which {
            "ma" => self.ma.on,
            "ema" => self.ema.on,
            "vwap" => self.vwap.on,
            "bb" => self.bb.on,
            "volume" => self.volume.on,
            "rsi" => self.rsi.on,
            _ => self.macd.on,
        }
    }

    pub fn flip(&mut self, which: &str) {
        let on = match which {
            "ma" => &mut self.ma.on,
            "ema" => &mut self.ema.on,
            "vwap" => &mut self.vwap.on,
            "bb" => &mut self.bb.on,
            "volume" => &mut self.volume.on,
            "rsi" => &mut self.rsi.on,
            _ => &mut self.macd.on,
        };
        *on = !*on;
    }

    /// What was saved over the defaults, so a damaged value falls back cleanly.
    pub fn load(kept: Option<&str>) -> Self {
        let saved: Saved = kept.and_then(read).unwrap_or_default();
        let mut prefs = Self::default();
        let one = |raw: &Option<kit::json::Raw>| raw.as_ref().and_then(|r| read::<SavedOne>(&r.0));
        for (raw, on) in [
            (&saved.vwap, &mut prefs.vwap.on),
            (&saved.bb, &mut prefs.bb.on),
            (&saved.volume, &mut prefs.volume.on),
            (&saved.rsi, &mut prefs.rsi.on),
            (&saved.macd, &mut prefs.macd.on),
        ] {
            if let Some(flag) = one(raw).and_then(|s| s.on.flag) {
                *on = flag;
            }
        }
        for (raw, average) in [(&saved.ma, &mut prefs.ma), (&saved.ema, &mut prefs.ema)] {
            let Some(s) = one(raw) else { continue };
            if let Some(flag) = s.on.flag {
                average.on = flag;
            }
            if let Some(period) = s.period.number {
                average.period = clamp_period(period);
            }
        }
        prefs
    }

    pub fn kept(&self) -> String {
        write(self).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tool {
    #[default]
    Select,
    Draw(Kind),
}

#[derive(Clone, Debug)]
pub struct Pending {
    pub kind: Kind,
    pub points: Vec<Anchor>,
    pub hover: Option<Anchor>,
}

/// What the chart holds of its own: the view, the hands and the drawings of the symbol.
#[derive(Debug)]
pub struct Chart {
    /// Pixels to a bar, and how far the right edge is past the newest bar, in bars (less than 0: scrolled back).
    pub bar_w: f64,
    pub offset: f64,
    /// The canvas as last drawn.
    pub width: f64,
    pub height: f64,
    pub prefs: Prefs,
    pub tool: Tool,
    pub magnet: bool,
    pub drawings: Vec<Drawing>,
    pub selected: Option<String>,
    pub pending: Option<Pending>,
    pub hover: Option<(f64, f64)>,
    pub hands: interact::Hands,
    /// The bar count and the list it was, to keep a scrolled-back view still.
    seen: (u32, usize),
}

impl Chart {
    pub fn new(prefs: Prefs) -> Self {
        Self {
            bar_w: 6.0,
            offset: 0.0,
            width: 800.0,
            height: 400.0,
            prefs,
            tool: Tool::Select,
            magnet: false,
            drawings: Vec::new(),
            selected: None,
            pending: None,
            hover: None,
            hands: interact::Hands::default(),
            seen: (0, 0),
        }
    }

    /// Called after every message: a new list goes to the newest bar, new bars leave a scrolled-back view where it is.
    pub fn follow(&mut self, store: &Store) {
        let tick = store.interval == "tick";
        let now = if tick { (store.candle_set, store.ticks.len()) } else { (store.candle_set, store.candles.len()) };
        if now.0 != self.seen.0 || self.seen.1 == 0 {
            self.offset = 0.0;
        } else if now.1 > self.seen.1 && self.offset < 0.0 {
            self.offset -= (now.1 - self.seen.1) as f64;
        }
        self.seen = now;
    }

    pub fn load_drawings(&mut self, drawings: Vec<Drawing>) {
        self.drawings = drawings;
        self.selected = None;
        self.pending = None;
        self.hands = interact::Hands::default();
        self.set_tool(Tool::Select);
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.pending = match tool {
            Tool::Select => None,
            Tool::Draw(kind) => Some(Pending { kind, points: Vec::new(), hover: None }),
        };
        if tool != Tool::Select {
            self.selected = None;
        }
    }

    pub fn selected_drawing(&self) -> Option<&Drawing> {
        self.drawings.iter().find(|d| Some(&d.id) == self.selected.as_ref())
    }
}

/// One pane: where it stands and what values its height covers.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    pub top: f64,
    pub height: f64,
    pub min: f64,
    pub max: f64,
}

impl Scale {
    pub fn y(&self, v: f64) -> f64 {
        self.top + (self.max - v) / (self.max - self.min) * self.height
    }
    pub fn value(&self, y: f64) -> f64 {
        self.max - (y - self.top) / self.height * (self.max - self.min)
    }
    /// Over `values` with room above and below, as shares of the height.
    fn over(top: f64, height: f64, values: impl Iterator<Item = f64>, above: f64, below: f64) -> Self {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for v in values.filter(|v| v.is_finite()) {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        if lo > hi {
            (lo, hi) = (0.0, 1.0);
        } else if hi - lo < 1e-9 {
            (lo, hi) = (lo - 0.5, hi + 0.5);
        }
        let whole = (hi - lo) / (1.0 - above - below);
        Self { top, height, min: lo - below * whole, max: hi + above * whole }
    }
}

/// Everything that is where it is for this data in this canvas.
pub struct Scene {
    /// Bars, or trades on the tick chart.
    pub count: usize,
    pub tick: bool,
    /// Sub-minute bars, tick bars and trades: the axis says seconds.
    pub seconds: bool,
    /// The clock time of each.
    pub times: Vec<f64>,
    /// How long a bar is, for what lies past either end.
    pub step: f64,
    pub plot_w: f64,
    pub main: Scale,
    pub rsi: Option<Scale>,
    pub macd: Option<Scale>,
    /// The first and one past the last in view.
    pub from: usize,
    pub to: usize,
    pub values: Vec<f64>,
    pub ma: Vec<Point>,
    pub ema: Vec<Point>,
    pub vwap: Vec<Point>,
    pub bb: Vec<indicators::Band>,
    pub rsi_points: Vec<Point>,
    pub macd_points: Vec<indicators::Macd>,
    pub volume: Vec<f64>,
    pub volume_max: f64,
    bar_w: f64,
    offset: f64,
}

fn step_ms(interval: &str, candles: &[Candle]) -> f64 {
    match interval {
        "1s" => 1_000.0,
        "5s" => 5_000.0,
        "15s" => 15_000.0,
        "1m" => 60_000.0,
        "5m" => 300_000.0,
        "15m" => 900_000.0,
        "1h" => 3_600_000.0,
        "1d" => 86_400_000.0,
        // Past either end a tick bar counts as the average bar's length.
        _ => match (candles.first(), candles.last()) {
            (Some(a), Some(b)) if candles.len() > 1 => ((b.t.0 - a.t.0) / (candles.len() - 1) as f64).max(1.0),
            _ => 1_000.0,
        },
    }
}

impl Scene {
    pub fn of(chart: &Chart, store: &Store) -> Self {
        let tick = store.interval == "tick";
        let candles: &[Candle] = if tick { &[] } else { &store.candles };
        let count = if tick { store.ticks.len() } else { candles.len() };
        let times: Vec<f64> =
            if tick { store.ticks.iter().map(|t| t.ts.0).collect() } else { candles.iter().map(|c| c.t.0).collect() };
        let plot_w = (chart.width - AXIS_W).max(1.0);
        let plot_h = (chart.height - AXIS_H).max(1.0);
        let prefs = &chart.prefs;
        let closes: Vec<f64> =
            if tick { store.ticks.iter().map(|t| number(&t.px)).collect() } else { indicators::closes(candles) };
        let on = |b: bool| b && !tick;
        let ma = if on(prefs.ma.on) { indicators::sma(&closes, prefs.ma.period as usize) } else { Vec::new() };
        let ema = if on(prefs.ema.on) { indicators::ema(&closes, prefs.ema.period as usize) } else { Vec::new() };
        let vwap = if on(prefs.vwap.on) { indicators::vwap(candles) } else { Vec::new() };
        let bb = if on(prefs.bb.on) { indicators::bollinger(&closes, 20, 2.0) } else { Vec::new() };
        let rsi_points = if on(prefs.rsi.on) { indicators::rsi(&closes, 14) } else { Vec::new() };
        let macd_points = if on(prefs.macd.on) { indicators::macd(&closes, 12, 26, 9) } else { Vec::new() };
        let volume: Vec<f64> =
            if on(prefs.volume.on) { candles.iter().map(|c| number(&c.v)).collect() } else { Vec::new() };

        // The bar at `logical` has its middle here; see `x`.
        let last = count.saturating_sub(1) as f64;
        let right = last + chart.offset;
        let first_seen = right - (plot_w / chart.bar_w) - 1.0;
        let from = (first_seen.floor().max(0.0) as usize).min(count);
        let to = ((right.ceil().max(0.0) as usize) + 1).min(count);

        let panes = 3.0 + f64::from(u8::from(on(prefs.rsi.on))) + f64::from(u8::from(on(prefs.macd.on)));
        let part = plot_h / panes;
        let main_h = part * 3.0;
        let seen = |at: usize| at >= from && at < to;
        let overlay = [&ma, &ema, &vwap].into_iter().flatten().filter(|p| seen(p.at)).map(|p| p.value);
        let bands = bb.iter().filter(|b| seen(b.at)).flat_map(|b| [b.upper, b.lower]);
        let bars = candles.iter().take(to).skip(from).flat_map(|c| [number(&c.h), number(&c.l)]);
        let line = closes.iter().take(to).skip(from).copied().filter(|_| tick);
        let main = Scale::over(0.0, main_h, bars.chain(line).chain(overlay).chain(bands), 0.2, 0.1);
        let mut top = main_h;
        let rsi = on(prefs.rsi.on).then(|| {
            let values = rsi_points.iter().filter(|p| seen(p.at)).map(|p| p.value);
            let scale = Scale::over(top, part, values, 0.15, 0.1);
            top += part;
            scale
        });
        let macd = on(prefs.macd.on).then(|| {
            let values = macd_points.iter().filter(|p| seen(p.at)).flat_map(|p| [p.macd, p.signal, p.hist, 0.0]);
            Scale::over(top, part, values, 0.15, 0.1)
        });
        let volume_max = volume.iter().take(to).skip(from).copied().fold(0.0, f64::max);
        let seconds = !matches!(store.interval, "1m" | "5m" | "15m" | "1h" | "1d");
        Self {
            count,
            tick,
            seconds,
            step: step_ms(store.interval, candles),
            times,
            plot_w,
            main,
            rsi,
            macd,
            from,
            to,
            values: closes,
            ma,
            ema,
            vwap,
            bb,
            rsi_points,
            macd_points,
            volume,
            volume_max,
            bar_w: chart.bar_w,
            offset: chart.offset,
        }
    }

    pub fn x(&self, logical: f64) -> f64 {
        let right = self.count.saturating_sub(1) as f64 + self.offset;
        self.plot_w - self.bar_w / 2.0 - (right - logical) * self.bar_w
    }

    pub fn logical(&self, x: f64) -> f64 {
        let right = self.count.saturating_sub(1) as f64 + self.offset;
        right - (self.plot_w - self.bar_w / 2.0 - x) / self.bar_w
    }

    /// The bar under `x`. An anchor is put on a bar, as the React chart puts it: its library reads a press so, and
    /// draws only such an anchor where it was put.
    pub fn bar_at(&self, x: f64) -> f64 {
        (self.logical(x) + 0.5).floor()
    }

    /// Where an anchor is, with bars to place it by.
    pub fn point(&self, a: Anchor) -> Option<Pt> {
        let logical = time_to_logical(&self.times, a.t, self.step);
        logical.is_finite().then(|| Pt { x: self.x(logical), y: self.main.y(a.p) })
    }

    pub fn time_at(&self, logical: f64) -> f64 {
        logical_to_time(&self.times, logical, self.step)
    }

    pub fn project(&self, id: &str, kind: Kind, points: &[Anchor], text: &str) -> Option<Projected> {
        let pts = points.iter().map(|a| self.point(*a)).collect::<Option<Vec<_>>>()?;
        let levels = if kind == Kind::Fib && points.len() == 2 {
            FIB_LEVELS.iter().map(|level| self.main.y(fib_price(points, *level))).collect()
        } else {
            Vec::new()
        };
        Some(Projected { id: id.to_owned(), kind, text: text.to_owned(), pts, levels })
    }

    pub fn projected(&self, drawings: &[Drawing]) -> Vec<Projected> {
        drawings
            .iter()
            .filter_map(|d| self.project(&d.id, d.kind, &d.points, d.text.as_deref().unwrap_or("")))
            .collect()
    }

    /// Inside the price pane, not on an axis or an indicator's pane.
    pub fn in_plot(&self, x: f64, y: f64) -> bool {
        x >= 0.0 && y >= 0.0 && x <= self.plot_w && y <= self.main.height
    }
}
