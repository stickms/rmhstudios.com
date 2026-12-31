//! The preview's part of the browser: it hears the canvas, reads pictures and faces, and paints.

use std::cell::{Cell, RefCell};

use js_sys::{Array, Reflect, Uint8Array};
use kit::Live;
use kit::browser::{Canvas, document, on, window};
use tf2_hud::assets::Drawn;
use tf2_hud::assets::fonts::{Fonts, bundled};
use tf2_hud::layout::Rect;
use tf2_hud::scene::paint::{Blend, Options, Overlay, Painter, Pen, Picture, overlay};
use tf2_hud::scene::{Face, Tile, guess_width};
use tf2_ui::page::{Say, picked, read_file, save, save_assets};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Blob, BlobPropertyBag, CanvasRenderingContext2d, DomMatrix, Element, Event, FontFace, HtmlCanvasElement,
    ImageBitmap, ImageData, KeyboardEvent, PointerEvent, ResizeObserver, ResizeObserverEntry,
};

use super::faces::Loaded;
use super::{Finger, Preview, Shown, Stroke};
use crate::core::Core;
use crate::{io, toolbar};

/// A picture the browser has made, or could not.
pub struct Made {
    pub path: String,
    pub number: u32,
    /// It was a file for the browser to read.
    pub encoded: bool,
    pub picture: Option<Picture<ImageBitmap>>,
}

