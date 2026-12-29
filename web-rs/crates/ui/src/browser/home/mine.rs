//! The two pieces of Home that are a member's own (`pages/home_mine.rs`): the unfinished things, which can be hidden on
//! this device, and the question of the day, which comes in once nothing else is going on.

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::{Feed, feed};
use crate::browser::dom::{act, build, find, set_attr};
use crate::browser::{api, listen, member, storage, when_idle};
use crate::islands::toast::{Kind, Toast};

/// `components/feed/ResumeRail.tsx` keeps the same choice.
const HIDDEN: &str = "rmh-resume-hidden";
const OFF: &str = "data-resume-off";

pub fn attach(held: &Feed) {
    if member().is_none() {
        return;
    }
    listen(&held.root, "click", false, |event| match act(&event).as_deref() {
        Some("resume-hide") => hide_resume(),
        Some("qotd-hide") => {
            let card = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("[data-qotd]").ok()?);
            if let Some(card) = card {
                storage::write(&asked(&card), "1");
                card.remove();
            }
        }
        _ => {}
    });
    when_idle(question);
}

fn hide_resume() {
    let page = document().document_element();
    let Some(rail) = page.as_ref().and_then(|page| find::<Element>(page, "[data-home-resume]")) else { return };
    let words = |name: &str| rail.get_attribute(name).unwrap_or_default();
    let off = |on: bool| {
        if let Some(page) = document().document_element() {
            set_attr(&page, OFF, on.then_some(""));
        }
        storage::write_json(HIDDEN, &on);
    };
    off(true);
    Toast::new(Kind::Plain, words("data-hidden")).action(words("data-undo"), move || off(false)).show();
}

/// Where a reader's "not today" to this question is kept.
fn asked(card: &Element) -> String {
    ["qotd-dismissed:", &card.get_attribute("data-qotd").unwrap_or_default()].concat()
}

/// Some way down For you and never first: what comes after the page may only move what is below the fold.
fn question() {
    spawn_local(async move {
        let Ok(html) = api::part("/api/rs/qotd").await else { return };
        let Some(card) = build(&html).filter(|card| storage::read(&asked(card)).is_none()) else { return };
        let Some(feed) = feed().filter(|feed| !feed.following.get()) else { return };
        let after = 4 + (js_sys::Math::random() * 9.0) as u32;
        let rows = find::<Element>(&feed.posts, "[role=feed]").map(|list| list.children());
        let Some(row) = rows.and_then(|rows| rows.item(after.min(rows.length().saturating_sub(1)))) else { return };
        let _ = card.class_list().add_1("arrive");
        let _ = row.after_with_node_1(&card);
    });
}
