//! The album viewer (`pages/album.rs`): a fresh order on each visit, arrows, keys and swipes, zoom and drag, share and
//! download in two sizes, and captions for a video. What each slide is stands on its button in the strip.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::{TimeoutHandle, document, set_timeout_with_handle, window};
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, File, HtmlAnchorElement, HtmlElement, HtmlImageElement, HtmlInputElement, KeyboardEvent,
    MouseEvent, PointerEvent, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition, Url, WheelEvent,
};

use super::dom::{all, find, set_attr, set_style};
use super::motion::motion_still;
use super::{field, listen, stay};
use crate::calc::album::{SWIPE, held, shuffled, turned, with_suffix, zoomed};
use crate::calc::html::esc;
use crate::i18n::use_t;

struct Drag {
    from: (f64, f64),
    offset: (f64, f64),
    pan: bool,
}

struct View {
    root: Element,
    stage: Element,
    strip: Element,
    at: usize,
    scale: f64,
    offset: (f64, f64),
    swiped: f64,
    drag: Option<Drag>,
    menu: Option<String>,
    captions: Option<String>,
    toast: Option<TimeoutHandle>,
}

type Shared = Rc<RefCell<View>>;

impl View {
    fn thumbs(&self) -> Vec<Element> {
        all(&self.strip, ".av__thumb")
    }

    fn current(&self) -> Option<Element> {
        self.thumbs().into_iter().nth(self.at)
    }

    fn is_image(&self) -> bool {
        self.current().is_some_and(|slide| slide.get_attribute("data-kind").as_deref() == Some("image"))
    }

    fn part<T: JsCast>(&self, selector: &str) -> Option<T> {
        find(&self.root, selector)
    }

    /// The stage's size, and `point` of the window as measured from its middle.
    fn about_middle(&self, point: (f64, f64)) -> ((f64, f64), (f64, f64)) {
        let rect = self.stage.get_bounding_client_rect();
        let size = (rect.width(), rect.height());
        ((point.0 - rect.left() - size.0 / 2.0, point.1 - rect.top() - size.1 / 2.0), size)
    }

    fn placed(&self) {
        let Some(picture) = self.part::<Element>(".av__img") else { return };
        let transform = [
            "translate(",
            &super::dom::px(self.offset.0 + self.swiped),
            ",",
            &super::dom::px(self.offset.1),
            ") scale(",
            &super::dom::number(self.scale),
            ")",
        ]
        .concat();
        set_style(&picture, "transform", Some(&transform));
        let list = picture.class_list();
        let _ = list.toggle_with_force("is-zoomed", self.scale > 1.0);
        let _ = list.toggle_with_force("is-grabbing", self.drag.is_some());
        let _ = list.toggle_with_force("is-active", self.drag.is_some() || self.swiped != 0.0);
        if let Some(out) = self.part::<Element>("[data-act=out]") {
            set_attr(&out, "disabled", (self.scale <= 1.0).then_some(""));
        }
    }

    fn zoom(&mut self, next: f64, point: Option<(f64, f64)>) {
        let (at, size) = self.about_middle(point.unwrap_or_default());
        let at = if point.is_some() { at } else { (0.0, 0.0) };
        (self.scale, self.offset) = zoomed(self.scale, self.offset, next, at, size);
        self.placed();
    }

    fn menu(&mut self, open: Option<String>) {
        self.menu = open;
        for wrap in all::<Element>(&self.root, ".av__menu-wrap") {
            let Some(menu) = find::<Element>(&wrap, ".av__menu") else { continue };
            let shown = menu.get_attribute("data-menu") == self.menu;
            set_attr(&menu, "hidden", (!shown).then_some(""));
            if let Some(button) = find::<Element>(&wrap, "button[aria-haspopup]") {
                set_attr(&button, "aria-expanded", Some(if shown { "true" } else { "false" }));
            }
        }
    }

    fn drop_captions(&mut self) {
        if let Some(url) = self.captions.take() {
            let _ = Url::revoke_object_url(&url);
        }
    }

