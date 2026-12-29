//! The vending machine of /store: codes typed or pressed, the shelves' filter and order, an item's dialog, buying,
//! equipping and the tray. The server draws every slot; a change of shelves or a purchase asks it again.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Serialize;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent};

use super::dom::{act, all, esc, find, focus, set_attr, set_style};
use super::motion::motion_still;
use super::{api, document, listen, storage, window};

#[path = "store_market.rs"]
mod market;
#[path = "store_rooms.rs"]
mod rooms;
use crate::calc::store::slot;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

#[derive(Default)]
struct Machine {
    /// The code being typed.
    typed: String,
    /// The slot locked in front (its item or listing id); a pointed-at one is only previewed.
    chosen: Option<String>,
    show: String,
    sort: String,
    /// The last thing bought, lying in the tray.
    got: Option<Got>,
    /// What is picked for the daily bundle, and the key its purchase is sent under.
    bundle: Vec<String>,
    bundle_key: String,
}

#[derive(Clone)]
struct Got {
    id: String,
    kind: String,
    /// Its button in the tray.
    html: String,
}

type State = Rc<RefCell<Machine>>;

#[derive(Serialize)]
struct Buy<'a> {
    #[serde(rename = "itemId")]
    item_id: &'a str,
}

#[derive(Serialize)]
struct Equip<'a> {
    #[serde(rename = "itemId")]
    item_id: &'a str,
    equipped: bool,
}

#[derive(Serialize)]
struct Wish<'a> {
    #[serde(rename = "entityType")]
    entity_type: &'a str,
    #[serde(rename = "entityId")]
    entity_id: &'a str,
}

pub fn attach() {
    let Some(root) = document().query_selector(".store").ok().flatten() else { return };
    let state = State::default();
    state.borrow_mut().show = "all".into();
    state.borrow_mut().sort = "rarity".into();
    let (at, machine) = (root.clone(), state.clone());
    listen(&root, "click", false, move |event| clicked(&at, &machine, &event));
    let (at, machine) = (root.clone(), state.clone());
    listen(&root, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        if select.has_attribute("data-show") {
            machine.borrow_mut().show = select.value();
        } else if select.has_attribute("data-sort") {
            machine.borrow_mut().sort = select.value();
        } else {
            return market::changed(&at, &machine, &select);
        }
        arrange(&at, &machine);
    });
    // Pointed at or focused, a slot stands in front; leaving the shelves puts the chosen one back.
    for name in ["pointermove", "focusin"] {
        let at = root.clone();
        listen(&root, name, false, move |event| preview(&at, &event));
    }
    let at = root.clone();
    listen(&root, "input", false, {
        let machine = state.clone();
        move |event| {
            let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
            if field.class_list().contains("store-code-field") {
                let code = field.value().trim().to_ascii_uppercase();
                press_code(&at, &machine, code);
            }
        }
    });
    let at = root.clone();
    listen(&root, "submit", false, {
        let machine = state.clone();
        move |event| {
            event.prevent_default();
            let form = event.target().and_then(|t| t.dyn_into::<Element>().ok());
            match form.filter(|f| f.class_list().contains("store-look-form")) {
                Some(form) => rooms::save(&at, &machine, &form),
                None => press(&at, &machine, "ok"),
            }
        }
    });
    reveal(&root);
    rooms::attach(&root, &state);
    let at = root.clone();
    listen(&window(), "keydown", true, move |event| typed(&at, &state, &event));
}

fn part<T: JsCast>(root: &Element, selector: &str) -> Option<T> {
    find::<T>(root, selector)
}

