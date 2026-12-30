//! The new-image dialog (`NewImageDialog.tsx`, `CropPane.tsx`): the two pictures and their crops, their overlap, and
//! the solver's settings.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlButtonElement, HtmlCanvasElement, HtmlElement, HtmlInputElement};

use super::{App, State as Page, images, new_id};
use crate::browser::{dom, lazy};
use crate::calc::mjify::*;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{Dialog, FOOTER, HEADER, Look};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, DEFAULT_SM, GHOST_SM, PRIMARY};

/// What the dialog edits.
#[derive(Clone)]
pub struct Draft {
    pub id: String,
    pub name: String,
    /// The reader wrote in the name field: a new picture keeps that name.
    touched: bool,
    pub proximity: u32,
    pub optimal: bool,
    pub side: usize,
    pub source_crop: Crop,
    pub target_crop: Crop,
    pub custom: Option<Rc<Rgb>>,
    pub source: Option<Rc<Rgb>>,
}

#[derive(Default)]
pub struct State {
    draft: RefCell<Option<Draft>>,
    /// The settings of the last solve, which the next dialog starts from.
    last: RefCell<Option<Draft>>,
    shown: RefCell<Option<Dialog>>,
    /// One is being opened.
    opening: Cell<bool>,
    error: Cell<bool>,
    pub picking_target: Cell<bool>,
    /// The last solve asked for the exact algorithm, whose cancel ends the worker.
    pub optimal: Cell<bool>,
}

impl State {
    pub fn has_image(&self) -> bool {
        self.last.borrow().is_some()
    }
}

fn fresh(app: &App) -> Draft {
    match &*app.dialog.last.borrow() {
        Some(last) => Draft { id: new_id(), name: next_version(&last.name), touched: false, ..last.clone() },
        None => Draft {
            id: new_id(),
            name: String::new(),
            touched: false,
            proximity: PROXIMITY_DEFAULT,
            optimal: false,
            side: SIDE_DEFAULT,
            source_crop: NO_CROP,
            target_crop: NO_CROP,
            custom: None,
            source: None,
        },
    }
}

/// A file was picked or dropped, for the source or the target.
pub fn choose(app: Rc<App>, file: web_sys::File, target: bool) {
    leptos::task::spawn_local(async move {
        if app.state.get() != Page::Ready {
            return;
        }
        let image = images::decode(&file).await;
        if app.state.get() != Page::Ready {
            return;
        }
        let open = app.dialog.shown.borrow().is_some();
        let Some(image) = image else {
            toast::error(use_t("mjify").s("error.unreadable", "That file could not be read as an image."));
            app.dialog.error.set(true);
            if open {
                refresh(&app);
            } else {
                self::open(&app, None);
            }
            return;
        };
        app.dialog.error.set(false);
        let held = app.dialog.draft.borrow().clone().filter(|_| open);
        let mut draft = held.unwrap_or_else(|| fresh(&app));
        let image = Rc::new(image);
        if target {
            draft.custom = Some(image);
            draft.target_crop = NO_CROP;
        } else {
            draft.source = Some(image);
            draft.source_crop = NO_CROP;
            if !draft.touched {
                draft.name = default_name(&file.name());
            }
        }
        if open {
            *app.dialog.draft.borrow_mut() = Some(draft);
            refresh(&app);
        } else {
            self::open(&app, Some(draft));
        }
    });
}

fn slider(key: &str, id: &str, label: &str, range: (f64, f64, f64), value: f64) -> String {
    let n = dom::number;
    let (min, max, step) = range;
    [
        r#"<label class="mj-slide"><span id=""#,
        id,
        r#"">"#,
        &dom::esc(label),
        r#"</span><input type="range" dir="ltr" data-set-key=""#,
        key,
        r#"" min=""#,
        &n(min),
        r#"" max=""#,
        &n(max),
        r#"" step=""#,
        &n(step),
        r#"" value=""#,
        &n(value),
        r#""></label>"#,
    ]
    .concat()
}

