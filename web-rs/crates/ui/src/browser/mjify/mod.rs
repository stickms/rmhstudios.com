//! /mjify at work (`features/mjify/ui/useMjify.ts`): the sim and its renderer on the stage, the presets, solving, the
//! GIF and drawing mode. The server drew every control (`pages/mjify.rs`); this finds them and works them.

mod client;
mod dialog;
mod gl;
mod images;
mod js;
mod sim;
mod store;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlCanvasElement, HtmlElement, HtmlInputElement, KeyboardEvent, PointerEvent};

use super::{dom, lazy, listen, motion, select, storage};
use crate::calc::mjify::*;
use crate::i18n::use_t;
use crate::islands::dialog::{Close, Dialog, LG, Look};
use crate::islands::toast;
use crate::ui::button::DEFAULT_SM;
use crate::ui::history::{switch_class, thumb_class};
use client::Client;
use gl::Renderer;
use sim::{Core, Runner};

pub struct Preset {
    pub id: String,
    pub name: String,
    pub side: usize,
    /// The source cells' colors, RGB.
    pub source: Vec<u8>,
    /// By target cell, the source cell that lands there.
    pub assignments: Vec<u32>,
    pub builtin: bool,
}

/// A built-in preset's files.
struct Builtin {
    id: String,
    name: String,
    picture: String,
    assignments: String,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Loading,
    Ready,
    Solving,
    Recording,
    Drawing,
    Unsupported,
}

struct Stroke {
    id: u32,
    last: Option<(f64, f64)>,
    current: (f64, f64),
    released: bool,
}

#[derive(Default)]
struct Data {
    preset: Option<Rc<Preset>>,
    previous: Option<Rc<Preset>>,
    user: Vec<Rc<Preset>>,
    loaded: Vec<Rc<Preset>>,
    drawing: Drawing,
    stroke: Option<Stroke>,
    /// The cells at home, drawn while solving and for the still picture instead of the sim's positions.
    grid: Option<Vec<f32>>,
    /// Marlon Jack and his weight map.
    marlon: Option<(Rc<Rgb>, Rc<Rgb>)>,
}

struct App {
    root: Element,
    canvas: HtmlCanvasElement,
    builtins: Vec<Builtin>,
    marlon_url: String,
    weights_url: String,
    renderer: OnceCell<Renderer>,
    core: OnceCell<Rc<Core>>,
    runner: RefCell<Option<Rc<Runner>>>,
    client: Rc<Client>,
    data: RefCell<Data>,
    state: Cell<State>,
    reverse: Cell<bool>,
    color: Cell<usize>,
    /// Bumped to make an earlier preset load or drawing stale.
    token: Cell<u32>,
    cancelled: Cell<bool>,
    /// The solve or GIF has been given to the client.
    running: Cell<bool>,
    progress_at: Cell<f64>,
    started: Cell<bool>,
    first_use: Cell<bool>,
    css_size: Cell<f64>,
    last_saved: Cell<f64>,
    dialog: dialog::State,
    gif: RefCell<Option<Dialog>>,
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn new_id() -> String {
    let crypto = js::get(&window(), "crypto");
    js::call(&crypto, "randomUUID", &[])
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| ["p", &dom::number(js_sys::Date::now())].concat())
}

fn builtins(json: &str) -> Vec<Builtin> {
    serde_json::from_str::<Vec<[String; 4]>>(json)
        .unwrap_or_default()
        .into_iter()
        .map(|[id, name, picture, assignments]| Builtin { id, name, picture, assignments })
        .collect()
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-mjify]") else { return };
    let Some(canvas) = dom::find::<HtmlCanvasElement>(&root, "canvas[data-mj-canvas]") else { return };
    let said = |name: &str| root.get_attribute(name).unwrap_or_default();
    let app = Rc::new(App {
        builtins: builtins(&said("data-presets")),
        marlon_url: said("data-marlon"),
        weights_url: said("data-weights"),
        client: Client::new(said("data-worker")),
        root: root.clone(),
        canvas,
        renderer: OnceCell::new(),
        core: OnceCell::new(),
        runner: RefCell::default(),
        data: RefCell::default(),
        state: Cell::new(State::Loading),
        reverse: Cell::new(false),
        color: Cell::new(0),
        token: Cell::new(0),
        cancelled: Cell::new(false),
        running: Cell::new(false),
        progress_at: Cell::new(0.0),
        started: Cell::new(false),
        first_use: Cell::new(false),
        css_size: Cell::new(0.0),
        last_saved: Cell::new(0.0),
        dialog: dialog::State::default(),
        gif: RefCell::default(),
    });
    idle_switch(&app);
    app.listen();
    let core = said("data-core");
    leptos::task::spawn_local(async move { app.begin(&core).await });
}

