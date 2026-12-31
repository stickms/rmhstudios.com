//! Choosing the part to keep: of the time (`ClipEditor.tsx`) and of the frame (`CropEditor.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement, HtmlInputElement, HtmlSelectElement, PointerEvent};

use super::super::kit::{self, Tool, call, get};
use super::{App, copy_of, object_url, resolved};
use crate::browser::dom::{all, find, set_attr, set_style};
use crate::browser::listen;
use crate::calc::tool::pictures::crop::{self, Crop, Handle};
use crate::calc::tool::pictures::formats::Kind;
use crate::calc::tool::pictures::image::gif_duration;
use crate::calc::tool::pictures::settings::{clock, field_time, parse_time};

fn show(within: &Element, selector: &str, shown: bool) {
    if let Some(element) = find::<Element>(within, selector) {
        set_attr(&element, "hidden", (!shown).then_some(""));
    }
}

fn say(within: &Element, selector: &str, words: &str) {
    if let Some(element) = find::<Element>(within, selector)
        && element.text_content().as_deref() != Some(words)
    {
        element.set_text_content(Some(words));
    }
}

fn input(within: &Element, key: &str) -> Option<HtmlInputElement> {
    find(within, &["[data-k='", key, "']"].concat())
}

fn focused(element: &Element) -> bool {
    document().active_element().is_some_and(|active| active.is_same_node(Some(element)))
}

/// The two states of a button's words.
pub fn pressed_words(button: &Element, on: bool) {
    show(button, "[data-when=off]", !on);
    show(button, "[data-when=on]", on);
}

type Times = (Option<f64>, Option<f64>);

/// What an editor tells: the converter's queue, or another tool's.
pub trait Editing: Clone + 'static {
    fn tool(&self) -> &Tool;
    fn repaint(&self);
    /// The box over the picture of the file `id` was moved.
    fn crop_to(&self, id: u32, crop: Option<Crop>);
}

impl Editing for App {
    fn tool(&self) -> &Tool {
        &self.tool
    }
    fn repaint(&self) {
        self.paint();
    }
    fn crop_to(&self, id: u32, crop: Option<Crop>) {
        self.update(id, |item| item.crop = crop);
    }
}

pub struct Clip {
    tool: Tool,
    root: Element,
    url: String,
    kind: Kind,
    media: Option<Element>,
    duration: Cell<Option<f64>>,
    playing: Cell<bool>,
    unplayable: Cell<bool>,
    /// Where the part ends, for the player to stop at.
    end: Cell<Option<f64>>,
}

impl Clip {
    pub fn open(app: &impl Editing, host: &Element, file: &web_sys::File, kind: Kind) -> Option<Rc<Clip>> {
        let root = copy_of(app.tool(), "clip")?;
        host.append_child(&root).ok()?;
        let url = object_url(file);
        let tag = match kind {
            Kind::Video => "video",
            Kind::Audio => "audio",
            _ => "img",
        };
        let shown: Option<Element> = find(&root, tag);
        if let Some(element) = &shown {
            set_attr(element, "src", Some(&url));
            set_attr(element, "hidden", None);
        }
        let media = shown.filter(|_| kind != Kind::Animation);
        if let Some(switch) = find::<Element>(&root, "[role=switch]") {
            let label = find::<Element>(&root, "[data-p=fast-label]").and_then(|l| l.text_content());
            set_attr(&switch, "aria-label", label.as_deref());
        }
        let clip = Rc::new(Clip {
            tool: app.tool().clone(),
            root,
            url,
            kind,
            media,
            duration: Cell::new(None),
            playing: Cell::new(false),
            unplayable: Cell::new(false),
            end: Cell::new(None),
        });
        if let Some(media) = clip.media.clone() {
            for name in ["loadedmetadata", "error", "play", "pause", "timeupdate"] {
                let (app, clip, held) = (app.clone(), Rc::downgrade(&clip), media.clone());
                listen(&media, name, false, move |_| {
                    let Some(clip) = clip.upgrade() else { return };
                    let number = |key: &str| get(&held, key).as_f64().filter(|n| n.is_finite());
                    match name {
                        "loadedmetadata" => clip.duration.set(number("duration")),
                        "error" => clip.unplayable.set(true),
                        "play" => clip.playing.set(true),
                        "pause" => clip.playing.set(false),
                        _ => {
                            let now = number("currentTime").unwrap_or_default();
                            clip.head(now);
                            if clip.playing.get() && clip.end.get().is_some_and(|end| now >= end) {
                                let _ = call(&held, "pause", &[]);
                            }
                            return;
                        }
                    }
                    app.repaint();
                });
            }
        }
        if kind == Kind::Animation {
            // An <img> does not say how long a GIF plays, so it is read from the frame delays.
            let (app, clip, file) = (app.clone(), Rc::downgrade(&clip), file.clone());
            leptos::task::spawn_local(async move {
                let Some(bytes) = kit::bytes(&file).await else { return };
                let Some(clip) = clip.upgrade() else { return };
                clip.duration.set(gif_duration(&bytes));
                app.repaint();
            });
        }
        Some(clip)
    }

