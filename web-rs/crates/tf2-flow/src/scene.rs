//! A screen's files as a scene, its buttons as targets, and the lines and boxes that the game's code paints itself.

use serde::Serialize;
use tf2_hud::js::{round, trim};
use tf2_hud::kv::Node;
use tf2_hud::layout::Rect;
use tf2_hud::props::Props;
use tf2_hud::scene::{self, Across, Context, Down, Face, Op, OutlineOp, Panel, RectOp, Scene, TextOp};
use tf2_hud::scheme::Rgba;
use tf2_hud::tables::{Class, Team};

use crate::common::{Common, Fill, at, rect};
use crate::flow;
use crate::rank::Show;

pub const TAN_LIGHT: Rgba = Rgba { r: 235.0, g: 226.0, b: 202.0, a: 255.0 };

/// What the page answers itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Request {
    Quit,
    Resume,
    Disconnect,
    Continue,
    Back,
    /// Something that this game does not have.
    Unavailable,
}

/// What a press does.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Flow(flow::Action),
    Request(Request),
    /// Of a menu's file: for `menus::View::step`, `main_menu`, or the page.
    Command(String),
}

/// A button, for the page's own over the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The panel's in the scene.
    pub id: String,
    /// The file and block it is written in.
    pub file: String,
    pub name: String,
    pub rect: Rect,
    /// Its words. Empty for a picture without a name.
    pub label: String,
    pub action: Action,
    /// Of a box to tick.
    pub checked: Option<bool>,
    /// Of what folds a part of the screen open.
    pub expanded: Option<bool>,
    /// One of many alike, which a phone's list of buttons leaves out: a friend, a cell of the backpack.
    pub minor: bool,
}

impl Target {
    pub fn command(&self) -> &str {
        if let Action::Command(command) = &self.action { command } else { "" }
    }
}

/// A list that the wheel moves, in units of the files.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Scroll {
    pub at: f64,
    pub max: f64,
}

#[derive(Clone, Debug)]
pub struct Made {
    pub scene: Scene,
    pub targets: Vec<Target>,
    /// What panels with a model show, over what the file says, by their names in small letters.
    pub shows: Vec<(&'static str, Show)>,
    pub scroll: Option<Scroll>,
}

impl Made {
    pub fn new(scene: Scene, targets: Vec<Target>) -> Self {
        Self { scene, targets, shows: Vec::new(), scroll: None }
    }
}

/// Sets something on one panel by its whole path, before what is set by name.
pub type SetAt<'a> = &'a dyn Fn(&str, &[String]) -> Option<Props>;

pub fn build(common: &Common, files: &[&str], fill: &Fill, set_at: Option<SetAt>) -> Scene {
    // What is set lives as long as this, and the HUD's files longer: for a `Context` both have to be the same.
    let read = |path: &str| (common.read)(path);
    let common = &common.over(&read);
    let gate = |file: &str, name: &str| fill.gate.get(&at(file, name)).copied();
    let progress = |file: &str, name: &str| fill.progress.get(&at(file, name)).copied();
    let embeds = |file: &str, name: &str| fill.embeds.get(&at(file, name)).cloned().unwrap_or_default();
    let set = |file: &str, path: &[String]| {
        if let Some(own) = set_at.and_then(|set_at| set_at(file, path)) {
            return Some(own);
        }
        let by_path = if path.len() > 2 { fill.set.get(&at(file, &path[1..].join("/"))) } else { None };
        by_path.or_else(|| fill.set.get(&at(file, path.last()?))).cloned()
    };
    let ctx = Context {
        vars: &fill.vars,
        progress_for: Some(&progress),
        gate: Some(&gate),
        set: Some(&set),
        conditions: &fill.conditions,
        embeds: Some(&embeds),
        armed: common.hover,
        ..context(common)
    };
    scene::build(&ctx, files)
}

/// Without a match somebody still has to stand for the pictures of a class and a team.
pub fn context<'a>(common: &Common<'a>) -> Context<'a> {
    Context {
        env: common.env,
        minmode: common.minmode,
        strings: Some(common.strings),
        player: Some((Class::Scout, Team::Red)),
        measure: common.measure,
        ..Context::new(common.read, common.scheme, common.screen)
    }
}

/// The last of a panel's keys.
pub fn key_of(panel: &Panel) -> &str {
    panel.key_path.last().map_or("", String::as_str)
}
/// The panel of the file itself that it is, or is in.
pub fn owner_of(panel: &Panel) -> &str {
    panel.key_path.get(1).map_or("", String::as_str)
}
pub fn is(name: &str, other: &str) -> bool {
    tf2_hud::js::same(name, other)
}
/// The panel of that name that is seen.
pub fn seen<'s>(scene: &'s Scene, name: &str) -> Option<&'s Panel> {
    scene.nodes.iter().find(|panel| panel.shown && is(&panel.name, name))
}

/// What of a panel is on the screen, and in all that it is in.
fn visible(panel: &Panel, screen: Rect) -> Rect {
    let within = |a: Rect, b: Rect| {
        let (x, y) = (a.x.max(b.x), a.y.max(b.y));
        rect(x, y, (a.x + a.w).min(b.x + b.w) - x, (a.y + a.h).min(b.y + b.h) - y)
    };
    panel.clip.into_iter().fold(within(panel.rect, screen), within)
}

/// A button's own words, without the `&` before the letter that presses it.
fn label_of(panel: &Panel) -> String {
    let text = panel.ops.iter().find_map(|op| if let Op::Text(op) = op { Some(op.text.as_str()) } else { None });
    let text = text.unwrap_or_default();
    let mark = text.match_indices('&').find(|(at, _)| text[at + 1..].starts_with(char::is_alphabetic));
    match mark {
        Some((at, _)) => trim(&[&text[..at], &text[at + 1..]].concat()).to_owned(),
        None => trim(text).to_owned(),
    }
}