thread_local! {
    static SAY: RefCell<Option<Say>> = const { RefCell::new(None) };
    static CANVAS: RefCell<Option<HtmlCanvasElement>> = const { RefCell::new(None) };
    static ROOM: RefCell<Option<ResizeObserver>> = const { RefCell::new(None) };
    /// Where the pointer went since the last frame. A mouse may move many times in one.
    static WENT: Cell<Option<Finger>> = const { Cell::new(None) };
    static MADE: RefCell<Vec<Made>> = const { RefCell::new(Vec::new()) };
    static LOADED: RefCell<Vec<Loaded>> = const { RefCell::new(Vec::new()) };
    /// A canvas that lines are measured on, and nothing is painted.
    static RULER: RefCell<Option<(Painter<ImageBitmap>, Ink)>> = const { RefCell::new(None) };
    /// The faces of the HUD's files that the page has, by their names.
    static FACES: RefCell<Vec<(String, FontFace)>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn tell(name: &str, data: &impl serde::Serialize) {
    let say = SAY.with_borrow(Clone::clone);
    if let (Some(say), Some(data)) = (say, kit::json::write(data)) {
        say(Live::Event(["preview:", name].concat(), data));
    }
}

pub fn command(name: &str, data: &str, say: &Say) {
    match name {
        "start" => {
            SAY.set(Some(say.clone()));
            start();
        }
        "language" => spawn_local(async {
            let Some(file) = picked().into_iter().next() else { return };
            if let Some(bytes) = read_file(&file).await {
                io::put(toolbar::LANGUAGE_FILE, bytes);
                tell("language", &());
            }
        }),
        "keep-assets" => {
            let files = io::ASSETS.take().unwrap_or_default();
            spawn_local(async move {
                save_assets(&files).await;
            });
        }
        // The copy of a HUD that was looked at, for the editor to open.
        "copy" => {
            let (Some(to), Some(draft)) = (kit::json::read::<String>(data), io::DRAFT.take()) else { return };
            spawn_local(async move {
                save(&draft).await;
                let _ = window().location().assign(&to);
            });
        }
        "screen" => {
            let sharp = window().device_pixel_ratio().max(1.0);
            if let Ok(screen) = window().screen() {
                let side = |side: Result<i32, JsValue>| side.map_or(0.0, f64::from) * sharp;
                tell("screen", &(side(screen.width()), side(screen.height())));
            }
        }
        _ => {}
    }
}

fn start() {
    let sized = Closure::<dyn FnMut(Array)>::new(|entries: Array| {
        if let Some(entry) = entries.iter().last() {
            let room = entry.unchecked_into::<ResizeObserverEntry>().content_rect();
            tell("room", &(room.width(), room.height()));
        }
    });
    ROOM.set(ResizeObserver::new(sized.into_js_value().unchecked_ref()).ok());
    CANVAS.set(None);
    let Some(root) = document().get_element_by_id("play") else { return };
    on(&root, "pointerdown", |event| {
        let Some(canvas) = canvas_of(&event) else { return };
        let pointer: &PointerEvent = event.unchecked_ref();
        if pointer.button() == 0 && pointer.is_primary() {
            // What is dragged goes on outside the canvas too.
            let _ = canvas.set_pointer_capture(pointer.pointer_id());
            pointed("down", &canvas, pointer);
        }
    });
    on(&root, "pointermove", |event| {
        let Some(canvas) = canvas_of(&event) else { return };
        let pointer: &PointerEvent = event.unchecked_ref();
        if pointer.is_primary() && WENT.replace(Some(finger(&canvas, pointer))).is_none() {
            let frame = Closure::once_into_js(went);
            let _ = window().request_animation_frame(frame.unchecked_ref());
        }
    });
    for (kind, name) in [("pointerup", "up"), ("pointercancel", "up"), ("pointerout", "out")] {
        on(&root, kind, move |event| {
            let Some(canvas) = canvas_of(&event) else { return };
            let pointer: &PointerEvent = event.unchecked_ref();
            if pointer.is_primary() {
                pointed(name, &canvas, pointer);
            }
        });
    }
    on(&root, "keydown", |event| {
        let Some(canvas) = canvas_of(&event) else { return };
        let key: &KeyboardEvent = event.unchecked_ref();
        if key.ctrl_key() || key.meta_key() {
            return;
        }
        let takes = canvas.get_attribute("data-takes").unwrap_or_default();
        if takes.split(' ').any(|taken| taken.eq_ignore_ascii_case(&key.key())) {
            event.prevent_default();
            event.stop_propagation();
            tell("key", &Stroke { key: key.key(), shift: key.shift_key(), alt: key.alt_key() });
        }
    });
    // A canvas does not wait for a face it names.
    spawn_local(async {
        for name in bundled() {
            let _ = JsFuture::from(document().fonts().load(&["16px \"", name, "\""].concat())).await;
        }
        tell("faces", &());
    });
}

fn canvas_of(event: &Event) -> Option<Element> {
    let on: Element = event.target()?.dyn_into().ok()?;
    on.has_attribute("data-canvas").then_some(on)
}

fn finger(canvas: &Element, pointer: &PointerEvent) -> Finger {
    let r = canvas.get_bounding_client_rect();
    Finger {
        x: (f64::from(pointer.client_x()) - r.left()) / r.width().max(1.0),
        y: (f64::from(pointer.client_y()) - r.top()) / r.height().max(1.0),
        more: pointer.shift_key() || pointer.ctrl_key() || pointer.meta_key(),
        alt: pointer.alt_key(),
    }
}

/// Says where the pointer went, once a frame.
fn went() {
    if let Some(at) = WENT.take() {
        tell("move", &at);
    }
}

fn pointed(name: &str, canvas: &Element, pointer: &PointerEvent) {
    // What was before it comes before it.
    went();
    tell(name, &finger(canvas, pointer));
}

/// The canvas is another one after its part of the page was away: the room about it is then watched.
fn watch(canvas: &HtmlCanvasElement) {
    if CANVAS.with_borrow(|had| had.as_ref() == Some(canvas)) {
        return;
    }
    ROOM.with_borrow(|room| {
        if let (Some(room), Ok(Some(stage))) = (room, canvas.closest("[data-stage]")) {
            room.disconnect();
            room.observe(&stage);
            CANVAS.set(Some(canvas.clone()));
        }
    });
}

// Pictures.

fn finished(made: Made) {
    let first = MADE.with_borrow_mut(|all| {
        all.push(made);
        all.len() == 1
    });
    // Those that come before the page has heard of the first come with it.
    if first {
        tell("pictures", &());
    }
}

pub fn made() -> Vec<Made> {
    MADE.take()
}

async fn bitmap(asked: Result<js_sys::Promise, JsValue>) -> Option<ImageBitmap> {
    JsFuture::from(asked.ok()?).await.ok()?.dyn_into().ok()
}

pub fn picture(path: &str, number: u32, drawn: Drawn) {
    let path = path.to_owned();
    let pixels = &drawn.pixels;
    let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels.data), pixels.width, pixels.height);
    let asked = data.and_then(|data| window().create_image_bitmap_with_image_data(&data));
    let fine = (f64::from(pixels.width), f64::from(pixels.height));
    let (width, height) = (f64::from(drawn.width), f64::from(drawn.height));
    let (additive, alpha) = (drawn.additive, drawn.alpha);
    spawn_local(async move {
        let picture = bitmap(asked).await.map(|image| Picture { image, fine, width, height, additive, alpha });
        finished(Made { path, number, encoded: false, picture });
    });
}

