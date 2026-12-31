//! Cutting a picture for a profile (`components/feed/ImageCropModal.tsx`, with what it took of `react-easy-crop`):
//! drag, pinch or wheel inside the frame, turn and mirror, and the part in the frame is drawn onto a canvas.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Blob, CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, HtmlImageElement};

use super::dom::{self, find};
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::islands::dialog::{Dialog, Look};
use crate::ui::{Size, Variant};

const LOOK: &str = "surface-overlay fixed z-50 flex flex-col inset-0 h-dvh w-dvw overflow-y-auto text-site-text p-0 \
    sm:inset-auto sm:left-1/2 sm:top-1/2 sm:h-auto sm:max-h-[92dvh] sm:w-full sm:max-w-lg sm:-translate-x-1/2 \
    sm:-translate-y-1/2 sm:rounded-site pass-crop";

pub struct Crop {
    pub picture: Blob,
    /// Width over height of what is cut.
    pub aspect: f64,
    pub round: bool,
    /// The picture must fill the frame: zooming out stops where it is covered.
    pub cover: bool,
    /// Scale the result down to at most this many pixels wide.
    pub out_width: Option<f64>,
}

#[derive(Clone, Copy)]
struct At {
    x: f64,
    y: f64,
    zoom: f64,
    /// Quarter turns, clockwise.
    turns: i32,
    flip_h: bool,
    flip_v: bool,
    /// The picture's own size, 0 until it is loaded.
    natural: (f64, f64),
    stage: (f64, f64),
}

impl At {
    fn turned(&self) -> (f64, f64) {
        let (w, h) = self.natural;
        if self.turns % 2 == 0 { (w, h) } else { (h, w) }
    }

    /// Screen pixels for one of the picture's at no zoom: all of it in the stage.
    fn fit(&self) -> f64 {
        let (w, h) = self.turned();
        if w <= 0.0 || h <= 0.0 { 1.0 } else { (self.stage.0 / w).min(self.stage.1 / h) }
    }

    /// The frame, on screen.
    fn frame(&self, aspect: f64) -> (f64, f64) {
        let (w, h) = self.turned();
        let (w, h) = (w * self.fit(), h * self.fit());
        if w > h * aspect { (h * aspect, h) } else { (w, w / aspect) }
    }

    fn least(&self, cover: bool) -> f64 {
        let (w, h) = self.natural;
        if cover || w <= 0.0 || h <= 0.0 { 1.0 } else { w.min(h) / w.max(h) }
    }

    fn held(mut self, aspect: f64, cover: bool) -> Self {
        self.zoom = self.zoom.clamp(self.least(cover), 3.0);
        let (w, h) = self.turned();
        let scale = self.fit() * self.zoom;
        let frame = self.frame(aspect);
        let most = |size: f64, frame: f64| ((size * scale - frame) / 2.0).abs();
        let (x, y) = (most(w, frame.0), most(h, frame.1));
        self.x = self.x.clamp(-x, x);
        self.y = self.y.clamp(-y, y);
        self
    }
}

/// Changes where the picture sits, and draws it there.
type Paint = Rc<dyn Fn(&dyn Fn(&mut At))>;

