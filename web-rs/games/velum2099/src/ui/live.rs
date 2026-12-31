//! The live stream (`textures/LiveStreamClient.ts`): the picture goes, 512 square, to a StreamDiffusion server on the
//! player's own machine, and what comes back is laid over it. One frame is on its way at a time.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gl::texture::Picture;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    BinaryType, Blob, BlobPropertyBag, Event, HtmlCanvasElement, HtmlImageElement, MessageEvent, Url, WebSocket,
};

const SERVER: &str = "ws://localhost:8765/ws";
const SIDE: u32 = 512;
const MOST: f64 = 0.6;

#[derive(Default)]
struct Heard {
    open: Cell<bool>,
    /// A frame was sent and not yet answered.
    waiting: Cell<bool>,
    /// The last picture that came, and whether the renderer has had it.
    came: RefCell<Option<Picture>>,
    new: Cell<bool>,
    lost: Cell<bool>,
}

#[derive(Default)]
pub struct Stream {
    socket: Option<WebSocket>,
    heard: Rc<Heard>,
    small: Option<Picture>,
    blend: f64,
    last: f64,
}

impl Stream {
    pub fn toggle(&mut self) {
        if self.socket.is_some() {
            return self.shut();
        }
        let Ok(socket) = WebSocket::new(SERVER) else { return };
        socket.set_binary_type(BinaryType::Arraybuffer);
        let heard: Rc<Heard> = Rc::default();
        let at = heard.clone();
        let open = Closure::<dyn FnMut(Event)>::new(move |_| at.open.set(true));
        socket.set_onopen(Some(open.into_js_value().unchecked_ref()));
        for failed in [false, true] {
            let at = heard.clone();
            let closed = Closure::<dyn FnMut(Event)>::new(move |_| at.lost.set(true));
            let closed = closed.into_js_value();
            if failed {
                socket.set_onerror(Some(closed.unchecked_ref()));
            } else {
                socket.set_onclose(Some(closed.unchecked_ref()));
            }
        }
        let at = heard.clone();
        let message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            at.waiting.set(false);
            decode(&event.data(), at.clone());
        });
        socket.set_onmessage(Some(message.into_js_value().unchecked_ref()));
        (self.socket, self.heard) = (Some(socket), heard);
    }

    pub fn shut(&mut self) {
        if let Some(socket) = self.socket.take() {
            socket.set_onclose(None);
            socket.set_onerror(None);
            socket.set_onmessage(None);
            let _ = socket.close();
        }
        (self.heard, self.blend) = (Rc::default(), 0.0);
    }

    /// The newest picture, if the renderer has not had it, and how much of it to show.
    pub fn picture(&mut self) -> (Option<Picture>, f32) {
        let new = self.heard.new.take();
        (self.heard.came.borrow().clone().filter(|_| new), self.blend as f32)
    }

    /// Once a picture: fades the stream in or out, and sends what is on the canvas if the server has answered the last.
    pub fn send(&mut self, from: &HtmlCanvasElement, clock: f64) {
        let dt = if self.last > 0.0 { ((clock - self.last) / 1000.0).clamp(0.0, 0.05) } else { 0.0 };
        self.last = clock;
        if self.heard.lost.get() {
            self.shut();
        }
        let shown = self.heard.open.get() && self.heard.came.borrow().is_some();
        let target = if shown { MOST } else { 0.0 };
        self.blend += (target - self.blend).clamp(-2.0 * dt, 2.0 * dt);
        let Some(socket) = self.socket.as_ref().filter(|_| self.heard.open.get()) else { return };
        if self.heard.waiting.get() {
            return;
        }
        let small = self.small.get_or_insert_with(|| Picture::new(SIDE, SIDE));
        let Some(pen) = small.pen() else { return };
        let _ = pen.draw_image_with_html_canvas_element_and_dw_and_dh(from, 0.0, 0.0, SIDE.into(), SIDE.into());
        self.heard.waiting.set(true);
        let socket = socket.clone();
        let ready = Closure::once_into_js(move |blob: Option<Blob>| {
            if let Some(blob) = blob.filter(|_| socket.ready_state() == WebSocket::OPEN) {
                let _ = socket.send_with_blob(&blob);
            }
        });
        let _ = small.0.to_blob_with_type_and_encoder_options(ready.unchecked_ref(), "image/jpeg", &0.7.into());
    }
}

fn decode(data: &wasm_bindgen::JsValue, into: Rc<Heard>) {
    let parts = js_sys::Array::of1(data);
    let kind = BlobPropertyBag::new();
    kind.set_type("image/jpeg");
    let Ok(blob) = Blob::new_with_u8_array_sequence_and_options(&parts, &kind) else { return };
    let (Ok(url), Ok(img)) = (Url::create_object_url_with_blob(&blob), HtmlImageElement::new()) else { return };
    let (image, address) = (img.clone(), url.clone());
    let ready = Closure::once_into_js(move || {
        let picture = Picture::new(SIDE, SIDE);
        if let Some(pen) = picture.pen() {
            let _ = pen.draw_image_with_html_image_element_and_dw_and_dh(&image, 0.0, 0.0, SIDE.into(), SIDE.into());
        }
        into.came.replace(Some(picture));
        into.new.set(true);
        let _ = Url::revoke_object_url(&address);
    });
    img.set_onload(Some(ready.unchecked_ref()));
    img.set_src(&url);
}
