//! What `Game::PICTURES` turns on:
//!
//! - `canvas data-pixels="name"` shows what [`Game::pixels`](crate::Game::pixels) has under that name.
//! - `data-sized` is sent its own inner size in CSS pixels, `"$size"` as `[w,h]`, at first and when it changes.
//! - `data-wheel` hears the wheel (the page does not scroll): `"$value"` is how far it turned down, as text.
//! - `data-pinch` hears two fingers on it: `"$pinch"` is `[0,1]` as the second lands, then `[1,k]` with how far apart
//!   they are against then.
//! - `data-hover` hears a pointer over it with no button held: `"$hover"` is `[x,y,left,top,right,bottom]`, and `[]` as
//!   it leaves.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Reflect, Uint8ClampedArray};
use wasm_bindgen::{Clamped, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    CanvasRenderingContext2d, Element, Event, HtmlCanvasElement, HtmlImageElement, ImageData, Node, PointerEvent,
    WheelEvent,
};

use super::dom::{document, on, window};
use crate::json;
use crate::pictures::{Picture, Pixels};

fn every(root: &Element, selector: &str) -> impl Iterator<Item = Element> {
    let found = root.query_selector_all(selector).ok();
    let count = found.as_ref().map_or(0, |all| all.length());
    (0..count).filter_map(move |i| found.as_ref()?.item(i)?.dyn_into().ok())
}

fn context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    canvas.get_context("2d").ok()??.dyn_into().ok()
}

fn put(canvas: &HtmlCanvasElement, width: u32, height: u32, rgba: &[u8]) -> Option<()> {
    canvas.set_width(width);
    canvas.set_height(height);
    let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(rgba), width, height).ok()?;
    context(canvas)?.put_image_data(&data, 0.0, 0.0).ok()
}

/// Draws each canvas whose pixels are not the ones it has.
pub fn show<'a>(root: &Element, pixels: impl Fn(&str) -> Option<Pixels<'a>>) {
    for element in every(root, "canvas[data-pixels]") {
        let Some(name) = element.get_attribute("data-pixels") else { continue };
        let Some(now) = pixels(&name) else { continue };
        let drawn = [&name, ":", &now.version.to_string()].concat();
        if element.get_attribute("data-drawn").as_deref() == Some(&drawn) {
            continue;
        }
        let canvas: &HtmlCanvasElement = element.unchecked_ref();
        if put(canvas, now.width, now.height, now.rgba).is_some() {
            let _ = element.set_attribute("data-drawn", &drawn);
        }
    }
}

/// The messages of the `data-sized` elements whose size is another than was last said.
pub fn sizes(root: &Element) -> Vec<String> {
    let mut all = Vec::new();
    for element in every(root, "[data-sized]") {
        let size = [element.client_width(), element.client_height()];
        let Some(size) = json::write(&size[..]) else { continue };
        if element.get_attribute("data-was").as_deref() == Some(&size) {
            continue;
        }
        let _ = element.set_attribute("data-was", &size);
        all.extend(element.get_attribute("data-sized").map(|msg| msg.replace("\"$size\"", &size)));
    }
    all
}

pub fn png(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    put(&canvas, width, height, rgba)?;
    canvas.to_data_url_with_type("image/png").ok()
}

/// The size to draw at: `natural`, or `blank` where it says none, shrunk until no side is over `most`.
fn fitted(natural: (u32, u32), blank: (u32, u32), most: u32) -> (u32, u32) {
    let w = f64::from(if natural.0 > 0 { natural.0 } else { blank.0 });
    let h = f64::from(if natural.1 > 0 { natural.1 } else { blank.1 });
    let k = (f64::from(most) / w.max(h)).min(1.0);
    (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1))
}

/// None when it is no picture. `most` 0 asks only for the size.
pub(crate) async fn read(url: String, most: u32, blank: (u32, u32)) -> Option<Picture> {
    let image = HtmlImageElement::new().ok()?;
    image.set_src(&url);
    JsFuture::from(image.decode()).await.ok()?;
    let natural = (image.natural_width(), image.natural_height());
    if most == 0 {
        let (width, height) = (natural.0, natural.1);
        return Some(Picture { natural, width, height, rgba: Vec::new() });
    }
    let (width, height) = fitted(natural, blank, most);
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(width);
    canvas.set_height(height);
    let on = context(&canvas)?;
    on.draw_image_with_html_image_element_and_dw_and_dh(&image, 0.0, 0.0, f64::from(width), f64::from(height)).ok()?;
    let data = on.get_image_data(0.0, 0.0, f64::from(width), f64::from(height)).ok()?;
    let held = Reflect::get(&data, &"data".into()).ok()?;
    let rgba = held.dyn_into::<Uint8ClampedArray>().ok()?.to_vec();
    Some(Picture { natural, width, height, rgba })
}

