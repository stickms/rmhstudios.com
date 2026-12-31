//! The med pages in the browser: the tree the server drew is mounted anew over it, from the answers it came with. All of
//! it is a part of its own (`scripts/web-rs/client.mjs`), which only these pages fetch.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::HtmlElement;

use crate::app::{App, Med, Route, Seed, matched};
use crate::views;

/// Called once on every page; does nothing on one that is not `/med`.
pub fn attach() {
    let document = leptos::prelude::document();
    let Some(root) = document.get_element_by_id("med-root") else { return };
    let root: HtmlElement = root.unchecked_into();
    let Some((path, _)) = crate::web::url() else { return };
    let Some((route, _)) = matched(&path, None) else { return };
    match route {
        Route::Index => site_ui::browser::fetch(index(root)),
        Route::Live => site_ui::browser::fetch(live(root)),
        Route::School => site_ui::browser::fetch(school(root)),
        Route::Tracker => site_ui::browser::fetch(tracker(root)),
        Route::Lists => site_ui::browser::fetch(lists(root)),
        Route::Build => site_ui::browser::fetch(build(root)),
        Route::Stats => site_ui::browser::fetch(stats(root)),
        Route::Ask => site_ui::browser::fetch(ask(root)),
        Route::Practice => site_ui::browser::fetch(practice(root)),
    }
}

// A page is a part of its own, so that nobody fetches another's: a visitor gets none of the member's pages.

#[wasm_split(med_index, fallible)]
fn index(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::index::IndexPage /> }.into_any());
    Ok(())
}

#[wasm_split(med_live, fallible)]
fn live(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::live::LivePage /> }.into_any());
    Ok(())
}

#[wasm_split(med_school, fallible)]
fn school(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::school::SchoolPage /> }.into_any());
    Ok(())
}

#[wasm_split(med_tracker, fallible)]
fn tracker(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::tracker::TrackerPage /> }.into_any());
    Ok(())
}

#[wasm_split(med_lists, fallible)]
fn lists(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::lists::ListsPage /> }.into_any());
    Ok(())
}

#[wasm_split(med_build, fallible)]
fn build(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::build::BuildPage /> }.into_any());
    Ok(())
}

#[wasm_split(med_stats, fallible)]
fn stats(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::stats::StatsPage /> }.into_any());
    Ok(())
}

#[wasm_split(med_ask, fallible)]
fn ask(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::ask::AskPage /> }.into_any());
    Ok(())
}

#[wasm_split(med_practice, fallible)]
fn practice(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root, |_| view! { <views::practice::PracticePage /> }.into_any());
    Ok(())
}

fn mount(root: HtmlElement, page: fn(Route) -> AnyView) {
    let data = leptos::prelude::document().get_element_by_id("med-data").and_then(|e| e.text_content());
    let Some(mut seed) = data.and_then(|data| serde_json::from_str::<Seed>(&data).ok()) else { return };
    // A tab may have been followed, or an address rewritten, while this was on its way.
    if let Some((path, query)) = crate::web::url() {
        (seed.path, seed.query) = (path, query);
    }
    // What a reader typed or pressed before this arrived stays theirs.
    let typed = site_ui::browser::dom::find::<web_sys::HtmlInputElement>(&root, "input[type=search]")
        .map(|field| (field.value(), leptos::prelude::document().active_element() == Some(field.clone().into())));
    root.set_inner_html("");
    let at = root.clone();
    leptos::mount::mount_to(root, move || view! { <App seed=seed page=page /> }).forget();
    if let Some((typed, focused)) = typed
        && let Some(field) = site_ui::browser::dom::find::<web_sys::HtmlInputElement>(&at, "input[type=search]")
    {
        if focused {
            let _ = field.focus();
        }
        if typed != field.value() {
            field.set_value(&typed);
            if let Ok(input) = web_sys::Event::new("input") {
                let _ = field.dispatch_event(&input);
            }
        }
    }
}

/// Back and forward between the addresses a page wrote itself. Another page is loaded.
pub fn follow(med: Med) {
    let Some(window) = web_sys::window() else { return };
    let listener = site_ui::browser::dom::on(&window, "popstate", move |_| {
        let Some((path, query)) = crate::web::url() else { return };
        match matched(&path, Some(&query)) {
            Some((route, address)) if route == med.route => med.address.set(address),
            _ => crate::web::go(&[path.as_str(), query.as_str()].join("?")),
        }
    });
    std::mem::forget(listener);
}
