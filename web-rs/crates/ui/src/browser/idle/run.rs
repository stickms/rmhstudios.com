//! The watch once the takeover's part is here (`features/mjify/idle/watch.ts`): input, gestures, resizing, hiding and
//! page moves told to the state machine, and its effects carried out.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{AbortController, Event};

use super::super::{field, listen, visible};
use super::engine::{self, Takeover};
use super::{ACTIVITY, Watch, now};
use crate::calc::idle::controller::{Controller, Effect, State};
use crate::calc::idle::{PREP_AT_MS, checks};

/// What a takeover says later, about the run it belongs to.
#[derive(Clone, Copy)]
pub(super) enum Told {
    Settled,
    Spent,
    Returned,
}

pub(super) type Tell = Rc<dyn Fn(Told)>;

struct Run {
    watch: Rc<Watch>,
    controller: RefCell<Controller<Takeover>>,
    timer: RefCell<Option<TimeoutHandle>>,
    wait: RefCell<Option<TimeoutHandle>>,
    abort: RefCell<Option<AbortController>>,
    layout: RefCell<String>,
}

fn after(ms: f64, then: impl FnOnce() + 'static) -> Option<TimeoutHandle> {
    set_timeout_with_handle(then, Duration::from_millis(ms.max(0.0).ceil() as u64)).ok()
}

fn clear(slot: &RefCell<Option<TimeoutHandle>>) {
    if let Some(timer) = slot.borrow_mut().take() {
        timer.clear();
    }
}

impl Run {
    fn act(self: &Rc<Self>, step: impl FnOnce(&mut Controller<Takeover>) -> Vec<Effect>) {
        let effects = {
            let Ok(mut controller) = self.controller.try_borrow_mut() else { return };
            step(&mut controller)
        };
        for effect in effects {
            self.effect(effect);
        }
    }

    fn effect(self: &Rc<Self>, effect: Effect) {
        match effect {
            Effect::Prepare(run) => self.prepare(run),
            Effect::Wait(run, ms) => {
                let this = self.clone();
                *self.wait.borrow_mut() = after(ms.into(), move || this.act(|c| c.wait_over(run)));
            }
            Effect::Cancel => {
                if let Some(abort) = self.abort.borrow_mut().take() {
                    abort.abort();
                }
                clear(&self.wait);
            }
            Effect::Armed => self.rearm(),
            // A declined takeover is routine; one debug line, never an error.
            Effect::Declined => debug("idle takeover declined"),
        }
    }

    fn rearm(self: &Rc<Self>) {
        self.watch.last.set(now());
        self.schedule(PREP_AT_MS);
    }

    fn schedule(self: &Rc<Self>, ms: f64) {
        clear(&self.timer);
        let this = self.clone();
        *self.timer.borrow_mut() = after(ms, move || this.fire());
    }

    fn fire(self: &Rc<Self>) {
        let idle_for = now() - self.watch.last.get();
        if idle_for < PREP_AT_MS {
            return self.schedule(PREP_AT_MS - idle_for);
        }
        if !super::allowed_by_pref() || !super::preconditions() {
            return self.rearm();
        }
        self.act(|c| c.begin(super::preconditions()));
    }

    fn prepare(self: &Rc<Self>, run: u32) {
        let Ok(abort) = AbortController::new() else { return self.act(|c| c.prepared(run, None, 0.0)) };
        let signal = abort.signal();
        *self.abort.borrow_mut() = Some(abort);
        let this = self.clone();
        let tell: Tell = Rc::new(move |told| match told {
            Told::Settled => {
                if let Ok(mut c) = this.controller.try_borrow_mut() {
                    c.settled(run);
                }
            }
            Told::Spent => this.act(|c| c.spent(run)),
            Told::Returned => this.act(|c| c.returned(run)),
        });
        let this = self.clone();
        leptos::task::spawn_local(async move {
            let takeover = engine::prepare(&signal, &this.watch.capture, tell).await;
            let idle_for = now() - this.watch.last.get();
            this.act(|c| c.prepared(run, takeover, idle_for));
        });
    }

    fn showing(&self) -> bool {
        self.controller.try_borrow().is_ok_and(|c| matches!(c.state(), State::Morph | State::Settled | State::Mosh))
    }

    fn interrupt(self: &Rc<Self>) {
        self.watch.last.set(now());
        self.act(Controller::interrupt);
    }

    fn input(self: &Rc<Self>, event: &Event) {
        let kind = event.type_();
        let target = event.target();
        let on_document = target.as_ref().is_some_and(|t| js_sys::Object::is(t.as_ref(), document().as_ref()));
        // A scroll of the document itself moshes; a box's own scroll returns the page like any other input.
        if kind == "scroll" && on_document {
            return self.act(Controller::scrolled);
        }
        if self.showing() {
            let text = |name: &str| field(event, name).as_string().unwrap_or_default();
            let held = |name: &str| field(event, name) == wasm_bindgen::JsValue::TRUE;
            let element = target.and_then(|t| t.dyn_into::<web_sys::Element>().ok());
            let on_page = on_document || element.is_some_and(|e| matches!(e.tag_name().as_str(), "BODY" | "HTML"));
            let input = checks::Input {
                kind: &kind,
                pointer: &text("pointerType"),
                key: &text("key"),
                modified: held("ctrlKey") || held("metaKey") || held("altKey"),
                on_page,
            };
            if checks::scroll_gesture(&input) {
                return;
            }
        }
        if !self.watch.synthetic.get() {
            self.act(Controller::activity);
        }
    }
}

fn debug(line: &str) {
    let console = field(&window(), "console");
    if let Ok(debug) = field(&console, "debug").dyn_into::<js_sys::Function>() {
        let _ = debug.call1(&console, &line.into());
    }
}

/// The layout viewport at the screen's density: what a phone's toolbars and a pinch zoom leave alone.
fn layout() -> String {
    let (_, width, height) = super::viewport();
    checks::layout_key(width, height, window().device_pixel_ratio())
}

pub fn start(watch: Rc<Watch>) {
    let run = Rc::new(Run {
        watch,
        controller: RefCell::default(),
        timer: RefCell::default(),
        wait: RefCell::default(),
        abort: RefCell::default(),
        layout: RefCell::new(layout()),
    });
    // The listeners last as long as the page. The main file's run first, and have noted the input.
    for name in ACTIVITY {
        let run = run.clone();
        listen(&window(), name, true, move |event| run.input(&event));
    }
    let resized = {
        let run = run.clone();
        move |_: Event| {
            let next = layout();
            if *run.layout.borrow() != next {
                *run.layout.borrow_mut() = next;
                run.interrupt();
            }
        }
    };
    listen(&window(), "resize", false, resized.clone());
    if let Ok(viewport) = field(&window(), "visualViewport").dyn_into::<web_sys::EventTarget>() {
        listen(&viewport, "resize", false, resized);
    }
    let hidden = run.clone();
    listen(&window(), "pagehide", false, move |_| hidden.interrupt());
    // A page move (crates/client/pages.js): the takeover goes before the next page is drawn.
    for name in ["rmh:go", "rmh:leave"] {
        let run = run.clone();
        listen(&document(), name, false, move |_| run.interrupt());
    }
    let back = run.clone();
    listen(&window(), "pageshow", false, move |_| back.rearm());
    let seen = run.clone();
    listen(&document(), "visibilitychange", false, move |_| {
        if visible() {
            seen.watch.last.set(now());
            seen.act(Controller::activity);
        } else {
            // A hidden document cannot draw.
            seen.interrupt();
        }
    });
    run.fire();
}
