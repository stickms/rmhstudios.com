//! `RentSplitCalculator.tsx`, inside a listing. The rooms are drawn again when one is added, taken away or its
//! features change; typing redraws only the figures, so the field keeps its caret.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::Value;
use site_ui::browser::dom;
use site_ui::icons::{Icon, markup};
use site_ui::islands::toast;
use site_ui::ui::button::{DEFAULT_ICON_SM, DEFAULT_SM};
use web_sys::{Element, UrlSearchParams};

use super::split_math::{FEATURES, Room, explain};
use super::{attr, on, pressed, set_hidden, value, word, words};

struct State {
    rent: String,
    shared: f64,
    rooms: Vec<Room>,
    /// The rent the panel opened with, which a link keeps while the field holds no rent.
    first: f64,
}

impl State {
    fn rent(&self) -> Option<f64> {
        self.rent.trim().parse::<f64>().ok().filter(|r| *r > 0.0 && *r <= 100_000.0)
    }

    fn link(&self) -> String {
        let rooms: Vec<String> = self
            .rooms
            .iter()
            .map(|r| {
                let name: String = r.name.replace(['|', '~'], " ").trim().chars().take(24).collect();
                let name = if name.is_empty() { "Room".to_owned() } else { name };
                let codes: Vec<&str> = r.features.iter().map(|f| FEATURES[*f].2).collect();
                format!("{name}~{}~{}", dom::number(r.area), codes.join("."))
            })
            .collect();
        let Ok(params) = UrlSearchParams::new() else { return String::new() };
        params.set("rent", &dom::number(self.rent().unwrap_or(self.first)));
        params.set("shared", &dom::number(self.shared));
        params.set("rooms", &rooms.join("|"));
        let origin = window().location().origin().unwrap_or_default();
        format!("{origin}/homes/rent-split?{}", String::from(params.to_string()))
    }
}

/// An amount in the page's language, isolated so that a right-to-left sentence keeps it together.
fn money(cents: i64) -> String {
    let locale = document().document_element().map(|h| attr(&h, "lang")).unwrap_or_else(|| "en".to_owned());
    let options = js_sys::Object::new();
    for (name, to) in [("style", "currency"), ("currency", "USD")] {
        let _ = js_sys::Reflect::set(&options, &name.into(), &to.into());
    }
    let format = js_sys::Intl::NumberFormat::new(&js_sys::Array::of1(&locale.into()), &options).format();
    let said = format.call1(&super::null(), &(cents as f64 / 100.0).into()).ok().and_then(|v| v.as_string());
    format!("\u{2068}{}\u{2069}", said.unwrap_or_default())
}

fn one(value: f64) -> String {
    js_sys::Number::from(value).to_fixed(1).map(String::from).unwrap_or_default()
}

fn figures(host: &Element, state: &State, words: &Value) {
    let total = state.rent().map_or(0, |r| (r * 100.0).round() as i64);
    let shares = explain(total, &state.rooms, state.shared / 100.0);
    let shared: i64 = shares.iter().map(|s| s.shared).sum();
    let points: f64 = shares.iter().map(|s| s.points).sum();
    for (i, detail) in dom::all::<Element>(host, "[data-detail]").iter().enumerate() {
        let (Some(share), Some(room)) = (shares.get(i), state.rooms.get(i)) else {
            set_hidden(detail, true);
            continue;
        };
        set_hidden(detail, false);
        let name = if room.name.is_empty() { format!("#{}", i + 1) } else { room.name.clone() };
        let factors: Vec<String> = room
            .features
            .iter()
            .map(|f| format!("× {} {}", FEATURES[*f].1, word(words, FEATURES[*f].3).to_lowercase()))
            .collect();
        let pays =
            word(words, "pays").replace("{{name}}", &name).replace("{{amount}}", &money(share.shared + share.private));
        let lines = [
            word(words, "points")
                .replace("{{area}}", &dom::number(room.area))
                .replace("{{factors}}", &factors.join(" "))
                .replace("{{points}}", &one(share.points)),
            word(words, "dShared")
                .replace("{{total}}", &money(shared))
                .replace("{{pct}}", &dom::number(state.shared))
                .replace("{{rooms}}", &state.rooms.len().to_string())
                .replace("{{amount}}", &money(share.shared)),
            word(words, "dPrivate")
                .replace("{{total}}", &money(total - shared))
                .replace("{{points}}", &one(share.points))
                .replace("{{all}}", &one(points))
                .replace("{{amount}}", &money(share.private)),
        ];
        let lines: String = lines.iter().map(|l| format!("<li>{}</li>", dom::esc(l))).collect();
        detail.set_inner_html(&format!(
            r#"<p class="text-lg font-semibold text-site-text">{}</p><ul class="mt-1 space-y-1 text-site-text-muted">{lines}</ul>"#,
            dom::esc(&pays)
        ));
    }
    if let Some(check) = dom::find::<Element>(host, "[data-check]") {
        set_hidden(&check, total == 0);
        let sum: i64 = shares.iter().map(|s| s.shared + s.private).sum();
        let said = word(words, "check").replace("{{total}}", &money(total)).replace("{{sum}}", &money(sum));
        check.set_text_content(Some(&said));
    }
    super::set_text(host, "[data-shared-label]", &word(words, "shared").replace("{{pct}}", &dom::number(state.shared)));
}

