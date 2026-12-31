//! What a panel is by its class, and what is drawn of it by its settings.

use std::collections::HashSet;

use super::build::{ANGLE_KEY, Context, FILL_KEY, RING_KEY, TEXT_KEY};
use super::files::Block;
use super::model::{has_model, model};
use super::{Across, BorderOp, Down, DynamicOp, Face, ImageOp, Nine, Op, OutlineOp, RectOp, Sides, TextOp, Tile};
use crate::js::{Named, is_space, round, same, trim};
use crate::language::Tokens;
use crate::layout::Rect;
use crate::placeholders::placeholder;
use crate::props::{Props, Reading};
use crate::scheme::{Layer, Rgba};
use crate::tables::{Class, Team};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Label,
    Image,
    Button,
    Progress,
    Check,
    Radio,
    Input,
    /// Filled by the game: a model, a list, a page.
    Dynamic,
    Panel,
}

pub fn control_of(name: &str) -> Control {
    let name = name.to_lowercase();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let one_of = |start| name.strip_prefix(start).is_some_and(|rest| rest.chars().all(word));
    match name.as_str() {
        "cavatarimagepanel"
        | "cmodelpanel"
        | "citemmodelpanel"
        | "cembeddeditemmodelpanel"
        | "cbasemodelpanel"
        | "cmodelimagepanel"
        | "ctfplayermodelpanel"
        | "html"
        | "sectionedlistpanel"
        | "cexrichtext"
        | "richtext"
        | "cnavigationpanel"
        | "cctfstaticbadgepanel"
        | "ctfstaticbadgepanel"
        | "scrollbar"
        | "menu"
        | "listpanel" => Control::Dynamic,
        _ if one_of("cstorepreview") || one_of("cquest") => Control::Dynamic,
        "checkbutton" => Control::Check,
        "radiobutton" => Control::Radio,
        "textentry" | "combobox" => Control::Input,
        _ if name.contains("progressbar") => Control::Progress,
        _ if name.contains("button") => Control::Button,
        _ if name.ends_with("label") => Control::Label,
        "imagepanel" | "ctfimagepanel" | "ciconpanel" | "scalableimagepanel" | "ctfarrowpanel" | "ctfclassimage"
        | "cschinticon" => Control::Image,
        _ => Control::Panel,
    }
}

/// Keys whose value is read by people, so that a `#Token` in it means something.
pub const TEXT_KEYS: [&str; 13] = [
    "labeltext",
    "text",
    "title",
    "subtitle",
    "header",
    "description",
    "tooltiptext",
    "tooltip",
    "explanation_title",
    "explanation_body",
    "trainingtitle",
    "label",
    "string",
];

// What its settings say.

/// A picture's path in the project, without its ending. It begins at `materials/vgui/`, as in `ImagePanel`.
pub fn image_path(raw: &str) -> String {
    let raw = raw.replace('\\', "/");
    let mut parts = vec!["materials", "vgui"];
    for part in raw.split('/') {
        match part {
            ".." => _ = parts.pop(),
            "" | "." => {}
            part => parts.push(part),
        }
    }
    let mut path = parts.join("/");
    if let Some((start, ending)) = path.rsplit_once('.')
        && ["vtf", "vmt", "png", "tga", "jpg"].iter().any(|known| ending.eq_ignore_ascii_case(known))
    {
        path.truncate(start.len());
    }
    path
}

/// A token nobody has words for, so that it can be read: `TF_IndividualUberCharges` is `Individual Uber Charges`.
pub fn humanize_token(token: &str) -> String {
    let start = ["TF_", "Hud_", "HUD_", "Tf_"].iter().find_map(|start| token.strip_prefix(start));
    let mut out = String::new();
    let mut last = ' ';
    for c in start.unwrap_or(token).chars() {
        match c {
            '_' if last == '_' => {}
            '_' => out.push(' '),
            c => {
                if last.is_ascii_lowercase() && c.is_ascii_uppercase() {
                    out.push(' ');
                }
                out.push(c);
            }
        }
        last = c;
    }
    trim(&out).to_owned()
}

