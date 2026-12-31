//! `clientscheme.res`: the colours, fonts and borders that panels name.

use serde::Serialize;

use crate::cond::Env;
use crate::js::{Named, number, parse_float, parse_int, round, same, words};
use crate::kv::{self, Doc, Node};
use crate::layout::{Align, Dim, scaled};

/// Each from 0 to 255.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Rgba {
    /// `"r g b"` or `"r g b a"`.
    pub fn read(text: &str) -> Option<Self> {
        let parts: Vec<_> =
            text.split(|c: char| c.is_whitespace() || c == '\u{feff}').filter(|p| !p.is_empty()).collect();
        if !(3..=4).contains(&parts.len()) {
            return None;
        }
        let mut all = [255.0; 4];
        for (to, part) in all.iter_mut().zip(parts) {
            // No exponent, no bare point.
            let digits = part.strip_prefix('-').unwrap_or(part);
            let (whole, after) = digits.split_once('.').unwrap_or((digits, "0"));
            if [whole, after].iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
                return None;
            }
            *to = round(part.parse::<f64>().ok()?).clamp(0.0, 255.0);
        }
        let [r, g, b, a] = all;
        Some(Self { r, g, b, a })
    }

    /// For a canvas, with `alpha` on top of its own.
    pub fn css(self, alpha: f64) -> String {
        format!("rgba({},{},{},{:.3})", self.r as u8, self.g as u8, self.b as u8, self.a / 255.0 * alpha)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Font {
    pub name: String,
    pub tall: f64,
    pub weight: f64,
    pub italic: bool,
    pub underline: bool,
    pub outline: bool,
    pub dropshadow: bool,
    pub antialias: bool,
    pub additive: bool,
    /// The heights of screen it is for, and then `tall` is in pixels. None grows with the screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yres: Option<[f64; 2]>,
}

impl Font {
    fn read(node: Node, env: Env) -> Option<Self> {
        let mut own: Named<&str> = Named::default();
        for child in node.live(env) {
            let key = child.key().to_lowercase();
            if let Some(value) = child.value().filter(|_| !own.has(&key)) {
                own.set(key, value);
            }
        }
        let text = |key| own.get(key).copied();
        let flag = |key| text(key).is_some_and(|value| value != "0");
        // Nothing and 0 both read as what is usual.
        let or = |n: Option<f64>, usual: f64| n.filter(|n| *n != 0.0).unwrap_or(usual);
        let yres = text("yres").map(words).filter(|parts| parts.len() >= 2);
        let yres: Option<Vec<f64>> = yres.and_then(|parts| parts.into_iter().map(number).collect());
        Some(Self {
            name: text("name").filter(|name| !name.is_empty())?.to_owned(),
            tall: or(text("tall").and_then(parse_float), 12.0),
            weight: or(text("weight").and_then(parse_int), 400.0),
            italic: flag("italic"),
            underline: flag("underline"),
            outline: flag("outline"),
            dropshadow: flag("dropshadow"),
            antialias: flag("antialias"),
            additive: flag("additive"),
            yres: yres.map(|all| [all[0], all[1]]),
        })
    }

    fn fits(&self, height: f64) -> bool {
        self.yres.is_none_or(|[from, to]| height >= from && height <= to)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Layer {
    pub color: String,
    pub offset: [f64; 2],
}

/// A picture cut in nine: its corners keep their size.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BorderImage {
    pub name: String,
    /// In the picture's own pixels.
    pub src_corner: [f64; 2],
    /// On the screen of 480 lines.
    pub draw_corner: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Border {
    pub inset: [f64; 4],
    /// How a panel with this border is filled. 2 is with round corners.
    pub background_type: f64,
    pub left: Vec<Layer>,
    pub right: Vec<Layer>,
    pub top: Vec<Layer>,
    pub bottom: Vec<Layer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<BorderImage>,
}

impl Border {
    fn read(node: Node) -> Self {
        let num = |key: &str| node.text(key).and_then(parse_float).unwrap_or(0.0);
        let mut inset = [0.0; 4];
        for (to, part) in inset.iter_mut().zip(words(node.text("inset").unwrap_or("0 0 0 0"))) {
            *to = parse_float(part).unwrap_or(0.0);
        }
        let side = |name: &str| {
            let mut layers: Vec<_> =
                node.child(name).into_iter().flat_map(Node::children).filter(Node::is_block).collect();
            kit::js::sort_by(&mut layers, by_number);
            let read = |layer: Node| {
                let offset = words(layer.text("offset").unwrap_or("0 0"));
                let at = |i: usize| offset.get(i).and_then(|part| number(part)).unwrap_or(0.0);
                Layer { color: layer.text("color").unwrap_or("Blank").to_owned(), offset: [at(0), at(1)] }
            };
            layers.into_iter().map(read).collect()
        };
        let scalable = node.text("bordertype").is_some_and(|kind| same(kind, "scalable_image"));
        let filled = |key: &str| node.text(key).filter(|text| !text.is_empty()).map(str::to_owned);
        Self {
            inset,
            background_type: num("backgroundtype"),
            left: side("Left"),
            right: side("Right"),
            top: side("Top"),
            bottom: side("Bottom"),
            image: filled("image").filter(|_| scalable).map(|name| BorderImage {
                name,
                src_corner: [num("src_corner_width"), num("src_corner_height")],
                draw_corner: [num("draw_corner_width"), num("draw_corner_height")],
                color: filled("color"),
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FontFile {
    pub file: String,
    /// What the scheme calls the face in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Names are in small letters; `color_names` and `font_names` have them as they are written.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scheme {
    pub colors: Named<String>,
    pub color_names: Named<String>,
    pub base: Named<String>,
    pub fonts: Named<Vec<Font>>,
    pub font_names: Named<String>,
    pub borders: Named<Border>,
    pub custom_font_files: Vec<FontFile>,
}

fn by_number(a: &Node, b: &Node) -> std::cmp::Ordering {
    let n = |node: &Node| parse_int(node.key()).unwrap_or(0.0);
    n(a).total_cmp(&n(b))
}

/// The scheme's own block, if the file has it.
fn root(doc: &Doc) -> Option<Node<'_>> {
    doc.roots().find(|node| same(node.key(), "scheme"))
}

impl Scheme {
    pub fn read(text: &str, env: Env) -> Self {
        let doc = Doc::read(text);
        let mut out = Self::default();
        let Some(root) = root(&doc).or_else(|| doc.roots().next()).filter(Node::is_block) else { return out };
        let section = |name: &str| root.child(name).into_iter();

        for color in section("Colors").flat_map(|node| node.live(env)) {
            let key = color.key().to_lowercase();
            if let Some(value) = color.value().filter(|_| !out.colors.has(&key)) {
                out.color_names.set(key.clone(), color.key().to_owned());
                out.colors.set(key, value.to_owned());
            }
        }
        for base in section("BaseSettings").flat_map(|node| node.live(env)) {
            let key = base.key().to_lowercase();
            if let Some(value) = base.value().filter(|_| !out.base.has(&key)) {
                out.base.set(key, value.to_owned());
            }
        }
        for font in section("Fonts").flat_map(|node| node.live(env)).filter(Node::is_block) {
            let mut faces: Vec<_> = font.live(env).filter(Node::is_block).collect();
            kit::js::sort_by(&mut faces, by_number);
            let faces: Vec<_> = faces.into_iter().filter_map(|face| Font::read(face, env)).collect();
            let key = font.key().to_lowercase();
            if !faces.is_empty() && !out.fonts.has(&key) {
                out.font_names.set(key.clone(), font.key().to_owned());
                out.fonts.set(key, faces);
            }
        }
        for border in section("Borders").flat_map(Node::children).filter(Node::is_block) {
            out.borders.set(border.key().to_lowercase(), Border::read(border));
        }
        let mut files: Vec<_> = section("CustomFontFiles").flat_map(Node::children).collect();
        kit::js::sort_by(&mut files, by_number);
        for file in files {
            let (path, name) = match file.value() {
                Some(path) => (Some(path), None),
                None => (file.text("font").filter(|path| !path.is_empty()), file.text("name")),
            };
            out.custom_font_files
                .extend(path.map(|path| FontFile { file: path.into(), name: name.map(str::to_owned) }));
        }
        out
    }

    fn named_color(&self, name: &str) -> Option<&String> {
        let key = crate::js::trim(name).to_lowercase();
        self.colors.get(&key).or_else(|| self.base.get(&key))
    }

    /// Numbers, or a name for them, or a name for a name.
    pub fn color(&self, value: Option<&str>) -> Option<Rgba> {
        let mut value = value?;
        for _ in 0..6 {
            if let Some(color) = Rgba::read(value) {
                return Some(color);
            }
            value = self.named_color(value).filter(|next| *next != value)?;
        }
        None
    }

    /// Where a colour's text leads: every name on the way, and what it is in the end.
    pub fn color_chain(&self, value: Option<&str>) -> Chain {
        let mut out = Chain { chain: Vec::new(), rgba: None, kind: ColorKind::Unknown };
        let Some(mut value) = value.map(crate::js::trim).filter(|value| !value.is_empty()) else { return out };
        let mut kind = ColorKind::Literal;
        for _ in 0..8 {
            out.chain.push(value.to_owned());
            if let Some(color) = Rgba::read(value) {
                return Chain { rgba: Some(color), kind, ..out };
            }
            let key = value.to_lowercase();
            let own = self.colors.get(&key);
            let Some(next) = own.or_else(|| self.base.get(&key)).filter(|next| *next != value) else { return out };
            if kind == ColorKind::Literal {
                kind = if own.is_some() { ColorKind::Scheme } else { ColorKind::Base };
            }
            value = next;
        }
        out
    }

    /// Every colour it names, by name.
    pub fn list_colors(&self, base: bool) -> Vec<SchemeColor> {
        let from = if base { &self.base } else { &self.colors };
        let mut out: Vec<_> = from
            .iter()
            .map(|(key, raw)| SchemeColor {
                name: self.color_names.get(key).filter(|_| !base).map_or(key, String::as_str).to_owned(),
                raw: raw.clone(),
                rgba: self.color_chain(Some(raw)).rgba,
                alias: Rgba::read(raw).is_none(),
            })
            .collect();
        kit::js::sort_by(&mut out, |a, b| crate::js::compare(&a.name, &b.name, false));
        out
    }

    /// The face a name has on a screen that high, and its size in pixels: the first that is for it.
    pub fn font(&self, name: Option<&str>, height: f64) -> Option<(&Font, f64)> {
        let faces = self.fonts.get(&name.unwrap_or("Default").to_lowercase()).or_else(|| self.fonts.get("default"))?;
        match faces.iter().find(|face| face.fits(height)) {
            Some(face) if face.yres.is_some() => Some((face, face.tall)),
            Some(face) => Some((face, (face.tall * (height / 480.0) + 1e-6).trunc().max(1.0))),
            None => faces.last().map(|face| (face, face.tall)),
        }
    }

    pub fn border(&self, name: Option<&str>) -> Option<&Border> {
        self.borders.get(&name?.to_lowercase())
    }

    /// Every face of a font, with the one that is used on a screen that high.
    pub fn describe_font(&self, name: &str, height: f64) -> Option<FontPreview> {
        let key = name.to_lowercase();
        let faces = self.fonts.get(&key)?;
        let used = faces.iter().position(|face| face.fits(height));
        let face = |(i, def): (usize, &Font)| {
            let proportional = def.yres.is_none();
            let px = if proportional { (def.tall * (height / 480.0)).max(1.0) } else { def.tall };
            FontFace { def: def.clone(), active: used == Some(i), proportional, px }
        };
        let name = self.font_names.get(&key).map_or(name, String::as_str).to_owned();
        Some(FontPreview { name, faces: faces.iter().enumerate().map(face).collect() })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorKind {
    /// Typed as numbers.
    Literal,
    Scheme,
    Base,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chain {
    pub chain: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rgba: Option<Rgba>,
    pub kind: ColorKind,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SchemeColor {
    pub name: String,
    pub raw: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rgba: Option<Rgba>,
    /// It is a name for another.
    pub alias: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FontFace {
    pub def: Font,
    pub active: bool,
    pub proportional: bool,
    pub px: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FontPreview {
    pub name: String,
    pub faces: Vec<FontFace>,
}

/// What a number of a panel means. The words are the caller's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meaning {
    /// What is left of the parent when the number is taken away.
    Fill,
    Size,
    /// Off the panel it is pinned to: how far that is, the file does not say.
    Pinned,
    FromEnd,
    FromCenter,
    FromStart,
}

/// What `raw` means, its number, and the pixels it comes to.
pub fn explain(size: bool, raw: Option<&str>, scale: f64, parent: f64, pinned: bool) -> (Meaning, f64, Option<f64>) {
    let dim = Dim::read(raw);
    let px = scaled(dim.value, scale);
    let (meaning, px) = match dim.align {
        _ if size && dim.fill => (Meaning::Fill, Some((parent - px).max(0.0))),
        _ if size => (Meaning::Size, Some(px)),
        _ if pinned => (Meaning::Pinned, None),
        Align::End => (Meaning::FromEnd, Some(parent - px)),
        Align::Center => (Meaning::FromCenter, Some((parent / 2.0).trunc() + px)),
        Align::Start => (Meaning::FromStart, Some(px)),
    };
    (meaning, dim.value, px)
}

// Edits of the file.

/// The key the file's own block has, for a path to begin with.
fn root_key(text: &str) -> Option<String> {
    root(&Doc::read(text)).map(|node| node.key().to_owned())
}

/// The path of a section, as the file writes it.
pub fn section_path(text: &str, section: &str) -> Option<[String; 2]> {
    let doc = Doc::read(text);
    let root = root(&doc)?;
    Some([root.key().to_owned(), root.child(section)?.key().to_owned()])
}

/// A colour's name as the file writes it.
pub fn color_name(text: &str, key: &str) -> String {
    let doc = Doc::read(text);
    let had = root(&doc).and_then(|root| root.child("Colors")?.child(key)).map(|node| node.key().to_owned());
    had.unwrap_or_else(|| key.to_owned())
}

pub fn set_color(text: &str, name: &str, value: &str) -> String {
    set_in(text, &["Colors", name], value)
}
pub fn set_base(text: &str, name: &str, value: &str) -> String {
    set_in(text, &["BaseSettings", name], value)
}
pub fn remove_color(text: &str, name: &str) -> String {
    remove_in(text, &["Colors", name])
}
/// `prop` is a key of a face: `name`, `tall`, `weight`, `antialias`, ….
pub fn set_font(text: &str, font: &str, face: usize, prop: &str, value: &str) -> String {
    set_in(text, &["Fonts", font, &face.to_string(), prop], value)
}
pub fn remove_font_prop(text: &str, font: &str, face: usize, prop: &str) -> String {
    remove_in(text, &["Fonts", font, &face.to_string(), prop])
}

fn set_in(text: &str, path: &[&str], value: &str) -> String {
    match root_key(text) {
        Some(root) => kv::set(text, &[&[root.as_str()], path].concat(), value, None),
        None => text.to_owned(),
    }
}
fn remove_in(text: &str, path: &[&str]) -> String {
    match root_key(text) {
        Some(root) => kv::remove(text, &[&[root.as_str()], path].concat(), None),
        None => text.to_owned(),
    }
}

pub fn face_count(text: &str, font: &str) -> usize {
    let doc = Doc::read(text);
    let font = root(&doc).and_then(|root| root.child("Fonts")?.child(font));
    font.map_or(0, |font| font.children().filter(Node::is_block).count())
}

/// A font with one face.
pub fn add_font(text: &str, font: &str, face: &str, tall: &str, weight: &str) -> String {
    let props = [("name", face), ("tall", tall), ("weight", weight), ("antialias", "1")];
    props.into_iter().fold(text.to_owned(), |text, (prop, value)| set_font(&text, font, 1, prop, value))
}

/// Tells the scheme of a font file the HUD brings, and of a font that uses the face in it.
pub fn register_font(text: &str, file: &str, font: &str, face: &str, tall: &str, weight: &str) -> String {
    let doc = Doc::read(text);
    let Some(root) = root(&doc) else { return doc.text };
    let files: Vec<_> = root.child("CustomFontFiles").into_iter().flat_map(Node::children).collect();
    let mut out = text.to_owned();
    if !files.iter().any(|had| had.value().is_some_and(|had| same(had, file))) {
        let last = files.iter().filter_map(|had| parse_int(had.key())).reduce(f64::max).unwrap_or(0.0);
        out = set_in(text, &["CustomFontFiles", &crate::js::show(last + 1.0)], file);
    }
    add_font(&out, font, face, tall, weight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cond::PC;

    const FILE: &str = r#"Scheme {
        Colors { TanDark "Tan" Tan "117 107 94 255" [$WIN32] Loop loop Bad "1 2" }
        BaseSettings { Label.Text TanDark }
        Fonts { Big { "2" { name "B" tall 9 yres "1 599" } "1" { name "A" tall "20" yres "600 9999" } } Flow { "1" { name F tall 14 } } }
        Borders { B { inset "1 2" Left { "2" { color X } "1" { color Tan offset "0 1" } } } I { bordertype scalable_image image p src_corner_width 8 } }
        CustomFontFiles { "2" { font "resource/b.ttf" name "Bee" } "1" "resource/a.ttf" }
    }"#;

    #[test]
    fn colours_lead_to_numbers() {
        let scheme = Scheme::read(FILE, PC);
        let tan = Rgba { r: 117.0, g: 107.0, b: 94.0, a: 255.0 };
        assert_eq!(scheme.color(Some(" label.text ")), Some(tan));
        assert_eq!([scheme.color(Some("Loop")), scheme.color(Some("Bad")), scheme.color(None)], [None; 3]);
        let chain = scheme.color_chain(Some("Label.Text"));
        assert_eq!((chain.chain.len(), chain.kind), (4, ColorKind::Base));
        assert_eq!(Rgba::read("-4 300 1.5").map(|c| c.css(0.5)).unwrap(), "rgba(0,255,2,0.500)");
        assert_eq!([Rgba::read("1 2 3 4 5"), Rgba::read("1e1 2 3")], [None; 2]);
    }

    #[test]
    fn fonts_and_borders() {
        let scheme = Scheme::read(FILE, PC);
        let font = |name, height| scheme.font(Some(name), height).map(|(font, px)| (font.name.as_str(), px));
        assert_eq!(
            [font("big", 1080.0), font("BIG", 480.0), font("Flow", 1080.0), font("none", 480.0)],
            [Some(("A", 20.0)), Some(("B", 9.0)), Some(("F", 31.0)), None]
        );
        let border = scheme.border(Some("B")).unwrap();
        assert_eq!((border.inset, border.left[0].color.as_str(), border.left.len()), ([1.0, 2.0, 0.0, 0.0], "Tan", 2));
        assert!(scheme.border(Some("i")).unwrap().image.is_some());
        assert_eq!(
            scheme.custom_font_files.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(),
            ["resource/a.ttf", "resource/b.ttf"]
        );
    }

    #[test]
    fn edits() {
        let text = register_font(FILE, "resource/c.ttf", "Mine", "Sea", "12", "400");
        let scheme = Scheme::read(&text, PC);
        assert_eq!(scheme.custom_font_files[2].file, "resource/c.ttf");
        assert_eq!(scheme.font(Some("mine"), 480.0).unwrap().0.name, "Sea");
        assert_eq!(register_font(&text, "RESOURCE/c.ttf", "Mine", "Sea", "12", "400"), text);
        assert_eq!(color_name(&set_color(&text, "tan", "1 2 3"), "TAN"), "Tan");
        assert_eq!((face_count(&text, "Big"), set_color("x", "a", "b")), (2, "x".into()));
    }
}