pub fn encoded(path: &str, number: u32, bytes: &[u8], png: bool) {
    let path = path.to_owned();
    let options = BlobPropertyBag::new();
    options.set_type(if png { "image/png" } else { "image/jpeg" });
    let blob = Blob::new_with_u8_array_sequence_and_options(&Array::of1(&Uint8Array::from(bytes)), &options);
    let asked = blob.and_then(|blob| window().create_image_bitmap_with_blob(&blob));
    spawn_local(async move {
        let picture = bitmap(asked).await.map(|image| {
            let (width, height) = (f64::from(image.width()), f64::from(image.height()));
            Picture { image, fine: (width, height), width, height, additive: false, alpha: 1.0 }
        });
        finished(Made { path, number, encoded: true, picture });
    });
}

// Faces.

/// Loads a face under a name of its own. One that the browser cannot read is as if it were not there.
pub fn face(of: Loaded) {
    let Ok(face) = FontFace::new_with_u8_array(&of.family, &of.bytes) else { return };
    let Ok(loading) = face.load() else { return };
    spawn_local(async move {
        if JsFuture::from(loading).await.is_err() {
            return;
        }
        let fonts = document().fonts();
        let _ = fonts.add(&face);
        FACES.with_borrow_mut(|all| {
            all.retain(|(name, old)| {
                let stays = *name != of.name;
                if !stays {
                    fonts.delete(old);
                }
                stays
            });
            all.push((of.name.clone(), face));
        });
        LOADED.with_borrow_mut(|all| all.push(of));
        tell("faces", &());
    });
}

pub fn loaded() -> Vec<Loaded> {
    LOADED.take()
}

/// Lets go of the faces whose files are gone.
pub fn keep_faces(keep: impl Fn(&str) -> bool) {
    FACES.with_borrow_mut(|all| {
        all.retain(|(name, face)| {
            let stays = keep(name);
            if !stays {
                document().fonts().delete(face);
            }
            stays
        });
    });
}

// The painting.

/// What is kept from one painting to the next.
#[derive(Default)]
pub struct Easel {
    painter: Painter<ImageBitmap>,
    shown: Option<Shown>,
}

