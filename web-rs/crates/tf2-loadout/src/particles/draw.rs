//! What an effect draws: for each renderer of each system the settings of its material, and a list of cards for the
//! graphics card. A card is a square with corners at -1 and 1 that an instance moves and stretches: a sprite, a trail
//! along its speed or a piece of a rope. All of it is in the scene's space, metres and Y up.

use std::f64::consts::PI;

use super::bundle::{Bundle, Material, Operator, Params, Texture, Value, number};
use super::sheet::{Pace, Sheet, UvRect, sample};
use super::sim::{Particle, Simulation};
use super::{SOURCE_UNIT, gl_to_source, source_to_gl, to_gl};
use crate::math::{Quat, V3};
use crate::named::Named;

/// Numbers of one instance, one after the other: its middle, half its width and half its height (3 each), its colour
/// and opacity (4, sRGB), the two frames of its first sequence and of its second (4 times left, top, right, bottom),
/// and how far each is from the first of its frames to the second (2).
pub const STRIDE: usize = 31;
/// The same as sizes, for the attributes of a vertex shader.
pub const PARTS: [usize; 9] = [3, 3, 3, 4, 4, 4, 4, 4, 2];

/// How a renderer draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Sprite,
    Trail,
    Rope,
    /// A sprite that is turned along its way.
    Turned,
}

impl Shape {
    pub fn of(function: &str) -> Option<Self> {
        Some(match function {
            "render_animated_sprites" => Self::Sprite,
            "render_sprite_trail" => Self::Trail,
            "render_rope" => Self::Rope,
            "render_screen_velocity_rotate" => Self::Turned,
            _ => return None,
        })
    }
}

/// The settings of a material that stay as they are. Its textures are named by their parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub base: Option<&'static str>,
    /// Added to the first.
    pub second: Option<&'static str>,
    /// Colours by how bright the first is.
    pub ramp: Option<&'static str>,
    pub blend_frames: bool,
    pub dual_sequence: bool,
    /// Takes the brighter of two frames, and no mean, for each sequence.
    pub brightest: [bool; 2],
    pub green_alpha: bool,
    pub premultiplied: bool,
    /// Fades where it goes into something. It and `refract` need a picture of the scene behind it.
    pub soft: bool,
    pub refract: bool,
    /// The least and the most of a sprite's size as parts of how far it is, and where it fades out and is gone.
    pub sizes: Option<[f64; 4]>,
    pub additive: bool,
    pub mod2x: bool,
    pub depth_test: bool,
    pub color: V3,
    pub overbright: f64,
    pub add_self: f64,
    pub add_second: f64,
    /// Less opaque than this is not drawn.
    pub alpha_test: f64,
    /// Metres.
    pub depth_scale: f64,
    pub refract_amount: f64,
    pub blend_mode: f64,
    pub zoom_second: f64,
}

impl Look {
    fn new(material: &Material, shape: Option<Shape>) -> Self {
        let p = &material.params;
        let yes = |name: &str| p.yes(name);
        let first = |names: &[&'static str]| names.iter().find(|name| material.textures.get(**name).is_some()).copied();
        let card = f64::from(u8::from(material.shader == "spritecard"));
        let refract = material.shader == "refract";
        let sizes = [("$minsize", 0.0), ("$maxsize", 20.0), ("$startfadesize", 10.0), ("$endfadesize", 20.0)];
        // With none of them said they never come to matter, so only a material that says one pays for it.
        let limited = shape == Some(Shape::Sprite) && sizes.iter().any(|(name, _)| p.has(name));
        Self {
            base: first(&["$basetexture", "$normalmap"]),
            second: first(&["$texture2", "$basetexture2", "$detail"]),
            ramp: first(&["$ramptexture"]),
            blend_frames: p.number("$blendframes", card) != 0.0,
            dual_sequence: yes("$dualsequence"),
            brightest: [yes("$maxlumframeblend1"), yes("$maxlumframeblend2")],
            green_alpha: yes("$extractgreenalpha"),
            premultiplied: yes("$addself") || yes("$addoverblend") || yes("$addbasetexture2"),
            soft: p.number("$depthblend", card) != 0.0,
            refract,
            sizes: limited.then(|| sizes.map(|(name, or)| p.number(name, or))),
            additive: yes("$additive") || p.n("$spriterendermode") == 5.0,
            mod2x: yes("$mod2x"),
            depth_test: !yes("$ignorez"),
            color: p.vector("$color", V3::ONE) * p.vector("$color2", V3::ONE),
            overbright: p.number("$overbrightfactor", p.number("$overbright", 1.0)),
            add_self: p.n("$addself"),
            add_second: p.number("$addbasetexture2", p.number("$detailblendfactor", 1.0)),
            alpha_test: if yes("$alphatest") { p.number("$alphatestreference", 0.5) } else { 0.001 },
            depth_scale: p.number("$depthblendscale", 50.0) * SOURCE_UNIT,
            refract_amount: p.number("$refractamount", 0.025),
            blend_mode: p.n("$sequence_blend_mode"),
            zoom_second: p.number("$zoomanimateseq2", 1.0).max(1.0),
        }
    }
}

/// The settings of a material that its proxies move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moving {
    /// Which picture of the first texture ([`Texture::frame`]).
    pub frame: f64,
    pub scroll: [f64; 2],
    pub alpha: f64,
}

