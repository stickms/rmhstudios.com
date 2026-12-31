//! The trip planner: a station, either list, or a row of "from here" sets the trip, and both drawings follow.

use std::cell::Cell;
use std::fmt::Write;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlSelectElement, KeyboardEvent};

use super::{all, find, listen, pressed, set_attr};
use crate::browser::dom::esc;
use crate::calc::brand_datacenter::{CAMPUSES, best_route, map};

type Trip = (Option<usize>, Option<usize>);

fn number(element: &Element, name: &str) -> Option<usize> {
    element.get_attribute(name)?.parse().ok().filter(|&i| i < CAMPUSES.len())
}

fn words(result: &Element, name: &str, vars: &[(&str, &str)]) -> String {
    let mut words = result.get_attribute(name).unwrap_or_default();
    for (var, value) in vars {
        words = words.replace(var, value);
    }
    words
}

fn lit(element: &Element, on: bool) {
    let _ = element.class_list().toggle_with_force("is-lit", on);
}

fn draw(page: &Element, result: &Element, cities: &[String], (from, to): Trip) {
    let route = match (from, to) {
        (Some(from), Some(to)) if from != to => Some(best_route(from, to)),
        _ => None,
    };
    for svg in all::<Element>(page, ".nw-svg") {
        let layout = if svg.get_attribute("data-layout").as_deref() == Some("wide") { &map::WIDE } else { &map::TALL };
        if let Some(lines) = find::<Element>(&svg, ".nw-lines") {
            set_attr(&lines, "data-dim", route.as_ref().map(|_| "true"));
        }
        if let Some(old) = find::<Element>(&svg, ".nw-route") {
            old.remove();
        }
        if let Some(route) = &route {
            let group = document().create_element_ns(Some("http://www.w3.org/2000/svg"), "g").ok();
            if let Some(group) = group {
                set_attr(&group, "class", Some("nw-route"));
                set_attr(&group, "aria-hidden", Some("true"));
                let mut out = String::new();
                for leg in route.path.windows(2) {
                    let d = map::path(&map::hop(layout, leg[0], leg[1]));
                    let _ = write!(
                        out,
                        "<g><path class=\"nw-route-case\" d=\"{d}\" pathLength=\"1\"></path><path class=\"nw-route-line\" d=\"{d}\" pathLength=\"1\"></path></g>"
                    );
                }
                group.set_inner_html(&out);
                let tags = find::<Element>(&svg, ".nw-tags");
                let _ = svg.insert_before(&group, tags.as_deref());
            }
        }
        for station in all::<Element>(&svg, ".nw-station") {
            let Some(i) = number(&station, "data-site") else { continue };
            let chosen = Some(i) == from || Some(i) == to;
            let on = route.as_ref().is_some_and(|r| r.path.contains(&i));
            set_attr(&station, "data-on", on.then_some("true"));
            set_attr(&station, "aria-pressed", Some(if chosen { "true" } else { "false" }));
            let inner = find::<Element>(&station, ".nw-dot-in");
            if !chosen {
                if let Some(inner) = inner {
                    inner.remove();
                }
            } else if inner.is_none() {
                let (x, y) = layout.station[i];
                let dot = document().create_element_ns(Some("http://www.w3.org/2000/svg"), "circle").ok();
                if let Some(dot) = dot {
                    for (name, value) in [
                        ("class", "nw-dot-in".to_string()),
                        ("cx", x.to_string()),
                        ("cy", y.to_string()),
                        ("r", "5".into()),
                    ] {
                        set_attr(&dot, name, Some(&value));
                    }
                    let name = find::<Element>(&station, ".nw-name");
                    let _ = station.insert_before(&dot, name.as_deref());
                }
            }
        }
    }
    for (id, value) in [("#nw-from", from), ("#nw-to", to)] {
        if let Some(select) = find::<HtmlSelectElement>(page, id) {
            select.set_value(value.map(|v| CAMPUSES[v].code).unwrap_or_default());
        }
    }
    let a = from.map(|i| CAMPUSES[i].code).unwrap_or_default();
    let b = to.map(|i| CAMPUSES[i].code).unwrap_or_default();
    let summary = match &route {
        Some(route) => {
            let via = route.path.get(1..route.path.len().saturating_sub(1)).unwrap_or_default();
            let via = via.iter().map(|&i| CAMPUSES[i].code).collect::<Vec<_>>().join(", ");
            let ms = route.ms.to_string();
            let direct = route.direct.map(|d| d.to_string()).unwrap_or_default();
            let name = if route.relayed { "data-via" } else { "data-direct" };
            words(result, name, &[("%a%", a), ("%b%", b), ("%ms%", &ms), ("%via%", &via), ("%direct%", &direct)])
        }
        None if from.is_some() => words(result, "data-pick-to", &[("%a%", a)]),
        None => words(result, "data-pick", &[]),
    };
    let time = route.as_ref().map_or_else(String::new, |r| {
        format!("<p class=\"nw-time\"><span class=\"nw-ms\">{}</span> <span class=\"nw-unit\">ms</span></p>", r.ms)
    });
    result.set_inner_html(&format!("{time}<p class=\"nw-summary\">{}</p>", esc(&summary)));

    if let Ok(Some(trip)) = result.closest(".nw-trip") {
        if let Some(old) = find::<Element>(&trip, ".nw-here") {
            old.remove();
        }
        if let Some(from) = from {
            let mut here: Vec<(usize, u32, bool)> = (0..CAMPUSES.len())
                .filter(|&i| i != from)
                .map(|i| {
                    let r = best_route(from, i);
                    (i, r.ms, r.relayed)
                })
                .collect();
            here.sort_by_key(|&(_, ms, _)| ms);
            let relay = esc(&words(result, "data-relay", &[]));
            let mut out = format!("<h3 class=\"nw-h3\">{}</h3><ul>", esc(&words(result, "data-here", &[("%a%", a)])));
            for (i, ms, relayed) in here {
                let flag = if relayed { format!("<span aria-label=\"{relay}\"> ↷</span>") } else { String::new() };
                let city = esc(cities.get(i).map(String::as_str).unwrap_or_default());
                let code = CAMPUSES[i].code;
                let on = Some(i) == to;
                let _ = write!(
                    out,
                    "<li><button type=\"button\" class=\"nw-here-btn\" aria-pressed=\"{on}\" data-to=\"{i}\"><span class=\"nw-here-name\">{city} <span class=\"nw-mono\">{code}</span></span><span class=\"nw-mono nw-here-ms\">{ms}{flag}</span></button></li>"
                );
            }
            let _ = write!(out, "</ul><p class=\"nw-fine\">{}</p>", esc(&words(result, "data-note", &[])));
            if let Ok(block) = document().create_element("div") {
                set_attr(&block, "class", Some("nw-here"));
                block.set_inner_html(&out);
                let _ = trip.append_child(&block);
            }
        }
    }

    if let Some(table) = find::<Element>(page, ".nw-table") {
        if let Some(caption) = find::<Element>(&table, "caption") {
            let text = match from {
                Some(_) => words(&caption, "data-lit", &[("%code%", a)]),
                None => words(&caption, "data-plain", &[]),
            };
            caption.set_text_content(Some(&text));
        }
        // The first cell of each row is its name, so column `i` is cell `i + 1`.
        for (row, line) in all::<Element>(&table, "tr").iter().enumerate() {
            if row > 0 {
                lit(line, from == Some(row - 1));
            }
            for (column, cell) in all::<Element>(line, "th, td").iter().enumerate().skip(1) {
                lit(cell, from == Some(column - 1));
            }
        }
    }
}