pub fn draw(preview: &mut Preview, core: &Core, canvas: &Canvas) {
    watch(&canvas.element);
    let shown = preview.shown(core);
    if !canvas.fresh && preview.easel.shown.as_ref() == Some(&shown) {
        return;
    }
    let zoom = preview.zoom(core);
    let Preview { easel, textures, items, models, members, guide, marquee, .. } = preview;
    if std::mem::take(&mut textures.went) {
        easel.painter.forget_images();
    }
    // What was there is wiped away.
    let Some(g) = canvas.flat() else { return };
    easel.shown = Some(shown);
    let Some(scene) = core.scene() else { return };
    let (kx, ky) = (canvas.width * canvas.scale / scene.screen.w, canvas.height * canvas.scale / scene.screen.h);
    let _ = g.set_transform(kx, 0.0, 0.0, ky, 0.0, 0.0);
    let mut ink = Ink { g, on: canvas.element.clone() };
    let view = &core.view;
    ink.set_alpha(view.hud_opacity);
    let options = Options {
        images: &|path| textures.got(path),
        fonts: &core.fonts,
        bounds: view.show_bounds,
        skip_dynamic: Some(&|panel| items.covers(panel) || models.is_ready(&panel.id)),
        hide_missing: false,
    };
    easel.painter.scene(&mut ink, scene, &options);
    ink.set_alpha(1.0);
    let marquee = marquee.map(super::area);
    let over = if view.play {
        Overlay { px: 1.0 / zoom, ..Overlay::default() }
    } else {
        let selected = core.picked();
        let mut also = core.all_picked();
        also.retain(|panel| selected.is_none_or(|selected| selected.id != panel.id));
        Overlay {
            guide: *guide,
            selected,
            also,
            block: scene.nodes.iter().filter(|panel| members.contains(&panel.id)).collect(),
            marquee,
            hover: core.hover.as_ref().and_then(|id| core.panel(id)),
            px: 1.0 / zoom,
        }
    };
    overlay(&mut ink, &over);
}

pub fn width(text: &str, face: &Face, fonts: &Fonts) -> f64 {
    RULER.with_borrow_mut(|ruler| {
        if ruler.is_none() {
            *ruler = Ink::sheet_of(1, 1).map(|ink| (Painter::default(), ink));
        }
        match ruler {
            Some((painter, ink)) => painter.line_width(ink, text, face, fonts),
            None => guess_width(text, face),
        }
    })
}

pub fn forget_widths() {
    RULER.set(None);
}

/// The canvas as the painter knows it.
struct Ink {
    g: CanvasRenderingContext2d,
    on: HtmlCanvasElement,
}

impl Ink {
    fn sheet_of(w: u32, h: u32) -> Option<Self> {
        let on: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
        on.set_width(w);
        on.set_height(h);
        let g = on.get_context("2d").ok()??.dyn_into().ok()?;
        Some(Self { g, on })
    }
}

// What a canvas refuses (a picture without a size, a number that is none) is not drawn, and nothing else is lost by it.
impl Pen for Ink {
    /// A sheet of its own is a canvas, which is drawn just like a bitmap.
    type Image = ImageBitmap;

    fn save(&mut self) {
        self.g.save();
    }
    fn restore(&mut self) {
        self.g.restore();
    }
    fn translate(&mut self, x: f64, y: f64) {
        let _ = self.g.translate(x, y);
    }
    fn rotate(&mut self, angle: f64) {
        let _ = self.g.rotate(angle);
    }
    fn transform(&mut self, [a, b, c, d, e, f]: [f64; 6]) {
        let _ = self.g.transform(a, b, c, d, e, f);
    }

    fn begin_path(&mut self) {
        self.g.begin_path();
    }
    fn close_path(&mut self) {
        self.g.close_path();
    }
    fn move_to(&mut self, x: f64, y: f64) {
        self.g.move_to(x, y);
    }
    fn line_to(&mut self, x: f64, y: f64) {
        self.g.line_to(x, y);
    }
    fn rect(&mut self, r: Rect) {
        self.g.rect(r.x, r.y, r.w, r.h);
    }
    fn round_rect(&mut self, r: Rect, radius: f64) {
        let _ = self.g.round_rect_with_f64(r.x, r.y, r.w, r.h, radius);
    }
    fn arc(&mut self, x: f64, y: f64, radius: f64, from: f64, to: f64) {
        let _ = self.g.arc(x, y, radius, from, to);
    }
    fn clip(&mut self) {
        self.g.clip();
    }
    fn fill(&mut self) {
        self.g.fill();
    }
    fn stroke(&mut self) {
        self.g.stroke();
    }
    fn fill_rect(&mut self, r: Rect) {
        self.g.fill_rect(r.x, r.y, r.w, r.h);
    }
    fn stroke_rect(&mut self, r: Rect) {
        self.g.stroke_rect(r.x, r.y, r.w, r.h);
    }

