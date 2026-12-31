//! Scenes on a pen that writes down what is done with it (`compare/paint.ts`).

mod common;

use common::{compare, json};
use serde_json::{Value, json};
use tf2_hud::assets::fonts::Fonts;
use tf2_hud::layout::{Align, Rect, Screen};
use tf2_hud::scene::paint::{
    self, Axis, Blend, Got, Guide, Options, Overlay, Painter, Pen, Picture, handle_at, handles,
};
use tf2_hud::scene::{
    Across, BorderOp, Down, DynamicOp, Face, ImageOp, Nine, Op, OutlineOp, Panel, Point, RectOp, Scene, Sides, Source,
    TextOp, Tile, guess_width,
};
use tf2_hud::scheme::{Border, Layer, Rgba};

#[derive(Clone, Default)]
struct State {
    alpha: f64,
    font: String,
}

/// `pen()` of the comparison.
struct Notes {
    calls: Vec<Value>,
    state: State,
    saved: Vec<State>,
    size: (f64, f64),
}

impl Notes {
    fn new(w: f64, h: f64) -> Self {
        let state = State { alpha: 1.0, ..State::default() };
        Self { calls: Vec::new(), state, saved: Vec::new(), size: (w, h) }
    }
    fn say(&mut self, call: Value) {
        self.calls.push(call);
    }
}

fn wide(font: &str, text: &str) -> f64 {
    let h = font.chars().fold(0, |h, c| (h * 31 + u32::from(c)) % 9973);
    text.chars().fold(0.0, |w, c| w + f64::from((u32::from(c) * 7 + h) % 40) / 3.0)
}

impl Pen for Notes {
    type Image = Value;

