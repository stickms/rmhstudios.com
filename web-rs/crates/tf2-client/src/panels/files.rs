//! What the panels read of a HUD's files beside what the scene is built from.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use tf2_hud::cond::Env;
use tf2_hud::js::{Named, number, show};
use tf2_hud::kv::Node;
use tf2_hud::layout::Rect;
use tf2_hud::props::{Props, Reading};
use tf2_hud::scene::{ImageOp, Op, base_closure, base_files, read_cached};
use tf2_hud::scheme::Rgba;

use crate::scene::Source;

pub const ICONS_FILE: &str = "scripts/mod_textures.txt";

/// `resource/ui/<name>.res`.
pub fn ui(name: &str) -> String {
    ["resource/ui/", name, ".res"].concat()
}

/// A file's name alone, in small letters and without its ending.
pub fn base(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or_default().to_lowercase();
    name.strip_suffix(".res").map(str::to_owned).unwrap_or(name)
}

fn reading(source: &Source) -> Reading {
    Reading { env: source.env, minmode: source.minmode }
}
fn named(node: Node, name: &str) -> bool {
    node.is_block() && node.key().to_lowercase() == name.to_lowercase()
}

/// The settings of a block by the names that lead to it, from the top block down.
pub fn at(source: &Source, file: &str, path: &[&str]) -> Option<Props> {
    let doc = read_cached((source.read)(file)?);
    let mut node = doc.block()?;
    for name in path {
        node = node.live(source.env).find(|child| named(*child, name))?;
    }
    Some(Props::of(node, reading(source)))
}

const DEEPEST: usize = 64;

/// The settings of the first block of a name, however deep.
pub fn block(source: &Source, file: &str, name: &str) -> Option<Props> {
    fn find<'a>(top: Node<'a>, env: Env, name: &str, deep: usize) -> Option<Node<'a>> {
        top.live(env).filter(Node::is_block).find_map(|child| {
            if named(child, name) {
                return Some(child);
            }
            if deep < DEEPEST { find(child, env, name, deep + 1) } else { None }
        })
    }
    let doc = read_cached((source.read)(file)?);
    let block = find(doc.block()?, source.env, name, 0)?;
    Some(Props::of(block, reading(source)))
}

/// The settings of a block right under the top one, of the file or else of one it is based on.
pub fn own(source: &Source, file: &str, name: &str) -> Option<Props> {
    let of = |file: &str| {
        let doc = read_cached((source.read)(file)?);
        let block = doc.block()?.children().find(|child| named(*child, name))?;
        Some(Props::of(block, reading(source)))
    };
    of(file).or_else(|| base_closure(&[file], source.read).iter().find_map(|file| of(file)))
}

/// The number and what is before it of a place such as `r174`: 174 from the right.
fn place(raw: &str) -> Option<(&str, f64)> {
    let text = tf2_hud::js::trim(raw);
    let (from, digits) = match text.as_bytes().first()? {
        b'r' | b'R' | b'c' | b'C' => text.split_at(1),
        _ => ("", text),
    };
    let bare = digits.strip_prefix('-').unwrap_or(digits);
    let (whole, rest) = bare.split_once('.').unwrap_or((bare, "0"));
    let are_digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !are_digits(whole) || !are_digits(rest) {
        return None;
    }
    Some((from, number(digits)?))
}

/// A place moved to the right, or down, in the units it is written in. One that makes no sense stays.
pub fn moved(raw: &str, by: f64) -> String {
    match place(raw).filter(|_| by != 0.0) {
        Some((from, n)) => [from, &show(if matches!(from, "r" | "R") { n - by } else { n + by })].concat(),
        None => raw.to_owned(),
    }
}

/// A part of a sheet of the HUD's own (`CHud::LoadHudTextures`).
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    /// The sheet's path in the project, without an ending.
    pub path: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub type Icons = HashMap<String, Icon>;

/// By their names in small letters. The kill feed's come in two kinds, dark (`d_`) and light (`dneg_`), for which
/// `TextureFileRefs` says under which key a sheet is and what is put before the name. Icons of a font are left out.
fn read_icons(text: String) -> Icons {
    const MOST: usize = 20_000;
    let mut out = Icons::new();
    let doc = read_cached(text.into());
    let Some(root) = doc.block() else { return out };
    let mut kinds = vec![("file".to_owned(), String::new())];
    match root.child("TextureFileRefs") {
        Some(refs) => kinds.extend(
            refs.children()
                .take(16)
                .map(|one| (one.key().to_lowercase(), one.text("prefix").unwrap_or_default().to_lowercase())),
        ),
        None => {
            kinds.extend([("dfile", "d_"), ("dnegfile", "dneg_")].map(|(key, start)| (key.into(), start.into())));
        }
    }
    let Some(data) = root.child("TextureData") else { return out };
    for one in data.children().filter(Node::is_block).take(MOST) {
        let n = |key: &str| one.text(key).and_then(number).filter(|n| !n.is_nan()).unwrap_or(0.0);
        let [x, y, w, h] = ["x", "y", "width", "height"].map(n);
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let name = one.key().to_lowercase();
        for (key, start) in &kinds {
            let Some(file) = one.text(key).filter(|file| !file.is_empty()) else { continue };
            let path = ["materials/", &file.replace('\\', "/").to_lowercase()].concat();
            out.entry([start, name.as_str()].concat()).or_insert(Icon { path, x, y, w, h });
        }
    }
    out
}

