//! RMH Capital: behaviour on the server's markup (`pages/brand_capital/`). A part of its own (`lazy.rs`).
//!
//! `engine.rs` is the tape every page reads on; `rail.rs` its bottom bar; `chrome.rs` the top bar, the menu and the
//! journey's four addresses; `extras.rs` what single pages do.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // NaN is answered as the TypeScript answers it.

mod chrome;
mod engine;
mod extras;
mod forms;
mod rail;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlTemplateElement};

use super::dom::{Listener, all, find, number, on};
use super::motion::media;
use crate::calc::capital::art::usd_parts;

type Read = Rc<dyn Fn(f64) -> String>;

/// What the behaviour asks the page for: its words and its axes.
pub struct Ctx {
    words: Option<Element>,
    readouts: RefCell<HashMap<String, Read>>,
}

impl Ctx {
    /// A word the server put on the page for the script, in the page's language.
    pub fn word(&self, name: &str) -> String {
        self.words.as_ref().and_then(|w| w.get_attribute(&["data-", name].concat())).unwrap_or_default()
    }

    pub fn readout(&self, chapter: &str) -> Option<Read> {
        self.readouts.borrow().get(chapter).cloned()
    }

    pub fn set_readout(&self, chapter: &str, read: Read) {
        self.readouts.borrow_mut().insert(chapter.to_owned(), read);
    }
}

pub fn lang() -> String {
    document()
        .document_element()
        .and_then(|h| h.get_attribute("lang"))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "en".into())
}

/// A number with at most one decimal, as the page's language writes it.
fn localized(n: f64) -> String {
    let n = js_sys::Number::from(n);
    n.to_locale_string(&lang()).into()
}

const DEALS: [(&str, f64); 5] = [
    ("rmh-studios", 50.0),
    ("tibetan-buddhism", 35e6),
    ("university-of-minnesota", 225e6),
    ("rmh-pmc", 300e6),
    ("nvidiamd", 955e9),
];
/// The axis reads near a ticket from this far before it to this far past it, in decades.
const SEEN_BEHIND: f64 = 0.7;
const SEEN_AHEAD: f64 = 1.4;
const GROUP_BEHIND: f64 = 0.5;
const CLOSE: f64 = 0.3;
const TOGETHER: usize = 4;

/// The number and unit of a dollar amount, in words.
fn usd(ctx: &Ctx, v: f64) -> String {
    let (n, scale) = usd_parts(v);
    let amount = localized(n);
    let unit = ["", "thousand", "million", "billion", "trillion"].get(scale).map(|u| ctx.word(u)).unwrap_or_default();
    if unit.is_empty() {
        ctx.word("usd").replace("{{amount}}", &amount)
    } else {
        ctx.word("usd-unit").replace("{{amount}}", &amount).replace("{{unit}}", &unit)
    }
}

