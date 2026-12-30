//! The Games tab of /predictions (`PlayTab.tsx`): which game is on the table, and leaving one for another.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, HtmlButtonElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent, MutationObserver,
    MutationObserverInit,
};

use self::plinko::Plinko;
use self::session::Session;
use super::dom::{all, find, focus, set_attr, set_style};
use super::{api, document, listen};
use crate::calc::casino::{Game, outside};
use crate::calc::flaps::flaps;
use crate::i18n::use_t;

mod confetti;
mod morph;
mod plinko;
mod session;
mod wheel;

const GAMES: [&str; 5] = ["plinko", "blackjack", "holdem", "baccarat", "roulette"];
/// How often a visitor's list of open tables is asked for.
const ROOMS: Duration = Duration::from_secs(5);

enum Playing {
    Nothing,
    Table(Session),
    Plinko(Plinko),
    Watching,
}

struct Floor {
    page: Element,
    root: Element,
    playing: RefCell<Playing>,
    /// The countdowns' clock, or the visitor's asking.
    clock: RefCell<Option<IntervalHandle>>,
    /// Which choice the floor is on, so a late answer for another is dropped.
    choice: std::cell::Cell<u32>,
}

/// The balance in the page's head.
fn coins(page: &Element) -> i64 {
    find::<Element>(page, ".dep-balance").and_then(|b| b.get_attribute("data-coins")?.parse().ok()).unwrap_or(0)
}

/// The balance as the server or the hub has it: said, turned on its flaps, with the offer of more when it is low.
fn show_balance(page: &Element, coins: i64) {
    let Some(shown) = find::<Element>(page, ".dep-balance") else { return };
    let digits = coins.to_string();
    if shown.get_attribute("data-coins").as_deref() == Some(digits.as_str()) {
        return;
    }
    set_attr(&shown, "data-coins", Some(&digits));
    if let Some(words) = find::<Element>(&shown, ".sr-only") {
        words.set_text_content(Some(&[&digits, " ", use_t("c-rmhcoins").s("rmh-coins", "RMH Coins")].concat()));
    }
    if let Some(tiles) = find::<Element>(&shown, ".dep-flaps") {
        tiles.set_outer_html(&flaps(&digits));
    }
    if let Some(claim) = find::<Element>(page, "[data-act=claim]") {
        set_attr(&claim, "hidden", (coins >= 10).then_some(""));
    }
}

/// The invite's code, as `sanitizeLobbyCode` takes one.
fn invite() -> Option<String> {
    let search = window().location().search().ok()?;
    let code = web_sys::UrlSearchParams::new_with_str(&search).ok()?.get("lobby")?;
    let code = code.trim().to_owned();
    let first = code.chars().next()?;
    let fits = (3..=32).contains(&code.len())
        && first.is_ascii_alphanumeric()
        && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    fits.then_some(code)
}

impl Floor {
    fn leave(&self) {
        self.choice.set(self.choice.get().wrapping_add(1));
        if let Some(clock) = self.clock.borrow_mut().take() {
            clock.clear();
        }
        match std::mem::replace(&mut *self.playing.borrow_mut(), Playing::Nothing) {
            Playing::Table(session) => session.leave(),
            Playing::Plinko(plinko) => plinko.leave(),
            Playing::Nothing | Playing::Watching => {}
        }
    }

    fn play(self: &Rc<Self>, game: &str) {
        self.leave();
        let Some(panel) = find::<Element>(&self.root, "[role=tabpanel]") else { return };
        set_attr(&panel, "id", Some(&["rmhcoins-play-panel-", game].concat()));
        set_attr(&panel, "aria-labelledby", Some(&["rmhcoins-play-tab-", game].concat()));
        self.mark(game);
        if self.root.has_attribute("data-visitor") {
            return self.watch(game);
        }
        let Some(host) = find::<Element>(&panel, "[data-table]") else { return };
        // A new table is a new element: nothing of the last one is kept.
        host.set_inner_html("");
        let page = self.page.clone();
        let read: Rc<dyn Fn() -> i64> = Rc::new(move || coins(&page));
        let page = self.page.clone();
        let write: Rc<dyn Fn(i64)> = Rc::new(move |coins| show_balance(&page, coins));
        let playing = match Game::of(game) {
            Some(game) => {
                let session = Session::start(game, host, invite(), read, write);
                let ticking = session.clone();
                *self.clock.borrow_mut() =
                    set_interval_with_handle(move || ticking.tick(), Duration::from_millis(250)).ok();
                Playing::Table(session)
            }
            None => Playing::Plinko(Plinko::start(host, read, write)),
        };
        *self.playing.borrow_mut() = playing;
    }

