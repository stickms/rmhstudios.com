//! What the game's code paints with no file of a panel: the kill feed, the chat, the numbered menus, what is over the
//! view. Where they are, and their fonts and colours, still come from the HUD (`scripts/hudlayout.res`, the schemes),
//! and they are painted with its panels on one canvas.

use tf2_hud::js::round;
use tf2_hud::layout::{Rect, Screen, place};
use tf2_hud::props::Props;
use tf2_hud::scene::{Across, Down, Face, HUD_LAYOUT_FILE, ImageOp, Op, Panel, Source as Place, TextOp};
use tf2_hud::scheme::{Rgba, Scheme};

use super::brush::{Layer, panels};
use super::files::{Icon, Icons, block};
use super::{Live, chat, feed, prints, view, weapons};

/// A line of a numbered menu: a token of the game's without its `#`, and the words for a HUD that lacks it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuLine {
    pub token: String,
    pub text: String,
}

/// The player's own crosshair.
#[derive(Clone, Debug, PartialEq)]
pub struct Cross {
    pub style: String,
    pub color: String,
    pub scale: f64,
}

/// What the page has open over the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    /// The scoreboard locks all else out (`LockRenderGroup`).
    pub scores: bool,
    pub chat: bool,
    /// The voice menus. Cancel is the last, on 0.
    pub menu: Option<Vec<MenuLine>>,
    pub cross: Option<Cross>,
    pub damage_numbers: bool,
}

/// When its parts last opened and closed, for how they fade.
#[derive(Clone, Debug)]
pub struct Times {
    pub chat_opened: f64,
    pub chat_closed: f64,
    pub menu_closed: f64,
    /// The one that is fading.
    pub last_menu: Option<Vec<MenuLine>>,
}

impl Default for Times {
    fn default() -> Self {
        const LONG_AGO: f64 = -1e9;
        Self { chat_opened: LONG_AGO, chat_closed: LONG_AGO, menu_closed: LONG_AGO, last_menu: None }
    }
}

impl Page {
    /// The page has something else open from `now` on.
    pub fn changed(&self, to: &Page, now: f64, times: &mut Times) {
        if self.chat != to.chat {
            if to.chat {
                times.chat_opened = now;
            } else {
                times.chat_closed = now;
            }
        }
        if self.menu.is_some() && to.menu.is_none() {
            times.menu_closed = now;
            times.last_menu.clone_from(&self.menu);
        }
    }
}

/// What the elements are made from, beside [`Live`].
#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub live: Live<'a>,
    pub page: &'a Page,
    pub times: &'a Times,
    /// `resource/chatscheme.res`.
    pub chat_scheme: &'a Scheme,
    pub icons: &'a Icons,
    /// How wide a text is, in pixels, as the painter sets it.
    pub width: &'a dyn Fn(&str, &Face) -> f64,
    /// The size of a picture, once it is there.
    pub images: &'a dyn Fn(&str) -> Option<(f64, f64)>,
}

/// One of them. It is built again only when its key is another.
pub struct Element<'a> {
    pub id: String,
    pub z: f64,
    /// It makes way for the buttons of a phone, as the files of panels do.
    pub clear: bool,
    pub key: String,
    pub build: Box<dyn Fn() -> Vec<Panel> + 'a>,
}

impl<'a> Element<'a> {
    pub fn new(id: impl Into<String>, z: f64, key: String, build: impl Fn() -> Vec<Panel> + 'a) -> Self {
        Self { id: id.into(), z, clear: false, key, build: Box::new(build) }
    }
    /// Pieces that are made already, over the whole screen.
    pub fn layers(live: &Live<'a>, id: String, z: f64, layers: Vec<Layer>) -> Self {
        let all = whole(live.screen);
        let host = Panel { z, ..node(&id, all, Vec::new()) };
        let made = panels(&host, layers, all);
        // To see that nothing has changed is as cheap as to say what would.
        let key = format!("{made:?}");
        Self { clear: true, ..Self::new(id, z, key, move || made.clone()) }
    }
}

pub fn whole(screen: Screen) -> Rect {
    Rect { x: 0.0, y: 0.0, w: screen.w, h: screen.h }
}