/// What the Transactions chapter's axis reads at place `x` (`journey/DealsChapter.tsx`).
fn deals_readout(ctx: &Ctx, root: &Element) -> Read {
    let words = ctx.words.clone();
    let ctx = Ctx { words, readouts: RefCell::default() };
    // log10 of each amount, smallest first; the order is DEALS'.
    let mut deals: Vec<(&str, f64, f64)> = DEALS.iter().map(|&(id, usd)| (id, usd, js_sys::Math::log10(usd))).collect();
    deals.sort_by(|a, b| a.1.total_cmp(&b.1));
    let names: Vec<String> = deals
        .iter()
        .map(|(id, ..)| {
            if *id == "tibetan-buddhism" {
                ctx.word("bain")
            } else {
                find::<Element>(root, &[".rc-deals-pin#", id, " .rc-ticket-parties"].concat())
                    .and_then(|p| p.text_content())
                    .unwrap_or_default()
            }
        })
        .collect();
    Rc::new(move |x| {
        let at = |v: f64| usd(&ctx, v);
        let range = |lo: f64, hi: f64| {
            let (a, b) = (at(lo), at(hi));
            let split = |s: &str| s.split_once(' ').map(|(v, u)| (v.to_owned(), u.to_owned()));
            let first = match (split(&a), split(&b)) {
                (Some((value, ua)), Some((_, ub))) if ua == ub => value,
                _ => a,
            };
            ctx.word("range").replace("{{a}}", &first).replace("{{b}}", &b)
        };
        let power = |x: f64| js_sys::Math::pow(10.0, x);
        if window().inner_width().ok().and_then(|w| w.as_f64()).is_none_or(|w| w >= 820.0) {
            let (first, last) = (deals[0], deals[TOGETHER - 1]);
            if x >= first.2 - SEEN_AHEAD && x <= last.2 + GROUP_BEHIND {
                return range(first.1, last.1);
            }
            return match deals[TOGETHER..].iter().find(|d| d.2 - SEEN_AHEAD <= x && x <= d.2 + SEEN_BEHIND) {
                Some(near) => at(near.1),
                None => at(power(x)),
            };
        }
        let seen = (0..deals.len())
            .filter(|&i| deals[i].2 >= x - SEEN_BEHIND && deals[i].2 <= x + SEEN_AHEAD)
            .min_by(|&a, &b| (deals[a].2 - x).abs().total_cmp(&(deals[b].2 - x).abs()));
        let Some(i) = seen else { return at(power(x)) };
        // Two close tickets share one phone screen, so the rail reads their range.
        if i + 1 < deals.len() && deals[i + 1].2 - deals[i].2 < CLOSE {
            return range(deals[i].1, deals[i + 1].1);
        }
        if i > 0 && deals[i].2 - deals[i - 1].2 < CLOSE {
            return range(deals[i - 1].1, deals[i].1);
        }
        names[i].clone()
    })
}

fn readouts(ctx: &Rc<Ctx>, root: &Element) {
    ctx.readouts.borrow_mut().clear();
    if find::<Element>(root, "[data-rc-chapter]").is_some() {
        let names: Vec<String> = all::<Element>(root, "[data-rc-chapter=\"businesses\"] [data-rc-panel][data-x]")
            .iter()
            .map(|p| p.get_attribute("data-tick").unwrap_or_default())
            .collect();
        ctx.set_readout(
            "businesses",
            Rc::new(move |x| {
                let at = ((x + 1e-6).floor().max(0.0) as usize).min(names.len().saturating_sub(1));
                names.get(at).cloned().unwrap_or_default()
            }),
        );
        ctx.set_readout("deals", deals_readout(ctx, root));
    } else if find::<Element>(root, ".rc-hist").is_some() {
        ctx.set_readout("", Rc::new(|x| number((x + 1e-6).floor())));
    } else {
        extras::contact_readout(ctx, root);
        extras::article_readout(ctx, root);
    }
}

/// Runs once the page's faces are in, when widths are the real ones.
pub fn when_fonts_ready(run: impl FnOnce() + 'static) {
    let get = |of: &wasm_bindgen::JsValue, name: &str| js_sys::Reflect::get(of, &name.into()).ok();
    let ready = get(&document(), "fonts").and_then(|fonts| get(&fonts, "ready"));
    if let Some(ready) = ready.and_then(|r| r.dyn_into::<js_sys::Promise>().ok()) {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(ready).await;
            run();
        });
    }
}

/// Everything wired to one build of the track; dropped and made again when the screen asks for another.
struct Wired {
    tape: Option<engine::Mounted>,
    listeners: Vec<Listener>,
    held: Vec<Box<dyn std::any::Any>>,
}

/// Which of the page's other compositions the screen asks for now.
fn variant(templates: &[HtmlTemplateElement]) -> Option<usize> {
    templates.iter().position(|t| t.get_attribute("data-rc-media").is_some_and(|q| media(&q)))
}