/// The last few that were read, by their texts.
type Kept<T> = RefCell<Vec<(String, Rc<T>)>>;

fn cached<T>(kept: &Kept<T>, most: usize, text: &str, read: impl FnOnce(String) -> T) -> Rc<T> {
    if let Some((_, had)) = kept.borrow().iter().find(|(had, _)| had == text) {
        return had.clone();
    }
    let made = Rc::new(read(text.to_owned()));
    let mut kept = kept.borrow_mut();
    if kept.len() >= most {
        kept.remove(0);
    }
    kept.push((text.to_owned(), made.clone()));
    made
}

pub fn icons(source: &Source) -> Rc<Icons> {
    thread_local!(static KEPT: Kept<Icons> = const { RefCell::new(Vec::new()) });
    match (source.read)(ICONS_FILE) {
        Some(text) => KEPT.with(|kept| cached(kept, 4, &text, read_icons)),
        None => Rc::default(),
    }
}

/// The kill feed's icon of a name, the light one if there is one (`CHudBaseDeathNotice::GetIcon`).
pub fn death_icon<'a>(icons: &'a Icons, name: &str, light: bool) -> Option<&'a Icon> {
    let of = |start: &str| icons.get(&[start, name].concat());
    let own = if light { of("dneg_") } else { None };
    own.or_else(|| of("d_")).or_else(|| of(""))
}

/// What a panel names of an icon (`CIconPanel`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marked {
    pub icon: Option<String>,
    pub color: Option<String>,
}

/// Every panel of a file that names an icon, by its own name in small letters. What the file says goes before what the
/// files say that it is based on.
pub fn icons_of(source: &Source, file: &str) -> Named<Marked> {
    fn walk(top: Node, reading: Reading, out: &mut Named<Marked>, deep: usize) {
        for child in top.live(reading.env).filter(Node::is_block) {
            let props = Props::of(child, reading);
            let text = |key| props.get(key).filter(|text| !text.is_empty());
            let (icon, color) = (text("icon").map(str::to_lowercase), text("iconcolor").map(str::to_owned));
            if icon.is_some() || color.is_some() {
                out.set(child.key().to_lowercase(), Marked { icon, color });
            }
            if deep < DEEPEST {
                walk(child, reading, out, deep + 1);
            }
        }
    }
    fn all(source: &Source, file: &str, deep: usize) -> Named<Marked> {
        let mut out = Named::default();
        let Some(text) = (source.read)(file) else { return out };
        let doc = read_cached(text);
        for root in doc.roots().filter(Node::is_block) {
            walk(root, reading(source), &mut out, 0);
        }
        // Few are based on others, and those not on many.
        const DEEP: usize = 4;
        const MOST: usize = 8;
        if deep < DEEP {
            for file in base_files(file, &doc).iter().take(MOST) {
                for (name, under) in all(source, file, deep + 1).iter() {
                    let own = out.get(name).cloned().unwrap_or_default();
                    let both = Marked {
                        icon: own.icon.or_else(|| under.icon.clone()),
                        color: own.color.or_else(|| under.color.clone()),
                    };
                    out.set(name, both);
                }
            }
        }
        out
    }
    all(source, file, 0)
}

/// The whole sheet, so that the icon is over `rect`. What draws it is clipped to that.
pub fn icon_op(icon: &Icon, rect: Rect, tint: Option<Rgba>) -> Op {
    let (across, down) = (rect.w / icon.w, rect.h / icon.h);
    // The sheets are powers of two.
    let sheet = |n: f64| {
        let mut size = 1.0;
        while size < n && size < 65536.0 {
            size *= 2.0;
        }
        size
    };
    Op::Image(Box::new(ImageOp {
        rect: Rect {
            x: rect.x - icon.x * across,
            y: rect.y - icon.y * down,
            w: sheet(icon.x + icon.w) * across,
            h: sheet(icon.y + icon.h) * down,
        },
        path: icon.path.clone(),
        tint,
        ..ImageOp::default()
    }))
}
