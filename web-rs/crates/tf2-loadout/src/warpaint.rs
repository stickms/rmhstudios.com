//! War paints: a kit's script, the pictures it is made from, and the picture of the painted weapon ([`compose`]).
//!
//! The game builds that picture from a tree of steps over its own textures, once for each level of wear. The tree, the
//! masks and the layers are the game's. The numbers a seed draws are the site's own, since the game's generator is not
//! public: a seed looks the same here every time, and not always as it does in the game.

use std::fmt;

use kit::js::mulberry32;
use serde::de::{Deserialize, DeserializeSeed, Deserializer, Error, SeqAccess, Visitor};

use crate::catalog::{CatalogItem, Index};
use crate::loadout::LoadoutEntry;

pub type Range = [f64; 2];

/// How a texture is laid and what is done to its levels. What has no range is not changed by the seed.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct Lay {
    /// Degrees.
    #[serde(rename = "r")]
    pub turn: Option<Range>,
    /// Parts of the texture.
    pub u: Option<Range>,
    pub v: Option<Range>,
    /// How many times the pattern is there across the weapon.
    #[serde(rename = "s")]
    pub scale: Option<Range>,
    /// The black point and the offset, 0 to 255.
    #[serde(rename = "b")]
    pub black: Option<Range>,
    #[serde(rename = "o")]
    pub offset: Option<Range>,
    #[serde(rename = "g")]
    pub gamma: Option<Range>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// A texture, and the one BLU has for it.
    Texture(String, Option<String>, Lay),
    /// Layers multiplied, or added.
    Multiply(Vec<Node>),
    Add(Vec<Node>),
    /// A base, a layer over it and the mask that says where.
    Blend(Vec<Node>),
    /// A mask: where a weapon's map of its parts has one of these numbers.
    Select(String, Vec<i32>),
}

/// The game's scripts are far flatter. It keeps a broken one from using up the stack.
const DEEPEST: usize = 64;

/// One step of a tree, or what is written for a level of wear that has none.
struct Step(usize);

impl<'de> DeserializeSeed<'de> for Step {
    type Value = Node;
    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Node, D::Error> {
        from.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Step {
    type Value = Node;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a step of a war paint")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<Node, A::Error> {
        let short = || A::Error::custom("too short");
        let kind: String = all.next_element()?.ok_or_else(short)?;
        Ok(match kind.as_str() {
            "t" => {
                let path = all.next_element()?.ok_or_else(short)?;
                let Blue(blue) = all.next_element()?.ok_or_else(short)?;
                Node::Texture(path, blue, all.next_element()?.unwrap_or_default())
            }
            "s" => Node::Select(
                all.next_element()?.ok_or_else(short)?,
                all.next_element()?.ok_or_else(short)?,
            ),
            "m" | "a" | "l" => {
                let mut kids = Vec::new();
                let deeper = self.0.checked_sub(1).ok_or_else(|| A::Error::custom("too deep"))?;
                while let Some(kid) = all.next_element_seed(Step(deeper))? {
                    kids.push(kid);
                }
                match kind.as_str() {
                    "m" => Node::Multiply(kids),
                    "a" => Node::Add(kids),
                    _ => Node::Blend(kids),
                }
            }
            _ => return Err(A::Error::custom("no such step")),
        })
    }
}

/// A texture's path, or 0 for none.
struct Blue(Option<String>);

impl<'de> Deserialize<'de> for Blue {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = kit::json::Raw::deserialize(from)?;
        Ok(Self(kit::json::read(&raw.0).filter(|path: &String| !path.is_empty())))
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Step(DEEPEST).deserialize(from)
    }
}

/// A kit on one weapon. Read with `kit::json`.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct KitScript {
    /// A tree for each level of wear, Factory New first.
    #[serde(rename = "w")]
    pub wear: Vec<Option<Node>>,
}

