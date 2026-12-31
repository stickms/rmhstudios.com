//! What is done on the canvas with a finger, a mouse or the keys, and pictures whose pixels are wanted.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gl::Vec2;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AddEventListenerOptions, CanvasRenderingContext2d, Event, HtmlCanvasElement, ImageBitmap, KeyboardEvent,
    PointerEvent, WheelEvent,
};

use crate::Press;

pub enum Did {
    Press(Press),
    Key(String),
}

type Heard = Closure<dyn FnMut(Event)>;
/// A picture's address, and its size and pixels.
type Pixels = (String, Option<(usize, usize, Vec<u8>)>);

pub struct Hands {
    canvas: HtmlCanvasElement,
    /// Nobody turns this one.
    pub bare: Rc<Cell<bool>>,
    did: Rc<RefCell<Vec<Did>>>,
    pixels: Rc<RefCell<Vec<Pixels>>>,
    heard: Vec<(&'static str, Heard)>,
}

#[derive(Default)]
struct Fingers {
    /// Which are down, where each is, and the button it came with.
    down: Vec<(i32, Vec2, i16)>,
}

impl Fingers {
    fn press(&mut self, event: &PointerEvent) -> Vec<Press> {
        let at = place(event);
        let Some(which) = self.down.iter().position(|(id, ..)| *id == event.pointer_id()) else { return Vec::new() };
        let had = std::mem::replace(&mut self.down[which].1, at);
        let by = at - had;
        if let [(_, a, _), (_, b, _)] = self.down[..] {
            // Two fingers: their middle shifts, and how far they are apart zooms.
            let other = if which == 0 { b } else { a };
            let (was, is) = ((had - other).length(), (at - other).length());
            let zoom = Press::Zoom(if is > 1.0 { was.max(1.0) / is } else { 1.0 });
            return vec![Press::Shift(by * 0.5), zoom];
        }
        let shifted = event.shift_key() || event.ctrl_key() || event.meta_key();
        vec![match self.down[which].2 {
            1 => Press::Zoom(0.95_f32.powf(-by.y * 0.01)),
            2 => Press::Shift(by),
            _ if shifted => Press::Shift(by),
            _ => Press::Turn(by),
        }]
    }
}

fn place(event: &PointerEvent) -> Vec2 {
    Vec2::new(event.client_x() as f32, event.client_y() as f32)
}

const KEYS: [&str; 10] = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "+", "=", "-", "_", "0", "Home"];

impl Hands {
    pub fn new(canvas: &HtmlCanvasElement) -> Self {
        let mut this = Self {
            canvas: canvas.clone(),
            bare: Rc::default(),
            did: Rc::default(),
            pixels: Rc::default(),
            heard: Vec::new(),
        };
        let fingers = Rc::new(RefCell::new(Fingers::default()));
        let (on, held) = (canvas.clone(), fingers.clone());
        this.hear("pointerdown", move |event, _| {
            let event: &PointerEvent = event.unchecked_ref();
            let mut fingers = held.borrow_mut();
            if fingers.down.len() < 2 {
                let _ = on.set_pointer_capture(event.pointer_id());
                fingers.down.push((event.pointer_id(), place(event), event.button()));
            }
        });
        let held = fingers.clone();
        this.hear("pointermove", move |event, did| {
            did.extend(held.borrow_mut().press(event.unchecked_ref()).into_iter().map(Did::Press));
        });
        for end in ["pointerup", "pointercancel", "lostpointercapture"] {
            let held = fingers.clone();
            this.hear(end, move |event, _| {
                let id = event.unchecked_ref::<PointerEvent>().pointer_id();
                held.borrow_mut().down.retain(|(had, ..)| *had != id);
            });
        }
        this.hear("wheel", |event, did| {
            let event: &WheelEvent = event.unchecked_ref();
            event.prevent_default();
            // Lines and pages as pixels; a pinch on a touch pad comes with the control key, in small numbers.
            let unit = [1.0, 16.0, 100.0][event.delta_mode().min(2) as usize];
            let pinch = if event.ctrl_key() { 10.0 } else { 1.0 };
            let by = (event.delta_y() * unit * pinch * 0.01) as f32;
            did.push(Did::Press(Press::Zoom(0.95_f32.powf(-by))));
        });
        // The second button shifts, so its menu does not open.
        this.hear("contextmenu", |event, _| event.prevent_default());
        this.hear("keydown", |event, did| {
            let event: &KeyboardEvent = event.unchecked_ref();
            let key = event.key();
            let other = event.ctrl_key() || event.meta_key() || event.alt_key();
            if !other && KEYS.contains(&key.as_str()) {
                event.prevent_default();
                did.push(Did::Key(key));
            }
        });
        this
    }

    fn hear(&mut self, kind: &'static str, mut heard: impl FnMut(&Event, &mut Vec<Did>) + 'static) {
        let (bare, did) = (self.bare.clone(), self.did.clone());
        let heard = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            if !bare.get() {
                heard(&event, &mut did.borrow_mut());
            }
        });
        let how = AddEventListenerOptions::new();
        how.set_passive(false);
        let _ = self.canvas.add_event_listener_with_callback_and_add_event_listener_options(
            kind,
            heard.as_ref().unchecked_ref(),
            &how,
        );
        self.heard.push((kind, heard));
    }

    pub fn done(&self) -> Vec<Did> {
        std::mem::take(&mut *self.did.borrow_mut())
    }

    pub fn decode(&self, url: String, bytes: Vec<u8>) {
        let pixels = self.pixels.clone();
        spawn_local(async move {
            let picture = read(&bytes).await.ok();
            pixels.borrow_mut().push((url, picture));
        });
    }

    pub fn decoded(&self) -> Vec<Pixels> {
        std::mem::take(&mut *self.pixels.borrow_mut())
    }
}

impl Drop for Hands {
    fn drop(&mut self) {
        for (kind, heard) in &self.heard {
            let _ = self.canvas.remove_event_listener_with_callback(kind, heard.as_ref().unchecked_ref());
        }
    }
}

/// The pixels as the file has them: some of a kit's pictures hold numbers, which a change of colours would spoil.
async fn read(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), JsValue> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let how = web_sys::BlobPropertyBag::new();
    how.set_type("image/webp");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &how)?;
    let how = js_sys::Object::new();
    js_sys::Reflect::set(&how, &"colorSpaceConversion".into(), &"none".into())?;
    let coming =
        kit::browser::window().create_image_bitmap_with_blob_and_image_bitmap_options(&blob, how.unchecked_ref())?;
    let picture: ImageBitmap = JsFuture::from(coming).await?.dyn_into()?;
    let (width, height) = (picture.width(), picture.height());
    let canvas: HtmlCanvasElement = kit::browser::document().create_element("canvas")?.unchecked_into();
    canvas.set_width(width);
    canvas.set_height(height);
    let how = js_sys::Object::new();
    js_sys::Reflect::set(&how, &"willReadFrequently".into(), &true.into())?;
    let pen = canvas.get_context_with_context_options("2d", &how)?.ok_or(JsValue::NULL)?;
    let pen: CanvasRenderingContext2d = pen.dyn_into()?;
    pen.draw_image_with_image_bitmap(&picture, 0.0, 0.0)?;
    picture.close();
    let data = pen.get_image_data(0.0, 0.0, width.into(), height.into())?.data().0;
    Ok((width as usize, height as usize, data))
}