    fn save(&mut self) {
        self.saved.push(self.state.clone());
        self.say(json!(["save"]));
    }
    fn restore(&mut self) {
        self.state = self.saved.pop().unwrap();
        self.say(json!(["restore"]));
    }
    fn translate(&mut self, x: f64, y: f64) {
        self.say(json!(["translate", x, y]));
    }
    fn rotate(&mut self, angle: f64) {
        self.say(json!(["rotate", angle]));
    }
    fn transform(&mut self, [a, b, c, d, e, f]: [f64; 6]) {
        self.say(json!(["transform", a, b, c, d, e, f]));
    }
    fn begin_path(&mut self) {
        self.say(json!(["beginPath"]));
    }
    fn close_path(&mut self) {
        self.say(json!(["closePath"]));
    }
    fn move_to(&mut self, x: f64, y: f64) {
        self.say(json!(["moveTo", x, y]));
    }
    fn line_to(&mut self, x: f64, y: f64) {
        self.say(json!(["lineTo", x, y]));
    }
    fn rect(&mut self, r: Rect) {
        self.say(json!(["rect", r.x, r.y, r.w, r.h]));
    }
    fn round_rect(&mut self, r: Rect, radius: f64) {
        self.say(json!(["roundRect", r.x, r.y, r.w, r.h, radius]));
    }
    fn arc(&mut self, x: f64, y: f64, radius: f64, from: f64, to: f64) {
        self.say(json!(["arc", x, y, radius, from, to]));
    }
    fn clip(&mut self) {
        self.say(json!(["clip"]));
    }
    fn fill(&mut self) {
        self.say(json!(["fill"]));
    }
    fn stroke(&mut self) {
        self.say(json!(["stroke"]));
    }
    fn fill_rect(&mut self, r: Rect) {
        self.say(json!(["fillRect", r.x, r.y, r.w, r.h]));
    }
    fn stroke_rect(&mut self, r: Rect) {
        self.say(json!(["strokeRect", r.x, r.y, r.w, r.h]));
    }
    fn fill_style(&mut self, css: &str) {
        self.say(json!(["fillStyle", css]));
    }
    fn stroke_style(&mut self, css: &str) {
        self.say(json!(["strokeStyle", css]));
    }
    fn fill_pattern(&mut self, image: &Value, tile: Tile, at: (f64, f64), by: (f64, f64)) -> bool {
        let repeat = match tile {
            Tile::Both => "repeat",
            Tile::X => "repeat-x",
            Tile::Y => "repeat-y",
        };
        self.say(json!(["fillStyle", { "image": image, "repeat": repeat, "at": [at.0, at.1, by.0, by.1] }]));
        true
    }
    fn line_width(&mut self, width: f64) {
        self.say(json!(["lineWidth", width]));
    }
    fn round_joins(&mut self) {
        self.say(json!(["lineJoin", "round"]));
    }
    fn line_dash(&mut self, dash: &[f64]) {
        self.say(json!(["setLineDash", dash]));
    }
    fn alpha(&self) -> f64 {
        self.state.alpha
    }
    fn set_alpha(&mut self, alpha: f64) {
        self.state.alpha = alpha;
        self.say(json!(["globalAlpha", alpha]));
    }
    fn blend(&mut self, blend: Blend) {
        let name = match blend {
            Blend::Add => "lighter",
            Blend::Multiply => "multiply",
            Blend::Keep => "destination-in",
        };
        self.say(json!(["globalCompositeOperation", name]));
    }
    fn smooth(&mut self, smooth: bool) {
        self.say(json!(["imageSmoothingEnabled", smooth]));
    }
    fn font(&mut self, css: &str) {
        self.state.font = css.to_owned();
        self.say(json!(["font", css]));
    }
    fn no_kerning(&mut self) {
        self.say(json!(["fontKerning", "none"]));
    }
    fn text_center(&mut self) {
        self.say(json!(["textAlign", "center"]));
    }
    fn text_middle(&mut self, middle: bool) {
        self.say(json!(["textBaseline", if middle { "middle" } else { "alphabetic" }]));
    }
    fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        self.say(json!(["fillText", text, x, y]));
    }
    fn stroke_text(&mut self, text: &str, x: f64, y: f64) {
        self.say(json!(["strokeText", text, x, y]));
    }
    fn measure(&mut self, text: &str) -> f64 {
        wide(&self.state.font, text)
    }
    fn image(&mut self, image: &Value, from: Option<Rect>, to: Rect) {
        let mut call = vec![json!("drawImage"), image.clone()];
        for r in from.into_iter().chain([to]) {
            call.extend([r.x, r.y, r.w, r.h].map(Value::from));
        }
        self.say(call.into());
    }
    fn sheet(&mut self, w: f64, h: f64) -> Option<Self> {
        Some(Self::new(w, h))
    }
    fn into_image(self) -> Value {
        json!({ "sheet": [self.size.0, self.size.1], "calls": self.calls })
    }
}

