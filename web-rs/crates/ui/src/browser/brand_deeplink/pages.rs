//! The behaviour of the single pages: the capabilities' cabinet, the atlas, the charter's bands, the methods' rail, the
//! glossary's running head, the bibliography's filters and the ethics page's request form.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, HtmlElement, HtmlInputElement, KeyboardEvent, PointerEvent, ScrollBehavior, ScrollIntoViewOptions,
    ScrollLogicalPosition, ScrollToOptions,
};

use super::{Said, flag, frame, pressed, sized, target, watch, write};
use crate::browser::dom::{all, find, set_attr, set_style};
use crate::browser::listen;
use crate::browser::motion::{computed, media, motion_still};
use crate::calc::brand_deeplink::glossary::plain;
use crate::calc::html::esc;

fn behaviour() -> ScrollBehavior {
    if motion_still() { ScrollBehavior::Auto } else { ScrollBehavior::Smooth }
}

/// The last part of a link's address.
fn slug(link: &Element) -> String {
    link.get_attribute("href").and_then(|h| h.rsplit('/').next().map(str::to_owned)).unwrap_or_default()
}

fn asked_view() -> Option<String> {
    let search = window().location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search).ok()?.get("view")
}

/// Two buttons, one of the views pressed: the one asked for in the address, else the list on a phone.
fn views(block: &Element, buttons: Vec<Element>, wide: &'static str) {
    let [first, second] = buttons.as_slice() else { return };
    let (first, second, block) = (first.clone(), second.clone(), block.clone());
    let set = {
        let (first, second, block) = (first.clone(), second.clone(), block.clone());
        move || {
            let asked = asked_view().filter(|v| v == "list" || v == wide);
            let list = match &asked {
                Some(view) => view == "list",
                None => media("(max-width: 599px)"),
            };
            pressed(&first, !list);
            pressed(&second, list);
            set_attr(&block, "data-mode", Some(asked.as_deref().unwrap_or("auto")));
        }
    };
    let set = Rc::new(set);
    set();
    for (button, view) in [(&first, wide), (&second, "list")] {
        let set = set.clone();
        listen(button, "click", false, move |_| {
            let path = window().location().pathname().unwrap_or_default();
            if let Ok(history) = window().history() {
                let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&[&path, "?view=", view].concat()));
            }
            set();
        });
    }
    if let Ok(Some(query)) = window().match_media("(max-width: 599px)") {
        listen(&query, "change", false, move |_| set());
    }
}

/// A hanging cable between two points.
fn hang((x1, y1): (f64, f64), (x2, y2): (f64, f64)) -> String {
    let sag = 36.0;
    let n = |v: f64| crate::browser::dom::number(v);
    let points = if (x2 - x1).abs() >= (y2 - y1).abs() {
        [x1 + (x2 - x1) * 0.35, y1 + sag, x2 - (x2 - x1) * 0.35, y2 + sag]
    } else {
        [x1 + sag, y1 + (y2 - y1) * 0.4, x2 + sag, y2 - (y2 - y1) * 0.4]
    };
    let [a, b, c, d] = points.map(n);
    format!("M{} {}C{a} {b},{c} {d},{} {}", n(x1), n(y1), n(x2), n(y2))
}