    /// Puts the slide at `self.at` on the stage.
    fn draw(&mut self) {
        let thumbs = self.thumbs();
        let Some(slide) = thumbs.get(self.at) else { return };
        let get = |name: &str| slide.get_attribute(name).unwrap_or_default();
        let image = get("data-kind") == "image";
        self.scale = 1.0;
        self.offset = (0.0, 0.0);
        self.swiped = 0.0;
        self.drag = None;
        self.menu(None);
        self.drop_captions();
        let html = if image {
            [
                r#"<img class="av__placeholder" alt="" aria-hidden="true" draggable="false" src=""#,
                &esc(&get("data-thumb")),
                r#""><img class="av__img" draggable="false" alt=""#,
                &esc(&get("aria-label")),
                r#"" src=""#,
                &esc(&get("data-src")),
                r#"">"#,
            ]
            .concat()
        } else {
            [
                r#"<video class="av__video" controls autoplay loop playsinline preload="auto" poster=""#,
                &esc(&get("data-thumb")),
                r#"" src=""#,
                &esc(&get("data-src")),
                r#""></video>"#,
            ]
            .concat()
        };
        if let Some(shown) = self.part::<Element>(".av__shown") {
            shown.set_inner_html(&html);
        }
        for (i, thumb) in thumbs.iter().enumerate() {
            let on = i == self.at;
            let _ = thumb.class_list().toggle_with_force("is-active", on);
            set_attr(thumb, "aria-selected", Some(if on { "true" } else { "false" }));
        }
        for (selector, shown) in [("[data-for=image]", image), ("[data-for=video]", !image)] {
            if let Some(group) = self.part::<Element>(selector) {
                set_attr(&group, "hidden", (!shown).then_some(""));
            }
        }
        for button in all::<Element>(&self.root, "button[data-act=share], button[data-act=download]") {
            if button.closest(".av__menu").ok().flatten().is_none() {
                set_attr(&button, "aria-haspopup", image.then_some("menu"));
                set_attr(&button, "aria-expanded", image.then_some("false"));
            }
        }
        if let Some(counter) = self.part::<Element>(".av__counter") {
            counter.set_text_content(Some(&[(self.at + 1).to_string(), thumbs.len().to_string()].join(" / ")));
        }
        self.placed();
        self.settled();
        let options = ScrollIntoViewOptions::new();
        options.set_behavior(if motion_still() { ScrollBehavior::Instant } else { ScrollBehavior::Smooth });
        options.set_inline(ScrollLogicalPosition::Center);
        options.set_block(ScrollLogicalPosition::Nearest);
        slide.scroll_into_view_with_scroll_into_view_options(&options);
        preload(&thumbs, self.at);
    }

    /// A picture already in the browser's cache fires no `load`.
    fn settled(&self) {
        let Some(picture) = self.part::<HtmlImageElement>(".av__img") else { return };
        if picture.complete() && picture.natural_width() > 0 {
            self.loaded();
        }
    }

    fn loaded(&self) {
        if let Some(picture) = self.part::<Element>(".av__img") {
            let _ = picture.class_list().add_1("is-loaded");
        }
        if let Some(under) = self.part::<Element>(".av__placeholder") {
            let _ = under.class_list().add_1("is-hidden");
        }
    }

    fn turn(&mut self, by: isize) {
        self.at = turned(self.at, by, self.thumbs().len());
        self.draw();
    }

    fn shuffle(&mut self) {
        let thumbs = self.thumbs();
        for at in shuffled(thumbs.len(), js_sys::Math::random) {
            let _ = self.strip.append_child(&thumbs[at]);
        }
        self.at = 0;
        self.draw();
    }
}

/// The three on either side, so a turn is instant: the display copy of a photo, the poster of a video.
fn preload(thumbs: &[Element], at: usize) {
    for by in [-3, -2, -1, 1, 2, 3] {
        let Some(slide) = thumbs.get(turned(at, by, thumbs.len())) else { continue };
        let name = if slide.get_attribute("data-kind").as_deref() == Some("image") { "data-src" } else { "data-thumb" };
        if let (Ok(image), Some(src)) = (HtmlImageElement::new(), slide.get_attribute(name)) {
            image.set_src(&src);
        }
    }
}