/// A label's words: its `#Token` in the language, and what its `%variables%` stand for.
pub fn label_text(raw: &str, vars: &Named<String>, strings: Option<&Tokens>) -> String {
    let words = raw.strip_prefix('#').map(|token| {
        let known = strings.and_then(|strings| strings.get(&token.to_lowercase()));
        known.cloned().unwrap_or_else(|| humanize_token(token))
    });
    let text = words.as_deref().unwrap_or(raw);

    // `&3` is a 3 with a line under it, the key that presses the button. `&&` is one `&`.
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(&next) if c == '&' && !is_space(next) => {
                plain.push(next);
                chars.next();
            }
            _ => plain.push(c),
        }
    }

    let mut out = String::with_capacity(plain.len());
    let mut rest = plain.as_str();
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
        if end > 0 && rest[end..].starts_with('%') {
            let name = &rest[..end];
            match vars.get(&name.to_lowercase()) {
                Some(value) => out.push_str(value),
                None => out.push_str(&placeholder(name)),
            }
            rest = &rest[end + 1..];
        } else {
            out.push('%');
            out.push_str(&rest[..end]);
            rest = &rest[end..];
        }
    }
    out + rest
}

/// A button's settings while the pointer is on it. With `scheme`, one that names no colours for it has the scheme's.
pub fn armed(props: Props, scheme: bool) -> Props {
    let mut over = Vec::new();
    let filled = |value: Option<&str>| value.filter(|value| !value.is_empty()).map(str::to_owned);
    let otherwise = |name, is: bool| (scheme && is).then_some(name);
    let fg = props.get("armedfgcolor_override").or(otherwise("Button.ArmedTextColor", true));
    let painted = props.bool("paintbackground", true);
    let bg = props.get("armedbgcolor_override").or(otherwise("Button.ArmedBgColor", painted));
    if let Some(fg) = filled(fg) {
        over.extend([("defaultfgcolor_override", fg.clone()), ("fgcolor_override", fg)]);
    }
    if let Some(bg) = filled(bg) {
        over.extend([("defaultbgcolor_override", bg.clone()), ("bgcolor_override", bg)]);
    }
    over.extend(filled(props.get("border_armed")).map(|border| ("border_default", border)));
    if over.is_empty() {
        return props;
    }
    Props::from_pairs(over.iter().map(|(key, value)| (*key, value.as_str()))).over(props)
}

const WHITE: Rgba = Rgba { r: 255.0, g: 255.0, b: 255.0, a: 255.0 };
const CLEAR: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
/// What a box to tick or to write in is drawn with.
const BOX: Rgba = Rgba { r: 200.0, g: 187.0, b: 161.0, a: 255.0 };
/// How far a button's words are from its side when its file does not say (`Button::ApplySettings`).
const BUTTON_INSET: f64 = 6.0;

/// Half of what `Panel::GetCornerTextureSize` says: 8 of the file's units, and at least the picture's own 8 pixels.
fn corner_radius(scale: f64) -> f64 {
    ((8.0 * scale).trunc() / 2.0).trunc().max(8.0)
}

/// What is said of one panel, with what it is drawn from.
pub(super) struct Draw<'d, 'c> {
    pub ctx: &'d Context<'c>,
    pub props: &'d Props,
    pub vars: &'d Named<String>,
    pub rect: Rect,
    pub scale: f64,
    pub ops: Vec<Op>,
    pub images: &'d mut Images,
}

/// Every picture a scene names, once, in the order they came.
#[derive(Default)]
pub(super) struct Images {
    pub all: Vec<String>,
    had: HashSet<String>,
}

impl Images {
    fn add(&mut self, path: &str) {
        if !self.had.contains(path) {
            self.had.insert(path.to_owned());
            self.all.push(path.to_owned());
        }
    }
}

pub(super) fn is(control: &str, name: &str) -> bool {
    control.eq_ignore_ascii_case(name)
}

fn face(ctx: &Context, name: Option<&str>) -> Face {
    let Some((font, px)) = ctx.scheme.font(name, ctx.screen.h) else {
        let px = 12.0 * ctx.screen.scale();
        return Face { font_name: "Verdana".into(), px, weight: 400.0, ..Face::default() };
    };
    Face {
        font_name: font.name.clone(),
        px,
        weight: font.weight,
        italic: font.italic,
        underline: font.underline,
        outline: font.outline,
        dropshadow: font.dropshadow,
    }
}

