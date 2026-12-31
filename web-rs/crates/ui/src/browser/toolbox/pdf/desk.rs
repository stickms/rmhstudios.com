//! The pages on the desk: each drawn while it is near the window, with what can be changed on it over it, its form
//! fields, and over a scan what reads it (`PageView.tsx`, `ItemView.tsx`, `ReadNotice.tsx`, `Fields.tsx`). An SVG's
//! own units are the page's points, so a zoom or a turn changes no numbers.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Duration;

use js_sys::{Array, Reflect};
use leptos::prelude::*;
use serde::Deserialize;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{
    Element, HtmlElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit, ResizeObserver,
};

use super::*;
use wasm_bindgen_futures::JsFuture;

/// A page's picture: what was asked of the engine, and what is there.
#[derive(Default)]
pub(super) struct Surface {
    /// The key and pixels last asked for.
    want: Option<(String, i64)>,
    /// The key it was drawn for, and what had been taken off it by then.
    pub(super) drawn: Option<(String, Vec<String>)>,
    pub(super) failed: bool,
    pub(super) timer: Option<TimeoutHandle>,
}

impl Surface {
    pub(super) fn stop(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }
    }
}

/// The parts of one page's element.
#[derive(Clone)]
pub(super) struct Sheet {
    pub(super) section: Element,
    pub(super) sheet: Element,
    pub(super) turned: Element,
    pub(super) blank: Element,
    pub(super) host: Element,
    pub(super) damaged: Element,
    pub(super) svg: Element,
    pub(super) content: Element,
    pub(super) marks: Element,
    pub(super) live: Element,
    pub(super) fields: Element,
    pub(super) notice: Element,
    pub(super) label: Element,
    pub(super) busy: Element,
}

pub(super) struct View {
    pub(super) at: Sheet,
    pub(super) surface: Surface,
    content: String,
    marked: String,
    fields: String,
    notice: String,
    /// The paper's colour round each letter area that is covered until the page is drawn without it.
    patches: HashMap<String, String>,
}

#[derive(Default)]
pub(super) struct Desk {
    pub(super) views: HashMap<String, View>,
    pub(super) near: HashMap<String, bool>,
    pub(super) width: f64,
    watcher: Option<IntersectionObserver>,
    /// The line that has the tab stop on each page.
    pub(super) focused: HashMap<String, usize>,
    /// The line being made into text.
    pub(super) busy: Option<(String, String)>,
}

pub(super) fn num(n: f64) -> String {
    format!("{}", (n * 1000.0).round() / 1000.0)
}

pub(super) fn points_of(corners: &[Point]) -> String {
    corners.iter().map(|p| format!("{},{}", num(p.x), num(p.y))).collect::<Vec<_>>().join(" ")
}

fn degrees(angle: f64) -> String {
    num(angle.to_degrees())
}

#[derive(Deserialize)]
struct Laid {
    family: String,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    width: f64,
    pieces: Vec<Piece>,
}

#[derive(Deserialize)]
struct Piece {
    by: String,
    text: String,
    x: f64,
    width: f64,
    letters: Vec<Letter>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Letter {
    font: String,
    drawn_by: String,
    advance: f64,
}

impl App {
    /// Hears which pages are near the window, and how wide the desk is.
    pub(super) fn watch(&self) {
        let held = self.clone();
        let near = Closure::<dyn FnMut(Array)>::new(move |entries: Array| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                let element = entry.target();
                let Some(key) = element.get_attribute("data-near") else { continue };
                held.state.borrow_mut().desk.near.insert(key, entry.is_intersecting());
            }
            held.render();
        })
        .into_js_value();
        let options = IntersectionObserverInit::new();
        options.set_root_margin("800px 0px");
        let watcher = IntersectionObserver::new_with_options(near.unchecked_ref(), &options).ok();
        self.state.borrow_mut().desk.watcher = watcher;