pub fn capabilities(root: &Element, said: Rc<Said>) {
    let Some(page) = find::<Element>(root, ".cb") else { return };
    views(&page, all(&page, ".cb-toggle button"), "cabinet");
    let Some(rack) = find::<Element>(&page, ".cb-rack") else { return };
    let Some(track) = find::<HtmlElement>(&page, ".cb-track") else { return };
    let plates: Rc<Vec<Element>> = Rc::new(all(&page, ".cb-plate"));
    let count = plates.len();
    if count == 0 {
        return;
    }

    let active: Rc<Cell<Option<usize>>> = Rc::default();
    let show = {
        let (plates, rack, page, said, active) =
            (plates.clone(), rack.clone(), page.clone(), said.clone(), active.clone());
        move |at: Option<usize>| {
            active.set(at);
            let mut live = String::new();
            let mut id = None;
            for (i, plate) in plates.iter().enumerate() {
                let on = at == Some(i);
                flag(plate, "data-on", on);
                write(plate, ".cb-act", if on { said.get("active") } else { "" });
                if on && let Some(link) = find::<Element>(plate, ".cb-link") {
                    live = said.with("live", &[("name", &link.text_content().unwrap_or_default())]);
                    id = Some(slug(&link));
                }
            }
            set_attr(&rack, "data-active", id.as_deref());
            write(&page, "p.dl-sr[role='status']", &live);
            for (from, cord) in all::<Element>(&rack, ".cb-cables g").iter().enumerate() {
                flag(cord, "data-on", at == Some(from) || at == Some(from + 1));
            }
        }
    };
    let show = Rc::new(show);
    for (i, plate) in plates.iter().enumerate() {
        for (name, on) in [("mouseenter", true), ("mouseleave", false), ("focusin", true), ("focusout", false)] {
            let show = show.clone();
            listen(plate, name, false, move |_| show(on.then_some(i)));
        }
    }

    // The cords run from where the jacks are, again whenever the rack changes size.
    if let Some(cables) = find::<Element>(&rack, ".cb-cables") {
        let (held, active) = (rack.clone(), active.clone());
        sized(&rack, move || {
            let bounds = held.get_bounding_client_rect();
            let jack = |i: usize, end: &str| {
                let jack = find::<Element>(&held, &format!("[data-jack='{i}-{end}']"))?;
                let r = jack.get_bounding_client_rect();
                Some((r.left() - bounds.left() + r.width() / 2.0, r.top() - bounds.top() + r.height() / 2.0))
            };
            let at = active.get();
            let drawn: String = (0..count.saturating_sub(1))
                .filter(|_| bounds.width() > 0.0)
                .filter_map(|i| {
                    let d = hang(jack(i, "out")?, jack(i + 1, "in")?);
                    let on = if at == Some(i) || at == Some(i + 1) { " data-on=\"true\"" } else { "" };
                    Some(format!(
                        "<g{on}><path class=\"cb-cord-edge\" d=\"{d}\"></path>\
                         <path class=\"cb-cord\" pathLength=\"1\" d=\"{d}\"></path></g>"
                    ))
                })
                .collect();
            cables.set_inner_html(&drawn);
        });
    }

    // Which plate is nearest the middle of the track.
    let at: Rc<Cell<usize>> = Rc::default();
    let steps: Vec<Element> = all(&page, ".cb-step");
    let counted = {
        let (plates, track, at, page, said, steps) =
            (plates.clone(), track.clone(), at.clone(), page.clone(), said.clone(), steps.clone());
        move || {
            let bounds = track.get_bounding_client_rect();
            let centre = bounds.left() + bounds.width() / 2.0;
            let mut best = (0, f64::INFINITY);
            for (i, plate) in plates.iter().enumerate() {
                let r = plate.get_bounding_client_rect();
                let off = (r.left() + r.width() / 2.0 - centre).abs();
                if off < best.1 {
                    best = (i, off);
                }
            }
            at.set(best.0);
            let n = (best.0 + 1).to_string();
            write(&page, ".cb-count", &said.with("count", &[("n", &n), ("total", &count.to_string())]));
            for (i, step) in steps.iter().enumerate() {
                let spent = if i == 0 { best.0 == 0 } else { best.0 == count - 1 };
                set_attr(step, "disabled", spent.then_some(""));
            }
        }
    };
    let counted = Rc::new(counted);
    counted();
    let scrolled = counted.clone();
    listen(&track, "scroll", false, move |_| scrolled());

    let go = {
        let plates = plates.clone();
        move |i: isize| {
            let i = i.clamp(0, count as isize - 1) as usize;
            let options = ScrollIntoViewOptions::new();
            options.set_behavior(behaviour());
            options.set_inline(ScrollLogicalPosition::Center);
            options.set_block(ScrollLogicalPosition::Nearest);
            if let Some(plate) = plates.get(i) {
                plate.scroll_into_view_with_scroll_into_view_options(&options);
            }
        }
    };
    let go = Rc::new(go);
    for (i, step) in steps.iter().enumerate() {
        let (go, at) = (go.clone(), at.clone());
        listen(step, "click", false, move |_| go(at.get() as isize + if i == 0 { -1 } else { 1 }));
    }
    let (keyed, keyed_at) = (go.clone(), at.clone());
    let held = track.clone();
    listen(&track, "keydown", false, move |event| {
        if target(&event).as_ref() != Some(held.as_ref()) {
            return;
        }
        let way = if computed(&held, None, "direction") == "rtl" { -1 } else { 1 };
        let at = keyed_at.get() as isize;
        let to = match event.unchecked_ref::<KeyboardEvent>().key().as_str() {
            "Home" => 0,
            "End" => count as isize - 1,
            "ArrowRight" => at + way,
            "ArrowLeft" => at - way,
            _ => return,
        };
        keyed(to);
        event.prevent_default();
    });

    // A mouse drags the track.
    let drag: Rc<Cell<Option<(i32, i32)>>> = Rc::default();
    let (held, dragged) = (track.clone(), drag.clone());
    listen(&track, "pointerdown", false, move |event| {
        let pointer = event.unchecked_ref::<PointerEvent>();
        let on_link = target(&event).is_some_and(|at| at.closest("a").ok().flatten().is_some());
        if pointer.pointer_type() != "mouse" || on_link {
            return;
        }
        dragged.set(Some((pointer.client_x(), held.scroll_left())));
        let _ = held.set_pointer_capture(pointer.pointer_id());
        set_attr(&held, "data-dragging", Some(""));
    });
    let (held, dragged) = (track.clone(), drag.clone());
    listen(&track, "pointermove", false, move |event| {
        if let Some((x, left)) = dragged.get() {
            held.set_scroll_left(left - (event.unchecked_ref::<PointerEvent>().client_x() - x));
        }
    });
    for name in ["pointerup", "pointercancel"] {
        let (held, dragged) = (track.clone(), drag.clone());
        listen(&track, name, false, move |_| {
            dragged.set(None);
            set_attr(&held, "data-dragging", None);
        });
    }
}

