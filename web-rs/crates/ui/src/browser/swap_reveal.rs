//! What replaces a loading placeholder fades in instead of snapping in (`lib/swap-reveal.ts`): opacity only, one
//! observer, at most 24 elements a batch.

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, MutationObserver, MutationObserverInit, MutationRecord, Node, NodeList};

use super::motion::{Play, animate, motion_still};

const PLACEHOLDER: &str = "[data-slot=\"skeleton\"],.rad-loader,[data-skeleton],[aria-busy=\"true\"]";
/// Content that brings its own entrance.
const OWN_ARRIVAL: &str = ".arrive,.arrive-group";
const MS: f64 = 160.0;

fn elements(nodes: NodeList) -> impl Iterator<Item = Element> {
    (0..nodes.length()).filter_map(move |at| nodes.get(at)?.dyn_into::<Element>().ok())
}

fn is_or_holds(element: &Element, what: &str) -> bool {
    element.matches(what).unwrap_or(false) || element.query_selector(what).ok().flatten().is_some()
}

pub fn attach() {
    let Some(body) = document().body() else { return };
    let seen = Closure::<dyn FnMut(js_sys::Array)>::new(|records: js_sys::Array| {
        let records: Vec<MutationRecord> = records.iter().map(JsCast::unchecked_into).collect();
        let parents: Vec<Node> = records
            .iter()
            .filter(|record| {
                elements(record.removed_nodes())
                    .any(|e| !e.has_attribute("data-route-pending") && is_or_holds(&e, PLACEHOLDER))
            })
            .filter_map(MutationRecord::target)
            .collect();
        if parents.is_empty() || motion_still() {
            return;
        }
        let mut budget = 24;
        for record in records.iter().filter(|r| r.target().is_some_and(|t| parents.contains(&t))) {
            for added in elements(record.added_nodes()) {
                if budget == 0 {
                    return;
                }
                if added.closest("[data-no-reveal]").ok().flatten().is_some()
                    || is_or_holds(&added, OWN_ARRIVAL)
                    || is_or_holds(&added, PLACEHOLDER)
                    || !added.is_connected()
                {
                    continue;
                }
                // A whole page column is a page arriving: the page's one fade (`lib/route-arrival.ts`).
                if added.parent_element().is_some_and(|p| p.id() == "main-content") {
                    arrive();
                    continue;
                }
                budget -= 1;
                animate(
                    &added,
                    &[&[("opacity", "0")], &[("opacity", "1")]],
                    Play { ms: MS, easing: "ease", ..Play::default() },
                );
            }
        }
    });
    let Ok(observer) = MutationObserver::new(seen.into_js_value().unchecked_ref()) else { return };
    let tree = MutationObserverInit::new();
    tree.set_child_list(true);
    tree.set_subtree(true);
    let _ = observer.observe_with_options(&body, &tree);
}

fn arrive() {
    let Some(html) = document().document_element() else { return };
    let _ = html.set_attribute("data-route-arrival", "site");
    set_timeout(
        move || {
            let _ = html.remove_attribute("data-route-arrival");
        },
        Duration::from_millis(MS as u64),
    );
}
