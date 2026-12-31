//! The picture a new account may choose (`components/feed/ImageCropModal.tsx`): a square cut with the picture moved,
//! zoomed, turned and flipped under it, shown round as the avatar will be. The result is a PNG kept until there is an
//! account to put it on.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::document;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    Blob, CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlImageElement, HtmlInputElement, KeyboardEvent,
    PointerEvent,
};

use super::dom::{esc, find, set_attr};
use super::door::{Login, complain};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::ui::button::{Size, Variant};

/// The canvas the reader works on, in its own pixels.
const SIDE: f64 = 320.0;
const MOST_ZOOM: f64 = 3.0;
/// The widest the result is made.
const MOST_OUT: f64 = 2048.0;
const MOST_BYTES: f64 = 5.0 * 1024.0 * 1024.0;

struct Crop {
    image: HtmlImageElement,
    url: String,
    canvas: HtmlCanvasElement,
    /// Quarter turns.
    turn: Cell<i32>,
    zoom: Cell<f64>,
    flip: Cell<(bool, bool)>,
    /// How far the picture's middle is from the square's, in the canvas's pixels.
    pan: Cell<(f64, f64)>,
    drag: RefCell<Option<(f64, f64)>>,
}

impl Crop {
    fn natural(&self) -> (f64, f64) {
        (f64::from(self.image.natural_width()), f64::from(self.image.natural_height()))
    }

    /// Canvas pixels to one of the picture's: at zoom 1 its shorter side fills the square.
    fn scale(&self) -> f64 {
        let (w, h) = self.natural();
        SIDE / w.min(h).max(1.0) * self.zoom.get()
    }

    /// The least zoom shows the whole picture.
    fn least(&self) -> f64 {
        let (w, h) = self.natural();
        (w.min(h) / w.max(h).max(1.0)).clamp(0.05, 1.0)
    }

    /// The picture covers the square, or lies inside it: never half out of it.
    fn hold(&self) {
        let (w, h) = self.natural();
        let (w, h) = if self.turn.get() % 2 == 0 { (w, h) } else { (h, w) };
        let room = |side: f64| (side * self.scale() - SIDE).abs() / 2.0;
        let (x, y) = self.pan.get();
        self.pan.set((x.clamp(-room(w), room(w)), y.clamp(-room(h), room(h))));
    }

    /// Draws the cut into `canvas`, which is `side` pixels square.
    fn paint(&self, canvas: &HtmlCanvasElement, side: f64) -> Option<()> {
        let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
        context.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0).ok()?;
        context.clear_rect(0.0, 0.0, side, side);
        context.set_image_smoothing_enabled(true);
        let out = side / SIDE;
        let (x, y) = self.pan.get();
        let (w, h) = self.natural();
        let (across, down) = self.flip.get();
        context.translate((SIDE / 2.0 + x) * out, (SIDE / 2.0 + y) * out).ok()?;
        context.rotate(f64::from(self.turn.get()) * std::f64::consts::FRAC_PI_2).ok()?;
        let scale = self.scale() * out;
        context.scale(if across { -scale } else { scale }, if down { -scale } else { scale }).ok()?;
        context.draw_image_with_html_image_element(&self.image, -w / 2.0, -h / 2.0).ok()?;
        Some(())
    }

    fn draw(&self) {
        self.hold();
        let _ = self.paint(&self.canvas, SIDE);
    }

    fn move_by(&self, x: f64, y: f64) {
        let (was_x, was_y) = self.pan.get();
        self.pan.set((was_x + x, was_y + y));
        self.draw();
    }
}

/// A file was chosen: it is cut in a dialog.
pub fn chosen(login: Rc<Login>, input: HtmlInputElement) {
    let Some(file) = input.files().and_then(|files| files.get(0)) else { return };
    input.set_value("");
    let t = use_t("pages");
    if file.size() > MOST_BYTES {
        return complain(&login.stage, "sd-email-error", t.s("image-size-error", "Image must be under 5 MB."));
    }
    complain(&login.stage, "sd-email-error", "");
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&file) else { return };
    let Ok(image) = HtmlImageElement::new() else { return };
    let loaded = image.clone();
    let src = url.clone();
    let run = Closure::once_into_js(move || open(login, loaded, src));
    image.set_onload(Some(run.unchecked_ref()));
    image.set_src(&url);
}