/// The faces of a `CAutoFittingLabel`: `"0" "Font"`, or the older blocks with a `font` in each, which go first.
pub(super) fn fitting_faces(ctx: &Context, label: &Block) -> Option<Vec<Face>> {
    let list = label.blocks(ctx.env).into_iter().find(|child| same(child.node.key(), "fonts"))?.live(ctx.env);
    let blocks = list.iter().filter(|entry| entry.node.is_block()).map(|entry| {
        let inside = entry.live(ctx.env);
        inside.iter().find(|child| same(child.node.key(), "font")).and_then(|child| child.node.value())
    });
    let values = list.iter().filter(|entry| !entry.node.is_block()).map(|entry| entry.node.value());
    let faces: Vec<_> = blocks.chain(values).map(|name| face(ctx, name)).collect();
    (!faces.is_empty()).then_some(faces)
}

impl Draw<'_, '_> {
    fn color(&self, keys: &[&str]) -> Option<Rgba> {
        keys.iter().find_map(|key| self.ctx.scheme.color(self.props.get(key)))
    }
    fn scheme_color(&self, name: &str) -> Option<Rgba> {
        self.ctx.scheme.color(Some(name))
    }
    fn fill(&mut self, rect: Rect, fill: Rgba, radius: f64) {
        self.ops.push(Op::Rect(RectOp { rect, fill, radius }));
    }
    fn outline(&mut self, rect: Rect, color: Rgba) {
        self.ops.push(Op::Outline(OutlineOp { rect, color, dashed: false }));
    }
    fn image(&mut self, raw: &str, with: ImageOp) {
        let path = image_path(raw);
        self.images.add(&path);
        self.ops.push(Op::Image(Box::new(ImageOp { rect: self.rect, path, ..with })));
    }
    /// The picture a key names. Some panels have a colour under such a key, which is none.
    fn picture(&mut self, raw: Option<&str>, with: ImageOp) {
        if let Some(raw) = raw.filter(|raw| !raw.is_empty() && Rgba::read(raw).is_none()) {
            self.image(raw, with);
        }
    }
    /// What is written on it.
    fn label(&self) -> Option<&str> {
        self.props.get("labeltext").or(self.props.get("text")).filter(|text| !text.is_empty())
    }
    fn words(&self, raw: &str) -> String {
        label_text(raw, self.vars, self.ctx.strings)
    }

    fn text(&self, rect: Rect, text: &str, color: Rgba, button: bool) -> TextOp {
        let props = self.props;
        let align = props.get("textalignment").unwrap_or("west").to_lowercase();
        let grows = props.bool("use_proportional_insets", false);
        let center_wrap = props.bool("centerwrap", false);
        let inset_x = if props.has("textinsetx") {
            props.num("textinsetx", 0.0) * if grows { self.scale } else { 1.0 }
        } else if button {
            BUTTON_INSET * self.scale
        } else {
            0.0
        };
        let inset_y = props.num("textinsety", 0.0);
        TextOp {
            rect,
            text: if props.bool("allcaps", false) { text.to_uppercase() } else { text.to_owned() },
            color,
            face: face(self.ctx, props.get("font")),
            // A word it does not know, `left` say, is as good as none (`Label::ApplySettings`).
            align: match align.as_str() {
                at if at.contains("east") => Across::Right,
                "center" | "north" | "south" => Across::Center,
                _ => Across::Left,
            },
            valign: match align.as_str() {
                at if at.starts_with("north") => Down::Top,
                at if at.starts_with("south") => Down::Bottom,
                _ => Down::Middle,
            },
            wrap: center_wrap || props.bool("wrap", false),
            center_wrap,
            inset_x: inset_x.trunc(),
            inset_y: if grows { (inset_y * self.scale - 1e-6).ceil() } else { inset_y.trunc() },
            fit: None,
        }
    }

    pub fn all(mut self, kind: Control, control: &str, progress: f64, block: Option<&Block>) -> Vec<Op> {
        self.background(kind);
        match kind {
            Control::Image => self.image_panel(control),
            Control::Progress => self.bar(control, progress),
            Control::Button | Control::Label => self.button(kind == Control::Button),
            Control::Check | Control::Radio => self.tick(),
            Control::Input => self.input(control),
            Control::Dynamic => {
                let reading = Reading { env: self.ctx.env, minmode: self.ctx.minmode };
                let model = block
                    .filter(|_| has_model(control))
                    .and_then(|block| model(block, control, self.props, reading, self.ctx.conditions));
                let op = DynamicOp { rect: self.rect, label: control.to_owned(), model };
                self.ops.push(Op::Dynamic(Box::new(op)));
            }
            Control::Panel => {}
        }
        self.ops
    }