/// The idle takeover's preference: on unless this device said off.
fn idle_switch(app: &Rc<App>) {
    if storage::read(IDLE_PREF_KEY).as_deref() == Some("off") {
        app.switch(app.idle(), false);
    }
    if let Some(button) = app.idle() {
        let app = app.clone();
        let held = button.clone();
        listen(&button, "click", false, move |_| {
            let on = held.get_attribute("aria-checked").as_deref() != Some("true");
            app.switch(app.idle(), on);
            storage::write(IDLE_PREF_KEY, if on { "on" } else { "off" });
        });
    }
}

impl App {
    fn el(&self, selector: &str) -> Option<HtmlElement> {
        dom::find(&self.root, selector)
    }

    fn act_el(&self, act: &str) -> Option<HtmlElement> {
        self.el(&["[data-act='", act, "']"].concat())
    }

    /// The file field stands outside the root: opening it from a press there would reach the root's listener again.
    fn chooser(&self) -> Option<HtmlInputElement> {
        document().query_selector("[data-testid='mjify-file']").ok().flatten().map(JsCast::unchecked_into)
    }

    /// The idle switch stands in the page's header, outside the root.
    fn idle(&self) -> Option<HtmlElement> {
        document().query_selector("[data-act='idle']").ok().flatten().map(JsCast::unchecked_into)
    }

    fn show_el(&self, selector: &str, shown: bool) {
        if let Some(element) = self.el(selector) {
            element.set_hidden(!shown);
        }
    }

    fn switch(&self, button: Option<HtmlElement>, on: bool) {
        let Some(button) = button else { return };
        let _ = button.set_attribute("aria-checked", if on { "true" } else { "false" });
        button.set_class_name(&switch_class(on));
        if let Some(thumb) = button.first_element_child() {
            thumb.set_class_name(thumb_class(on));
        }
    }

    // ── What the controls say ────────────────────────────────────────────────────────────────────────────────

    fn set_state(&self, next: State) {
        let from = self.state.replace(next);
        // Asked before the progress row is hidden: a focused Cancel in it loses the focus with it.
        let unfocused = document()
            .active_element()
            .is_none_or(|e| e.tag_name() == "BODY" || e.closest("[data-mj-progress]").ok().flatten().is_some());
        let ready = next == State::Ready;
        for act in ["play", "reverse", "gif", "new", "draw", "delete"] {
            if let Some(button) = self.act_el(act) {
                dom::set_attr(&button, "disabled", (!ready).then_some(""));
            }
        }
        if let Some(select) = self.el("#mj-preset") {
            dom::set_attr(&select, "disabled", (!ready).then_some(""));
        }
        let drawing = next == State::Drawing;
        self.show_el("[data-mj-controls]", !drawing);
        self.show_el("[data-mj-drawing]", drawing);
        self.show_el("[data-mj-progress]", next == State::Solving);
        dom::set_attr(&self.canvas, "data-drawing", drawing.then_some(""));
        self.label_stage();
        if from == next {
            return;
        }
        if drawing {
            self.focus_swatch();
        } else if from == State::Drawing && ready {
            if let Some(button) = self.act_el("draw") {
                dom::focus(&button);
            }
        } else if from == State::Solving
            && ready
            && unfocused
            && let Some(button) = self.act_el("new")
        {
            dom::focus(&button);
        }
    }

    fn focus_swatch(&self) {
        if let Some(swatch) = self.el(&["[data-color='", &dom::number(self.color.get() as f64), "']"].concat()) {
            dom::focus(&swatch);
        }
    }

    fn label_stage(&self) {
        let t = use_t("mjify");
        let name = self.data.borrow().preset.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let label = if self.state.get() == State::Drawing {
            t.s("stage.drawing", "Drawing canvas").to_owned()
        } else if self.reverse.get() {
            t.with("stage.back", "{{name}}, turning back", &[("name", &name)]).into_owned()
        } else {
            t.with("stage.forward", "{{name}}, turning into Marlon Jack", &[("name", &name)]).into_owned()
        };
        let _ = self.canvas.set_attribute("aria-label", &label);
    }

    /// The preset's name in its field, and the delete button for one of the reader's own.
    fn name_preset(&self, preset: &Preset) {
        if let Some(select) = self.el("#mj-preset") {
            let _ = select.set_attribute("data-value", &preset.id);
            if let Some(shown) = select.first_element_child() {
                shown.set_text_content(Some(&preset.name));
            }
        }
        self.show_el("[data-mj-delete]", !preset.builtin);
        self.label_stage();
    }

    /// Play is the lit button until the reader has made one of their own; then it is "MJify an image".
    fn lead(&self) {
        use crate::ui::button::{DEFAULT, PRIMARY};
        let first = self.first_use.get();
        for (act, lit) in [("play", !first), ("new", first)] {
            if let Some(button) = self.act_el(act) {
                button.set_class_name(if lit { PRIMARY } else { DEFAULT });
                let _ = button.set_attribute("data-variant", if lit { "primary" } else { "default" });
            }
        }
    }

