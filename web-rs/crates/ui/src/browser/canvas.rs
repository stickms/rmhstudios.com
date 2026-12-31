//! The canvas of /canvas: one `<canvas>` the size of the board in pixels, moved and scaled by a transform, painted a
//! pixel at a time as the stream says, and the timelapse of a finished one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{Clamped, JsCast};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    CanvasRenderingContext2d, Element, Event, EventSource, HtmlButtonElement, HtmlCanvasElement, HtmlInputElement,
    ImageData, KeyboardEvent, MessageEvent, PageTransitionEvent, PointerEvent, WheelEvent,
};

use super::dom::{act, all, find, number, px, set_attr, set_style};
use super::{api, document, listen};
use crate::calc::palette::{PALETTE, rgba};
use crate::i18n::use_t;
use crate::islands::toast;

const MAX_ZOOM: f64 = 48.0;
const PLAY_SECONDS: usize = 15;

#[derive(Deserialize)]
struct Batch {
    pixels: Vec<(u32, u32, usize)>,
}

#[derive(Deserialize)]
struct Log {
    cells: Vec<u32>,
    last: u64,
    done: bool,
}

struct Board {
    body: Element,
    id: String,
    width: u32,
    height: u32,
    live: bool,
    ctx: Option<CanvasRenderingContext2d>,
    view: Cell<(f64, f64, f64)>,
    selected: Cell<Option<(u32, u32)>>,
    colour: Cell<usize>,
    /// When the next pixel may be placed, in the browser's milliseconds.
    next_at: Cell<f64>,
    busy: Cell<bool>,
    ticking: RefCell<Option<IntervalHandle>>,
    loading: Cell<bool>,
    waiting: RefCell<Vec<Batch>>,
    stream: RefCell<Option<EventSource>>,
}

fn context(canvas: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    Some(canvas.get_context("2d").ok()??.unchecked_into())
}

fn paint(ctx: &CanvasRenderingContext2d, x: u32, y: u32, colour: usize) {
    let Some(hex) = PALETTE.get(colour) else { return };
    ctx.set_fill_style_str(hex);
    ctx.fill_rect(f64::from(x), f64::from(y), 1.0, 1.0);
}

