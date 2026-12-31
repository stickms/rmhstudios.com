//! Pictures as pixels, for Paint and Photos, by the kit's means: the desktop draws its own `canvas data-pixels` once the
//! view is shown (`Game::shown`), reads a picture by a job of its own (`Cx::run`), and hears the canvas and the photo
//! through `data-pointer` (`Game::pointer`).

use std::cell::RefCell;

use kit::{Cx, Pointer, Pointing};

use super::msg::Msg;
use crate::apps::AppMsg;
use crate::apps::paint::{Hover, Msg as Paint, Stroke};
use crate::apps::photos::{Msg as Photos, Pinch};

/// A picture read from an address.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    /// What the picture says of itself; (0, 0) when it says nothing, as an SVG with no size does.
    pub natural: (u32, u32),
    /// The size of `rgba`: `natural` (or the size asked for in its place), no side longer than asked.
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel, row after row. Empty when only the size was asked for.
    pub rgba: Vec<u8>,
}

/// What a `canvas data-pixels` shows.
pub struct Pixels<'a> {
    pub width: u32,
    pub height: u32,
    /// Another number whenever the pixels are others.
    pub version: u32,
    pub rgba: &'a [u8],
}

/// A PNG `data:` address of the pixels, as the browser writes one. None where it cannot. In a test the text is no real
/// PNG: it names the size and a sum of the pixels.
pub fn png(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    return browser::png(width, height, rgba);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let sum = rgba.iter().fold(2_166_136_261_u32, |sum, &b| (sum ^ u32::from(b)).wrapping_mul(16_777_619));
        Some(format!("data:image/png;base64,{width}x{height}x{sum}"))
    }
}

type Then = Box<dyn FnOnce(Option<Picture>) -> Msg>;

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// The pictures a test is asked for, oldest first.
    static ASKED: RefCell<Vec<Then>> = const { RefCell::new(Vec::new()) };
}

/// The oldest picture being read is read, or is none: the message a test then sends.
#[cfg(not(target_arch = "wasm32"))]
pub fn seen(picture: Option<Picture>) -> Msg {
    let then = ASKED.with_borrow_mut(|asked| {
        assert!(!asked.is_empty(), "no picture is being read");
        asked.remove(0)
    });
    then(picture)
}

/// Reads the picture at an address, drawn with no side longer than `most` (0 asks only for its size), at `blank` where
/// it says none.
pub(crate) fn read(cx: &mut Cx<Msg>, url: &str, most: u32, blank: (u32, u32), then: Then) {
    #[cfg(target_arch = "wasm32")]
    {
        let url = url.to_owned();
        cx.run(move |send| browser::read(&url, most, blank, Box::new(move |picture| send(then(picture)))));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (cx, url, most, blank);
        ASKED.with_borrow_mut(|asked| asked.push(then));
    }
}

/// The fingers on a photo, and whether the paint canvas is pressed: what a gesture is from one event to the next.
#[derive(Default)]
struct Held {
    painting: bool,
    fingers: Vec<(i32, f64, f64)>,
    apart: f64,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::default();
}

fn apart(fingers: &[(i32, f64, f64)]) -> f64 {
    match fingers {
        [(_, ax, ay), (_, bx, by)] => (ax - bx).hypot(ay - by).max(1.0),
        _ => 1.0,
    }
}

/// A pointer on `data-pointer="paint:<window>"` or `"photos:<window>"`.
pub(crate) fn pointed(p: &Pointer) -> Option<Msg> {
    let (app, window) = p.on.split_once(':')?;
    let window: u32 = window.parse().ok()?;
    let said = HELD.with_borrow_mut(|held| match app {
        "paint" => painted(held, p).map(AppMsg::Paint),
        "photos" => looked(held, p).map(AppMsg::Photos),
        _ => None,
    })?;
    Some(Msg::App(window, said))
}

fn painted(held: &mut Held, p: &Pointer) -> Option<Paint> {
    // `data-drag`'s order: the pointer, the time, the box.
    let stroke = |phase: &str| {
        let at = vec![p.x, p.y, 0.0, 0.0, 0.0, p.width, p.height];
        let button = if p.button == 2 { 2 } else { 0 };
        Paint::Draw(Stroke { phase: phase.into(), at, shift: p.shift, button })
    };
    match p.what {
        Pointing::Down if p.primary && (p.button == 0 || p.button == 2) => {
            held.painting = true;
            Some(stroke("down"))
        }
        Pointing::Move if held.painting => p.primary.then(|| stroke("move")),
        Pointing::Move => Some(Paint::Hover(Hover(vec![p.x, p.y, 0.0, 0.0, p.width, p.height]))),
        Pointing::Up | Pointing::Cancel if held.painting && p.primary => {
            held.painting = false;
            Some(stroke("up"))
        }
        Pointing::Leave if !held.painting => Some(Paint::Hover(Hover(Vec::new()))),
        _ => None,
    }
}