    fn fail(&self, webgl: bool) {
        self.set_state(State::Unsupported);
        self.show_el("[data-mj-stage]", false);
        self.show_el(if webgl { "[data-mj-nogl]" } else { "[data-mj-failed]" }, true);
    }

    // ── Drawing a frame ──────────────────────────────────────────────────────────────────────────────────────

    fn runner(&self) -> Option<Rc<Runner>> {
        self.runner.borrow().clone()
    }

    fn redraw(&self) {
        let Some(renderer) = self.renderer.get() else { return };
        let data = self.data.borrow();
        if let Some(grid) = &data.grid {
            renderer.draw(&js_sys::Float32Array::from(&grid[..]));
        } else if let Some(runner) = self.runner() {
            renderer.draw(&runner.positions());
        }
    }

    fn ensure_runner(self: &Rc<Self>, side: usize, fresh: bool) -> Option<Rc<Runner>> {
        if let Some(runner) = self.runner().filter(|r| r.side == side && !fresh) {
            return Some(runner);
        }
        if let Some(old) = self.runner.take() {
            old.stop();
        }
        let app = Rc::downgrade(self);
        let frame = Rc::new(move || {
            if let Some(app) = app.upgrade() {
                if app.state.get() == State::Drawing {
                    app.brush();
                }
                app.redraw();
            }
        });
        let runner = Runner::new(self.core.get()?.clone(), side, SIM_SPACE, frame)?;
        *self.runner.borrow_mut() = Some(runner.clone());
        Some(runner)
    }

    /// Plays a preset, or (Still) draws the settled picture without moving anything.
    fn show_preset(self: &Rc<Self>, preset: Rc<Preset>, still: bool) {
        let Some(runner) = self.ensure_runner(preset.side, false) else { return };
        let Some(renderer) = self.renderer.get() else { return };
        runner.stop();
        self.data.borrow_mut().preset = Some(preset.clone());
        runner.set_assignments(&preset.assignments);
        runner.set_force(DST_FORCE);
        if still {
            renderer.set_cells(preset.side, SIM_SPACE, &settled_colors(&preset.source, &preset.assignments));
            self.data.borrow_mut().grid = Some(grid(preset.side));
        } else {
            renderer.set_cells(preset.side, SIM_SPACE, &rgba(&preset.source));
            self.data.borrow_mut().grid = None;
            runner.play(self.reverse.get());
        }
        self.redraw();
        self.name_preset(&preset);
    }

    fn resize(&self) {
        let Some(stage) = self.el("[data-mj-stage]") else { return };
        let size = f64::from(stage.client_width());
        if size <= 0.0 {
            return;
        }
        self.css_size.set(size);
        let Some(renderer) = self.renderer.get() else { return };
        let ratio = window().device_pixel_ratio().clamp(1.0, 2.0);
        renderer.resize((size * ratio).round().min(STAGE_MAX_BACKING) as u32);
        self.redraw();
    }

    // ── Start ────────────────────────────────────────────────────────────────────────────────────────────────

    async fn begin(self: Rc<Self>, core: &str) {
        if !gl::available() {
            return self.fail(true);
        }
        let Some(renderer) = Renderer::new(self.canvas.clone()) else { return self.fail(true) };
        let _ = self.renderer.set(renderer);
        let Some(core) = sim::load(core).await else { return self.fail(false) };
        let _ = self.core.set(core);
        let user: Vec<_> = store::list().await.into_iter().map(Rc::new).collect();
        self.data.borrow_mut().user = user;
        self.first_use.set(storage::read(HAS_MJIFIED_KEY).as_deref() != Some("1"));
        self.lead();
        let at = (js_sys::Math::random() * self.builtins.len() as f64) as usize;
        let Some(id) = self.builtins.get(at).map(|b| b.id.clone()) else { return self.fail(false) };
        let Some(preset) = self.load_preset(&id).await else { return self.fail(false) };
        if self.state.get() != State::Loading {
            return;
        }
        self.resize();
        self.set_state(State::Ready);
        self.show_preset(preset, motion::motion_still());
    }

    async fn load_preset(&self, id: &str) -> Option<Rc<Preset>> {
        {
            let data = self.data.borrow();
            if let Some(preset) = data.loaded.iter().chain(&data.user).find(|p| p.id == id) {
                return Some(preset.clone());
            }
        }
        let builtin = self.builtins.iter().find(|b| b.id == id)?;
        let answer = js::settled(Some(window().fetch_with_str(&builtin.assignments).into()));
        let picture = images::load(&builtin.picture).await?;
        let answer = answer.await?;
        if !js::get(&answer, "ok").is_truthy() {
            return None;
        }
        let buffer = js::settled(js::call(&answer, "arrayBuffer", &[])).await?;
        let assignments = decode_assignments(&js_sys::Uint8Array::new(&buffer).to_vec());
        if picture.width != 128 || picture.height != 128 || assignments.len() != 128 * 128 {
            return None;
        }
        let preset = Rc::new(Preset {
            id: builtin.id.clone(),
            name: builtin.name.clone(),
            side: 128,
            source: picture.data,
            assignments,
            builtin: true,
        });
        self.data.borrow_mut().loaded.push(preset.clone());
        Some(preset)
    }