/// `done` gets the cut picture as a PNG; nothing is called when they cancel.
pub fn open(crop: Crop, done: Rc<dyn Fn(Blob)>) {
    let t = use_t("feed");
    let Ok(source) = web_sys::Url::create_object_url_with_blob(&crop.picture) else { return };
    let title = t.s("crop-image", "Crop Image");
    let tool = |act: &'static str, which: Icon, words: &'static str| {
        [
            r#"<button type="button" data-slot="button" data-variant="ghost" class=""#,
            Variant::Ghost.class(Size::IconSm),
            r#"" data-act=""#,
            act,
            r#"" aria-label=""#,
            &dom::esc(words),
            r#"" title=""#,
            &dom::esc(words),
            r#"" aria-pressed="false">"#,
            &crate::icons::markup(which, ""),
            "</button>",
        ]
        .concat()
    };
    let button = |variant: Variant, act: &str, words: &str| {
        [
            r#"<button type="button" data-slot="button" data-variant=""#,
            variant.name(),
            r#"" class=""#,
            variant.class(Size::Default),
            r#"" data-act=""#,
            act,
            "\">",
            &dom::esc(words),
            "</button>",
        ]
        .concat()
    };
    let body = [
        r#"<div class="pass-crop__head"><h2 data-dialog-title class="t-heading">"#,
        &dom::esc(title),
        r#"</h2></div><div class="pass-crop__stage" tabindex="0" data-autofocus data-round=""#,
        if crop.round { "true" } else { "false" },
        r#""><img alt="" draggable="false" src=""#,
        &dom::esc(&source),
        r#""><div class="pass-crop__frame"></div></div><div class="pass-crop__tools"><div class="pass-crop__zoom">"#,
        &crate::icons::markup(Icon::ZoomOut, ""),
        r#"<input type="range" min="1" max="3" step="0.05" value="1" aria-label=""#,
        &dom::esc(title),
        "\">",
        &crate::icons::markup(Icon::ZoomIn, ""),
        r#"</div><div class="pass-crop__turns">"#,
        &tool("left", Icon::RotateCcw, t.s("rotate-left", "Rotate left")),
        &tool("right", Icon::RotateCw, t.s("rotate-right", "Rotate right")),
        &tool("flip-h", Icon::FlipHorizontal, t.s("flip-horizontal", "Flip horizontal")),
        &tool("flip-v", Icon::FlipVertical, t.s("flip-vertical", "Flip vertical")),
        r#"</div></div><div class="pass-crop__foot">"#,
        &button(Variant::Ghost, "cancel", t.s("cancel", "Cancel")),
        &button(Variant::Default, "apply", t.s("apply", "Apply")),
        "</div>",
    ]
    .concat();
    let held = source.clone();
    let revoke = move || {
        let _ = web_sys::Url::revoke_object_url(&held);
    };
    let look = Look { described: false, ..Look::new(LOOK) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else {
        revoke();
        return;
    };
    dialog.on_closed(revoke);
    let content = dialog.content().clone();
    let (Some(stage), Some(image)) = (
        find::<HtmlElement>(&content, ".pass-crop__stage"),
        find::<HtmlImageElement>(&content, ".pass-crop__stage img"),
    ) else {
        return;
    };
    let at = Rc::new(RefCell::new(At {
        x: 0.0,
        y: 0.0,
        zoom: 1.0,
        turns: 0,
        flip_h: false,
        flip_v: false,
        natural: (0.0, 0.0),
        stage: (0.0, 0.0),
    }));
    let (aspect, cover) = (crop.aspect, crop.cover);
    let paint: Paint = {
        let (at, stage, image, content) = (at.clone(), stage.clone(), image.clone(), content.clone());
        Rc::new(move |change: &dyn Fn(&mut At)| {
            let mut now = *at.borrow();
            now.stage = (f64::from(stage.client_width()), f64::from(stage.client_height()));
            change(&mut now);
            let now = now.held(aspect, cover);
            *at.borrow_mut() = now;
            let (w, h) = now.natural;
            let scale = now.fit() * now.zoom;
            let sign = |flipped: bool| if flipped { -scale } else { scale };
            let style = image.unchecked_ref::<HtmlElement>().style();
            let px = dom::px;
            for (name, value) in [
                ("width", px(w)),
                ("height", px(h)),
                ("margin-left", px(-w / 2.0)),
                ("margin-top", px(-h / 2.0)),
                (
                    "transform",
                    format!(
                        "translate({}px, {}px) rotate({}deg) scale({}, {})",
                        now.x,
                        now.y,
                        now.turns * 90,
                        sign(now.flip_h),
                        sign(now.flip_v)
                    ),
                ),
            ] {
                let _ = style.set_property(name, &value);
            }
            if let Some(frame) = find::<HtmlElement>(&content, ".pass-crop__frame") {
                let (w, h) = now.frame(aspect);
                let _ = frame.style().set_property("width", &px(w));
                let _ = frame.style().set_property("height", &px(h));
            }
            if let Some(zoom) = find::<web_sys::HtmlInputElement>(&content, "input[type='range']") {
                zoom.set_min(&now.least(cover).to_string());
                zoom.set_value(&now.zoom.to_string());
            }
        })
    };
    let loaded = {
        let (paint, image) = (paint.clone(), image.clone());
        Closure::once_into_js(move || {
            let size = (f64::from(image.natural_width()), f64::from(image.natural_height()));
            paint(&|at| at.natural = size);
        })
    };
    image.set_onload(Some(loaded.unchecked_ref()));

    // One finger or the mouse drags; two fingers pinch.
    let fingers: Rc<RefCell<Vec<(i32, f64, f64)>>> = Rc::default();
    {
        let (fingers, stage) = (fingers.clone(), stage.clone());
        dialog.on("pointerdown", move |_, event| {
            let Some(event) = event.dyn_ref::<web_sys::PointerEvent>() else { return };
            let inside = event
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .is_some_and(|t| t.closest(".pass-crop__stage").ok().flatten().is_some());
            if inside {
                let _ = stage.set_pointer_capture(event.pointer_id());
                fingers.borrow_mut().push((event.pointer_id(), event.client_x().into(), event.client_y().into()));
            }
        });
    }
    {
        let (fingers, paint) = (fingers.clone(), paint.clone());
        dialog.on("pointermove", move |_, event| {
            let Some(event) = event.dyn_ref::<web_sys::PointerEvent>() else { return };
            let (id, x, y) = (event.pointer_id(), f64::from(event.client_x()), f64::from(event.client_y()));
            let mut held = fingers.borrow_mut();
            let Some(n) = held.iter().position(|f| f.0 == id) else { return };
            let apart = |f: &[(i32, f64, f64)]| (f[0].1 - f[1].1).hypot(f[0].2 - f[1].2);
            let before = (held.len() > 1).then(|| apart(&held));
            let (dx, dy) = (x - held[n].1, y - held[n].2);
            held[n] = (id, x, y);
            let after = (held.len() > 1).then(|| apart(&held));
            drop(held);
            match (before, after) {
                (Some(before), Some(after)) if before > 0.0 => paint(&|at| at.zoom *= after / before),
                _ => paint(&|at| {
                    at.x += dx;
                    at.y += dy;
                }),
            }
        });
    }
    for name in ["pointerup", "pointercancel"] {
        let fingers = fingers.clone();
        dialog.on(name, move |_, event| {
            if let Some(event) = event.dyn_ref::<web_sys::PointerEvent>() {
                fingers.borrow_mut().retain(|f| f.0 != event.pointer_id());
            }
        });
    }
    {
        let paint = paint.clone();
        let wheel = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
            event.prevent_default();
            let delta = js_sys::Reflect::get(&event, &"deltaY".into()).ok().and_then(|d| d.as_f64()).unwrap_or(0.0);
            paint(&|at| at.zoom -= delta / 500.0);
        })
        .into_js_value();
        let active = web_sys::AddEventListenerOptions::new();
        active.set_passive(false);
        let _ = stage.add_event_listener_with_callback_and_add_event_listener_options(
            "wheel",
            wheel.unchecked_ref(),
            &active,
        );
    }
    {
        let paint = paint.clone();
        dialog.on("keydown", move |_, event| {
            let Some(key) = event.dyn_ref::<web_sys::KeyboardEvent>() else { return };
            let inside = key
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .is_some_and(|t| t.class_list().contains("pass-crop__stage"));
            if !inside {
                return;
            }
            let (dx, dy) = match key.key().as_str() {
                "ArrowLeft" => (-10.0, 0.0),
                "ArrowRight" => (10.0, 0.0),
                "ArrowUp" => (0.0, -10.0),
                "ArrowDown" => (0.0, 10.0),
                _ => return,
            };
            event.prevent_default();
            paint(&|at| {
                at.x += dx;
                at.y += dy;
            });
        });
    }
    {
        let paint = paint.clone();
        dialog.on("input", move |_, event| {
            let Some(input) = event.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else {
                return;
            };
            let zoom = input.value_as_number();
            paint(&|at| at.zoom = zoom);
        });
    }
    let open = dialog.clone();
    let out_width = crop.out_width;
    dialog.on("click", move |content, event| {
        let Some(act) = dom::act(&event) else { return };
        match act.as_str() {
            "left" => paint(&|at| at.turns = (at.turns + 3) % 4),
            "right" => paint(&|at| at.turns = (at.turns + 1) % 4),
            "flip-h" | "flip-v" => {
                let across = act == "flip-h";
                paint(&|at| if across { at.flip_h = !at.flip_h } else { at.flip_v = !at.flip_v });
                if let Some(button) = find::<Element>(content, &["[data-act='", &act, "']"].concat()) {
                    let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
                    let _ = button.set_attribute("aria-pressed", if on { "true" } else { "false" });
                }
            }
            "cancel" => open.close(),
            "apply" => {
                let now = *at.borrow();
                if now.natural.0 <= 0.0 {
                    return;
                }
                if let Some(button) = find::<Element>(content, "[data-act='apply']") {
                    let _ = button.set_attribute("disabled", "");
                    button.set_text_content(Some(use_t("feed").s("applying", "Applying...")));
                }
                let (done, open) = (done.clone(), open.clone());
                cut(&image, now, aspect, out_width, move |blob| {
                    open.close();
                    done(blob);
                });
            }
            _ => {}
        }
    });
}