fn said(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

impl Board {
    fn apply(&self, batch: &Batch) {
        let Some(ctx) = &self.ctx else { return };
        for &(x, y, colour) in &batch.pixels {
            paint(ctx, x, y, colour);
        }
    }

    /// The whole board as the server has it. What the stream says meanwhile is painted after.
    async fn load(&self) {
        if self.loading.replace(true) {
            return;
        }
        let path = ["/api/canvas/state?id=", &String::from(js_sys::encode_uri_component(&self.id))].concat();
        let bytes = async {
            let answer: web_sys::Response = JsFuture::from(window().fetch_with_str(&path)).await.ok()?.unchecked_into();
            if !answer.ok() {
                return None;
            }
            let buffer = JsFuture::from(answer.array_buffer().ok()?).await.ok()?;
            Some(js_sys::Uint8Array::new(&buffer).to_vec())
        }
        .await;
        if let (Some(bytes), Some(ctx)) = (bytes, &self.ctx) {
            let data = rgba(&bytes, (self.width * self.height) as usize);
            if let Ok(image) = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&data), self.width, self.height) {
                let _ = ctx.put_image_data(&image, 0.0, 0.0);
            }
        }
        self.loading.set(false);
        for batch in self.waiting.take() {
            self.apply(&batch);
        }
    }

    fn mark(&self) {
        let Some(mark) = find::<Element>(&self.body, ".cv-mark") else { return };
        let Some((x, y)) = self.selected.get() else { return };
        set_attr(&mark, "hidden", None);
        set_style(&mark, "left", Some(&px(f64::from(x))));
        set_style(&mark, "top", Some(&px(f64::from(y))));
        set_style(&mark, "outline-width", Some(&px(2.0 / self.view.get().2)));
    }

    fn move_view(&self, x: f64, y: f64, z: f64) {
        self.view.set((x, y, z));
        if let Some(plane) = find::<Element>(&self.body, ".cv-plane") {
            let transform = ["translate(", &px(x), ",", &px(y), ") scale(", &number(z), ")"].concat();
            set_style(&plane, "transform", Some(&transform));
        }
        self.mark();
    }

    fn size(&self) -> Option<(f64, f64)> {
        let view = find::<Element>(&self.body, ".cv-view")?;
        Some((f64::from(view.client_width()), f64::from(view.client_height())))
    }

    fn fit(&self) {
        let Some((w, h)) = self.size() else { return };
        let (bw, bh) = (f64::from(self.width), f64::from(self.height));
        let z = (w / bw).min(h / bh).floor().max(1.0);
        self.move_view((w - bw * z) / 2.0, (h - bh * z) / 2.0, z);
    }

    fn zoom(&self, factor: f64, at: Option<(f64, f64)>) {
        let Some((w, h)) = self.size() else { return };
        let (x, y, z) = self.view.get();
        let next = (z * factor).clamp(1.0, MAX_ZOOM);
        let (cx, cy) = at.unwrap_or((w / 2.0, h / 2.0));
        self.move_view(cx - (cx - x) * (next / z), cy - (cy - y) * (next / z), next);
    }

    fn select(self: &Rc<Self>, x: u32, y: u32) {
        self.selected.set(Some((x, y)));
        self.mark();
        if let Some(words) = find::<Element>(&self.body, ".cv-picked") {
            let line = use_t("f-canvas").with("at", "Pixel {{x}}, {{y}}", &[("x", &x), ("y", &y)]);
            words.set_text_content(Some(&line));
        }
        self.button();
    }

    fn wait(&self) -> u32 {
        ((self.next_at.get() - js_sys::Date::now()) / 1000.0).ceil().max(0.0) as u32
    }

    /// Place pixel, or how long until it can be.
    fn button(&self) {
        let Some(button) = find::<HtmlButtonElement>(&self.body, "[data-act=place]") else { return };
        let wait = self.wait();
        let t = use_t("f-canvas");
        let words = if wait > 0 {
            let time = format!("{}:{:02}", wait / 60, wait % 60);
            t.with("wait", "Next pixel in {{time}}", &[("time", &time)]).into_owned()
        } else {
            t.s("place", "Place pixel").to_owned()
        };
        if let Some(label) = find::<Element>(&button, "[data-slot=button-label]")
            && label.text_content().as_deref() != Some(&words)
        {
            label.set_text_content(Some(&words));
        }
        button.set_disabled(wait > 0 || self.selected.get().is_none() || self.busy.get());
    }

    /// Counts down to `iso`, and stops when it is there.
    fn cool(self: &Rc<Self>, iso: Option<&str>) {
        let at = iso.map_or(0.0, |iso| js_sys::Date::new(&iso.into()).get_time());
        self.next_at.set(if at.is_nan() { 0.0 } else { at });
        if let Some(ticking) = self.ticking.take() {
            ticking.clear();
        }
        self.button();
        if self.wait() == 0 {
            return;
        }
        let board = self.clone();
        let tick = move || {
            board.button();
            if board.wait() == 0
                && let Some(ticking) = board.ticking.take()
            {
                ticking.clear();
            }
        };
        self.ticking.replace(set_interval_with_handle(tick, Duration::from_millis(500)).ok());
    }

    fn place(self: &Rc<Self>) {
        let Some((x, y)) = self.selected.get() else { return };
        if self.busy.get() || self.wait() > 0 {
            return;
        }
        self.busy.set(true);
        self.button();
        let (board, colour) = (self.clone(), self.colour.get());
        let body = json!({ "eventId": self.id, "x": x, "y": y, "color": colour }).to_string();
        spawn_local(async move {
            let headers = [("content-type", "application/json")];
            let answer = api::raw("POST", "/api/canvas/place", Some(body.into()), &headers, Some(15_000)).await;
            board.busy.set(false);
            let failed = use_t("f-canvas").s("place-error", "Could not place that");
            match answer {
                Ok(answer) if answer.ok() => {
                    if let Some(ctx) = &board.ctx {
                        paint(ctx, x, y, colour);
                    }
                    board.cool(answer.body["nextAt"].as_str());
                }
                Ok(answer) => {
                    toast::error(answer.body["error"].as_str().unwrap_or(failed));
                    board.cool(answer.body["nextAt"].as_str());
                    board.load().await;
                }
                Err(_) => {
                    toast::error(failed);
                    board.button();
                }
            }
        });
    }

    fn close(&self) {
        if let Some(stream) = self.stream.take() {
            stream.close();
        }
    }

    /// Other members' pixels, as they are placed.
    fn listen(self: &Rc<Self>) {
        let path = ["/api/canvas/stream?id=", &String::from(js_sys::encode_uri_component(&self.id))].concat();
        let Ok(stream) = EventSource::new(&path) else { return };
        let board = self.clone();
        let first = Cell::new(true);
        // Every connection after the first reads the board again, so a lost one can never leave it stale.
        let connected = Closure::<dyn FnMut(MessageEvent)>::new(move |_| {
            if !first.replace(false) {
                let board = board.clone();
                spawn_local(async move { board.load().await });
            }
        })
        .into_js_value();
        let board = self.clone();
        let pixels = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let batch = event.data().as_string().and_then(|text| serde_json::from_str::<Batch>(&text).ok());
            let Some(batch) = batch else { return };
            if board.loading.get() {
                board.waiting.borrow_mut().push(batch);
            } else {
                board.apply(&batch);
            }
        })
        .into_js_value();
        let _ = stream.add_event_listener_with_callback("connected", connected.unchecked_ref());
        let _ = stream.add_event_listener_with_callback("pixels", pixels.unchecked_ref());
        self.stream.replace(Some(stream));
    }
}