    // ── Presets ──────────────────────────────────────────────────────────────────────────────────────────────

    async fn select_preset(self: Rc<Self>, id: String) {
        if self.state.get() != State::Ready {
            return;
        }
        let token = self.token.get() + 1;
        self.token.set(token);
        let preset = self.load_preset(&id).await;
        if token != self.token.get() || self.state.get() != State::Ready {
            return;
        }
        match preset {
            Some(preset) => self.show_preset(preset, false),
            None => {
                toast::error(use_t("mjify").s("error.preset", "That preset could not be loaded."));
            }
        }
    }

    fn play(self: &Rc<Self>) {
        if self.state.get() != State::Ready {
            return;
        }
        let preset = self.data.borrow().preset.clone();
        let (Some(preset), Some(runner), Some(renderer)) = (preset, self.runner(), self.renderer.get()) else { return };
        self.data.borrow_mut().grid = None;
        renderer.set_cells(preset.side, SIM_SPACE, &rgba(&preset.source));
        runner.play(self.reverse.get());
        self.redraw();
    }

    async fn delete(self: Rc<Self>) {
        let preset = self.data.borrow().preset.clone();
        let Some(preset) = preset.filter(|p| !p.builtin && self.state.get() == State::Ready) else { return };
        store::remove(&preset.id).await;
        self.data.borrow_mut().user.retain(|p| p.id != preset.id);
        if let Some(first) = self.builtins.first().map(|b| b.id.clone()) {
            self.select_preset(first).await;
        }
    }

    // ── Solving ──────────────────────────────────────────────────────────────────────────────────────────────

    /// The target's cells and weights: Marlon Jack with his map, cropped alike, or the reader's own, uniform.
    async fn target(&self, side: usize, crop: Crop, custom: Option<&Rgb>) -> Option<(Vec<u8>, Vec<u8>)> {
        if let Some(custom) = custom {
            return Some((apply_crop(custom, crop, side), vec![255; side * side]));
        }
        let (picture, weights) = self.marlon().await?;
        let weights = apply_crop(&weights, crop, side).as_chunks::<3>().0.iter().map(|p| p[0]).collect();
        Some((apply_crop(&picture, crop, side), weights))
    }

    async fn marlon(&self) -> Option<(Rc<Rgb>, Rc<Rgb>)> {
        if let Some(marlon) = &self.data.borrow().marlon {
            return Some(marlon.clone());
        }
        let picture = Rc::new(images::load(&self.marlon_url).await?);
        let weights = Rc::new(images::load(&self.weights_url).await?);
        self.data.borrow_mut().marlon = Some((picture.clone(), weights.clone()));
        Some((picture, weights))
    }

    fn progress(&self, percent: f64, started: bool) {
        let t = use_t("mjify");
        let label =
            if started { t.s("solving.processing", "Processing…") } else { t.s("solving.preparing", "Preparing…") };
        show_progress(&self.root, label, percent);
    }

    /// Back to the preset there was.
    fn restore(self: &Rc<Self>) {
        self.running.set(false);
        let previous = self.data.borrow().previous.clone();
        self.set_state(State::Ready);
        if let Some(previous) = previous {
            self.show_preset(previous, false);
        }
    }

    async fn solve(self: Rc<Self>, draft: dialog::Draft) {
        if self.state.get() != State::Ready {
            return;
        }
        let Some(picture) = draft.source.clone() else { return };
        let side = draft.side;
        let previous = self.data.borrow().preset.clone();
        self.data.borrow_mut().previous = previous;
        self.cancelled.set(false);
        self.running.set(false);
        self.progress_at.set(0.0);
        self.started.set(false);
        self.progress(0.0, false);
        self.set_state(State::Solving);

        let source = apply_crop(&picture, draft.source_crop, side);
        let Some(runner) = self.ensure_runner(side, false) else { return self.restore() };
        runner.stop();
        self.data.borrow_mut().grid = Some(grid(side));
        if let Some(renderer) = self.renderer.get() {
            renderer.set_cells(side, SIM_SPACE, &rgba(&source));
        }
        self.redraw();

        let target = self.target(side, draft.target_crop, draft.custom.as_deref()).await;
        if self.state.get() != State::Solving {
            return;
        }
        if self.cancelled.get() {
            return self.restore();
        }
        let core = self.core.get().map(|c| c.module.clone());
        let (Some((target, weights)), Some(module)) = (target, core) else { return self.solve_failed("") };
        let fields = [
            ("side", (side as f64).into()),
            ("source", js::bytes(&source)),
            ("target", js::bytes(&target)),
            ("weights", js::bytes(&weights)),
            ("proximity", scale_proximity(draft.proximity, side).into()),
            ("algorithm", if draft.optimal { "optimal" } else { "fast" }.into()),
            ("swapsPerPixel", SWAPS_PER_PIXEL.into()),
            ("preview", true.into()),
        ];
        let app = self.clone();
        let made = (draft.id, draft.name, source);
        let made = RefCell::new(Some(made));
        self.running.set(true);
        let ran = self.client.run(&module, "solve", &fields, move |kind, event| match kind {
            "progress" => app.solving(event),
            "solved" => {
                if let Some((id, name, source)) = made.borrow_mut().take() {
                    let assignments = js::to_words(&js::get(event, "assignments"));
                    app.solved(Preset { id, name, side, source, assignments, builtin: false });
                }
            }
            "cancelled" => app.restore(),
            "error" => app.solve_failed(&js::get(event, "message").as_string().unwrap_or_default()),
            _ => {}
        });
        if !ran {
            self.solve_failed("");
        }
    }

