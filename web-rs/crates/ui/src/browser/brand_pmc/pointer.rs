//! What follows a fine pointer: the ring cursor, the buttons that lean, and the roster's picture preview.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, PointerEvent};

use super::next_frame;
use crate::browser::dom::{self, all, find};
use crate::browser::listen;
use crate::calc::brand_pmc::{frame_position, magnetic_offset};

fn mouse(event: Event) -> Option<PointerEvent> {
    event.dyn_into::<PointerEvent>().ok().filter(|e| e.pointer_type() == "mouse")
}

fn under(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}

fn leave_document(run: impl FnMut(Event) + 'static) {
    if let Some(html) = document().document_element() {
        listen(&html, "pointerleave", false, run);
    }
}

/// `Cursor`: a ring over what is marked `data-cursor`.
pub(super) fn cursor(root: &Element) {
    let Ok(ring) = document().create_element("div") else { return };
    ring.set_class_name("rmhp-cursor");
    dom::set_attr(&ring, "aria-hidden", Some("true"));
    let _ = root.append_child(&ring);
    let held = ring.clone();
    listen(&document(), "pointermove", false, move |event| {
        let target = under(&event, "[data-cursor]");
        let Some(event) = mouse(event) else { return };
        let label = target.as_ref().and_then(|t| t.get_attribute("data-cursor-label")).unwrap_or_default();
        let class = held.class_list();
        let _ = class.toggle_with_force("is-active", target.is_some());
        let _ = class.toggle_with_force("has-label", !label.is_empty());
        if held.text_content().unwrap_or_default() != label {
            held.set_text_content(None);
            if !label.is_empty()
                && let Ok(span) = document().create_element("span")
            {
                span.set_class_name("t-small");
                span.set_text_content(Some(&label));
                let _ = held.append_child(&span);
            }
        }
        let at = format!("translate3d({}px, {}px, 0) translate(-50%, -50%)", event.client_x(), event.client_y());
        dom::set_style(&held, "transform", Some(&at));
    });
    leave_document(move |_| {
        let _ = ring.class_list().remove_1("is-active");
    });
}

#[derive(Default, Clone, Copy)]
struct Lean {
    at: (f64, f64),
    speed: (f64, f64),
    /// None springs back to rest.
    to: Option<(f64, f64)>,
}

struct Magnet {
    element: Element,
    label: Option<Element>,
    lean: Cell<Lean>,
}

impl Magnet {
    /// One frame of `seconds`. False once it has come to rest.
    fn step(&self, seconds: f64) -> bool {
        let mut lean = self.lean.get();
        let going = match lean.to {
            Some((x, y)) => {
                let share = 1.0 - (-seconds * 9.0).exp();
                lean.at = (lean.at.0 + (x - lean.at.0) * share, lean.at.1 + (y - lean.at.1) * share);
                lean.speed = (0.0, 0.0);
                (x - lean.at.0).abs() + (y - lean.at.1).abs() > 0.05
            }
            None => {
                let pull = |at: f64, speed: f64| speed + (-160.0 * at - 12.0 * speed) * seconds;
                lean.speed = (pull(lean.at.0, lean.speed.0), pull(lean.at.1, lean.speed.1));
                lean.at = (lean.at.0 + lean.speed.0 * seconds, lean.at.1 + lean.speed.1 * seconds);
                let left = lean.at.0.abs() + lean.at.1.abs() + (lean.speed.0.abs() + lean.speed.1.abs()) / 20.0;
                if left < 0.05 {
                    lean = Lean::default();
                }
                left >= 0.05
            }
        };
        self.lean.set(lean);
        let write = |element: &Element, share: f64| {
            let (x, y) = lean.at;
            let value = (x != 0.0 || y != 0.0).then(|| [dom::px(x * share), dom::px(y * share)].join(" "));
            dom::set_style(element, "translate", value.as_deref());
        };
        write(&self.element, 1.0);
        if let Some(label) = &self.label {
            write(label, 0.4);
        }
        going
    }
}

