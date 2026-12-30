//! Pictures in and out of canvases: a picked file, a file of the site's, and a preview painted.

use leptos::prelude::*;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, ImageData};

use super::js;
use crate::browser::dom;
use crate::calc::mjify::{MAX_SOURCE_SIDE, Rgb, rgba};

/// The pixels of anything a canvas can draw, alpha dropped as stored.
fn read(source: &JsValue, width: u32, height: u32) -> Option<Rgb> {
    if width == 0 || height == 0 {
        return None;
    }
    let canvas: HtmlCanvasElement = dom::build("<canvas></canvas>")?.unchecked_into();
    canvas.set_width(width);
    canvas.set_height(height);
    let often = js::object(&[("willReadFrequently", true.into())]);
    let context = js::call(&canvas, "getContext", &[&"2d".into(), &often])?;
    js::call(&context, "drawImage", &[source, &0.into(), &0.into()])?;
    let context: CanvasRenderingContext2d = context.unchecked_into();
    let pixels = context.get_image_data(0.0, 0.0, f64::from(width), f64::from(height)).ok()?.data().0;
    let data = pixels.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    Some(Rgb { width: width as usize, height: height as usize, data })
}

async fn bitmap(blob: &JsValue, options: Option<&JsValue>) -> Option<(JsValue, u32, u32)> {
    let window: JsValue = window().into();
    let made = match options {
        Some(options) => js::call(&window, "createImageBitmap", &[blob, options]),
        None => js::call(&window, "createImageBitmap", &[blob]),
    };
    let bitmap = js::settled(made).await?;
    let side = |name| js::get(&bitmap, name).as_f64().unwrap_or_default() as u32;
    let (width, height) = (side("width"), side("height"));
    Some((bitmap, width, height))
}

/// A picked file, scaled down (never up) so that neither side exceeds 512.
pub async fn decode(file: &JsValue) -> Option<Rgb> {
    let (mut picture, mut width, mut height) = bitmap(file, None).await?;
    let (w, h) = (f64::from(width), f64::from(height));
    if w > MAX_SOURCE_SIDE || h > MAX_SOURCE_SIDE {
        let scale = (MAX_SOURCE_SIDE / w).min(MAX_SOURCE_SIDE / h);
        let resize = js::object(&[
            ("resizeWidth", (w * scale).round().max(1.0).into()),
            ("resizeHeight", (h * scale).round().max(1.0).into()),
            ("resizeQuality", "high".into()),
        ]);
        js::call(&picture, "close", &[]);
        (picture, width, height) = bitmap(file, Some(&resize)).await?;
    }
    let read = read(&picture, width, height);
    js::call(&picture, "close", &[]);
    read
}

/// A file of the site's, through an image element: a small one may be a `data:` URL, which `fetch` may not read.
pub async fn load(url: &str) -> Option<Rgb> {
    let image = HtmlImageElement::new().ok()?;
    image.set_src(url);
    wasm_bindgen_futures::JsFuture::from(image.decode()).await.ok()?;
    read(&image, image.natural_width(), image.natural_height())
}

pub fn paint(canvas: &HtmlCanvasElement, rgb: &[u8], side: usize) {
    let Ok(Some(context)) = canvas.get_context("2d") else { return };
    let pixels = rgba(rgb);
    let side = side as u32;
    if let Ok(data) = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), side, side) {
        let _ = context.unchecked_into::<CanvasRenderingContext2d>().put_image_data(&data, 0.0, 0.0);
    }
}
