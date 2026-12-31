//! Requests that a page's own (`Cx::send`) are not for: files, and an answer that may take a minute.

use js_sys::{Array, Uint8Array};
use kit::Live;
use kit::browser::{document, window};
use tf2_ui::page::Say;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::io::take;

// `web_sys` has the first of these only for who builds all of it another way.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = CompressionStream)]
    type Packer;
    #[wasm_bindgen(constructor, js_class = "CompressionStream", catch)]
    fn new(kind: &str) -> Result<Packer, JsValue>;

    type Pipe;
    #[wasm_bindgen(method, catch, js_name = pipeThrough)]
    fn pipe_through(this: &Pipe, by: &Packer) -> Result<Pipe, JsValue>;

    #[wasm_bindgen(js_name = Blob)]
    type Whole;
    #[wasm_bindgen(constructor, js_class = "Blob", catch)]
    fn of(parts: &Array) -> Result<Whole, JsValue>;
    #[wasm_bindgen(method, catch, js_class = "Blob")]
    fn stream(this: &Whole) -> Result<Pipe, JsValue>;

    #[wasm_bindgen(js_name = Response)]
    type Unpiped;
    #[wasm_bindgen(constructor, js_class = "Response", catch)]
    fn read(from: &Pipe) -> Result<Unpiped, JsValue>;
    #[wasm_bindgen(method, catch, js_class = "Response", js_name = arrayBuffer)]
    fn array_buffer(this: &Unpiped) -> Result<js_sys::Promise, JsValue>;
}

/// Pictures, sounds and zips are small already.
fn is_packed(bytes: &[u8]) -> bool {
    let starts: [&[u8]; 5] = [b"\x89P", b"\xff\xd8", b"Ogg", b"ID3", b"PK"];
    starts.iter().any(|start| bytes.starts_with(start))
}

/// The bytes in gzip, when that makes them smaller.
async fn packed(bytes: &[u8]) -> Option<Uint8Array> {
    if bytes.len() < 256 || is_packed(bytes) {
        return None;
    }
    let whole = Whole::of(&Array::of1(&Uint8Array::from(bytes))).ok()?;
    let pipe = whole.stream().ok()?.pipe_through(&Packer::new("gzip").ok()?).ok()?;
    let out = JsFuture::from(Unpiped::read(&pipe).ok()?.array_buffer().ok()?).await.ok()?;
    let out = Uint8Array::new(&out);
    (f64::from(out.length()) < bytes.len() as f64 * 0.95).then_some(out)
}

/// The status and the text of an answer, however long it takes. 0 is none.
async fn ask(method: &str, path: &str, body: &JsValue, heads: &[(&str, &str)]) -> (u16, String) {
    let ask = async {
        let headers = web_sys::Headers::new()?;
        for (name, value) in heads {
            headers.set(name, value)?;
        }
        let request = web_sys::RequestInit::new();
        request.set_method(method);
        request.set_headers(&headers);
        request.set_body(body);
        let answer = JsFuture::from(window().fetch_with_str_and_init(path, &request)).await?;
        let answer: web_sys::Response = answer.dyn_into()?;
        let text = JsFuture::from(answer.text()?).await?.as_string().unwrap_or_default();
        Ok::<_, JsValue>((answer.status(), text))
    };
    ask.await.unwrap_or_default()
}

fn tell(say: &Say, name: &str, turn: u32, (status, text): (u16, String)) {
    if let Some(data) = kit::json::write(&(turn, status, text)) {
        say(Live::Event(name.to_owned(), data));
    }
}

pub(crate) fn command(name: &str, data: &str, say: &Say) {
    let say = say.clone();
    match name {
        // A file that lies ready under its hash.
        "upload" => {
            let Some((turn, sha1)) = kit::json::read::<(u32, String)>(data) else { return };
            spawn_local(async move {
                let answer = match take(&sha1) {
                    Some(bytes) => {
                        let small = packed(&bytes).await;
                        let kind = ("Content-Type", "application/octet-stream");
                        let gzip = ("x-upload-encoding", "gzip");
                        let heads = [kind, gzip];
                        let heads = if small.is_some() { &heads[..] } else { &heads[..1] };
                        let body = small.unwrap_or_else(|| Uint8Array::from(&*bytes));
                        ask("PUT", &["/api/tf2-hud/blobs/", &sha1].concat(), &body, heads).await
                    }
                    None => (0, String::new()),
                };
                tell(&say, "save:sent", turn, answer);
            });
        }
        // A question to the assistant.
        "ask" => {
            let Some((turn, body)) = kit::json::read::<(u32, String)>(data) else { return };
            spawn_local(async move {
                let heads = [("Content-Type", "application/json")];
                let answer = ask("POST", "/api/tf2-hud/ai", &body.into(), &heads).await;
                tell(&say, "assistant:answer", turn, answer);
            });
        }
        // The end of the conversation comes into view, once it is drawn.
        "chat-end" => spawn_local(async move {
            if let Ok(Some(end)) = document().query_selector("[data-chat-end]") {
                end.scroll_into_view_with_bool(false);
            }
        }),
        _ => {}
    }
}
