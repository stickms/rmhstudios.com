//! What needs the browser: the canvases, the fingers, the device, and the clipboard.

use std::cell::Cell;

use kit::Start;
use kit::browser::{Canvas, web_sys};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{CanvasRenderingContext2d, Element, Event, HtmlCanvasElement, PointerEvent};

use super::{Breaker, Screen, flat, pads, scene, view};
use crate::engine::data::MARKS;
use crate::engine::game::Game;
use crate::engine::state::Phase;
use crate::engine::tables::MarkKind;

/// What is made once and drawn with from then on.
#[derive(Default)]
pub struct Art {
    flat: Option<flat::Flat>,
    deep: Option<Deep>,
    drawn_at: Option<f64>,
    marked: bool,
}

struct Deep {
    arena: scene::Arena,
    renderer: gl::Renderer,
    governor: gl::Governor,
    /// Whether a picture has been drawn, and the tries before the first.
    drawn: bool,
    blank: u32,
}

pub fn touch() -> bool {
    let window = kit::browser::window();
    window.navigator().max_touch_points() > 0 || js_sys::Reflect::has(&window, &"ontouchstart".into()).unwrap_or(false)
}

/// Whether this device is weak (`lib/low-end.ts`): then the effects begin reduced.
pub fn low_end(start: &Start) -> bool {
    let navigator = kit::browser::window().navigator();
    let memory = js_sys::Reflect::get(&navigator, &"deviceMemory".into()).ok().and_then(|v| v.as_f64());
    let soft = start.read("rmh-soft-render").and_then(|at| at.parse::<f64>().ok());
    navigator.hardware_concurrency() <= 2.0
        || memory.is_some_and(|gb| gb < 4.0)
        || soft.is_some_and(|at| at > 0.0 && js_sys::Date::now() - at < 12.0 * 60.0 * 60.0 * 1000.0)
}

pub fn day(ms: f64) -> String {
    let when = js_sys::Date::new(&ms.into());
    when.to_locale_date_string(kit::words::language(), &js_sys::Object::new()).into()
}

pub fn copy(text: &str) {
    let promise = kit::browser::window().navigator().clipboard().write_text(text);
    // Refused without a press, or forbidden: the link is still on the share page.
    let ignore = Closure::once_into_js(|_: wasm_bindgen::JsValue| {});
    let _ = js_sys::Reflect::get(&promise, &"catch".into())
        .map(|catch| catch.unchecked_into::<js_sys::Function>().call1(&promise, &ignore));
}

/// The fingers on the touch controls, and no menu from a long press or a right click on the arena.
fn listen() {
    thread_local! {
        static DONE: Cell<bool> = const { Cell::new(false) };
    }
    if DONE.replace(true) {
        return;
    }
    let window = kit::browser::window();
    let on = |kind: &str, heard: Box<dyn FnMut(Event)>| {
        let heard = Closure::<dyn FnMut(Event)>::wrap(heard).into_js_value();
        let _ = window.add_event_listener_with_callback(kind, heard.unchecked_ref());
    };
    let target = |event: &Event| event.target().and_then(|t| t.dyn_into::<Element>().ok());
    on(
        "pointerdown",
        Box::new(move |event| {
            let pad = target(&event).and_then(|el| el.closest("[data-pad]").ok().flatten());
            if let Some(name) = pad.and_then(|el| el.get_attribute("data-pad")) {
                pads::down(event.unchecked_ref::<PointerEvent>().pointer_id(), &name);
            }
        }),
    );
    for kind in ["pointerup", "pointercancel"] {
        on(kind, Box::new(|event| pads::up(event.unchecked_ref::<PointerEvent>().pointer_id())));
    }
    on("blur", Box::new(|_| pads::clear()));
    on(
        "contextmenu",
        Box::new(move |event| {
            if target(&event).is_some_and(|el| el.closest(".app-stage, .app-hud-fixed").ok().flatten().is_some()) {
                event.prevent_default();
            }
        }),
    );
}

