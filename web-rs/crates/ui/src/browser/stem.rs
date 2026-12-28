//! The desktop stem in the browser (`components/shell/use-stem-fit.ts`, `use-stem-glide.ts`).
//!
//! Fitting, in this order: everything fits above the globe's bulb; else, on a page with a margin, the globe moves there
//! (`globe_home`) and the places take its room; else places give way from the last one up into the "More" row
//! (`crate::stem::fit`), Feed and the place on screen excepted, and a page's index still too tall scrolls in place.
//!
//! One pass over the rows when the stem's height, the margin or the page's index changes. No frame loop.

use std::cell::RefCell;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, Event, HtmlElement, MutationObserver, MutationObserverInit, ResizeObserver};

use super::dom::{all, find, set_style};
use super::dom::{parsed, px};
use super::globe_home::{has_margin, set_globe_home};
use super::motion::{computed, motion_still};
use super::slide::{come_in, foot_from, go_out, slid_offset, slide_from, unfold};
use crate::stem::{Row, fit, height};

/// How far a capped index's current row stays from the edges, clear of the fade there.
const EDGE: f64 = 20.0;
/// The room kept under the last row once the globe has left the stem; site-shell.css gives the foot the same.
const FOOT: f64 = 12.0;

fn offset_height(element: &Element) -> f64 {
    element.dyn_ref::<HtmlElement>().map_or(0.0, |e| f64::from(e.offset_height()))
}

struct Stem {
    inner: Element,
    frame: Element,
    brand: Element,
    /// The current page's index under its place, when a page draws one.
    slot: Option<Element>,
    more: Option<Element>,
    surface: Option<Element>,
    /// Every row of the lists but "More": places and group heads, in order.
    items: Vec<Element>,
    /// Where each row (and then "More") was at the last fit, px from the stem's top, and whether it showed.
    placed: Vec<Option<(f64, bool)>>,
    index_height: f64,
}

impl Stem {
    fn fit(&mut self) {
        // Not displayed below 1024px, where the globe is the phone's dock.
        if self.inner.client_height() == 0 {
            set_globe_home(&self.frame, false, false);
            if let Some(surface) = &self.surface {
                set_style(surface, "inset-block-end", None);
            }
            return;
        }
        let length = |name| parsed(&computed(&self.inner, None, name));
        let (row, line_break, name, tuck) =
            (length("--stem-row"), length("--stem-break"), length("--stem-name"), length("--stem-tuck"));

        // The index at its own height: uncapped for the read, in the same task, so nothing is painted in between.
        let slot = self.slot.clone();
        let at = slot.as_ref().map_or(0, |slot| slot.scroll_top());
        if let Some(slot) = &slot {
            set_style(slot, "min-block-size", None);
            set_style(slot, "max-block-size", None);
            let _ = slot.remove_attribute("data-capped");
        }
        let local = slot.as_ref().map_or(0.0, offset_height);

        let open = match &slot {
            Some(slot) if local > 0.0 => slot.closest("li"),
            _ => find::<Element>(&self.inner, ".site-sidebar__link[aria-current=\"page\"]")
                .map_or(Ok(None), |a| a.closest("li")),
        };
        let open = open.ok().flatten();
        let mut heads = vec![0.0];
        let mut head_rows: Vec<Option<&Element>> = vec![None];
        let mut rows = Vec::new();
        let mut places = Vec::new();
        for item in &self.items {
            if item.class_list().contains("site-sidebar__group") {
                let line = if item.has_attribute("data-break") { 2.0 * line_break } else { 0.0 };
                heads.push(line + if item.first_element_child().is_some() { name } else { 0.0 });
                head_rows.push(Some(item));
            } else {
                let keep = open.as_ref() == Some(item) || item.get_attribute("data-place").as_deref() == Some("/");
                rows.push(Row { size: row, group: heads.len() - 1, keep });
                places.push(item);
            }
        }

        let live = self.inner.get_attribute("data-fit").as_deref() == Some("live");
        let room = f64::from(self.inner.client_height()) - offset_height(&self.brand);
        // The bulb is as tall as the stem is wide; on a short window it is tucked up behind the last places.
        let width = f64::from(self.inner.client_width());
        let bulb = if tuck > 0.0 { width / 2.0 + tuck } else { width };
        let away = height(&rows, &heads, &vec![true; rows.len()], local) > room - bulb && has_margin(&self.frame);
        set_globe_home(&self.frame, away, live);

        let next = fit(&rows, &heads, room - if away { FOOT } else { bulb }, local, row);
        // Closed to nothing by site-shell.css, and out of the tab order and the accessibility tree.
        let set_yield = |item: &Element, gone: bool| {
            let _ = item.toggle_attribute_with_force("data-yield", gone);
            let _ = item.toggle_attribute_with_force("inert", gone);
        };
        for (item, shown) in places.iter().zip(&next.shown) {
            set_yield(item, !shown);
        }
        for (item, shown) in head_rows.iter().zip(&next.groups) {
            if let Some(item) = item {
                set_yield(item, !shown);
            }
        }
        let every = next.shown.iter().all(|shown| *shown);
        if let Some(more) = &self.more {
            set_yield(more, every);
        }

        if let Some(slot) = &slot {
            if next.local < local {
                // Inline, over the height the stylesheet reserves for the index before it arrives.
                set_style(slot, "min-block-size", Some("0"));
                set_style(slot, "max-block-size", Some(&px(next.local)));
                let _ = slot.set_attribute("data-capped", "");
                slot.set_scroll_top(at);
                follow_current(slot);
            }
            mark_edges(slot);
        }
        if !self.inner.has_attribute("data-fit") {
            let _ = self.inner.set_attribute("data-fit", "first");
        }

        let still = !live || motion_still();
        if let Some(surface) = &self.surface {
            let used = height(&rows, &heads, &next.shown, next.local) + if every { 0.0 } else { row };
            let spare = if away { (room - FOOT - used).max(0.0) } else { 0.0 };
            let inline =
                surface.dyn_ref::<HtmlElement>().and_then(|e| e.style().get_property_value("inset-block-end").ok());
            if (parsed(&inline.unwrap_or_default()) - spare).abs() > 0.5 {
                let drawn = parsed(&computed(surface, None, "inset-block-end"));
                set_style(surface, "inset-block-end", Some(&px(spare)));
                if !motion_still() {
                    foot_from(surface, drawn, spare);
                }
            }
        }
        if self.move_rows(still) {
            // The rows move under the pointer: the glide's pool would stay behind, so each row shows its own.
            for list in all::<Element>(&self.inner, ".site-sidebar__list[data-glide]") {
                let _ = list.remove_attribute("data-glide");
            }
        }
        if let Some(slot) = &slot {
            let tall = offset_height(slot);
            if !still && tall > self.index_height + 0.5 {
                unfold(slot, tall - self.index_height);
            }
            self.index_height = tall;
        }
    }

