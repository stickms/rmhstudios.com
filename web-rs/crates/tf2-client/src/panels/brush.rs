//! What the game's own code draws over a panel: portraits, control points, a light over a cart. It is laid between the
//! panels of the scene, and `Brush` makes its pieces in the HUD's own scheme and at its scale.

use tf2_hud::js::{Named, number};
use tf2_hud::layout::{Rect, Screen, place};
use tf2_hud::props::Props;
use tf2_hud::scene::{Across, Down, Face, ImageOp, Op, Panel, RectOp, TextOp, image_path, label_text};
use tf2_hud::scheme::Rgba;

use crate::scene::{Source, op_rect};

/// Pieces with a clip and an opacity of their own.
#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub ops: Vec<Op>,
    pub clip: Option<Rect>,
    /// None is opaque.
    pub alpha: Option<f64>,
}

impl Layer {
    pub fn of(ops: Vec<Op>) -> Self {
        Self { ops, ..Self::default() }
    }
    pub fn within(ops: Vec<Op>, clip: Rect) -> Self {
        Self { ops, clip: Some(clip), alpha: None }
    }
}

/// What it paints, for the place of its panel.
pub type Paint<'a> = Box<dyn Fn(Rect, &Brush) -> Vec<Layer> + 'a>;

/// Over a panel and all that is in it, and cut off at its edges.
pub struct Drawing<'a> {
    /// All that it reads. It is drawn again when this is another.
    pub key: String,
    /// The panel in it, in small letters, that it goes under instead.
    pub under: Option<&'static str>,
    pub layers: Paint<'a>,
}

pub const TAN: Rgba = color(235, 226, 202);
pub const BLACK: Rgba = color(0, 0, 0);
pub const WHITE: Rgba = color(255, 255, 255);

pub const fn color(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r: r as _, g: g as _, b: b as _, a: 255 as _ }
}

/// A plain colour for what is a team's.
pub fn team_color(team: i32) -> Rgba {
    match team {
        2 => color(184, 56, 59),
        3 => color(88, 133, 162),
        _ => color(124, 124, 124),
    }
}

pub fn both(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect { x, y, w: ((a.x + a.w).min(b.x + b.w) - x).max(0.0), h: ((a.y + a.h).min(b.y + b.h) - y).max(0.0) }
}

/// Around both.
pub fn around(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

/// The pieces as panels over `host`.
pub fn panels(host: &Panel, layers: Vec<Layer>, clip: Rect) -> Vec<Panel> {
    let one = |(at, mut layer): (usize, Layer)| {
        let inside = layer.clip.map_or(clip, |own| both(clip, own));
        let covers = layer.ops.iter_mut().map(|op| *op_rect(op)).reduce(around)?;
        let rect = both(covers, inside);
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return None;
        }
        let alpha = host.alpha.unwrap_or(1.0) * layer.alpha.unwrap_or(1.0);
        let at = at.to_string();
        let mut key_path = host.key_path.clone();
        key_path.push(at.clone());
        Some(Panel {
            id: [&host.id, "/", &at].concat(),
            file: host.file.clone(),
            key_path,
            name: host.name.clone(),
            control: "Drawn".to_owned(),
            rect,
            z: host.z,
            visible: host.visible,
            shown: host.shown,
            is_frame: false,
            alpha: (alpha < 1.0).then_some(alpha),
            parent_id: Some(host.id.clone()),
            clip: Some(inside),
            source: host.source,
            command: None,
            ops: layer.ops,
        })
    };
    layers.into_iter().enumerate().filter_map(one).collect()
}

/// `RemapValClamped`.
pub fn remap(v: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    let t = if a == b { f64::from(u8::from(v >= b)) } else { (v - a) / (b - a) };
    c + (d - c) * t.clamp(0.0, 1.0)
}

/// How a line is set. None is tan, and in the middle.
#[derive(Clone, Copy, Default)]
pub struct Set<'a> {
    pub font: Option<&'a str>,
    pub color: Option<Rgba>,
    pub align: Option<Across>,
    pub valign: Option<Down>,
    pub wrap: bool,
}

pub struct Brush<'a> {
    pub source: &'a Source<'a>,
    pub screen: Screen,
    pub scale: f64,
}

pub fn fill(rect: Rect, fill: Rgba, radius: f64) -> Op {
    Op::Rect(RectOp { rect, fill, radius })
}
/// `raw` as a panel file has it: from `materials/vgui/` on.
pub fn image(raw: &str, rect: Rect) -> Op {
    picture(raw, rect, ImageOp::default())
}
pub fn picture(raw: &str, rect: Rect, more: ImageOp) -> Op {
    Op::Image(Box::new(ImageOp { rect, path: image_path(raw), ..more }))
}

impl<'a> Brush<'a> {
    pub fn new(source: &'a Source<'a>, screen: Screen) -> Self {
        Self { source, screen, scale: screen.scale() }
    }
    /// Whole pixels (`GetProportionalScaledValue`).
    pub fn px(&self, n: f64) -> f64 {
        tf2_hud::layout::scaled(n, self.scale)
    }
    /// Where a block is in what it is in.
    pub fn place(&self, props: &Props, parent: Rect) -> Rect {
        place(props, parent, self.scale, None).moved(parent.x, parent.y)
    }
    /// A colour of the scheme, or `r g b a`.
    pub fn color(&self, name: Option<&str>, otherwise: Rgba) -> Rgba {
        self.source.scheme.color(name).unwrap_or(otherwise)
    }
    pub fn face(&self, name: Option<&str>) -> Face {
        match self.source.scheme.font(name, self.screen.h) {
            Some((font, px)) => Face {
                font_name: font.name.clone(),
                px,
                weight: font.weight,
                italic: font.italic,
                underline: font.underline,
                outline: font.outline,
                dropshadow: font.dropshadow,
            },
            None => Face { font_name: "Verdana".into(), px: 12.0 * self.scale, weight: 400.0, ..Face::default() },
        }
    }
    pub fn text(&self, rect: Rect, words: String, set: Set) -> Op {
        Op::Text(TextOp {
            rect,
            text: words,
            color: set.color.unwrap_or(TAN),
            face: self.face(set.font),
            align: set.align.unwrap_or(Across::Center),
            valign: set.valign.unwrap_or(Down::Middle),
            wrap: set.wrap,
            center_wrap: set.wrap,
            ..TextOp::default()
        })
    }
    /// A `#Token` in the game's words.
    pub fn words(&self, raw: &str, vars: &Named<String>) -> String {
        label_text(raw, vars, Some(self.source.strings))
    }
}

/// `Number.parseFloat(text) || 0`.
pub fn leading(text: &str) -> f64 {
    number(text).or_else(|| tf2_hud::js::parse_float(text)).filter(|n| !n.is_nan()).unwrap_or(0.0)
}