pub fn attach(root: &Element) {
    let Some(page) = find::<Element>(root, ".nw-page") else { return };
    let Some(result) = find::<Element>(&page, ".nw-result") else { return };
    let cities: Vec<String> = all::<Element>(&page, ".nw-svg[data-layout=\"wide\"] .nw-name")
        .iter()
        .filter_map(|n| n.text_content())
        .collect();
    let trip = Rc::new(Cell::new((None, None) as Trip));
    let set = {
        let (page, result, trip) = (page.clone(), result.clone(), trip.clone());
        Rc::new(move |next: Trip| {
            trip.set(next);
            draw(&page, &result, &cities, next);
        })
    };
    // A station: the start, then the end; with both set it starts again.
    let choose = {
        let (set, trip) = (set.clone(), trip.clone());
        Rc::new(move |i: usize| match trip.get() {
            (None, _) | (Some(_), Some(_)) => set((Some(i), None)),
            (Some(from), None) if from == i => set((None, None)),
            (from, None) => set((from, Some(i))),
        })
    };
    let press = choose.clone();
    listen(&page, "click", false, move |event| {
        if let Some(i) = pressed(&event, ".nw-station").and_then(|s| number(&s, "data-site")) {
            press(i);
        }
    });
    let (here, held) = (set.clone(), trip.clone());
    listen(&page, "click", false, move |event| {
        if let Some(i) = pressed(&event, ".nw-here-btn").and_then(|b| number(&b, "data-to")) {
            let (from, to) = held.get();
            here((from, (to != Some(i)).then_some(i)));
        }
    });
    listen(&page, "keydown", false, move |event| {
        let Some(e) = event.dyn_ref::<KeyboardEvent>() else { return };
        if e.key() != "Enter" && e.key() != " " {
            return;
        }
        if let Some(i) = pressed(&event, ".nw-station").and_then(|s| number(&s, "data-site")) {
            e.prevent_default();
            choose(i);
        }
    });
    listen(&page, "change", false, move |event| {
        let Some(select) = pressed(&event, "select").and_then(|s| s.dyn_into::<HtmlSelectElement>().ok()) else {
            return;
        };
        let code = select.value();
        let value = CAMPUSES.iter().position(|c| c.code == code);
        let (from, to) = trip.get();
        set(if select.id() == "nw-from" { (value, to) } else { (from, value) });
    });
}