fn say(view: &Shared, words: &str) {
    let Some(toast) = view.borrow().part::<Element>(".av__toast") else { return };
    toast.set_text_content(Some(words));
    set_attr(&toast, "hidden", None);
    if let Some(timer) = view.borrow_mut().toast.take() {
        timer.clear();
    }
    let timer = set_timeout_with_handle(move || set_attr(&toast, "hidden", Some("")), Duration::from_millis(1800));
    view.borrow_mut().toast = timer.ok();
}

/// Back where the reader came from when that was the library, so that its place is kept.
fn close() {
    let from = Url::new(&document().referrer()).ok();
    let here = window().location().origin().unwrap_or_default();
    let shelf = from.is_some_and(|url| url.origin() == here && url.pathname() == "/library");
    match window().history() {
        Ok(history) if shelf && history.length().unwrap_or(0) > 1 => {
            let _ = history.back();
        }
        _ => stay::go("/library"),
    }
}

fn absolute(src: &str) -> String {
    let origin = window().location().origin().unwrap_or_default();
    Url::new_with_base(src, &origin).map_or_else(|_| src.to_owned(), |url| url.href())
}

fn save(url: &str, name: &str) {
    let Ok(link) = document().create_element("a") else { return };
    let link: HtmlAnchorElement = link.unchecked_into();
    link.set_href(url);
    link.set_download(name);
    link.set_rel("noopener");
    let Some(body) = document().body() else { return };
    if body.append_child(&link).is_ok() {
        link.click();
        link.remove();
    }
}

/// Calls `navigator.<of>.<name>(value)`, or `navigator.<name>(value)`, and gives its promise.
fn asked(of: Option<&str>, name: &str, value: &JsValue) -> Option<js_sys::Promise> {
    let mut object: JsValue = window().navigator().into();
    if let Some(of) = of {
        object = field(&object, of);
    }
    let call = field(&object, name).dyn_into::<js_sys::Function>().ok()?;
    call.call1(&object, value).ok()?.dyn_into().ok()
}

/// The share sheet where the browser has one, else the link copied.
fn share(view: Shared, src: &str) {
    let url = absolute(src);
    let title = view.borrow().root.get_attribute("aria-label").unwrap_or_default();
    let data = js_sys::Object::new();
    for (name, value) in [("title", &title), ("text", &title), ("url", &url)] {
        let _ = js_sys::Reflect::set(&data, &name.into(), &value.as_str().into());
    }
    let sheet = asked(None, "share", &data);
    let copied = sheet.is_none().then(|| asked(Some("clipboard"), "writeText", &url.as_str().into()));
    spawn_local(async move {
        let t = use_t("library");
        if let Some(sheet) = sheet {
            // A rejected promise is a sheet the reader closed.
            let _ = wasm_bindgen_futures::JsFuture::from(sheet).await;
            return;
        }
        let done = match copied.flatten() {
            Some(write) => wasm_bindgen_futures::JsFuture::from(write).await.is_ok(),
            None => false,
        };
        say(
            &view,
            if done { t.s("album-link-copied", "Link copied") } else { t.s("album-share-failed", "Could not share") },
        );
    });
}

/// Share or download. A video has one copy and it goes at once; a photo asks which.
fn give(view: &Shared, act: &str, quality: Option<String>) {
    let Some(slide) = view.borrow().current() else { return };
    let get = |name: &str| slide.get_attribute(name).unwrap_or_default();
    let image = get("data-kind") == "image";
    if image && quality.is_none() {
        let mut view = view.borrow_mut();
        let open = (view.menu.as_deref() != Some(act)).then(|| act.to_owned());
        view.menu(open);
        return;
    }
    let full = quality.as_deref() == Some("full");
    let url = get(if image && full { "data-full" } else { "data-src" });
    let name = get("data-name");
    let name = if image && !full { with_suffix(&name, "-optimized") } else { name };
    view.borrow_mut().menu(None);
    if act == "download" {
        save(&url, &name);
    } else {
        share(view.clone(), &url);
    }
}