    /// The strip as the choice stands.
    fn mark(&self, game: &str) {
        for (i, tab) in all::<Element>(&self.root, "[role=tab]").iter().enumerate() {
            let current = tab.get_attribute("data-game").as_deref() == Some(game);
            set_attr(tab, "aria-selected", Some(if current { "true" } else { "false" }));
            set_attr(tab, "tabindex", Some(if current { "0" } else { "-1" }));
            let _ = tab.class_list().toggle_with_force("text-site-text", current);
            let _ = tab.class_list().toggle_with_force("text-site-text-muted", !current);
            let Some(item) = tab.parent_element() else { continue };
            set_attr(&item, "data-tab-active", Some(if current { "true" } else { "false" }));
            let _ = item.class_list().toggle_with_force("after:opacity-100", current);
            let _ = item.class_list().toggle_with_force("after:opacity-0", !current);
            if current && let Some(strip) = item.parent_element() {
                set_style(&strip, "--tab-i", Some(&i.to_string()));
            }
        }
    }

    /// A visitor reads the open tables; nothing of theirs connects.
    fn watch(self: &Rc<Self>, game: &str) {
        let solo = game == "plinko";
        for line in all::<Element>(&self.root, "[data-for]") {
            let show = (line.get_attribute("data-for").as_deref() == Some("solo")) == solo;
            set_attr(&line, "hidden", (!show).then_some(""));
        }
        *self.playing.borrow_mut() = Playing::Watching;
        let Some(list) = find::<Element>(&self.root, "[data-rooms]") else { return };
        set_attr(&list, "hidden", solo.then_some(""));
        let Some(body) = find::<Element>(&list, "[data-list]") else { return };
        if let Some(waiting) = find::<Element>(&list, "template") {
            body.set_inner_html(&waiting.inner_html());
        }
        if solo {
            return;
        }
        let (floor, game, choice) = (self.clone(), game.to_owned(), self.choice.get());
        let load = move || {
            let (floor, game, body) = (floor.clone(), game.clone(), body.clone());
            spawn_local(async move {
                let rooms = match api::get::<Value>("/api/casino/rooms").await {
                    Ok(answer) => answer[&game].as_array().cloned().unwrap_or_default(),
                    // A refusal leaves the last list; a dropped connection empties it.
                    Err(error) if error.status == 0 => Vec::new(),
                    Err(_) => return,
                };
                if floor.choice.get() == choice {
                    morph::morph(&body, &outside::rooms(&rooms));
                }
            });
        };
        load();
        *self.clock.borrow_mut() = set_interval_with_handle(load, ROOMS).ok();
    }

    fn press(self: &Rc<Self>, target: &Element) {
        if let Ok(Some(tab)) = target.closest("[role=tab][data-game]") {
            let game = tab.get_attribute("data-game").unwrap_or_default();
            if tab.get_attribute("aria-selected").as_deref() != Some("true") {
                self.play(&game);
            }
            return;
        }
        if let Ok(Some(copy)) = target.closest("[data-invite]") {
            return self.copy_invite(&copy.get_attribute("data-invite").unwrap_or_default());
        }
        let Ok(Some(button)) = target.closest("button[data-press]") else { return };
        if button.unchecked_ref::<HtmlButtonElement>().disabled() {
            return;
        }
        let act = button.get_attribute("data-press").unwrap_or_default();
        match &*self.playing.borrow() {
            Playing::Table(session) => session.press(&act),
            Playing::Plinko(plinko) => plinko.press(&act),
            Playing::Nothing | Playing::Watching => {}
        }
    }

    /// `casinoTablePath` with the code: the tab, the game and the table.
    fn copy_invite(&self, code: &str) {
        let Playing::Table(_) = &*self.playing.borrow() else { return };
        let game =
            find::<Element>(&self.root, "[role=tab][aria-selected=true]").and_then(|t| t.get_attribute("data-game"));
        let origin = window().location().origin().unwrap_or_default();
        let code = String::from(js_sys::encode_uri_component(code));
        super::post::copy(
            &[&origin, "/predictions?tab=games&game=", game.as_deref().unwrap_or_default(), "&lobby=", &code].concat(),
        );
    }