/// `useMagnetic`: a call to action leans towards a nearby pointer.
pub(super) fn magnets(root: &Element) {
    let magnets: Rc<Vec<Magnet>> = Rc::new(
        all::<Element>(root, "a.cta")
            .into_iter()
            .map(|element| Magnet { label: find(&element, ".cta-label"), element, lean: Cell::default() })
            .collect(),
    );
    let running = Rc::new(Cell::new(false));
    let run = {
        let magnets = magnets.clone();
        Rc::new(move || {
            if running.replace(true) {
                return;
            }
            let (magnets, running) = (magnets.clone(), running.clone());
            leptos::task::spawn_local(async move {
                let mut last = next_frame().await;
                loop {
                    let now = next_frame().await;
                    let seconds = ((now - last) / 1000.0).clamp(0.0, 0.032);
                    last = now;
                    let going = magnets.iter().fold(false, |going, m| m.step(seconds) || going);
                    if !going {
                        break;
                    }
                }
                running.set(false);
            });
        })
    };
    let (held, wake) = (magnets.clone(), run.clone());
    listen(&document(), "pointermove", false, move |event| {
        let Ok(event) = event.dyn_into::<PointerEvent>() else { return };
        if event.pointer_type() == "touch" {
            return;
        }
        let mut moved = false;
        for magnet in held.iter() {
            let rect = magnet.element.get_bounding_client_rect();
            if rect.width() == 0.0 {
                continue;
            }
            let mut lean = magnet.lean.get();
            // The box as it rests: without the lean it has now.
            let rest = (rect.left() - lean.at.0, rect.top() - lean.at.1, rect.width(), rect.height());
            let to = magnetic_offset(rest, f64::from(event.client_x()), f64::from(event.client_y()));
            moved |= to.is_some() || lean.to.is_some();
            lean.to = to;
            magnet.lean.set(lean);
        }
        if moved {
            wake();
        }
    });
    leave_document(move |_| {
        for magnet in magnets.iter() {
            let mut lean = magnet.lean.get();
            lean.to = None;
            magnet.lean.set(lean);
        }
        run();
    });
}

const SHUT: &str = "inset(100% 0px 0px 0px)";
const SHOWN: &str = "inset(0px)";

struct Preview {
    frame: HtmlElement,
    pictures: [HtmlElement; 2],
    top: Cell<usize>,
    open: Cell<bool>,
    row: RefCell<Option<Element>>,
    /// Where it is and where it goes: x, y and the lean in degrees.
    at: Cell<[f64; 3]>,
    to: Cell<[f64; 3]>,
    last: Cell<(f64, f64)>,
    settle: Cell<Option<TimeoutHandle>>,
    running: Cell<bool>,
}

impl Preview {
    fn write(&self) {
        let [x, y, turn] = self.at.get().map(dom::number);
        let value = format!("translate3d({x}px, {y}px, 0) rotate({turn}deg)");
        dom::set_style(&self.frame, "transform", Some(&value));
    }

    fn follow(self: &Rc<Self>) {
        if self.running.replace(true) {
            return;
        }
        let held = self.clone();
        leptos::task::spawn_local(async move {
            let mut last = next_frame().await;
            loop {
                let now = next_frame().await;
                let share = 1.0 - (-((now - last) / 1000.0).clamp(0.0, 0.064) * 9.0).exp();
                last = now;
                let (mut at, to) = (held.at.get(), held.to.get());
                for (at, to) in at.iter_mut().zip(to) {
                    *at += (to - *at) * share;
                }
                held.at.set(at);
                held.write();
                if at.iter().zip(to).all(|(at, to)| (at - to).abs() < 0.1) {
                    break;
                }
            }
            held.running.set(false);
        });
    }

    /// Past the row's words, so they stay readable.
    fn place(&self, event: &PointerEvent) -> (f64, f64) {
        let avoid = self.row.borrow().as_ref().and_then(|row| {
            let range = document().create_range().ok()?;
            range.select_node_contents(row).ok()?;
            let right = range.get_bounding_client_rect().right();
            let rect = row.get_bounding_client_rect();
            Some((right, rect.top(), rect.bottom()))
        });
        let size = |value: Result<wasm_bindgen::JsValue, _>| value.ok().and_then(|v| v.as_f64()).unwrap_or_default();
        let (vw, vh) = (size(window().inner_width()), size(window().inner_height()));
        frame_position(f64::from(event.client_x()), f64::from(event.client_y()), vw, vh, avoid)
    }

    fn wipe(picture: &HtmlElement, clip: &str, animate: bool) {
        dom::set_style(picture, "transition", (!animate).then_some("none"));
        dom::set_style(picture, "clip-path", Some(clip));
    }