impl KitScript {
    /// The tree of a level of wear, 1 to 5.
    pub fn tree(&self, wear: i32) -> Option<&Node> {
        self.wear.get(wear.clamp(1, 5) as usize - 1)?.as_ref()
    }
}

impl Node {
    /// The paths of the textures it reads, each once, to be fetched before it is composed.
    pub fn textures(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect<'a>(&'a self, into: &mut Vec<&'a str>) {
        let mut add = |path: &'a str| {
            if !into.contains(&path) {
                into.push(path);
            }
        };
        match self {
            Self::Texture(path, blue, _) => {
                add(path);
                if let Some(blue) = blue {
                    add(blue);
                }
            }
            Self::Select(path, _) => add(path),
            Self::Multiply(kids) | Self::Add(kids) | Self::Blend(kids) => {
                for kid in kids {
                    kid.collect(into);
                }
            }
        }
    }
}

/// `encodeURIComponent`.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            let digit = |d: u8| char::from(b"0123456789ABCDEF"[usize::from(d & 15)]);
            out.extend(['%', digit(b >> 4), digit(b)]);
        }
    }
    out
}

pub fn kit_url(script: &str) -> String {
    ["/api/tf2-loadout/paintkits/kits/", &encode(&script.to_lowercase()), ".json"].concat()
}

pub fn kit_texture_url(path: &str) -> String {
    let parts: Vec<String> = path.split('/').map(encode).collect();
    ["/api/tf2-loadout/paintkits/tex/", &parts.join("/"), ".webp"].concat()
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarPaint {
    pub script: String,
    pub wear: i32,
    pub seed: i32,
}

/// The kit a weapon has: a decorated weapon's own, or the player's.
pub fn kit_of(item: Option<&CatalogItem>, entry: &LoadoutEntry) -> Option<i32> {
    item.and_then(|item| item.decorated).map(|skin| skin.kit).or(entry.kit)
}

/// The war paint a weapon shows, if its kit is one for that weapon.
pub fn war_paint(index: &Index, entry: &LoadoutEntry) -> Option<WarPaint> {
    let item = index.item(entry.item);
    let script = index.kit(kit_of(item, entry)?)?.script(item?)?.to_owned();
    Some(WarPaint { script, wear: entry.wear.unwrap_or(1), seed: entry.seed.unwrap_or(0) })
}

// ── The picture ─────────────────────────────────────────────────────────────────────────────────────────────────────

/// A picture, 8 bits a channel. A map of a weapon's parts holds numbers in its red, so it must be read with no change of
/// colours (`colorSpaceConversion: 'none'`).
#[derive(Clone, Debug)]
pub struct Texture {
    width: usize,
    height: usize,
    rgba: Vec<[u8; 4]>,
}

impl Texture {
    /// None when there are not as many bytes as it should have, or it is empty.
    pub fn new(width: usize, height: usize, rgba: &[u8]) -> Option<Self> {
        let (rgba, rest) = rgba.as_chunks();
        let whole = rest.is_empty() && !rgba.is_empty() && width.checked_mul(height) == Some(rgba.len());
        whole.then(|| Self { width, height, rgba: rgba.to_vec() })
    }

    pub fn plain(value: u8) -> Self {
        Self { width: 1, height: 1, rgba: vec![[value, value, value, 255]] }
    }

    /// What stands for a texture that is not there. The models' own shading (`_ao`) is not in the game's files; it only
    /// darkens, so with none it is white. All else is grey.
    pub fn missing(path: &str) -> Option<Self> {
        path.ends_with("_ao").then(|| Self::plain(255))
    }
}

type Pixel = [f32; 3];
type Layer = Vec<Pixel>;

fn mix(a: Pixel, b: Pixel, f: impl Fn(f32, f32) -> f32) -> Pixel {
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

/// Steps of the table of levels. A value between two is between theirs.
const LEVELS: usize = 4096;

struct Painter<'a> {
    size: usize,
    draws: i32,
    texture: &'a dyn Fn(&str) -> Option<&'a Texture>,
    grey: Texture,
}

/// The picture of a weapon with one level of wear, `size` pixels a side: opaque RGBA. Seven numbers are drawn for each
/// texture whether or not the script gives a range, so that a range more in a script does not change the others.
/// `texture` gives None for one that is not there (see [`Texture::missing`]).
pub fn compose<'a>(
    tree: &Node,
    size: usize,
    seed: i32,
    wear: i32,
    texture: &'a dyn Fn(&str) -> Option<&'a Texture>,
) -> Vec<u8> {
    // As script does it, in a double, whose last bits a big seed loses.
    let from = f64::from(seed) * 2_654_435_761.0 + f64::from(wear) * 40_503.0;
    let mut painter = Painter { size, draws: from as i64 as i32, texture, grey: Texture::plain(128) };
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8;
    painter.run(tree).iter().flat_map(|[r, g, b]| [byte(*r), byte(*g), byte(*b), 255]).collect()
}