fn cut(image: &HtmlImageElement, at: At, aspect: f64, out_width: Option<f64>, done: impl FnOnce(Blob) + 'static) {
    let scale = at.fit() * at.zoom;
    let frame = at.frame(aspect);
    let (width, height) = (frame.0 / scale, frame.1 / scale);
    let turned = at.turned();
    let left = turned.0 / 2.0 - at.x / scale - width / 2.0;
    let top = turned.1 / 2.0 - at.y / scale - height / 2.0;
    let down = out_width.map_or(1.0, |most| (most / width).min(1.0));
    let Some(canvas) = document().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return;
    };
    canvas.set_width((width * down).round().max(1.0) as u32);
    canvas.set_height((height * down).round().max(1.0) as u32);
    let Some(draw) = canvas.get_context("2d").ok().flatten() else { return };
    let draw: CanvasRenderingContext2d = draw.unchecked_into();
    let _ = js_sys::Reflect::set(&draw, &"imageSmoothingQuality".into(), &"high".into());
    let _ = draw.scale(down, down);
    let _ = draw.translate(turned.0 / 2.0 - left, turned.1 / 2.0 - top);
    let _ = draw.rotate(f64::from(at.turns) * std::f64::consts::FRAC_PI_2);
    let flip = |flipped: bool| if flipped { -1.0 } else { 1.0 };
    let _ = draw.scale(flip(at.flip_h), flip(at.flip_v));
    let _ = draw.draw_image_with_html_image_element(image, -at.natural.0 / 2.0, -at.natural.1 / 2.0);
    let then = Closure::once_into_js(move |blob: wasm_bindgen::JsValue| {
        if let Ok(blob) = blob.dyn_into::<Blob>() {
            done(blob);
        }
    });
    let _ = canvas.to_blob_with_type(then.unchecked_ref(), "image/png");
}