    fn background(&mut self, kind: Control) {
        let (ctx, props, rect, scale) = (self.ctx, self.props, self.rect, self.scale);
        let button = kind == Control::Button;
        let border = props.get("border_default").or(props.get("border")).or(button.then_some("ButtonBorder"));
        let border = ctx.scheme.border(border.filter(|name| !name.is_empty()));
        // The border says how the panel is filled, before the panel itself (`Panel::SetBorder`).
        let kind_of_fill = border.map_or_else(|| props.num("paintbackgroundtype", 0.0), |had| had.background_type);
        let radius = if kind_of_fill == 2.0 { corner_radius(scale) } else { 0.0 };

        let own = if button {
            self.color(&["defaultbgcolor_override", "bgcolor_override"]).or(self.scheme_color("Button.BgColor"))
        } else {
            self.color(&["bgcolor_override"])
        };
        // One without a colour of its own is filled when it asks for it.
        let bare = own.is_none() && matches!(kind, Control::Panel | Control::Input);
        let fill = if bare { self.scheme_color("Panel.BgColor") } else { own };
        if let Some(fill) = fill.filter(|fill| fill.a > 0.0 && props.bool("paintbackground", !bare)) {
            self.fill(rect, fill, radius);
        }

        let Some(border) = border.filter(|_| props.bool("paintborder", true)) else { return };
        let color = |name: &str| ctx.scheme.color(Some(name)).unwrap_or(CLEAR);
        if let Some(image) = &border.image {
            let nine = Nine { src: image.src_corner, draw: image.draw_corner.map(|corner| (corner * scale).trunc()) };
            let tint = image.color.as_deref().map(color);
            self.image(&image.name, ImageOp { nine: Some(nine), tint, ..ImageOp::default() });
        } else {
            let colors = |layers: &[Layer]| layers.iter().map(|layer| color(&layer.color)).collect();
            let colors = Sides {
                left: colors(&border.left),
                right: colors(&border.right),
                top: colors(&border.top),
                bottom: colors(&border.bottom),
            };
            self.ops.push(Op::Border(Box::new(BorderOp { rect, border: border.clone(), colors, scale })));
        }
    }

    fn image_panel(&mut self, control: &str) {
        let props = self.props;
        if let Some(fill) = self.color(&["fillcolor"]) {
            self.fill(self.rect, fill, 0.0);
        }
        // `CTFImagePanel` has a picture for each team, 2 is red and 3 is blue, and `CTFClassImage` one for the class.
        let team =
            self.ctx.player.and_then(|(_, team)| props.get(if team == Team::Red { "teambg_2" } else { "teambg_3" }));
        let class = self.ctx.player.filter(|_| is(control, "ctfclassimage")).map(|(class, team)| {
            let class = match class {
                Class::Demoman => "demo",
                Class::Engineer => "engi",
                class => class.word(),
            };
            ["../hud/class_", class, team.word()].concat()
        });
        // The game's code turns the compass, which is grey as long as no flag gives it a team.
        let compass = is(control, "ctfarrowpanel").then_some("../hud/objectives_flagpanel_compass_grey");
        let raw = class.as_deref().or(team).or(props.get("image")).or(props.get("icon")).or(compass);

        let num = |key| props.num(key, 0.0);
        let nine = (num("src_corner_height") > 0.0 && num("draw_corner_height") > 0.0).then(|| Nine {
            src: [num("src_corner_width"), num("src_corner_height")],
            draw: ["draw_corner_width", "draw_corner_height"].map(|key| (num(key) * self.scale).trunc()),
        });
        let scaled = props.bool("scaleimage", false) || is(control, "scalableimagepanel");
        let both = props.bool("tileimage", false);
        let tile = match (props.bool("tilehorizontally", both), props.bool("tilevertically", both)) {
            _ if scaled => None,
            (true, true) => Some(Tile::Both),
            (true, false) => Some(Tile::X),
            (false, true) => Some(Tile::Y),
            (false, false) => None,
        };
        let with = ImageOp {
            tint: self.color(&["drawcolor"]),
            native: !scaled && tile.is_none() && nine.is_none(),
            tile: tile.filter(|_| nine.is_none()),
            nine,
            rotate: [1_u8, 2, 3].into_iter().find(|turn| num("rotation") == f64::from(*turn)),
            angle: Some(num(ANGLE_KEY)).filter(|angle| *angle != 0.0),
            clip_y: props.has(FILL_KEY).then(|| props.num(FILL_KEY, 1.0).clamp(0.0, 1.0)),
            ..ImageOp::default()
        };
        self.picture(raw, with);
    }