/// The buttons that do something, in the order they are drawn. `action` gets a command in small letters.
pub fn targets(common: &Common, scene: &Scene, action: impl Fn(&Panel, &str) -> Option<Action>) -> Vec<Target> {
    let screen = rect(0.0, 0.0, common.screen.w, common.screen.h);
    let target = |panel: &Panel| {
        let command = panel.command.as_deref().filter(|command| panel.shown && !command.is_empty())?;
        let rect = visible(panel, screen);
        if rect.w < 2.0 || rect.h < 2.0 {
            return None;
        }
        Some(Target {
            action: action(panel, &trim(command).to_lowercase())?,
            id: panel.id.clone(),
            file: panel.file.clone(),
            name: panel.key_path.last().unwrap_or(&panel.name).clone(),
            rect,
            label: label_of(panel),
            checked: None,
            expanded: None,
            minor: false,
        })
    };
    scene.nodes.iter().filter_map(target).collect()
}

pub fn commands(common: &Common, scene: &Scene) -> Vec<Target> {
    targets(common, scene, |_, command| Some(Action::Command(command.to_owned())))
}

/// The blocks of a file's first block.
pub fn blocks<'a>(top: Node<'a>, env: tf2_hud::cond::Env) -> impl Iterator<Item = Node<'a>> {
    top.live(env).filter(Node::is_block)
}

// What code paints.

pub fn fill_op(rect: Rect, fill: Rgba) -> Op {
    Op::Rect(RectOp { rect, fill, radius: 0.0 })
}

/// A line of words from the left of a panel, half way down it.
pub fn line_op(rect: Rect, text: String, color: Rgba, face: Face) -> TextOp {
    TextOp { rect, text, color, face, align: Across::Left, valign: Down::Middle, ..TextOp::default() }
}

/// A face of a scheme on a screen that high, or one that every device has.
pub fn face(scheme: &tf2_hud::scheme::Scheme, names: &[&str], high: f64, otherwise: (&str, f64, f64)) -> Face {
    match names.iter().find_map(|name| scheme.font(Some(name), high)) {
        Some((font, px)) => Face { font_name: font.name.clone(), px, weight: font.weight, ..Face::default() },
        None => {
            let (name, px, weight) = otherwise;
            Face { font_name: name.to_owned(), px, weight, ..Face::default() }
        }
    }
}

/// Words that a panel's code writes, from its upper left corner, in the panel's own font and colour or in others.
pub fn text_op(common: &Common, rect: Rect, words: &str, props: Option<&Props>, font: Option<&str>) -> TextOp {
    let own = |key: &str| props.and_then(|props| props.get(key));
    let scheme = common.scheme;
    let found = common.font(font.or(own("font")).unwrap_or("HudFontSmallest"));
    let mut face = Face { font_name: "Verdana".into(), px: 12.0 * common.scale(), weight: 400.0, ..Face::default() };
    if let Some((font, px)) = found {
        (face.font_name, face.px, face.weight) = (font.name.clone(), px, font.weight);
        (face.outline, face.dropshadow) = (font.outline, font.dropshadow);
    }
    let color = scheme.color(own("fgcolor_override").or(own("fgcolor"))).or_else(|| scheme.color(Some("TanLight")));
    let color = color.unwrap_or(TAN_LIGHT);
    TextOp { rect, text: words.to_owned(), color, face, align: Across::Left, valign: Down::Top, ..TextOp::default() }
}

fn tan_light(common: &Common) -> Rgba {
    common.scheme.color(Some("TanLight")).unwrap_or(TAN_LIGHT)
}

fn tick(common: &Common, box_: Rect) -> Op {
    let mut op = text_op(common, box_, "✓", None, None);
    op.color = tan_light(common);
    (op.align, op.valign) = (Across::Center, Down::Middle);
    (op.face.font_name, op.face.px, op.face.weight) = ("Verdana".into(), round(box_.h * 0.95), 700.0);
    Op::Text(op)
}

/// Ticks a check button that is drawn from its file.
pub fn tick_in(common: &Common, panel: &mut Panel) {
    let outline =
        panel.ops.iter().find_map(|op| if let Op::Outline(OutlineOp { rect, .. }) = op { Some(*rect) } else { None });
    if let Some(outline) = outline {
        panel.ops.push(tick(common, outline));
    }
}

/// A box to tick, at the left of `rect` and half way down it.
pub fn tick_box(common: &Common, place: Rect, on: bool) -> Vec<Op> {
    let size = round(place.h.min(place.w).min(11.0 * common.scale()));
    let edge = rect(place.x + round(size * 0.25), round(place.y + (place.h - size) / 2.0), size, size);
    let inside = rect(edge.x + 1.0, edge.y + 1.0, edge.w - 2.0, edge.h - 2.0);
    let mut out = vec![fill_op(edge, tan_light(common)), fill_op(inside, Rgba { r: 42.0, g: 39.0, b: 37.0, a: 255.0 })];
    if on {
        out.push(tick(common, edge));
    }
    out
}

/// The words that the code of a rich text puts into it, in place of what the file has there.
pub fn paragraph(common: &Common, scene: &mut Scene, file: &str, name: &str, words: &str) {
    let props = common.props(file, name);
    let words = words.replace("\\n", "\n");
    for panel in scene.nodes.iter_mut().filter(|panel| panel.shown && is(key_of(panel), name)) {
        let mut op = text_op(common, panel.rect, &words, props.as_ref(), None);
        op.wrap = true;
        panel.ops = vec![Op::Text(op)];
    }
}
