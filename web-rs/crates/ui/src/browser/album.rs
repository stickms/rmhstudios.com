//! The album viewer in the browser (`components/library/AlbumViewer.tsx`): a shuffled order, arrows, keys and swipes,
//! zoom and pan, share and download, captions for a video. Every slide is read from its thumbnail's `data-`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{Array, Function, Math, Object, Promise, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Element, Event, HtmlAnchorElement, HtmlElement, HtmlImageElement, HtmlInputElement, KeyboardEvent, PointerEvent,
    ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition, WheelEvent,
};

use super::dom::{self, Listener, all, find, on, set_attr, set_style};
use crate::i18n::use_t;
use crate::islands::{toast, tooltip};

const MAX_SCALE: f64 = 6.0;
/// Pixels before a horizontal drag counts as a swipe.
const SWIPE: f64 = 60.0;

#[derive(Clone, Default)]
struct Slide {
    video: bool,
    src: String,
    full: String,
    thumb: String,
    alt: String,
    download: String,
}

struct Drag {
    x: f64,
    y: f64,
    from: (f64, f64),
    pan: bool,
}

#[derive(Default)]
struct State {
    slides: Vec<Slide>,
    thumbs: Vec<Element>,
    order: Vec<usize>,
    pos: usize,
    scale: f64,
    offset: (f64, f64),
    swipe: f64,
    drag: Option<Drag>,
    menu: Option<String>,
    captions: Option<String>,
    /// The listeners of the picture on the stage.
    loading: Vec<Listener>,
    toast: u32,
}

#[derive(Clone)]
struct Viewer {
    root: Element,
    stage: Element,
    state: Rc<RefCell<State>>,
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".av[data-album]") else { return };
    let Some(stage) = find::<Element>(&root, ".av__stage") else { return };
    let thumbs = all::<Element>(&root, ".av__thumb");
    let slides: Vec<Slide> = thumbs
        .iter()
        .map(|thumb| {
            let of = |name: &str| thumb.get_attribute(name).unwrap_or_default();
            Slide {
                video: of("data-type") == "video",
                src: of("data-src"),
                full: of("data-full"),
                thumb: of("data-thumb"),
                alt: of("aria-label"),
                download: of("data-download"),
            }
        })
        .collect();
    if slides.is_empty() {
        return;
    }
    let state = State { order: (0..slides.len()).collect(), slides, thumbs, scale: 1.0, ..State::default() };
    let viewer = Viewer { root, stage, state: Rc::new(RefCell::new(state)) };
    tooltip::labels(&viewer.root);
    viewer.listen();
    viewer.shuffle();
}

impl Viewer {
    fn keep(listener: Listener) {
        // For the life of the page.
        std::mem::forget(listener);
    }

