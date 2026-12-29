//! A post's pictures, one at a time and as large as the window, on the post's own ground (`Lightbox` in
//! `components/feed/PostImageGrid.tsx`). The picture grows from its tile, the small copy first and the large one over it.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::{document, window};
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlElement, HtmlImageElement, KeyboardEvent, PointerEvent};

use super::dom::{all, find, set_attr};
use super::lazy;
use super::motion::{self, Play, TEMPO, animate};
use crate::calc::html::esc;
use crate::calc::viewer::{contained, full, swipe, turn};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{Close, Dialog, Look};

const CSS: &str = include_str!("../../sheets/viewer.css");

const LOOK: Look = Look { bare: true, close: Close::Hidden, scrim: "pv-scrim", described: false, ..Look::new("pv") };

struct Picture {
    small: String,
    words: String,
}

pub fn open(tile: Element) {
    let Some(grid) = tile.parent_element() else { return };
    let tiles = all::<Element>(&grid, ".feed-media__tile");
    let Some(at) = tiles.iter().position(|other| *other == tile) else { return };
    let pictures: Vec<Picture> = tiles
        .iter()
        .filter_map(|tile| {
            // The last image in a tile is the picture; a blurred stand-in may be before it.
            let image = all::<HtmlImageElement>(tile, "img").pop()?;
            let shown = image.current_src();
            let small = image.get_attribute("src").filter(|_| shown.is_empty()).unwrap_or(shown);
            Some(Picture { small: local(&small), words: image.alt() })
        })
        .collect();
    if pictures.len() != tiles.len() {
        return;
    }
    // Focus comes back to the tile, also where a click does not focus a button.
    if let Some(button) = tile.dyn_ref::<HtmlElement>() {
        let _ = button.focus();
    }
    let ground = ground_of(&tile);
    let html = shell(pictures.len(), &ground);
    spawn_local(async move {
        let Ok(Some(dialog)) = lazy::dialog(LOOK, html, Box::new(|| {})).await else { return };
        run(dialog, Rc::new(pictures), at, tile).await;
    });
}

/// `current_src` is absolute: ours are read without the origin again.
fn local(src: &str) -> String {
    let origin = window().location().origin().unwrap_or_default();
    src.strip_prefix(&origin).unwrap_or(src).to_owned()
}

/// The post's own two colours: its words', and the nearest solid ground behind them (the sheet, the card, the page).
fn ground_of(tile: &Element) -> String {
    let said = |element: &Element, name| {
        let style = window().get_computed_style(element).ok().flatten();
        style.and_then(|s| s.get_property_value(name).ok()).unwrap_or_default()
    };
    let Some(card) = tile.closest("article").ok().flatten() else { return String::new() };
    let mut node = Some(card.clone());
    while let Some(element) = node {
        let back = said(&element, "background-color");
        // A colour that lets others through says how much: `rgba(..)`, or after a slash.
        if !back.is_empty() && back != "transparent" && !back.starts_with("rgba(") && !back.contains('/') {
            return ["--pv-ground:", &back, ";--pv-on:", &said(&card, "color")].concat();
        }
        node = element.parent_element();
    }
    String::new()
}

