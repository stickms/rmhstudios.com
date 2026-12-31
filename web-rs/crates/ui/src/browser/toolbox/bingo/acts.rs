//! What can be done with a whole set, from its tile and from its page (`use-set-actions.ts`), and the menu that offers it
//! (`BingoSetMenu`). Each says so when it could not be done.
//! Its words are those of `use_t("toolbox")`, through `Ctx`: the build reads this line to carry them.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use super::store;
use crate::address::segment;
use crate::browser::dom::{self, set_attr};
use crate::browser::{api, lazy, listen, menu, stay};
use crate::calc::placement::{Align, Side};
use crate::calc::tool::bingo::view::Ctx;
use crate::calc::tool::bingo::{self as cards, Setup};
use crate::icons::{Icon, markup};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

pub const SETS: &str = "/api/toolbox/bingo-sets";
/// Where a sentence waits for the next page.
const LEFT: &str = "rmh.bingo.said";

pub fn set_path(id: &str) -> String {
    [SETS, "/", &segment(id)].concat()
}

pub fn address(c: &Ctx, id: &str) -> String {
    [c.home.as_str(), "/", id].concat()
}

fn session_storage() -> Option<web_sys::Storage> {
    window().session_storage().ok().flatten()
}

/// Says what the page before this one had to say.
pub fn say_what_was_left() {
    if let Some(storage) = session_storage()
        && let Ok(Some(words)) = storage.get_item(LEFT)
    {
        let _ = storage.remove_item(LEFT);
        toast::success(words);
    }
}

/// A new set, on the account when there is one and on this device otherwise.
pub async fn add(c: &Ctx, setup: &Setup) -> Option<String> {
    if !c.session {
        let id = store::add(setup);
        if id.is_none() {
            toast::error(c.t.s("bingo-device-full", "This device has no room for another set. Delete one first."));
        }
        return id;
    }
    match api::send::<Value>("POST", SETS, &json!({ "setup": setup })).await {
        Ok(answer) => answer["id"].as_str().map(str::to_owned),
        Err(error) => {
            toast::error(if error.status == 409 {
                c.t.s("bingo-account-full", "Your account has no room for another set. Delete one first.")
            } else {
                c.t.s("bingo-add-failed", "The set could not be made. Try again shortly.")
            });
            None
        }
    }
}

pub async fn create(c: &Ctx, setup: Setup) -> bool {
    let mut words = crate::browser::toolbox::kit::random_word;
    let seed = cards::new_seed(&mut words);
    let Some(id) = add(c, &Setup { seed, ..setup }).await else { return false };
    stay::go(&address(c, &id));
    true
}

/// The same cards under a new name, the copier's own.
pub async fn copy_of(c: &Ctx, setup: &Setup) {
    let name = c.name(&setup.title);
    let title = c.t.with("bingo-copy-of", "Copy of {{name}}", &[("name", &name)]);
    let copy = Setup { title: cards::cut(&title, cards::TITLE_MAX), ..setup.clone() };
    let Some(id) = add(c, &copy).await else { return };
    if let Some(storage) = session_storage() {
        let _ = storage.set_item(LEFT, c.t.s("bingo-copied", "You are now in your own copy"));
    }
    stay::go(&address(c, &id));
}

pub async fn copy(c: &Ctx, id: &str) {
    let setup = if cards::is_device(id) {
        store::set(id).map(|set| set.setup)
    } else {
        match api::get::<Value>(&set_path(id)).await {
            Ok(answer) => answer["set"].get("setup").map(cards::parse_setup),
            Err(_) => {
                toast::error(c.t.s("bingo-open-failed", "The set could not be opened. Try again shortly."));
                None
            }
        }
    };
    if let Some(setup) = setup {
        copy_of(c, &setup).await;
    }
}

/// Moves sets from this device to the account. Answers with the last one's new id.
pub async fn keep(c: &Ctx, ids: &[String]) -> Option<String> {
    let mut last = None;
    for id in ids {
        let Some(set) = store::set(id) else { continue };
        last = Some(add(c, &set.setup).await?);
        store::delete(id);
    }
    last
}

async fn sure(question: Confirm) -> bool {
    match lazy::confirm(question).await {
        Ok(answer) => answer.await,
        Err(_) => false,
    }
}