fn draw(host: &Element, state: &State, words: &Value) {
    let w = |key: &str| dom::esc(&word(words, key)).to_string();
    let input = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text";
    let rooms: String = state
        .rooms
        .iter()
        .enumerate()
        .map(|(i, room)| {
            let remove = if state.rooms.len() > 2 {
                format!(
                    r#"<button type="button" class="{DEFAULT_ICON_SM}" data-remove="{i}" aria-label="{0}" title="{0}">{1}</button>"#,
                    w("remove"),
                    markup(Icon::Trash2, "")
                )
            } else {
                String::new()
            };
            let features: String = FEATURES
                .iter()
                .enumerate()
                .map(|(f, feature)| {
                    format!(
                        r#"<button type="button" class="{DEFAULT_SM} min-h-11" data-feature="{i}:{f}" aria-pressed="{}">{}</button>"#,
                        room.features.contains(&f),
                        w(feature.3)
                    )
                })
                .collect();
            format!(
                r#"<li class="rule-row py-5"><div class="flex flex-wrap items-end gap-3"><label class="min-w-32 flex-1 space-y-2 text-sm"><span class="text-site-text-muted">{}</span><input class="{input}" maxlength="24" value="{}" data-name="{i}"></label><label class="w-28 space-y-2 text-sm"><span class="text-site-text-muted">{}</span><input class="{input}" type="number" inputmode="decimal" min="1" max="10000" step="any" value="{}" data-area="{i}"></label>{remove}</div><div class="mt-3 flex flex-wrap gap-2" role="group" aria-label="{}">{features}</div><div class="mt-3 border-t border-site-border pt-3 text-sm" data-detail></div></li>"#,
                w("roomName"),
                dom::esc(&room.name),
                w("area"),
                dom::number(room.area),
                w("features"),
            )
        })
        .collect();
    let add = if state.rooms.len() < 8 {
        format!(
            r#"<button type="button" class="{DEFAULT_SM} min-h-11" data-add>{}{}</button>"#,
            markup(Icon::Plus, ""),
            w("add")
        )
    } else {
        String::new()
    };
    host.set_inner_html(&format!(
        r#"<div class="mt-4"><div class="grid gap-4 sm:grid-cols-2"><label class="space-y-2 text-sm"><span class="text-site-text-muted">{}</span><input class="{input}" type="number" inputmode="decimal" min="1" max="100000" step="any" value="{}" data-rent></label><div class="space-y-2 text-sm"><span id="rs-shared-label" class="text-site-text-muted" data-shared-label></span><input type="range" class="h-11 w-full cursor-pointer" style="accent-color:var(--site-accent)" min="0" max="90" step="5" value="{}" aria-labelledby="rs-shared-label" data-shared><p class="text-xs text-site-text-muted">{}</p></div></div><ul class="mt-4">{rooms}</ul><div class="mt-4 flex flex-wrap items-center gap-3">{add}<button type="button" class="{DEFAULT_SM}" data-copy>{}{}</button></div><p class="mt-3 text-xs text-site-text-muted" data-check></p></div>"#,
        w("rent"),
        dom::esc(&state.rent),
        dom::number(state.shared),
        w("sharedHint"),
        markup(Icon::Copy, ""),
        w("copy"),
    ));
    figures(host, state, words);
}

pub fn mount(panel: &Element, host: &Element) {
    let words = Rc::new(words(panel, "data-words"));
    let number = |name: &str| dom::parsed(&attr(panel, name));
    let count = (number("data-beds") as usize).clamp(2, 8);
    let sqft = number("data-sqft");
    let area = if sqft > 0.0 { (sqft / count as f64).round().max(20.0) } else { 120.0 };
    let state = Rc::new(RefCell::new(State {
        rent: dom::number(number("data-rent")),
        shared: 30.0,
        rooms: (0..count).map(|i| Room { name: format!("Room {}", i + 1), area, features: Vec::new() }).collect(),
        first: number("data-rent"),
    }));
    draw(host, &state.borrow(), &words);
    // The host outlives the calculator, so it listens once.
    if host.has_attribute("data-wired") {
        return;
    }
    let _ = host.set_attribute("data-wired", "");
    let (at, held, said) = (host.clone(), state.clone(), words.clone());
    on(host, "input", move |event| {
        let Some(field) = pressed(&event, "input") else { return };
        let mut state = held.borrow_mut();
        let typed = value(&field);
        if field.has_attribute("data-rent") {
            state.rent = typed;
        } else if field.has_attribute("data-shared") {
            state.shared = dom::parsed(&typed);
        } else if let Ok(i) = attr(&field, "data-name").parse::<usize>() {
            state.rooms[i].name = typed;
        } else if let Ok(i) = attr(&field, "data-area").parse::<usize>() {
            state.rooms[i].area = dom::parsed(&typed).max(1.0);
        }
        figures(&at, &state, &said);
    });
    let at = host.clone();
    on(host, "click", move |event| {
        let Some(button) = pressed(&event, "button") else { return };
        let mut state = state.borrow_mut();
        if button.has_attribute("data-add") {
            let n = state.rooms.len() + 1;
            state.rooms.push(Room { name: format!("Room {n}"), area: 120.0, features: Vec::new() });
        } else if let Ok(i) = attr(&button, "data-remove").parse::<usize>() {
            state.rooms.remove(i);
        } else if let Some((i, f)) = attr(&button, "data-feature").split_once(':') {
            let (Ok(i), Ok(f)) = (i.parse::<usize>(), f.parse::<usize>()) else { return };
            let features = &mut state.rooms[i].features;
            match features.iter().position(|had| *had == f) {
                Some(at) => drop(features.remove(at)),
                None => features.push(f),
            }
        } else if button.has_attribute("data-copy") {
            let link = state.link();
            let _ = window().navigator().clipboard().write_text(&link);
            toast::success("Copied");
            return;
        }
        draw(&at, &state, &words);
    });
}