fn clicked(root: &Element, state: &State, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if rooms::clicked(root, state, &target) {
        return;
    }
    let near = |selector: &str| target.closest(selector).ok().flatten();
    // A wish pressed on a daily tile.
    if let Some(button) = near(".store-daily [data-act='wish']") {
        let id = button.closest(".store-daily").ok().flatten().and_then(|t| t.get_attribute("data-item"));
        return wish(&button, &id.unwrap_or_default());
    }
    if let Some(cat) = near(".store-cat") {
        event.prevent_default();
        let kind = cat.get_attribute("data-kind").unwrap_or_default();
        state.borrow_mut().typed.clear();
        let (root, state) = (root.clone(), state.clone());
        spawn_local(async move {
            if load(&root, &state, &format!("kind={kind}")).await
                && let Some(cat) = part::<Element>(&root, &format!(r#".store-cat[data-kind="{kind}"]"#))
            {
                focus(&cat);
            }
        });
    } else if let Some(button) = near(".store-slot") {
        // The first press stands it in front, the next opens it.
        if button.has_attribute("data-chosen") {
            open_slot(root, state, &button);
        } else {
            lock(root, state, &button);
        }
    } else if let Some(front) = near(".store-front[data-front]")
        && let Some(what) = near("[data-act]").and_then(|b| b.get_attribute("data-act"))
        && !what.starts_with("tray-")
    {
        let id = front.get_attribute("data-front").unwrap_or_default();
        let Some(slot) = slot_of(root, &id) else { return };
        if what == "details" {
            open_slot(root, state, &slot);
        } else if slot.has_attribute("data-listing") {
            market::act_on(root, state, None, &front, &slot, &what);
        } else {
            on_item(root, state, None, &front, &slot, &what);
        }
    } else if let Some(button) = near("[data-act]") {
        match button.get_attribute("data-act").as_deref() {
            Some("show-all") => {
                state.borrow_mut().show = "all".into();
                arrange(root, state);
            }
            Some("sell") => market::sell(root, state),
            Some("tray-equip") => tray_equip(root, state, &button),
            Some("tray-view") => tray_view(root, state),
            _ => {}
        }
    }
}

/// The drawer `query` names (`kind=…` or `tab=…`), drawn by the server, in place of the machine that is there.
async fn load(root: &Element, state: &State, query: &str) -> bool {
    let Some(body) = part::<Element>(root, ".store-body") else { return false };
    set_attr(&body, "aria-busy", Some("true"));
    match api::part(&format!("/api/rs/store?{query}")).await {
        Ok(html) => {
            // The field is drawn again with the drawer; keys being typed into it stay there.
            let typing = document().active_element().is_some_and(|e| e.class_list().contains("store-code-field"));
            body.set_outer_html(&html);
            if typing && let Some(field) = part::<HtmlInputElement>(root, ".store-code-field") {
                field.set_value(&state.borrow().typed);
                let _ = field.focus();
            }
            // A storefront keeps its own address.
            if !query.starts_with("seller=") {
                let _ = window().history().and_then(|h| {
                    h.replace_state_with_url(&h.state().unwrap_or(JsValue::NULL), "", Some(&format!("?{query}")))
                });
            }
            arrange(root, state);
            tray(root, state);
            reveal(root);
            let chosen = state.borrow().chosen.clone();
            if let Some(slot) = chosen.and_then(|id| slot_of(root, &id)) {
                lock(root, state, &slot);
            }
            true
        }
        Err(_) => {
            set_attr(&body, "aria-busy", None);
            toast::error(use_t("site").s("store-machine-stuck", "That did not load. Try again."));
            false
        }
    }
}

fn id_of(slot: &Element) -> String {
    slot.get_attribute("data-item").or_else(|| slot.get_attribute("data-listing")).unwrap_or_default()
}

fn slot_of(root: &Element, id: &str) -> Option<Element> {
    part::<Element>(root, &format!(r#".store-slot[data-item="{id}"], .store-slot[data-listing="{id}"]"#))
}

/// Puts a slot's item in front, huge.
fn stand(root: &Element, slot: &Element) {
    let id = id_of(slot);
    let Some(front) = part::<Element>(root, ".store-front[data-front]") else { return };
    if front.get_attribute("data-front").as_deref() == Some(id.as_str()) {
        return;
    }
    set_attr(&front, "data-front", Some(&id));
    if let Some(place) = part::<Element>(&front, ".store-front__item") {
        let more = part::<Element>(&place, ".store-more").map(|b| b.outer_html()).unwrap_or_default();
        place.set_inner_html(&template(slot));
        copy_art(&place, slot);
        if let Some(actions) = part::<Element>(&place, ".store-actions") {
            let _ = actions.insert_adjacent_html("beforeend", &more);
        }
    }
    mark_tray(root);
    if let Some(price) = part::<Element>(&front, ".store-front__price") {
        price.set_inner_html(&part::<Element>(slot, ".store-tag").map(|t| t.inner_html()).unwrap_or_default());
    }
    if let Some(display) = part::<Element>(&front, ".store-lcd") {
        display.set_text_content(slot.get_attribute("data-code").as_deref());
        set_attr(&display, "data-long", None);
    }
}

/// The tray's item standing in front has its controls there already: the tray only says it dropped.
fn mark_tray(root: &Element) {
    let front = part::<Element>(root, ".store-front[data-front]").and_then(|f| f.get_attribute("data-front"));
    let got = part::<Element>(root, ".store-got").and_then(|g| g.get_attribute("data-id"));
    if let Some(tray) = part::<Element>(root, ".store-tray") {
        set_attr(&tray, "data-same", (got.is_some() && got == front).then_some(""));
    }
}

/// The current category in sight, where the row of them scrolls sideways.
fn reveal(root: &Element) {
    let Some(current) = part::<HtmlElement>(root, ".store-cat[aria-current]") else { return };
    let Some(row) = current.parent_element() else { return };
    let (chip, row_box) = (current.get_bounding_client_rect(), row.get_bounding_client_rect());
    let off = (chip.left() + chip.width() / 2.0) - (row_box.left() + row_box.width() / 2.0);
    if chip.left() < row_box.left() || chip.right() > row_box.right() {
        row.set_scroll_left(row.scroll_left() + off as i32);
    }
}

fn lock(root: &Element, state: &State, slot: &Element) {
    for old in all::<Element>(root, ".store-slot[data-chosen]") {
        set_attr(&old, "data-chosen", None);
        set_attr(&old, "aria-current", None);
    }
    set_attr(slot, "data-chosen", Some(""));
    set_attr(slot, "aria-current", Some("true"));
    state.borrow_mut().chosen = Some(id_of(slot));
    stand(root, slot);
}

fn preview(root: &Element, event: &Event) {
    // Movement, not "over": shelves drawn under a still mouse do not take the front. A finger does not preview.
    let pointer = js_sys::Reflect::get(event, &JsValue::from_str("pointerType")).ok().and_then(|v| v.as_string());
    if pointer.is_some_and(|kind| kind != "mouse") {
        return;
    }
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let slot = target.closest(".store-slot").ok().flatten();
    if let Some(slot) = slot {
        stand(root, &slot);
    } else if let Some(chosen) = part::<Element>(root, ".store-slot[data-chosen]") {
        stand(root, &chosen);
    }
}

fn shelf_kind(root: &Element) -> String {
    part::<Element>(root, ".store-body").and_then(|b| b.get_attribute("data-store")).unwrap_or_default()
}

/// The filter and the order (`shopView`), over the slots that are there.
fn arrange(root: &Element, state: &State) {
    let (show, sort) = {
        let machine = state.borrow();
        (machine.show.clone(), machine.sort.clone())
    };
    for (selector, value) in [("select[data-show]", &show), ("select[data-sort]", &sort)] {
        if let Some(select) = part::<HtmlSelectElement>(root, selector) {
            select.set_value(value);
        }
    }
    let Some(list) = part::<Element>(root, ".store-shelves") else { return };
    let mut slots: Vec<Element> = all(&list, ":scope > li");
    let number = |slot: &Element, name: &str| slot.get_attribute(name).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let place = |slot: &Element| {
        part::<Element>(slot, ".store-code").and_then(|c| c.text_content()).and_then(|c| c.get(1..)?.parse().ok())
    };
    slots.sort_by_cached_key(|s| {
        let (price, rank) = (number(s, "data-price"), number(s, "data-rank"));
        let n: i64 = place(s).unwrap_or(0);
        match sort.as_str() {
            "price_asc" => (price, rank, n),
            "price_desc" => (-price, -rank, n),
            _ => (rank, price, n),
        }
    });
    let mut count = 0;
    for slot in &slots {
        let owned = number(slot, "data-owned") == 1;
        let hidden = (show == "owned" && !owned) || (show == "unowned" && owned);
        set_attr(slot, "hidden", hidden.then_some(""));
        count += usize::from(!hidden);
        let _ = list.append_child(slot);
    }
    if let Some(body) = part::<Element>(root, ".store-body")
        && let Some(said) = part::<Element>(root, ".store-count")
    {
        let form = body.get_attribute(if count == 1 { "data-one" } else { "data-many" }).unwrap_or_default();
        said.set_text_content(Some(&form.replace("{{count}}", &count.to_string())));
    }
    for empty in all::<Element>(root, ".store-empty") {
        let mine = (empty.get_attribute("data-empty").as_deref() == Some("owned")) == (show == "owned");
        set_attr(&empty, "hidden", (count > 0 || !mine).then_some(""));
    }
}

/// Letters and figures typed at the machine, or anywhere no control has the keys.
fn typed(root: &Element, state: &State, event: &Event) {
    let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
    if key.ctrl_key() || key.meta_key() || key.alt_key() || event.default_prevented() {
        return;
    }
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let ours = target.tag_name() == "BODY" || target.id() == "main-content" || root.contains(Some(&target));
    if !ours || target.closest("input, select, textarea, [contenteditable]").ok().flatten().is_some() {
        return;
    }
    if shelf_kind(root).is_empty() {
        return;
    }
    let name = key.key();
    let typing = !state.borrow().typed.is_empty();
    let pressed = match name.as_str() {
        "Escape" if typing => "clear".to_owned(),
        "Backspace" if typing => "back".to_owned(),
        // On a button Enter presses that button.
        "Enter" if typing && target.closest("button, a").ok().flatten().is_none() => "ok".to_owned(),
        _ => {
            let mut chars = name.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else { return };
            let c = c.to_ascii_uppercase();
            // A figure alone is not the start of a code, so the site's own keys keep it.
            if !(('A'..='H').contains(&c) || (c.is_ascii_digit() && typing)) {
                return;
            }
            c.to_string()
        }
    };
    event.prevent_default();
    event.stop_propagation();
    press(root, state, &pressed);
}

fn press(root: &Element, state: &State, key: &str) {
    let code = {
        let mut machine = state.borrow_mut();
        match key {
            "clear" => machine.typed.clear(),
            "back" => {
                machine.typed.pop();
            }
            "ok" => {}
            _ if key.chars().all(|c| c.is_ascii_alphabetic()) => machine.typed = key.to_owned(),
            _ if !machine.typed.is_empty() && machine.typed.len() < 4 => machine.typed.push_str(key),
            _ => {}
        }
        machine.typed.clone()
    };
    if key == "ok" {
        // Opened here: a click made from inside the click listener would not be heard by it.
        if let Some(chosen) = part::<Element>(root, ".store-slot[data-chosen]") {
            open_slot(root, state, &chosen);
        }
        return;
    }
    if let Some(field) = part::<HtmlInputElement>(root, ".store-code-field") {
        field.set_value(&code);
    }
    seek(root, state, code);
}

/// The code typed into the field.
fn press_code(root: &Element, state: &State, code: String) {
    state.borrow_mut().typed = code.clone();
    seek(root, state, code);
}

fn seek(root: &Element, state: &State, code: String) {
    let letter = code.chars().next().map(|c| usize::from((c as u8).saturating_sub(b'A')));
    let kind = letter
        .and_then(|at| part::<Element>(root, &format!(".store-cat:nth-child({})", at + 1))?.get_attribute("data-kind"));
    match kind {
        Some(kind) if kind != shelf_kind(root) => {
            show_code(root, &code, false);
            let (root, state) = (root.clone(), state.clone());
            spawn_local(async move {
                state.borrow_mut().chosen = None;
                let typed = state.borrow().typed.clone();
                if load(&root, &state, &format!("kind={kind}")).await {
                    // A change of shelves drew a new field.
                    if let Some(field) = part::<HtmlInputElement>(&root, ".store-code-field") {
                        field.set_value(&typed);
                    }
                    choose(&root, &state);
                }
            });
        }
        _ => choose(root, state),
    }
}

/// Finds the slot the typed code names and brings it forward.
fn choose(root: &Element, state: &State) {
    let code = state.borrow().typed.clone();
    let found = slot(&code).and_then(|_| part::<Element>(root, &format!(r#".store-slot[data-code="{code}"]"#)));
    if let Some(button) = &found {
        if button.closest("li[hidden]").ok().flatten().is_some() {
            state.borrow_mut().show = "all".into();
            arrange(root, state);
        }
        lock(root, state, button);
        // Typed into the field, the keys stay there.
        let in_field = document().active_element().is_some_and(|e| e.class_list().contains("store-code-field"));
        if !in_field {
            focus(button);
        }
        let to = web_sys::ScrollIntoViewOptions::new();
        to.set_block(web_sys::ScrollLogicalPosition::Nearest);
        if motion_still() {
            to.set_behavior(web_sys::ScrollBehavior::Instant);
        }
        button.scroll_into_view_with_scroll_into_view_options(&to);
    }
    show_code(root, &code, found.is_some());
}

/// What the display reads while a code is half typed or names nothing.
fn show_code(root: &Element, code: &str, found: bool) {
    let Some(display) = part::<Element>(root, ".store-lcd") else { return };
    let none = !found && slot(code).is_some();
    let said = if code.is_empty() {
        let chosen = part::<Element>(root, ".store-slot[data-chosen]");
        chosen.and_then(|c| c.get_attribute("data-code")).unwrap_or_default()
    } else if found {
        code.to_owned()
    } else if none {
        display.get_attribute("data-none").unwrap_or_default().replace("{{code}}", code)
    } else {
        format!("{code}_")
    };
    set_attr(&display, "data-long", none.then_some(""));
    display.set_text_content(Some(&said));
}

fn template(button: &Element) -> String {
    button.next_element_sibling().map(|t| t.inner_html()).unwrap_or_default()
}

/// The slot's picture, or the art inside it, into the places of the dialog that show it again.
pub(super) fn copy_art(content: &Element, button: &Element) {
    let Some(good) = part::<Element>(button, ".store-good") else { return };
    for place in all::<Element>(content, "[data-copy]") {
        let whole = place.get_attribute("data-copy").as_deref() == Some("picture");
        let html = match good.first_element_child() {
            Some(picture) if !whole => picture.inner_html(),
            _ => good.inner_html(),
        };
        place.set_inner_html(&html);
    }
}

fn open_slot(root: &Element, state: &State, slot: &Element) {
    if slot.has_attribute("data-listing") {
        market::open(root, state, slot);
    } else {
        open(root, state, slot);
    }
}

fn open(root: &Element, state: &State, button: &Element) {
    let html = template(button);
    let mut look = Look::new(dialog::SM_MD);
    look.fullscreen = true;
    look.described = html.contains("data-dialog-description");
    let Some(dialog) = Dialog::open(look, &html, || {}) else { return };
    copy_art(dialog.content(), button);
    let (root, state, shown, button) = (root.clone(), state.clone(), dialog.clone(), button.clone());
    dialog.on("click", move |content, event| {
        let Some(what) = act(&event) else { return };
        on_item(&root, &state, Some(shown.clone()), content, &button, &what);
    });
}

/// A button of the shop's item, pressed in its dialog or in front.
fn on_item(root: &Element, state: &State, shown: Option<Dialog>, content: &Element, button: &Element, what: &str) {
    let Some(pressed) = find::<Element>(content, &format!("[data-act='{what}']")) else { return };
    let id = id_of(button);
    let kind = shelf_kind(root);
    match what {
        "buy" => buy(root, state, shown, &pressed, button, &kind, &id),
        "equip" | "unequip" => {
            set_attr(&pressed, "disabled", Some(""));
            let (root, state, equipped) = (root.clone(), state.clone(), what == "equip");
            state.borrow_mut().chosen = Some(id.clone());
            spawn_local(async move {
                if equip(&id, equipped).await && load(&root, &state, &format!("kind={kind}")).await {
                    if let Some(shown) = shown
                        && let Some(button) = slot_of(&root, &id)
                    {
                        shown.fill(&template(&button));
                        copy_art(shown.content(), &button);
                    }
                } else {
                    set_attr(&pressed, "disabled", None);
                }
            });
        }
        "wish" => wish(&pressed, &id),
        "theme" => theme(&pressed),
        _ => {}
    }
}

async fn equip(id: &str, equipped: bool) -> bool {
    let body = Equip { item_id: id, equipped };
    match api::send::<Value>("POST", "/api/shop/equip", &body).await {
        Ok(_) => true,
        Err(refused) => {
            toast::error(
                refused.message.unwrap_or_else(|| {
                    use_t("feed").s("shop-equip-failed", "That did not save. Try again.").to_owned()
                }),
            );
            false
        }
    }
}

async fn pause(ms: i32) {
    let promise = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    let _ = JsFuture::from(promise).await;
}

/// The purchase: the coil turns, the item drops and lies in the tray.
fn buy(
    root: &Element,
    state: &State,
    shown: Option<Dialog>,
    pressed: &Element,
    button: &Element,
    kind: &str,
    id: &str,
) {
    set_attr(pressed, "disabled", Some(""));
    set_attr(pressed, "aria-busy", Some("true"));
    let name = part::<Element>(button, ".store-name").and_then(|e| e.text_content()).unwrap_or_default();
    let picture = part::<Element>(button, ".store-good").map(|e| e.inner_html()).unwrap_or_default();
    let (root, state) = (root.clone(), state.clone());
    state.borrow_mut().chosen = Some(id.to_owned());
    let (pressed, button, kind, id) = (pressed.clone(), button.clone(), kind.to_owned(), id.to_owned());
    spawn_local(async move {
        let t = use_t("feed");
        if let Err(refused) = api::send::<Value>("POST", "/api/shop/purchase", &Buy { item_id: &id }).await {
            set_attr(&pressed, "disabled", None);
            set_attr(&pressed, "aria-busy", None);
            toast::error(refused.message.unwrap_or_else(|| t.s("purchase-failed", "Purchase failed").to_owned()));
            return;
        }
        if let Some(shown) = shown {
            shown.close();
        }
        toast::success(t.with("shop-bought", "Bought {{name}}", &[("name", &name)]));
        if !motion_still()
            && let Some(front) = part::<Element>(&root, ".store-front")
        {
            // It drops out of the front into the tray.
            stand(&root, &button);
            set_attr(&front, "data-vend", Some(""));
            pause(700).await;
        }
        let html = [
            r#"<span class="store-got" data-id=""#,
            &esc(&id),
            r#""><span class="store-good" aria-hidden="true">"#,
            &picture,
            r#"</span><span class="store-got__name">"#,
            &esc(&name),
            "</span></span>",
        ]
        .concat();
        state.borrow_mut().got = Some(Got { id: id.clone(), kind: kind.clone(), html });
        load(&root, &state, &format!("kind={kind}")).await;
        if let Some(hatch) = part::<Element>(&root, ".store-got") {
            set_attr(&hatch, "data-fresh", Some(""));
        }
        // On to what can be done with it: in front if it stands there, else in the tray.
        let selector = match part::<Element>(&root, ".store-tray[data-same]") {
            Some(_) => ".store-front .store-actions [data-act]",
            None => ".store-hatch button",
        };
        if let Some(next) = part::<Element>(&root, selector) {
            focus(&next);
        }
    });
}

/// Draws what lies in the tray, with what can be done with it.
fn tray(root: &Element, state: &State) {
    let Some(got) = state.borrow().got.clone() else { return };
    let (Some(tray), Some(hatch)) = (part::<Element>(root, ".store-tray"), part::<Element>(root, ".store-hatch"))
    else {
        return;
    };
    let word = |name: &str| esc(&tray.get_attribute(name).unwrap_or_default());
    let button = |what: &str, label: &str| {
        let class = Variant::Default.class(Size::Default);
        format!(
            r#"<button type="button" data-slot="button" data-variant="default" class="store-take {class}" data-act="{what}">{label}</button>"#
        )
    };
    let mut html = got.html.clone();
    // A site theme is applied from its dialog. An item whose shelf is not shown is equipped as it was bought.
    let selector = format!(r#".store-slot[data-item="{}"] .store-state[data-state="on"]"#, got.id);
    let on = part::<Element>(root, &selector).is_some();
    if got.kind != "SITE_THEME" && !on {
        html.push_str(&button("tray-equip", &word("data-equip")));
    }
    html.push_str(&button("tray-view", &word("data-view")));
    hatch.set_inner_html(&html);
    set_attr(&tray, "data-full", Some(""));
    mark_tray(root);
}

fn tray_equip(root: &Element, state: &State, pressed: &Element) {
    let Some(got) = state.borrow().got.clone() else { return };
    set_attr(pressed, "disabled", Some(""));
    let (root, state, pressed) = (root.clone(), state.clone(), pressed.clone());
    spawn_local(async move {
        if equip(&got.id, true).await {
            load(&root, &state, &format!("kind={}", got.kind)).await;
            if let Some(view) = part::<Element>(&root, ".store-hatch button") {
                focus(&view);
            }
        } else {
            set_attr(&pressed, "disabled", None);
        }
    });
}

fn tray_view(root: &Element, state: &State) {
    let Some(got) = state.borrow().got.clone() else { return };
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        if shelf_kind(&root) != got.kind && !load(&root, &state, &format!("kind={}", got.kind)).await {
            return;
        }
        if let Some(button) = part::<Element>(&root, &format!(r#".store-slot[data-item="{}"]"#, got.id)) {
            open(&root, &state, &button);
        }
    });
}

/// `useWishToggle`: shown at once, taken back if it does not save.
fn wish(button: &Element, id: &str) {
    if button.has_attribute("disabled") {
        return;
    }
    let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
    set_attr(button, "disabled", Some(""));
    swap_wish(button, on);
    let (button, id) = (button.clone(), id.to_owned());
    spawn_local(async move {
        let body = Wish { entity_type: "shop_item", entity_id: &id };
        let method = if on { "POST" } else { "DELETE" };
        let said = |name: &str| button.get_attribute(name).unwrap_or_default();
        if api::send::<Value>(method, "/api/wishlist", &body).await.is_err() {
            swap_wish(&button, !on);
            toast::error(said("data-failed"));
        } else if on {
            toast::success(said("data-added"));
        }
        set_attr(&button, "disabled", None);
    });
}

fn swap_wish(button: &Element, on: bool) {
    set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    if let Some(label) = find::<Element>(button, "[data-slot='button-label']") {
        let other = button.get_attribute("data-other").unwrap_or_default();
        set_attr(button, "data-other", label.text_content().as_deref());
        label.set_text_content(Some(&other));
    }
}

/// `SiteThemeApply`: the theme is this device's (`rmh-user-theme`), applied to the document as the theme store does.
fn theme(button: &Element) {
    let Some(theme) = button.get_attribute("data-theme").and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
        return;
    };
    let id = theme["id"].as_str().unwrap_or_default();
    let applied = storage::read_json::<Value>("rmh-user-theme").is_some_and(|t| t["id"] == id);
    let Some(html) = document().document_element() else { return };
    for (name, value) in theme["vars"].as_object().into_iter().flatten() {
        set_style(&html, name, value.as_str().filter(|_| !applied));
    }
    if applied {
        storage::remove("rmh-user-theme");
    } else {
        storage::write_json("rmh-user-theme", &theme);
    }
    let said = button.get_attribute(if applied { "data-removed" } else { "data-applied" }).unwrap_or_default();
    toast::success(said);
    if let Some(label) = find::<Element>(button, "[data-slot='button-label']") {
        let other = button.get_attribute("data-remove").unwrap_or_default();
        set_attr(button, "data-remove", label.text_content().as_deref());
        label.set_text_content(Some(&other));
    }
}
