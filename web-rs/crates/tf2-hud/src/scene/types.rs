//! What stands between reading a HUD and painting it: a list of panels, the lowest first, each with what paints it.

use serde::Serialize;

use crate::layout::{Rect, Screen};
use crate::scheme::{Border, Rgba};

/// Left, in the middle, or right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Across {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Down {
    Top,
    #[default]
    Middle,
    Bottom,
}

/// A face at a size, as a line is set in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Face {
    pub font_name: String,
    pub px: f64,
    pub weight: f64,
    pub italic: bool,
    pub underline: bool,
    pub outline: bool,
    pub dropshadow: bool,
}

fn no(value: &bool) -> bool {
    !value
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextOp {
    pub rect: Rect,
    pub text: String,
    pub color: Rgba,
    #[serde(flatten)]
    pub face: Face,
    pub align: Across,
    pub valign: Down,
    pub wrap: bool,
    /// Every line of a wrapped text is in the middle. Without it they begin at the left.
    #[serde(skip_serializing_if = "no")]
    pub center_wrap: bool,
    pub inset_x: f64,
    pub inset_y: f64,
    /// Faces to try, the largest first: the first that fits the width is used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit: Option<Vec<Face>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RectOp {
    pub rect: Rect,
    pub fill: Rgba,
    /// Of its corners, in pixels.
    pub radius: f64,
}

/// A border's colours, in the order of its layers.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Sides {
    pub left: Vec<Rgba>,
    pub right: Vec<Rgba>,
    pub top: Vec<Rgba>,
    pub bottom: Vec<Rgba>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BorderOp {
    pub rect: Rect,
    pub border: Border,
    pub colors: Sides,
    pub scale: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// A picture repeated at its own size, over all of the panel or along one side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tile {
    Both,
    X,
    Y,
}

/// A picture cut in nine. Its corners keep their size: `src` in the picture's pixels, `draw` in the screen's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Nine {
    pub src: [f64; 2],
    pub draw: [f64; 2],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageOp {
    pub rect: Rect,
    /// Its path in the project, without an ending: `materials/hud/health_bg`.
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<Rgba>,
    /// How much of its width is drawn, to 1: a bar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip_x: Option<f64>,
    /// How much of its height, from below: a cross that fills.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip_y: Option<f64>,
    /// At its own size from the panel's corner, and not stretched over it: a picture without `scaleImage`.
    #[serde(skip_serializing_if = "no")]
    pub native: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tile: Option<Tile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nine: Option<Nine>,
    /// 1: its bottom goes to the right. 2: to the left. 3: to the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotate: Option<u8>,
    /// Turned, in degrees, clockwise: a compass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    /// How much of the circle, clockwise from the top: a clock's ring.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pie: Option<f64>,
    /// The tail of a speech bubble: the right edge drawn to a point. Tip, bottom, top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tail: Option<[Point; 3]>,
    /// The picture of an item in a panel of its own.
    #[serde(skip_serializing_if = "no")]
    pub item: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Light {
    pub direction: [f64; 3],
    pub color: [f64; 3],
}

/// The model a panel shows, as its file says it. The camera is at the origin and looks along X.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSpec {
    /// In small letters. Empty when the game picks it.
    pub model: String,
    pub fov: f64,
    /// The angle is that of a panel of 4 by 3. Otherwise it is across, as it is.
    pub wide_fov: bool,
    pub origin: [f64; 3],
    pub angles: [f64; 3],
    pub skin: f64,
    pub spotlight: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<Light>,
    /// Its animations, by the name the menu plays them under.
    pub sequences: crate::js::Named<String>,
    /// The one it begins with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plays: Option<String>,
}

/// What only the game has: a model, a portrait, a list.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DynamicOp {
    pub rect: Rect,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelSpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct OutlineOp {
    pub rect: Rect,
    pub color: Rgba,
    pub dashed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Op {
    Text(TextOp),
    Rect(RectOp),
    Border(Box<BorderOp>),
    Image(Box<ImageOp>),
    Dynamic(Box<DynamicOp>),
    Outline(OutlineOp),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Source {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    /// `<file>#<key>`, and `~n` after it for a key that comes again. One panel's in a scene.
    pub id: String,
    pub file: String,
    /// For [`Doc::at`](crate::kv::Doc::at).
    pub key_path: Vec<String>,
    pub name: String,
    pub control: String,
    pub rect: Rect,
    pub z: f64,
    /// What the file says.
    pub visible: bool,
    /// Whether it is drawn now.
    pub shown: bool,
    pub is_frame: bool,
    /// With that of the panels it is in. None is opaque.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    pub parent_id: Option<String>,
    /// What of the screen the panels it is in leave it. None is all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<Rect>,
    /// Where its entry is in the file, in bytes.
    pub source: Source,
    /// What a button does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub ops: Vec<Op>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Scene {
    pub screen: Screen,
    pub nodes: Vec<Panel>,
    /// Every picture it names, to be fetched.
    pub images: Vec<String>,
}