    fn listen(&self) {
        let heard = self.clone();
        Self::keep(on(&self.root, "click", move |event| heard.click(&event)));
        let heard = self.clone();
        Self::keep(on(&document(), "pointerdown", move |event| {
            let inside = event
                .target()
                .and_then(|at| at.dyn_into::<Element>().ok())
                .is_some_and(|at| at.closest(".av__menu-wrap").ok().flatten().is_some());
            if !inside {
                heard.show_menu(None);
            }
        }));
        let heard = self.clone();
        Self::keep(on(&window(), "keydown", move |event| {
            let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
            match key.as_str() {
                "ArrowLeft" => heard.go(-1),
                "ArrowRight" => heard.go(1),
                "Escape" => {
                    let menu = heard.state.borrow().menu.is_some();
                    if menu { heard.show_menu(None) } else { close() }
                }
                "+" | "=" => heard.zoom_by(1.3),
                "-" | "_" => heard.zoom_by(1.0 / 1.3),
                _ => {}
            }
        }));
        let heard = self.clone();
        Self::keep(on(&self.stage, "wheel", move |event| {
            let Some(wheel) = event.dyn_ref::<WheelEvent>() else { return };
            if heard.slide().video {
                return;
            }
            event.prevent_default();
            let by = if wheel.delta_y() < 0.0 { 1.18 } else { 1.0 / 1.18 };
            let scale = heard.state.borrow().scale;
            heard.zoom_at(scale * by, f64::from(wheel.client_x()), f64::from(wheel.client_y()));
        }));
        let heard = self.clone();
        Self::keep(on(&self.stage, "pointerdown", move |event| heard.down(&event)));
        let heard = self.clone();
        Self::keep(on(&self.stage, "pointermove", move |event| heard.moved(&event)));
        for name in ["pointerup", "pointercancel"] {
            let heard = self.clone();
            Self::keep(on(&self.stage, name, move |event| heard.up(&event)));
        }
        let heard = self.clone();
        Self::keep(on(&self.stage, "dblclick", move |event| {
            let Some(mouse) = event.dyn_ref::<web_sys::MouseEvent>() else { return };
            if heard.slide().video || on_a_button(&event) {
                return;
            }
            let zoomed = heard.state.borrow().scale > 1.0;
            if zoomed {
                heard.rest();
                heard.place();
            } else {
                heard.zoom_at(2.5, f64::from(mouse.client_x()), f64::from(mouse.client_y()));
            }
        }));
        if let Some(input) = find::<HtmlInputElement>(&self.root, "[data-captions]") {
            let heard = self.clone();
            let field = input.clone();
            Self::keep(on(&input, "change", move |_| {
                let file = field.files().and_then(|files| files.get(0));
                field.set_value("");
                if let Some(file) = file {
                    let heard = heard.clone();
                    leptos::task::spawn_local(async move { heard.captions(file).await });
                }
            }));
        }
    }

    fn slide(&self) -> Slide {
        let state = self.state.borrow();
        state.slides[state.order[state.pos]].clone()
    }