/// Puts the composition into the track: a copy of the server's, or a template's with the pieces it shares copied in.
fn compose(track: &Element, served: &Element, template: Option<&HtmlTemplateElement>) {
    let source: Option<web_sys::Node> = match template {
        Some(template) => template.content().clone_node_with_deep(true).ok(),
        None => served.clone_node_with_deep(true).ok(),
    };
    let Some(source) = source else { return };
    if template.is_some() {
        let fragment: web_sys::DocumentFragment = source.clone().unchecked_into();
        let pieces = all::<Element>(served, "*");
        if let Ok(places) = fragment.query_selector_all("[data-rc-keep]") {
            for i in 0..places.length() {
                let Some(place) = places.get(i).map(|p| p.unchecked_into::<Element>()) else { continue };
                let piece = place
                    .get_attribute("data-rc-keep")
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|n| pieces.get(n))
                    .and_then(|p| p.clone_node_with_deep(true).ok());
                if let (Some(piece), Some(parent)) = (piece, place.parent_node()) {
                    let _ = parent.replace_child(&piece, &place);
                }
            }
        }
    }
    track.set_inner_html("");
    if template.is_some() {
        let _ = track.append_child(&source);
    } else {
        while let Some(child) = source.first_child() {
            if track.append_child(&child).is_err() {
                break;
            }
        }
    }
}

fn wire(ctx: &Rc<Ctx>, root: &HtmlElement, restore: Option<f64>) -> Wired {
    readouts(ctx, root);
    let journey = chrome::journey_chapter();
    let tape = engine::mount(ctx.clone(), root, engine::Opening { restore, chapter: journey });
    let mut wired = Wired { tape, listeners: Vec::new(), held: Vec::new() };
    if let Some(tape) = &wired.tape {
        rail::attach(ctx, root, tape, &mut wired.listeners, &mut wired.held);
        chrome::attach(ctx, root, tape, &mut wired.listeners);
        extras::attach(ctx, root, tape, &mut wired.listeners, &mut wired.held);
    }
    wired
}

thread_local! {
    static PAGE: RefCell<Option<Wired>> = const { RefCell::new(None) };
}

pub(super) fn attach() {
    let Some(root) = document().query_selector(".rmhc-root").ok().flatten() else { return };
    let root: HtmlElement = root.unchecked_into();
    let words = find::<Element>(&root, "template[data-rc-words]");
    let ctx = Rc::new(Ctx { words, readouts: RefCell::default() });
    let templates: Vec<HtmlTemplateElement> = all(&root, "template[data-rc-media]");
    let Some(track) = find::<Element>(&root, "[data-rc-track]") else { return };
    // The server's track, untouched, before anything writes on it.
    let Ok(served) = track.clone_node_with_deep(true) else { return };
    let served: Element = served.unchecked_into();
    let chosen = variant(&templates);
    if chosen.is_some() {
        compose(&track, &served, chosen.and_then(|i| templates.get(i)));
    }
    let restore = chrome::restored();
    let wired = wire(&ctx, &root, restore);
    PAGE.with_borrow_mut(|page| *page = Some(wired));

    // Another composition when the screen crosses one of their bounds, keeping the reader's share of the tape.
    let current = std::cell::Cell::new(chosen);
    let resized = on(&window(), "resize", move |_| {
        let next = variant(&templates);
        if next == current.get() {
            return;
        }
        current.set(next);
        let state = PAGE.with_borrow(|p| p.as_ref().and_then(|w| w.tape.as_ref()).map(engine::Mounted::state));
        let share = state.map_or(0.0, |s| s.progress);
        PAGE.with_borrow_mut(|page| *page = None);
        compose(&track, &served, next.and_then(|i| templates.get(i)));
        let wired = wire(&ctx, &root, None);
        if let Some(tape) = &wired.tape {
            tape.handle().jump(share * tape.state().max);
        }
        PAGE.with_borrow_mut(|page| *page = Some(wired));
    });
    // For the life of the document.
    std::mem::forget(resized);
}