/// The colour-safe marks: an outline pattern and a letter on every enemy, shard and heart (`assist-markers.ts`).
fn marks(pen: &CanvasRenderingContext2d, game: &Game, width: f64, to: impl Fn(f64, f64) -> Option<(f64, f64)>) {
    pen.set_font("bold 12px monospace");
    pen.set_text_align("center");
    pen.set_text_baseline("bottom");
    let px = width / 1280.0;
    let mark = |x: f64, y: f64, r: f64, kind: MarkKind| {
        let Some(mark) = MARKS.iter().find(|m| m.kind == kind) else { return };
        let Some((x, y)) = to(x, y) else { return };
        let dash: js_sys::Array = mark.dash.iter().map(|d| wasm_bindgen::JsValue::from_f64(*d)).collect();
        let _ = pen.set_line_dash(&dash);
        pen.set_line_width(2.0);
        pen.set_stroke_style_str("#ffffff");
        pen.begin_path();
        let _ = pen.arc(x, y, r, 0.0, std::f64::consts::TAU);
        pen.stroke();
        let _ = pen.set_line_dash(&js_sys::Array::new());
        pen.set_line_width(3.0);
        pen.set_stroke_style_str("#000000");
        let _ = pen.stroke_text(&mark.letter, x, y - r - 3.0);
        pen.set_fill_style_str("#ffffff");
        let _ = pen.fill_text(&mark.letter, x, y - r - 3.0);
    };
    use crate::engine::tables::EnemyKind as E;
    for e in game.enemies.iter().filter(|e| e.active && e.alive()) {
        let kind = if e.is_boss {
            MarkKind::Boss
        } else {
            match e.kind {
                E::Drifter => MarkKind::Drifter,
                E::Dasher => MarkKind::Dasher,
                E::Orbiter => MarkKind::Orbiter,
                E::Tank => MarkKind::Tank,
                E::Splitter => MarkKind::Splitter,
                E::MiniDrifter => MarkKind::MiniDrifter,
                E::Sniper => MarkKind::Sniper,
                E::Healer => MarkKind::Healer,
                E::Shielded => MarkKind::Shielded,
                E::Hive => MarkKind::Hive,
                E::Bomber => MarkKind::Bomber,
            }
        };
        mark(e.x, e.y, (e.radius * 1.2 * px).max(8.0), kind);
    }
    for s in game.shards.iter().filter(|s| s.active && !s.collected) {
        mark(s.x, s.y, 7.0, MarkKind::Shard);
    }
    for h in game.hearts.iter().filter(|h| h.active) {
        mark(h.x, h.y, 9.0, MarkKind::Heart);
    }
}

pub fn draw(app: &mut Breaker, on: &Canvas) {
    listen();
    app.size = (on.width, on.height);
    let now = kit::browser::now();
    let dt = app.art.drawn_at.map_or(0.0, |was| ((now - was) / 1000.0).clamp(0.0, 0.1));
    app.art.drawn_at = Some(now);
    if app.screen == Screen::Menu || app.game.wave == 0 && app.game.state == Phase::Menu {
        return;
    }
    let between;
    let game = match &app.before {
        Some(before) if app.game.state != Phase::Paused => {
            between = view::between(before, &app.game, (app.acc / super::STEP).clamp(0.0, 1.0));
            &between
        }
        _ => &app.game,
    };
    let three = on.element.get_attribute("data-canvas").as_deref() == Some("3d");
    let reduced = app.prefs.reduced;
    if three {
        let deep = app.art.deep.get_or_insert_with(|| {
            // As the React page: everything at first, and less when frames come late.
            let governor = gl::Governor::new(gl::Quality::ULTRA);
            Deep {
                arena: scene::Arena::new(),
                renderer: gl::Renderer::new(gl::Quality { samples: 0, ..governor.quality() }),
                governor,
                drawn: false,
                blank: 0,
            }
        });
        if app.screen == Screen::Playing {
            deep.governor.tick(now);
        }
        let quality = deep.governor.quality();
        // The passes after the picture always run, or it would have another colour. The bloom goes at the last step.
        // No samples against jagged edges: the React page's composer draws into a target that has none.
        deep.renderer.quality = gl::Quality { post: true, samples: 0, ..quality };
        app.sharp = quality.scale;
        deep.arena.sync(game, &app.camera, reduced);
        let frame = deep.arena.frame(game, &app.camera, reduced, quality.shadows);
        if deep.renderer.draw(on, &mut deep.arena.scene, &frame) {
            deep.drawn = true;
        } else {
            deep.blank += 1;
        }
        if deep.renderer.missing() || (!deep.drawn && deep.blank > 180) {
            // No WebGL 2, or the renderer could never be made (three seconds without a first picture): the flat one, as
            // the React page falls back to it when three.js cannot start.
            app.prefs.three = false;
            return;
        }
        let over = kit::browser::document()
            .query_selector("canvas[data-marks]")
            .ok()
            .flatten()
            .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok());
        let Some(over) = over else { return };
        if !game.assist.color_safe && !app.art.marked {
            return;
        }
        over.set_width(1280);
        over.set_height(720);
        app.art.marked = game.assist.color_safe;
        let pen = over.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok());
        if let Some(pen) = pen.filter(|_| game.assist.color_safe) {
            marks(&pen, game, 1280.0, |x, y| app.camera.to_canvas(x, y));
        }
    } else {
        let Some(pen) = on.flat() else { return };
        // Drawn as on 1280 × 720, at the size the page gives it.
        let _ = pen.scale(on.width / 1280.0, on.height / 720.0);
        let flat = app.art.flat.get_or_insert_with(flat::Flat::new);
        flat.draw(&pen, game, dt, reduced);
        if game.assist.color_safe {
            marks(&pen, game, 1280.0, |x, y| Some(view::flat_to_canvas(x, y, game)));
        }
    }
}