/// A number a proxy is told: as it is, or that of a parameter.
#[derive(Clone, Debug)]
enum Arg {
    None,
    Value(f64),
    Of(String),
}

#[derive(Clone, Debug)]
enum Move {
    Frame(Arg),
    Scroll { angle: Arg, rate: Arg },
    Sine { offset: Arg, period: Arg, min: Arg, max: Arg },
    Ramp { rate: Arg, first: Arg },
    Equals(Arg),
    Add(Arg, Arg),
    Subtract(Arg, Arg),
    Multiply(Arg, Arg),
    Clamp { of: Arg, min: Arg, max: Arg },
}

/// A material's proxies, in order, each with the parameter it sets.
#[derive(Clone, Debug)]
struct Proxies {
    moves: Vec<(Move, Option<String>)>,
    /// The picture it starts from, which a proxy that sets `$frame` does not change.
    frame: Arg,
    /// What the material says by itself. Nothing is there for one that is no number.
    params: Vec<(String, Option<f64>)>,
    /// What is said now. What a proxy made and the material does not say stays until it is made again.
    values: Named<Option<f64>>,
}

/// `Number(text)`, to which nothing at all is 0.
fn value(text: &str) -> Option<f64> {
    if text.trim().is_empty() { Some(0.0) } else { number(text) }
}

impl Proxies {
    fn new(material: &Material) -> Self {
        let told = |text: &str| {
            if text.starts_with('$') {
                Arg::Of(text.to_lowercase())
            } else {
                value(text).map_or(Arg::None, Arg::Value)
            }
        };
        let moves = material.proxies.iter().filter_map(|proxy| {
            let args = proxy.args()?;
            let arg = |name: &str| {
                let said = args.iter().rfind(|(key, _)| key.eq_ignore_ascii_case(name));
                said.map_or(Arg::None, |(_, text)| told(text))
            };
            let made = match proxy.key.to_lowercase().as_str() {
                "animatedtexture" => Move::Frame(arg("animatedtextureframerate")),
                "texturescroll" => Move::Scroll { angle: arg("texturescrollangle"), rate: arg("texturescrollrate") },
                "sine" => Move::Sine {
                    offset: arg("timeoffset"),
                    period: arg("sineperiod"),
                    min: arg("sinemin"),
                    max: arg("sinemax"),
                },
                "linearramp" => Move::Ramp { rate: arg("rate"), first: arg("initialvalue") },
                "equals" => Move::Equals(arg("srcvar1")),
                "add" => Move::Add(arg("srcvar1"), arg("srcvar2")),
                "subtract" => Move::Subtract(arg("srcvar1"), arg("srcvar2")),
                "multiply" => Move::Multiply(arg("srcvar1"), arg("srcvar2")),
                "clamp" => Move::Clamp { of: arg("srcvar1"), min: arg("min"), max: arg("max") },
                _ => return None,
            };
            let result = args.iter().rfind(|(key, _)| key.eq_ignore_ascii_case("resultvar"));
            Some((made, result.map(|(_, name)| name.to_lowercase()).filter(|name| !name.is_empty())))
        });
        let params = material.params.0.iter().map(|(name, value)| (name.clone(), as_number(value)));
        let frame = match material.params.0.get("$frame") {
            Some(Value::Text(text)) => told(text),
            Some(Value::Number(n)) => Arg::Value(*n),
            _ => Arg::None,
        };
        Self { moves: moves.collect(), frame, params: params.collect(), values: Named::default() }
    }