fn captions(view: Shared, file: File) {
    spawn_local(async move {
        let Ok(head) = file.slice_with_i32_and_i32(0, 16) else { return };
        let Ok(text) = wasm_bindgen_futures::JsFuture::from(head.text()).await else { return };
        let text = text.as_string().unwrap_or_default();
        let t = use_t("f-access");
        if !text.trim_start_matches('\u{feff}').starts_with("WEBVTT") {
            say(&view, t.s("cap-invalid", "That is not a WebVTT file."));
            return;
        }
        let Ok(url) = Url::create_object_url_with_blob(&file) else { return };
        let Some(video) = view.borrow().part::<Element>(".av__video") else { return };
        view.borrow_mut().drop_captions();
        let html = [r#"<track kind="captions" label="WebVTT" default src=""#, &esc(&url), r#"">"#].concat();
        video.set_inner_html(&html);
        view.borrow_mut().captions = Some(url);
        say(&view, t.s("cap-loaded", "Captions loaded."));
    });
}

fn pressed(view: &Shared, event: &Event) {
    let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if at.closest(".av__menu-wrap").ok().flatten().is_none() {
        view.borrow_mut().menu(None);
    }
    if let Ok(Some(thumb)) = at.closest(".av__thumb") {
        let mut view = view.borrow_mut();
        if let Some(i) = view.thumbs().iter().position(|other| *other == thumb) {
            view.at = i;
            view.draw();
        }
        return;
    }
    let Ok(Some(button)) = at.closest("[data-act]") else { return };
    let act = button.get_attribute("data-act").unwrap_or_default();
    match act.as_str() {
        "close" => {
            let click = event.unchecked_ref::<MouseEvent>();
            if !(click.ctrl_key() || click.meta_key() || click.shift_key() || click.alt_key()) {
                event.prevent_default();
                close();
            }
        }
        "prev" => view.borrow_mut().turn(-1),
        "next" => view.borrow_mut().turn(1),
        "shuffle" => view.borrow_mut().shuffle(),
        "in" | "out" => {
            let mut view = view.borrow_mut();
            let next = if act == "in" { view.scale * 1.3 } else { view.scale / 1.3 };
            view.zoom(next, None);
        }
        "share" | "download" => give(view, &act, button.get_attribute("data-quality")),
        "captions" => {
            let input = view.borrow().part::<HtmlInputElement>("input[type=file]");
            if let Some(input) = input {
                input.click();
            }
        }
        _ => {}
    }
}

fn key(view: &Shared, event: &KeyboardEvent) {
    // The browser's own zoom and history keys, and a dialog over the page, are not ours.
    if event.ctrl_key() || event.meta_key() || event.alt_key() || event.default_prevented() {
        return;
    }
    if document().query_selector("[role=dialog][data-state=open]").ok().flatten().is_some() {
        return;
    }
    match event.key().as_str() {
        "ArrowLeft" => view.borrow_mut().turn(-1),
        "ArrowRight" => view.borrow_mut().turn(1),
        "Escape" => {
            if view.borrow().menu.is_some() {
                view.borrow_mut().menu(None);
            } else {
                close();
            }
        }
        plus @ ("+" | "=" | "-" | "_") => {
            let mut view = view.borrow_mut();
            if view.is_image() {
                let next = if matches!(plus, "+" | "=") { view.scale * 1.3 } else { view.scale / 1.3 };
                view.zoom(next, None);
            }
        }
        _ => {}
    }
}

fn point(event: &MouseEvent) -> (f64, f64) {
    (f64::from(event.client_x()), f64::from(event.client_y()))
}

/// A swipe turns the slide, or a drag moves a zoomed picture. A video keeps its own controls.
fn gestures(view: &Shared, stage: &Element) {
    let on = |name: &str, run: fn(&mut View, &Event)| {
        let view = view.clone();
        listen(stage, name, false, move |event| run(&mut view.borrow_mut(), &event));
    };
    on("pointerdown", |view, event| {
        let pointer = event.unchecked_ref::<PointerEvent>();
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if !view.is_image() || at.closest("button").ok().flatten().is_some() {
            return;
        }
        let _ = at.set_pointer_capture(pointer.pointer_id());
        view.drag = Some(Drag { from: point(pointer), offset: view.offset, pan: view.scale > 1.0 });
        view.placed();
    });
    on("pointermove", |view, event| {
        let now = point(event.unchecked_ref::<PointerEvent>());
        let Some(drag) = &view.drag else { return };
        let moved = (now.0 - drag.from.0, now.1 - drag.from.1);
        if drag.pan {
            let to = (drag.offset.0 + moved.0, drag.offset.1 + moved.1);
            view.offset = held(to, view.scale, view.about_middle((0.0, 0.0)).1);
        } else {
            view.swiped = moved.0;
        }
        view.placed();
    });
    for name in ["pointerup", "pointercancel"] {
        on(name, |view, event| {
            let now = point(event.unchecked_ref::<PointerEvent>());
            let Some(drag) = view.drag.take() else { return };
            view.swiped = 0.0;
            if !drag.pan && (now.0 - drag.from.0).abs() >= SWIPE {
                view.turn(if now.0 < drag.from.0 { 1 } else { -1 });
            } else {
                view.placed();
            }
        });
    }
    on("dblclick", |view, event| {
        let at = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if !view.is_image() || at.is_some_and(|at| at.closest("button").ok().flatten().is_some()) {
            return;
        }
        let next = if view.scale > 1.0 { 1.0 } else { 2.5 };
        view.zoom(next, Some(point(event.unchecked_ref::<MouseEvent>())));
    });
    // A wheel zooms a photo, and must be able to stop the browser doing something else with it.
    let wheeled = view.clone();
    let wheel = wasm_bindgen::prelude::Closure::<dyn FnMut(Event)>::new(move |event: Event| {
        let mut view = wheeled.borrow_mut();
        if !view.is_image() {
            return;
        }
        event.prevent_default();
        let turned = event.unchecked_ref::<WheelEvent>();
        let next = if turned.delta_y() < 0.0 { view.scale * 1.18 } else { view.scale / 1.18 };
        view.zoom(next, Some(point(turned)));
    })
    .into_js_value();
    let options = web_sys::AddEventListenerOptions::new();
    options.set_passive(false);
    let _ =
        stage.add_event_listener_with_callback_and_add_event_listener_options("wheel", wheel.unchecked_ref(), &options);
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-album-viewer]") else { return };
    let (Some(stage), Some(strip)) = (find::<Element>(&root, ".av__stage"), find::<Element>(&root, ".av__strip"))
    else {
        return;
    };
    let view: Shared = Rc::new(RefCell::new(View {
        root: root.clone(),
        stage: stage.clone(),
        strip,
        at: 0,
        scale: 1.0,
        offset: (0.0, 0.0),
        swiped: 0.0,
        drag: None,
        menu: None,
        captions: None,
        toast: None,
    }));
    let pressing = view.clone();
    listen(&root, "click", false, move |event| pressed(&pressing, &event));
    let typing = view.clone();
    listen(&window(), "keydown", false, move |event| key(&typing, event.unchecked_ref()));
    // `load` does not bubble: it is heard on the way down.
    let loading = view.clone();
    listen(&root, "load", true, move |event| {
        let picture = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok());
        if picture.is_some_and(|p| p.class_list().contains("av__img")) {
            loading.borrow().loaded();
        }
    });
    let chosen = view.clone();
    listen(&root, "change", false, move |event| {
        let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        if let Some(file) = input.files().and_then(|files| files.get(0)) {
            captions(chosen.clone(), file);
        }
        input.set_value("");
    });
    gestures(&view, &stage);
    view.borrow_mut().shuffle();
}