    pub fn close(&self) {
        if let Some(media) = &self.media {
            let _ = call(media, "pause", &[]);
        }
        let _ = web_sys::Url::revoke_object_url(&self.url);
        self.root.remove();
    }

    /// The playhead on the tape.
    fn head(&self, now: f64) {
        let Some(duration) = self.duration.get().filter(|d| *d > 0.0) else { return };
        if let Some(head) = find::<Element>(&self.root, ".tlp-head") {
            let at = (now / duration).clamp(0.0, 1.0) * 100.0;
            set_style(&head, "transform", Some(&format!("translateX({at}%)")));
        }
    }

    /// A start of 0 and an end at the file's end are "the whole file", so the job adds no cut for them.
    fn trim(&self, start: Option<f64>, end: Option<f64>) -> Times {
        let tenth = |n: f64| (n * 10.0).round() / 10.0;
        let start = start.filter(|s| *s > 0.05).map(tenth);
        let end = end.filter(|e| self.duration.get().is_none_or(|d| *e < d - 0.05)).map(tenth);
        (start, end)
    }

    /// What a field or a thumb of the range now holds, as the times to keep; None where it is not a time.
    pub fn typed(&self, name: &str, value: &str, start: Option<f64>, end: Option<f64>) -> Option<Times> {
        let parsed = match name {
            "start" | "end" => {
                let parsed = parse_time(value);
                if parsed.is_some_and(f64::is_nan) {
                    return None;
                }
                parsed
            }
            _ => Some(kit::to_number(value)),
        };
        let whole = self.duration.get().unwrap_or(f64::MAX);
        Some(match name {
            // The thumbs keep a step between them.
            "from" => self.trim(parsed.map(|p| p.min(end.unwrap_or(whole) - 0.1).max(0.0)), end),
            "to" => self.trim(start, parsed.map(|p| p.max(start.unwrap_or(0.0) + 0.1))),
            "start" => self.trim(parsed, end),
            _ => self.trim(start, parsed),
        })
    }

    pub fn pressed(&self, act: &str, start: Option<f64>, end: Option<f64>) -> Option<Times> {
        let media = self.media.as_ref()?;
        let here = get(media, "currentTime").as_f64().unwrap_or_default();
        match act {
            "start-here" => Some(self.trim(Some(here), end)),
            "end-here" => Some(self.trim(start, Some(here))),
            _ => {
                if self.playing.get() {
                    let _ = call(media, "pause", &[]);
                } else {
                    kit::set(media, "currentTime", &start.unwrap_or(0.0).into());
                    let media = media.clone();
                    leptos::task::spawn_local(async move {
                        let _ = resolved(call(&media, "play", &[])).await;
                    });
                }
                None
            }
        }
    }

    pub fn duration(&self) -> Option<f64> {
        self.duration.get()
    }