/// One painted piece. `rect` has to cover all of it, for that is what is painted again.
pub fn node(id: &str, rect: Rect, ops: Vec<Op>) -> Panel {
    let name = id.split('/').next().unwrap_or_default();
    Panel {
        id: id.to_owned(),
        file: HUD_LAYOUT_FILE.to_owned(),
        key_path: vec!["Resource/HudLayout.res".to_owned(), name.to_owned()],
        name: name.to_owned(),
        control: "HudElement".to_owned(),
        rect,
        z: 0.0,
        visible: true,
        shown: true,
        is_frame: false,
        alpha: None,
        parent_id: None,
        clip: None,
        source: Place::default(),
        command: None,
        ops,
    }
}

/// An element's block in `hudlayout.res`, or `usual` for a HUD that lacks it, and where that is on the screen.
pub fn layout_block(live: &Live, name: &str, usual: &[(&str, &str)]) -> (Props, Rect) {
    let own = block(live.source, HUD_LAYOUT_FILE, name);
    let props = own.unwrap_or_else(|| Props::from_pairs(usual.iter().copied()));
    let rect = place(&props, whole(live.screen), live.screen.scale(), None);
    (props, rect)
}

/// Text from a point on, as `DrawUnicodeString` does it. `width` is how wide it is.
pub fn text_at(x: f64, y: f64, width: f64, text: &str, face: &Face, color: Rgba) -> Op {
    Op::Text(TextOp {
        rect: Rect { x, y, w: width + 2.0, h: face.px.ceil() + 4.0 },
        text: text.to_owned(),
        color,
        face: face.clone(),
        align: Across::Left,
        valign: Down::Top,
        ..TextOp::default()
    })
}

pub fn picture_at(rect: Rect, path: impl Into<String>) -> ImageOp {
    ImageOp { rect, path: path.into(), ..ImageOp::default() }
}
pub fn image_op(op: ImageOp) -> Op {
    Op::Image(Box::new(op))
}

/// A share of an opacity in so many steps, so that a fade is not another picture each frame.
pub fn steps(share: f64, count: f64) -> f64 {
    round(share * count) / count
}

impl<'a> Env<'a> {
    /// Whole pixels, cut off (`YRES`).
    pub fn units(&self, n: f64) -> f64 {
        (n * self.live.screen.scale()).trunc()
    }
    pub fn face(&self, scheme: &Scheme, name: &str) -> Face {
        match scheme.font(Some(name), self.live.screen.h) {
            Some((font, px)) => Face {
                font_name: font.name.clone(),
                px,
                weight: font.weight,
                italic: font.italic,
                underline: font.underline,
                outline: font.outline,
                dropshadow: font.dropshadow,
            },
            None => Face { font_name: "Verdana".into(), px: 12.0, weight: 400.0, ..Face::default() },
        }
    }
    pub fn color(&self, raw: Option<&str>, otherwise: Rgba) -> Rgba {
        self.live.source.scheme.color(raw).unwrap_or(otherwise)
    }
    pub fn has(&self, path: &str) -> bool {
        (self.images)(path).is_some()
    }
    /// An icon over `rect`, once its sheet is there: that says how far the rest of it reaches.
    pub fn icon(&self, id: &str, icon: &Icon, rect: Rect) -> Option<Panel> {
        let (w, h) = (self.images)(&icon.path)?;
        let (across, down) = (rect.w / icon.w, rect.h / icon.h);
        let sheet =
            Rect { x: rect.x - icon.x * across, y: rect.y - icon.y * down, w: w * across, h: h * down };
        let ops = vec![image_op(picture_at(sheet, icon.path.clone()))];
        Some(Panel { clip: Some(rect), ..node(id, rect, ops) })
    }
    /// For a key: whether the sheet of an icon is there.
    pub fn ready(&self, icon: Option<&Icon>) -> &'static str {
        if icon.is_some_and(|icon| self.has(&icon.path)) { "+" } else { "-" }
    }
    /// What every key begins with.
    pub fn size(&self) -> String {
        format!("{}x{}", self.live.screen.w, self.live.screen.h)
    }
}

/// All of them, from below to above.
pub fn all<'a>(env: Env<'a>) -> Vec<Element<'a>> {
    let mut out = view::elements(env);
    out.extend(weapons::element(env));
    out.extend(chat::element(env));
    out.extend(feed::element(env));
    out.extend(prints::elements(env));
    out
}