    fn typed(&self, target: &Element) {
        let Some(name) = target.get_attribute("data-field") else { return };
        let value = match target.dyn_ref::<HtmlSelectElement>() {
            Some(select) => select.value(),
            None => target.unchecked_ref::<HtmlInputElement>().value(),
        };
        match &*self.playing.borrow() {
            Playing::Table(session) => session.field(&name, &value),
            Playing::Plinko(plinko) => plinko.typed(&value),
            Playing::Nothing | Playing::Watching => {}
        }
    }

    /// Arrows, Home and End move along the strip and choose, as the kit's tabs do.
    fn key(self: &Rc<Self>, event: &KeyboardEvent) {
        let Some(tab) =
            event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[role=tab][data-game]").ok()?)
        else {
            return;
        };
        let at = tab.get_attribute("data-game").and_then(|g| GAMES.iter().position(|&x| x == g)).unwrap_or(0);
        let rtl = document().document_element().is_some_and(|d| d.get_attribute("dir").as_deref() == Some("rtl"));
        let step = |by: usize| (at + by) % GAMES.len();
        let next = match event.key().as_str() {
            "ArrowRight" => step(if rtl { GAMES.len() - 1 } else { 1 }),
            "ArrowLeft" => step(if rtl { 1 } else { GAMES.len() - 1 }),
            "ArrowDown" => step(1),
            "ArrowUp" => step(GAMES.len() - 1),
            "Home" => 0,
            "End" => GAMES.len() - 1,
            _ => return,
        };
        event.prevent_default();
        self.play(GAMES[next]);
        if let Some(tab) = find::<Element>(&self.root, &["[role=tab][data-game=", GAMES[next], "]"].concat()) {
            focus(&tab);
        }
    }
}

pub fn attach() {
    let Some(root) = document().query_selector("[data-casino]").ok().flatten() else { return };
    let Some(page) = root.closest(".dep-page").ok().flatten() else { return };
    // A table's socket is not something to come back to: the page is loaded again.
    set_attr(&root, "data-no-keep", Some(""));
    let floor = Rc::new(Floor {
        page,
        root,
        playing: RefCell::new(Playing::Nothing),
        clock: RefCell::default(),
        choice: std::cell::Cell::new(0),
    });
    let clicks = floor.clone();
    listen(&floor.root, "click", false, move |event| {
        if let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
            clicks.press(&target);
        }
    });
    for name in ["input", "change"] {
        let typing = floor.clone();
        listen(&floor.root, name, false, move |event| {
            if let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
                typing.typed(&target);
            }
        });
    }
    let leaving = floor.clone();
    listen(&floor.root, "focusout", false, move |event| {
        let field = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.get_attribute("data-field"));
        if field.as_deref() == Some("stake")
            && let Playing::Plinko(plinko) = &*leaving.playing.borrow()
        {
            // After what was pressed to leave the field, so a drop is not asked for on a board drawn anew under it.
            let plinko = plinko.clone();
            set_timeout(move || plinko.left_field(), Duration::from_millis(0));
        }
    });
    let keys = floor.clone();
    listen(&floor.root, "keydown", false, move |event| keys.key(event.unchecked_ref()));
    // Leaving the page is getting up from the table.
    let gone = floor.clone();
    listen(&document(), "rmh:leave", false, move |_| gone.leave());
    // Coins claimed in the head of the page open what needed them.
    let watched = floor.clone();
    let changed = Closure::<dyn FnMut(JsValue, JsValue)>::new(move |_, _| {
        let playing = watched.playing.try_borrow();
        if let Ok(playing) = playing {
            match &*playing {
                Playing::Table(session) => session.draw(),
                Playing::Plinko(plinko) => plinko.draw(),
                Playing::Nothing | Playing::Watching => {}
            }
        }
    });
    if let Some(balance) = find::<Element>(&floor.page, ".dep-balance")
        && let Ok(observer) = MutationObserver::new(changed.into_js_value().unchecked_ref())
    {
        let options = MutationObserverInit::new();
        options.set_attributes(true);
        let _ = observer.observe_with_options(&balance, &options);
    }
    let game = floor.root.get_attribute("data-casino").unwrap_or_default();
    floor.play(&game);
}
