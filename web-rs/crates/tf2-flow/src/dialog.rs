//! A dialog of the engine (vgui's `Frame`): the loading box, achievements, commentary, the bug reporter. It is laid out
//! in pixels whatever the screen's height, in the engine's own scheme and not the HUD's, and has its title written by
//! `Frame::PaintBackground`.

use std::cell::RefCell;
use std::rc::Rc;

use tf2_hud::cond::Env;
use tf2_hud::js::{Named, number, round, same};
use tf2_hud::kv::Node;
use tf2_hud::layout::Screen;
use tf2_hud::props::Props;
use tf2_hud::scene::{self, Context, Op, Panel, Scene};
use tf2_hud::scheme::{Rgba, Scheme};

use crate::common::{Common, Keys, keys, num, props, rect};
use crate::scene::{context, face, is, line_op};

pub const SCHEME: &str = "resource/sourcescheme.res";
/// What Valve's is written over.
pub const SCHEME_BASE: &str = "resource/sourceschemebase.res";
/// The height that the fonts and places of these dialogs are for: one unit is a pixel.
pub const HIGH: f64 = 480.0;

const WHITE: Rgba = Rgba { r: 255.0, g: 255.0, b: 255.0, a: 255.0 };

type Texts = [Option<String>; 2];
thread_local! {
    /// The scheme last read, with the texts it is of: a loading bar draws its dialog again and again.
    static LAST: RefCell<Option<(Texts, Env, Rc<Scheme>)>> = const { RefCell::new(None) };
}

/// A HUD may bring its own, which goes over the base.
fn scheme(common: &Common) -> Rc<Scheme> {
    fn over<V>(base: &mut Named<V>, own: Named<V>) {
        for (name, value) in own.0 {
            base.set(name, value);
        }
    }
    let texts = [SCHEME_BASE, SCHEME].map(|file| (common.read)(file).map(std::borrow::Cow::into_owned));
    LAST.with_borrow_mut(|last| {
        if let Some((_, _, had)) = last.as_ref().filter(|(of, env, _)| *of == texts && *env == common.env) {
            return Rc::clone(had);
        }
        let read = |text: &Option<String>| text.as_ref().map(|text| Scheme::read(text, common.env)).unwrap_or_default();
        let [mut out, own] = [&texts[0], &texts[1]].map(read);
        over(&mut out.colors, own.colors);
        over(&mut out.color_names, own.color_names);
        over(&mut out.base, own.base);
        over(&mut out.fonts, own.fonts);
        over(&mut out.font_names, own.font_names);
        over(&mut out.borders, own.borders);
        out.custom_font_files = own.custom_font_files;
        let made = Rc::new(out);
        *last = Some((texts, common.env, Rc::clone(&made)));
        made
    })
}

/// What a dialog's code paints with.
pub(crate) struct Ink<'s> {
    pub scheme: &'s Scheme,
}

impl Ink<'_> {
    pub fn color(&self, name: &str) -> Rgba {
        self.scheme.color(Some(name)).unwrap_or(WHITE)
    }
}

pub(crate) struct Dialog<'a> {
    pub title: (&'a str, &'a str),
    /// Its corner on the screen, for its size. None is in the middle.
    pub place: Option<&'a dyn Fn(f64, f64) -> (f64, f64)>,
    /// What the code sets, by the panels' names in small letters.
    pub set: &'a [(&'a str, Keys<'a>)],
    /// What it paints over a panel: the parts of a bar, the rows of a list.
    pub extra: &'a dyn Fn(&Panel, &Ink) -> Vec<Op>,
}

/// None without its file.
pub(crate) fn build(common: &Common, file: &str, dialog: &Dialog) -> Option<Scene> {
    let read = |path: &str| (common.read)(path);
    let common = &common.over(&read);
    let doc = common.doc(file)?;
    let frame = doc.block()?.children().find(Node::is_block)?;
    let name = frame.key();
    let own = Props::of(frame, common.plain());
    let scheme = scheme(common);
    let (w, h) = (own.num("wide", 380.0), own.num("tall", 112.0));
    let screen = common.screen;
    let middle = || (round((screen.w - w) / 2.0), round((screen.h - h) / 2.0));
    let (x, y) = dialog.place.map_or_else(middle, |place| place(w, h));
    let around = props(&keys![
        "controlname": "EditablePanel", "xpos": num(x.max(0.0)), "ypos": num(y.max(0.0)), "border": "FrameBorder",
        "bgcolor_override": "Frame.BgColor", "title": "",
    ]);
    let set = |_: &str, path: &[String]| {
        let last = path.last()?;
        if same(last, name) {
            return Some(around.clone());
        }
        dialog.set.iter().find(|(name, _)| same(name, last)).map(|(_, keys)| props(keys))
    };
    let ctx = Context {
        scheme: &scheme,
        screen: Screen { w: screen.w, h: HIGH },
        set: Some(&set),
        armed: common.hover,
        ..context(common)
    };
    let mut scene = scene::build(&ctx, &[file]);
    let ink = Ink { scheme: &scheme };
    for panel in scene.nodes.iter_mut().filter(|panel| panel.shown) {
        let extra = (dialog.extra)(panel, &ink);
        panel.ops.extend(extra);
        if !is(&panel.name, name) {
            continue;
        }
        let of = |key: &str| scheme.base.get(key).map(String::as_str);
        let face = face(&scheme, &[of("frametitlebar.font").unwrap_or("DefaultLarge")], HIGH, ("Tahoma", 18.0, 400.0));
        let inset = of("frame.titletextinsetx").and_then(number).filter(|inset| *inset != 0.0).unwrap_or(28.0);
        let place = rect(panel.rect.x + inset, panel.rect.y + 9.0, w - 72.0, face.px);
        let title = common.text(dialog.title.0, dialog.title.1);
        let mut line = line_op(place, title, ink.color("FrameTitleBar.TextColor"), face);
        line.valign = scene::Down::Top;
        panel.ops.push(Op::Text(line));
    }
    Some(scene)
}