fn shell(count: usize, ground: &str) -> String {
    let t = use_t("feed");
    let button = |act: &str, class: &str, label: &str, icon: Icon| {
        [
            r#"<button type="button" data-slot="button" data-variant="outline" class="pv-button "#,
            class,
            r#"" data-act=""#,
            act,
            r#"" aria-label=""#,
            &esc(label),
            r#"">"#,
            &markup(icon, "size-6"),
            "</button>",
        ]
        .concat()
    };
    let turns = (count > 1).then(|| {
        [
            button("before", "pv-before", t.s("previous-image", "Previous image"), Icon::ChevronLeft),
            button("after", "pv-after", t.s("next-image", "Next image"), Icon::ChevronRight),
        ]
        .concat()
    });
    [
        "<style>",
        CSS,
        // The page keeps a gutter for its scrollbar, which only the page's own ground paints.
        "html:has(.pv){",
        ground,
        ";background:var(--pv-ground,Canvas)!important}",
        r#"</style><div data-orbit-scope="true" class="pv-room" style=""#,
        &esc(ground),
        r#""><h2 class="sr-only" data-dialog-title>"#,
        &esc(t.s("image-viewer", "Image viewer")),
        r#"</h2><div class="pv-stage"><img class="pv-picture" alt="" draggable="false"></div><p class="pv-count" role="status"></p>"#,
        &button("dismiss", "pv-close", t.s("close", "Close"), Icon::X),
        turns.as_deref().unwrap_or_default(),
        r#"<p class="pv-words" dir="auto" tabindex="0"></p></div>"#,
    ]
    .concat()
}

struct View {
    pictures: Rc<Vec<Picture>>,
    at: Cell<usize>,
    image: HtmlImageElement,
    count: Element,
    words: Element,
}

impl View {
    fn show(self: &Rc<Self>, at: usize) {
        self.at.set(at);
        let Some(picture) = self.pictures.get(at) else { return };
        self.image.set_src(&picture.small);
        self.image.set_alt(&picture.words);
        self.words.set_text_content(Some(&picture.words));
        set_attr(&self.words, "hidden", picture.words.is_empty().then_some(""));
        let total = self.pictures.len();
        if total > 1 {
            let said = use_t("feed").with(
                "viewer-count",
                "Picture {{n}} of {{total}}",
                &[("n", &(at + 1)), ("total", &total)],
            );
            self.count.set_text_content(Some(&said));
        }
        let large = full(&picture.small);
        if large == picture.small {
            return;
        }
        let this = self.clone();
        spawn_local(async move {
            let Ok(loaded) = HtmlImageElement::new() else { return };
            loaded.set_src(&large);
            if JsFuture::from(loaded.decode()).await.is_ok() && this.at.get() == at {
                this.image.set_src(&large);
            }
        });
    }

    fn step(self: &Rc<Self>, step: isize) {
        if self.pictures.len() > 1 && step != 0 {
            self.show(turn(self.at.get(), step, self.pictures.len()));
        }
    }
}

fn right_to_left() -> bool {
    document().document_element().and_then(|html| html.get_attribute("dir")).as_deref() == Some("rtl")
}

