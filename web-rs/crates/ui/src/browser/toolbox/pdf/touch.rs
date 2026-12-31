//! The pointer and the keys on a page (`PageView.tsx`): a tap picks a line or an item, a drag moves, resizes, draws or
//! erases, and every one of them has its key. Form fields write their values here too.

use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, KeyboardEvent, PointerEvent};

use super::*;

/// How far from a line or an item a finger may land and still mean it, in CSS pixels.
const REACH_MOUSE: f64 = 3.0;
const REACH_TOUCH: f64 = 16.0;
/// A press that moves less than this is a tap.
const TAP: f64 = 4.0;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Press,
    Move,
    Resize,
    Draw,
    Erase,
}

struct Gesture {
    kind: Kind,
    page: String,
    from: Point,
    client: (f64, f64),
    item: Option<Item>,
    points: Vec<Point>,
}

#[derive(Default)]
pub(super) struct Touch {
    gesture: Option<Gesture>,
    /// The line under the mouse: its page, its key and its corners.
    pub(super) hover: Option<(String, String, Vec<Point>)>,
}

impl Touch {
    /// What is being drawn or erased on a page.
    pub(super) fn draft(&self, page: &str) -> Option<Vec<Point>> {
        let g = self.gesture.as_ref()?;
        (g.page == page && matches!(g.kind, Kind::Draw | Kind::Erase)).then(|| g.points.clone())
    }
}

impl App {
    pub(super) fn listen_desk(&self) {
        let Some(desk) = self.tool.get::<Element>("[data-p=desk]") else { return };
        for kind in ["pointerdown", "pointermove", "pointerup", "pointercancel", "pointerout"] {
            let held = self.clone();
            listen(&desk, kind, false, move |event| {
                let Some(target) = target(&event) else { return };
                let Some(svg) = closest(&target, "[data-p=surface]") else { return };
                let Some(page) = page_of(&svg).and_then(|id| held.page(&id)) else { return };
                let pointer: PointerEvent = event.unchecked_into();
                match pointer.type_().as_str() {
                    "pointerdown" => held.down(&svg, &page, &pointer),
                    "pointermove" => held.moved_to(&svg, &page, &pointer),
                    "pointerup" => held.up(&svg, &page, &pointer),
                    "pointercancel" => {
                        held.state.borrow_mut().touch.gesture = None;
                        held.render_live(&page.id);
                    }
                    _ => {
                        let inside = pointer
                            .related_target()
                            .and_then(|to| to.dyn_into::<web_sys::Node>().ok())
                            .is_some_and(|to| svg.contains(Some(&to)));
                        if !inside && held.state.borrow_mut().touch.hover.take().is_some() {
                            set_attr(&svg, "data-hover", None);
                            held.render_live(&page.id);
                        }
                    }
                }
            });
        }
        // A finger that drags something must not scroll the page too.
        let held = self.clone();
        listen(&desk, "touchmove", false, move |event| {
            let dragging = held.state.borrow().touch.gesture.as_ref().is_some_and(|g| g.kind != Kind::Press);
            if dragging && event.cancelable() {
                event.prevent_default();
            }
        });
        let held = self.clone();
        listen(&desk, "keydown", false, move |event| {
            let Some(target) = target(&event) else { return };
            let Some(page) = page_of(&target).and_then(|id| held.page(&id)) else { return };
            held.key(&target, &page, event.unchecked_ref());
        });
        for kind in ["input", "change"] {
            let held = self.clone();
            listen(&desk, kind, false, move |event| {
                let Some(target) = target(&event) else { return };
                let Some(name) = target.get_attribute("data-name") else { return };
                let kind = target.get_attribute("type").unwrap_or_default();
                let value = if kind == "checkbox" {
                    Value::Flag(get(&target, "checked").as_bool().unwrap_or(false))
                } else {
                    Value::Text(get(&target, "value").as_string().unwrap_or_default())
                };
                let key = format!("field:{name}");
                held.change(Some(&key), |e| {
                    e.fields.insert(name, value);
                });
                held.render();
            });
        }
    }