fn looked(held: &mut Held, p: &Pointer) -> Option<Photos> {
    let pan = |phase: &str| Photos::Pan(Stroke { phase: phase.into(), at: vec![p.x, p.y], shift: p.shift, button: 0 });
    match p.what {
        Pointing::Wheel => (p.dy != 0.0).then(|| Photos::Wheel((p.dy.round() as i64).to_string())),
        Pointing::Down if p.button == 0 => {
            // The first finger of a new touch: what was lost on the way is forgotten.
            if p.primary {
                held.fingers.clear();
            }
            if held.fingers.len() >= 2 {
                return None;
            }
            held.fingers.push((p.id, p.x, p.y));
            if held.fingers.len() == 2 {
                held.apart = apart(&held.fingers);
                Some(Photos::Pinch(Pinch([0.0, 1.0])))
            } else {
                Some(pan("down"))
            }
        }
        Pointing::Move => {
            let finger = held.fingers.iter_mut().find(|one| one.0 == p.id)?;
            (finger.1, finger.2) = (p.x, p.y);
            if held.fingers.len() == 2 {
                Some(Photos::Pinch(Pinch([1.0, apart(&held.fingers) / held.apart])))
            } else {
                Some(pan("move"))
            }
        }
        Pointing::Up | Pointing::Cancel => {
            let before = held.fingers.len();
            held.fingers.retain(|one| one.0 != p.id);
            (held.fingers.len() < before).then(|| pan("up"))
        }
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use browser::{show, sizes};

#[cfg(target_arch = "wasm32")]
mod browser {
    use kit::browser::web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlImageElement, ImageData};
    use kit::browser::{after, document};
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen::{Clamped, JsCast};

    use super::{Picture, Pixels};

    fn every(root: &Element, selector: &str) -> impl Iterator<Item = Element> {
        let found = root.query_selector_all(selector).ok();
        let count = found.as_ref().map_or(0, |all| all.length());
        (0..count).filter_map(move |i| found.as_ref()?.item(i)?.dyn_into().ok())
    }

    fn context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
        canvas.get_context("2d").ok()??.dyn_into().ok()
    }

    fn sheet(width: u32, height: u32) -> Option<HtmlCanvasElement> {
        let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
        canvas.set_width(width);
        canvas.set_height(height);
        Some(canvas)
    }

    fn put(canvas: &HtmlCanvasElement, width: u32, height: u32, rgba: &[u8]) -> Option<()> {
        canvas.set_width(width);
        canvas.set_height(height);
        let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(rgba), width, height).ok()?;
        context(canvas)?.put_image_data(&data, 0.0, 0.0).ok()
    }

    /// Draws each canvas whose pixels are not the ones it has.
    pub(crate) fn show<'a>(root: &Element, pixels: impl Fn(&str) -> Option<Pixels<'a>>) {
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

    /// Says the inner size of each `data-sized` element whose size is another than was last said. The message is
    /// written with `"$size"` for `[w,h]`, and is sent once the page is done being drawn.
    pub(crate) fn sizes(root: &Element, send: impl Fn(String) + Clone + 'static) {
        for element in every(root, "[data-sized]") {
            let size = [element.client_width(), element.client_height()];
            let Some(size) = kit::json::write(&size[..]) else { continue };
            if element.get_attribute("data-was").as_deref() == Some(&size) {
                continue;
            }
            let _ = element.set_attribute("data-was", &size);
            if let Some(msg) = element.get_attribute("data-sized") {
                let (msg, send) = (msg.replace("\"$size\"", &size), send.clone());
                after(0.0, move || send(msg));
            }
        }
    }

    pub(super) fn png(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
        let canvas = sheet(width, height)?;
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

    fn drawn(image: &HtmlImageElement, most: u32, blank: (u32, u32)) -> Option<Picture> {
        let natural = (image.natural_width(), image.natural_height());
        if most == 0 {
            return Some(Picture { natural, width: natural.0, height: natural.1, rgba: Vec::new() });
        }
        let (width, height) = fitted(natural, blank, most);
        let on = context(&sheet(width, height)?)?;
        on.draw_image_with_html_image_element_and_dw_and_dh(image, 0.0, 0.0, f64::from(width), f64::from(height))
            .ok()?;
        let data = on.get_image_data(0.0, 0.0, f64::from(width), f64::from(height)).ok()?;
        Some(Picture { natural, width, height, rgba: data.data().0 })
    }

    /// `then` hears None when it is no picture.
    pub(super) fn read(url: &str, most: u32, blank: (u32, u32), then: Box<dyn FnOnce(Option<Picture>)>) {
        let Ok(image) = HtmlImageElement::new() else { return then(None) };
        // One of the two is called, once.
        let then = std::rc::Rc::new(std::cell::Cell::new(Some(then)));
        let (read, loaded) = (image.clone(), then.clone());
        let onload = Closure::once_into_js(move || {
            if let Some(then) = loaded.take() {
                then(drawn(&read, most, blank));
            }
        });
        let onerror = Closure::once_into_js(move || {
            if let Some(then) = then.take() {
                then(None);
            }
        });
        image.set_onload(Some(onload.unchecked_ref()));
        image.set_onerror(Some(onerror.unchecked_ref()));
        image.set_src(url);
    }
}
