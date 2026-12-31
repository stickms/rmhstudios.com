//! Windows Photo Viewer (`PhotosApp.tsx`): one picture of the sandbox, zoomed, panned and turned, the others of its
//! folder before and after it, and a slide show. The wheel, two fingers and the slider zoom; a drag pans.

use kit::{Html, Key, Picture};
use maud::html;
use serde::{Deserialize, Serialize, Serializer};

use super::paint::Stroke;
use super::paint::glyphs::{self, glyph};
use crate::engine::apps::AppId;
use crate::engine::os::params;
use crate::engine::vfs::{self, Kind, Node};
use crate::ui::app::{App, At, Ctx};
use crate::ui::desk::{Desk, is_image};
use crate::ui::dom;
use crate::ui::icons::icon;
use crate::ui::sfx::Sfx;
use crate::ui::titles::app_title;

const MIN_ZOOM: f64 = 0.05;
const MAX_ZOOM: f64 = 16.0;
const SLIDE_MS: f64 = 3000.0;
const MISSING: &str =
    "Windows Photo Viewer can’t display this picture because the file is missing, empty or might be damaged.";

fn clamp_zoom(zoom: f64) -> f64 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Slider position 0–100 to zoom 5%–1600% on a log scale, and back.
fn to_slider(zoom: f64) -> f64 {
    (zoom / MIN_ZOOM).ln() / (MAX_ZOOM / MIN_ZOOM).ln() * 100.0
}

fn from_slider(value: f64) -> f64 {
    MIN_ZOOM * (MAX_ZOOM / MIN_ZOOM).powf(value / 100.0)
}

/// The bytes a `data:` address holds.
fn approx_bytes(url: &str) -> usize {
    let (head, body) = url.split_once(',').unwrap_or(("", url));
    if head.contains(";base64") {
        return body.len() * 3 / 4;
    }
    // As long as `decodeURIComponent` would make it.
    let mut bytes = Vec::with_capacity(body.len());
    let mut rest = body.as_bytes();
    while let [first, after @ ..] = rest {
        let escaped = (*first == b'%')
            .then(|| after.get(..2).and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()))
            .flatten();
        match escaped {
            Some(byte) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            None => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).encode_utf16().count()
}

/// `"$size"` in the markup: the stage's width and height.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Size(pub [f64; 2]);

impl Serialize for Size {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str("$size")
    }
}

/// `"$pinch"` in the markup: 0 as it begins, then 1; and how far apart the fingers are against then.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Pinch(pub [f64; 2]);

impl Serialize for Pinch {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str("$pinch")
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Paint,
    AskDelete,
    Delete,
    Keep,
    Info,
    Sized(Size),
    Pan(Stroke),
    Pinch(Pinch),
    Wheel(String),
    ZoomIn,
    ZoomOut,
    Slide(String),
    Actual,
    Previous,
    Next,
    RotateLeft,
    RotateRight,
    Play,
    Stop,
    /// The slide show's next picture, if it is still that show.
    Advance(u32),
    #[serde(skip)]
    Loaded(String, Option<Picture>),
}

pub struct Photos {
    file: Option<String>,
    natural: Option<(u32, u32)>,
    broken: bool,
    stage: (f64, f64),
    /// None fits the window.
    zoom: Option<f64>,
    pan: (f64, f64),
    turned: i32,
    show: bool,
    shows: u32,
    info: bool,
    confirm: bool,
    /// Where a drag began, and the pan then.
    from: Option<((f64, f64), (f64, f64))>,
    /// The zoom as two fingers landed.
    pinched: Option<f64>,
}