/// Where a press began, where the plane was, and whether it has become a drag.
type Drag = (f64, f64, f64, f64, bool);

/// Pan with a drag, zoom with the wheel, the buttons or + and -, pick with a press or the arrows.
fn handle(board: &Rc<Board>) {
    let Some(view) = find::<Element>(&board.body, ".cv-view") else { return };
    let drag: Rc<Cell<Option<Drag>>> = Rc::default();
    let (down, on) = (drag.clone(), board.clone());
    let within = view.clone();
    listen(&view, "pointerdown", false, move |event| {
        let event: PointerEvent = event.unchecked_into();
        let _ = within.set_pointer_capture(event.pointer_id());
        let (x, y, _) = on.view.get();
        down.set(Some((event.client_x().into(), event.client_y().into(), x, y, false)));
    });
    let (moved, on) = (drag.clone(), board.clone());
    listen(&view, "pointermove", false, move |event| {
        let Some((px0, py0, vx, vy, dragging)) = moved.get() else { return };
        let event: PointerEvent = event.unchecked_into();
        let (dx, dy) = (f64::from(event.client_x()) - px0, f64::from(event.client_y()) - py0);
        let dragging = dragging || dx.abs() + dy.abs() > 4.0;
        if dragging {
            moved.set(Some((px0, py0, vx, vy, true)));
            on.move_view(vx + dx, vy + dy, on.view.get().2);
        }
    });
    let (up, on) = (drag.clone(), board.clone());
    let within = view.clone();
    listen(&view, "pointerup", false, move |event| {
        let Some((.., false)) = up.take() else { return };
        let event: PointerEvent = event.unchecked_into();
        let at = within.get_bounding_client_rect();
        let (x, y, z) = on.view.get();
        let cell = (
            ((f64::from(event.client_x()) - at.left() - x) / z).floor(),
            ((f64::from(event.client_y()) - at.top() - y) / z).floor(),
        );
        if cell.0 >= 0.0 && cell.1 >= 0.0 && cell.0 < f64::from(on.width) && cell.1 < f64::from(on.height) {
            on.select(cell.0 as u32, cell.1 as u32);
        }
    });
    let cancelled = drag.clone();
    listen(&view, "pointercancel", false, move |_| cancelled.set(None));

    let on = board.clone();
    listen(&view, "keydown", false, move |event| {
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        let (x, y) = on.selected.get().unwrap_or((on.width / 2, on.height / 2));
        let next = match key.as_str() {
            "ArrowLeft" => (x.saturating_sub(1), y),
            "ArrowRight" => ((x + 1).min(on.width - 1), y),
            "ArrowUp" => (x, y.saturating_sub(1)),
            "ArrowDown" => (x, (y + 1).min(on.height - 1)),
            "+" | "=" => return on.zoom(1.25, None),
            "-" => return on.zoom(0.8, None),
            _ => return,
        };
        event.prevent_default();
        on.select(next.0, next.1);
    });

    let on = board.clone();
    let within = view.clone();
    // Not passive: the wheel zooms the board and leaves the page where it is.
    let wheel = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
        event.prevent_default();
        let event: WheelEvent = event.unchecked_into();
        let at = within.get_bounding_client_rect();
        let factor = if event.delta_y() < 0.0 { 1.25 } else { 0.8 };
        on.zoom(factor, Some((f64::from(event.client_x()) - at.left(), f64::from(event.client_y()) - at.top())));
    })
    .into_js_value();
    let options = web_sys::AddEventListenerOptions::new();
    options.set_passive(false);
    let _ =
        view.add_event_listener_with_callback_and_add_event_listener_options("wheel", wheel.unchecked_ref(), &options);
}