    fn read(&self, arg: &Arg, or: f64) -> f64 {
        match arg {
            Arg::None => or,
            Arg::Value(value) => *value,
            Arg::Of(name) => self.values.get(name.as_str()).copied().flatten().unwrap_or(or),
        }
    }

    fn at(&mut self, time: f64) -> Moving {
        for (name, value) in &self.params {
            self.values.set(name.as_str(), *value);
        }
        let mut out = Moving { frame: self.read(&self.frame, 0.0), ..Moving::default() };
        for at in 0..self.moves.len() {
            let (made, result) = &self.moves[at];
            let read = |arg: &Arg, or: f64| self.read(arg, or);
            let value = match made {
                Move::Frame(rate) => {
                    out.frame = time * read(rate, 30.0);
                    continue;
                }
                Move::Scroll { angle, rate } => {
                    let (sin, cos) = (read(angle, 0.0) * PI / 180.0).sin_cos();
                    let far = time * read(rate, 1.0);
                    out.scroll = [cos * far, sin * far];
                    continue;
                }
                Move::Sine { offset, period, min, max } => {
                    let wave = ((time + read(offset, 0.0)) * PI * 2.0 / read(period, 1.0).max(0.001)).sin();
                    let min = read(min, 0.0);
                    (wave + 1.0) / 2.0 * (read(max, 1.0) - min) + min
                }
                Move::Ramp { rate, first } => time * read(rate, 1.0) + read(first, 0.0),
                Move::Equals(of) => read(of, 0.0),
                Move::Add(a, b) => read(a, 0.0) + read(b, 0.0),
                Move::Subtract(a, b) => read(a, 0.0) - read(b, 0.0),
                Move::Multiply(a, b) => read(a, 0.0) * read(b, 0.0),
                Move::Clamp { of, min, max } => read(of, 0.0).min(read(max, 1.0)).max(read(min, 0.0)),
            };
            if let Some(name) = result {
                let name = name.clone();
                self.values.set(name, Some(value).filter(|value| value.is_finite()));
            }
        }
        out.alpha = self.read(&Arg::Of("$alpha".to_owned()), 1.0);
        out
    }
}

fn as_number(of: &Value) -> Option<f64> {
    match of {
        Value::Number(n) => Some(*n),
        Value::Text(text) => value(text),
        _ => None,
    }
}

/// The camera, in the scene's space. It looks along its own -Z.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eye {
    pub at: V3,
    pub turn: Quat,
}

/// One renderer of one system.
#[derive(Clone, Debug)]
pub struct Layer {
    /// Its place among the simulation's systems, and the order it is drawn in.
    pub system: usize,
    /// The name of its material in the bundle.
    pub material: String,
    pub look: Look,
    pub moving: Moving,
    /// [`STRIDE`] numbers for each card, the farthest first, as [`update`](Self::update) left them.
    pub cards: Vec<f32>,
    /// None is a renderer that is not known, whose cards are drawn as sprites.
    shape: Option<Shape>,
    proxies: Proxies,
    sheet: Sheet,
    /// Width and height of the first texture.
    size: [f64; 2],
    pace: [Pace; 2],
    /// 1, 2 or 3 is a card that turns with a control point.
    orientation: i32,
    point: i32,
    sorted: bool,
    /// The least and most a trail is long, and how long it takes to be.
    length: [f64; 2],
    grows: f64,
    forward: f64,
    /// Of a rope: pieces between two particles, how much of the texture there is between them and how fast it moves.
    pieces: u32,
    texel: f64,
    scroll: f64,
    /// Metres, and how far before it starts to fade.
    far: f64,
    fades: f64,
}

/// What a card is when its shape has been worked out.
struct Card {
    middle: V3,
    right: V3,
    up: V3,
}

/// The camera's own ways.
struct Facing {
    at: V3,
    right: V3,
    up: V3,
    forward: V3,
}

