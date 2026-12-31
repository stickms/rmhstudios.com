//! A signature (`SignDialog.tsx`): drawn on a pad it stays lines; typed, or lifted from a photo, it is a picture that is
//! clear round its ink.

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, HtmlInputElement, PointerEvent};

use super::*;
use crate::islands::dialog::{self, Dialog, Look};

const PAD: (f64, f64) = (400.0, 150.0);

/// What the dialog keeps between openings.
#[derive(Default)]
pub(super) struct Sign {
    how: String,
    blue: bool,
    strokes: Vec<Vec<Point>>,
    name: String,
    unread: bool,
    drawing: bool,
}

impl Sign {
    fn color(&self) -> &'static str {
        if self.blue { "#1a3fae" } else { "#111111" }
    }

    fn how(&self) -> &str {
        if self.how.is_empty() { "draw" } else { &self.how }
    }
}

fn point(pad: &Element, client: (f64, f64)) -> Point {
    let b = pad.get_bounding_client_rect();
    pt((client.0 - b.x()) / b.width() * PAD.0, (client.1 - b.y()) / b.height() * PAD.1)
}

fn client(e: &PointerEvent) -> (f64, f64) {
    (f64::from(e.client_x()), f64::from(e.client_y()))
}

impl App {
    pub(super) fn open_sign(&self) {
        let Some(template) = self.tool.get::<Element>("template[data-tpl=sign]") else { return };
        let look = Look { described: false, ..Look::new(dialog::LG) };
        let Some(dialog) = Dialog::open(look, &template.inner_html(), || {}) else { return };
        self.lib("signatureFont", &[]);
        self.state.borrow_mut().sign.unread = false;
        let content = dialog.content().clone();
        {
            let s = self.state.borrow();
            for (name, value) in [("how", s.sign.how()), ("ink", if s.sign.blue { "blue" } else { "black" })] {
                for radio in all::<HtmlInputElement>(&content, &["[data-f=", name, "]"].concat()) {
                    radio.set_checked(radio.value() == value);
                }
            }
            if let Some(input) = part(&content, "name").and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) {
                input.set_value(&s.sign.name);
            }
        }
        self.paint_sign(&content);
        for kind in ["input", "change"] {
            let (held, open) = (self.clone(), dialog.clone());
            dialog.on(kind, move |content, event| {
                let Some(target) = target(&event) else { return };
                let value = kit::value_of(&target);
                let field = target.get_attribute("data-f").or_else(|| target.get_attribute("data-p"));
                match field.as_deref() {
                    Some("how") => held.state.borrow_mut().sign.how = value,
                    Some("ink") => held.state.borrow_mut().sign.blue = value == "blue",
                    Some("name") => held.state.borrow_mut().sign.name = value,
                    Some("photo") => {
                        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
                        let file = kit::list(input.files()).into_iter().next();
                        input.set_value("");
                        if let Some(file) = file {
                            held.sign_picture(open.clone(), "photo", vec![file.into()]);
                        }
                        return;
                    }
                    _ => return,
                }
                held.paint_sign(content);
            });
        }
        for kind in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
            let held = self.clone();
            dialog.on(kind, move |content, event| {
                let Some(pad) = part(content, "pad") else { return };
                let e: PointerEvent = event.unchecked_into();
                match e.type_().as_str() {
                    "pointerdown" => {
                        let on_pad = e
                            .target()
                            .and_then(|t| t.dyn_into::<Element>().ok())
                            .is_some_and(|t| pad.contains(Some(&t)));
                        if !on_pad || !e.is_primary() || e.button() != 0 {
                            return;
                        }
                        let _ = pad.set_pointer_capture(e.pointer_id());
                        let p = point(&pad, client(&e));
                        let mut s = held.state.borrow_mut();
                        s.sign.drawing = true;
                        s.sign.strokes.push(vec![p]);
                    }
                    "pointermove" => {
                        if !held.state.borrow().sign.drawing {
                            return;
                        }
                        let more = call(&e, "getCoalescedEvents", &[]).map(|l| js_sys::Array::from(&l));
                        let mut points: Vec<Point> = more
                            .map(|l| l.iter().map(|c| point(&pad, client(&c.unchecked_into()))).collect())
                            .unwrap_or_default();
                        if points.is_empty() {
                            points.push(point(&pad, client(&e)));
                        }
                        if let Some(stroke) = held.state.borrow_mut().sign.strokes.last_mut() {
                            stroke.extend(points);
                        }
                    }
                    _ => held.state.borrow_mut().sign.drawing = false,
                }
                held.paint_sign(content);
            });
        }
        let (held, open) = (self.clone(), dialog.clone());
        dialog.on("click", move |content, event| {
            let Some(act) = target(&event).and_then(|t| closest(&t, "[data-act]")) else { return };
            match act.get_attribute("data-act").as_deref() {
                Some("clear") => {
                    held.state.borrow_mut().sign.strokes.clear();
                    held.paint_sign(content);
                }
                Some("add") => {
                    let (how, strokes, name, color) = {
                        let s = held.state.borrow();
                        (s.sign.how().to_owned(), s.sign.strokes.clone(), s.sign.name.trim().to_owned(), s.sign.color())
                    };
                    if how == "draw" {
                        held.sign_lines(&open, &strokes, color);
                    } else {
                        held.sign_picture(open.clone(), "typed", vec![name.into(), color.into()]);
                    }
                }
                _ => {}
            }
        });
    }

    fn paint_sign(&self, content: &Element) {
        let (how, strokes, name, color, unread) = {
            let s = self.state.borrow();
            (s.sign.how().to_owned(), s.sign.strokes.clone(), s.sign.name.clone(), s.sign.color(), s.sign.unread)
        };
        for panel in all::<Element>(content, "[data-how]") {
            hide(&panel, panel.get_attribute("data-how").as_deref() != Some(&how));
        }
        if let Some(ink) = part(content, "ink") {
            let d = self.lib("path", &[json(&strokes), false.into()]).and_then(|d| d.as_string());
            attr(&ink, "d", &d.unwrap_or_default());
            attr(&ink, "stroke", color);
        }
        if let Some(typed) = part(content, "typed") {
            text(&typed, &name);
            attr(&typed, "style", &format!("color:{color}"));
        }
        if let Some(error) = part(content, "unread") {
            hide(&error, !unread);
        }
        let bounds = bounds_of(strokes.iter().flatten());
        let ready = match how.as_str() {
            "draw" => bounds.width + bounds.height > 10.0,
            "type" => !name.trim().is_empty(),
            _ => false,
        };
        for (name, hidden) in [("inks", how == "picture"), ("foot", how == "picture"), ("clear", how != "draw")] {
            if let Some(element) = part(content, name) {
                hide(&element, hidden);
            }
        }
        if let Some(clear) = part(content, "clear") {
            disable(&clear, strokes.is_empty());
        }
        if let Some(add) = part(content, "add") {
            disable(&add, !ready);
        }
    }

    fn sign_lines(&self, dialog: &Dialog, strokes: &[Vec<Point>], color: &str) {
        let bounds = bounds_of(strokes.iter().flatten());
        dialog.close();
        self.state.borrow_mut().sign.strokes.clear();
        let shape = (bounds.width.max(1.0), bounds.height.max(1.0));
        self.place_in_view(shape, 160.0, |into, angle| {
            let (strokes, width) = placed_strokes(strokes, 2.5, into, angle);
            Item::Ink(Ink { id: uuid(), shape: Shape::Pen, strokes, color: color.to_owned(), width })
        });
    }

    /// Asks the widget for the picture `method` makes, and puts it on the page.
    fn sign_picture(&self, dialog: Dialog, method: &'static str, args: Vec<JsValue>) {
        let held = self.clone();
        spawn_local(async move {
            let answer = resolved(held.lib(method, &args)).await.filter(|a| a.is_string());
            if answer.is_some() {
                dialog.close();
                {
                    let mut s = held.state.borrow_mut();
                    s.sign.strokes.clear();
                    s.sign.unread = false;
                }
                held.place_picture(answer, 160.0);
            } else {
                held.state.borrow_mut().sign.unread = true;
                held.paint_sign(dialog.content());
            }
        });
    }
}