pub fn atlas(root: &Element) {
    let Some(page) = find::<Element>(root, ".at") else { return };
    views(&page, all(&page, ".at-toggle button"), "chart");
    let tabs: Vec<Element> = all(&page, ".at-tab");
    for (i, tab) in tabs.iter().enumerate() {
        let (tabs, page) = (tabs.clone(), page.clone());
        listen(tab, "click", false, move |_| {
            set_attr(&page, "data-view", Some(if i == 0 { "lateral" } else { "medial" }));
            for (k, tab) in tabs.iter().enumerate() {
                pressed(tab, k == i);
            }
        });
    }

    let held = page.clone();
    let light = Rc::new(move |active: Option<String>| {
        for projection in all::<Element>(&held, ".at-proj") {
            let outlines: Vec<Element> = all(&projection, "ellipse.at-outline");
            for (i, sounding) in all::<Element>(&projection, ".at-sounding").iter().enumerate() {
                let own = find::<Element>(sounding, ".at-pin").map(|p| slug(&p));
                let on = active.is_some() && own == active;
                flag(sounding, "data-on", on);
                flag(sounding, "data-dim", active.is_some() && !on);
                if let Some(outline) = outlines.get(i) {
                    flag(outline, "data-on", on);
                }
            }
        }
        for row in all::<Element>(&held, ".at-legend li") {
            let own = find::<Element>(&row, "a").map(|a| slug(&a));
            flag(&row, "data-on", active.is_some() && own == active);
        }
    });
    for link in all::<Element>(&page, ".at-pin, .at-entry") {
        let id = slug(&link);
        for (name, on) in [("mouseenter", true), ("mouseleave", false), ("focus", true), ("blur", false)] {
            let (light, id) = (light.clone(), id.clone());
            listen(&link, name, false, move |_| light(on.then(|| id.clone())));
        }
    }
}

/// Each numeral fills as its band reaches the middle of the screen.
pub fn charter(root: &Element) {
    let Some(page) = find::<Element>(root, ".ch") else { return };
    if motion_still() {
        return;
    }
    set_attr(&page, "data-armed", Some("true"));
    let ticks: Vec<Element> = all(&page, ".ch-tick");
    let bands: Vec<Element> = all(&page, "[data-band]");
    watch(&bands, "-45% 0px -45% 0px", move |changes| {
        for (band, on) in changes {
            if !on {
                continue;
            }
            let at: usize = band.get_attribute("data-band").and_then(|b| b.parse().ok()).unwrap_or(0);
            if let Some(numeral) = find::<Element>(&band, ".ch-num") {
                set_attr(&numeral, "data-fill", Some("true"));
            }
            for (i, tick) in ticks.iter().enumerate() {
                if at == i + 1 {
                    set_attr(tick, "data-on", Some("true"));
                }
                flag(tick, "data-current", at == i + 1);
            }
        }
    });
}