fn under(event: &Event, attribute: &str) -> Option<(Element, String)> {
    let from: Element = event.target()?.dyn_into().ok()?;
    let element = from.closest(&["[", attribute, "]"].concat()).ok()??;
    let template = element.get_attribute(attribute)?;
    Some((element, template))
}

/// Hears `data-wheel`, `data-pinch` and `data-hover` under `root`.
pub fn listen(root: &Element, send: impl Fn(String) + 'static) {
    let send = Rc::new(send);
    let tell = send.clone();
    on(root, "wheel", move |event: Event| {
        let Some((element, template)) = under(&event, "data-wheel") else { return };
        let wheel: &WheelEvent = event.unchecked_ref();
        event.prevent_default();
        // Lines and pages, as pixels.
        let unit = match wheel.delta_mode() {
            1 => 16.0,
            2 => f64::from(element.client_height()),
            _ => 1.0,
        };
        let by = ((wheel.delta_y() * unit).round() as i64).to_string();
        tell(template.replace("\"$value\"", &["\"", &by, "\""].concat()));
    });

    let tell = send.clone();
    on(root, "pointermove", move |event: Event| {
        let finger: &PointerEvent = event.unchecked_ref();
        if finger.buttons() != 0 {
            return;
        }
        let Some((element, template)) = under(&event, "data-hover") else { return };
        let at = element.get_bounding_client_rect();
        let numbers = [
            f64::from(finger.client_x()),
            f64::from(finger.client_y()),
            at.left(),
            at.top(),
            at.right(),
            at.bottom(),
        ];
        let Some(numbers) = json::write(&numbers[..]) else { return };
        tell(template.replace("\"$hover\"", &numbers));
    });
    let tell = send.clone();
    on(root, "pointerout", move |event: Event| {
        let Some((element, template)) = under(&event, "data-hover") else { return };
        let mouse: &web_sys::MouseEvent = event.unchecked_ref();
        let to = mouse.related_target().and_then(|to| to.dyn_into::<Node>().ok());
        if !element.contains(to.as_ref()) {
            tell(template.replace("\"$hover\"", "[]"));
        }
    });

    // The element being pinched, its fingers and how far apart they began.
    type Held = (Option<Element>, Vec<(i32, f64, f64)>, f64);
    let held: Rc<RefCell<Held>> = Rc::default();
    let apart = |fingers: &[(i32, f64, f64)]| match fingers {
        [(_, ax, ay), (_, bx, by)] => (ax - bx).hypot(ay - by).max(1.0),
        _ => 1.0,
    };
    let said = |element: &Element, what: [f64; 2]| {
        let template = element.get_attribute("data-pinch")?;
        Some(template.replace("\"$pinch\"", &json::write(&what[..])?))
    };
    let (holding, tell) = (held.clone(), send.clone());
    on(root, "pointerdown", move |event: Event| {
        let finger: &PointerEvent = event.unchecked_ref();
        let Some((element, _)) = under(&event, "data-pinch") else { return };
        let msg = {
            let mut held = holding.borrow_mut();
            // The first finger of a new touch: what was lost on the way is forgotten.
            if finger.is_primary() {
                held.1.clear();
            }
            if held.1.len() >= 2 {
                return;
            }
            held.1.push((finger.pointer_id(), f64::from(finger.client_x()), f64::from(finger.client_y())));
            held.0 = Some(element.clone());
            if held.1.len() == 2 {
                held.2 = apart(&held.1);
                said(&element, [0.0, 1.0])
            } else {
                None
            }
        };
        if let Some(msg) = msg {
            tell(msg);
        }
    });
    let (holding, tell) = (held.clone(), send.clone());
    on(&window(), "pointermove", move |event: Event| {
        let finger: &PointerEvent = event.unchecked_ref();
        let msg = {
            let mut held = holding.borrow_mut();
            let Some(one) = held.1.iter_mut().find(|one| one.0 == finger.pointer_id()) else { return };
            (one.1, one.2) = (f64::from(finger.client_x()), f64::from(finger.client_y()));
            match &held.0 {
                Some(element) if held.1.len() == 2 => said(element, [1.0, apart(&held.1) / held.2]),
                _ => None,
            }
        };
        if let Some(msg) = msg {
            tell(msg);
        }
    });
    for kind in ["pointerup", "pointercancel"] {
        let holding = held.clone();
        on(&window(), kind, move |event: Event| {
            let id = event.unchecked_ref::<PointerEvent>().pointer_id();
            holding.borrow_mut().1.retain(|one| one.0 != id);
        });
    }
}