        let held = self.clone();
        let sized = Closure::<dyn FnMut(Array)>::new(move |entries: Array| {
            let rect = get(&entries.get(0), "contentRect");
            let width = get(&rect, "width").as_f64().unwrap_or_default().floor();
            if width > 0.0 && held.state.borrow().desk.width != width {
                held.state.borrow_mut().desk.width = width;
                held.render();
            }
        })
        .into_js_value();
        if let (Ok(observer), Some(desk)) =
            (ResizeObserver::new(sized.unchecked_ref()), self.tool.get::<Element>("[data-p=desk]"))
        {
            observer.observe(&desk);
        }
    }

    pub(super) fn observe(&self, element: &Element, key: &str) {
        set_attr(element, "data-near", Some(key));
        if let Some(watcher) = self.state.borrow().desk.watcher.as_ref() {
            watcher.observe(element);
        }
    }

    pub(super) fn unobserve(&self, element: &Element) {
        if let Some(watcher) = self.state.borrow().desk.watcher.as_ref() {
            watcher.unobserve(element);
        }
    }

    pub(super) fn is_near(&self, key: &str) -> bool {
        self.state.borrow().desk.near.get(key).copied().unwrap_or(false)
    }

    pub(super) fn clear_desk(&self) {
        let views = std::mem::take(&mut self.state.borrow_mut().desk.views);
        for (_, mut view) in views {
            view.surface.stop();
            self.unobserve(&view.at.section);
            view.at.section.remove();
        }
    }

    pub(super) fn render_desk(&self) {
        let Some(desk) = self.tool.get::<Element>("[data-p=desk]") else { return };
        let (pages, width) = {
            let s = self.state.borrow();
            (s.history.now.clone(), s.desk.width)
        };
        let gone: Vec<String> =
            self.state.borrow().desk.views.keys().filter(|id| pages.page(id).is_none()).cloned().collect();
        for id in gone {
            let view = self.state.borrow_mut().desk.views.remove(&id);
            if let Some(mut view) = view {
                view.surface.stop();
                self.unobserve(&view.at.section);
                view.at.section.remove();
                self.state.borrow_mut().desk.near.remove(&["p", &id].concat());
            }
        }
        if width <= 0.0 {
            return;
        }
        let mut order = Vec::new();
        for page in &pages.pages {
            let held = self.state.borrow().desk.views.get(&page.id).map(|v| v.at.section.clone());
            let section = match held {
                Some(section) => section,
                None => match self.make_view(&page.id) {
                    Some(section) => section,
                    None => continue,
                },
            };
            order.push(section);
        }
        arrange(&desk, &order);
        for (i, page) in pages.pages.iter().enumerate() {
            self.render_page(page, i + 1);
        }
    }

    fn make_view(&self, id: &str) -> Option<Element> {
        let section = stamp(&self.tool, "sheet")?;
        set_attr(&section, "data-page", Some(id));
        let get = |name: &str| part(&section, name);
        let group = |name: &str| find::<Element>(&section, &["[data-g=", name, "]"].concat());
        let at = Sheet {
            sheet: get("sheet")?,
            turned: get("turned")?,
            blank: get("blank")?,
            host: get("host")?,
            damaged: get("damaged")?,
            svg: get("surface")?,
            content: group("content")?,
            marks: group("marks")?,
            live: group("live")?,
            fields: get("fields")?,
            notice: get("notice")?,
            label: get("label")?,
            busy: get("busy")?,
            section: section.clone(),
        };
        let view = View {
            at,
            surface: Surface::default(),
            content: String::new(),
            marked: String::new(),
            fields: String::new(),
            notice: String::new(),
            patches: HashMap::new(),
        };
        self.state.borrow_mut().desk.views.insert(id.to_owned(), view);
        self.observe(&section, &["p", id].concat());
        Some(section)
    }

    /// CSS pixels for each point of a page.
    pub(super) fn scale_of(&self, page: &Page) -> f64 {
        let (size, turn) = self.size_of(page);
        let s = self.state.borrow();
        let across = if turn % 180 != 0 { size.height } else { size.width };
        ((s.desk.width - 2.0) / across) * (s.zoom / 100.0)
    }

    fn render_page(&self, page: &Page, number: usize) {
        let Some(at) = self.state.borrow().desk.views.get(&page.id).map(|v| v.at.clone()) else { return };
        let (size, turn) = self.size_of(page);
        let scale = self.scale_of(page);
        let near = self.is_near(&["p", &page.id].concat());
        let number = number.to_string();
        let label = self.tool.fill("page", &[("number", &number)]);
        text(&at.label, &label);
        attr(&at.section, "aria-label", &label);
        attr(&at.svg, "aria-label", &self.tool.fill("surface", &[("number", &number)]));

        let (width, height) = (size.width * scale, size.height * scale);
        let (across, down) = if turn % 180 != 0 { (height, width) } else { (width, height) };
        attr(&at.sheet, "style", &format!("width:{}px;height:{}px", num(across), num(down)));
        let turned =
            format!("width:{}px;height:{}px;transform:translate(-50%,-50%) rotate({turn}deg)", num(width), num(height));
        attr(&at.turned, "style", &turned);
        attr(&at.svg, "viewBox", &format!("0 0 {} {}", num(size.width), num(size.height)));

        let mode = self.state.borrow().mode;
        attr(&at.svg, "data-mode", mode.id());
        set_attr(&at.svg, "tabindex", (mode != Mode::Edit).then_some("0"));

        if near {
            self.load_facts(page);
        }
        self.draw_page(page, scale, near);
        self.render_overlay(page);
        self.render_live(&page.id);
        self.render_fields(page, scale, near);
        self.render_notice(page, near);
        let busy = self.state.borrow().desk.busy.as_ref().is_some_and(|b| b.0 == page.id);
        hide(&at.busy, !busy);
    }

    pub(super) fn facts_of(&self, page: &Page) -> Option<Rc<Facts>> {
        self.state.borrow().facts.get(&(page.source.clone(), page.index)).cloned().flatten()
    }

    pub(super) fn lines_of(&self, page: &Page) -> Vec<Line> {
        let Some(facts) = self.facts_of(page) else { return Vec::new() };
        let s = self.state.borrow();
        lines_for(&facts, s.read.get(&page.read_key()).map_or(&[][..], Vec::as_slice))
    }

    fn load_facts(&self, page: &Page) {
        let key = (page.source.clone(), page.index);
        {
            let mut state = self.state.borrow_mut();
            if state.facts.contains_key(&key) {
                return;
            }
            state.facts.insert(key.clone(), None);
        }
        let held = self.clone();
        spawn_local(async move {
            let answer = resolved(held.lib("facts", &[key.0.as_str().into(), (key.1 as u32).into()])).await;
            let Some(facts) = parsed::<Facts>(answer) else { return };
            if let Some(slot) = held.state.borrow_mut().facts.get_mut(&key) {
                *slot = Some(Rc::new(facts));
            }
            held.render();
        });
    }

    fn draw_page(&self, page: &Page, scale: f64, near: bool) {
        let Some(at) = self.state.borrow().desk.views.get(&page.id).map(|v| v.at.clone()) else { return };
        let mut surface = {
            let mut state = self.state.borrow_mut();
            let Some(view) = state.desk.views.get_mut(&page.id) else { return };
            std::mem::take(&mut view.surface)
        };
        if let Some(next) = self.plan(&mut surface, page, scale, near, &at.host) {
            let held = self.clone();
            let (id, host) = (page.id.clone(), at.host.clone());
            surface.timer = self.draw_later(next, host, move |done| {
                let mut state = held.state.borrow_mut();
                let Some(view) = state.desk.views.get_mut(&id) else { return };
                if !done.apply(&mut view.surface) {
                    return;
                }
                drop(state);
                held.render();
            });
        }
        hide(&at.blank, surface.drawn.is_some() || surface.failed);
        hide(&at.damaged, !(surface.failed && surface.drawn.is_none()));
        if let Some(view) = self.state.borrow_mut().desk.views.get_mut(&page.id) {
            view.surface = surface;
        }
    }

    /// What should be drawn, if it is not what was last asked for.
    pub(super) fn plan(
        &self,
        surface: &mut Surface,
        page: &Page,
        scale: f64,
        near: bool,
        host: &Element,
    ) -> Option<Wanted> {
        if !near {
            if surface.want.take().is_some() {
                surface.stop();
                self.lib("clear", &[host.clone().into()]);
                surface.drawn = None;
                surface.failed = false;
            }
            return None;
        }
        let taking: Vec<Item> = self.visible(page).into_iter().filter(Item::takes_off).collect();
        let key = if taking.is_empty() {
            String::new()
        } else {
            let parts: Vec<String> = taking
                .iter()
                .map(|i| match i {
                    Item::Erase(e) => format!("{},{},{},{},{},{}", e.x, e.y, e.width, e.height, e.angle, e.black),
                    other => other.id().to_owned(),
                })
                .collect();
            parts.join(";")
        };
        let dpr = window().device_pixel_ratio().min(3.0);
        let pixels = (scale * dpr).min(4.0);
        let want = (key.clone(), (pixels * 1000.0) as i64);
        if surface.want.as_ref() == Some(&want) {
            return None;
        }
        surface.stop();
        surface.want = Some(want.clone());
        // Changes come in runs, as a box is dragged. The first drawing does not wait.
        let wait = if surface.drawn.is_some() && !key.is_empty() { 120 } else { 0 };
        let ids = taking.iter().map(|i| i.id().to_owned()).collect();
        Some(Wanted { want, page: json(page), taking: json(&taking), pixels, wait, ids })
    }

    pub(super) fn draw_later(
        &self,
        wanted: Wanted,
        host: Element,
        then: impl FnOnce(Drawn) + 'static,
    ) -> Option<TimeoutHandle> {
        let held = self.clone();
        let wait = Duration::from_millis(wanted.wait);
        set_timeout_with_handle(
            move || {
                spawn_local(async move {
                    let Wanted { want, page, taking, pixels, ids, .. } = wanted;
                    let args = [host.into(), page, taking, want.0.as_str().into(), pixels.into()];
                    let promise = held.lib("draw", &args).and_then(|p| p.dyn_into::<js_sys::Promise>().ok());
                    let ok = match promise {
                        Some(promise) => JsFuture::from(promise).await.map(|v| v.as_bool() == Some(true)),
                        None => Ok(false),
                    };
                    match ok {
                        Ok(false) => {}
                        Ok(true) => then(Drawn { want, ids: Some(ids) }),
                        Err(_) => then(Drawn { want, ids: None }),
                    }
                });
            },
            wait,
        )
        .ok()
    }

    /// The markup of one thing put on a page.
    pub(super) fn item_markup(&self, item: &Item, source: &str) -> String {
        match item {
            Item::Text(t) => self.text_markup(t, source),
            Item::Ink(ink) => self.ink_markup(ink),
            Item::Picture(p) => {
                let url = self.lib("pictureUrl", &[p.source.as_str().into()]).and_then(|u| u.as_string());
                let url = esc(&url.unwrap_or_default());
                format!(
                    r#"<image href="{url}" preserveAspectRatio="none" x="{}" y="{}" width="{}" height="{}" transform="rotate({} {} {})"></image>"#,
                    num(p.x),
                    num(p.y),
                    num(p.width),
                    num(p.height),
                    degrees(p.angle),
                    num(p.x + p.width / 2.0),
                    num(p.y + p.height / 2.0)
                )
            }
            Item::Erase(e) if e.black => format!(
                r##"<rect fill="#000000" x="{}" y="{}" width="{}" height="{}" transform="rotate({} {} {})"></rect>"##,
                num(e.x),
                num(e.y),
                num(e.width),
                num(e.height),
                degrees(e.angle),
                num(e.x + e.width / 2.0),
                num(e.y + e.height / 2.0)
            ),
            Item::Erase(_) => String::new(),
        }
    }

    pub(super) fn ink_markup(&self, ink: &Ink) -> String {
        let square = ink.shape == Shape::Box;
        let d = self.lib("path", &[json(&ink.strokes), square.into()]).and_then(|d| d.as_string());
        let marker = if ink.shape == Shape::Marker { r#" style="mix-blend-mode:multiply""# } else { "" };
        let (cap, join) = if square { ("butt", "miter") } else { ("round", "round") };
        format!(
            r#"<path d="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="{cap}" stroke-linejoin="{join}"{marker}></path>"#,
            esc(&d.unwrap_or_default()),
            esc(&ink.color),
            num(ink.width)
        )
    }

    fn text_markup(&self, t: &Text, source: &str) -> String {
        let face = format!("{}{}{}", t.family.id(), t.bold, t.italic);
        if self.state.borrow_mut().faces.insert(face) {
            let held = self.clone();
            let args = [t.family.id().into(), t.bold.into(), t.italic.into()];
            spawn_local(async move {
                resolved(held.lib("face", &args)).await;
                held.render();
            });
        }
        let item = json(&Item::Text(t.clone()));
        let Some(laid) = parsed::<Laid>(self.lib("lay", &[item, source.into()])) else { return String::new() };
        let size = t.size;
        let style = format!(
            "font-family:{};font-weight:{};font-style:{};white-space:pre",
            laid.family,
            if t.bold { 700 } else { 400 },
            if t.italic { "italic" } else { "normal" }
        );
        let style = esc(&style);
        let font_size = num(size);
        let mut out = format!(
            r#"<g transform="translate({} {}) rotate({})" fill="{}">"#,
            num(t.x),
            num(t.y),
            degrees(t.angle),
            esc(&t.color)
        );
        for (row, line) in laid.rows.iter().enumerate() {
            let dx = if t.rtl { -line.width * size * t.stretch } else { 0.0 };
            let _ = write!(
                out,
                r#"<g transform="translate({} {}) scale({} 1)">"#,
                num(dx),
                num(row as f64 * LEADING * size),
                num(t.stretch)
            );
            for piece in &line.pieces {
                match piece.by.as_str() {
                    "browser" => {
                        let x = if t.rtl { piece.x + piece.width } else { piece.x };
                        let _ = write!(
                            out,
                            r#"<text x="{}" font-size="{font_size}" direction="{}" style="{style};letter-spacing:{}px">{}</text>"#,
                            num(x * size),
                            if t.rtl { "rtl" } else { "ltr" },
                            num(t.tracking * size),
                            esc(&piece.text)
                        );
                    }
                    "own" => {
                        let mut x = piece.x;
                        for letter in &piece.letters {
                            let own = esc(&format!("font-family:\"{}\";white-space:pre", letter.font));
                            let _ = write!(
                                out,
                                r#"<text x="{}" font-size="{font_size}" style="{own}">{}</text>"#,
                                num(x * size),
                                esc(&letter.drawn_by)
                            );
                            x += letter.advance + t.tracking;
                        }
                    }
                    _ => {
                        let _ = write!(
                            out,
                            r#"<text x="{}" font-size="{font_size}" textLength="{}" style="{style}">{}</text>"#,
                            num(piece.x * size),
                            num(piece.width * size),
                            esc(&piece.text)
                        );
                    }
                }
            }
            out.push_str("</g>");
        }
        out + "</g>"
    }

    fn name_of(&self, item: &Item) -> String {
        match item {
            Item::Text(t) => self.tool.fill("item-text", &[("text", &t.text)]),
            Item::Picture(_) => self.tool.say("item-picture"),
            Item::Ink(_) => self.tool.say("item-ink"),
            Item::Erase(_) => self.tool.say("item-erase"),
        }
    }

    /// What is on the page over its drawing: the patches and items, and the marks that are pressed and focused.
    pub(super) fn render_overlay(&self, page: &Page) {
        let Some((at, drawn)) =
            self.state.borrow().desk.views.get(&page.id).map(|v| (v.at.clone(), v.surface.drawn.clone()))
        else {
            return;
        };
        let near = self.is_near(&["p", &page.id].concat());
        let selected = self.selected().filter(|s| s.0.id == page.id).map(|s| s.1);
        let items = self.visible(page);
        let lines = self.lines_of(page);
        let (size, _) = self.size_of(page);
        let scale = self.scale_of(page);
        let mode = self.state.borrow().mode;
        let there: Vec<&Item> = self.there(page);
        let width = self.width_of(&page.source);

        let mut content = String::new();
        // What is taken off the page is covered until the page has been drawn without it.
        let waiting = drawn
            .as_ref()
            .is_none_or(|d| !items.iter().filter(|i| i.takes_off()).all(|i| d.1.iter().any(|id| id == i.id())));
        if waiting {
            for item in &items {
                if drawn.as_ref().is_some_and(|d| d.1.iter().any(|id| id == item.id())) {
                    continue;
                }
                match item {
                    Item::Text(t) if t.replaces.is_some() => {
                        let mut areas = t.replaces.as_ref().map(|r| r.areas.clone()).unwrap_or_default();
                        if areas.is_empty() {
                            areas = lines
                                .iter()
                                .filter(|l| Some(&l.key) == t.line.as_ref())
                                .map(|l| l.corners.clone())
                                .collect();
                        }
                        for (i, corners) in areas.iter().enumerate() {
                            let paper = self.patch(&page.id, &format!("{}:{i}", t.id), &at.host, corners, size);
                            let _ = write!(
                                content,
                                r#"<polygon points="{}" fill="{}"></polygon>"#,
                                points_of(corners),
                                esc(&paper)
                            );
                        }
                    }
                    Item::Erase(e) => {
                        let corners = outline_of(item, &width);
                        let _ = write!(
                            content,
                            r#"<polygon points="{}" fill="{}"></polygon>"#,
                            points_of(&corners),
                            esc(&e.paper)
                        );
                    }
                    _ => {}
                }
            }
        }
        if near {
            for item in &there {
                content.push_str(&self.item_markup(item, &page.source));
            }
        }

        let mut marks = String::new();
        if near && mode == Mode::Edit {
            let free = self.free(page, &lines);
            let focused = self.state.borrow().desk.focused.get(&page.id).copied().unwrap_or(0);
            let focused = focused.min(free.len().saturating_sub(1));
            for (i, line) in free.iter().enumerate() {
                let label = esc(&self.tool.fill("change-line", &[("text", &line.text)]));
                let _ = write!(
                    marks,
                    r#"<g data-line="{i}" data-key="{}" role="button" tabindex="{}" aria-label="{label}" class="pf-mark"><polygon points="{}" fill="none"></polygon></g>"#,
                    line.key,
                    if i == focused { 0 } else { -1 },
                    points_of(&line.corners)
                );
            }
        }
        for item in &there {
            let pressed = selected.as_ref().is_some_and(|s| s.id() == item.id());
            let _ = write!(
                marks,
                r#"<g role="button" tabindex="0" data-item="{0}" data-key="{0}" aria-pressed="{pressed}" aria-label="{1}" class="pf-mark"><polygon points="{2}" fill="none"></polygon></g>"#,
                item.id(),
                esc(&self.name_of(item)),
                points_of(&outline_of(item, &width))
            );
        }
        if let Some(selected) = selected.filter(|_| mode == Mode::Edit) {
            marks.push_str(&frame(&outline_of(&selected, &width), scale));
        }

        let (new_content, new_marks) = {
            let mut state = self.state.borrow_mut();
            let Some(view) = state.desk.views.get_mut(&page.id) else { return };
            let new_content = view.content != content;
            let new_marks = view.marked != marks;
            view.content.clone_from(&content);
            view.marked.clone_from(&marks);
            (new_content, new_marks)
        };
        if new_content {
            at.content.set_inner_html(&content);
        }
        if new_marks {
            let focused = document()
                .active_element()
                .filter(|a| at.marks.contains(Some(a)))
                .and_then(|a| a.get_attribute("data-key"));
            at.marks.set_inner_html(&marks);
            if let Some(key) = focused {
                self.focus_mark(&at.marks, &format!("[data-key='{key}']"));
            }
        }
    }

    pub(super) fn focus_mark(&self, within: &Element, selector: &str) {
        if let Some(mark) = find::<Element>(within, selector) {
            call(&mark, "focus", &[]);
        }
    }

    /// The items that are drawn and can be pressed.
    pub(super) fn there<'a>(&self, page: &'a Page) -> Vec<&'a Item> {
        let s = self.state.borrow();
        let selected = s.selection.as_ref().map(|s| s.1.as_str());
        page.items
            .iter()
            .filter(|i| {
                s.fresh.get(i.id()) != Some(*i)
                    && !i.text().is_some_and(|t| t.text.is_empty() && Some(t.id.as_str()) != selected)
            })
            .collect()
    }

    /// The lines that are still the page's own.
    pub(super) fn free(&self, page: &Page, lines: &[Line]) -> Vec<Line> {
        let s = self.state.borrow();
        let selected = s.selection.as_ref().map(|s| s.1.as_str());
        let taken: Vec<&str> = page
            .items
            .iter()
            .filter_map(Item::text)
            .filter(|t| {
                let same = s.fresh.get(&t.id).and_then(Item::text) == Some(t);
                !same || Some(t.id.as_str()) == selected
            })
            .filter_map(|t| t.line.as_deref())
            .collect();
        lines.iter().filter(|l| !taken.contains(&l.key.as_str())).cloned().collect()
    }

    fn patch(&self, page: &str, key: &str, host: &Element, corners: &[Point], size: Size) -> String {
        if let Some(color) = self.state.borrow().desk.views.get(page).and_then(|v| v.patches.get(key).cloned()) {
            return color;
        }
        let color = self.paper_of(host, corners, size);
        if let Some(view) = self.state.borrow_mut().desk.views.get_mut(page) {
            view.patches.insert(key.to_owned(), color.clone());
        }
        color
    }

    /// The colour of the page's paper around a shape, from what is on the screen.
    pub(super) fn paper_of(&self, host: &Element, corners: &[Point], size: Size) -> String {
        self.lib("paper", &[host.clone().into(), json(corners), size.width.into()])
            .and_then(|c| c.as_string())
            .unwrap_or_else(|| "#ffffff".to_owned())
    }

    /// What follows the pointer: the line under it, and what is being drawn or erased.
    pub(super) fn render_live(&self, id: &str) {
        let Some(live) = self.state.borrow().desk.views.get(id).map(|v| v.at.live.clone()) else { return };
        let Some(page) = self.page(id) else { return };
        let stroke = 1.5 / self.scale_of(&page);
        let (hover, draft, mode, drawing, black) = {
            let s = self.state.borrow();
            let hover = s.touch.hover.clone().filter(|h| h.0 == id);
            let draft = s.touch.draft(id);
            (hover, draft, s.mode, s.drawing.clone().unwrap_or_else(|| pen(Shape::Pen)), s.black)
        };
        let mut out = String::new();
        if let Some((_, _, corners)) = hover {
            let _ = write!(
                out,
                r#"<polygon points="{}" fill="var(--pdf-select)" fill-opacity="0.14" stroke="var(--pdf-select)" stroke-width="{}"></polygon>"#,
                points_of(&corners),
                num(stroke / 1.5)
            );
        }
        match draft {
            Some(points) if mode == Mode::Draw => {
                let (shape, color, width) = drawing;
                out.push_str(&self.ink_markup(&Ink { id: String::new(), shape, strokes: vec![points], color, width }));
            }
            Some(points) if mode == Mode::Erase && points.len() > 1 => {
                let r = between(points[0], points[1]);
                let (fill, opacity) = if black { ("#000000", "0.6") } else { ("var(--pdf-select)", "0.14") };
                let _ = write!(
                    out,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{fill}" fill-opacity="{opacity}" stroke="var(--pdf-select)" stroke-width="{}"></rect>"#,
                    num(r.x),
                    num(r.y),
                    num(r.width),
                    num(r.height),
                    num(stroke)
                );
            }
            _ => {}
        }
        live.set_inner_html(&out);
    }

    fn render_fields(&self, page: &Page, scale: f64, near: bool) {
        let Some(holder) = self.state.borrow().desk.views.get(&page.id).map(|v| v.at.fields.clone()) else { return };
        let facts = self.facts_of(page);
        let first = self.state.borrow().file.as_ref().is_some_and(|f| f.id == page.source);
        let edit = self.state.borrow().mode == Mode::Edit;
        let fields = facts.as_ref().filter(|_| near && first && edit).map_or(&[][..], |f| &f.fields[..]);
        let mut html = String::new();
        for f in fields {
            let label = f
                .name
                .rsplit('.')
                .next()
                .filter(|n| !n.is_empty())
                .map_or_else(|| self.tool.say("field"), str::to_owned);
            let label = esc(&label);
            let (left, top) = (f.rect.x * scale, f.rect.y * scale);
            let (width, height) = (f.rect.width * scale, f.rect.height * scale);
            let at = format!("left:{}px;top:{}px;width:{}px;height:{}px", num(left), num(top), num(width), num(height));
            let font = (12.0 * scale).min(height * 0.7).max(6.0);
            let written = format!("{at};padding:0 {}px;font-size:{}px", num(2.0 * scale), num(font));
            let name = esc(&f.name);
            let _ = match f.kind.as_str() {
                "check" => write!(
                    html,
                    r#"<input type="checkbox" class="pf-field" data-name="{name}" aria-label="{label}" style="{at}">"#
                ),
                "radio" => write!(
                    html,
                    r#"<input type="radio" class="pf-field" name="pf-field-{name}" value="{0}" data-name="{name}" aria-label="{label} {0}" style="{at}">"#,
                    esc(&f.option)
                ),
                "choice" => {
                    let mut options = String::new();
                    if !f.options.iter().any(|o| o.value.is_empty()) {
                        let _ = write!(options, r#"<option value="">{}</option>"#, esc(&self.tool.say("field-none")));
                    }
                    for o in &f.options {
                        let _ = write!(options, r#"<option value="{}">{}</option>"#, esc(&o.value), esc(&o.label));
                    }
                    write!(
                        html,
                        r#"<select class="pf-field" data-name="{name}" aria-label="{label}" style="{written}">{options}</select>"#
                    )
                }
                "area" => write!(
                    html,
                    r#"<textarea class="pf-field" data-name="{name}" aria-label="{label}" dir="auto" style="{at};padding:{}px;font-size:{}px;line-height:1.2"></textarea>"#,
                    num(2.0 * scale),
                    num((11.0 * scale).min(16.0))
                ),
                _ => {
                    let most = f.max_length.map_or(String::new(), |m| format!(r#" maxlength="{m}""#));
                    write!(
                        html,
                        r#"<input type="text" class="pf-field" data-name="{name}" aria-label="{label}" dir="auto"{most} style="{written}">"#
                    )
                }
            };
        }
        let changed = {
            let mut state = self.state.borrow_mut();
            let Some(view) = state.desk.views.get_mut(&page.id) else { return };
            let changed = view.fields != html;
            view.fields.clone_from(&html);
            changed
        };
        if changed {
            holder.set_inner_html(&html);
        }
        let values = self.state.borrow().history.now.clone();
        for element in all::<Element>(&holder, "[data-name]") {
            let name = element.get_attribute("data-name").unwrap_or_default();
            let Some(field) = fields.iter().find(|f| f.name == name) else { continue };
            let value = values.fields.get(&name).unwrap_or(&field.value);
            let written = match value {
                Value::Text(t) => t.as_str(),
                _ => "",
            };
            let kind = element.get_attribute("type").unwrap_or_default();
            if kind == "checkbox" || kind == "radio" {
                let on = if kind == "checkbox" {
                    *value == Value::Flag(true)
                } else {
                    element.get_attribute("value").as_deref() == Some(written)
                };
                let _ = Reflect::set(&element, &"checked".into(), &on.into());
            } else if get(&element, "value").as_string().as_deref() != Some(written) {
                let _ = Reflect::set(&element, &"value".into(), &written.into());
            }
        }
    }

    fn render_notice(&self, page: &Page, near: bool) {
        let Some(holder) = self.state.borrow().desk.views.get(&page.id).map(|v| v.at.notice.clone()) else { return };
        let facts = self.facts_of(page);
        let key = page.read_key();
        let (state, read, idle, any_read) = {
            let s = self.state.borrow();
            (s.reading.get(&key).cloned(), s.read.get(&key).map(Vec::len), s.reading.is_empty(), !s.read.is_empty())
        };
        let needed = facts.as_ref().is_some_and(|f| f.scan && f.lines.is_empty()) && read.is_none();
        if needed && near && idle && any_read {
            let held = self.clone();
            let id = page.id.clone();
            set_timeout(move || held.read_words(&id), Duration::ZERO);
        }
        let failed = match &state {
            Some(Reading::Failed(reason)) => Some(self.tool.say(&["ocr-", reason].concat())),
            _ => None,
        };
        let failed = failed.map(|w| if w.is_empty() { self.tool.say("ocr-unreadable") } else { w });
        let kind = match &facts {
            None => "",
            Some(_) if matches!(state, Some(Reading::Stage(..))) => "reading",
            Some(_) if read == Some(0) => "none",
            Some(_) if needed => "scan",
            Some(f) if f.pictures && !f.scan && read.is_none() => "pictures",
            Some(_) => "",
        };
        let changed = {
            let mut s = self.state.borrow_mut();
            let Some(view) = s.desk.views.get_mut(&page.id) else { return };
            let changed = view.notice != kind;
            kind.clone_into(&mut view.notice);
            changed
        };
        if changed {
            holder.set_inner_html("");
            if let Some(element) = (!kind.is_empty()).then(|| stamp(&self.tool, kind)).flatten() {
                let _ = holder.append_child(&element);
                if let Some(pick) = find::<HtmlElement>(&element, "[data-f=language]") {
                    set_attr(&pick, "id", None);
                    self.wire_list(pick);
                }
            }
        }
        if let Some(error) = part(&holder, "error") {
            text(&error, failed.as_deref().unwrap_or_default());
            hide(&error, failed.is_none());
        }
        if let Some(button) = find::<Element>(&holder, "[data-act=read]") {
            disable(&button, !idle && (kind == "pictures" || state.is_none()));
        }
        if let Some(pick) = find::<Element>(&holder, "[data-f=language]") {
            let code = self.language();
            attr(&pick, "data-value", &code);
            let name = ocr::LANGUAGES.iter().find(|l| l.0 == code).map(|l| l.1);
            if let (Some(shown), Some(name)) = (pick.first_element_child(), name) {
                text(&shown, name);
            }
        }
        if let Some(Reading::Stage(downloaded, progress)) = state {
            let doing = match downloaded {
                Some(bytes) => {
                    let size = crate::calc::tool::pictures::sizes::format_bytes(bytes);
                    self.tool.fill("downloading", &[("size", &size)])
                }
                None => self.tool.say("reading"),
            };
            if let Some(words) = part(&holder, "doing") {
                text(&words, &doing);
            }
            if let Some(bar) = part(&holder, "bar") {
                attr(&bar, "aria-label", &doing);
                set_attr(&bar, "value", progress.map(num).as_deref());
            }
        }
    }
}

/// What to draw, and when.
pub(super) struct Wanted {
    want: (String, i64),
    page: JsValue,
    taking: JsValue,
    pixels: f64,
    wait: u64,
    ids: Vec<String>,
}

/// How a drawing ended: with what was taken off, or not at all.
pub(super) struct Drawn {
    want: (String, i64),
    ids: Option<Vec<String>>,
}

impl Drawn {
    /// Puts it on `surface`, unless something newer was asked for.
    pub(super) fn apply(self, surface: &mut Surface) -> bool {
        if surface.want.as_ref() != Some(&self.want) {
            return false;
        }
        match self.ids {
            Some(ids) => {
                surface.drawn = Some((self.want.0, ids));
                surface.failed = false;
            }
            None => surface.failed = true,
        }
        true
    }
}

/// The box around what is selected, and the corner that resizes it. Both can be dragged, so neither scrolls the page.
fn frame(tight: &[Point], scale: f64) -> String {
    let corners = widened(tight, 3.0 / scale);
    let (all, far) = (points_of(&corners), corners[2]);
    let (x, y) = (num(far.x), num(far.y));
    format!(
        r##"<polygon points="{all}" fill="transparent" stroke="#ffffff" stroke-width="{}" class="pf-move"></polygon><polygon points="{all}" fill="none" stroke="var(--pdf-select)" stroke-width="{}" class="pf-pass"></polygon><circle cx="{x}" cy="{y}" r="{}" fill="transparent" class="pf-resize"></circle><circle cx="{x}" cy="{y}" r="{}" fill="#ffffff" stroke="var(--pdf-select)" stroke-width="{}" class="pf-pass"></circle>"##,
        num(4.0 / scale),
        num(2.0 / scale),
        num(18.0 / scale),
        num(6.0 / scale),
        num(2.0 / scale)
    )
}