    fn solving(&self, event: &JsValue) {
        if self.state.get() != State::Solving || self.cancelled.get() {
            return;
        }
        let preview = js::get(event, "preview");
        if !preview.is_null() {
            if let Some(renderer) = self.renderer.get() {
                renderer.set_colors(&rgba(&js::to_bytes(&preview)));
            }
            self.redraw();
        }
        let value = js::get(event, "value").as_f64().unwrap_or_default();
        let at = now();
        let first = value > 0.0 && !self.started.get();
        if at - self.progress_at.get() < 250.0 && !first {
            return;
        }
        self.progress_at.set(at);
        if value > 0.0 {
            self.started.set(true);
        }
        self.progress((value * 100.0).floor().min(99.0), self.started.get());
    }

    fn solved(self: &Rc<Self>, preset: Preset) {
        // A result that lands after Cancel is thrown away: the previous preset was asked for.
        if self.cancelled.get() {
            return self.restore();
        }
        self.running.set(false);
        self.progress(100.0, true);
        let preset = Rc::new(preset);
        self.data.borrow_mut().user.push(preset.clone());
        // Strictly increasing, so two saved in one millisecond keep their order.
        let created = js_sys::Date::now().max(self.last_saved.get() + 1.0);
        self.last_saved.set(created);
        let kept = preset.clone();
        leptos::task::spawn_local(async move { store::save(&kept, created).await });
        storage::write(HAS_MJIFIED_KEY, "1");
        self.first_use.set(false);
        self.lead();
        self.set_state(State::Ready);
        self.show_preset(preset, false);
    }

    fn solve_failed(self: &Rc<Self>, message: &str) {
        let said = use_t("mjify").s("error.solve", "The image could not be processed.");
        toast::error(if message.is_empty() { said } else { message });
        self.restore();
    }

    fn cancel(self: &Rc<Self>) {
        self.cancelled.set(true);
        if !self.running.get() {
            return;
        }
        match self.state.get() {
            State::Solving => {
                if self.client.cancel(self.dialog.optimal.get()) {
                    self.restore();
                }
            }
            State::Recording if self.client.cancel(false) => self.recorded(),
            _ => {}
        }
    }

    // ── GIF ──────────────────────────────────────────────────────────────────────────────────────────────────

    async fn save_gif(self: Rc<Self>) {
        let preset = self.data.borrow().preset.clone();
        let module = self.core.get().map(|c| c.module.clone());
        let (Some(preset), Some(module)) = (preset, module) else { return };
        if self.state.get() != State::Ready {
            return;
        }
        self.cancelled.set(false);
        self.running.set(false);
        self.progress_at.set(0.0);
        let reverse = self.reverse.get();

        let t = use_t("mjify");
        let label = dom::esc(t.s("gif.recording", "Recording GIF…"));
        let html = [
            r#"<div class=""#,
            crate::islands::dialog::HEADER,
            r#""><h2 data-dialog-title class="t-heading text-site-text">"#,
            &label,
            r#"</h2><p data-dialog-description class="t-body text-site-text-muted">"#,
            &dom::esc(t.s("gif.description", "The file downloads when it is ready.")),
            r#"</p></div><div class="flex flex-col gap-2" aria-live="polite" data-testid="mjify-gif-progress">"#,
            r#"<div class="flex items-center justify-between gap-3 text-sm text-site-text-muted"><span data-mj-label>"#,
            &label,
            r#"</span><span class="tabular-nums" data-mj-percent>0%</span></div>"#,
            r#"<div role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0" aria-label=""#,
            &label,
            r#"" class="surface-field h-2.5 overflow-hidden rounded-full"><div class="h-full rounded-full bg-site-accent" style="width:0%"></div></div>"#,
            r#"<div><button type="button" data-act="dismiss" data-testid="mjify-cancel" data-slot="button" class=""#,
            DEFAULT_SM,
            r#"">"#,
            &dom::esc(t.s("cancel", "Cancel")),
            "</button></div></div>",
        ]
        .concat();
        self.set_state(State::Recording);
        let mut look = Look::new(LG);
        look.close = Close::Hidden;
        let app = self.clone();
        let opened = lazy::dialog(look, html, Box::new(move || app.cancel())).await;
        let Some(shown) = opened.ok().flatten() else { return self.recorded() };
        *self.gif.borrow_mut() = Some(shown);
        if self.cancelled.get() {
            return self.recorded();
        }
        let fields = [
            ("side", (preset.side as f64).into()),
            ("source", js::bytes(&preset.source)),
            ("assignments", js::words(&preset.assignments)),
            ("reverse", reverse.into()),
        ];
        let app = self.clone();
        let name = gif_name(&preset.name, reverse);
        self.running.set(true);
        let ran = self.client.run(&module, "gif", &fields, move |kind, event| match kind {
            "gif-progress" => app.recording(event),
            "gif-done" => {
                let bytes = js::get(event, "bytes");
                app.recorded();
                download(&bytes, &name);
            }
            "cancelled" => app.recorded(),
            "error" => app.gif_failed(&js::get(event, "message").as_string().unwrap_or_default()),
            _ => {}
        });
        if !ran {
            self.gif_failed("");
        }
    }