/// Every layer of an effect, in the order they are drawn.
pub fn layers(bundle: &Bundle, sim: &Simulation) -> Vec<Layer> {
    let mut out = Vec::new();
    for (at, system) in sim.systems.iter().enumerate() {
        let Some(definition) = bundle.systems.get(system.name.as_str()) else { continue };
        let Some(name) = definition.material.as_deref() else { continue };
        let Some(material) = bundle.materials.get(name) else { continue };
        out.extend(definition.renderers.iter().map(|op| Layer::new(at, name, material, op, &definition.options)));
    }
    out
}

/// Where the cards of an effect sized by `scale` go: they are drawn at `scale * card + this`, so that it grows out of
/// its first point.
pub fn grown(sim: &Simulation, scale: f64) -> V3 {
    source_to_gl(sim.first_point().position) * (1.0 - scale)
}

impl Layer {
    fn new(system: usize, name: &str, material: &Material, op: &Operator, options: &Params) -> Self {
        let (o, shape) = (&op.params, Shape::of(&op.function));
        let look = Look::new(material, shape);
        let base = look.base.and_then(|name| material.textures.get(name));
        let rate = o.number("animation rate", 1.0);
        let pace = |rate: f64| {
            if o.yes("animation_fit_lifetime") {
                Pace::Life
            } else if o.yes("use animation rate as fps") {
                Pace::Frames(rate)
            } else {
                Pace::Rate(rate)
            }
        };
        Self {
            system,
            material: name.to_owned(),
            look,
            moving: Moving::default(),
            cards: Vec::new(),
            shape,
            proxies: Proxies::new(material),
            sheet: base.map(|texture| texture.sequences.clone()).unwrap_or_default(),
            size: base.map_or([1.0; 2], |Texture { width, height, .. }| [*width, *height]),
            pace: [pace(rate), pace(o.number("second sequence animation rate", rate))],
            orientation: o.index("orientation_type", 0),
            point: o.index("orientation control point", 0),
            sorted: options.number("sort particles", 1.0) != 0.0,
            length: [o.n("min length"), o.number("max length", 100.0)],
            grows: o.n("length fade in time"),
            forward: o.n("forward_angle") * PI / 180.0,
            pieces: (o.number("subdivision_count", 3.0) + 1.0).clamp(1.0, 16.0).ceil() as u32,
            texel: o.number("texel_size", 1.0),
            scroll: o.n("texture_scroll_rate"),
            far: material.params.number("$maxdistance", 100_000.0) * SOURCE_UNIT,
            fades: material.params.number("$farfadeinterval", 400.0) * SOURCE_UNIT,
        }
    }

    /// Writes the cards of what is alive, as `eye` sees them.
    pub fn update(&mut self, sim: &Simulation, eye: &Eye) {
        let Some(system) = sim.systems.get(self.system) else { return };
        self.moving = self.proxies.at(system.time);
        let mut cards = std::mem::take(&mut self.cards);
        cards.clear();
        let turn = |way: V3| eye.turn.turn(way);
        let facing = Facing { at: eye.at, right: turn(V3::X), up: turn(V3::Y), forward: turn(V3::Z * -1.0) };
        if self.shape == Some(Shape::Rope) {
            let mut order: Vec<&Particle> = system.particles.iter().collect();
            order.sort_by_key(|p| p.id);
            self.rope(&order, system.time, &facing, &mut cards);
        } else {
            let from = gl_to_source(eye.at);
            let far = |p: &Particle| if self.sorted { (p.position - from).dot(p.position - from) } else { 0.0 };
            let mut order: Vec<(f64, &Particle)> = system.particles.iter().map(|p| (far(p), p)).collect();
            order.sort_by(|(a, _), (b, _)| b.total_cmp(a));
            for (_, p) in order {
                let card = self.card(p, sim, &facing);
                self.write(p, &card, &facing, None, &mut cards);
            }
        }
        self.cards = cards;
    }