/// Whether the set is gone.
pub async fn remove(c: &Ctx, id: &str, title: &str) -> bool {
    let device = cards::is_device(id);
    let name = c.name(title);
    let about = if device {
        c.t.s("bingo-delete-device", "It is only on this device, so it cannot be brought back.")
    } else {
        c.t.s(
            "bingo-delete-shared",
            "It goes for everyone it is shared with, its links stop working, and it cannot be brought back.",
        )
    };
    let question = Confirm {
        title: c.t.with("bingo-delete-ask", "Delete \"{{name}}\"?", &[("name", &name)]).into_owned(),
        description: Some(about.to_owned()),
        confirm_label: Some(c.t.s("bingo-delete", "Delete set").to_owned()),
        danger: true,
        ..Confirm::default()
    };
    if !sure(question).await {
        return false;
    }
    if device {
        store::delete(id);
        return true;
    }
    let gone = api::act::<Value>("DELETE", &set_path(id)).await.is_ok();
    if !gone {
        toast::error(c.t.s("bingo-delete-failed", "The set could not be deleted. Try again shortly."));
    }
    gone
}

/// Whether the member is off the set.
pub async fn leave(c: &Ctx, id: &str, title: &str) -> bool {
    let Some(me) = crate::browser::member() else { return false };
    let name = c.name(title);
    let question = Confirm {
        title: c.t.with("bingo-leave-ask", "Leave \"{{name}}\"?", &[("name", &name)]).into_owned(),
        description: Some(c.t.s("bingo-leave-note", "Its owner would have to invite you again.").to_owned()),
        confirm_label: Some(c.t.s("bingo-leave", "Leave set").to_owned()),
        ..Confirm::default()
    };
    if !sure(question).await {
        return false;
    }
    let off = api::send::<Value>("DELETE", &[set_path(id).as_str(), "/people"].concat(), &json!({ "userId": me }))
        .await
        .is_ok();
    if !off {
        toast::error(c.t.s("bingo-leave-failed", "You are still on the set. Try again shortly."));
    }
    off
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pick {
    Share,
    Copy,
    Report,
    Leave,
    Delete,
}

type Open = (menu::Open, HtmlElement, Element);
thread_local!(static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) });

pub fn close_menu() {
    if let Some((held, panel, trigger)) = OPEN.with(|open| open.borrow_mut().take()) {
        // Gone from the page before `held` hands focus back.
        panel.remove();
        drop(held);
        set_attr(&trigger, "aria-expanded", Some("false"));
    }
}

/// The set's menu by `anchor`, with what this visitor may do.
pub fn menu(c: &Ctx, anchor: &Element, picks: &[Pick], run: impl Fn(Pick) + 'static) {
    let again = OPEN.with(|open| open.borrow().as_ref().is_some_and(|(_, _, held)| held == anchor));
    close_menu();
    if again {
        return;
    }
    let rows: String = picks
        .iter()
        .map(|pick| {
            let (act, icon, words) = match pick {
                Pick::Share => ("share", Icon::UserPlus, c.t.s("bingo-share", "Share")),
                Pick::Copy => ("copy", Icon::Copy, c.t.s("bingo-make-copy", "Make a copy")),
                Pick::Report => ("report", Icon::Flag, c.t.s("bingo-report", "Report")),
                Pick::Leave => ("leave", Icon::LogOut, c.t.s("bingo-leave", "Leave set")),
                Pick::Delete => ("delete", Icon::Trash2, c.t.s("bingo-delete", "Delete set")),
            };
            let ink = if *pick == Pick::Delete { "text-site-danger" } else { "text-site-text" };
            format!(
                r#"<button data-menu-item="" data-slot="menu-item" role="menuitem" type="button" data-act="{act}" class="flex w-full min-h-11 items-center gap-2.5 px-4 py-2 text-start text-sm cursor-pointer hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle {ink}">{}<span class="min-w-0 flex-1">{}</span></button>"#,
                markup(icon, "h-4 w-4 shrink-0"),
                dom::esc(words)
            )
        })
        .collect();
    let html = format!(
        r#"<div role="menu" aria-label="{}" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="end" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-52" style="top:0;left:0;visibility:hidden">{rows}</div>"#,
        dom::esc(c.t.s("bingo-menu-panel", "Set actions"))
    );
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = menu::Options { side: Side::Bottom, align: Align::End, over: None, focus: true };
    let held = menu::open(panel.clone(), anchor.clone(), options, Rc::new(close_menu));
    set_attr(anchor, "aria-expanded", Some("true"));
    // The listener lives as long as the panel, which is removed on close.
    listen(&panel, "click", false, move |event| {
        let pick = match dom::act(&event).as_deref() {
            Some("share") => Pick::Share,
            Some("copy") => Pick::Copy,
            Some("report") => Pick::Report,
            Some("leave") => Pick::Leave,
            Some("delete") => Pick::Delete,
            _ => return,
        };
        event.stop_propagation();
        close_menu();
        run(pick);
    });
    OPEN.with(|open| *open.borrow_mut() = Some((held, panel, anchor.clone())));
}

pub fn report(id: &str) {
    crate::browser::fetch(lazy::report("bingo-set", id.to_owned()));
}