    fn recording(&self, event: &JsValue) {
        let read = |name| js::get(event, name).as_f64().unwrap_or_default();
        let (frames, total) = (read("frames"), read("total").max(1.0));
        let at = now();
        if at - self.progress_at.get() < 250.0 && frames < total {
            return;
        }
        self.progress_at.set(at);
        let shown = self.gif.borrow().clone();
        if let Some(shown) = shown {
            let label = use_t("mjify").s("gif.recording", "Recording GIF…");
            show_progress(shown.content(), label, frames / total * 100.0);
        }
    }

    fn recorded(&self) {
        self.running.set(false);
        self.set_state(State::Ready);
        let shown = self.gif.take();
        if let Some(shown) = shown {
            leptos::task::spawn_local(async move {
                let _ = lazy::dialog_close(shown).await;
            });
        }
    }

    fn gif_failed(&self, message: &str) {
        let said = use_t("mjify").s("error.gif", "The GIF could not be recorded.");
        toast::error(if message.is_empty() { said } else { message });
        self.recorded();
    }

    // ── Drawing mode ─────────────────────────────────────────────────────────────────────────────────────────

    fn start_draw(self: &Rc<Self>) {
        if self.state.get() != State::Ready {
            return;
        }
        let previous = self.data.borrow().preset.clone();
        self.data.borrow_mut().previous = previous;
        if let Some(runner) = self.runner() {
            runner.stop();
        }
        self.set_state(State::Drawing);
        let app = self.clone();
        leptos::task::spawn_local(async move { app.begin_draw().await });
    }

    async fn begin_draw(self: Rc<Self>) {
        let token = self.token.get() + 1;
        self.token.set(token);
        self.client.forget();
        {
            let mut data = self.data.borrow_mut();
            data.drawing = Drawing::default();
            data.stroke = None;
            data.grid = None;
        }
        let Some(runner) = self.ensure_runner(DRAW_SIDE, true) else { return };
        let identity: Vec<u32> = (0..(DRAW_SIDE * DRAW_SIDE) as u32).collect();
        runner.set_assignments(&identity);
        if let Some(renderer) = self.renderer.get() {
            renderer.set_cells(DRAW_SIDE, SIM_SPACE, &rgba(&self.data.borrow().drawing.rgb()));
        }
        runner.keep_alive();
        self.redraw();
        let target = self.target(DRAW_SIDE, NO_CROP, None).await;
        if token != self.token.get() || self.state.get() != State::Drawing {
            return;
        }
        let module = self.core.get().map(|c| c.module.clone());
        let (Some((target, weights)), Some(module)) = (target, module) else { return draw_failed("") };
        let fields = [
            ("target", js::bytes(&target)),
            ("weights", js::bytes(&weights)),
            ("proximity", scale_proximity(PROXIMITY_DEFAULT, DRAW_SIDE).into()),
        ];
        let app = self.clone();
        let ran = self.client.run(&module, "draw-start", &fields, move |kind, event| {
            if token != app.token.get() || app.state.get() != State::Drawing {
                return;
            }
            match kind {
                "draw-assignments" => {
                    if let Some(runner) = app.runner() {
                        runner.set_assignments(&js::to_words(&js::get(event, "assignments")));
                    }
                }
                "error" => draw_failed(&js::get(event, "message").as_string().unwrap_or_default()),
                _ => {}
            }
        });
        if !ran {
            return draw_failed("");
        }
        // What was painted while the target was read.
        let data = self.data.borrow();
        if data.drawing.strokes > 0 {
            self.client.update(&data.drawing.rgb(), &data.drawing.stroke_ids);
        }
    }