impl App for Photos {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let mut photos = Self {
            file: None,
            natural: None,
            broken: false,
            stage: (0.0, 0.0),
            zoom: None,
            pan: (0.0, 0.0),
            turned: 0,
            show: false,
            shows: 0,
            info: false,
            confirm: false,
            from: None,
            pinched: None,
        };
        let file = ctx.param("file");
        photos.go_to(file, ctx);
        photos.retitle(ctx);
        photos
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        let valid = self.valid(ctx.desk);
        match msg {
            Msg::Paint => {
                if let Some(id) = self.file.as_deref().filter(|_| valid) {
                    let params = params(&[("file", id)]);
                    ctx.open(AppId::Paint, params);
                }
            }
            Msg::AskDelete => self.confirm = valid,
            Msg::Keep => self.confirm = false,
            Msg::Delete => self.delete(ctx),
            Msg::Info => self.info = !self.info,
            Msg::Sized(Size([w, h])) => self.stage = (w, h),
            Msg::Pinch(Pinch([phase, apart])) => {
                if phase == 0.0 {
                    self.pinched = valid.then(|| self.scale());
                } else if let Some(began) = self.pinched {
                    self.zoom = Some(clamp_zoom(began * apart));
                }
            }
            Msg::Pan(drag) => self.drag(&drag, valid),
            Msg::Wheel(by) => {
                let down: f64 = by.parse().unwrap_or(0.0);
                if valid && down != 0.0 {
                    self.zoom_by(if down < 0.0 { 1.15 } else { 1.0 / 1.15 });
                }
            }
            Msg::ZoomIn => self.zoom_by(1.25),
            Msg::ZoomOut => self.zoom_by(0.8),
            Msg::Slide(value) => {
                if let Ok(value) = value.parse::<f64>() {
                    let next = clamp_zoom(from_slider(value));
                    let k = next / self.scale();
                    self.pan = (self.pan.0 * k, self.pan.1 * k);
                    self.zoom = Some(next);
                }
            }
            Msg::Actual => {
                self.zoom = if self.actual() { None } else { Some(1.0) };
                self.pan = (0.0, 0.0);
            }
            Msg::Previous => self.step(-1, ctx),
            Msg::Next => self.step(1, ctx),
            Msg::RotateLeft => (self.turned, self.pan) = (self.turned - 90, (0.0, 0.0)),
            Msg::RotateRight => (self.turned, self.pan) = (self.turned + 90, (0.0, 0.0)),
            Msg::Play if valid => {
                self.show = true;
                self.shows += 1;
                ctx.later(SLIDE_MS, Msg::Advance(self.shows));
                ctx.focus(".ds-os-win--active .ds-photos-show");
            }
            Msg::Play => {}
            Msg::Stop => self.show = false,
            Msg::Advance(show) => {
                if self.show && show == self.shows {
                    self.step(1, ctx);
                    ctx.later(SLIDE_MS, Msg::Advance(show));
                }
            }
            Msg::Loaded(id, picture) => {
                if self.file.as_deref() == Some(id.as_str()) {
                    match picture {
                        Some(picture) => {
                            let or = |n: u32, other: u32| if n > 0 { n } else { other };
                            self.natural = Some((or(picture.natural.0, 400), or(picture.natural.1, 300)));
                        }
                        None => self.broken = true,
                    }
                }
            }
        }
        self.retitle(ctx);
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let desk = at.desk;
        let node = self.node(desk);
        let valid = self.valid(desk);
        if self.show
            && valid
            && let Some(node) = node
        {
            return html! {
                div class="ds-photos" {
                    div class="ds-photos-show" role="dialog" aria-modal="true" tabindex="-1"
                        aria-label=(t.s("photos-slideshow", "Play slide show")) {
                        div class="ds-photos-showstage" {
                            img data-key=(node.id) src=[node.content.as_deref()] alt=(node.name)
                                class="ds-photos-showimg" draggable="false";
                        }
                        button type="button" class="ds-btn7 ds-photos-exit" data-do=(at.act(Msg::Stop)) {
                            (t.s("photos-exit-slideshow", "Exit (Esc)"))
                        }
                    }
                }
            };
        }
        let scale = self.scale();
        let off = !valid;
        let few = self.siblings(desk).len() < 2;
        let delete = t.s("photos-delete", "Delete");
        let properties = t.s("photos-properties", "Properties");
        let control = |class: &str, msg: Msg, label: &str, inside: &'static str, size: u32, off: bool| {
            html! {
                button type="button" class=(class) aria-label=(label) title=(label) disabled[off] data-do=(at.act(msg)) {
                    (glyph(inside, size))
                }
            }
        };
        let tool = |msg: Msg, label: &str, inside: &'static str, off: bool| {
            html! {
                button type="button" class="ds-photos-tbtn" disabled[off] data-do=(at.act(msg)) {
                    (glyph(inside, 14))
                    (label)
                }
            }
        };
        let cbtn = "ds-photos-cbtn";
        let percent = (scale * 100.0).round().to_string();
        let actual = if self.actual() {
            (t.s("photos-fit", "Fit to window"), glyphs::MAXIMIZE_2)
        } else {
            (t.s("photos-actual-size", "Actual size"), glyphs::SCAN)
        };
        html! {
            div class="ds-photos" tabindex="-1" {
                div class="ds-photos-toolbar" role="toolbar" aria-label=(t.s("photos-toolbar", "Picture tools")) {
                    (tool(Msg::Paint, t.s("photos-open-paint", "Open in Paint"), glyphs::PAINTBRUSH, off))
                    (tool(Msg::AskDelete, delete, glyphs::TRASH_2, off))
                    button type="button" class=(if self.info { "ds-photos-tbtn is-on" } else { "ds-photos-tbtn" })
                        aria-pressed=(if self.info { "true" } else { "false" }) disabled[node.is_none()]
                        data-do=(at.act(Msg::Info)) {
                        (glyph(glyphs::INFO, 14))
                        (properties)
                    }
                }
                div class="ds-photos-body" {
                    div class=(if self.can_pan() { "ds-photos-stage is-pannable" } else { "ds-photos-stage" })
                        data-sized=(at.act(Msg::Sized(Size::default())))
                        data-drag=(at.act(Msg::Pan(Stroke::default())))
                        data-pinch=(at.act(Msg::Pinch(Pinch::default())))
                        data-wheel=(at.act(Msg::Wheel("$value".into())))
                        data-twice=[valid.then(|| at.act(Msg::Actual))] {
                        @if let Some(node) = node.filter(|_| valid && !self.broken) {
                            img data-key=(node.id) src=[node.content.as_deref()] alt=(node.name) draggable="false"
                                class=(if self.natural.is_some() {
                                    "ds-photos-img"
                                } else {
                                    "ds-photos-img is-loading"
                                })
                                style=[self.natural.map(|natural| self.style(natural))];
                        } @else {
                            div class="ds-photos-missing" role="status" {
                                (icon("photos", 48))
                                p { (t.s("photos-missing", MISSING)) }
                            }
                        }
                    }
                    @if let Some(node) = node.filter(|_| self.info) {
                        (self.properties(at, node, properties))
                    }
                }
                div class="ds-photos-bar" {
                    div class="ds-photos-zoom" {
                        (control(cbtn, Msg::ZoomOut, t.s("photos-zoom-out", "Zoom out"), glyphs::ZOOM_OUT, 16, off))
                        input type="range" class="ds-photos-slider" min="0" max="100" step="0.5"
                            value=(kit::js::short(to_slider(scale))) disabled[off]
                            aria-label=(t.s("photos-zoom", "Zoom")) aria-valuetext={ (percent) "%" }
                            data-input=(at.act(Msg::Slide("$value".into())));
                        (control(cbtn, Msg::ZoomIn, t.s("photos-zoom-in", "Zoom in"), glyphs::ZOOM_IN, 16, off))
                        span class="ds-photos-pct" aria-hidden="true" { (percent) "%" }
                    }
                    div class="ds-photos-nav" {
                        (control(cbtn, Msg::Actual, actual.0, actual.1, 16, off))
                        (control(cbtn, Msg::Previous, t.s("photos-previous", "Previous (Left Arrow)"),
                            glyphs::CHEVRON_LEFT, 18, few))
                        (control("ds-photos-play", Msg::Play, t.s("photos-slideshow", "Play slide show"),
                            glyphs::PLAY, 20, off))
                        (control(cbtn, Msg::Next, t.s("photos-next", "Next (Right Arrow)"), glyphs::CHEVRON_RIGHT, 18,
                            few))
                        (control(cbtn, Msg::RotateLeft, t.s("photos-rotate-left", "Rotate counterclockwise"),
                            glyphs::ROTATE_CCW, 16, off))
                        (control(cbtn, Msg::RotateRight, t.s("photos-rotate-right", "Rotate clockwise"),
                            glyphs::ROTATE_CW, 16, off))
                    }
                    div class="ds-photos-end" {
                        (control("ds-photos-cbtn ds-photos-cbtn--delete", Msg::AskDelete, delete, glyphs::TRASH_2, 16,
                            off))
                    }
                }
                @if let Some(node) = node.filter(|_| self.confirm) {
                    div class="ds-photos-modal" role="alertdialog" aria-modal="true"
                        aria-label=(t.s("photos-delete-file", "Delete File")) {
                        div class="ds-photos-dialog" {
                            div class="ds-photos-msg" {
                                (icon("recycle-full", 36))
                                p {
                                    (t.with("photos-confirm-delete",
                                        "Are you sure you want to move “{{name}}” to the Recycle Bin?",
                                        &[("name", &node.name)]))
                                }
                            }
                            div class="ds-photos-dialogbtns" {
                                button type="button" class="ds-btn7" data-do=(at.act(Msg::Delete)) {
                                    (t.s("photos-yes", "Yes"))
                                }
                                button type="button" class="ds-btn7" data-do=(at.act(Msg::Keep)) {
                                    (t.s("photos-no", "No"))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Arrows step, + and - zoom, Delete deletes, F11 starts and ends the slide show, Escape ends it.
    fn key(&self, key: &Key) -> Option<Msg> {
        if self.confirm {
            return None;
        }
        match key.key.as_str() {
            "Escape" if self.show => Some(Msg::Stop),
            "ArrowRight" => Some(Msg::Next),
            " " if self.show => Some(Msg::Next),
            "ArrowLeft" => Some(Msg::Previous),
            "+" | "=" if !self.show => Some(Msg::ZoomIn),
            "-" if !self.show => Some(Msg::ZoomOut),
            "Delete" if !self.show => Some(Msg::AskDelete),
            "F11" => Some(if self.show { Msg::Stop } else { Msg::Play }),
            _ => None,
        }
    }
}

impl Photos {
    fn node<'a>(&self, desk: &'a Desk) -> Option<&'a Node> {
        desk.os.vfs.get(self.file.as_deref()?)
    }

    fn valid(&self, desk: &Desk) -> bool {
        self.node(desk).is_some_and(|n| {
            n.kind == Kind::File && n.content.as_deref().is_some_and(|c| c.starts_with("data:image/"))
        })
    }

    /// The pictures of the same folder, in its order.
    fn siblings<'a>(&self, desk: &'a Desk) -> Vec<&'a Node> {
        let Some(parent) = self.node(desk).and_then(|n| n.parent.as_deref()) else { return Vec::new() };
        let mut all = vfs::children(&desk.os.vfs, parent);
        all.retain(|n| is_image(n) && n.content.as_deref().is_some_and(|c| !c.is_empty()));
        all
    }

    /// Another picture starts fitted, upright and centred.
    fn go_to(&mut self, file: Option<String>, ctx: &mut Ctx<Msg>) {
        self.file = file;
        (self.natural, self.broken, self.zoom, self.pan, self.turned) = (None, false, None, (0.0, 0.0), 0);
        if !self.valid(ctx.desk) {
            return;
        }
        let Some(node) = self.node(ctx.desk) else { return };
        let (id, content) = (node.id.clone(), node.content.clone().unwrap_or_default());
        ctx.picture(&content, 0, (0, 0), move |picture| Msg::Loaded(id, picture));
    }

    fn step(&mut self, by: isize, ctx: &mut Ctx<Msg>) {
        let all = self.siblings(ctx.desk);
        let Some(here) = all.iter().position(|n| Some(n.id.as_str()) == self.file.as_deref()) else { return };
        if all.len() < 2 {
            return;
        }
        let next = all[(here as isize + by).rem_euclid(all.len() as isize) as usize].id.clone();
        self.go_to(Some(next), ctx);
    }

    /// The zoom that shows all of it, no larger than it is.
    fn fit(&self) -> f64 {
        let Some((w, h)) = self.natural.filter(|_| self.stage.0 > 0.0 && self.stage.1 > 0.0) else { return 1.0 };
        let (w, h) = if self.turned % 180 != 0 { (h, w) } else { (w, h) };
        ((self.stage.0 - 24.0) / f64::from(w)).min((self.stage.1 - 24.0) / f64::from(h)).min(1.0)
    }

    fn scale(&self) -> f64 {
        self.zoom.unwrap_or_else(|| self.fit())
    }

    fn actual(&self) -> bool {
        self.zoom.is_some_and(|z| (z - 1.0).abs() < 0.001)
    }

    fn can_pan(&self) -> bool {
        self.scale() > self.fit() + 0.001
    }

    fn zoom_by(&mut self, k: f64) {
        self.zoom = Some(clamp_zoom(self.scale() * k));
        self.pan = (self.pan.0 * k, self.pan.1 * k);
    }

    fn drag(&mut self, drag: &Stroke, valid: bool) {
        let [x, y, ..] = *drag.at.as_slice() else { return };
        match drag.phase.as_str() {
            "down" => {
                self.pinched = None;
                self.from = valid.then_some(((x, y), self.pan));
            }
            "move" => {
                if let Some(((sx, sy), (px, py))) = self.from.filter(|_| self.pinched.is_none() && self.can_pan()) {
                    self.pan = (px + x - sx, py + y - sy);
                }
            }
            _ => (self.from, self.pinched) = (None, None),
        }
    }

    fn style(&self, (w, h): (u32, u32)) -> String {
        let short = kit::js::short;
        format!(
            "width:{w}px;height:{h}px;transform:translate(-50%, -50%) translate({}px, {}px) rotate({}deg) scale({})",
            short(self.pan.0),
            short(self.pan.1),
            self.turned,
            short(self.scale()),
        )
    }

    fn delete(&mut self, ctx: &mut Ctx<Msg>) {
        let Some(id) = self.file.clone().filter(|_| self.confirm) else { return };
        self.confirm = false;
        match vfs::recycle(&mut ctx.desk.os.vfs, &id) {
            Ok(()) => {
                ctx.sfx(Sfx::Undo);
                ctx.close();
            }
            Err(error) => ctx.message("error", None, &error.message),
        }
    }

    fn retitle(&self, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let title = match self.node(ctx.desk) {
            Some(node) => {
                t.with("photos-title", "{{name}} - Windows Photo Viewer", &[("name", &node.name)]).into_owned()
            }
            None => app_title(t, AppId::Photos).to_owned(),
        };
        ctx.title(title);
    }

    fn properties(&self, at: &At<Msg>, node: &Node, label: &str) -> Html {
        let t = at.t;
        let ext = vfs::ext(&node.name).to_uppercase();
        let ext = if ext.is_empty() { "—".to_owned() } else { ext };
        let modified = dom::date_text(node.modified, &[("dateStyle", "medium"), ("timeStyle", "short")]);
        let place = node.parent.as_deref().map(|p| vfs::path_of(&at.desk.os.vfs, p));
        html! {
            aside class="ds-photos-info" aria-label=(label) {
                dl {
                    dt { (t.s("photos-info-name", "Name")) }
                    dd { (node.name) }
                    dt { (t.s("photos-info-type", "Type")) }
                    dd { (t.with("photos-info-type-value", "{{ext}} image", &[("ext", &ext)])) }
                    @if let Some((w, h)) = self.natural {
                        dt { (t.s("photos-info-dimensions", "Dimensions")) }
                        dd {
                            (t.with("photos-info-dimensions-value", "{{w}} × {{h}}",
                                &[("w", &w.to_string()), ("h", &h.to_string())]))
                        }
                    }
                    @if let Some(content) = node.content.as_deref().filter(|c| !c.is_empty()) {
                        @let kb = ((approx_bytes(content) as f64 / 1024.0).round() as u64).max(1).to_string();
                        dt { (t.s("photos-info-size", "Size")) }
                        dd { (t.with("photos-info-size-value", "{{kb}} KB", &[("kb", &kb)])) }
                    }
                    dt { (t.s("photos-info-modified", "Date modified")) }
                    dd { (modified) }
                    dt { (t.s("photos-info-location", "Location")) }
                    dd { (place.as_deref().unwrap_or("—")) }
                }
            }
        }
    }
}
