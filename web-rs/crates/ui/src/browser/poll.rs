//! What works on /when/:id: the grid drawn where the reader is, painting it, the group's view and the lock-in.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_timeout;
use leptos::task::spawn_local;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, PointerEvent};

use super::dom::{self, all, find, set_attr};
use super::time::{self, HOUR, MINUTE, ask, attr, busy, pressed, written};
use super::{document, lazy, listen};
use crate::calc::html::esc;
use crate::calc::poll::{self, Grid, Params, Poll, Say, State};
use crate::calc::time as days;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

/// The minutes `tz`'s clocks read at an instant, counted from 1970 as if they were UTC's.
fn wall(at: i64, tz: &str) -> i64 {
    let said = written(
        at as f64 * 60_000.0,
        "en-US",
        &[
            ("year", "numeric"),
            ("month", "2-digit"),
            ("day", "2-digit"),
            ("hour", "2-digit"),
            MINUTE,
            ("hourCycle", "h23"),
            ("timeZone", tz),
        ],
    );
    let n: Vec<i64> = said.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect();
    let [month, day, year, hour, minute] = n[..] else { return at };
    let key = [year.to_string(), days::two(month), days::two(day)].join("-");
    days::day_of(&key).map_or(at, |d| d * 1440 + hour % 24 * 60 + minute)
}