    fn show(&self, row: &Element, event: &PointerEvent) {
        let Some(source) = row.get_attribute("data-preview") else { return };
        let [first, second] = &self.pictures;
        let (top, other) = if self.top.get() == 0 { (first, second) } else { (second, first) };
        if !self.open.get() {
            if top.get_attribute("src").as_deref() != Some(source.as_str()) {
                dom::set_attr(top, "src", Some(&source));
            }
            Self::wipe(top, SHOWN, false);
            Self::wipe(other, SHUT, false);
            let (x, y) = self.place(event);
            self.at.set([x, y, 0.0]);
            self.to.set([x, y, 0.0]);
            self.write();
            dom::set_style(&self.frame, "transition", Some("none"));
            dom::set_style(&self.frame, "clip-path", Some(SHUT));
            let _ = self.frame.offset_height();
            dom::set_style(&self.frame, "transition", None);
            dom::set_style(&self.frame, "clip-path", Some(SHOWN));
            self.open.set(true);
        } else {
            if top.get_attribute("src").as_deref() == Some(source.as_str()) {
                return;
            }
            dom::set_attr(other, "src", Some(&source));
            dom::set_style(top, "z-index", Some("1"));
            dom::set_style(other, "z-index", Some("2"));
            Self::wipe(other, SHUT, false);
            let _ = other.offset_height();
            Self::wipe(other, SHOWN, true);
            self.top.set(1 - self.top.get());
        }
    }

    fn upright(&self) {
        if let Some(timer) = self.settle.take() {
            timer.clear();
        }
        let [x, y, _] = self.to.get();
        self.to.set([x, y, 0.0]);
    }

    fn close(self: &Rc<Self>) {
        if !self.open.replace(false) {
            return;
        }
        *self.row.borrow_mut() = None;
        self.upright();
        self.follow();
        dom::set_style(&self.frame, "clip-path", Some(SHUT));
    }
}

/// `HoverPreview`: one picture frame that follows the pointer over the roster.
pub(super) fn preview(root: &Element) {
    let lists = all::<Element>(root, ".roster-list");
    if lists.is_empty() {
        return;
    }
    let Some(frame) = dom::build(
        r#"<div class="hp-frame" aria-hidden="true"><img class="hp-img" alt="" decoding="async"><img class="hp-img" alt="" decoding="async"></div>"#,
    ) else {
        return;
    };
    let _ = root.append_child(&frame);
    let [Some(first), Some(second)] = ["img:first-child", "img:last-child"].map(|s| find::<HtmlElement>(&frame, s))
    else {
        return;
    };
    let preview = Rc::new(Preview {
        frame: frame.unchecked_into(),
        pictures: [first, second],
        top: Cell::new(0),
        open: Cell::new(false),
        row: RefCell::new(None),
        at: Cell::default(),
        to: Cell::default(),
        last: Cell::default(),
        settle: Cell::new(None),
        running: Cell::new(false),
    });
    for list in lists {
        let held = preview.clone();
        listen(&list, "pointerover", false, move |event| {
            let row = under(&event, "[data-preview]");
            let (Some(row), Some(event)) = (row, mouse(event)) else { return };
            if held.row.borrow().as_ref() == Some(&row) {
                return;
            }
            *held.row.borrow_mut() = Some(row.clone());
            held.last.set((f64::from(event.client_x()), event.time_stamp()));
            held.show(&row, &event);
        });
        let held = preview.clone();
        listen(&list, "pointermove", false, move |event| {
            let Some(event) = mouse(event) else { return };
            if !held.open.get() {
                return;
            }
            let (x, y) = held.place(&event);
            let (last_x, last_time) = held.last.get();
            let (px, time) = (f64::from(event.client_x()), event.time_stamp());
            held.upright();
            if time > last_time {
                let turn = ((px - last_x) / (time - last_time) * 4.0).clamp(-6.0, 6.0);
                held.to.set([x, y, turn]);
            } else {
                held.to.set([x, y, 0.0]);
            }
            held.last.set((px, time));
            let still = held.clone();
            let timer = set_timeout_with_handle(
                move || {
                    still.settle.set(None);
                    still.upright();
                    still.follow();
                },
                std::time::Duration::from_millis(90),
            );
            held.settle.set(timer.ok());
            held.follow();
        });
        let held = preview.clone();
        listen(&list, "pointerleave", false, move |_| held.close());
    }
}