/// The test sheet shows the stage at the middle of a wide screen.
pub fn methods(root: &Element) {
    let Some(board) = find::<Element>(root, ".mt-board") else { return };
    if !media("(min-width: 1024px)") {
        return;
    }
    set_attr(&board, "data-armed", Some("true"));
    set_attr(&board, "data-stage", Some("1"));
    let stages: Vec<Element> = all(&board, ".mt-stage");
    if let Some(first) = stages.first() {
        set_attr(first, "aria-current", Some("step"));
    }
    if motion_still() {
        for stage in &stages {
            set_attr(stage, "data-seen", Some("true"));
        }
    }
    let held = stages.clone();
    watch(&stages, "-40% 0px -50% 0px", move |changes| {
        for (stage, on) in changes {
            if !on {
                continue;
            }
            set_attr(&board, "data-stage", Some(&stage.get_attribute("data-stage").unwrap_or_else(|| "1".to_owned())));
            set_attr(&stage, "data-seen", Some("true"));
            for other in &held {
                set_attr(other, "aria-current", (*other == stage).then_some("step"));
            }
        }
    });
}

pub fn glossary(root: &Element) {
    let Some(page) = find::<Element>(root, ".gl") else { return };
    let entries: Vec<Element> = all(&page, ".gl-entry");
    let sections: Vec<Element> = all(&page, ".gl-group");
    let Some(strip) = find::<HtmlElement>(&page, ".gl-thumbs ol") else { return };
    let tabs: Vec<Element> = all(&strip, ".gl-tab");
    let visible: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(vec![false; entries.len()]));
    let letter: Rc<RefCell<String>> = Rc::default();

    let flush = {
        let (page, entries, visible, strip, tabs) =
            (page.clone(), entries.clone(), visible.clone(), strip.clone(), tabs.clone());
        move || {
            let visible = visible.borrow();
            let Some(first) = visible.iter().position(|&v| v) else { return };
            let last = visible.iter().rposition(|&v| v).unwrap_or(first);
            let word =
                |at: usize| entries.get(at).and_then(|e| find::<Element>(e, ".gl-head")).and_then(|h| h.text_content());
            let top = sections
                .iter()
                .rev()
                .find(|s| s.get_bounding_client_rect().top() <= 170.0)
                .or_else(|| sections.first());
            let now = top.map(|s| s.id().trim_start_matches("letter-").to_owned()).unwrap_or_default();
            write(&page, ".gl-runhead-word:not(.gl-runhead-last)", plain(&word(first).unwrap_or_default()));
            write(&page, ".gl-runhead-letter", &now);
            write(&page, ".gl-runhead-last", plain(&word(last).unwrap_or_default()));
            if *letter.borrow() == now {
                return;
            }
            letter.borrow_mut().clone_from(&now);
            for tab in &tabs {
                let own = tab.get_attribute("href").is_some_and(|h| h.trim_start_matches("#letter-") == now);
                set_attr(tab, "aria-current", own.then_some("true"));
                // On a phone the current letter's tab stays in view.
                if own && strip.scroll_width() > strip.client_width() {
                    let options = ScrollToOptions::new();
                    options.set_left(f64::from(tab.unchecked_ref::<HtmlElement>().offset_left() - 60));
                    options.set_behavior(behaviour());
                    strip.scroll_to_with_scroll_to_options(&options);
                }
            }
        }
    };
    let flush = Rc::new(flush);
    let waiting: Rc<Cell<bool>> = Rc::default();
    let schedule = {
        let waiting = waiting.clone();
        move || {
            if waiting.replace(true) {
                return;
            }
            let (flush, waiting) = (flush.clone(), waiting.clone());
            frame(move || {
                waiting.set(false);
                flush();
            });
        }
    };
    let schedule = Rc::new(schedule);
    let (seen, asked, held) = (visible.clone(), schedule.clone(), entries.clone());
    watch(&entries, "-120px 0px -8% 0px", move |changes| {
        for (entry, on) in changes {
            if let Some(at) = held.iter().position(|e| *e == entry) {
                seen.borrow_mut()[at] = on;
            }
        }
        asked();
    });
    listen(&window(), "scroll", false, move |_| schedule());

    for (i, arrow) in all::<Element>(&page, ".gl-arrow").iter().enumerate() {
        let strip = strip.clone();
        listen(arrow, "click", false, move |_| {
            let options = ScrollToOptions::new();
            options.set_left(if i == 0 { -240.0 } else { 240.0 });
            options.set_behavior(behaviour());
            strip.scroll_by_with_scroll_to_options(&options);
        });
    }
    for tab in &tabs {
        let id = tab.get_attribute("href").map(|h| h.trim_start_matches("#letter-").to_owned()).unwrap_or_default();
        listen(tab, "click", false, move |_| {
            let id = id.clone();
            frame(move || {
                if let Some(head) = document().get_element_by_id(&["letter-h-", &id].concat()) {
                    let options = web_sys::FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = head.unchecked_into::<HtmlElement>().focus_with_options(&options);
                }
            });
        });
    }
}