    fn click(&self, event: &Event) {
        let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(thumb)) = at.closest(".av__thumb") {
            let pos = {
                let state = self.state.borrow();
                state.order.iter().position(|&slide| state.thumbs[slide] == thumb)
            };
            if let Some(pos) = pos {
                self.turn_to(pos);
            }
            return;
        }
        if let Ok(Some(back)) = at.closest("[data-close]") {
            event.prevent_default();
            drop(back);
            close();
            return;
        }
        let Some(act) = dom::act(event) else { return };
        match act.as_str() {
            "prev" => self.go(-1),
            "next" => self.go(1),
            "zoom-in" => self.zoom_by(1.3),
            "zoom-out" => self.zoom_by(1.0 / 1.3),
            "shuffle" => self.shuffle(),
            // A video has one quality, so it acts at once; a picture asks which.
            "share" | "download" => {
                let slide = self.slide();
                if slide.video {
                    if act == "share" { self.share(&slide.src) } else { save(&slide.src, &slide.download) }
                } else {
                    let open = self.state.borrow().menu.as_deref() == Some(act.as_str());
                    self.show_menu((!open).then_some(act.as_str()));
                }
            }
            "share-full" | "share-optimized" | "download-full" | "download-optimized" => {
                let slide = self.slide();
                if slide.video {
                    return;
                }
                let full = act.ends_with("-full");
                let url = if full { &slide.full } else { &slide.src };
                if act.starts_with("share") {
                    self.share(url);
                } else if full {
                    save(url, &slide.download);
                } else {
                    save(url, &optimized(&slide.download));
                }
                self.show_menu(None);
            }
            "captions" => {
                if let Some(input) = find::<HtmlElement>(&self.root, "[data-captions]") {
                    input.click();
                }
            }
            _ => {}
        }
    }

    fn show_menu(&self, which: Option<&str>) {
        self.state.borrow_mut().menu = which.map(str::to_owned);
        for menu in all::<Element>(&self.root, "[data-menu]") {
            let of = menu.get_attribute("data-menu");
            set_attr(&menu, "hidden", (of.as_deref() != which).then_some(""));
        }
        for button in all::<Element>(&self.root, "[aria-haspopup]") {
            let open = button.get_attribute("data-act");
            let open = open.as_deref() == which && which.is_some();
            set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
        }
    }

    fn go(&self, by: isize) {
        let pos = {
            let state = self.state.borrow();
            (state.pos as isize + by).rem_euclid(state.order.len() as isize) as usize
        };
        self.turn_to(pos);
    }

    /// A new random order, from its start.
    fn shuffle(&self) {
        {
            let mut state = self.state.borrow_mut();
            for i in (1..state.order.len()).rev() {
                let j = (Math::random() * (i + 1) as f64).floor() as usize;
                state.order.swap(i, j.min(i));
            }
            if let Some(strip) = find::<Element>(&self.root, ".av__strip") {
                for &slide in &state.order {
                    let _ = strip.append_child(&state.thumbs[slide]);
                }
            }
        }
        self.turn_to(0);
    }

    fn rest(&self) {
        let mut state = self.state.borrow_mut();
        state.scale = 1.0;
        state.offset = (0.0, 0.0);
        state.swipe = 0.0;
    }

    fn turn_to(&self, pos: usize) {
        self.state.borrow_mut().pos = pos;
        self.rest();
        self.show_menu(None);
        let (slide, count) = {
            let state = self.state.borrow();
            for (at, &slide) in state.order.iter().enumerate() {
                let thumb = &state.thumbs[slide];
                let active = at == pos;
                let flag = if active { "true" } else { "false" };
                set_attr(thumb, "aria-selected", Some(flag));
                set_attr(thumb, "data-active", Some(flag));
                let _ = thumb.class_list().toggle_with_force("is-active", active);
                if active {
                    let options = ScrollIntoViewOptions::new();
                    options.set_behavior(ScrollBehavior::Smooth);
                    options.set_inline(ScrollLogicalPosition::Center);
                    options.set_block(ScrollLogicalPosition::Nearest);
                    thumb.scroll_into_view_with_scroll_into_view_options(&options);
                }
            }
            (state.slides[state.order[pos]].clone(), state.order.len())
        };
        if let Some(counter) = find::<Element>(&self.root, ".av__counter") {
            counter.set_text_content(Some(&format!("{} / {count}", pos + 1)));
        }
        for group in all::<Element>(&self.root, "[data-for]") {
            let fits = group.get_attribute("data-for").as_deref() == Some(if slide.video { "video" } else { "image" });
            set_attr(&group, "hidden", (!fits).then_some(""));
        }
        for button in all::<Element>(&self.root, "[data-act=share], [data-act=download]") {
            set_attr(&button, "aria-haspopup", (!slide.video).then_some("menu"));
            set_attr(&button, "aria-expanded", (!slide.video).then_some("false"));
        }
        // A caption file belongs to the video it was loaded for.
        if let Some(old) = self.state.borrow_mut().captions.take() {
            let _ = web_sys::Url::revoke_object_url(&old);
        }
        self.draw(&slide);
        self.place();
        self.preload();
    }

    /// The slide's picture or video on the stage, the old one gone.
    fn draw(&self, slide: &Slide) {
        self.state.borrow_mut().loading.clear();
        let Some(media) = find::<Element>(&self.stage, "[data-media]") else { return };
        let esc = dom::esc;
        if slide.video {
            media.set_inner_html(&format!(
                r#"<video class="av__video" src="{}" poster="{}" controls autoplay loop playsinline preload="auto"></video>"#,
                esc(&slide.src),
                esc(&slide.thumb),
            ));
            return;
        }
        media.set_inner_html(&format!(
            r#"<img src="{}" alt="" aria-hidden="true" class="av__placeholder" draggable="false"><img src="{}" alt="{}" class="av__img" draggable="false">"#,
            esc(&slide.thumb),
            esc(&slide.src),
            esc(&slide.alt),
        ));
        let Some(picture) = find::<HtmlImageElement>(&media, ".av__img") else { return };
        let under = find::<Element>(&media, ".av__placeholder");
        let shown = {
            let picture = picture.clone();
            move || {
                let _ = picture.class_list().add_1("is-loaded");
                if let Some(under) = &under {
                    let _ = under.class_list().add_1("is-hidden");
                }
            }
        };
        // One already cached says nothing again.
        if picture.complete() && picture.natural_width() > 0 {
            shown();
        } else {
            let listener = on(&picture, "load", move |_| shown());
            self.state.borrow_mut().loading.push(listener);
        }
    }

    /// The three on either side, so that turning to them is at once.
    fn preload(&self) {
        let state = self.state.borrow();
        let count = state.order.len() as isize;
        for by in (-3..=3).filter(|&by| by != 0) {
            let at = (state.pos as isize + by).rem_euclid(count) as usize;
            let slide = &state.slides[state.order[at]];
            if let Ok(image) = HtmlImageElement::new() {
                image.set_src(if slide.video { &slide.thumb } else { &slide.src });
            }
        }
    }

    /// The picture where the zoom, the pan and the swipe have it.
    fn place(&self) {
        let state = self.state.borrow();
        let zoomed = state.scale > 1.0;
        if let Some(out) = find::<Element>(&self.root, "[data-act=zoom-out]") {
            set_attr(&out, "disabled", (!zoomed).then_some(""));
        }
        let Some(picture) = find::<Element>(&self.stage, ".av__img") else { return };
        let (x, y) = state.offset;
        let transform = format!("translate({}px, {y}px) scale({})", x + state.swipe, state.scale);
        set_style(&picture, "transform", Some(&transform));
        let classes = picture.class_list();
        let _ = classes.toggle_with_force("is-zoomed", zoomed);
        let grabbing = state.drag.is_some();
        let _ = classes.toggle_with_force("is-grabbing", grabbing);
        let _ = classes.toggle_with_force("is-active", grabbing || state.swipe != 0.0);
    }

    fn clamped(&self, x: f64, y: f64, scale: f64) -> (f64, f64) {
        let rect = self.stage.get_bounding_client_rect();
        let (most_x, most_y) = ((scale - 1.0) * rect.width() / 2.0, (scale - 1.0) * rect.height() / 2.0);
        (x.clamp(-most_x, most_x), y.clamp(-most_y, most_y))
    }

    /// Zooms toward a point of the window, which stays where it is.
    fn zoom_at(&self, next: f64, client_x: f64, client_y: f64) {
        let rect = self.stage.get_bounding_client_rect();
        let next = next.clamp(1.0, MAX_SCALE);
        let (scale, (px, py)) = {
            let state = self.state.borrow();
            (state.scale, state.offset)
        };
        let cx = client_x - rect.left() - rect.width() / 2.0;
        let cy = client_y - rect.top() - rect.height() / 2.0;
        let offset = if next <= 1.0 {
            (0.0, 0.0)
        } else {
            let ratio = next / scale;
            self.clamped(cx - (cx - px) * ratio, cy - (cy - py) * ratio, next)
        };
        {
            let mut state = self.state.borrow_mut();
            state.scale = next;
            state.offset = offset;
        }
        self.place();
    }

    fn zoom_by(&self, by: f64) {
        let rect = self.stage.get_bounding_client_rect();
        let scale = self.state.borrow().scale;
        self.zoom_at(scale * by, rect.left() + rect.width() / 2.0, rect.top() + rect.height() / 2.0);
    }

    fn down(&self, event: &Event) {
        let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
        // A video's controls take their own, and so do the arrows.
        if self.slide().video || on_a_button(event) {
            return;
        }
        if let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) {
            let _ = at.set_pointer_capture(pointer.pointer_id());
        }
        {
            let mut state = self.state.borrow_mut();
            let pan = state.scale > 1.0;
            let from = state.offset;
            state.drag = Some(Drag { x: f64::from(pointer.client_x()), y: f64::from(pointer.client_y()), from, pan });
        }
        self.place();
    }

    fn moved(&self, event: &Event) {
        let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
        let (x, y) = (f64::from(pointer.client_x()), f64::from(pointer.client_y()));
        let Some((dx, dy, from, pan, scale)) = self
            .state
            .borrow()
            .drag
            .as_ref()
            .map(|drag| (x - drag.x, y - drag.y, drag.from, drag.pan, self.state.borrow().scale))
        else {
            return;
        };
        if pan {
            let offset = self.clamped(from.0 + dx, from.1 + dy, scale);
            self.state.borrow_mut().offset = offset;
        } else {
            self.state.borrow_mut().swipe = dx;
        }
        self.place();
    }

    fn up(&self, event: &Event) {
        let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
        let Some(drag) = self.state.borrow_mut().drag.take() else { return };
        self.state.borrow_mut().swipe = 0.0;
        let dx = f64::from(pointer.client_x()) - drag.x;
        if !drag.pan && dx <= -SWIPE {
            self.go(1);
        } else if !drag.pan && dx >= SWIPE {
            self.go(-1);
        } else {
            self.place();
        }
    }

    fn toast(&self, text: &str) {
        let Some(said) = find::<Element>(&self.stage, ".av__toast") else { return };
        said.set_text_content(Some(text));
        set_attr(&said, "hidden", None);
        let turn = {
            let mut state = self.state.borrow_mut();
            state.toast += 1;
            state.toast
        };
        let state = self.state.clone();
        set_timeout(
            move || {
                if state.borrow().toast == turn {
                    set_attr(&said, "hidden", Some(""));
                }
            },
            Duration::from_millis(1800),
        );
    }

    /// The share sheet, or the link on the clipboard.
    fn share(&self, src: &str) {
        let origin = window().location().origin().unwrap_or_default();
        let url = web_sys::Url::new_with_base(src, &origin).map_or_else(|_| src.to_owned(), |url| url.href());
        let title = self.root.get_attribute("data-title").unwrap_or_default();
        let navigator = window().navigator();
        let sheet = Reflect::get(&navigator, &"share".into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
        if let Some(sheet) = sheet {
            let data = Object::new();
            for (name, value) in [("title", &title), ("text", &title), ("url", &url)] {
                let _ = Reflect::set(&data, &name.into(), &JsValue::from_str(value));
            }
            // Called now, while the press still counts. A sheet shut by the reader is not an error to say.
            let _ = sheet.apply(&navigator, &Array::of1(&data));
            return;
        }
        let written: Promise = navigator.clipboard().write_text(&url);
        let viewer = self.clone();
        leptos::task::spawn_local(async move {
            let t = use_t("library");
            match JsFuture::from(written).await {
                Ok(_) => viewer.toast(t.s("album-link-copied", "Link copied")),
                Err(_) => viewer.toast(t.s("album-share-failed", "Could not share")),
            }
        });
    }

    /// Lays a WebVTT file of the reader's over the video.
    async fn captions(&self, file: web_sys::File) {
        let t = use_t("f-access");
        let head = match file.slice_with_i32_and_i32(0, 16) {
            Ok(part) => JsFuture::from(part.text()).await.ok().and_then(|text| text.as_string()),
            Err(_) => None,
        };
        if !head.is_some_and(|head| head.trim_start_matches('\u{feff}').starts_with("WEBVTT")) {
            toast::error(t.s("cap-invalid", "That is not a WebVTT file."));
            return;
        }
        let Ok(url) = web_sys::Url::create_object_url_with_blob(&file) else { return };
        let Some(video) = find::<Element>(&self.stage, "video") else {
            let _ = web_sys::Url::revoke_object_url(&url);
            return;
        };
        video.set_inner_html(&format!(r#"<track kind="captions" src="{}" default label="WebVTT">"#, dom::esc(&url)));
        if let Some(old) = self.state.borrow_mut().captions.replace(url) {
            let _ = web_sys::Url::revoke_object_url(&old);
        }
        toast::success(t.s("cap-loaded", "Captions loaded."));
    }
}

fn on_a_button(event: &Event) -> bool {
    event
        .target()
        .and_then(|at| at.dyn_into::<Element>().ok())
        .is_some_and(|at| at.closest("button, a").ok().flatten().is_some())
}

/// Back to the shelf.
fn close() {
    super::stay::go("/library");
}

/// `name` with "-optimized" before its extension.
fn optimized(name: &str) -> String {
    match name.rfind('.') {
        Some(dot) => [&name[..dot], "-optimized", &name[dot..]].concat(),
        None => [name, "-optimized"].concat(),
    }
}

fn save(url: &str, name: &str) {
    let Ok(link) = document().create_element("a") else { return };
    let link: HtmlAnchorElement = link.unchecked_into();
    link.set_href(url);
    link.set_download(name);
    link.set_rel("noopener");
    if let Some(body) = dom::body() {
        let _ = body.append_child(&link);
        link.click();
        link.remove();
    }
}