struct Replay {
    ctx: CanvasRenderingContext2d,
    cells: Vec<u32>,
    width: u32,
    height: u32,
    drawn: Cell<usize>,
    at: Cell<usize>,
    playing: Cell<bool>,
    host: Element,
}

impl Replay {
    fn draw_to(&self, to: usize) {
        let mut from = self.drawn.get();
        if to < from {
            self.ctx.set_fill_style_str(PALETTE[0]);
            self.ctx.fill_rect(0.0, 0.0, self.width.into(), self.height.into());
            from = 0;
        }
        for &cell in &self.cells[from..to] {
            let place = cell >> 4;
            paint(&self.ctx, place % self.width, place / self.width, (cell & 15) as usize);
        }
        self.drawn.set(to);
        self.at.set(to);
        if let Some(range) = find::<HtmlInputElement>(&self.host, "input") {
            range.set_value(&to.to_string());
        }
        if let Some(count) = find::<Element>(&self.host, ".cv-count") {
            let line = use_t("f-canvas").count(
                "replay-count",
                "{{done}} of {{total}} pixel",
                "{{done}} of {{total}} pixels",
                self.cells.len(),
            );
            let line = line.replace("{{done}}", &to.to_string()).replace("{{total}}", &self.cells.len().to_string());
            count.set_text_content(Some(&line));
        }
    }

    fn play(self: &Rc<Self>, on: bool) {
        self.playing.set(on);
        if let Some(button) = find::<Element>(&self.host, "[data-act=play]") {
            set_attr(&button, "data-playing", on.then_some(""));
            let t = use_t("f-canvas");
            let words = if on { t.s("replay-pause", "Pause") } else { t.s("replay-play", "Play") };
            set_attr(&button, "aria-label", Some(words));
        }
        if on {
            self.step();
        }
    }

    fn step(self: &Rc<Self>) {
        let replay = self.clone();
        request_animation_frame(move || {
            if !replay.playing.get() || !replay.host.is_connected() {
                return;
            }
            let by = replay.cells.len().div_ceil(PLAY_SECONDS * 60).max(1);
            let to = (replay.at.get() + by).min(replay.cells.len());
            replay.draw_to(to);
            if to >= replay.cells.len() {
                replay.play(false);
            } else {
                replay.step();
            }
        });
    }
}

async fn replay(board: Rc<Board>, host: Element) {
    let t = use_t("f-canvas");
    let line = |words: &str| host.set_inner_html(&["<p>", &super::dom::esc(words), "</p>"].concat());
    line(t.s("replay-loading", "Loading the timelapse"));
    let mut cells = Vec::new();
    let mut after = 0;
    loop {
        let path = format!("/api/canvas/log?id={}&after={after}", js_sys::encode_uri_component(&board.id));
        let Ok(page) = api::get::<Log>(&path).await else {
            return line(t.s("replay-failed", "The replay could not be loaded."));
        };
        cells.extend(page.cells);
        if page.done {
            break;
        }
        after = page.last;
    }
    if cells.is_empty() {
        return line(t.s("replay-empty", "Nobody placed a pixel on this canvas."));
    }
    let max = cells.len().to_string();
    host.set_inner_html(
        &[
            r#"<canvas width=""#,
            &board.width.to_string(),
            r#"" height=""#,
            &board.height.to_string(),
            r#"" role="img" aria-label=""#,
            &super::dom::esc(t.s("replay-label", "Timelapse of the finished canvas")),
            r#""></canvas><div class="cv-transport"><button type="button" class="cv-play" data-act="play" aria-label=""#,
            &super::dom::esc(t.s("replay-play", "Play")),
            r#""></button><input type="range" min="0" max=""#,
            &max,
            r#"" value="0" aria-label=""#,
            &super::dom::esc(t.s("replay-scrub", "Replay position")),
            r#""></div><p class="cv-count"></p>"#,
        ]
        .concat(),
    );
    let Some(ctx) = find::<HtmlCanvasElement>(&host, "canvas").and_then(|c| context(&c)) else { return };
    let replay = Rc::new(Replay {
        ctx,
        cells,
        width: board.width,
        height: board.height,
        drawn: Cell::new(usize::MAX),
        at: Cell::new(0),
        playing: Cell::new(false),
        host: host.clone(),
    });
    replay.draw_to(0);
    let on = replay.clone();
    listen(&host, "input", false, move |event| {
        let Some(range) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        on.play(false);
        on.draw_to(range.value().parse().unwrap_or(0).min(on.cells.len()));
    });
    let on = replay.clone();
    listen(&host, "click", false, move |event| {
        if act(&event).as_deref() != Some("play") {
            return;
        }
        if on.at.get() >= on.cells.len() {
            on.draw_to(0);
        }
        on.play(!on.playing.get());
    });
}