impl Painter<'_> {
    fn draw(&mut self, range: Option<Range>, or: f64) -> f64 {
        let t = mulberry32(&mut self.draws);
        range.map_or(or, |[a, b]| a + (b - a) * t)
    }

    fn fill(&self, value: f32) -> Layer {
        vec![[value; 3]; self.size * self.size]
    }

    fn run(&mut self, node: &Node) -> Layer {
        match node {
            Node::Texture(path, _, lay) => self.lay(path, lay),
            Node::Select(path, ids) => self.select(path, ids),
            Node::Multiply(kids) => self.join(kids, 1.0, |a, b| a * b),
            Node::Add(kids) => self.join(kids, 0.0, |a, b| (a + b).clamp(0.0, 1.0)),
            Node::Blend(kids) => {
                let Some(base) = kids.first() else { return self.fill(0.0) };
                let mut base = self.run(base);
                let Some(over) = kids.get(1) else { return base };
                let over = self.run(over);
                // A script that lost its mask paints the layer.
                let Some(mask) = kids.get(2) else { return over };
                let mask = self.run(mask);
                for ((under, over), mask) in base.iter_mut().zip(&over).zip(&mask) {
                    let part = mix(*over, *under, |over, under| over - under);
                    *under = mix(*under, mix(part, *mask, |part, mask| part * mask), |a, b| a + b);
                }
                base
            }
        }
    }

    fn join(&mut self, kids: &[Node], none: f32, f: impl Fn(f32, f32) -> f32) -> Layer {
        let Some((first, rest)) = kids.split_first() else { return self.fill(none) };
        let mut out = self.run(first);
        for kid in rest {
            let next = self.run(kid);
            for (a, b) in out.iter_mut().zip(&next) {
                *a = mix(*a, *b, &f);
            }
        }
        out
    }

    fn lay(&mut self, path: &str, lay: &Lay) -> Layer {
        let turn = self.draw(lay.turn, 0.0) * std::f64::consts::PI / 180.0;
        let (du, dv) = (self.draw(lay.u, 0.0), self.draw(lay.v, 0.0));
        let scale = self.draw(lay.scale, 1.0);
        let (black, offset) = (self.draw(lay.black, 0.0), self.draw(lay.offset, 0.0));
        let gamma = self.draw(lay.gamma, 1.0);
        let tex = (self.texture)(path).unwrap_or(&self.grey);
        let (sin, cos) = turn.sin_cos();
        // Along a row the place in the texture moves by the same amount for each pixel, so it is kept as a part of the
        // texture in 32 bits and stepped: running over is the pattern's repeat, and nothing is rounded for a pixel.
        let step = 1.0 / self.size as f64;
        let (along_u, along_v) = (part(cos * scale * step), part(-sin * scale * step));
        let mut out = Vec::with_capacity(self.size * self.size);
        for y in 0..self.size {
            let px = 0.5 * step - 0.5;
            let py = (y as f64 + 0.5) * step - 0.5;
            // Half a texel back: a texel's own colour is in its middle.
            let mut u = part((cos * px + sin * py) * scale + 0.5 + du - 0.5 / tex.width as f64);
            let mut v = part((cos * py - sin * px) * scale + 0.5 + dv - 0.5 / tex.height as f64);
            for _ in 0..self.size {
                out.push(tex.sample(u, v));
                u = u.wrapping_add(along_u);
                v = v.wrapping_add(along_v);
            }
        }
        if black != 0.0 || offset != 0.0 || gamma != 1.0 {
            let table = levels(black, offset, gamma);
            for value in out.iter_mut().flatten() {
                let at = value.clamp(0.0, 1.0) * LEVELS as f32;
                let i = (at as usize).min(LEVELS);
                *value = table[i] + (table[i + 1] - table[i]) * (at - i as f32);
            }
        }
        out
    }

    /// White where the map has a number within 2 of one that is asked for: a copy that lost something is a little off.
    fn select(&self, path: &str, ids: &[i32]) -> Layer {
        let Some(tex) = (self.texture)(path) else { return self.fill(0.0) };
        let mut wanted = [0.0f32; 256];
        for id in ids {
            for near in id.saturating_sub(2)..=id.saturating_add(2) {
                if let Some(one) = usize::try_from(near).ok().and_then(|near| wanted.get_mut(near)) {
                    *one = 1.0;
                }
            }
        }
        let at = |i: usize, n: usize| ((((i as f32 + 0.5) / self.size as f32) * n as f32) as usize).min(n - 1);
        let mut out = Vec::with_capacity(self.size * self.size);
        for y in 0..self.size {
            let row = &tex.rgba[at(y, tex.height) * tex.width..][..tex.width];
            out.extend((0..self.size).map(|x| [wanted[usize::from(row[at(x, tex.width)][0])]; 3]));
        }
        out
    }
}