    pub fn sync(&self, start: Option<f64>, end: Option<f64>, fast: bool, allow_fast: bool) {
        let duration = self.duration.get();
        let from = start.unwrap_or(0.0);
        let to = end.or(duration);
        self.end.set(to);
        let can_play = self.kind != Kind::Animation && !self.unplayable.get();
        show(&self.root, "[data-p=unplayable]", self.unplayable.get());
        show(&self.root, "[data-p=gif]", self.kind == Kind::Animation);
        say(&self.root, "[data-p=gif]", &self.tool.say(if duration.is_some() { "gif-range" } else { "gif-typed" }));

        show(&self.root, "[data-p=tape]", duration.is_some());
        if let Some(duration) = duration {
            let max = ((duration * 10.0).round() / 10.0).max(0.1);
            for (key, value) in [("from", from), ("to", to.unwrap_or(duration))] {
                if let Some(range) = input(&self.root, key) {
                    range.set_max(&max.to_string());
                    let value = if key == "to" && end.is_none() { max } else { value };
                    range.set_value(&value.to_string());
                    set_attr(&range, "aria-valuetext", Some(&clock(value)));
                }
            }
            if let Some(kept) = find::<Element>(&self.root, ".tlp-kept") {
                let a = (from / max).clamp(0.0, 1.0);
                let b = (to.unwrap_or(max) / max).clamp(a, 1.0);
                set_style(&kept, "transform", Some(&format!("translateX({}%) scaleX({})", a * 100.0, b - a)));
            }
        }

        let ordered = to.is_none_or(|to| from < to);
        let mut valid = true;
        for (key, held) in [("start", start), ("end", end)] {
            let Some(field) = input(&self.root, key) else { continue };
            let text = field.value();
            let typed = parse_time(&text);
            let ok = !typed.is_some_and(f64::is_nan);
            valid &= ok;
            // What is being typed is left alone while it means what is kept.
            let means = if key == "start" { self.trim(typed, None).0 } else { self.trim(None, typed).1 };
            if ok && means != held {
                field.set_value(&field_time(held));
            }
            set_attr(&field, "aria-invalid", (!ok || !ordered).then_some("true"));
            if key == "end" {
                let words = duration.map_or_else(|| self.tool.say("end-of-file"), |d| field_time(Some(d)));
                set_attr(&field, "placeholder", Some(&words));
            }
        }
        show(&self.root, "[data-p=bad]", !valid);
        show(&self.root, "[data-p=order]", valid && !ordered);
        say(&self.root, "[data-p=length]", &self.length(start, end));
        for act in ["start-here", "end-here", "play"] {
            show(&self.root, &["[data-act=", act, "]"].concat(), can_play);
        }
        if let Some(play) = find::<Element>(&self.root, "[data-act=play]") {
            pressed_words(&play, self.playing.get());
        }
        show(&self.root, "[data-p=fast]", allow_fast);
        if let Some(switch) = find::<Element>(&self.root, "[role=switch]") {
            self.tool.check(&switch, fast);
        }
    }

    /// How long the part kept is, in words.
    pub fn length(&self, start: Option<f64>, end: Option<f64>) -> String {
        let from = start.unwrap_or(0.0);
        match end.or(self.duration.get()) {
            Some(to) => self.tool.fill("clip-length", &[("len", &clock((to - from).max(0.0)))]),
            None => self.tool.fill("clip-open", &[("start", &clock(from))]),
        }
    }
}

struct Drag {
    handle: Handle,
    x: f64,
    y: f64,
    start: Crop,
}

pub struct CropEditor {
    tool: Tool,
    root: Element,
    url: String,
    kind: Kind,
    size: Cell<Option<(f64, f64)>>,
    unreadable: Cell<bool>,
    aspect: Cell<&'static str>,
    held: Cell<Option<Crop>>,
    drag: RefCell<Option<Drag>>,
}

/// The box kept, as the item holds it: None for the whole frame.
fn kept(next: Crop) -> Option<Crop> {
    (!crop::is_full(Some(next))).then(|| crop::clamp(next))
}