    /// The brush for the stroke under way, inside the frame.
    fn brush(&self) {
        let Some(runner) = self.runner() else { return };
        let color = DRAW_COLORS[self.color.get()];
        let (touched, stroke, rgb, ids) = {
            let mut data = self.data.borrow_mut();
            let Data { drawing, stroke: held, .. } = &mut *data;
            let Some(stroke) = held else { return };
            let positions = runner.positions().to_vec();
            let touched = drawing.brush(&positions, stroke.last, stroke.current, color, stroke.id);
            stroke.last = Some(stroke.current);
            let id = stroke.id;
            if stroke.released {
                *held = None;
            }
            if touched.is_empty() {
                return;
            }
            (touched, id, drawing.rgb(), drawing.stroke_ids.clone())
        };
        let force = stroke_force(stroke);
        for cell in touched {
            runner.paint(cell, force, stroke);
        }
        if let Some(renderer) = self.renderer.get() {
            renderer.set_colors(&rgba(&rgb));
        }
        self.client.update(&rgb, &ids);
    }

    fn leave_draw(&self) {
        self.token.set(self.token.get() + 1);
        self.client.forget();
        self.data.borrow_mut().stroke = None;
        // The drawing's stroke ids live in the sim, so the sim is not used again.
        if let Some(runner) = self.runner.take() {
            runner.stop();
        }
    }

    fn back(self: &Rc<Self>) {
        if self.state.get() != State::Drawing {
            return;
        }
        self.leave_draw();
        self.restore();
    }

    fn set_color(&self, color: usize) {
        if color >= DRAW_COLORS.len() {
            return;
        }
        self.color.set(color);
        for swatch in dom::all::<Element>(&self.root, "[data-color]") {
            let on = swatch.get_attribute("data-color").is_some_and(|c| dom::parsed(&c) as usize == color);
            let _ = swatch.set_attribute("aria-pressed", if on { "true" } else { "false" });
        }
    }

    fn point(&self, event: &PointerEvent) -> (f64, f64) {
        let rect = self.canvas.get_bounding_client_rect();
        let scale = |v: f64, size: f64| v * SIM_SPACE / if size > 0.0 { size } else { 1.0 };
        (
            scale(f64::from(event.client_x()) - rect.left(), rect.width()),
            scale(f64::from(event.client_y()) - rect.top(), rect.height()),
        )
    }

    // ── What is heard ────────────────────────────────────────────────────────────────────────────────────────

    fn pressed(self: &Rc<Self>, element: &Element) {
        let act = element.get_attribute("data-act").unwrap_or_default();
        let app = self.clone();
        match act.as_str() {
            "play" => self.play(),
            "reverse" => {
                let reverse = !self.reverse.get();
                self.reverse.set(reverse);
                self.switch(self.act_el("reverse"), reverse);
                self.label_stage();
                self.play();
            }
            "gif" => leptos::task::spawn_local(app.save_gif()),
            "delete" => leptos::task::spawn_local(app.delete()),
            "new" => {
                if self.dialog.has_image() {
                    dialog::open(self, None);
                } else {
                    self.pick(false);
                }
            }
            "draw" => self.start_draw(),
            "cancel" => self.cancel(),
            "reset" => {
                if self.state.get() == State::Drawing {
                    leptos::task::spawn_local(app.begin_draw());
                }
            }
            "back" => self.back(),
            "swatch" => {
                if let Some(color) = element.get_attribute("data-color") {
                    self.set_color(dom::parsed(&color) as usize);
                }
            }
            _ => {}
        }
    }

    /// The file chooser, for the source or the target.
    fn pick(&self, target: bool) {
        self.dialog.picking_target.set(target);
        if let Some(input) = self.chooser() {
            input.click();
        }
    }

    fn lost(self: &Rc<Self>) {
        self.cancelled.set(true);
        self.client.end();
        self.leave_draw();
        dialog::close(self);
        self.recorded();
        self.fail(true);
    }

    /// The page is left, perhaps to be come back to: nothing goes on behind it.
    fn leave(self: &Rc<Self>) {
        dialog::close(self);
        match self.state.get() {
            State::Solving => {
                self.cancelled.set(true);
                self.client.end();
                self.restore();
            }
            State::Recording => {
                self.cancelled.set(true);
                self.client.end();
                self.recorded();
            }
            State::Drawing => self.back(),
            _ => {}
        }
        self.client.end();
        if let Some(runner) = self.runner() {
            runner.stop();
        }
    }

    fn listen(self: &Rc<Self>) {
        let app = self.clone();
        listen(&self.root, "click", false, move |event| {
            let pressed =
                event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-act]").ok().flatten());
            if let Some(pressed) = pressed.filter(|p| !p.has_attribute("disabled")) {
                app.pressed(&pressed);
            }
        });