    /// Where on the page, in its own points, a press is.
    fn at(&self, svg: &Element, page: &Page, client: (f64, f64)) -> Point {
        let (size, turn) = self.size_of(page);
        let scale = self.scale_of(page);
        let Some(sheet) = closest(svg, "[data-p=sheet]") else { return pt(0.0, 0.0) };
        let bounds = sheet.get_bounding_client_rect();
        from_shown(pt((client.0 - bounds.x()) / scale, (client.1 - bounds.y()) / scale), turn, size)
    }

    fn down(&self, svg: &Element, page: &Page, e: &PointerEvent) {
        if e.button() != 0 || !e.is_primary() {
            return;
        }
        let client = (f64::from(e.client_x()), f64::from(e.client_y()));
        let from = self.at(svg, page, client);
        let mode = self.state.borrow().mode;
        let scale = self.scale_of(page);
        let mouse = e.pointer_type() == "mouse";
        let mut gesture =
            Gesture { kind: Kind::Press, page: page.id.clone(), from, client, item: None, points: Vec::new() };
        let selected = self.selected().filter(|s| s.0.id == page.id).map(|s| s.1);
        if matches!(mode, Mode::Draw | Mode::Erase) {
            gesture.kind = if mode == Mode::Draw { Kind::Draw } else { Kind::Erase };
            gesture.points = vec![from];
        } else if let (Mode::Edit, Some(selected)) = (mode, selected) {
            let corners = outline_of(&selected, &self.width_of(&page.source));
            let handle = if mouse { 10.0 } else { 22.0 } / scale;
            if (from.x - corners[2].x).hypot(from.y - corners[2].y) <= handle {
                gesture.kind = Kind::Resize;
                gesture.item = Some(selected);
            } else if distance_to(from, &corners) <= if mouse { REACH_MOUSE } else { REACH_TOUCH } / scale {
                gesture.kind = Kind::Move;
                gesture.item = Some(selected);
            }
        }
        if gesture.kind != Kind::Press {
            let _ = svg.set_pointer_capture(e.pointer_id());
        }
        self.state.borrow_mut().touch.gesture = Some(gesture);
        self.render_live(&page.id);
    }

    fn moved_to(&self, svg: &Element, page: &Page, e: &PointerEvent) {
        let client = (f64::from(e.client_x()), f64::from(e.client_y()));
        let p = self.at(svg, page, client);
        let held = {
            let s = self.state.borrow();
            s.touch
                .gesture
                .as_ref()
                .filter(|g| g.page == page.id)
                .map(|g| (g.kind, g.from, g.client, g.points.is_empty()))
        };
        let Some((kind, from, down, still)) = held else {
            if e.pointer_type() == "mouse" && self.state.borrow().mode == Mode::Edit {
                self.hover(svg, page, p);
            }
            return;
        };
        match kind {
            Kind::Press => {}
            Kind::Draw | Kind::Erase => {
                let shape = self.state.borrow().drawing.as_ref().map_or(Shape::Pen, |d| d.0);
                let free = kind == Kind::Draw && matches!(shape, Shape::Pen | Shape::Marker);
                let more: Vec<Point> = if free {
                    let list = call(e, "getCoalescedEvents", &[]).map(|l| js_sys::Array::from(&l));
                    list.map(|list| {
                        list.iter()
                            .map(|c| {
                                let c: PointerEvent = c.unchecked_into();
                                self.at(svg, page, (f64::from(c.client_x()), f64::from(c.client_y())))
                            })
                            .collect()
                    })
                    .unwrap_or_default()
                } else {
                    Vec::new()
                };
                if let Some(g) = self.state.borrow_mut().touch.gesture.as_mut() {
                    if !free {
                        g.points = vec![from, p];
                    } else if more.is_empty() {
                        g.points.push(p);
                    } else {
                        g.points.extend(more);
                    }
                }
                self.render_live(&page.id);
            }
            Kind::Move | Kind::Resize => {
                if (client.0 - down.0).hypot(client.1 - down.1) < TAP && still {
                    return;
                }
                let item = {
                    let mut s = self.state.borrow_mut();
                    s.touch.gesture.as_mut().and_then(|g| {
                        g.points = vec![p];
                        g.item.clone()
                    })
                };
                let Some(item) = item else { return };
                let next = if kind == Kind::Move {
                    moved(&item, p.x - from.x, p.y - from.y)
                } else {
                    resized(&item, p, &self.width_of(&page.source))
                };
                let key = format!("drag:{}:{}", item.id(), e.pointer_id());
                self.put(&page.id, next, Some(&key));
            }
        }
    }