    fn card(&self, p: &Particle, sim: &Simulation, eye: &Facing) -> Card {
        let middle = source_to_gl(p.position);
        let radius = p.radius.max(0.0) * SOURCE_UNIT;
        if self.shape == Some(Shape::Trail) {
            let [least, most] = self.length;
            let length = (p.velocity.length() * p.trail).min(most).max(least);
            let grown = if self.grows != 0.0 { (p.age / self.grows).min(1.0) } else { 1.0 };
            let half = length * SOURCE_UNIT * 0.5 * grown;
            let way = to_gl(p.velocity).normal();
            let right = way.cross(eye.forward).normal() * radius;
            return Card { middle: middle + way * -half, right, up: way * half };
        }
        let (mut right, mut up) = (eye.right, eye.up);
        if (1..=3).contains(&self.orientation) {
            let point = sim.point_of(self.system, self.point).rotation;
            (right, up) = (to_gl(point.turn(V3::X)), to_gl(point.turn(V3::Y)));
            if self.orientation == 1 {
                up = V3::Y;
                right = up.cross(eye.forward).normal();
            }
        }
        let along = || p.velocity.z.atan2(p.velocity.y) + self.forward;
        let roll = p.roll + if self.shape == Some(Shape::Turned) { along() } else { 0.0 };
        let (sin, cos) = roll.sin_cos();
        let turned = right * cos + up * sin;
        let up = up * cos + right * -sin;
        let rect = self.shown(p, 0).first;
        let width = (rect[2] - rect[0]).abs() * self.size[0];
        let height = (rect[3] - rect[1]).abs() * self.size[1];
        let wide = radius * (width / height.max(0.01)).max(0.01);
        let over = if p.yaw.cos() < 0.0 { -1.0 } else { 1.0 };
        Card { middle, right: turned * wide * over, up: up * radius }
    }

    fn shown(&self, p: &Particle, channel: usize) -> super::sheet::Shown {
        let number = if channel == 0 { p.sequence } else { p.sequence2 };
        sample(self.sheet.sequence(number), p.age, p.life, self.pace[channel], channel)
    }

    /// `rect` takes the place of the first sequence's.
    fn write(&self, p: &Particle, card: &Card, eye: &Facing, rect: Option<UvRect>, into: &mut Vec<f32>) {
        let (one, two) = (self.shown(p, 0), self.shown(p, 1));
        let part = |v: f64| v.clamp(0.0, 1.0);
        let left = self.far - card.middle.distance(eye.at);
        let alpha = part(p.alpha * p.alpha2) * part(left / self.fades.max(0.001));
        let mut add = |all: &[f64]| into.extend(all.iter().map(|v| *v as f32));
        for way in [card.middle, card.right, card.up, p.color] {
            add(&way.array());
        }
        add(&[alpha]);
        for uv in [rect.unwrap_or(one.first), rect.unwrap_or(one.second), two.first, two.second] {
            add(&uv);
        }
        add(&[one.blend, two.blend]);
    }

    fn rope(&self, order: &[&Particle], time: f64, eye: &Facing, into: &mut Vec<f32>) {
        let pieces = f64::from(self.pieces);
        for (at, pair) in order.windows(2).enumerate() {
            let (before, after) = (order[at.saturating_sub(1)], order[(at + 2).min(order.len() - 1)]);
            let through = [before, pair[0], pair[1], after].map(|p| p.position);
            // Pieces are cut in the game's space, where particles at one place are exactly that.
            let place = |part: f64| source_to_gl(curve(&through, part));
            for piece in 0..self.pieces {
                let part = f64::from(piece) / pieces;
                let from = place(part);
                let up = (place(f64::from(piece + 1) / pieces) - from) * 0.5;
                let right = up.cross(eye.forward).normal() * (pair[0].radius * SOURCE_UNIT);
                let card = Card { middle: from + up, right, up };
                let start = (at as f64 + part) * self.texel + time * self.scroll;
                let rect = [0.0, start, 1.0, start + self.texel / pieces];
                self.write(pair[0], &card, eye, Some(rect), into);
            }
        }
    }
}

/// From the second of four places to the third, on a line that goes through all of them.
fn curve([a, b, c, d]: &[V3; 4], t: f64) -> V3 {
    let (t2, t3) = (t * t, t * t * t);
    *a * ((-t3 + 2.0 * t2 - t) * 0.5)
        + *b * ((3.0 * t3 - 5.0 * t2 + 2.0) * 0.5)
        + *c * ((-3.0 * t3 + 4.0 * t2 + t) * 0.5)
        + *d * ((t3 - t2) * 0.5)
}