// The questions, back into a scene.

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn yes(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn word(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}
fn list<T>(v: &Value, of: impl Fn(&Value) -> T) -> Vec<T> {
    v.as_array().unwrap().iter().map(of).collect()
}
fn some<T>(v: &Value, of: impl Fn(&Value) -> T) -> Option<T> {
    (!v.is_null()).then(|| of(v))
}
fn pair(v: &Value) -> [f64; 2] {
    [num(&v[0]), num(&v[1])]
}
fn rect(v: &Value) -> Rect {
    Rect { x: num(&v["x"]), y: num(&v["y"]), w: num(&v["w"]), h: num(&v["h"]) }
}
fn rgba(v: &Value) -> Rgba {
    Rgba { r: num(&v["r"]), g: num(&v["g"]), b: num(&v["b"]), a: num(&v["a"]) }
}
fn point(v: &Value) -> Point {
    Point { x: num(&v["x"]), y: num(&v["y"]) }
}

fn face(v: &Value) -> Face {
    Face {
        font_name: word(&v["fontName"]),
        px: num(&v["px"]),
        weight: num(&v["weight"]),
        italic: yes(&v["italic"]),
        underline: yes(&v["underline"]),
        outline: yes(&v["outline"]),
        dropshadow: yes(&v["dropshadow"]),
    }
}

fn op(v: &Value) -> Op {
    let r = rect(&v["rect"]);
    match v["t"].as_str().unwrap() {
        "text" => Op::Text(TextOp {
            rect: r,
            text: word(&v["text"]),
            color: rgba(&v["color"]),
            face: face(v),
            align: match v["align"].as_str().unwrap() {
                "left" => Across::Left,
                "center" => Across::Center,
                _ => Across::Right,
            },
            valign: match v["valign"].as_str().unwrap() {
                "top" => Down::Top,
                "middle" => Down::Middle,
                _ => Down::Bottom,
            },
            wrap: yes(&v["wrap"]),
            center_wrap: yes(&v["centerWrap"]),
            inset_x: num(&v["insetX"]),
            inset_y: num(&v["insetY"]),
            fit: some(&v["fit"], |fit| list(fit, face)),
        }),
        "rect" => Op::Rect(RectOp { rect: r, fill: rgba(&v["fill"]), radius: num(&v["radius"]) }),
        "border" => {
            let layers = |side: &str| list(&v["offsets"][side], |at| Layer { color: String::new(), offset: pair(at) });
            let colors = |side: &str| list(&v["colors"][side], rgba);
            let [left, right, top, bottom] = ["left", "right", "top", "bottom"].map(layers);
            let border = Border { left, right, top, bottom, ..Border::default() };
            let [left, right, top, bottom] = ["left", "right", "top", "bottom"].map(colors);
            Op::Border(Box::new(BorderOp { rect: r, border, colors: Sides { left, right, top, bottom }, scale: 1.0 }))
        }
        "image" => Op::Image(Box::new(ImageOp {
            rect: r,
            path: word(&v["path"]),
            tint: some(&v["tint"], rgba),
            clip_x: v["clipX"].as_f64(),
            clip_y: v["clipY"].as_f64(),
            native: yes(&v["native"]),
            tile: v["tile"].as_str().map(|tile| match tile {
                "x" => Tile::X,
                "y" => Tile::Y,
                _ => Tile::Both,
            }),
            nine: some(&v["nine"], |nine| Nine { src: pair(&nine["src"]), draw: pair(&nine["draw"]) }),
            rotate: v["rotate"].as_u64().map(|n| n as u8),
            angle: v["angle"].as_f64(),
            pie: v["pie"].as_f64(),
            tail: some(&v["tail"], |tail| [0, 1, 2].map(|i| point(&tail[i]))),
            item: yes(&v["item"]),
        })),
        "dynamic" => Op::Dynamic(Box::new(DynamicOp { rect: r, label: word(&v["label"]), model: None })),
        _ => Op::Outline(OutlineOp { rect: r, color: rgba(&v["color"]), dashed: yes(&v["dashed"]) }),
    }
}

fn panel(v: &Value) -> Panel {
    Panel {
        id: word(&v["id"]),
        file: String::new(),
        key_path: Vec::new(),
        name: String::new(),
        control: String::new(),
        rect: rect(&v["rect"]),
        z: 0.0,
        visible: true,
        shown: yes(&v["shown"]),
        is_frame: false,
        alpha: v["alpha"].as_f64(),
        parent_id: None,
        clip: some(&v["clip"], rect),
        source: Source::default(),
        command: None,
        ops: list(&v["ops"], op),
    }
}

fn overlay(ask: &Value, nodes: &[Panel]) -> Vec<Value> {
    let at = |key: &str| ask[key].as_u64().map(|at| &nodes[at as usize]);
    let several = |key: &str| list(&ask[key], |at| &nodes[at.as_u64().unwrap() as usize]);
    let guide = at("guide").map(|panel| Guide {
        panel: panel.rect,
        parent: rect(&ask["parent"]),
        axis: match ask["axis"].as_str().unwrap() {
            "xpos" => Axis::Xpos,
            "ypos" => Axis::Ypos,
            "wide" => Axis::Wide,
            _ => Axis::Tall,
        },
        from: match ask["align"].as_str().unwrap() {
            "start" => Align::Start,
            "center" => Align::Center,
            _ => Align::End,
        },
    });
    let over = Overlay {
        guide,
        selected: at("selected"),
        also: several("also"),
        block: several("block"),
        marquee: some(&ask["marquee"], rect),
        hover: at("hover"),
        px: num(&ask["px"]),
    };
    let mut g = Notes::new(0.0, 0.0);
    paint::overlay(&mut g, &over);
    g.calls
}

#[test]
fn a_scene_is_painted_as_the_typescript_does() {
    compare("paint", |ask| {
        let scene = Scene { screen: Screen { w: 0.0, h: 0.0 }, nodes: list(&ask["nodes"], panel), images: Vec::new() };
        let images = |path: &str| match &ask["images"][path] {
            Value::Null => Got::Missing,
            Value::String(_) => Got::Loading,
            had => Got::Here(Picture {
                image: had["bitmap"]["id"].clone(),
                fine: (num(&had["bitmap"]["width"]), num(&had["bitmap"]["height"])),
                width: num(&had["width"]),
                height: num(&had["height"]),
                additive: yes(&had["additive"]),
                alpha: num(&had["alpha"]),
            }),
        };
        let options = &ask["options"];
        let skips = |panel: &Panel| {
            let at = scene.nodes.iter().position(|had| std::ptr::eq(had, panel)).unwrap();
            yes(&options["skips"][at])
        };
        let fonts = Fonts::default();
        let to = Options {
            images: &images,
            fonts: &fonts,
            bounds: yes(&options["showBounds"]),
            skip_dynamic: options["skips"].is_array().then_some(&skips as &dyn Fn(&Panel) -> bool),
            hide_missing: yes(&options["hideMissing"]),
        };
        let mut g = Notes::new(0.0, 0.0);
        let mut painter = Painter::default();
        painter.scene(&mut g, &scene, &to);
        // What was kept from the first time changes nothing in the second.
        let mut again = Notes::new(0.0, 0.0);
        painter.scene(&mut again, &scene, &to);
        assert_eq!(g.calls, again.calls);

        let mut swatch = Notes::new(0.0, 0.0);
        let mut ops = scene.nodes.iter().flat_map(|panel| &panel.ops);
        if let Some(border) = ops.find_map(|op| if let Op::Border(border) = op { Some(border) } else { None }) {
            paint::border(&mut swatch, border);
        }
        let parent = rect(&ask["over"]["parent"]);
        let name = |handle| format!("{handle:?}").to_lowercase();
        let hit = handle_at(parent, num(&ask["hit"][0]), num(&ask["hit"][1]), num(&ask["over"]["px"]));
        let (font, px) = (word(&ask["font"][0]), num(&ask["font"][1]));
        json!({
            "scene": g.calls,
            "overlay": overlay(&ask["over"], &scene.nodes),
            "hit": hit.map(name),
            "handles": handles(parent).map(|(handle, x, y)| json!([name(handle), x, y])),
            "swatch": swatch.calls,
            "guess": guess_width(ask["line"].as_str().unwrap(), &Face { px, ..Face::default() }),
            "css": fonts.css(&font, px, 0.0, false),
        })
    });
}

#[test]
fn a_line_is_as_wide_as_its_letters() {
    let (mut painter, fonts) = (Painter::<Value>::default(), Fonts::default());
    let mut g = Notes::new(0.0, 0.0);
    let face = Face { font_name: "TF2".into(), px: 20.0, weight: 400.0, ..Face::default() };
    let width = painter.line_width(&mut g, "ab ab", &face, &fonts);
    let css = fonts.css("TF2", 20.0, 400.0, false);
    let of = |c: &str| (wide(&css, c) + 0.5).floor();
    assert_eq!(width, 2.0 * of("a") + 2.0 * of("b") + of(" "));
    assert_eq!(painter.line_width(&mut g, "e\u{301}", &face, &fonts), wide(&css, "e\u{301}").ceil());
    assert_eq!(json(painter.line_width(&mut g, "", &face, &fonts)), json(0.0));
}