    fn hover(&self, svg: &Element, page: &Page, p: Point) {
        let width = self.width_of(&page.source);
        let outlines: Vec<Vec<Point>> = self.there(page).iter().map(|i| outline_of(i, &width)).collect();
        let next = if nearest(p, outlines.iter().map(Vec::as_slice), 0.0).is_some() {
            None
        } else {
            let lines = self.free(page, &self.lines_of(page));
            let reach = REACH_MOUSE / self.scale_of(page);
            nearest(p, lines.iter().map(|l| l.corners.as_slice()), reach)
                .map(|i| (page.id.clone(), lines[i].key.clone(), lines[i].corners.clone()))
        };
        let changed = self.state.borrow().touch.hover != next;
        if changed {
            set_attr(svg, "data-hover", next.is_some().then_some(""));
            self.state.borrow_mut().touch.hover = next;
            self.render_live(&page.id);
        }
    }

    fn up(&self, svg: &Element, page: &Page, e: &PointerEvent) {
        let gesture = self.state.borrow_mut().touch.gesture.take();
        self.render_live(&page.id);
        let Some(g) = gesture.filter(|g| g.page == page.id) else { return };
        let client = (f64::from(e.client_x()), f64::from(e.client_y()));
        let p = self.at(svg, page, client);
        let tap = (client.0 - g.client.0).hypot(client.1 - g.client.1) < TAP;
        let (size, turn) = self.size_of(page);
        let scale = self.scale_of(page);
        match g.kind {
            Kind::Draw => {
                let (shape, color, width) = self.state.borrow().drawing.clone().unwrap_or_else(|| pen(Shape::Pen));
                if tap && shape != Shape::Pen {
                    return;
                }
                let strokes = vec![thinned(&g.points, 0.6 / scale)];
                self.add(&page.id, Item::Ink(Ink { id: uuid(), shape, strokes, color, width }));
            }
            Kind::Erase => {
                let area = between(g.from, p);
                if area.width * scale >= TAP && area.height * scale >= TAP {
                    self.erase(page, area, size);
                }
            }
            Kind::Move | Kind::Resize if !tap => {
                if let Some(item) = g.item {
                    self.select(Some((page.id.clone(), item.id().to_owned())));
                    self.render();
                }
            }
            _ if tap => {
                if self.state.borrow().mode == Mode::Text {
                    return self.add_text(page.id.clone(), p, turn);
                }
                let reach = if e.pointer_type() == "mouse" { REACH_MOUSE } else { REACH_TOUCH } / scale;
                let width = self.width_of(&page.source);
                let there = self.there(page);
                let outlines: Vec<Vec<Point>> = there.iter().map(|i| outline_of(i, &width)).collect();
                if let Some(i) = nearest(p, outlines.iter().map(Vec::as_slice), reach) {
                    self.select(Some((page.id.clone(), there[i].id().to_owned())));
                    return self.render();
                }
                let lines = self.free(page, &self.lines_of(page));
                match nearest(p, lines.iter().map(|l| l.corners.as_slice()), reach) {
                    Some(i) => self.start_line(page.clone(), lines[i].clone(), false),
                    None => {
                        self.select(None);
                        self.render();
                    }
                }
            }
            _ => {}
        }
    }

    fn erase(&self, page: &Page, area: Rect, size: Size) {
        let black = self.state.borrow().black;
        let (x, y, width, height) = (area.x, area.y, area.width, area.height);
        let corners = corners_of(area, 0.0);
        let host = self.state.borrow().desk.views.get(&page.id).map(|v| v.at.host.clone());
        let paper = host.map_or_else(|| "#ffffff".to_owned(), |host| self.paper_of(&host, &corners, size));
        let item = Erase { id: uuid(), x, y, width, height, angle: 0.0, black, paper };
        self.add(&page.id, Item::Erase(item));
    }