fn icon_button(act: &str, icon: Icon, label: &str, pressed: Option<bool>) -> String {
    [
        r#"<button data-slot="button" data-variant="default" data-size="icon-sm" type="button" class=""#,
        Variant::Default.class(Size::IconSm),
        r#"" data-act=""#,
        act,
        r#"" aria-label=""#,
        &esc(label),
        r#"" title=""#,
        &esc(label),
        "\"",
        match pressed {
            Some(_) => r#" aria-pressed="false""#,
            None => "",
        },
        ">",
        &markup(icon, "h-5 w-5"),
        "</button>",
    ]
    .concat()
}

fn words_button(variant: Variant, act: &str, label: &str) -> String {
    [
        r#"<button data-slot="button" data-variant=""#,
        variant.name(),
        r#"" data-size="default" type="button" class=""#,
        variant.class(Size::Default),
        r#"" data-act=""#,
        act,
        r#"">"#,
        &esc(label),
        "</button>",
    ]
    .concat()
}

fn open(login: Rc<Login>, image: HtmlImageElement, url: String) {
    let t = use_t("feed");
    let title = t.s("crop-image", "Crop Image");
    let html = [
        r#"<h2 class="pr-11 text-base font-bold">"#,
        &esc(title),
        r#"</h2><canvas width="320" height="320" tabindex="0" style="display:block;width:100%;max-width:320px;margin:0 auto;aspect-ratio:1;touch-action:none;cursor:grab;border-radius:50%;background:var(--site-bg-subtle)" aria-label=""#,
        &esc(title),
        r#""></canvas><input type="range" data-zoom step="0.05" max="3" style="width:100%;min-height:44px" aria-label=""#,
        &esc(title),
        r#""><div style="display:flex;justify-content:center;gap:.5rem">"#,
        &icon_button("left", Icon::RotateCcw, t.s("rotate-left", "Rotate left"), None),
        &icon_button("right", Icon::RotateCw, t.s("rotate-right", "Rotate right"), None),
        &icon_button("across", Icon::FlipHorizontal, t.s("flip-horizontal", "Flip horizontal"), Some(false)),
        &icon_button("down", Icon::FlipVertical, t.s("flip-vertical", "Flip vertical"), Some(false)),
        r#"</div><div style="display:flex;justify-content:flex-end;gap:.5rem">"#,
        &words_button(Variant::Ghost, "dismiss", t.s("cancel", "Cancel")),
        &words_button(Variant::Default, "apply", t.s("apply", "Apply")),
        "</div>",
    ]
    .concat();
    let done = url.clone();
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_MD), &html, move || {
        let _ = web_sys::Url::revoke_object_url(&done);
    }) else {
        return;
    };
    let Some(canvas) = find::<HtmlCanvasElement>(dialog.content(), "canvas") else { return };
    let crop = Rc::new(Crop {
        image,
        url,
        canvas,
        turn: Cell::new(0),
        zoom: Cell::new(1.0),
        flip: Cell::new((false, false)),
        pan: Cell::new((0.0, 0.0)),
        drag: RefCell::default(),
    });
    if let Some(range) = find::<HtmlInputElement>(dialog.content(), "[data-zoom]") {
        range.set_min(&crop.least().to_string());
        range.set_value("1");
    }
    crop.draw();
    listen(&dialog, login, crop);
}

