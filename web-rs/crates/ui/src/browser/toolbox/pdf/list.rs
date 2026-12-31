//! The document's pages in a list (`PagesView.tsx`, `SortableList`): their order, their turn, and pages from other
//! files. A row is dragged by its grip, moved by its arrows, or given a place by number.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, KeyboardEvent, PointerEvent};

use super::desk::{Surface, num};
use super::*;

const THUMB: f64 = 76.0;

pub(super) struct Row {
    item: Element,
    host: Element,
    surface: Surface,
    content: String,
    /// The place its number field was last filled with.
    at: usize,
}

impl App {
    pub(super) fn listen_list(&self) {
        let Some(list) = self.tool.get::<Element>("[data-p=list]") else { return };
        let held = self.clone();
        listen(&list, "change", false, move |event| {
            let Some(input) = target(&event).filter(|t| t.get_attribute("data-p").as_deref() == Some("place")) else {
                return;
            };
            let Some(page) = page_of(&input) else { return };
            let value = kit::value_of(&input);
            if value.is_empty() {
                return;
            }
            let to = kit::to_number(&value);
            if to.is_finite() {
                held.change(None, |e| e.move_page(&page, to as isize - 1));
                held.render();
            }
        });
        listen(&list, "keydown", false, move |event| {
            let Some(input) = target(&event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            if event.unchecked_ref::<KeyboardEvent>().key() == "Enter" {
                let _ = input.blur();
            }
        });
        let held = self.clone();
        listen(&list, "pointerdown", false, move |event| {
            let Some(grip) = target(&event).and_then(|t| closest(&t, ".pf-grip")) else { return };
            event.prevent_default();
            held.state.borrow_mut().drag = page_of(&grip);
        });
        let held = self.clone();
        listen(&window(), "pointermove", false, move |event| {
            let Some(page) = held.state.borrow().drag.clone() else { return };
            let y = f64::from(event.unchecked_ref::<PointerEvent>().client_y());
            let Some(list) = held.tool.get::<Element>("[data-p=list]") else { return };
            let to = all::<Element>(&list, "[data-page]")
                .iter()
                .filter(|row| row.get_attribute("data-page").as_deref() != Some(&page))
                .filter(|row| {
                    let b = row.get_bounding_client_rect();
                    b.top() + b.height() / 2.0 < y
                })
                .count();
            let at = held.state.borrow().history.now.pages.iter().position(|p| p.id == page);
            if at.is_some_and(|at| at != to) {
                held.change(Some(&format!("order:{page}")), |e| e.move_page(&page, to as isize));
                held.render();
            }
        });
        for kind in ["pointerup", "pointercancel"] {
            let held = self.clone();
            listen(&window(), kind, false, move |_| {
                let mut s = held.state.borrow_mut();
                if s.drag.take().is_some() {
                    s.history.settle();
                }
            });
        }
    }

    pub(super) fn row_act(&self, act: &str, page: &str) {
        let Some(at) = self.state.borrow().history.now.pages.iter().position(|p| p.id == page) else { return };
        let at = at as isize;
        self.change(None, |e| match act {
            "turn-left" | "turn-right" => {
                if let Some(p) = e.page_mut(page) {
                    p.turn = turned(p.turn, if act == "turn-left" { -90 } else { 90 });
                }
            }
            "delete-page" if e.pages.len() > 1 => e.pages.retain(|p| p.id != page),
            "move-up" => e.move_page(page, at - 1),
            "move-down" => e.move_page(page, at + 1),
            _ => {}
        });
        self.render();
    }

    pub(super) fn clear_list(&self) {
        let rows = std::mem::take(&mut self.state.borrow_mut().rows);
        for (_, mut row) in rows {
            row.surface.stop();
            self.unobserve(&row.item);
            row.item.remove();
        }
    }

    fn make_row(&self, id: &str) -> Option<Element> {
        let item = stamp(&self.tool, "row")?;
        set_attr(&item, "data-page", Some(id));
        let host = part(&item, "host")?;
        let row = Row { item: item.clone(), host, surface: Surface::default(), content: String::new(), at: 0 };
        self.state.borrow_mut().rows.insert(id.to_owned(), row);
        self.observe(&item, &["t", id].concat());
        Some(item)
    }

    pub(super) fn render_list(&self) {
        let Some(list) = self.tool.get::<Element>("[data-p=list]") else { return };
        let edits = self.state.borrow().history.now.clone();
        let gone: Vec<String> =
            self.state.borrow().rows.keys().filter(|id| edits.page(id).is_none()).cloned().collect();
        for id in gone {
            let row = self.state.borrow_mut().rows.remove(&id);
            if let Some(mut row) = row {
                row.surface.stop();
                self.unobserve(&row.item);
                row.item.remove();
                self.state.borrow_mut().desk.near.remove(&["t", &id].concat());
            }
        }
        let mut order = Vec::new();
        for page in &edits.pages {
            let held = self.state.borrow().rows.get(&page.id).map(|r| r.item.clone());
            let Some(item) = held.or_else(|| self.make_row(&page.id)) else { continue };
            order.push(item);
        }
        arrange(&list, &order);
        let count = edits.pages.len();
        for (i, page) in edits.pages.iter().enumerate() {
            self.render_row(page, i, count);
        }
    }

    fn render_row(&self, page: &Page, index: usize, count: usize) {
        let held = self.state.borrow().rows.get(&page.id).map(|r| (r.item.clone(), r.host.clone(), r.at));
        let Some((item, host, shown_at)) = held else { return };
        let number = (index + 1).to_string();
        let values = [("number", number.as_str())];
        if let Some(input) = part(&item, "place").and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) {
            if shown_at != index + 1 {
                input.set_value(&number);
            }
            attr(&input, "max", &count.to_string());
            attr(&input, "aria-label", &self.tool.fill("place", &values));
        }
        let name = format!(" {}", self.tool.fill("page", &values));
        for (act, say, value, off) in [
            ("turn-left", "turn-left", &values[0].1, false),
            ("turn-right", "turn-right", &values[0].1, false),
            ("delete-page", "delete-page", &values[0].1, count == 1),
            ("move-up", "move-up", &name.as_str(), index == 0),
            ("move-down", "move-down", &name.as_str(), index + 1 == count),
        ] {
            let Some(button) = find::<Element>(&item, &["[data-act=", act, "]"].concat()) else { continue };
            let label = self.tool.fill(say, &[("number", value), ("name", value)]);
            attr(&button, "aria-label", &label);
            attr(&button, "title", &label);
            disable(&button, off);
        }
        let (size, turn) = self.size_of(page);
        let turn = turn % 360;
        let scale = THUMB / size.width.max(size.height);
        if let Some(sheet) = part(&item, "sheet") {
            let style = format!(
                "width:{}px;height:{}px;transform:rotate({turn}deg)",
                num(size.width * scale),
                num(size.height * scale)
            );
            attr(&sheet, "style", &style);
        }
        let near = self.is_near(&["t", &page.id].concat());
        let content: String = if near {
            self.visible(page).iter().map(|i| self.item_markup(i, &page.source)).collect()
        } else {
            String::new()
        };
        let (mut surface, old) = {
            let mut s = self.state.borrow_mut();
            let Some(row) = s.rows.get_mut(&page.id) else { return };
            row.at = index + 1;
            let old = std::mem::replace(&mut row.content, content.clone());
            (std::mem::take(&mut row.surface), old)
        };
        if let Some(svg) = part(&item, "surface") {
            attr(&svg, "viewBox", &format!("0 0 {} {}", num(size.width), num(size.height)));
            if old != content {
                svg.set_inner_html(&content);
            }
        }
        if let Some(next) = self.plan(&mut surface, page, scale, near, &host) {
            let held = self.clone();
            let id = page.id.clone();
            surface.timer = self.draw_later(next, host.clone(), move |done| {
                if let Some(row) = held.state.borrow_mut().rows.get_mut(&id) {
                    done.apply(&mut row.surface);
                }
            });
        }
        if let Some(row) = self.state.borrow_mut().rows.get_mut(&page.id) {
            row.surface = surface;
        }
    }
}