    /// Takes a line up to be changed, or what it has already been made into.
    fn start_line(&self, page: Page, line: Line, then_options: bool) {
        self.state.borrow_mut().desk.busy = Some((page.id.clone(), line.key.clone()));
        self.render();
        let held = self.clone();
        spawn_local(async move {
            let known = page.items.iter().find(|i| i.text().is_some_and(|t| t.line.as_ref() == Some(&line.key)));
            if let Some(known) = known {
                held.select(Some((page.id.clone(), known.id().to_owned())));
            } else {
                held.edit(&page, &line).await;
            }
            {
                let mut s = held.state.borrow_mut();
                s.desk.busy = None;
                s.touch.hover = None;
            }
            held.render();
            if then_options {
                held.to_options();
            }
        });
    }

    fn key(&self, target: &Element, page: &Page, e: &KeyboardEvent) {
        let key = e.key();
        let enter = key == "Enter" || key == " ";
        let (size, turn) = self.size_of(page);
        if let Some(mark) = closest(target, "[data-line]") {
            let index: usize = mark.get_attribute("data-line").and_then(|i| i.parse().ok()).unwrap_or(0);
            let lines = self.free(page, &self.lines_of(page));
            if enter {
                e.prevent_default();
                if let Some(line) = lines.get(index) {
                    self.start_line(page.clone(), line.clone(), true);
                }
            } else if key == "ArrowDown" || key == "ArrowUp" {
                e.prevent_default();
                let next = if key == "ArrowDown" { index + 1 } else { index.saturating_sub(1) };
                let next = next.min(lines.len().saturating_sub(1));
                self.state.borrow_mut().desk.focused.insert(page.id.clone(), next);
                self.render_overlay(page);
                if let Some(marks) = mark.parent_element() {
                    self.focus_mark(&marks, &format!("[data-line='{next}']"));
                }
            }
            return;
        }
        if let Some(mark) = closest(target, "[data-item]") {
            let id = mark.get_attribute("data-item").unwrap_or_default();
            let Some(item) = page.item(&id) else { return };
            if enter {
                e.prevent_default();
                self.select(Some((page.id.clone(), id)));
                self.render();
                return self.to_options();
            }
            if key == "Delete" || key == "Backspace" {
                e.prevent_default();
                return self.remove(&page.id, &id);
            }
            let arrow = match key.as_str() {
                "ArrowLeft" => (-1.0, 0.0),
                "ArrowRight" => (1.0, 0.0),
                "ArrowUp" => (0.0, -1.0),
                "ArrowDown" => (0.0, 1.0),
                _ => return,
            };
            e.prevent_default();
            let step = if e.alt_key() { 10.0 } else { 2.0 };
            let zero = from_shown(pt(0.0, 0.0), turn, size);
            let by = from_shown(pt(arrow.0 * step, arrow.1 * step), turn, size);
            let (dx, dy) = (by.x - zero.x, by.y - zero.y);
            let width = self.width_of(&page.source);
            let corner = outline_of(item, &width)[2];
            let next = if e.shift_key() {
                resized(item, pt(corner.x + dx, corner.y + dy), &width)
            } else {
                moved(item, dx, dy)
            };
            return self.put(&page.id, next, Some(&format!("keys:{id}")));
        }
        if !enter || target.get_attribute("data-p").as_deref() != Some("surface") {
            return;
        }
        let c = pt(size.width / 2.0, size.height / 2.0);
        let mode = self.state.borrow().mode;
        match mode {
            Mode::Text => self.add_text(page.id.clone(), c, turn),
            Mode::Erase => self.erase(page, Rect { x: c.x - 60.0, y: c.y - 12.0, width: 120.0, height: 24.0 }, size),
            Mode::Draw => {
                let (shape, color, width) = self.state.borrow().drawing.clone().unwrap_or_else(|| pen(Shape::Pen));
                let end = if shape == Shape::Box { c.y + 40.0 } else { c.y };
                let strokes = vec![vec![pt(c.x - 60.0, c.y), pt(c.x + 60.0, end)]];
                self.add(&page.id, Item::Ink(Ink { id: uuid(), shape, strokes, color, width }));
            }
            Mode::Edit => return,
        }
        e.prevent_default();
    }
}