fn listen(dialog: &Dialog, login: Rc<Login>, crop: Rc<Crop>) {
    let zoomed = crop.clone();
    dialog.on("input", move |_, event| {
        let range = event.target().and_then(|at| at.dyn_into::<HtmlInputElement>().ok());
        if let Some(value) = range.map(|range| range.value_as_number()).filter(|v| v.is_finite()) {
            zoomed.zoom.set(value.clamp(zoomed.least(), MOST_ZOOM));
            zoomed.draw();
        }
    });
    let down = crop.clone();
    dialog.on("pointerdown", move |_, event| {
        let at: PointerEvent = event.unchecked_into();
        if at.target().is_some_and(|t| t.dyn_ref::<HtmlCanvasElement>().is_some()) {
            let _ = down.canvas.set_pointer_capture(at.pointer_id());
            *down.drag.borrow_mut() = Some((f64::from(at.client_x()), f64::from(at.client_y())));
        }
    });
    let moved = crop.clone();
    dialog.on("pointermove", move |_, event| {
        let at: PointerEvent = event.unchecked_into();
        let Some((x, y)) = *moved.drag.borrow() else { return };
        let now = (f64::from(at.client_x()), f64::from(at.client_y()));
        *moved.drag.borrow_mut() = Some(now);
        // The canvas is drawn smaller than it is on a narrow window.
        let per = SIDE / f64::from(moved.canvas.client_width()).max(1.0);
        moved.move_by((now.0 - x) * per, (now.1 - y) * per);
    });
    for end in ["pointerup", "pointercancel"] {
        let lifted = crop.clone();
        dialog.on(end, move |_, _| *lifted.drag.borrow_mut() = None);
    }
    let keyed = crop.clone();
    dialog.on("keydown", move |_, event| {
        let key: KeyboardEvent = event.unchecked_into();
        if key.target().is_none_or(|t| t.dyn_ref::<HtmlCanvasElement>().is_none()) {
            return;
        }
        let (x, y) = match key.key().as_str() {
            "ArrowLeft" => (-8.0, 0.0),
            "ArrowRight" => (8.0, 0.0),
            "ArrowUp" => (0.0, -8.0),
            "ArrowDown" => (0.0, 8.0),
            _ => return,
        };
        key.prevent_default();
        keyed.move_by(x, y);
    });
    let pressed = dialog.clone();
    dialog.on("click", move |_, event| {
        let button = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("[data-act]").ok()?);
        let Some(button) = button else { return };
        let act = button.get_attribute("data-act").unwrap_or_default();
        let (across, down) = crop.flip.get();
        match act.as_str() {
            "left" => crop.turn.set((crop.turn.get() + 3) % 4),
            "right" => crop.turn.set((crop.turn.get() + 1) % 4),
            "across" => {
                crop.flip.set((!across, down));
                set_attr(&button, "aria-pressed", Some(if across { "false" } else { "true" }));
            }
            "down" => {
                crop.flip.set((across, !down));
                set_attr(&button, "aria-pressed", Some(if down { "false" } else { "true" }));
            }
            "apply" => return apply(&login, &crop, pressed.clone()),
            _ => return,
        }
        crop.draw();
    });
}

fn apply(login: &Rc<Login>, crop: &Rc<Crop>, dialog: Dialog) {
    let (w, h) = crop.natural();
    let side = (w.min(h) / crop.zoom.get()).round().clamp(1.0, MOST_OUT);
    let Ok(canvas) = document().create_element("canvas") else { return };
    let canvas: HtmlCanvasElement = canvas.unchecked_into();
    canvas.set_width(side as u32);
    canvas.set_height(side as u32);
    if crop.paint(&canvas, side).is_none() {
        return;
    }
    let (login, url) = (login.clone(), crop.url.clone());
    let done = Closure::once_into_js(move |blob: Option<Blob>| {
        let Some(blob) = blob else { return };
        if let Some(preview) = find::<Element>(&login.stage, "[data-preview]")
            && let Ok(shown) = web_sys::Url::create_object_url_with_blob(&blob)
        {
            if let Some(old) = preview.get_attribute("src").filter(|src| src.starts_with("blob:")) {
                let _ = web_sys::Url::revoke_object_url(&old);
            }
            set_attr(&preview, "src", Some(&shown));
        }
        *login.avatar.borrow_mut() = Some(blob);
        let _ = web_sys::Url::revoke_object_url(&url);
        spawn_local(async move { dialog.close() });
    });
    let _ = canvas.to_blob_with_type(done.unchecked_ref(), "image/png");
}