async fn run(dialog: Dialog, pictures: Rc<Vec<Picture>>, at: usize, tile: Element) {
    let root = dialog.content().clone();
    let (Some(image), Some(count), Some(words)) = (
        find::<HtmlImageElement>(&root, ".pv-picture"),
        find::<Element>(&root, ".pv-count"),
        find::<Element>(&root, ".pv-words"),
    ) else {
        return;
    };
    let view = Rc::new(View { pictures, at: Cell::new(at), image, count, words });
    view.show(at);
    grow(&view.image, &tile);

    let this = view.clone();
    let keys: lazy::Heard = Box::new(move |_, event: Event| {
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        // The arrows point where the pictures are: the other way round in a right-to-left page.
        let way = if right_to_left() { -1 } else { 1 };
        match key.as_str() {
            "ArrowLeft" => this.step(-way),
            "ArrowRight" => this.step(way),
            _ => return,
        }
        event.prevent_default();
    });
    let _ = lazy::dialog_on(dialog.clone(), "keydown", keys).await;

    let this = view.clone();
    let shut = dialog.clone();
    // Where a drag began, and whether it was one: the click that follows a swipe closes nothing.
    let from: Rc<Cell<Option<(i32, i32, i32)>>> = Rc::default();
    let dragged = Rc::new(Cell::new(false));
    let (held, moved) = (from.clone(), dragged.clone());
    let down: lazy::Heard = Box::new(move |_, event: Event| {
        let pointer: &PointerEvent = event.unchecked_ref();
        moved.set(false);
        // A second finger is a pinch.
        held.set(pointer.is_primary().then(|| (pointer.client_x(), pointer.client_y(), pointer.pointer_id())));
    });
    let _ = lazy::dialog_on(dialog.clone(), "pointerdown", down).await;
    let moved = dragged.clone();
    let up: lazy::Heard = Box::new(move |_, event: Event| {
        let pointer: &PointerEvent = event.unchecked_ref();
        let Some((x, y, id)) = from.take() else { return };
        // Zoomed in, a drag moves about the picture.
        let zoomed = window().visual_viewport().is_some_and(|port| port.scale() > 1.01);
        if id != pointer.pointer_id() || pointer.pointer_type() == "mouse" || zoomed {
            return;
        }
        let way = swipe(f64::from(pointer.client_x() - x), f64::from(pointer.client_y() - y));
        if way != 0 {
            moved.set(true);
            this.step(if right_to_left() { -way } else { way });
        }
    });
    let _ = lazy::dialog_on(dialog.clone(), "pointerup", up).await;

    let this = view.clone();
    let press: lazy::Heard = Box::new(move |_, event: Event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        match super::dom::act(&event).as_deref() {
            Some("before") => this.step(-1),
            Some("after") => this.step(1),
            Some(_) => {}
            // A press beside the picture closes, as one on the dark round React's does.
            None => {
                let beside = target.class_list().contains("pv-stage")
                    || (target.class_list().contains("pv-picture") && !on_picture(&this.image, event.unchecked_ref()));
                if beside && !dragged.get() {
                    let shut = shut.clone();
                    spawn_local(async move {
                        let _ = lazy::dialog_close(shut).await;
                    });
                }
            }
        }
    });
    let _ = lazy::dialog_on(dialog, "click", press).await;
}

/// The picture as drawn: the element is as large as the stage, the picture whole inside it.
fn drawn(image: &HtmlImageElement, natural: (f64, f64)) -> (f64, f64, f64, f64) {
    let room = image.get_bounding_client_rect();
    contained((room.left(), room.top(), room.width(), room.height()), natural)
}

fn on_picture(image: &HtmlImageElement, event: &web_sys::MouseEvent) -> bool {
    let (x, y, w, h) = drawn(image, (f64::from(image.natural_width()), f64::from(image.natural_height())));
    let (at_x, at_y) = (f64::from(event.client_x()), f64::from(event.client_y()));
    at_x >= x && at_x <= x + w && at_y >= y && at_y <= y + h
}

/// From the tile to its place, by transform and opacity alone.
fn grow(image: &HtmlImageElement, tile: &Element) {
    if motion::motion_still() {
        return;
    }
    let Some(small) = all::<HtmlImageElement>(tile, "img").pop() else { return };
    let natural = (f64::from(small.natural_width()), f64::from(small.natural_height()));
    let room = image.get_bounding_client_rect();
    let (x, y, w, h) = drawn(image, natural);
    let from = tile.get_bounding_client_rect();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // The tile crops what it shows (`cover`), so the picture starts as large as covers it.
    let scale = (from.width() / w).max(from.height() / h);
    let across = from.left() + from.width() / 2.0
        - (room.left() + room.width() / 2.0)
        - (x + w / 2.0 - (room.left() + room.width() / 2.0)) * scale;
    let down = from.top() + from.height() / 2.0
        - (room.top() + room.height() / 2.0)
        - (y + h / 2.0 - (room.top() + room.height() / 2.0)) * scale;
    let start = [
        "translate(",
        &super::dom::px(across),
        ",",
        &super::dom::px(down),
        ") scale(",
        &super::dom::number(scale),
        ")",
    ]
    .concat();
    animate(
        image,
        &[&[("transform", &start), ("opacity", "0.6")], &[("transform", "none"), ("opacity", "1")]],
        Play { ms: 420.0 * TEMPO, easing: "cubic-bezier(0.22, 1, 0.36, 1)", ..Play::default() },
    );
}
