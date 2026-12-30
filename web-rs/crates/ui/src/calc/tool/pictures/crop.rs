//! The part of a picture, video or GIF to keep, as fractions of its width and height (`crop.ts`).

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub const FULL: Crop = Crop { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
/// The smallest side a crop may have: past this the box is too small to grab.
pub const MIN: f64 = 0.02;

/// The shapes offered: an id and width over height; None for free and for the file's own.
pub const ASPECTS: &[(&str, Option<f64>)] = &[
    ("free", None),
    ("original", None),
    ("1:1", Some(1.0)),
    ("4:3", Some(4.0 / 3.0)),
    ("3:4", Some(3.0 / 4.0)),
    ("16:9", Some(16.0 / 9.0)),
    ("9:16", Some(9.0 / 16.0)),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handle {
    Move,
    Nw,
    Ne,
    Sw,
    Se,
}

impl Handle {
    pub fn named(name: &str) -> Handle {
        match name {
            "nw" => Handle::Nw,
            "ne" => Handle::Ne,
            "sw" => Handle::Sw,
            "se" => Handle::Se,
            _ => Handle::Move,
        }
    }
}

fn round(n: f64) -> f64 {
    (n * 10_000.0).round() / 10_000.0
}

/// `f64::clamp` that does not mind a range turned about.
fn hold(n: f64, lo: f64, hi: f64) -> f64 {
    n.max(lo).min(hi)
}

/// Held inside the frame, no side under [`MIN`], rounded to four places.
pub fn clamp(crop: Crop) -> Crop {
    let w = hold(crop.w, MIN, 1.0);
    let h = hold(crop.h, MIN, 1.0);
    Crop { x: round(hold(crop.x, 0.0, 1.0 - w)), y: round(hold(crop.y, 0.0, 1.0 - h)), w: round(w), h: round(h) }
}

/// Whether it keeps the whole frame, so the job adds no cut.
pub fn is_full(crop: Option<Crop>) -> bool {
    crop.is_none_or(|c| c.x <= 0.0005 && c.y <= 0.0005 && c.w >= 0.9995 && c.h >= 0.9995)
}

/// The largest box of `ratio` (in pixels) inside `crop`, centred on it, for a frame `aspect` wide over high.
pub fn fit_aspect(crop: Crop, ratio: f64, aspect: f64) -> Crop {
    let k = ratio / aspect;
    let mut w = crop.w;
    let mut h = w / k;
    if h > crop.h {
        h = crop.h;
        w = h * k;
    }
    clamp(Crop { x: crop.x + (crop.w - w) / 2.0, y: crop.y + (crop.h - h) / 2.0, w, h })
}

/// `start` with `handle` dragged by `dx`, `dy`. A corner keeps the opposite one where it was; with a `ratio` the box
/// keeps its shape, led by the larger of the two moves.
pub fn drag(start: Crop, handle: Handle, dx: f64, dy: f64, ratio: Option<f64>, aspect: f64) -> Crop {
    if handle == Handle::Move {
        return clamp(Crop { x: start.x + dx, y: start.y + dy, ..start });
    }
    let west = matches!(handle, Handle::Nw | Handle::Sw);
    let north = matches!(handle, Handle::Nw | Handle::Ne);
    let ax = if west { start.x + start.w } else { start.x };
    let ay = if north { start.y + start.h } else { start.y };
    let max_w = if west { ax } else { 1.0 - ax };
    let max_h = if north { ay } else { 1.0 - ay };
    let mut w = hold(start.w + if west { -dx } else { dx }, MIN, max_w);
    let mut h = hold(start.h + if north { -dy } else { dy }, MIN, max_h);
    if let Some(ratio) = ratio {
        let k = ratio / aspect;
        if dx.abs() >= dy.abs() {
            h = w / k;
        } else {
            w = h * k;
        }
        if w > max_w {
            w = max_w;
            h = w / k;
        }
        if h > max_h {
            h = max_h;
            w = h * k;
        }
    }
    clamp(Crop { x: if west { ax - w } else { ax }, y: if north { ay - h } else { ay }, w, h })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pixels {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The crop on a frame of pixels: whole pixels, at least one, inside the frame.
pub fn pixels(crop: Crop, width: f64, height: f64) -> Pixels {
    let x = hold((crop.x * width).round(), 0.0, width - 1.0);
    let y = hold((crop.y * height).round(), 0.0, height - 1.0);
    Pixels {
        x,
        y,
        width: hold((crop.w * width).round(), 1.0, width - x),
        height: hold((crop.h * height).round(), 1.0, height - y),
    }
}

/// The ffmpeg `crop` filter, in the input's own size, with even sides. None when the whole frame is kept.
pub fn filter(crop: Option<Crop>) -> Option<String> {
    if is_full(crop) {
        return None;
    }
    let c = clamp(crop?);
    let side = |dim: &str, f: f64| format!("max(2\\,trunc({dim}*{}/2)*2)", round(f));
    Some(format!(
        "crop={}:{}:trunc(iw*{}):trunc(ih*{})",
        side("iw", c.w),
        side("ih", c.h),
        round(c.x),
        round(c.y)
    ))
}