/// The day of "Opens" and "Closes", with the reader's own hour.
fn times(body: &Element) {
    let lang = crate::i18n::Locale::current().code;
    for time in all::<Element>(body, "time[data-at]") {
        let Some(at) = time.get_attribute("datetime") else { continue };
        let at = js_sys::Date::new(&at.into());
        let options = js_sys::Object::new();
        for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
            let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
        }
        time.set_text_content(Some(&String::from(at.to_locale_string(lang, &options))));
    }
}

pub fn attach() {
    let Ok(Some(body)) = document().query_selector(".cv-body") else { return };
    times(&body);
    let value = |name: &str| body.get_attribute(name).unwrap_or_default();
    let id = value("data-canvas");
    let phase = value("data-phase");
    if id.is_empty() || phase == "upcoming" {
        return;
    }
    let ctx = find::<HtmlCanvasElement>(&body, ".cv-plane canvas").and_then(|c| context(&c));
    let board = Rc::new(Board {
        width: value("data-width").parse().unwrap_or(0),
        height: value("data-height").parse().unwrap_or(0),
        live: phase == "live",
        id,
        ctx,
        view: Cell::new((0.0, 0.0, 4.0)),
        selected: Cell::new(None),
        colour: Cell::new(5),
        next_at: Cell::new(0.0),
        busy: Cell::new(false),
        ticking: RefCell::default(),
        loading: Cell::new(false),
        waiting: RefCell::default(),
        stream: RefCell::default(),
        body: body.clone(),
    });
    if board.width == 0 || board.height == 0 {
        return;
    }
    board.fit();
    handle(&board);
    let on = board.clone();
    listen(&body, "click", false, move |event| {
        let Some(name) = act(&event) else { return };
        match name.as_str() {
            "in" => on.zoom(1.25, None),
            "out" => on.zoom(0.8, None),
            "place" => on.place(),
            "colour" => {
                let Some(at) = said(&event).and_then(|t| t.closest("[data-colour]").ok().flatten()) else { return };
                on.colour.set(at.get_attribute("data-colour").and_then(|c| c.parse().ok()).unwrap_or(0));
                for swatch in all::<Element>(&on.body, ".cv-swatch") {
                    set_attr(&swatch, "aria-checked", Some(if swatch == at { "true" } else { "false" }));
                }
            }
            "replay" => {
                if let Some(host) = find::<Element>(&on.body, ".cv-replay") {
                    spawn_local(replay(on.clone(), host));
                }
            }
            _ => {}
        }
    });
    {
        let board = board.clone();
        spawn_local(async move { board.load().await });
    }
    if !board.live {
        return;
    }
    board.cool(body.get_attribute("data-next").as_deref());
    board.listen();
    // A page is not kept with a stream open, and takes it up again when it comes back.
    let gone = board.clone();
    let _ = window_event_listener_untyped("pagehide", move |_| gone.close());
    let _ = window_event_listener_untyped("pageshow", move |event| {
        if event.unchecked_into::<PageTransitionEvent>().persisted() {
            board.close();
            board.listen();
            let board = board.clone();
            spawn_local(async move { board.load().await });
        }
    });
}