    fn fill_style(&mut self, css: &str) {
        self.g.set_fill_style_str(css);
    }
    fn stroke_style(&mut self, css: &str) {
        self.g.set_stroke_style_str(css);
    }
    fn fill_pattern(&mut self, image: &ImageBitmap, tile: Tile, at: (f64, f64), by: (f64, f64)) -> bool {
        let how = match tile {
            Tile::Both => "repeat",
            Tile::X => "repeat-x",
            Tile::Y => "repeat-y",
        };
        let Ok(Some(pattern)) = self.g.create_pattern_with_image_bitmap(image, how) else { return false };
        if let Ok(matrix) = DomMatrix::new_with_number_sequence(&Array::from_iter(
            [by.0, 0.0, 0.0, by.1, at.0, at.1].map(JsValue::from_f64),
        )) {
            pattern.set_transform(matrix.unchecked_ref());
        }
        self.g.set_fill_style_canvas_pattern(&pattern);
        true
    }
    fn line_width(&mut self, width: f64) {
        self.g.set_line_width(width);
    }
    fn round_joins(&mut self) {
        self.g.set_line_join("round");
    }
    fn line_dash(&mut self, dash: &[f64]) {
        let _ = self.g.set_line_dash(&dash.iter().map(|n| JsValue::from_f64(*n)).collect::<Array>());
    }
    fn alpha(&self) -> f64 {
        self.g.global_alpha()
    }
    fn set_alpha(&mut self, alpha: f64) {
        self.g.set_global_alpha(alpha);
    }
    fn blend(&mut self, blend: Blend) {
        let _ = self.g.set_global_composite_operation(match blend {
            Blend::Add => "lighter",
            Blend::Multiply => "multiply",
            Blend::Keep => "destination-in",
        });
    }
    fn smooth(&mut self, smooth: bool) {
        self.g.set_image_smoothing_enabled(smooth);
    }

    fn font(&mut self, css: &str) {
        self.g.set_font(css);
    }
    fn no_kerning(&mut self) {
        // Not in every browser, and then nothing is changed by it.
        let _ = Reflect::set(&self.g, &"fontKerning".into(), &"none".into());
    }
    fn text_center(&mut self) {
        self.g.set_text_align("center");
    }
    fn text_middle(&mut self, middle: bool) {
        self.g.set_text_baseline(if middle { "middle" } else { "alphabetic" });
    }
    fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        let _ = self.g.fill_text(text, x, y);
    }
    fn stroke_text(&mut self, text: &str, x: f64, y: f64) {
        let _ = self.g.stroke_text(text, x, y);
    }
    fn measure(&mut self, text: &str) -> f64 {
        self.g.measure_text(text).map_or(0.0, |found| found.width())
    }

    fn image(&mut self, image: &ImageBitmap, from: Option<Rect>, to: Rect) {
        let _ = match from {
            Some(from) => self.g.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                image, from.x, from.y, from.w, from.h, to.x, to.y, to.w, to.h,
            ),
            None => self.g.draw_image_with_image_bitmap_and_dw_and_dh(image, to.x, to.y, to.w, to.h),
        };
    }
    fn sheet(&mut self, w: f64, h: f64) -> Option<Self> {
        Self::sheet_of(w as u32, h as u32)
    }
    fn into_image(self) -> ImageBitmap {
        self.on.unchecked_into()
    }
}