/// Every slot's instant: the poll's hours on its own clock.
fn instants(p: &Params) -> Vec<i64> {
    let Some(own) = poll::own_grid(p) else { return Vec::new() };
    let mut out: Vec<i64> = own
        .starts
        .iter()
        .map(|&read| {
            // The offset at the answer, which the first guess may miss by a clock change.
            let guess = read - (wall(read, &p.tz) - read);
            read - (wall(guess, &p.tz) - guess)
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The slots as days and times where the reader is (`layoutGrid`).
fn grid_at(starts: Vec<i64>, zone: &str) -> Grid {
    let walls: Vec<i64> = starts.iter().map(|&at| wall(at, zone)).collect();
    let mut day_keys: Vec<i64> = walls.iter().map(|w| w.div_euclid(1440)).collect();
    day_keys.dedup();
    let mut rows: Vec<i64> = walls.iter().map(|w| w.rem_euclid(1440)).collect();
    rows.sort_unstable();
    rows.dedup();
    let mut cells = vec![None; day_keys.len() * rows.len()];
    let mut first = vec![None; day_keys.len()];
    for (i, w) in walls.iter().enumerate() {
        let d = day_keys.iter().position(|k| *k == w.div_euclid(1440)).unwrap_or(0);
        let r = rows.iter().position(|m| *m == w.rem_euclid(1440)).unwrap_or(0);
        cells[r * day_keys.len() + d] = Some(i);
        first[d].get_or_insert(starts[i]);
    }
    let days = first.into_iter().flatten().collect();
    Grid { starts, days, rows, cells }
}

struct Here {
    zone: String,
}

impl Here {
    fn say(&self, at: i64, options: &[(&str, &str)]) -> String {
        let mut options = options.to_vec();
        options.push(("timeZone", &self.zone));
        written(at as f64 * 60_000.0, "", &options)
    }
}

impl Say for Here {
    fn day(&self, at: i64) -> (String, String) {
        (self.say(at, &[("weekday", "short")]), self.say(at, &[("month", "short"), ("day", "numeric")]))
    }
    fn weekday(&self, at: i64) -> String {
        self.say(at, &[("weekday", "long")])
    }
    fn row(&self, minute: i64) -> String {
        written((minute * 60_000) as f64, "", &[HOUR, MINUTE, ("timeZone", "UTC")])
    }
    fn slot(&self, at: i64) -> String {
        self.say(at, &[("weekday", "long"), ("month", "long"), ("day", "numeric"), HOUR, MINUTE])
    }
    fn instants(&self) -> bool {
        true
    }
    fn times(&self, from: i64, to: i64) -> String {
        [self.say(from, &[HOUR, MINUTE]), self.say(to, &[HOUR, MINUTE, ("timeZoneName", "short")])].join(" – ")
    }
    fn range(&self, from: i64, to: i64) -> String {
        let day = self.say(from, &[("weekday", "long"), ("month", "long"), ("day", "numeric")]);
        [day.as_str(), ", ", &self.times(from, to)].concat()
    }
}

#[derive(Clone, Copy)]
struct Stroke {
    value: u8,
    /// A finger that has not moved yet paints where it lifts.
    tap: bool,
    at: usize,
    x: i32,
    y: i32,
}

struct Page {
    root: Element,
    holder: Element,
    poll: Poll,
    grid: Grid,
    here: Here,
    state: State,
    brush: u8,
    drag: bool,
    stroke: Option<Stroke>,
    /// The value the keyboard carries with Shift.
    carried: u8,
    /// Which save is the latest.
    edit: u32,
}

type Held = Rc<RefCell<Page>>;

impl Page {
    /// Everything the answers decide, drawn again; the grid too unless a stroke is on it.
    fn redraw(&self, with_grid: bool) {
        let (poll, grid, state, say) = (&self.poll, &self.grid, &self.state, &self.here as &dyn Say);
        let ranked = poll::rank(poll, grid, state);
        let set = |name: &str, html: &str| {
            if let Some(holder) = find::<Element>(&self.root, name) {
                holder.set_inner_html(html);
            }
        };
        set("[data-hero]", &poll::hero(poll, grid, &ranked, state, say));
        set("[data-shortlist]", &poll::shortlist(poll, grid, &ranked, state, say));
        let (count, people) = poll::people(poll, state);
        set("[data-people]", &people);
        set("[data-count]", &count.to_string());
        let chosen = poll::chosen(poll, grid, state, say);
        if let Some(section) = find::<Element>(&self.root, "[data-slot-people]") {
            set_attr(&section, "hidden", chosen.is_empty().then_some(""));
            section.set_inner_html(&chosen);
        }
        if !with_grid {
            return;
        }
        let at = document()
            .active_element()
            .filter(|at| self.holder.contains(Some(at)))
            .and_then(|at| at.get_attribute("data-i"));
        let scroll = find::<Element>(&self.holder, "[data-grid]").map(|g| (g.scroll_left(), g.scroll_top()));
        self.holder.set_inner_html(&poll::grid_html(poll, grid, &ranked, state, say));
        if let (Some(grid), Some((x, y))) = (find::<Element>(&self.holder, "[data-grid]"), scroll) {
            grid.set_scroll_left(x);
            grid.set_scroll_top(y);
        }
        self.touch();
        if let Some(cell) = at.and_then(|i| self.cell(i.parse().ok()?)) {
            self.rove(&cell);
            dom::focus(&cell);
        }
    }

    fn cell(&self, at: usize) -> Option<Element> {
        find(&self.holder, &["[data-i='", &at.to_string(), "']"].concat())
    }

    fn rove(&self, cell: &Element) {
        for other in all::<Element>(&self.holder, "[data-i][tabindex='0']") {
            set_attr(&other, "tabindex", Some("-1"));
        }
        set_attr(cell, "tabindex", Some("0"));
    }

    fn touch(&self) {
        if let Some(grid) = find::<Element>(&self.holder, "[data-grid]") {
            dom::set_style(&grid, "touch-action", (self.drag && !self.state.group).then_some("none"));
        }
    }

    fn open(&self) -> bool {
        !self.state.group && self.poll.locked_start_min.is_none()
    }

    fn paint(&mut self, at: usize, value: u8) -> bool {
        let Some(held) = self.state.mine.get_mut(at) else { return false };
        if *held == b'0' + value {
            return false;
        }
        *held = b'0' + value;
        if let Some(cell) = self.cell(at) {
            set_attr(&cell, "data-a", Some(&value.to_string()));
            if let Some(word) = find::<Element>(&cell, ".sr-only") {
                word.set_text_content(Some(poll::answer_words()[usize::from(value.min(2))]));
            }
        }
        true
    }

    /// What painting a slot would set it to: the brush, or nothing where the brush already is.
    fn toggled(&mut self, at: usize) -> u8 {
        let value = if self.state.mine.get(at) == Some(&(b'0' + self.brush)) { 0 } else { self.brush };
        self.carried = if value == 0 { self.brush } else { value };
        value
    }

    fn saying(&self, which: &str) {
        if let Some(line) = find::<Element>(&self.root, "[data-saving]") {
            let words = attr(&line, which);
            line.set_text_content(Some(&words));
        }
    }
}

/// Saves the answers once the painting has paused.
fn commit(page: &Held) {
    let (edit, path, answers, failed) = {
        let mut p = page.borrow_mut();
        p.edit += 1;
        p.saying("data-busy-label");
        p.redraw(false);
        let path = ["/api/when/", &String::from(js_sys::encode_uri_component(&p.poll.id)), "/respond"].concat();
        (p.edit, path, String::from_utf8_lossy(&p.state.mine).into_owned(), attr(&p.root, "data-saved-failed"))
    };
    let page = page.clone();
    set_timeout(
        move || {
            if page.borrow().edit != edit {
                return;
            }
            spawn_local(async move {
                let result = ask("PUT", &path, Some(json!({ "answers": answers }))).await;
                let p = page.borrow();
                match result {
                    Ok(_) => p.saying("data-done"),
                    Err(said) => {
                        p.saying("data-bad");
                        toast::error(said.unwrap_or(failed));
                    }
                }
            });
        },
        Duration::from_millis(700),
    );
}

fn cell_of(event: &Event) -> Option<(Element, usize)> {
    let cell = pressed(event, "[data-i]")?;
    let at = cell.get_attribute("data-i")?.parse().ok()?;
    Some((cell, at))
}

fn painting(page: &Held) {
    let holder = page.borrow().holder.clone();
    let held = page.clone();
    listen(&holder.clone(), "pointerdown", false, move |event| {
        let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
        let Some((_, at)) = cell_of(&event) else { return };
        let mut p = held.borrow_mut();
        if !p.open() || (pointer.pointer_type() == "mouse" && pointer.button() != 0) {
            return;
        }
        let value = p.toggled(at);
        let tap = pointer.pointer_type() == "touch" && !p.drag;
        p.stroke = Some(Stroke { value, tap, at, x: pointer.client_x(), y: pointer.client_y() });
        if !tap {
            let _ = p.holder.set_pointer_capture(pointer.pointer_id());
            p.paint(at, value);
        }
    });
    let held = page.clone();
    listen(&holder, "pointermove", false, move |event| {
        let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
        let mut p = held.borrow_mut();
        let Some(stroke) = p.stroke else { return };
        if stroke.tap {
            // A finger that moved was scrolling.
            if (pointer.client_x() - stroke.x).abs() + (pointer.client_y() - stroke.y).abs() > 10 {
                p.stroke = None;
            }
            return;
        }
        let under = document().element_from_point(pointer.client_x() as f32, pointer.client_y() as f32);
        let at = under
            .and_then(|e| e.closest("[data-i]").ok().flatten())
            .and_then(|c| c.get_attribute("data-i")?.parse().ok());
        if let Some(at) = at {
            p.paint(at, stroke.value);
        }
    });
    for (name, kept) in [("pointerup", true), ("pointercancel", false)] {
        let held = page.clone();
        listen(&holder, name, false, move |_| {
            let stroke = held.borrow_mut().stroke.take();
            let Some(stroke) = stroke else { return };
            if stroke.tap {
                if !kept {
                    return;
                }
                held.borrow_mut().paint(stroke.at, stroke.value);
            }
            commit(&held);
        });
    }
    let held = page.clone();
    listen(&holder, "focusin", false, move |event| {
        // Focus moved by the code itself arrives while the page is already held, and has roved.
        if let (Some((cell, _)), Ok(page)) = (cell_of(&event), held.try_borrow()) {
            page.rove(&cell);
        }
    });
    let held = page.clone();
    listen(&holder, "click", false, move |event| {
        let Some((_, at)) = cell_of(&event) else { return };
        let mut p = held.borrow_mut();
        if p.state.group {
            p.state.chosen = Some(at);
            p.redraw(false);
        }
    });
    let held = page.clone();
    listen(&holder, "keydown", false, move |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
        let Some((_, at)) = cell_of(&event) else { return };
        let shift = event.dyn_ref::<KeyboardEvent>().is_some_and(KeyboardEvent::shift_key);
        if key == " " || key == "Enter" {
            event.prevent_default();
            let painted = {
                let mut p = held.borrow_mut();
                if p.state.group {
                    p.state.chosen = Some(at);
                    p.redraw(false);
                    false
                } else if p.open() {
                    let value = p.toggled(at);
                    p.paint(at, value)
                } else {
                    false
                }
            };
            if painted {
                commit(&held);
            }
            return;
        }
        let painted = {
            let mut p = held.borrow_mut();
            let (w, h) = (p.grid.days.len() as i64, p.grid.rows.len() as i64);
            let Some(here) = p.grid.cells.iter().position(|c| *c == Some(at)).map(|i| i as i64) else { return };
            let (mut d, mut r) = (here % w, here / w);
            let step = match key.as_str() {
                "ArrowRight" => (1, 0),
                "ArrowLeft" => (-1, 0),
                "ArrowDown" => (0, 1),
                "ArrowUp" => (0, -1),
                "Home" | "End" => (0, 0),
                _ => return,
            };
            event.prevent_default();
            let taken = |d: i64, r: i64| p.grid.cells[(r * w + d) as usize];
            let target = if step == (0, 0) {
                let mut rows: Vec<i64> = (0..h).collect();
                if key == "End" {
                    rows.reverse();
                }
                rows.into_iter().find_map(|r| taken(d, r))
            } else {
                let mut found = None;
                // Blank cells are stepped over.
                loop {
                    d += step.0;
                    r += step.1;
                    if d < 0 || d >= w || r < 0 || r >= h {
                        break;
                    }
                    found = taken(d, r);
                    if found.is_some() {
                        break;
                    }
                }
                found
            };
            let Some(target) = target else { return };
            if let Some(cell) = p.cell(target) {
                p.rove(&cell);
                dom::focus(&cell);
            }
            let carried = p.carried;
            shift && p.open() && p.paint(target, carried)
        };
        if painted {
            commit(&held);
        }
    });
}

/// The arrows move along a pair of tabs.
fn arrows(event: &Event) {
    let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
    if key != "ArrowLeft" && key != "ArrowRight" {
        return;
    }
    let Some(tab) = pressed(event, "[role=tab]") else { return };
    let Some(other) = tab.next_element_sibling().or_else(|| tab.previous_element_sibling()) else { return };
    event.prevent_default();
    if let Some(other) = other.dyn_ref::<HtmlElement>() {
        other.click();
    }
    dom::focus(&other);
}

fn choose(tab: &Element) {
    let Some(list) = tab.parent_element() else { return };
    for other in all::<Element>(&list, "[role=tab]") {
        let on = other == *tab;
        set_attr(&other, "aria-selected", Some(if on { "true" } else { "false" }));
        set_attr(&other, "tabindex", Some(if on { "0" } else { "-1" }));
    }
}

fn lock_dialog(page: &Held, run: usize) {
    let p = page.borrow();
    let ranked = poll::rank(&p.poll, &p.grid, &p.state);
    let Some(found) = ranked.runs.get(run) else { return };
    let step = p.poll.params.slot_min;
    let first = p.grid.starts.get(found.from).copied().unwrap_or(0);
    let slots = found.to - found.from;
    let t = use_t("f-calendar");
    let word = |name: &str| esc(&attr(&p.root, name));
    let starts: String = (0..slots)
        .map(|i| {
            let at = first + i as i64 * step;
            let said = p.here.say(at, &[("weekday", "short"), HOUR, MINUTE]);
            ["<option value=\"", &i.to_string(), "\">", &esc(&said), "</option>"].concat()
        })
        .collect();
    let lengths = move |from: usize, chosen: usize| -> String {
        (1..=slots - from)
            .map(|n| {
                let minutes = n * step as usize;
                let said = t
                    .count("lock-minutes", "{{count}} minute", "{{count}} minutes", minutes)
                    .replace("{{count}}", &minutes.to_string());
                let on = if n == chosen { " selected" } else { "" };
                ["<option value=\"", &n.to_string(), "\"", on, ">", &esc(&said), "</option>"].concat()
            })
            .collect()
    };
    let hour = ((60 / step).max(1) as usize).min(slots);
    let html = [
        r#"<h2 data-dialog-title class="t-heading">"#,
        &word("data-lock-title"),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &word("data-lock-desc"),
        r#"</p><div class="grid gap-3"><label class="grid gap-1 text-sm">"#,
        &word("data-lock-start"),
        r#"<select class="mt-field" data-from>"#,
        &starts,
        r#"</select></label><label class="grid gap-1 text-sm">"#,
        &word("data-lock-length"),
        r#"<select class="mt-field" data-length>"#,
        &lengths(0, hour),
        r#"</select></label><p class="text-sm font-semibold" data-range><bdi>"#,
        &esc(&p.here.range(first, first + hour as i64 * step)),
        r#"</bdi></p></div><div class=""#,
        dialog::FOOTER,
        r#""><button type="button" data-slot="button" class=""#,
        Variant::Default.class(Size::Default),
        r#"" data-act="cancel">"#,
        &word("data-cancel"),
        r#"</button><button type="button" data-slot="button" class=""#,
        crate::ui::button::PRIMARY,
        r#"" data-act="confirm">"#,
        &word("data-lock-in"),
        "</button></div>",
    ]
    .concat();
    let id = p.poll.id.clone();
    let (done, failed) = (attr(&p.root, "data-lock-done"), attr(&p.root, "data-lock-failed"));
    let zone = p.here.zone.clone();
    drop(p);
    let look = Look::new(dialog::SM);
    spawn_local(async move {
        let Ok(Some(open)) = lazy::dialog(look, html, Box::new(|| {})).await else { return };
        let here = Here { zone };
        let pick = |within: &Element, name: &str| -> usize {
            find::<web_sys::HtmlSelectElement>(within, name).and_then(|s| s.value().parse().ok()).unwrap_or(0)
        };
        let _ = lazy::dialog_on(
            open.clone(),
            "change",
            Box::new(move |within, _| {
                let from = pick(within, "[data-from]").min(slots - 1);
                let length = pick(within, "[data-length]").clamp(1, slots - from);
                if let Some(select) = find::<Element>(within, "[data-length]") {
                    select.set_inner_html(&lengths(from, length));
                }
                let at = first + from as i64 * step;
                if let Some(line) = find::<Element>(within, "[data-range] bdi") {
                    line.set_text_content(Some(&here.range(at, at + length as i64 * step)));
                }
            }),
        )
        .await;
        let close = open.clone();
        let _ = lazy::dialog_on(
            open,
            "click",
            Box::new(move |within, event| {
                let Some(button) = pressed(&event, "[data-act]") else { return };
                if button.get_attribute("data-act").as_deref() == Some("cancel") {
                    shut(close.clone());
                    return;
                }
                if !busy(&button, true) {
                    return;
                }
                let from = first + pick(within, "[data-from]") as i64 * step;
                let to = from + pick(within, "[data-length]") as i64 * step;
                let path = ["/api/when/", &String::from(js_sys::encode_uri_component(&id)), "/lock"].concat();
                let (close, done, failed) = (close.clone(), done.clone(), failed.clone());
                spawn_local(async move {
                    match ask("POST", &path, Some(json!({ "startMin": from, "endMin": to }))).await {
                        Ok(_) => {
                            toast::success(done);
                            shut(close);
                            super::replaced();
                        }
                        Err(said) => {
                            toast::error(said.unwrap_or(failed));
                            busy(&button, false);
                        }
                    }
                });
            }),
        )
        .await;
    });
}

fn shut(open: crate::islands::dialog::Dialog) {
    spawn_local(async move {
        let _ = lazy::dialog_close(open).await;
    });
}

pub fn attach(body: Element) {
    let Some(root) = find::<Element>(&body, ".mt-poll") else { return };
    let Some(holder) = find::<Element>(&root, "[data-holder]") else { return };
    let text = find::<Element>(&root, "[data-json]").and_then(|s| s.text_content()).unwrap_or_default();
    let Ok(answer) = serde_json::from_str::<poll::Answer>(&text) else { return };
    let poll = answer.poll;
    let zone = time::zone();
    let grid = grid_at(instants(&poll.params), &zone);
    let mine = poll.viewer.answers.clone().filter(|a| a.len() == grid.starts.len());
    let state = State {
        me: attr(&root, "data-me"),
        me_name: attr(&root, "data-me-name"),
        me_image: attr(&root, "data-me-image"),
        mine: mine.map_or_else(|| vec![b'0'; grid.starts.len()], String::into_bytes),
        ..State::default()
    };
    for name in all::<Element>(&root, "[data-zone]") {
        name.set_text_content(Some(&zone));
    }
    time::localise(&root);
    let page = Page {
        root: root.clone(),
        holder,
        poll,
        grid,
        here: Here { zone },
        state,
        brush: 1,
        drag: false,
        stroke: None,
        carried: 1,
        edit: 0,
    };
    page.redraw(true);
    let page: Held = Rc::new(RefCell::new(page));
    painting(&page);
    listen(&root, "keydown", false, |event| arrows(&event));
    listen(&root.clone(), "click", false, move |event| {
        let Some(control) = pressed(&event, "[data-act]") else { return };
        match attr(&control, "data-act").as_str() {
            "tab" => {
                choose(&control);
                let mut p = page.borrow_mut();
                p.state.group = attr(&control, "data-value") == "group";
                p.state.chosen = None;
                // Painting's tools and what they do are for one's own answers.
                for held in ["[data-tools]", "[data-help]"] {
                    if let Some(part) = find::<Element>(&p.root, held) {
                        set_attr(&part, "hidden", p.state.group.then_some(""));
                    }
                }
                p.redraw(true);
            }
            "brush" => {
                choose(&control);
                page.borrow_mut().brush = if attr(&control, "data-value") == "2" { 2 } else { 1 };
            }
            "drag" => {
                let mut p = page.borrow_mut();
                p.drag = !p.drag;
                super::settings::turn_switch(&control, p.drag);
                p.touch();
            }
            "copy" => super::post::copy(&attr(&control, "data-url")),
            "lock" => lock_dialog(&page, attr(&control, "data-run").parse().unwrap_or(0)),
            "delete" => {
                let id = page.borrow().poll.id.clone();
                let question = Confirm {
                    title: attr(&control, "data-title"),
                    description: Some(attr(&control, "data-body")),
                    confirm_label: Some(attr(&control, "data-yes")),
                    danger: true,
                    ..Confirm::default()
                };
                let failed = attr(&control, "data-failed");
                spawn_local(async move {
                    let Ok(answer) = lazy::confirm(question).await else { return };
                    if !answer.await {
                        return;
                    }
                    let path = ["/api/when/", &String::from(js_sys::encode_uri_component(&id))].concat();
                    match ask("DELETE", &path, None).await {
                        Ok(_) => {
                            // Back must not show the poll that is gone.
                            super::leave_behind();
                            super::go("/when");
                        }
                        Err(_) => {
                            toast::error(failed);
                        }
                    }
                });
            }
            _ => {}
        }
    });
}