    /// Slides every row from where it was at the last fit to where it is now; a row given room comes up in its place,
    /// one that gave it up fades where it stood. Says whether any row changed its place. `still` only notes the places.
    fn move_rows(&mut self, still: bool) -> bool {
        let origin = self.inner.get_bounding_client_rect().top();
        // Read them all before any is moved.
        let now: Vec<_> = self
            .items
            .iter()
            .chain(&self.more)
            .map(|row| {
                let slid = slid_offset(row, None);
                let top = row.get_bounding_client_rect().top() - origin - slid;
                (row, slid, top, !row.has_attribute("data-yield"))
            })
            .collect();
        self.placed.resize(now.len(), None);
        let mut moved = false;
        for ((row, slid, top, shown), placed) in now.into_iter().zip(&mut self.placed) {
            let was = placed.replace((top, shown));
            if was.is_some_and(|(at, showed)| showed == shown && (at - top).abs() < 0.5) {
                continue;
            }
            moved = true;
            if still {
                continue;
            }
            let dy = was.map_or(0.0, |(at, _)| at + slid - top);
            let showed = was.is_some_and(|(_, showed)| showed);
            match (shown, showed) {
                (true, true) => slide_from(row, dy, None, 0.0),
                (true, false) => come_in(row),
                (false, true) => go_out(row, dy),
                (false, false) => {}
            }
        }
        moved
    }
}

/// Marks which ends of a capped index have more rows past them, for the fade there.
fn mark_edges(slot: &Element) {
    let top = slot.scroll_top();
    let _ = slot.toggle_attribute_with_force("data-above", top > 1);
    let _ = slot.toggle_attribute_with_force("data-below", top + slot.client_height() < slot.scroll_height() - 1);
}

/// Brings a capped index's current row into view, moving only as far as it must.
fn follow_current(slot: &Element) {
    let Some(current) = find::<Element>(slot, "[aria-current]") else { return };
    let (row, view) = (current.get_bounding_client_rect(), slot.get_bounding_client_rect());
    let by = if row.top() < view.top() + EDGE {
        row.top() - view.top() - EDGE
    } else {
        (row.bottom() - view.bottom() + EDGE).max(0.0)
    };
    slot.set_scroll_top(slot.scroll_top() + by.round() as i32);
}

