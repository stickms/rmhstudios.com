//! /sohumbum: the countdown (`hooks/useCountdown.ts`), the storm (`StormCanvas.tsx`) and its thunder (`thunder.ts`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::Math;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, UnwrapThrowExt};
use web_sys::{
    AudioBuffer, AudioContext, AudioContextState, BiquadFilterNode, BiquadFilterType, CanvasRenderingContext2d,
    Element, GainNode, HtmlCanvasElement, Path2d,
};

use site_ui::browser::dom::{all, find, on, set_attr, set_style};

const TAIL: f64 = 2.6;

fn window() -> web_sys::Window {
    web_sys::window().unwrap_throw()
}

fn later(ms: f64, run: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(run);
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), ms as i32);
}

fn count(root: &Element) {
    let Some(timer) = find::<Element>(root, ".sohumbum-countdown") else { return };
    let until: f64 = timer.get_attribute("data-until").and_then(|u| u.parse().ok()).unwrap_or(0.0);
    let left = ((until * 1000.0 - js_sys::Date::now()) / 1000.0).floor().max(0.0) as u64;
    let values = [left / 86_400, left % 86_400 / 3600, left % 3600 / 60, left % 60];
    for (slot, value) in all::<Element>(&timer, ".sohumbum-box__value").iter().zip(values) {
        slot.set_text_content(Some(&format!("{value:02}")));
    }
    if left == 0
        && let (Some(words), Some(first)) =
            (timer.get_attribute("data-passed"), find::<Element>(root, ".sohumbum-body p"))
    {
        first.set_text_content(Some(&words));
    }
}

#[derive(Default)]
struct Thunder {
    on: Cell<bool>,
    context: RefCell<Option<AudioContext>>,
    noise: RefCell<Option<AudioBuffer>>,
}

fn voice(context: &AudioContext, noise: &AudioBuffer, rate: f32) -> Option<(BiquadFilterNode, GainNode)> {
    let source = context.create_buffer_source().ok()?;
    source.set_buffer(Some(noise));
    source.playback_rate().set_value(rate);
    let filter = context.create_biquad_filter().ok()?;
    filter.set_type(BiquadFilterType::Lowpass);
    let gain = context.create_gain().ok()?;
    gain.gain().set_value(0.0);
    source.connect_with_audio_node(&filter).ok()?;
    filter.connect_with_audio_node(&gain).ok()?;
    gain.connect_with_audio_node(&context.destination()).ok()?;
    let now = context.current_time();
    source.start_with_when(now).ok()?;
    let scheduled: &web_sys::AudioScheduledSourceNode = source.as_ref();
    scheduled.stop_with_when(now + TAIL + 0.05).ok()?;
    let (kept, then, after) = (source.clone(), filter.clone(), gain.clone());
    let ended = Closure::once_into_js(move || {
        let _ = (kept.disconnect(), then.disconnect(), after.disconnect());
    });
    scheduled.set_onended(Some(ended.unchecked_ref()));
    Some((filter, gain))
}

impl Thunder {
    /// A short bright crack over a long low roll, both of the same noise.
    fn clap(&self) -> Option<()> {
        let context = self.context.borrow().clone()?;
        if context.state() != AudioContextState::Running {
            return None;
        }
        if self.noise.borrow().is_none() {
            let length = (f64::from(context.sample_rate()) * TAIL) as u32;
            let buffer = context.create_buffer(1, length, context.sample_rate()).ok()?;
            let samples: Vec<f32> = (0..length).map(|_| (Math::random() * 2.0 - 1.0) as f32).collect();
            buffer.copy_to_channel(&samples, 0).ok()?;
            *self.noise.borrow_mut() = Some(buffer);
        }
        let noise = self.noise.borrow().clone()?;
        let now = context.current_time();
        let distance = 0.4 + Math::random() * 0.6;
        let peak = (0.85 * (0.55 + distance * 0.45)) as f32;

        let (filter, gain) = voice(&context, &noise, 1.0)?;
        filter.frequency().set_value_at_time((4200.0 * distance + 800.0) as f32, now).ok()?;
        filter.frequency().exponential_ramp_to_value_at_time(320.0, now + 0.28).ok()?;
        filter.q().set_value(0.7);
        gain.gain().set_value_at_time(0.0, now).ok()?;
        gain.gain().linear_ramp_to_value_at_time(peak, now + 0.012).ok()?;
        gain.gain().exponential_ramp_to_value_at_time(peak * 0.18, now + 0.22).ok()?;
        gain.gain().exponential_ramp_to_value_at_time(0.0001, now + 1.1).ok()?;

        let (filter, gain) = voice(&context, &noise, 0.55)?;
        filter.frequency().set_value_at_time(90.0, now).ok()?;
        filter.frequency().linear_ramp_to_value_at_time(220.0, now + 0.5).ok()?;
        filter.frequency().linear_ramp_to_value_at_time(70.0, now + TAIL).ok()?;
        filter.q().set_value(1.4);
        gain.gain().set_value_at_time(0.0, now).ok()?;
        gain.gain().linear_ramp_to_value_at_time(peak * 0.9, now + 0.09).ok()?;
        gain.gain().exponential_ramp_to_value_at_time(peak * 0.3, now + 0.9).ok()?;
        gain.gain().exponential_ramp_to_value_at_time(0.0001, now + TAIL).ok()?;
        Some(())
    }

    /// From a press: a context starts suspended until one.
    fn unlock(&self) -> bool {
        if self.context.borrow().is_none() {
            *self.context.borrow_mut() = AudioContext::new().ok();
        }
        match &*self.context.borrow() {
            Some(context) => {
                let _ = context.resume();
                true
            }
            None => false,
        }
    }
}