        if let Some(trigger) = self.el("#mj-preset") {
            let app = self.clone();
            select::wire_with(trigger.clone(), move || {
                let data = app.data.borrow();
                Rc::new(
                    app.builtins
                        .iter()
                        .map(|b| (b.id.clone(), b.name.clone()))
                        .chain(data.user.iter().map(|p| (p.id.clone(), p.name.clone())))
                        .collect(),
                )
            });
            let app = self.clone();
            let held = trigger.clone();
            listen(&trigger, "change", false, move |_| {
                if let Some(id) = held.get_attribute("data-value") {
                    leptos::task::spawn_local(app.clone().select_preset(id));
                }
            });
        }

        if let Some(input) = self.chooser() {
            let app = self.clone();
            let held = input.clone();
            listen(&input, "change", false, move |_| {
                let file = held.files().and_then(|files| files.get(0));
                held.set_value("");
                if let Some(file) = file {
                    let target = app.dialog.picking_target.get();
                    dialog::choose(app.clone(), file, target);
                }
            });
        }

        if let Some(stage) = self.el("[data-mj-stage]") {
            listen(&stage, "dragover", false, |event| event.prevent_default());
            let app = self.clone();
            listen(&stage, "drop", false, move |event| {
                event.prevent_default();
                let file = event
                    .unchecked_ref::<web_sys::DragEvent>()
                    .data_transfer()
                    .and_then(|d| d.files())
                    .and_then(|files| files.get(0));
                if let Some(file) = file {
                    dialog::choose(app.clone(), file, false);
                }
            });
            // The stage's pixels follow its box.
            let app = self.clone();
            let changed = Closure::<dyn FnMut()>::new(move || app.resize()).into_js_value();
            if let Ok(observer) = web_sys::ResizeObserver::new(changed.unchecked_ref()) {
                observer.observe(&stage);
            }
        }

        for name in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
            let app = self.clone();
            listen(&self.canvas, name, false, move |event| {
                if app.state.get() != State::Drawing {
                    return;
                }
                let event: PointerEvent = event.unchecked_into();
                let point = app.point(&event);
                let mut data = app.data.borrow_mut();
                if name == "pointerdown" {
                    if event.button() != 0 {
                        return;
                    }
                    let _ = app.canvas.set_pointer_capture(event.pointer_id());
                    data.drawing.strokes += 1;
                    data.stroke =
                        Some(Stroke { id: data.drawing.strokes, last: None, current: point, released: false });
                } else if let Some(stroke) = &mut data.stroke
                    && !stroke.released
                {
                    stroke.current = point;
                    stroke.released = name != "pointermove";
                }
            });
        }

        let app = self.clone();
        listen(&window(), "keydown", false, move |event| {
            let event: KeyboardEvent = event.unchecked_into();
            if app.state.get() != State::Drawing || event.ctrl_key() || event.meta_key() || event.alt_key() {
                return;
            }
            let typing = event
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .is_some_and(|e| e.matches("input, textarea, [contenteditable]").unwrap_or(false));
            let key = event.key();
            if let (false, [digit @ b'1'..=b'5']) = (typing, key.as_bytes()) {
                app.set_color(usize::from(digit - b'1'));
            }
        });

        let app = self.clone();
        listen(&self.canvas, "webglcontextlost", false, move |event| {
            event.prevent_default();
            app.lost();
        });
        let app = self.clone();
        listen(&window(), "pagehide", false, move |_| app.leave());
        let app = self.clone();
        listen(&window(), "pageshow", false, move |_| app.redraw());
    }
}

fn draw_failed(message: &str) {
    let said = use_t("mjify").s("error.draw", "Drawing mode could not start.");
    toast::error(if message.is_empty() { said } else { message });
}

/// A progress row's label, number and bar, within `root`.
fn show_progress(root: &Element, label: &str, percent: f64) {
    let value = dom::number(percent.clamp(0.0, 100.0).round());
    let put = |selector: &str, text: &str| {
        if let Some(element) = dom::find::<Element>(root, selector) {
            element.set_text_content(Some(text));
        }
    };
    put("[data-mj-label]", label);
    put("[data-mj-percent]", &[&value, "%"].concat());
    if let Some(bar) = dom::find::<Element>(root, "[role=progressbar]") {
        let _ = bar.set_attribute("aria-valuenow", &value);
        let _ = bar.set_attribute("aria-label", label);
        if let Some(fill) = bar.first_element_child() {
            dom::set_style(&fill, "width", Some(&[&value, "%"].concat()));
        }
    }
}

fn download(bytes: &JsValue, name: &str) {
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("image/gif");
    let parts = js_sys::Array::of1(bytes);
    let Ok(blob) = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options) else { return };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else { return };
    // Of this document: a press on a link of a template's does nothing.
    let Ok(link) = document().create_element("a") else { return };
    let link: web_sys::HtmlAnchorElement = link.unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    link.click();
    set_timeout(
        move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        },
        Duration::from_secs(10),
    );
}