/// One hover pool per list that slides from row to row under the pointer (site-shell.css, "THE GLIDE"): this writes
/// where it is and whether it shows. `enter` draws it in place for the first row; `on` slides.
fn glide(inner: &Element) {
    let show = Closure::<dyn Fn(Event)>::new(|event: Event| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let Some(link) = target.and_then(|t| t.closest(".site-sidebar__link").ok().flatten()) else { return };
        let Some(list) = link.closest(".site-sidebar__list").ok().flatten() else { return };
        // The pool leaves the list the pointer was in.
        if let Some(aside) = list.closest(".site-sidebar__inner").ok().flatten() {
            for other in all::<Element>(&aside, ".site-sidebar__list[data-glide]") {
                if other != list {
                    let _ = other.remove_attribute("data-glide");
                }
            }
        }
        let (a, b) = (link.get_bounding_client_rect(), list.get_bounding_client_rect());
        set_style(&list, "--glide-y", Some(&px(a.top() - b.top())));
        set_style(&list, "--glide-x", Some(&px(a.left() - b.left())));
        set_style(&list, "--glide-h", Some(&px(a.height())));
        set_style(&list, "--glide-w", Some(&px(a.width())));
        let state = if list.has_attribute("data-glide") { "on" } else { "enter" };
        let _ = list.set_attribute("data-glide", state);
    });
    // `pointerleave` does not bubble: caught on the way down, and only a list's own counts.
    let hide = Closure::<dyn Fn(Event)>::new(|event: Event| {
        if let Some(list) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
            && list.class_list().contains("site-sidebar__list")
        {
            let _ = list.remove_attribute("data-glide");
        }
    });
    let _ = inner.add_event_listener_with_callback("pointerover", show.as_ref().unchecked_ref());
    let _ = inner.add_event_listener_with_callback_and_bool("pointerleave", hide.as_ref().unchecked_ref(), true);
    // They last as long as the page.
    show.forget();
    hide.forget();
}

thread_local!(static STEM: RefCell<Option<Stem>> = const { RefCell::new(None) });

fn refit() {
    STEM.with_borrow_mut(|stem| {
        if let Some(stem) = stem {
            stem.fit();
        }
    });
}

pub fn attach() {
    let Ok(Some(inner)) = document().query_selector(".site-sidebar__inner") else { return };
    let Some(frame) = inner.closest(".site-shell__frame").ok().flatten() else { return };
    let Some(brand) = find(&inner, ".site-sidebar__brand") else { return };
    glide(&inner);
    let slot = find(&inner, ".site-sidebar__local");
    let pin = find(&frame, ".site-margin__pin");
    let mut items = all(&inner, ".site-sidebar__list > li");
    let more = find(&inner, ".site-sidebar__overflow");
    items.retain(|item| Some(item) != more.as_ref());
    STEM.set(Some(Stem {
        surface: find(&inner, ".site-sidebar__surface"),
        inner: inner.clone(),
        frame,
        brand,
        slot: slot.clone(),
        more,
        items,
        placed: Vec::new(),
        index_height: 0.0,
    }));
    refit();
    // The first fit is made in place; later ones move (site-shell.css reads `live`).
    let fitted = inner.clone();
    request_animation_frame(move || {
        if fitted.has_attribute("data-fit") {
            let _ = fitted.set_attribute("data-fit", "live");
        }
    });

    let changed = Closure::<dyn Fn()>::new(refit);
    if let Ok(sizes) = ResizeObserver::new(changed.as_ref().unchecked_ref()) {
        for element in [Some(&inner), slot.as_ref(), pin.as_ref()].into_iter().flatten() {
            sizes.observe(element);
        }
    }
    if let Some(slot) = &slot {
        let scrolled = slot.clone();
        let scroll = Closure::<dyn Fn()>::new(move || mark_edges(&scrolled));
        let _ = slot.add_event_listener_with_callback("scroll", scroll.as_ref().unchecked_ref());
        scroll.forget();
        // The index gains and loses rows, and moves its current row.
        if let Ok(rows) = MutationObserver::new(changed.as_ref().unchecked_ref()) {
            let init = MutationObserverInit::new();
            init.set_child_list(true);
            init.set_subtree(true);
            init.set_attribute_filter(&js_sys::Array::of1(&"aria-current".into()));
            let _ = rows.observe_with_options(slot, &init);
        }
    }
    changed.forget();
}