/// The bolt as segments, by midpoint displacement with the odd branch.
fn collect(out: &mut Vec<[f64; 4]>, x1: f64, y1: f64, x2: f64, y2: f64, spread: f64) {
    if spread < 2.5 {
        out.push([x1, y1, x2, y2]);
        return;
    }
    let x = (x1 + x2) / 2.0 + (Math::random() - 0.5) * spread;
    let y = (y1 + y2) / 2.0 + (Math::random() - 0.5) * spread;
    if Math::random() < 0.12 {
        let bx = x + (Math::random() - 0.5) * spread * 2.0;
        let by = y + Math::random() * spread;
        collect(out, x, y, bx, by, spread / 2.0);
    }
    collect(out, x1, y1, x, y, spread / 2.0);
    collect(out, x, y, x2, y2, spread / 2.0);
}

struct Storm {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    flash: Element,
    size: Cell<(f64, f64)>,
    thunder: Rc<Thunder>,
}

impl Storm {
    fn resize(&self) {
        let Some(page) = window().document().and_then(|d| d.document_element()) else { return };
        let ratio = window().device_pixel_ratio();
        let ratio = if ratio > 0.0 { ratio.min(2.0) } else { 1.0 };
        let (width, height) = (f64::from(page.client_width()), f64::from(page.client_height()));
        self.size.set((width, height));
        self.canvas.set_width((width * ratio).round() as u32);
        self.canvas.set_height((height * ratio).round() as u32);
        set_style(&self.canvas, "width", Some(&format!("{width}px")));
        set_style(&self.canvas, "height", Some(&format!("{height}px")));
        let _ = self.context.set_transform(ratio, 0.0, 0.0, ratio, 0.0, 0.0);
    }

    fn stroke(&self, segments: &[[f64; 4]]) {
        let Ok(path) = Path2d::new() else { return };
        for [x1, y1, x2, y2] in segments {
            path.move_to(*x1, *y1);
            path.line_to(*x2, *y2);
        }
        for (colour, width, blur, glow) in
            [("rgba(0, 85, 255, 0.6)", 6.0, 40.0, "#0011ff"), ("#ffffff", 2.5, 15.0, "#00d9ff")]
        {
            self.context.set_stroke_style_str(colour);
            self.context.set_line_width(width);
            self.context.set_shadow_blur(blur);
            self.context.set_shadow_color(glow);
            self.context.stroke_with_path(&path);
        }
    }

    fn clear(&self) {
        let (width, height) = self.size.get();
        self.context.clear_rect(0.0, 0.0, width, height);
    }

    fn light(&self, opacity: &str, transition: Option<&str>) {
        if let Some(transition) = transition {
            set_style(&self.flash, "transition", Some(transition));
        }
        set_style(&self.flash, "opacity", Some(opacity));
    }

    fn strike(self: Rc<Self>) {
        self.clear();
        let (width, height) = self.size.get();
        let top = Math::random() * width;
        let ground = top + (Math::random() - 0.5) * 200.0;
        let mut segments = Vec::new();
        collect(&mut segments, top, 0.0, ground, height, 130.0);
        let segments = Rc::new(segments);
        self.stroke(&segments);
        if self.thunder.on.get() {
            self.thunder.clap();
        }
        self.light("0.25", Some("opacity 0.05s ease-out"));
        let storm = self.clone();
        later(60.0, move || storm.light("0.05", None));
        let storm = self.clone();
        later(130.0, move || {
            storm.light("0.2", None);
            storm.clear();
        });
        let (storm, again) = (self.clone(), segments.clone());
        later(180.0, move || {
            storm.stroke(&again);
            storm.light("0.3", None);
        });
        let storm = self.clone();
        later(450.0, move || {
            storm.clear();
            storm.light("0", Some("opacity 4.5s ease-out"));
        });
        later(6000.0 + Math::random() * 4000.0, move || self.strike());
    }
}

fn storm(root: &Element, thunder: Rc<Thunder>) -> Option<()> {
    let canvas: HtmlCanvasElement = find(root, ".sohumbum-lightning")?;
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    let flash = find(root, ".sohumbum-flash")?;
    let storm = Rc::new(Storm { canvas, context, flash, size: Cell::default(), thunder });
    storm.resize();
    let sized = storm.clone();
    std::mem::forget(on(&window(), "resize", move |_| sized.resize()));
    later(1800.0, move || storm.strike());
    Some(())
}

pub fn attach(root: Element) {
    count(&root);
    let ticked = root.clone();
    let tick = Closure::<dyn Fn()>::new(move || count(&ticked));
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 1000);
    tick.forget();

    let thunder = Rc::new(Thunder::default());
    storm(&root, thunder.clone());
    let Some(button) = find::<Element>(&root, ".sohumbum-nav__sound") else { return };
    let pressed = button.clone();
    std::mem::forget(on(&button, "click", move |_| {
        let now = !thunder.on.get() && thunder.unlock();
        thunder.on.set(now);
        let yes = if now { "true" } else { "false" };
        set_attr(&pressed, "data-on", Some(yes));
        set_attr(&pressed, "aria-pressed", Some(yes));
        let label = pressed.get_attribute(if now { "data-sound-off" } else { "data-sound-on" });
        set_attr(&pressed, "aria-label", label.as_deref());
        let icon = if now { "template[data-on-icon]" } else { "template[data-off-icon]" };
        if let Some(icon) = pressed.parent_element().and_then(|p| find::<web_sys::HtmlTemplateElement>(&p, icon)) {
            pressed.set_inner_html(&icon.inner_html());
        }
    }));
}