impl Texture {
    /// The colour at a place between texels, over the edge from the other side.
    fn sample(&self, u: u32, v: u32) -> Pixel {
        let (xa, xb, fx) = between(u, self.width);
        let (ya, yb, fy) = between(v, self.height);
        let at = |x: usize, y: usize| {
            let [r, g, b, _] = self.rgba[y * self.width + x];
            [f32::from(r), f32::from(g), f32::from(b)]
        };
        let top = mix(at(xa, ya), at(xb, ya), |a, b| a + (b - a) * fx);
        let bottom = mix(at(xa, yb), at(xb, yb), |a, b| a + (b - a) * fx);
        mix(top, bottom, |a, b| (a + (b - a) * fy) * (1.0 / 255.0))
    }
}

/// What of `v` is after the point, in 1 / 2^32ths.
fn part(v: f64) -> u32 {
    ((v - v.floor()) * 4_294_967_296.0) as u64 as u32
}

/// The texel at the part `at` of `n`, the one after it, and how far it is to that one.
fn between(at: u32, n: usize) -> (usize, usize, f32) {
    let place = u64::from(at) * n as u64;
    let a = (place >> 32) as usize;
    let b = if a + 1 == n { 0 } else { a + 1 };
    (a, b, ((place as u32) >> 8) as f32 * (1.0 / 16_777_216.0))
}

fn levels(black: f64, offset: f64, gamma: f64) -> Vec<f32> {
    let span = 255.0 - black;
    let level = |i: usize| {
        let mut v = i.min(LEVELS) as f64 / LEVELS as f64;
        if black > 0.0 {
            v = if span > 0.0 { (v * 255.0 - black).max(0.0) / span } else { 0.0 };
        }
        if gamma != 1.0 {
            v = v.clamp(0.0, 1.0).powf(gamma);
        }
        (v + offset / 255.0).clamp(0.0, 1.0) as f32
    };
    (0..=LEVELS + 1).map(level).collect()
}