impl CropEditor {
    pub fn open(
        app: &impl Editing,
        host: &Element,
        id: u32,
        file: &web_sys::File,
        kind: Kind,
    ) -> Option<Rc<CropEditor>> {
        let root = copy_of(app.tool(), "crop")?;
        host.append_child(&root).ok()?;
        let url = object_url(file);
        let media: Element = find(&root, if kind == Kind::Video { ".tlp-frame video" } else { ".tlp-frame img" })?;
        let editor = Rc::new(CropEditor {
            tool: app.tool().clone(),
            root: root.clone(),
            url: url.clone(),
            kind,
            size: Cell::new(None),
            unreadable: Cell::new(false),
            aspect: Cell::new("free"),
            held: Cell::new(None),
            drag: RefCell::default(),
        });
        let ready = if kind == Kind::Video { "loadedmetadata" } else { "load" };
        for name in [ready, "error"] {
            let (app, editor, held) = (app.clone(), Rc::downgrade(&editor), media.clone());
            listen(&media, name, false, move |_| {
                let Some(editor) = editor.upgrade() else { return };
                let number = |key: &str| get(&held, key).as_f64().unwrap_or_default();
                let (w, h) = if editor.kind == Kind::Video {
                    (number("videoWidth"), number("videoHeight"))
                } else {
                    (number("naturalWidth"), number("naturalHeight"))
                };
                if name == "error" || w <= 0.0 || h <= 0.0 {
                    editor.unreadable.set(true);
                } else {
                    editor.size.set(Some((w, h)));
                    // The first frame is often black; show one a moment in.
                    let duration = number("duration");
                    if editor.kind == Kind::Video && duration.is_finite() {
                        kit::set(&held, "currentTime", &JsValue::from_f64((duration / 2.0).min(1.0)));
                    }
                }
                app.repaint();
            });
        }
        set_attr(&media, "src", Some(&url));
        set_attr(&media, "hidden", None);

        let over: HtmlElement = find(&root, "[data-p=over]")?;
        for name in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
            let (app, editor, over_held) = (app.clone(), Rc::downgrade(&editor), over.clone());
            listen(&over, name, false, move |event| {
                let Some(editor) = editor.upgrade() else { return };
                let pointer = event.unchecked_ref::<PointerEvent>();
                let (x, y) = (f64::from(pointer.client_x()), f64::from(pointer.client_y()));
                match name {
                    "pointerdown" => {
                        if pointer.button() != 0 {
                            return;
                        }
                        let handle = event
                            .target()
                            .and_then(|t| t.dyn_into::<Element>().ok())
                            .and_then(|t| t.closest("[data-handle]").ok().flatten())
                            .and_then(|t| t.get_attribute("data-handle"));
                        let Some(handle) = handle else { return };
                        event.prevent_default();
                        let _ = call(&over_held, "setPointerCapture", &[pointer.pointer_id().into()]);
                        let start = editor.held.get().unwrap_or(crop::FULL);
                        *editor.drag.borrow_mut() = Some(Drag { handle: Handle::named(&handle), x, y, start });
                    }
                    "pointermove" => {
                        let next = {
                            let drag = editor.drag.borrow();
                            let Some(d) = drag.as_ref() else { return };
                            let frame = over_held.get_bounding_client_rect();
                            if frame.width() == 0.0 || frame.height() == 0.0 {
                                return;
                            }
                            let (dx, dy) = ((x - d.x) / frame.width(), (y - d.y) / frame.height());
                            crop::drag(d.start, d.handle, dx, dy, editor.ratio(), editor.shape())
                        };
                        app.crop_to(id, kept(next));
                    }
                    _ => {
                        editor.drag.borrow_mut().take();
                        let _ = call(&over_held, "releasePointerCapture", &[pointer.pointer_id().into()]);
                    }
                }
            });
        }
        // A number left half typed is written back once its field is left.
        for field in all::<Element>(&root, "[data-p=fields] input") {
            let app = app.clone();
            listen(&field, "blur", false, move |_| app.repaint());
        }
        Some(editor)
    }

    pub fn close(&self) {
        let _ = web_sys::Url::revoke_object_url(&self.url);
        self.root.remove();
    }

    /// The file's own width over its height.
    fn shape(&self) -> f64 {
        self.size.get().map_or(1.0, |(w, h)| w / h)
    }

    fn ratio(&self) -> Option<f64> {
        let id = self.aspect.get();
        if id == "original" {
            return Some(self.shape());
        }
        crop::ASPECTS.iter().find(|a| a.0 == id).and_then(|a| a.1)
    }

    pub fn size(&self) -> Option<(f64, f64)> {
        self.size.get()
    }

    /// What the list of shapes or a number field now holds; None to leave the box as it is.
    pub fn typed(&self, name: &str, value: &str, held: Option<Crop>) -> Option<Option<Crop>> {
        let (width, height) = self.size.get()?;
        if name == "aspect" {
            let id = crop::ASPECTS.iter().find(|a| a.0 == value)?.0;
            self.aspect.set(id);
            // A shape starts as the largest box of that shape, centred, so the choice shows at once.
            return self.ratio().map(|r| kept(crop::fit_aspect(crop::FULL, r, self.shape())));
        }
        let n = kit::to_number(value);
        if value.trim().is_empty() || !n.is_finite() {
            return None;
        }
        let mut px = crop::pixels(held.unwrap_or(crop::FULL), width, height);
        let n = n.round();
        match name {
            "width" => px.width = n,
            "height" => px.height = n,
            "x" => px.x = n,
            _ => px.y = n,
        }
        // With a shape chosen, a new width sets the height and the other way round.
        if let Some(ratio) = self.ratio() {
            if name == "width" {
                px.height = (px.width / ratio).round();
            }
            if name == "height" {
                px.width = (px.height * ratio).round();
            }
        }
        Some(kept(Crop { x: px.x / width, y: px.y / height, w: px.width / width, h: px.height / height }))
    }

    pub fn reset(&self) {
        self.aspect.set("free");
    }

    pub fn sync(&self, held: Option<Crop>) {
        self.held.set(held);
        let unreadable = self.unreadable.get();
        show(&self.root, ".tlp-frame", !unreadable);
        show(&self.root, "[data-p=unreadable]", unreadable);
        let size = self.size.get().filter(|_| !unreadable);
        show(&self.root, "[data-p=over]", size.is_some());
        show(&self.root, "[data-p=fields]", size.is_some());
        let Some((width, height)) = size else { return };
        let c = held.unwrap_or(crop::FULL);
        if let Some(frame) = find::<Element>(&self.root, ".tlp-box") {
            for (name, value) in [("left", c.x), ("top", c.y), ("width", c.w), ("height", c.h)] {
                set_style(&frame, name, Some(&format!("{}%", value * 100.0)));
            }
        }
        if let Some(list) = find::<HtmlSelectElement>(&self.root, "[data-k=aspect]") {
            list.set_value(self.aspect.get());
        }
        let px = crop::pixels(c, width, height);
        for (key, value, max) in [
            ("width", px.width, width),
            ("height", px.height, height),
            ("x", px.x, width - 1.0),
            ("y", px.y, height - 1.0),
        ] {
            let Some(field) = input(&self.root, key) else { continue };
            field.set_max(&max.to_string());
            set_attr(&field, "min", Some(if matches!(key, "width" | "height") { "1" } else { "0" }));
            if !focused(&field) {
                field.set_value(&value.to_string());
            }
        }
        if let Some(reset) = find::<Element>(&self.root, "[data-act=crop-reset]") {
            set_attr(&reset, "disabled", held.is_none().then_some(""));
        }
        let (fw, fh) = (width.to_string(), height.to_string());
        let mut words = if crop::is_full(held) {
            self.tool.fill("crop-none", &[("w", &fw), ("h", &fh)])
        } else {
            let (w, h) = (px.width.to_string(), px.height.to_string());
            self.tool.fill("crop-keeps", &[("w", &w), ("h", &h), ("fw", &fw), ("fh", &fh)])
        };
        if matches!(self.kind, Kind::Video | Kind::Animation) {
            words = [words, self.tool.say("crop-whole")].join(" ");
        }
        say(&self.root, "[data-p=keeps]", &words);
    }
}