    fn bar(&mut self, control: &str, progress: f64) {
        let props = self.props;
        if is(control, "ctfprogressbar") {
            // The clock's ring, which grows less, and has another colour for its last part.
            let left = props.num(RING_KEY, if props.has(RING_KEY) { 1.0 } else { progress }).clamp(0.0, 1.0);
            let late = 1.0 - left >= props.num("percent_warning", 0.75);
            let ring = "../hud/objectives_timepanel_progressbar";
            let tint = self.color(&["color_inactive"]);
            self.image(ring, ImageOp { tint, ..ImageOp::default() });
            let tint = self.color(&[if late { "color_warning" } else { "color_active" }]);
            self.image(ring, ImageOp { tint, pie: Some(left), ..ImageOp::default() });
            return;
        }
        self.picture(props.get("bg_image"), ImageOp::default());
        let full = progress.clamp(0.0, 1.0);
        match props.get("fg_image").filter(|image| !image.is_empty()) {
            Some(image) => self.image(image, ImageOp { clip_x: Some(full), ..ImageOp::default() }),
            None => {
                let color = self.color(&["fgcolor", "fgcolor_override"]).unwrap_or(WHITE);
                self.fill(Rect { w: self.rect.w * full, ..self.rect }, color, 0.0);
            }
        }
    }

    fn button(&mut self, button: bool) {
        let props = self.props;
        if button {
            self.picture(props.get("image").or(props.get("image_default")), ImageOp::default());
        }
        let Some(raw) = self.label() else { return };
        let color = self
            .color(&["defaultfgcolor_override", "fgcolor_override", "fgcolor"])
            .or_else(|| self.scheme_color("Button.TextColor").filter(|_| button))
            .or_else(|| self.scheme_color("Label.TextColor"))
            .unwrap_or(WHITE);
        self.ops.push(Op::Text(self.text(self.rect, &self.words(raw), color, button)));
    }

    /// A box to tick with its words. They are one label to the game, so the box moves with how the words stand.
    fn tick(&mut self) {
        let rect = self.rect;
        let (side, gap) = (rect.h.min(14.0 * self.scale), 4.0 * self.scale);
        let color = self.color(&["fgcolor_override", "fgcolor"]).unwrap_or(WHITE);
        let label = self.label().map(|raw| self.text(rect, &self.words(raw), color, false));
        let room = rect.w - side - gap;
        let shift = label.as_ref().map_or(0.0, |label| {
            let free = room - (self.ctx.measure)(&label.text, &label.face);
            match label.align {
                Across::Left => 0.0,
                Across::Center => (free / 2.0).max(0.0),
                Across::Right => free.max(0.0),
            }
        });
        let y = rect.y + (rect.h - side) / 2.0;
        self.outline(Rect { x: rect.x + shift, y, w: side, h: side }, BOX);
        if let Some(label) = label {
            let rect = Rect { x: rect.x + shift + side + gap, w: rect.w - shift - side - gap, ..rect };
            self.ops.push(Op::Text(TextOp { align: Across::Left, rect, ..label }));
        }
    }

    fn input(&mut self, control: &str) {
        let rect = self.rect;
        let Some(words) = self.props.get(TEXT_KEY) else {
            self.outline(rect, Rgba { a: 200.0, ..BOX });
            return;
        };
        // One line in the middle, 3 pixels from the side (`DRAW_OFFSET_X` of `TextEntry`).
        let color = self.color(&["fgcolor_override", "fgcolor"]).or_else(|| self.scheme_color("TextEntry.TextColor"));
        let color = color.unwrap_or(WHITE);
        let arrow = if is(control, "combobox") { round(rect.h * 0.8) } else { 0.0 };
        let line = |rect, text, align, inset_x| {
            Op::Text(TextOp {
                valign: Down::Middle,
                inset_x,
                inset_y: 0.0,
                align,
                ..self.text(rect, text, color, false)
            })
        };
        let mut ops = Vec::new();
        if !words.is_empty() {
            ops.push(line(Rect { w: rect.w - arrow, ..rect }, words, Across::Left, 3.0));
        }
        if arrow != 0.0 {
            let at = Rect { x: rect.x + rect.w - arrow, w: arrow, ..rect };
            ops.push(line(at, "\u{25be}", Across::Center, 0.0));
        }
        self.ops.extend(ops);
    }
}