fn button(class: &str, attrs: &str, label: &str) -> String {
    [r#"<button type="button" data-slot="button" class=""#, class, r#"" "#, attrs, ">", &dom::esc(label), "</button>"]
        .concat()
}

/// One picture's column: its preview, "Change image" and the three sliders of its crop.
fn pane(which: &str, heading: &str, draft: &Draft, extra: &str) -> String {
    let t = use_t("mjify");
    let crop = if which == "source" { draft.source_crop } else { draft.target_crop };
    let rows = [
        ("scale", t.s("crop.zoom", "Zoom"), (1.0, 5.0, 0.01), crop.scale),
        ("x", t.s("crop.horizontal", "Horizontal"), (-1.0, 1.0, 0.01), crop.x),
        ("y", t.s("crop.vertical", "Vertical"), (-1.0, 1.0, 0.01), crop.y),
    ];
    let sliders: String = rows
        .iter()
        .map(|(key, label, range, value)| {
            let key = [which, "-", key].concat();
            slider(&key, &["mj-", &key].concat(), label, *range, *value)
        })
        .collect();
    let heading = dom::esc(heading);
    [
        r#"<div class="mj-pane" data-testid="mjify-pane-"#,
        which,
        r#""><p class="t-label text-site-text">"#,
        &heading,
        r#"</p><div class="mj-preview surface-field"><canvas width="128" height="128" role="img" aria-label=""#,
        &heading,
        r#"" data-testid="mjify-crop-"#,
        which,
        r#"" data-mj-preview=""#,
        which,
        r#""></canvas><span class="text-xs text-site-text-muted" data-mj-none=""#,
        which,
        r#"">"#,
        &dom::esc(t.s("crop.none", "No image yet")),
        r#"</span></div><div>"#,
        &button(DEFAULT_SM, &["data-pick=\"", which, "\""].concat(), t.s("dialog.change", "Change image")),
        "</div>",
        &sliders,
        extra,
        "</div>",
    ]
    .concat()
}

fn markup_of(draft: &Draft) -> String {
    let t = use_t("mjify");
    let esc = dom::esc;
    let default = [
        "<div data-mj-default hidden>",
        &button(
            GHOST_SM,
            r#"data-default data-testid="mjify-target-default""#,
            t.s("dialog.defaultTarget", "Use Marlon Jack"),
        ),
        "</div>",
    ]
    .concat();
    let option = |value: &str, label: &str, on: bool| {
        [r#"<option value=""#, value, "\"", if on { " selected" } else { "" }, ">", &esc(label), "</option>"].concat()
    };
    [
        r#"<div class=""#,
        HEADER,
        r#""><h2 data-dialog-title class="t-heading text-site-text">"#,
        &esc(t.s("dialog.title", "MJify an image")),
        r#"</h2></div><label class="mj-name"><span>"#,
        &esc(t.s("dialog.name", "Name")),
        r#"</span><input type="text" data-slot="input" data-autofocus maxlength=""#,
        &dom::number(NAME_INPUT_MAX as f64),
        r#"" value=""#,
        &esc(&draft.name),
        r#""></label><div class="mj-crops">"#,
        &pane("source", t.s("dialog.source", "Your image"), draft, ""),
        r#"<div class="mj-overlap"><canvas width="64" height="64" role="img" class="surface-field" aria-label=""#,
        &esc(t.s("dialog.overlap", "Overlap of the two images")),
        r#""></canvas>"#,
        &markup(Icon::ArrowRight, "size-4 text-site-text-muted rtl:rotate-180"),
        "</div>",
        &pane("target", t.s("dialog.target", "Target"), draft, &default),
        r#"</div><p role="alert" class="mj-error text-site-danger" data-mj-error hidden>"#,
        &esc(t.s("error.unreadable", "That file could not be read as an image.")),
        r#"</p><div class="flex flex-col gap-3"><div>"#,
        &button(
            GHOST_SM,
            r#"data-advanced aria-expanded="false" aria-controls="mj-advanced""#,
            t.s("dialog.advanced", "Advanced"),
        ),
        r#"</div><div id="mj-advanced" class="mj-advanced" hidden>"#,
        &slider("side", "mj-side", "", (SIDE_MIN as f64, SIDE_MAX as f64, 32.0), draft.side as f64),
        &slider("proximity", "mj-proximity", "", (0.0, f64::from(PROXIMITY_MAX), 1.0), f64::from(draft.proximity)),
        r#"<label class="mj-slide"><span>"#,
        &esc(t.s("dialog.algorithm", "Algorithm")),
        r#"</span><select data-set-key="algorithm">"#,
        &option("fast", t.s("dialog.fast", "Fast"), !draft.optimal),
        &option("optimal", t.s("dialog.optimal", "Optimal"), draft.optimal),
        r#"</select></label><p class="text-sm text-site-text-muted" data-mj-slow hidden>"#,
        &esc(t.s("dialog.optimalWarning", "Optimal is exact and very slow above 64.")),
        r#"</p></div></div><div class=""#,
        FOOTER,
        r#"">"#,
        &button(DEFAULT, r#"data-act="dismiss""#, t.s("cancel", "Cancel")),
        &button(PRIMARY, r#"data-start data-testid="mjify-start""#, t.s("dialog.start", "Start")),
        "</div>",
    ]
    .concat()
}

/// Puts what the draft says into the dialog there is, and draws its pictures.
fn refresh(app: &Rc<App>) {
    let Some(shown) = app.dialog.shown.borrow().clone() else { return };
    let Some(draft) = app.dialog.draft.borrow().clone() else { return };
    let root = shown.content().clone();
    let find = |selector: &str| dom::find::<HtmlElement>(&root, selector);
    let hide = |selector: &str, hidden: bool| {
        if let Some(element) = find(selector) {
            element.set_hidden(hidden);
        }
    };
    hide("[data-mj-error]", !app.dialog.error.get());
    hide("[data-mj-default]", draft.custom.is_none());
    hide("[data-mj-slow]", !draft.optimal);
    if let Some(start) = find("[data-start]") {
        start.unchecked_into::<HtmlButtonElement>().set_disabled(draft.source.is_none());
    }
    if let Some(name) = find(".mj-name input") {
        let name: HtmlInputElement = name.unchecked_into();
        if name.value() != draft.name {
            name.set_value(&draft.name);
        }
    }
    let t = use_t("mjify");
    let number = |n: usize| dom::number(n as f64);
    for (id, label, value) in [
        ("#mj-side", t.s("dialog.resolution", "Resolution"), number(draft.side)),
        ("#mj-proximity", t.s("dialog.proximity", "Proximity importance"), number(draft.proximity as usize)),
    ] {
        if let Some(element) = find(id) {
            element.set_text_content(Some(&[label, ": ", &value].concat()));
        }
    }
    let values = [
        ("source-scale", draft.source_crop.scale),
        ("source-x", draft.source_crop.x),
        ("source-y", draft.source_crop.y),
        ("target-scale", draft.target_crop.scale),
        ("target-x", draft.target_crop.x),
        ("target-y", draft.target_crop.y),
    ];
    for (key, value) in values {
        let Some(input) = find(&["[data-set-key='", key, "']"].concat()) else { continue };
        let input: HtmlInputElement = input.unchecked_into();
        input.set_disabled(key.starts_with("source") && draft.source.is_none());
        input.set_value(&dom::number(value));
    }
    let app = app.clone();
    leptos::task::spawn_local(async move {
        let target = match &draft.custom {
            Some(custom) => Some(custom.clone()),
            None => app.marlon().await.map(|(picture, _)| picture),
        };
        draw(&root, "source", draft.source.as_deref(), draft.source_crop);
        draw(&root, "target", target.as_deref(), draft.target_crop);
        if let (Some(source), Some(target), Some(canvas)) =
            (&draft.source, &target, dom::find::<HtmlCanvasElement>(&root, ".mj-overlap canvas"))
        {
            let a = apply_crop(source, draft.source_crop, OVERLAP_SIDE);
            let b = apply_crop(target, draft.target_crop, OVERLAP_SIDE);
            images::paint(&canvas, &overlap_preview(&a, &b, OVERLAP_SIDE), OVERLAP_SIDE);
        }
    });
}

fn draw(root: &Element, which: &str, image: Option<&Rgb>, crop: Crop) {
    let find = |name: &str| dom::find::<HtmlElement>(root, &["[data-mj-", name, "='", which, "']"].concat());
    let (Some(canvas), Some(none)) = (find("preview"), find("none")) else { return };
    dom::set_attr(&canvas, "hidden", image.is_none().then_some(""));
    none.set_hidden(image.is_some());
    if let Some(image) = image {
        images::paint(&canvas.unchecked_into(), &apply_crop(image, crop, PREVIEW_SIDE), PREVIEW_SIDE);
    }
}

/// A field of the dialog changed.
fn changed(app: &Rc<App>, on: &Element) {
    let value = js_sys::Reflect::get(on, &JsValue::from_str("value")).ok().and_then(|v| v.as_string());
    let Some(value) = value else { return };
    {
        let mut held = app.dialog.draft.borrow_mut();
        let Some(draft) = held.as_mut() else { return };
        let number = dom::parsed(&value);
        match on.get_attribute("data-set-key").as_deref() {
            None => {
                if on.closest(".mj-name").ok().flatten().is_none() {
                    return;
                }
                draft.name = value;
                draft.touched = true;
                return;
            }
            Some("algorithm") => draft.optimal = value == "optimal",
            Some("side") => draft.side = number as usize,
            Some("proximity") => draft.proximity = number as u32,
            Some("source-scale") => draft.source_crop.scale = number,
            Some("source-x") => draft.source_crop.x = number,
            Some("source-y") => draft.source_crop.y = number,
            Some("target-scale") => draft.target_crop.scale = number,
            Some("target-x") => draft.target_crop.x = number,
            Some("target-y") => draft.target_crop.y = number,
            Some(_) => return,
        }
    }
    refresh(app);
}

fn clicked(app: &Rc<App>, content: &Element, on: &Element) {
    let Ok(Some(button)) = on.closest("button") else { return };
    if let Some(which) = button.get_attribute("data-pick") {
        app.pick(which == "target");
    } else if button.has_attribute("data-default") {
        if let Some(draft) = app.dialog.draft.borrow_mut().as_mut() {
            draft.custom = None;
            draft.target_crop = NO_CROP;
        }
        refresh(app);
    } else if button.has_attribute("data-advanced") {
        let open = button.get_attribute("aria-expanded").as_deref() != Some("true");
        let _ = button.set_attribute("aria-expanded", if open { "true" } else { "false" });
        if let Some(advanced) = dom::find::<HtmlElement>(content, "#mj-advanced") {
            advanced.set_hidden(!open);
        }
    } else if button.has_attribute("data-start") {
        let Some(mut draft) = app.dialog.draft.borrow().clone().filter(|d| d.source.is_some()) else { return };
        let name = draft.name.trim();
        draft.name = if name.is_empty() { "untitled" } else { name }.to_owned();
        app.dialog.optimal.set(draft.optimal);
        *app.dialog.last.borrow_mut() = Some(draft.clone());
        let solve = app.clone().solve(draft);
        close(app);
        leptos::task::spawn_local(solve);
    }
}

/// Closes it, if it is open.
pub fn close(app: &Rc<App>) {
    let shown = app.dialog.shown.take();
    if let Some(shown) = shown {
        leptos::task::spawn_local(async move {
            let _ = lazy::dialog_close(shown).await;
        });
    }
}

/// Where focus goes once it is closed: Cancel while a solve runs, else "MJify an image", else where it was.
fn focus_after(app: &App) {
    let cancel = app.el("[data-testid='mjify-cancel']").filter(|_| app.state.get() == Page::Solving);
    let new = app.act_el("new").filter(|b| !b.has_attribute("disabled"));
    if let Some(target) = cancel.or(new) {
        dom::focus(&target);
    }
}

pub fn open(app: &Rc<App>, draft: Option<Draft>) {
    if app.state.get() != Page::Ready || app.dialog.shown.borrow().is_some() || app.dialog.opening.replace(true) {
        return;
    }
    let from_error = draft.is_none() && app.dialog.error.get();
    app.dialog.error.set(from_error);
    let draft = draft.unwrap_or_else(|| fresh(app));
    let html = markup_of(&draft);
    *app.dialog.draft.borrow_mut() = Some(draft);
    let app = app.clone();
    leptos::task::spawn_local(async move {
        let mut look = Look::new(concat!(
            "surface-overlay fixed z-50 grid w-dvw inset-0 left-0 top-0 h-dvh max-h-none max-w-none translate-x-0 ",
            "translate-y-0 content-start gap-5 overflow-y-auto rounded-none p-5 px-4 ",
            "pb-[max(1rem,env(safe-area-inset-bottom))] pt-[max(1rem,env(safe-area-inset-top))] text-site-text ",
            "rounded-site mj-sheet"
        ));
        look.fullscreen = true;
        look.described = false;
        let held = app.clone();
        let opened = lazy::dialog(look, html, Box::new(move || drop(held.dialog.shown.take()))).await;
        app.dialog.opening.set(false);
        let Some(shown) = opened.ok().flatten() else { return };
        *app.dialog.shown.borrow_mut() = Some(shown.clone());
        let held = app.clone();
        shown.on_closed(move || focus_after(&held));
        let held = app.clone();
        let click = Box::new(move |content: &Element, event: web_sys::Event| {
            if let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
                clicked(&held, content, &on);
            }
        });
        let _ = lazy::dialog_on(shown.clone(), "click", click).await;
        let held = app.clone();
        let input = Box::new(move |_: &Element, event: web_sys::Event| {
            if let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
                changed(&held, &on);
            }
        });
        let _ = lazy::dialog_on(shown, "input", input).await;
        refresh(&app);
    });
}