const TOPICS: [&str; 7] = ["foundations", "acquisition", "decoding", "closed-loop", "evaluation", "regions", "ethics"];

/// Ignoring case and accents.
fn fold(text: &str) -> String {
    let apart: String = js_sys::JsString::from(text).normalize("NFD").into();
    apart.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).flat_map(char::to_lowercase).collect()
}

struct Work {
    row: Element,
    /// The place of its topic in [`TOPICS`].
    topic: usize,
    year: i32,
    /// Authors, title, venue and annotation, folded.
    text: String,
}

#[derive(Default)]
struct Filter {
    topic: Option<usize>,
    range: Option<(i32, i32)>,
    query: String,
}

pub fn bibliography(root: &Element, said: Rc<Said>) {
    let Some(page) = find::<Element>(root, ".bb") else { return };
    let Some(readout) = find::<Element>(&page, ".bb-readout") else { return };
    let Some(input) = find::<HtmlInputElement>(&page, ".bb-search input") else { return };
    let sections: Vec<(Element, usize, Element)> = all::<Element>(&page, ".bb-topic")
        .into_iter()
        .filter_map(|section| {
            let id = section.get_attribute("aria-labelledby")?;
            let topic = TOPICS.iter().position(|t| id.strip_prefix("bb-topic-") == Some(*t))?;
            let list = find::<Element>(&section, ".bb-list")?;
            Some((section, topic, list))
        })
        .collect();
    let part = |row: &Element, selector: &str| {
        find::<Element>(row, selector).and_then(|e| e.text_content()).unwrap_or_default()
    };
    let works: Rc<Vec<Work>> = Rc::new(
        sections
            .iter()
            .flat_map(|(section, topic, _)| {
                all::<Element>(section, ".bb-row").into_iter().map(move |row| (row, *topic))
            })
            .map(|(row, topic)| {
                let note = all::<Element>(&row, ".bb-note > p:not(.bb-cited)")
                    .first()
                    .and_then(|p| p.text_content())
                    .unwrap_or_default();
                let text = [part(&row, ".bb-authors"), part(&row, ".bb-work"), part(&row, ".bb-venue"), note].join(" ");
                Work { year: part(&row, ".bb-year-n").parse().unwrap_or(0), topic, text: fold(&text), row }
            })
            .collect(),
    );
    let from = works.iter().map(|w| w.year).min().unwrap_or(0);
    let to = works.iter().map(|w| w.year).max().unwrap_or(0);
    let peak = (from..=to).map(|y| works.iter().filter(|w| w.year == y).count()).max().unwrap_or(1).max(1);
    let decades: Vec<Element> = all(&page, ".bb-decades .bb-chip");
    let topics: Vec<Element> = all(&page, ".bb-topics .bb-chip");
    let bars: Vec<Element> = all(&page, ".bb-bars .bb-year");
    let state: Rc<RefCell<Filter>> = Rc::default();

    let apply: Rc<dyn Fn()> = {
        let (works, state, page, readout, decades, topics) =
            (works.clone(), state.clone(), page.clone(), readout.clone(), decades.clone(), topics.clone());
        Rc::new(move || {
            let filter = state.borrow();
            let query = fold(filter.query.trim());
            let shown = |w: &Work| {
                filter.topic.is_none_or(|t| w.topic == t)
                    && filter.range.is_none_or(|(lo, hi)| (lo..=hi).contains(&w.year))
                    && (query.is_empty() || w.text.contains(&query))
            };
            let mut total = 0;
            let _ = find::<Element>(&page, ".bb-empty").map(|empty| empty.remove());
            for (section, topic, list) in &sections {
                section.remove();
                let mut any = false;
                for work in works.iter().filter(|w| w.topic == *topic) {
                    work.row.remove();
                    if shown(work) {
                        let _ = list.append_child(&work.row);
                        any = true;
                        total += 1;
                    }
                }
                if any {
                    let _ = page.append_child(section);
                }
            }
            if total == 0 {
                let empty = format!("<p class=\"bb-empty\" role=\"status\">{}</p>", esc(said.get("empty")));
                let _ = page.insert_adjacent_html("beforeend", &empty);
            }

            for chip in &decades {
                let decade: i32 = chip.text_content().unwrap_or_default().trim_end_matches('s').parse().unwrap_or(0);
                pressed(chip, filter.range == Some((decade.max(from), (decade + 9).min(to))));
            }
            for (i, chip) in topics.iter().enumerate() {
                pressed(chip, filter.topic == i.checked_sub(1));
            }
            for (i, bar) in bars.iter().enumerate() {
                let year = from + i as i32;
                flag(bar, "data-selected", filter.range.is_some_and(|(lo, hi)| (lo..=hi).contains(&year)));
                let own = find::<Element>(bar, ".bb-bar-topic");
                match filter.topic {
                    Some(topic) => {
                        let n = works.iter().filter(|w| w.year == year && w.topic == topic).count();
                        let own = own.or_else(|| {
                            let _ =
                                bar.insert_adjacent_html("beforeend", "<span class=\"bb-bar bb-bar-topic\"></span>");
                            find(bar, ".bb-bar-topic")
                        });
                        if let Some(own) = own {
                            let height = crate::browser::dom::number(n as f64 / peak as f64 * 100.0);
                            set_style(&own, "block-size", Some(&[&height, "%"].concat()));
                        }
                    }
                    None => {
                        if let Some(own) = own {
                            own.remove();
                        }
                    }
                }
            }

            let line = said.with("readout", &[("n", &total.to_string()), ("total", &works.len().to_string())]);
            let mut out = format!("<span class=\"bb-readout-n\">{}</span>", esc(&line));
            if let Some((lo, hi)) = filter.range {
                let years = if lo == hi { lo.to_string() } else { format!("{lo}–{hi}") };
                out.push_str(&format!("<span>{}</span>", esc(&said.with("years", &[("years", &years)]))));
            }
            if let Some(topic) = filter.topic {
                let title = topics.get(topic + 1).and_then(|c| c.text_content()).unwrap_or_default();
                out.push_str(&format!("<span>{}</span>", esc(&said.with("topic", &[("topic", &title)]))));
            }
            if filter.range.is_some() || filter.topic.is_some() || !filter.query.is_empty() {
                out.push_str(&format!(
                    "<button type=\"button\" class=\"bb-clear\">{}</button>",
                    esc(said.get("clear"))
                ));
            }
            readout.set_inner_html(&out);
        })
    };

    for chip in &decades {
        let decade: i32 = chip.text_content().unwrap_or_default().trim_end_matches('s').parse().unwrap_or(0);
        let (state, apply) = (state.clone(), apply.clone());
        listen(chip, "click", false, move |_| {
            let range = Some((decade.max(from), (decade + 9).min(to)));
            let mut filter = state.borrow_mut();
            filter.range = if filter.range == range { None } else { range };
            drop(filter);
            apply();
        });
    }
    for (i, chip) in topics.iter().enumerate() {
        let (state, apply) = (state.clone(), apply.clone());
        listen(chip, "click", false, move |_| {
            let asked = i.checked_sub(1);
            let mut filter = state.borrow_mut();
            filter.topic = if filter.topic == asked { None } else { asked };
            drop(filter);
            apply();
        });
    }
    let (typed, held, asked) = (state.clone(), input.clone(), apply.clone());
    listen(&input, "input", false, move |_| {
        typed.borrow_mut().query = held.value();
        asked();
    });
    let (cleared, held, asked) = (state.clone(), input.clone(), apply.clone());
    listen(&readout, "click", false, move |event| {
        if target(&event).is_some_and(|at| at.class_name() == "bb-clear") {
            *cleared.borrow_mut() = Filter::default();
            held.set_value("");
            asked();
        }
    });
    let (keyed, asked) = (state.clone(), apply.clone());
    listen(&page, "keydown", false, move |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" && keyed.borrow().range.is_some() {
            keyed.borrow_mut().range = None;
            asked();
        }
    });
    if let Some(toggle) = find::<Element>(&page, ".bb-filter-toggle")
        && let Some(controls) = find::<Element>(&page, "#bb-controls")
    {
        let held = toggle.clone();
        listen(&toggle, "click", false, move |_| {
            let open = !controls.has_attribute("data-open");
            flag(&controls, "data-open", open);
            set_attr(&held, "aria-expanded", Some(if open { "true" } else { "false" }));
        });
    }
}

