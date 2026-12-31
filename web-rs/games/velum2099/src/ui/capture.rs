//! The pixels of the capture: the frame as a small JPEG, its mask as a PNG, and the archive handed to the browser.

use kit::browser::window;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use web_sys::{Blob, BlobPropertyBag, CanvasRenderingContext2d, HtmlAnchorElement, HtmlCanvasElement, ImageData, Url};

use crate::engine::data::{Collector, FRAME_H, FRAME_W, MASK_SCALE, Telemetry, label};
use crate::engine::vehicle::{MAX_STEER, Vehicle};

/// A canvas no one sees, of this size, with `source` drawn over it.
fn shrunk(source: &HtmlCanvasElement, w: u32, h: u32) -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let document = window().document()?;
    let canvas: HtmlCanvasElement = document.create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(w);
    canvas.set_height(h);
    let pen: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    pen.draw_image_with_html_canvas_element_and_dw_and_dh(source, 0.0, 0.0, w.into(), h.into()).ok()?;
    Some((canvas, pen))
}

/// The file in a `data:` address.
fn bytes(address: &str) -> Option<Vec<u8>> {
    let (_, text) = address.split_once(',')?;
    Some(window().atob(text).ok()?.chars().map(|c| c as u8).collect())
}

fn mask(source: &HtmlCanvasElement) -> Option<Vec<u8>> {
    let side = |px: u32| ((f64::from(px) * MASK_SCALE) as u32).max(1);
    let (w, h) = (side(source.width()), side(source.height()));
    let (canvas, pen) = shrunk(source, w, h)?;
    let mut pixels = pen.get_image_data(0.0, 0.0, w.into(), h.into()).ok()?.data().0;
    label(&mut pixels, w as usize, h as usize);
    let labelled = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), w, h).ok()?;
    pen.put_image_data(&labelled, 0.0, 0.0).ok()?;
    bytes(&canvas.to_data_url().ok()?)
}

/// Takes what is on the game's canvas now.
pub fn keep(data: &mut Collector, source: &HtmlCanvasElement, car: &Vehicle) {
    let Some((small, _)) = shrunk(source, FRAME_W, FRAME_H) else { return };
    let jpeg = small.to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(0.7));
    let Some(jpeg) = jpeg.ok().and_then(|address| bytes(&address)) else { return };
    let telemetry = Telemetry {
        steering: car.steer / MAX_STEER,
        throttle: car.throttle,
        brake: car.brake,
        speed_kmh: car.velocity.abs() * 3.6,
        position: car.pos,
        heading: car.ry,
    };
    let now = window().performance().map_or(0.0, |p| p.now());
    data.keep(now, telemetry, jpeg, mask(source));
}

/// Saves the archive as `neurodrive_data_<time>.zip`.
pub fn save(data: &Collector) {
    let now = js_sys::Date::new_0();
    let Some(zip) = data.export(&String::from(now.to_iso_string())) else { return };
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(zip.as_slice()));
    let kind = BlobPropertyBag::new();
    kind.set_type("application/zip");
    let Ok(blob) = Blob::new_with_u8_array_sequence_and_options(&parts, &kind) else { return };
    let Ok(url) = Url::create_object_url_with_blob(&blob) else { return };
    let link = window().document().and_then(|d| d.create_element("a").ok()?.dyn_into::<HtmlAnchorElement>().ok());
    if let Some(link) = link {
        link.set_href(&url);
        link.set_download(&format!("neurodrive_data_{}.zip", js_sys::Date::now()));
        link.click();
    }
    let _ = Url::revoke_object_url(&url);
}
