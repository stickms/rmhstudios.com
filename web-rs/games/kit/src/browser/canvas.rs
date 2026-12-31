//! The one canvas a game draws on: as many pixels as the screen has for it, up to what the game wants for one of CSS
//! ([`crate::Game::sharpness`]).

use std::cell::RefCell;

use js_sys::Object;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement};

use super::dom::window;
use super::tape::Tape;

pub struct Canvas {
    pub element: HtmlCanvasElement,
    /// In CSS pixels.
    pub width: f64,
    pub height: f64,
    /// Pixels drawn for one of CSS.
    pub scale: f64,
    /// It is another canvas than before, or another size: what was on it, or made for it, is gone.
    pub fresh: bool,
    pub(crate) tape: Option<Tape>,
}

impl Canvas {
    /// Any canvas of the page, with as many pixels as its place needs: `most` for one of CSS. None while it has no
    /// place. A page's own is found by the kit; this is for one that has several.
    pub fn of(element: HtmlCanvasElement, most: f64) -> Option<Self> {
        let (width, height) = (f64::from(element.client_width()), f64::from(element.client_height()));
        let scale = window().device_pixel_ratio().max(1.0).min(most);
        let pixels = ((width * scale).round() as u32, (height * scale).round() as u32);
        let fresh = pixels != (element.width(), element.height());
        if fresh {
            element.set_width(pixels.0);
            element.set_height(pixels.1);
        }
        (pixels.0 > 0 && pixels.1 > 0).then_some(Self { element, width, height, scale, fresh, tape: None })
    }

    /// The loudness of each band of the recorded sound now, 0 to 255: for what moves with the music. False where there
    /// is none.
    pub fn spectrum(&self, into: &mut [u8]) -> bool {
        self.tape.as_ref().is_some_and(|tape| tape.spectrum(into))
    }

    /// The same canvas with `scale` pixels for one of CSS, for one picture finer (or coarser) than the screen's: a
    /// photo. The next picture the kit asks for has its own size again.
    pub fn at(&self, scale: f64) -> Canvas {
        let element = self.element.clone();
        element.set_width((self.width * scale).round() as u32);
        element.set_height((self.height * scale).round() as u32);
        Canvas { element, width: self.width, height: self.height, scale, fresh: true, tape: None }
    }

    /// To draw flat pictures: empty, and measured in CSS pixels.
    pub fn flat(&self) -> Option<CanvasRenderingContext2d> {
        let context: CanvasRenderingContext2d = self.element.get_context("2d").ok()??.dyn_into().ok()?;
        context.set_transform(self.scale, 0.0, 0.0, self.scale, 0.0, 0.0).ok()?;
        context.clear_rect(0.0, 0.0, self.width, self.height);
        Some(context)
    }

    /// WebGL 2, with the context's own options (`antialias`, `alpha`). It is a `WebGl2RenderingContext` for whoever has
    /// that in their web-sys. None where there is none.
    pub fn gl(&self, options: &[(&str, bool)]) -> Option<Object> {
        let wanted = Object::new();
        for (name, on) in options {
            js_sys::Reflect::set(&wanted, &JsValue::from_str(name), &JsValue::from_bool(*on)).ok()?;
        }
        self.element.get_context_with_context_options("webgl2", &wanted).ok()?
    }
}

#[derive(Default)]
pub struct Place(RefCell<Option<HtmlCanvasElement>>);

impl Place {
    fn element(&self, root: &Element) -> Option<(HtmlCanvasElement, bool)> {
        if let Some(had) = self.0.borrow().as_ref().filter(|had| had.is_connected()) {
            return Some((had.clone(), false));
        }
        let found: HtmlCanvasElement = root.query_selector("canvas[data-canvas]").ok()??.dyn_into().ok()?;
        self.0.replace(Some(found.clone()));
        Some((found, true))
    }

    /// `most` pixels for one of CSS. Below 1 a slow device draws fewer than its screen has.
    pub fn find(&self, root: &Element, most: f64) -> Option<Canvas> {
        let (element, new) = self.element(root)?;
        let mut canvas = Canvas::of(element, most)?;
        canvas.fresh |= new;
        Some(canvas)
    }

    /// Where it is in the window.
    pub fn corner(&self, root: &Element) -> Option<(f64, f64)> {
        let at = self.element(root)?.0.get_bounding_client_rect();
        Some((at.left(), at.top()))
    }
}