/// The data use request: what is offered, what each gets, and the seal.
pub fn ethics(root: &Element, said: Rc<Said>) {
    let Some(page) = find::<Element>(root, ".et") else { return };
    if let Some(form) = find::<Element>(&page, "form.et-form") {
        listen(&form, "submit", false, |event| event.prevent_default());
    }
    let releases: Vec<Element> = all(&page, ".et-release");
    // As drawn, everything is offered: each release's mark and ruling are kept for when it is offered again.
    let kept: Rc<Vec<(String, String, String)>> = Rc::new(
        releases
            .iter()
            .map(|release| {
                let html = |selector| find::<Element>(release, selector).map(|e| e.inner_html()).unwrap_or_default();
                let verdict =
                    find::<Element>(release, ".et-verdict").and_then(|v| v.get_attribute("data-v")).unwrap_or_default();
                (html(".et-switch-box"), html(".et-verdict"), verdict)
            })
            .collect(),
    );
    let offered: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(vec![true; releases.len()]));
    for (i, release) in releases.iter().enumerate() {
        let Some(switch) = find::<Element>(release, ".et-switch") else { continue };
        let (release, page, said, kept, offered, held) =
            (release.clone(), page.clone(), said.clone(), kept.clone(), offered.clone(), switch.clone());
        listen(&switch, "click", false, move |_| {
            let mut offered = offered.borrow_mut();
            let on = !offered[i];
            offered[i] = on;
            let (mark, ruling, verdict) = &kept[i];
            set_attr(&held, "aria-checked", Some(if on { "true" } else { "false" }));
            flag(&release, "data-on", on);
            write(&held, ".et-switch-word", said.get(if on { "offered" } else { "withheld" }));
            if let Some(mark_box) = find::<Element>(&held, ".et-switch-box") {
                mark_box.set_inner_html(if on { mark } else { "" });
            }
            if let Some(shown) = find::<Element>(&release, ".et-verdict") {
                set_attr(&shown, "data-v", Some(if on { verdict } else { "none" }));
                if on {
                    shown.set_inner_html(ruling);
                } else {
                    shown.set_inner_html(&format!("<p class=\"et-none\">{}</p>", esc(said.get("notAsked"))));
                }
            }
            let count = |refused: bool| {
                offered.iter().zip(kept.iter()).filter(|(on, k)| **on && (k.2 == "refused") == refused).count()
            };
            let (accepted, refused) = (count(false), count(true));
            let values = [("a", accepted.to_string()), ("r", refused.to_string())];
            let values: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
            write(&page, ".et-tally", &said.with("tally", &values));
            if let Some(seal) = find::<Element>(&page, ".et-seal") {
                let sealed = refused == 0;
                set_attr(&seal, "data-sealed", Some(if sealed { "true" } else { "false" }));
                let word = said.get(if sealed { "sealed" } else { "broken" });
                write(&seal, ".et-seal-word", word);
                write(&seal, "p[role='status']", &said.with("live", &[("state", word)]));
            }
        });
    }
}
