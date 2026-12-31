//! What works on a deck's page and in its editor: the card forms, the list, the order, the people, the pace and the
//! dialogs. After a change the server draws the page again (`/api/rs/study-deck`) and the parts that changed are taken.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::{set_timeout, window};
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, HtmlAnchorElement, HtmlAudioElement, HtmlElement, HtmlInputElement, HtmlSelectElement,
    HtmlTextAreaElement, KeyboardEvent, PointerEvent,
};

use super::dom::{self, all, find, set_attr};
use super::post_menu::row;
use super::{api, deck_masks, deck_sound, document, lazy, listen, page_locale, stay, study};
use crate::calc::deck::{self, Note, Picture};
use crate::calc::deck_form::{self, button};
use crate::calc::deck_sound::Sound;
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{Confirm, Prompt};
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

struct Page {
    root: Element,
    deck: String,
    editor: bool,
    /// Cards whose delete waits on the Undo: the server has them still.
    pending: RefCell<Vec<String>>,
    suspended_only: Cell<bool>,
    tab: RefCell<String>,
    saving_order: Cell<bool>,
    order_again: Cell<bool>,
    /// What the typed import is checked against.
    typed: Cell<u32>,
    import: RefCell<Vec<Value>>,
    sound: RefCell<Option<(HtmlAudioElement, Element)>>,
    dragging: RefCell<Option<(Element, String)>>,
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

fn target_of(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn closest(element: &Element, selector: &str) -> Option<Element> {
    element.closest(selector).ok().flatten()
}

fn zone() -> String {
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    super::field(&format.resolved_options(), "timeZone").as_string().unwrap_or_else(|| "UTC".to_owned())
}

fn field_value(within: &Element, selector: &str) -> String {
    let Some(element) = find::<Element>(within, selector) else { return String::new() };
    value_of(&element)
}

fn value_of(element: &Element) -> String {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        String::new()
    }
}

fn set_value(element: &Element, value: &str) {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.set_value(value);
    } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.set_value(value);
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.set_value(value);
    }
}

fn enable(element: &Element, on: bool) {
    set_attr(element, "disabled", (!on).then_some(""));
}

/// One request: the answer, or the server's words.
async fn send(method: &str, path: &str, body: Option<Value>) -> Result<Value, Option<String>> {
    let answer = match body {
        Some(body) => api::send::<Value>(method, path, &body).await,
        None => api::act::<Value>(method, path).await,
    };
    answer.map_err(|e| e.message)
}

impl Page {
    fn api(&self, tail: &str) -> String {
        ["/api/study/decks/", &encoded(&self.deck), tail].concat()
    }

    fn home(&self) -> String {
        ["/study/", &encoded(&self.deck)].concat()
    }

    fn find(&self, selector: &str) -> Option<Element> {
        find::<Element>(&self.root, selector)
    }

    fn holder(&self) -> Option<Element> {
        self.find(if self.editor { "[data-deck-editor]" } else { "[data-deck-page]" })
    }
}

pub fn attach() {
    let Some(root) = document().query_selector(".dk-page").ok().flatten() else { return };
    let holder = find::<Element>(&root, "[data-deck-page], [data-deck-editor]");
    let Some(holder) = holder else { return };
    super::outbox::flush_left_over();
    let page = Rc::new(Page {
        deck: attr(&holder, "data-id"),
        editor: holder.has_attribute("data-deck-editor"),
        root,
        pending: RefCell::new(Vec::new()),
        suspended_only: Cell::new(false),
        tab: RefCell::new("cards".to_owned()),
        saving_order: Cell::new(false),
        order_again: Cell::new(false),
        typed: Cell::new(0),
        import: RefCell::new(Vec::new()),
        sound: RefCell::new(None),
        dragging: RefCell::new(None),
    });
    PREVIEWING.set(Some(Rc::downgrade(&page)));
    wire(&page);
    settle(&page);
    for select in all::<Element>(&page.root, "[data-lang] option") {
        name_language(&select);
    }
    // The server counted the pace and the day's cards in UTC.
    if !page.editor && zone() != "UTC" && page.find(".dk-stats, [data-pace]").is_some() {
        redraw(&page, &["side"]);
    }
}

fn name_language(option: &Element) {
    let tag = attr(option, "value");
    if tag.is_empty() {
        return;
    }
    let constructor = super::field(&super::field(&window(), "Intl"), "DisplayNames");
    let Ok(constructor) = constructor.dyn_into::<js_sys::Function>() else { return };
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"type".into(), &"language".into());
    let locales = js_sys::Array::of1(&page_locale().code.into());
    let Ok(names) = js_sys::Reflect::construct(&constructor, &js_sys::Array::of2(&locales, &options)) else { return };
    let Ok(of) = super::field(&names, "of").dyn_into::<js_sys::Function>() else { return };
    if let Some(name) = of.call1(&names, &tag.into()).ok().and_then(|n| n.as_string()) {
        option.set_text_content(Some(&name));
    }
}

/// What the server's markup cannot say: applied at the start and after every redraw.
fn settle(page: &Rc<Page>) {
    filter(page);
    ends(page);
    show_tab(page, false);
    deck_sound::reveal(&page.root);
    for time in all::<Element>(&page.root, "time[data-at]") {
        if let Some(said) = api::moment(&attr(&time, "data-at"), page_locale().code) {
            time.set_text_content(Some(&said));
        }
    }
}

// ─── Drawn again ────────────────────────────────────────────────────────

/// Takes the named parts from the page as the server draws it now.
fn redraw(page: &Rc<Page>, parts: &'static [&'static str]) {
    let page = page.clone();
    spawn_local(async move {
        let mut path = ["/api/rs/study-deck?id=", &encoded(&page.deck), "&tz=", &encoded(&zone())].concat();
        if page.editor {
            path += "&edit=1";
        }
        let Ok(html) = api::part(&path).await else { return };
        let Ok(fresh) = document().create_element("div") else { return };
        fresh.set_inner_html(&html);
        if !page.root.is_connected() {
            return;
        }
        let at = document().active_element();
        let focused = in_use(&page);
        for name in parts {
            let selector = ["[data-part=", name, "]"].concat();
            let Some(old) = page.find(&selector) else { continue };
            let Some(new) = find::<Element>(&fresh, &selector) else {
                old.set_inner_html("");
                continue;
            };
            // A card being edited stays as it is, with what has been typed.
            for open in all::<Element>(&old, "li.dk-card") {
                if find::<Element>(&open, "form").is_none() {
                    continue;
                }
                let same = ["li.dk-card[data-id='", &attr(&open, "data-id"), "']"].concat();
                if let Some(there) = find::<Element>(&new, &same) {
                    let _ = there.replace_with_with_node_1(&open);
                }
            }
            old.set_inner_html("");
            while let Some(child) = new.first_child() {
                if old.append_child(&child).is_err() {
                    break;
                }
            }
        }
        for id in page.pending.borrow().iter() {
            if let Some(row) = page.find(&["li.dk-card[data-id='", id, "']"].concat()) {
                row.remove();
            }
        }
        if page.editor {
            keep_facts(&page, &fresh);
        }
        settle(&page);
        // Only a control that was drawn anew: one that stayed keeps the focus it has.
        let gone = at.is_some_and(|at| !at.is_connected());
        if let Some(element) = focused.filter(|_| gone).and_then(|selector| page.find(&selector)) {
            dom::focus(&element);
        }
    });
}

fn keep_facts(page: &Page, fresh: &Element) {
    let (Some(old), Some(new)) = (page.holder(), find::<Element>(fresh, "[data-deck-editor]")) else { return };
    for name in ["data-title", "data-about", "data-rows", "data-fronts"] {
        set_attr(&old, name, new.get_attribute(name).as_deref());
    }
    preview(page);
}

/// The control in use, as a selector that finds it again.
fn in_use(page: &Page) -> Option<String> {
    let at = document().active_element().filter(|at| page.root.contains(Some(at)))?;
    let act = at.get_attribute("data-act")?;
    let holder = closest(&at, "[data-id]").and_then(|h| h.get_attribute("data-id"));
    let holder = holder.filter(|id| *id != page.deck).map(|id| ["[data-id='", &id, "'] "].concat());
    Some([&holder.unwrap_or_default(), "[data-act='", &act, "']"].concat())
}

// ─── Wiring ─────────────────────────────────────────────────────────────

fn wire(page: &Rc<Page>) {
    let held = page.clone();
    listen(&page.root, "click", false, move |event| {
        let Some(pressed) = target_of(&event).and_then(|t| closest(&t, "[data-act]")) else { return };
        if !pressed.has_attribute("disabled") {
            press(&held, &pressed);
        }
    });
    let held = page.clone();
    listen(&page.root, "submit", false, move |event| {
        event.prevent_default();
        if let Some(form) = target_of(&event) {
            submit(&held, &form);
        }
    });
    let held = page.clone();
    listen(&page.root, "input", false, move |event| {
        if let Some(target) = target_of(&event) {
            input(&held, &target);
        }
    });
    let held = page.clone();
    listen(&page.root, "change", false, move |event| {
        if let Some(target) = target_of(&event) {
            change(&held, &target);
        }
    });
    // A selection made by mouse or keys decides whether there is something to hide.
    for name in ["keyup", "pointerup", "select"] {
        listen(&page.root, name, false, move |event| {
            if let Some(form) = target_of(&event).and_then(|t| closest(&t, ".dk-form")) {
                offer_deletion(&form);
            }
        });
    }
    let held = page.clone();
    listen(&page.root, "keydown", false, move |event| {
        if let Some(target) = target_of(&event) {
            key(&held, &target, event.unchecked_ref());
        }
    });
    for (name, commit) in
        [("pointerdown", false), ("pointermove", false), ("pointerup", true), ("pointercancel", false)]
    {
        listen(&page.root, name, false, move |event| {
            let Some(target) = target_of(&event) else { return };
            let pointer: &PointerEvent = event.unchecked_ref();
            match name {
                "pointerdown" => deck_masks::down(&target, pointer),
                "pointermove" => deck_masks::moved(&target, pointer),
                _ => deck_masks::up(&target, pointer, commit),
            }
        });
    }
    listen(&page.root, "focusin", false, |event| {
        if let Some(target) = target_of(&event) {
            deck_masks::focused(&target);
        }
    });
    listen(&window(), "pagehide", false, |_| deck_sound::cancel());
    if page.editor {
        wire_drag(page);
    }
}

fn press(page: &Rc<Page>, pressed: &Element) {
    let act = attr(pressed, "data-act");
    match act.as_str() {
        "kind" => kind(pressed),
        "deletion" => deletion(pressed),
        "pick-picture" | "pick-file" => {
            let holder = closest(pressed, "[data-picture], .dk-import > div");
            if let Some(file) = holder.and_then(|h| find::<HtmlElement>(&h, "input[type=file]")) {
                file.click();
            }
        }
        "drop-picture" => {
            if let Some(holder) = closest(pressed, "[data-picture]") {
                put_picture(&holder, None);
            }
        }
        "cancel" => cancel(pressed),
        "add-mask" | "select-mask" | "mask-up" | "mask-down" | "mask-delete" => deck_masks::press(pressed),
        "record" | "stop-record" | "pick-sound" | "drop-sound" => {
            hush(page);
            deck_sound::press(pressed);
        }
        "zoom" => zoom(pressed),
        "sound" => sound(page, pressed),
        "move" => move_menu(page, pressed),
        "export" => export_menu(page, pressed),
        "report" => {
            let deck = page.deck.clone();
            spawn_local(async move {
                let _ = lazy::report("study-deck", deck).await;
            });
        }
        "delete-deck" => delete_deck(page),
        "accept" | "decline" => answer(page, pressed, act == "accept"),
        "link" => link(page, pressed),
        "updates" => updates(page),
        "reload" => redraw(page, &["side", "suggestions"]),
        "remove-editor" => remove_editor(page, pressed),
        "leave" => leave(page),
        "unrate" => rate(page, None),
        "filter" => {
            page.suspended_only.set(attr(pressed, "data-filter") == "suspended");
            filter(page);
        }
        "suspend" => suspend(page, pressed),
        "suggest" => suggest(pressed),
        "save-pace" | "save-date" => {
            if let Some(form) = closest(pressed, "form") {
                submit(page, &form);
            }
        }
        "clear-date" => pace(page, json!({ "testDate": null }), cleared_date()),
        "use-pace" => {
            let count: u32 = attr(pressed, "data-count").parse().unwrap_or(0);
            pace(page, json!({ "newPerDay": count }), paced_words(count));
        }
        "tab" => {
            *page.tab.borrow_mut() = attr(pressed, "data-tab");
            show_tab(page, false);
        }
        "go-import" => {
            "import".clone_into(&mut page.tab.borrow_mut());
            show_tab(page, true);
        }
        "up" | "down" => step(page, pressed, act == "up"),
        "edit" => edit(page, pressed),
        "delete" => delete_card(page, pressed),
        "history" => history(pressed),
        "switch" => flip(page, pressed),
        "import" => import(page, pressed),
        "accept-fix" => decide(page, pressed, json!({ "decision": "accept" })),
        "edit-fix" | "edit-cancel" => edit_fix(pressed, act == "edit-fix"),
        "decline-fix" => decline(page, pressed),
        "block-fix" => block(page, pressed),
        _ => {}
    }
}

fn submit(page: &Rc<Page>, form: &Element) {
    if form.class_list().contains("dk-form") {
        save_card(page, form);
    } else if form.has_attribute("data-invite-form") {
        invite(page, form);
    } else if form.has_attribute("data-pace") {
        let text = field_value(form, "[name=perDay]").trim().to_owned();
        let count = if text.is_empty() { None } else { text.parse::<u32>().ok().filter(|n| *n <= 200) };
        if text.is_empty() {
            pace(
                page,
                json!({ "newPerDay": null }),
                use_t("study-pace").s("saved-unpaced", "No daily limit").to_owned(),
            );
        } else if let Some(count) = count {
            pace(page, json!({ "newPerDay": count }), paced_words(count));
        }
    } else if form.has_attribute("data-pace-date") {
        let date = field_value(form, "[name=testDate]");
        if !date.is_empty() {
            let words = use_t("study-pace").s("saved-date", "Test date saved").to_owned();
            pace(page, json!({ "testDate": date }), words);
        }
    } else if form.has_attribute("data-settings") {
        save_settings(page, form);
    } else if form.has_attribute("data-edit") {
        let front = field_value(form, "[name=front]").trim().to_owned();
        let back = field_value(form, "[name=back]").trim().to_owned();
        let has_back = find::<Element>(form, "[name=back]").is_some();
        if front.is_empty() || (has_back && back.is_empty()) {
            return;
        }
        let mut edit = json!({ "front": front });
        if has_back {
            edit["back"] = Value::from(back);
        }
        decide(page, form, json!({ "decision": "accept", "edit": edit }));
    }
}

fn input(page: &Rc<Page>, target: &Element) {
    if deck_masks::input(target) {
    } else if target.has_attribute("data-transcript") {
        deck_sound::typed(target);
    } else if let Some(form) = closest(target, ".dk-form") {
        typed(&form, target);
    } else if target.has_attribute("data-paste") {
        preview_later(page);
    } else if let Some(form) = closest(target, "[data-settings]") {
        dirty(&form);
    } else if let Some(form) = closest(target, "[data-pace], [data-pace-date]") {
        let field = find::<Element>(&form, "input");
        let save = find::<Element>(&form, "[data-act^=save]");
        if let (Some(field), Some(save)) = (field, save) {
            let value = value_of(&field);
            let good = if attr(&field, "type") == "number" {
                value.trim().is_empty() || value.trim().parse::<u32>().is_ok_and(|n| n <= 200)
            } else {
                !value.is_empty()
            };
            set_attr(&field, "aria-invalid", (!good).then_some("true"));
            enable(&save, good && value != attr(&field, "data-was"));
        }
    }
}

fn change(page: &Rc<Page>, target: &Element) {
    if target.has_attribute("data-sound-file") {
        deck_sound::picked(target);
    } else if target.has_attribute("data-mask-mode") {
        deck_masks::input(target);
    } else if target.has_attribute("data-file") {
        upload(target);
    } else if target.has_attribute("data-import-file") {
        read_file(page, target);
    } else if target.has_attribute("data-separator") {
        preview(page);
    } else if attr(target, "name") == "stars" {
        rate(page, value_of(target).parse().ok());
    } else if let Some(form) = closest(target, "[data-settings]") {
        dirty(&form);
    }
}

fn key(page: &Rc<Page>, target: &Element, event: &KeyboardEvent) {
    deck_masks::key(target, event);
    // Enter in one of these fields does not add the card.
    if event.key() == "Enter" && (target.has_attribute("data-label") || target.has_attribute("data-transcript")) {
        event.prevent_default();
    }
    let pressed = event.key();
    if attr(target, "name") == "front" && pressed == "Enter" {
        let form = closest(target, ".dk-form");
        if form.is_some_and(|f| attr(&f, "data-kind") != "cloze") {
            event.prevent_default();
        }
    } else if target.get_attribute("role").as_deref() == Some("tab") {
        let tabs = all::<Element>(&page.root, "[role=tab]");
        let Some(at) = tabs.iter().position(|t| t == target) else { return };
        let ahead = if page_locale().dir() == "rtl" { "ArrowLeft" } else { "ArrowRight" };
        let to = match pressed.as_str() {
            "ArrowLeft" | "ArrowRight" if pressed == ahead => (at + 1) % tabs.len(),
            "ArrowLeft" | "ArrowRight" => (at + tabs.len() - 1) % tabs.len(),
            "Home" => 0,
            "End" => tabs.len() - 1,
            _ => return,
        };
        event.prevent_default();
        *page.tab.borrow_mut() = attr(&tabs[to], "data-tab");
        show_tab(page, false);
        dom::focus(&tabs[to]);
    }
}

// ─── The card form ──────────────────────────────────────────────────────

fn kind(pressed: &Element) {
    let Some(form) = closest(pressed, ".dk-form") else { return };
    let kind = attr(pressed, "data-kind");
    let cloze = kind == "cloze";
    let occlusion = kind == "occlusion";
    set_attr(&form, "data-kind", Some(&kind));
    for button in all::<Element>(&form, "[data-act=kind]") {
        set_attr(&button, "aria-pressed", Some(if attr(&button, "data-kind") == kind { "true" } else { "false" }));
    }
    if let Some(name) = find::<Element>(&form, "[data-front-name]") {
        let from = if cloze {
            "data-text"
        } else if occlusion {
            "data-prompt"
        } else {
            "data-front"
        };
        name.set_text_content(Some(&attr(&name, from)));
    }
    if let Some(name) = find::<Element>(&form, "[data-back-name]") {
        name.set_text_content(Some(&attr(&name, if occlusion { "data-note" } else { "data-back" })));
    }
    if let Some(front) = find::<Element>(&form, "[name=front]") {
        set_attr(&front, "rows", Some(if cloze { "4" } else { "1" }));
        set_attr(&front, "maxlength", Some(if cloze { "1000" } else { "500" }));
        let hint = if occlusion { attr(&front, "data-prompt") } else { String::new() };
        set_attr(&front, "placeholder", Some(&hint));
        typed(&form, &front);
    }
}

fn offer_deletion(form: &Element) {
    let area = find::<HtmlTextAreaElement>(form, "[name=front]");
    let button = find::<Element>(form, "[data-act=deletion]");
    let (Some(area), Some(button)) = (area, button) else { return };
    let start = area.selection_start().ok().flatten().unwrap_or(0) as usize;
    let end = area.selection_end().ok().flatten().unwrap_or(0) as usize;
    enable(&button, deck::wrap(&area.value(), start, end).is_some());
}

fn deletion(pressed: &Element) {
    let Some(form) = closest(pressed, ".dk-form") else { return };
    let Some(area) = find::<HtmlTextAreaElement>(&form, "[name=front]") else { return };
    let start = area.selection_start().ok().flatten().unwrap_or(0) as usize;
    let end = area.selection_end().ok().flatten().unwrap_or(0) as usize;
    let Some((text, from, to)) = deck::wrap(&area.value(), start, end) else { return };
    area.set_value(&text);
    let _ = area.focus();
    let _ = area.set_selection_range(from as u32, to as u32);
    typed(&form, &area);
}

/// The error under a form, shown or taken away.
fn complain(form: &Element, words: Option<&str>) {
    let Some(line) = find::<Element>(form, "[data-error]") else { return };
    line.set_text_content(words);
    set_attr(&line, "hidden", words.is_none().then_some(""));
}

fn checked(form: &Element) -> Result<(String, String), deck::CardError> {
    let kind = attr(form, "data-kind");
    let sides = deck::validate(&kind, &field_value(form, "[name=front]"), &field_value(form, "[name=back]"))?;
    if kind == "occlusion" {
        deck_masks::check(form)?;
    }
    Ok(sides)
}

/// The error under a form, said again after something other than a field changed it.
pub(super) fn recheck(form: &Element) {
    let cloze = attr(form, "data-kind") == "cloze";
    let shown = form.has_attribute("data-submitted") || (cloze && !field_value(form, "[name=front]").trim().is_empty());
    complain(form, checked(form).err().filter(|_| shown).map(deck_form::error_text).as_deref());
}

/// A cloze text is checked as it is typed; the others wait for the first try to save.
fn typed(form: &Element, target: &Element) {
    let cloze = attr(form, "data-kind") == "cloze";
    if let Some(holder) = find::<Element>(form, "[data-preview]") {
        let text = if cloze { field_value(form, "[name=front]") } else { String::new() };
        holder.set_inner_html(&deck_form::cloze_preview(&text));
    }
    offer_deletion(form);
    if target.has_attribute("data-alt") {
        set_attr(target, "aria-invalid", None);
    }
    recheck(form);
}

fn put_picture(holder: &Element, picture: Option<&Picture>) {
    let back = attr(holder, "data-picture") == "back";
    let parent = holder.parent_element();
    holder.set_outer_html(&deck_form::picture_field(back, picture));
    let Some(parent) = parent else { return };
    if !back && let Some(form) = closest(&parent, ".dk-form") {
        deck_masks::refresh(&form);
        recheck(&form);
    }
    let selector = ["[data-picture=", if back { "back" } else { "front" }, "] [data-act=pick-picture]"].concat();
    if let Some(pick) = find::<Element>(&parent, &selector) {
        dom::focus(&pick);
    }
}

/// The pictures a form holds: none for a side its kind takes none on; an error for one without a description.
fn pictures(form: &Element) -> Option<(Value, Value)> {
    let kind = attr(form, "data-kind");
    let mut found = [Value::Null, Value::Null];
    let mut good = true;
    for (at, side) in ["front", "back"].into_iter().enumerate() {
        if (kind == "cloze" && side == "front") || (kind == "occlusion" && side == "back") {
            continue;
        }
        let Some(holder) = find::<Element>(form, &["[data-picture=", side, "]"].concat()) else { continue };
        let url = attr(&holder, "data-url");
        if url.is_empty() {
            continue;
        }
        let alt = field_value(&holder, "[data-alt]");
        let missing = alt.trim().is_empty();
        if let Some(line) = find::<Element>(&holder, "[data-alt-error]") {
            set_attr(&line, "hidden", (!missing).then_some(""));
        }
        if let Some(field) = find::<Element>(&holder, "[data-alt]") {
            set_attr(&field, "aria-invalid", missing.then_some("true"));
        }
        good &= !missing;
        found[at] = json!({ "url": url, "alt": alt.trim() });
    }
    let [front, back] = found;
    good.then_some((front, back))
}

fn upload(input: &Element) {
    let Some(input) = input.dyn_ref::<HtmlInputElement>() else { return };
    let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
    let Some(holder) = closest(input, "[data-picture]") else { return };
    input.set_value("");
    let Some(pick) = find::<Element>(&holder, "[data-act=pick-picture]") else { return };
    enable(&pick, false);
    let alt = field_value(&holder, "[data-alt]");
    spawn_local(async move {
        let failed = use_t("card-images").s("upload-failed", "The picture could not be uploaded.");
        let Ok(data) = web_sys::FormData::new() else { return };
        let _ = data.append_with_blob("image", &file);
        let answer = api::raw("POST", "/api/study/card-images", Some(data.into()), &[], None).await;
        match answer {
            Ok(answer) if answer.ok() => {
                if let Some(url) = answer.body["url"].as_str().filter(|_| holder.is_connected()) {
                    // Replacing keeps the description already written.
                    put_picture(&holder, Some(&Picture { url: url.to_owned(), alt }));
                }
            }
            other => {
                enable(&pick, true);
                let said = other.ok().and_then(|a| a.body["error"].as_str().map(str::to_owned));
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
    });
}

fn save_card(page: &Rc<Page>, form: &Element) {
    if form.has_attribute("data-busy") {
        return;
    }
    set_attr(form, "data-submitted", Some(""));
    let checked = checked(form);
    complain(form, checked.clone().err().map(deck_form::error_text).as_deref());
    let held = pictures(form);
    let heard = deck_sound::values(form);
    let kind = attr(form, "data-kind");
    let unlabelled = if kind == "occlusion" { deck_masks::mark(form) } else { None };
    // The masks are drawn over the front picture: without one there is no card.
    let unpictured = kind == "occlusion" && held.as_ref().is_some_and(|(front, _)| front.is_null());
    let ((Ok((front, back)), Some((front_image, back_image))), Ok(heard), false) =
        ((checked, held), heard.clone(), unpictured)
    else {
        let bad = unlabelled
            .or_else(|| heard.err())
            .or_else(|| find::<Element>(form, "[aria-invalid=true]"))
            .or_else(|| find::<Element>(form, "[data-picture=front] [data-act=pick-picture]").filter(|_| unpictured))
            .or_else(|| find::<Element>(form, "[name=front]"));
        if let Some(bad) = bad {
            dom::focus(&bad);
        }
        return;
    };
    let mut body = json!({
        "kind": kind, "front": front, "back": back,
        "frontImage": front_image, "backImage": back_image,
    });
    if kind == "occlusion" {
        body["occlusion"] = deck_masks::value(form);
    }
    // Only the owner's form has sounds: an editor's says nothing of them, so they stay.
    if let Some((front_sound, back_sound)) = heard {
        body["frontSound"] = front_sound;
        body["backSound"] = back_sound;
    }
    let id = attr(form, "data-card");
    set_attr(form, "data-busy", Some(""));
    let save = find::<Element>(form, "[type=submit]");
    if let Some(save) = &save {
        enable(save, false);
    }
    let (page, form) = (page.clone(), form.clone());
    spawn_local(async move {
        let answer = if id.is_empty() {
            send("POST", &page.api(""), Some(body)).await
        } else {
            send("PATCH", &["/api/study/cards/", &encoded(&id)].concat(), Some(body)).await
        };
        set_attr(&form, "data-busy", None);
        if let Some(save) = &save {
            enable(save, true);
        }
        if answer.is_err() {
            // The draft stays, to be sent again.
            let t = use_t("study-editor");
            toast::error(if id.is_empty() {
                t.s("card-add-failed", "Could not add the card")
            } else {
                t.s("card-save-failed", "Could not save the card")
            });
            return;
        }
        if id.is_empty() {
            for area in all::<Element>(&form, "textarea") {
                set_value(&area, "");
            }
            for holder in all::<Element>(&form, "[data-picture]") {
                holder.set_outer_html(&deck_form::picture_field(attr(&holder, "data-picture") == "back", None));
            }
            set_attr(&form, "data-submitted", None);
            deck_masks::reset(&form);
            deck_sound::reset(&form);
            if let Some(front) = find::<Element>(&form, "[name=front]") {
                typed(&form, &front);
                dom::focus(&front);
            }
        } else {
            // The row shows its card again at once; the fresh list brings what was saved.
            cancel(&form);
        }
        redraw(&page, if page.editor { &["tabs", "count", "list"] } else { &["tools", "hero", "side", "cards"] });
    });
}

fn note_of(row: &Element) -> Option<Note> {
    serde_json::from_str(&attr(row, "data-json")).ok()
}

fn edit(page: &Rc<Page>, pressed: &Element) {
    let Some(row) = closest(pressed, "li.dk-card") else { return };
    let Some(note) = note_of(&row) else { return };
    let before: Vec<Element> = (0..row.children().length()).filter_map(|i| row.children().item(i)).collect();
    for child in &before {
        set_attr(child, "hidden", Some(""));
    }
    let uid = ["edit-", &note.id].concat();
    let (front_sound, back_sound): (Option<Sound>, Option<Sound>) =
        serde_json::from_str(&attr(&row, "data-sounds")).unwrap_or_default();
    let html = deck_form::form(&deck_form::Form {
        uid: &uid,
        note: Some(&note),
        submit: use_t("study-editor").s("save-card", "Save card"),
        kind: "",
        front_sound: front_sound.as_ref(),
        back_sound: back_sound.as_ref(),
        sounds: page.holder().is_some_and(|h| h.has_attribute("data-owner")),
    });
    if row.insert_adjacent_html("beforeend", &html).is_err() {
        return;
    }
    deck_sound::reveal(&row);
    if let Some(front) = find::<Element>(&row, "[name=front]") {
        dom::focus(&front);
    }
}

fn cancel(pressed: &Element) {
    let Some(row) = closest(pressed, "li.dk-card") else { return };
    if let Some(form) = find::<Element>(&row, "form") {
        deck_sound::leaving(&form);
        form.remove();
    }
    for child in (0..row.children().length()).filter_map(|i| row.children().item(i)) {
        set_attr(&child, "hidden", None);
    }
    if let Some(edit) = find::<Element>(&row, "[data-act=edit]") {
        dom::focus(&edit);
    }
}

// ─── Pictures and sounds ────────────────────────────────────────────────

fn zoom(pressed: &Element) {
    let Some(image) = find::<Element>(pressed, "img") else { return };
    let (src, alt) = (attr(&image, "src"), attr(&image, "alt"));
    let body = [
        r#"<h2 data-dialog-title class="t-body break-words" dir="auto">"#,
        &esc(&alt),
        r#"</h2><div class="flex min-h-0 justify-center overflow-auto rounded-site border border-site-border bg-site-bg-subtle"><img src=""#,
        &esc(&src),
        r#"" alt=""#,
        &esc(&alt),
        r#"" class="max-h-[75dvh] w-auto max-w-full object-contain"></div>"#,
    ]
    .concat();
    Dialog::open(Look { described: false, ..Look::new(dialog::PICTURE) }, &body, || {});
}

fn hush(page: &Page) {
    if let Some((audio, button)) = page.sound.take() {
        let _ = audio.pause();
        set_attr(&button, "aria-pressed", None);
        set_attr(&button, "aria-label", button.get_attribute("data-play").as_deref());
    }
}

fn sound(page: &Rc<Page>, button: &Element) {
    let playing = button.has_attribute("aria-pressed");
    hush(page);
    if playing {
        return;
    }
    let Ok(audio) = HtmlAudioElement::new_with_src(&attr(button, "data-url")) else { return };
    let held = page.clone();
    listen(&audio, "ended", false, move |_| hush(&held));
    set_attr(button, "aria-pressed", Some("true"));
    set_attr(button, "aria-label", button.get_attribute("data-stop").as_deref());
    let playing = audio.play();
    page.sound.replace(Some((audio, button.clone())));
    let held = page.clone();
    spawn_local(async move {
        let refused = match playing {
            Ok(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_err(),
            Err(_) => true,
        };
        if refused {
            hush(&held);
            toast::error(use_t("card-sound").s("play-failed", "The sound could not be played."));
        }
    });
}

async fn agreed(question: Confirm) -> bool {
    match lazy::confirm(question).await {
        Ok(asked) => asked.await,
        Err(_) => false,
    }
}

// ─── The deck ───────────────────────────────────────────────────────────

fn delete_deck(page: &Rc<Page>) {
    let question = Confirm {
        title: use_t("feed").s("delete-deck-confirm", "Delete this deck and all its cards?").to_owned(),
        danger: true,
        ..Confirm::default()
    };
    let page = page.clone();
    spawn_local(async move {
        if !agreed(question).await {
            return;
        }
        if send("DELETE", &page.api(""), None).await.is_ok() {
            stay::go("/study");
        }
    });
}

fn answer(page: &Rc<Page>, pressed: &Element, accept: bool) {
    let Some(line) = closest(pressed, "[data-invite]") else { return };
    if line.has_attribute("data-busy") {
        return;
    }
    set_attr(&line, "data-busy", Some(""));
    let page = page.clone();
    spawn_local(async move {
        match send("POST", &page.api("/invitation"), Some(json!({ "accept": accept }))).await {
            // What an invitation hides is more than a part: the page is read again.
            Ok(_) if accept => stay::go(&page.home()),
            Ok(_) => {
                if page.find("[data-part=cards]").is_some() {
                    line.remove();
                } else {
                    stay::go("/study");
                }
            }
            Err(said) => {
                set_attr(&line, "data-busy", None);
                let failed = use_t("deck-coeditors").s("answer-failed", "Could not answer the invitation");
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
    });
}

fn link(page: &Rc<Page>, pressed: &Element) {
    enable(pressed, false);
    let (page, pressed) = (page.clone(), pressed.clone());
    spawn_local(async move {
        let t = use_t("deck-updates");
        match send("POST", &page.api("/link-original"), None).await {
            Ok(answer) => {
                let linked = answer["linked"].as_u64().unwrap_or(0) as usize;
                toast::success(t.count(
                    "linked",
                    "Linked {{count}} card to the original",
                    "Linked {{count}} cards to the original",
                    linked,
                ));
                redraw(&page, &["hero", "notes", "cards"]);
            }
            Err(_) => {
                enable(&pressed, true);
                toast::error(t.s("link-failed", "Could not link this deck to the original"));
            }
        }
    });
}

fn move_menu(page: &Rc<Page>, trigger: &Element) {
    let (page, trigger) = (page.clone(), trigger.clone());
    spawn_local(async move {
        let t = use_t("deck-folders");
        let Ok(found) = api::get::<Value>("/api/study/folders").await else {
            toast::error(t.s("move-failed", "Could not move the deck"));
            return;
        };
        let now = attr(&trigger, "data-folder");
        let mut rows = String::new();
        let folders = found["folders"].as_array().cloned().unwrap_or_default();
        for folder in &folders {
            let id = folder["id"].as_str().unwrap_or_default();
            let check = (id == now).then_some(Icon::Check);
            rows += &row(&["to:", id].concat(), check, &esc(folder["name"].as_str().unwrap_or_default()), false);
        }
        rows += &row("to:", now.is_empty().then_some(Icon::Check), &esc(t.s("no-folder", "No folder")), false);
        rows += r#"<div role="separator" class="my-1 h-px bg-site-border"></div>"#;
        rows += &row("new", Some(Icon::FolderPlus), &esc(t.s("new-folder-item", "New folder…")), false);
        let held = page.clone();
        let button = trigger.clone();
        study::open_menu(&trigger, t.s("move-to-folder", "Move to folder"), &rows, move |act| {
            match act.strip_prefix("to:") {
                Some(to) if to != attr(&button, "data-folder") => {
                    move_to(held.clone(), button.clone(), to.to_owned());
                }
                Some(_) => {}
                None => new_folder(held.clone(), button.clone()),
            }
        });
    });
}

fn move_to(page: Rc<Page>, button: Element, folder: String) {
    spawn_local(async move {
        let to = if folder.is_empty() { Value::Null } else { Value::from(folder.clone()) };
        match send("PUT", &page.api("/folder"), Some(json!({ "folderId": to }))).await {
            Ok(_) => set_attr(&button, "data-folder", Some(&folder)),
            Err(_) => {
                toast::error(use_t("deck-folders").s("move-failed", "Could not move the deck"));
            }
        }
    });
}

fn new_folder(page: Rc<Page>, button: Element) {
    let t = use_t("deck-folders");
    let invalid = t.s("folder-name-invalid", "Use 1 to 40 characters");
    let name_of = |name: &str| name.split_whitespace().collect::<Vec<_>>().join(" ");
    let question = Prompt {
        title: t.s("new-folder-title", "New folder").to_owned(),
        label: Some(t.s("folder-name-label", "Folder name").to_owned()),
        confirm_label: Some(t.s("create-folder", "Create folder").to_owned()),
        validate: Some(Box::new(move |v: &str| {
            let length = v.split_whitespace().collect::<Vec<_>>().join(" ").chars().count();
            (!(1..=40).contains(&length)).then(|| invalid.to_owned())
        })),
        ..Prompt::default()
    };
    spawn_local(async move {
        let Ok(asked) = lazy::prompt(question).await else { return };
        let Some(name) = asked.await.map(|name| name_of(&name)).filter(|n| !n.is_empty()) else { return };
        // The refusal's code is the server's English: it is read before it is translated.
        let body = JsValue::from_str(&json!({ "name": name }).to_string());
        let headers = [("content-type", "application/json")];
        let answer = api::raw("POST", "/api/study/folders", Some(body), &headers, Some(60_000)).await;
        match answer {
            Ok(answer) if answer.ok() => {
                let id = answer.body["folder"]["id"].as_str().unwrap_or_default().to_owned();
                move_to(page, button, id);
            }
            other => {
                let said = other.ok().and_then(|a| a.body["error"].as_str().map(str::to_owned));
                toast::error(match said.as_deref() {
                    Some("Too many folders") => t.s("too-many-folders", "You can have up to 30 folders"),
                    Some("Name taken") => t.s("name-taken", "You already have a folder with that name"),
                    _ => t.s("move-failed", "Could not move the deck"),
                });
            }
        }
    });
}

// ─── Export ─────────────────────────────────────────────────────────────

fn notes(page: &Page) -> Vec<Note> {
    all::<Element>(&page.root, ".dk-cards > li.dk-card").iter().filter_map(note_of).collect()
}

fn export_menu(page: &Rc<Page>, trigger: &Element) {
    if notes(page).is_empty() {
        return;
    }
    let rows: String = ["tsv", "csv", "json"]
        .iter()
        .map(|format| {
            let label = [
                &esc(&attr(trigger, &["data-", format].concat())),
                r#" <span class="ms-auto text-xs text-site-text-muted">."#,
                format,
                "</span>",
            ]
            .concat();
            row(format, None, &label, false)
        })
        .collect();
    let page = page.clone();
    study::open_menu(trigger, &attr(trigger, "data-menu"), &rows, move |format| export(&page, &format));
}

fn export(page: &Page, format: &str) {
    let notes = notes(page);
    let Some(holder) = page.holder() else { return };
    let title = attr(&holder, "data-title");
    let (text, mime, extension) = match format {
        "tsv" => (deck::tsv(&notes), "text/tab-separated-values;charset=utf-8", "tsv"),
        "csv" => (deck::csv(&notes), "text/csv;charset=utf-8", "csv"),
        _ => (deck::json(&title, &attr(&holder, "data-about"), &notes), "application/json;charset=utf-8", "json"),
    };
    if write(&deck::filename(&title, extension), mime, &text).is_none() {
        return;
    }
    let skipped = if extension == "json" { 0 } else { deck::skipped(&notes) };
    if skipped > 0 {
        toast::info(use_t("occlusion-cards").count(
            "export-skipped-occlusion",
            "{{count}} picture-occlusion card was left out. Export as JSON to keep it.",
            "{{count}} picture-occlusion cards were left out. Export as JSON to keep them.",
            skipped,
        ));
    }
}

fn write(name: &str, mime: &str, text: &str) -> Option<()> {
    let kind = web_sys::BlobPropertyBag::new();
    kind.set_type(mime);
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&text.into()), &kind).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let link: HtmlAnchorElement = document().create_element("a").ok()?.dyn_into().ok()?;
    link.set_href(&url);
    link.set_download(name);
    document().body()?.append_child(&link).ok()?;
    link.click();
    link.remove();
    web_sys::Url::revoke_object_url(&url).ok()
}

// ─── Studying it ────────────────────────────────────────────────────────

fn filter(page: &Page) {
    let only = page.suspended_only.get();
    for button in all::<Element>(&page.root, "[data-act=filter]") {
        let on = (attr(&button, "data-filter") == "suspended") == only;
        set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
    }
    let mut shown = 0;
    for row in all::<Element>(&page.root, "[data-part=cards] .dk-cards > li") {
        let show = !only || row.has_attribute("data-suspended");
        shown += usize::from(show);
        set_attr(&row, "hidden", (!show).then_some(""));
    }
    if let Some(none) = page.find("[data-none-suspended]") {
        set_attr(&none, "hidden", (!only || shown > 0).then_some(""));
    }
}

fn suspend(page: &Rc<Page>, pressed: &Element) {
    let Some(id) = closest(pressed, "li[data-id]").map(|row| attr(&row, "data-id")) else { return };
    let on = !pressed.has_attribute("data-on");
    enable(pressed, false);
    let (page, pressed) = (page.clone(), pressed.clone());
    spawn_local(async move {
        let path = ["/api/study/cards/", &encoded(&id), "/suspend"].concat();
        match send("POST", &path, Some(json!({ "suspended": on }))).await {
            Ok(_) => redraw(&page, &["hero", "cards"]),
            Err(_) => {
                enable(&pressed, true);
                toast::error(use_t("study-queue").s("suspend-failed", "Could not change that card"));
            }
        }
    });
}

fn rate(page: &Rc<Page>, stars: Option<u8>) {
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("deck-ratings");
        let answer = match stars {
            Some(stars) => send("PUT", &page.api("/rating"), Some(json!({ "stars": stars }))).await,
            None => send("DELETE", &page.api("/rating"), None).await,
        };
        match answer {
            Ok(_) => {
                toast::success(if stars.is_some() {
                    t.s("rate-saved", "Rating saved")
                } else {
                    t.s("rate-removed", "Rating removed")
                });
            }
            Err(said) => {
                let failed = t.s("rate-failed", "Could not save your rating");
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
        redraw(&page, &["side"]);
    });
}

fn paced_words(count: u32) -> String {
    use_t("study-pace")
        .count("saved-paced", "{{count}} new card a day", "{{count}} new cards a day", count as usize)
        .into_owned()
}

fn cleared_date() -> String {
    use_t("study-pace").s("cleared-date", "Test date cleared").to_owned()
}

fn pace(page: &Rc<Page>, mut body: Value, done: String) {
    body["tz"] = Value::from(zone());
    let page = page.clone();
    spawn_local(async move {
        match send("PATCH", &page.api("/pace"), Some(body)).await {
            Ok(_) => {
                toast::success(done);
                redraw(&page, &["hero", "side"]);
            }
            Err(_) => {
                toast::error(use_t("study-pace").s("save-failed", "Could not save the pace"));
            }
        }
    });
}

// ─── Editors ────────────────────────────────────────────────────────────

fn invite(page: &Rc<Page>, form: &Element) {
    let handle = field_value(form, "[name=handle]").trim().to_owned();
    if handle.is_empty() || form.has_attribute("data-busy") {
        return;
    }
    set_attr(form, "data-busy", Some(""));
    let (page, form) = (page.clone(), form.clone());
    spawn_local(async move {
        let t = use_t("deck-coeditors");
        match send("POST", &page.api("/editors"), Some(json!({ "handle": handle }))).await {
            Ok(_) => {
                toast::success(t.s("invite-sent", "Invitation sent"));
                redraw(&page, &["side"]);
            }
            Err(said) => {
                let failed = t.s("invite-failed", "Could not send the invitation");
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
        set_attr(&form, "data-busy", None);
    });
}

fn remove_editor(page: &Rc<Page>, pressed: &Element) {
    let t = use_t("deck-coeditors");
    let name = attr(pressed, "data-name");
    let pending = attr(pressed, "data-status") != "accepted";
    let title = if pending {
        t.with("withdraw-title", "Withdraw the invitation to {{name}}?", &[("name", &name)])
    } else {
        t.with("remove-title", "Remove {{name}} as an editor?", &[("name", &name)])
    };
    let question = Confirm {
        title: title.into_owned(),
        description: (!pending).then(|| {
            t.s("remove-body", "The cards they wrote stay in the deck, and their study history stays theirs.")
                .to_owned()
        }),
        confirm_label: Some(if pending { t.s("withdraw", "Withdraw") } else { t.s("remove", "Remove") }.to_owned()),
        danger: !pending,
        ..Confirm::default()
    };
    let path = page.api(&["/editors/", &encoded(&attr(pressed, "data-user"))].concat());
    let page = page.clone();
    spawn_local(async move {
        if !agreed(question).await {
            return;
        }
        match send("DELETE", &path, None).await {
            Ok(_) => redraw(&page, &["side"]),
            Err(said) => {
                let failed = t.s("remove-failed", "Could not remove the editor");
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
    });
}

fn leave(page: &Rc<Page>) {
    let t = use_t("deck-coeditors");
    let question = Confirm {
        title: t.s("leave-title", "Leave this deck?").to_owned(),
        description: Some(
            t.s("leave-body", "The cards you wrote stay in the deck, and your study history stays yours.").to_owned(),
        ),
        confirm_label: Some(t.s("leave", "Leave deck").to_owned()),
        danger: true,
        ..Confirm::default()
    };
    let page = page.clone();
    spawn_local(async move {
        if !agreed(question).await {
            return;
        }
        match send("POST", &page.api("/leave"), None).await {
            Ok(_) => stay::go("/study"),
            Err(said) => {
                let failed = t.s("leave-failed", "Could not leave the deck");
                toast::error(said.unwrap_or_else(|| failed.to_owned()));
            }
        }
    });
}

// ─── Suggestions ────────────────────────────────────────────────────────

fn refusal(reason: &str) -> &'static str {
    let t = use_t("deck-suggestions");
    match reason {
        "own-deck" => t.s("refused-own-deck", "You cannot suggest to your own deck."),
        "blocked" => t.s("refused-blocked", "You cannot suggest to this deck."),
        "banned" => t.s("refused-banned", "You cannot suggest right now."),
        "too-new" => t.s("refused-too-new", "Your account must be a week old before you can suggest fixes."),
        "off" => t.s("refused-off", "The author is not taking suggestions on this deck."),
        "duplicate" => t.s("refused-duplicate", "This suggestion is already open."),
        "no-change" => t.s("refused-no-change", "This changes nothing. Edit the text first."),
        "member-cap" => t.s("refused-member-cap", "You have too many open suggestions on this deck."),
        "deck-cap" => t.s("refused-deck-cap", "This deck has too many open suggestions"),
        "invalid" => t.s("refused-invalid", "Check the text of the card and try again."),
        _ => t.s("send-failed", "Could not send the suggestion"),
    }
}

/// The request whose refusal is read for its `reason`.
async fn ask(method: &str, path: &str, body: &Value) -> Result<Value, Value> {
    let body = JsValue::from_str(&body.to_string());
    let headers = [("content-type", "application/json")];
    match api::raw(method, path, Some(body), &headers, Some(60_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(answer.body),
        Err(_) => Err(Value::Null),
    }
}

fn suggest(pressed: &Element) {
    let Some(row) = closest(pressed, "li.dk-card") else { return };
    let Some(note) = note_of(&row) else { return };
    let Ok(target) = serde_json::from_str::<Value>(&attr(&row, "data-suggest")) else { return };
    let (Some(deck), Some(card)) = (target["deckId"].as_str(), target["cardId"].as_str()) else { return };
    let (deck, card) = (deck.to_owned(), card.to_owned());
    let t = use_t("deck-suggestions");
    let cloze = note.kind == "cloze";
    let area = |name: &str, label: &str, rows: &str, max: &str, value: &str| {
        [
            r#"<label class="grid gap-1.5 text-sm font-medium"><span>"#,
            &esc(label),
            r#"</span><textarea data-slot="textarea" class="surface-field w-full rounded-site-sm border px-3 py-2 text-base" dir="auto" name=""#,
            name,
            r#"" rows=""#,
            rows,
            r#"" maxlength=""#,
            max,
            "\">\n",
            &esc(value),
            "</textarea></label>",
        ]
        .concat()
    };
    let front = if cloze { t.s("field-text", "Text") } else { t.s("field-front", "Front") };
    let back = if cloze { String::new() } else { area("back", t.s("field-back", "Back"), "3", "500", &note.back) };
    let body = [
        r#"<h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("dialog-title", "Suggest a fix")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("dialog-hint", "Write the text as it should read. Only the author sees it, and nothing changes until they accept.")),
        r#"</p><form class="mt-3 grid gap-3">"#,
        &area("front", front, "3", if cloze { "1000" } else { "500" }, &note.front),
        &back,
        &area("note", t.s("field-note", "Note for the author (optional)"), "2", "500", ""),
        r#"<p role="alert" class="t-body text-site-danger" data-problem hidden></p><div class="flex justify-end gap-2">"#,
        &button(Variant::Default, Size::Default, "dismiss", &esc(t.s("cancel", "Cancel")), ""),
        r#"<button type="submit" data-slot="button" disabled class=""#,
        crate::ui::button::PRIMARY,
        r#"">"#,
        &esc(t.s("send", "Send suggestion")),
        r#"</button></div></form><div class="border-t border-site-border pt-3" data-mine hidden></div>"#,
    ]
    .concat();
    let Some(open) = Dialog::open(Look::new(dialog::SM_LG), &body, || {}) else { return };
    let Some(form) = find::<Element>(open.content(), "form") else { return };
    let before = (note.front.trim().to_owned(), note.back.trim().to_owned());
    let held = form.clone();
    listen(&form, "input", false, move |_| {
        let front = field_value(&held, "[name=front]").trim().to_owned();
        let back = if cloze { before.1.clone() } else { field_value(&held, "[name=back]").trim().to_owned() };
        let ready = !front.is_empty() && (cloze || !back.is_empty()) && (front != before.0 || back != before.1);
        if let Some(send) = find::<Element>(&held, "[type=submit]") {
            enable(&send, ready);
        }
    });
    let (held, dialog, to, id) = (form.clone(), open.clone(), deck.clone(), card.clone());
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let Some(send) = find::<Element>(&held, "[type=submit]") else { return };
        if send.has_attribute("disabled") {
            return;
        }
        enable(&send, false);
        let mut body = json!({ "cardId": id, "front": field_value(&held, "[name=front]").trim() });
        if !cloze {
            body["back"] = Value::from(field_value(&held, "[name=back]").trim());
        }
        let note = field_value(&held, "[name=note]").trim().to_owned();
        if !note.is_empty() {
            body["note"] = Value::from(note);
        }
        let path = ["/api/study/decks/", &encoded(&to), "/suggestions"].concat();
        let (held, dialog) = (held.clone(), dialog.clone());
        spawn_local(async move {
            match ask("POST", &path, &body).await {
                Ok(_) => {
                    toast::success(use_t("deck-suggestions").s("sent", "Suggestion sent to the author"));
                    dialog.close();
                }
                Err(body) => {
                    enable(&send, true);
                    if let Some(line) = find::<Element>(&held, "[data-problem]") {
                        line.set_text_content(Some(refusal(body["reason"].as_str().unwrap_or_default())));
                        set_attr(&line, "hidden", None);
                    }
                }
            }
        });
    });
    let dialog = open.clone();
    let (to, id) = (deck.clone(), card.clone());
    open.on("click", move |_, event| {
        let Some(pressed) = target_of(&event).and_then(|t| closest(&t, "[data-act=withdraw]")) else { return };
        let path = ["/api/study/suggestions/", &encoded(&attr(&pressed, "data-id"))].concat();
        let (dialog, to, id) = (dialog.clone(), to.clone(), id.clone());
        spawn_local(async move {
            let t = use_t("deck-suggestions");
            match send("DELETE", &path, None).await {
                Ok(_) => {
                    toast::success(t.s("withdrawn", "Suggestion withdrawn"));
                    mine(&dialog, &to, &id);
                }
                Err(_) => {
                    toast::error(t.s("withdraw-failed", "Could not withdraw the suggestion"));
                }
            }
        });
    });
    mine(&open, &deck, &card);
}

/// The member's own suggestions for this card.
fn mine(open: &Dialog, deck: &str, card: &str) {
    let path = ["/api/study/decks/", &encoded(deck), "/suggestions?scope=mine"].concat();
    let (open, card) = (open.clone(), card.to_owned());
    spawn_local(async move {
        let Ok(found) = api::get::<Value>(&path).await else { return };
        let Some(holder) = find::<Element>(open.content(), "[data-mine]") else { return };
        let t = use_t("deck-suggestions");
        let line = |class: &str, text: &str| [r#"<p dir="auto" class=""#, class, r#"">"#, &esc(text), "</p>"].concat();
        let rows: String = found["mine"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["cardId"].as_str() == Some(&card))
            .take(5)
            .map(|s| {
                let text = |name: &str| s[name].as_str().unwrap_or_default();
                let status = match text("status") {
                    "accepted" => t.s("status-accepted", "Accepted"),
                    "declined" => t.s("status-declined", "Not taken"),
                    "withdrawn" => t.s("status-withdrawn", "Withdrawn"),
                    _ => t.s("status-open", "Waiting for the author"),
                };
                let mut row = line("t-body break-words whitespace-pre-wrap", text("front"));
                if !text("back").is_empty() {
                    row += &line("t-body break-words whitespace-pre-wrap text-site-text-muted", text("back"));
                }
                row += &line("t-meta", status);
                if text("status") == "declined" && !text("declineReason").is_empty() {
                    let reason = [t.s("decline-reason-label", "Reason:"), " ", text("declineReason")].concat();
                    row += &line("t-body break-words", &reason);
                }
                if text("status") == "open" {
                    row += &button(
                        Variant::Ghost,
                        Size::Sm,
                        "withdraw",
                        &esc(t.s("withdraw", "Withdraw")),
                        &[r#" data-id=""#, &esc(text("id")), r#"""#].concat(),
                    );
                }
                [r#"<li class="border-b border-site-border py-2">"#, &row, "</li>"].concat()
            })
            .collect();
        set_attr(&holder, "hidden", rows.is_empty().then_some(""));
        let title = esc(t.s("yours-title", "Your suggestions for this card"));
        holder.set_inner_html(&[r#"<h3 class="t-label">"#, &title, "</h3><ul>", &rows, "</ul>"].concat());
    });
}

fn edit_fix(pressed: &Element, open: bool) {
    let Some(row) = closest(pressed, "[data-suggestion]") else { return };
    let (form, acts) = (find::<Element>(&row, "[data-edit]"), find::<Element>(&row, "[data-decide]"));
    let (Some(form), Some(acts)) = (form, acts) else { return };
    set_attr(&form, "hidden", (!open).then_some(""));
    set_attr(&acts, "hidden", open.then_some(""));
    let next = if open { find::<Element>(&form, "textarea") } else { find::<Element>(&acts, "[data-act=edit-fix]") };
    if let Some(next) = next {
        dom::focus(&next);
    }
}

/// Sends a decision. True when the member's other suggestions were declined and they may be blocked.
async fn decided(page: &Rc<Page>, row: &Element, body: &Value) -> bool {
    if row.has_attribute("data-busy") {
        return false;
    }
    set_attr(row, "data-busy", Some(""));
    let t = use_t("deck-suggestions");
    let path = ["/api/study/suggestions/", &encoded(&attr(row, "data-suggestion")), "/decision"].concat();
    let answer = ask("POST", &path, body).await;
    set_attr(row, "data-busy", None);
    match answer {
        Ok(answer) => {
            let accepted = answer["status"].as_str() == Some("accepted");
            toast::success(if accepted {
                t.s("accepted", "Suggestion accepted")
            } else {
                t.s("declined", "Suggestion declined")
            });
            row.remove();
            redraw(page, &["tabs", "count", "list", "suggestions"]);
            true
        }
        Err(refused) => {
            let already = refused["reason"].as_str() == Some("already-decided");
            toast::error(if already {
                t.s("already-decided", "This suggestion was already decided")
            } else {
                t.s("decide-failed", "Could not save your decision")
            });
            if already {
                redraw(page, &["tabs", "suggestions"]);
            }
            already && refused["declined"].is_number()
        }
    }
}

fn decide(page: &Rc<Page>, from: &Element, body: Value) {
    let Some(row) = closest(from, "[data-suggestion]") else { return };
    let page = page.clone();
    spawn_local(async move {
        decided(&page, &row, &body).await;
    });
}

fn decline(page: &Rc<Page>, pressed: &Element) {
    let Some(row) = closest(pressed, "[data-suggestion]") else { return };
    let t = use_t("deck-suggestions");
    let long = t.count(
        "decline-too-long",
        "Keep the reason under {{count}} characters",
        "Keep the reason under {{count}} characters",
        200,
    );
    let question = Prompt {
        title: t.s("decline-title", "Decline this suggestion").to_owned(),
        label: Some(t.s("decline-label", "Reason for the member (optional)").to_owned()),
        confirm_label: Some(t.s("decline-confirm", "Decline").to_owned()),
        validate: Some(Box::new(move |v: &str| (deck::units(v.trim()) > 200).then(|| long.to_string()))),
        ..Prompt::default()
    };
    let page = page.clone();
    spawn_local(async move {
        let Ok(asked) = lazy::prompt(question).await else { return };
        let Some(reason) = asked.await else { return };
        let mut body = json!({ "decision": "decline" });
        if !reason.trim().is_empty() {
            body["reason"] = Value::from(reason.trim());
        }
        decided(&page, &row, &body).await;
    });
}

fn block(page: &Rc<Page>, pressed: &Element) {
    let Some(row) = closest(pressed, "[data-suggestion]") else { return };
    let t = use_t("deck-suggestions");
    let question = Confirm {
        title: t.s("block-title", "Decline everything from this member and block them?").to_owned(),
        danger: true,
        ..Confirm::default()
    };
    let member = attr(&row, "data-suggester");
    let page = page.clone();
    spawn_local(async move {
        if !agreed(question).await {
            return;
        }
        if !decided(&page, &row, &json!({ "decision": "decline", "block": true })).await {
            return;
        }
        let body = json!({ "targetUserId": member, "block": true });
        if send("POST", "/api/moderation/block", Some(body)).await.is_err() {
            toast::error(t.s("block-failed", "Declined, but the member could not be blocked"));
        }
    });
}

// ─── The editor: tabs, order, delete ────────────────────────────────────

fn show_tab(page: &Page, focus: bool) {
    if !page.editor {
        return;
    }
    let mut tab = page.tab.borrow().clone();
    // The tab that was open may be gone (the last suggestion of a private deck).
    if page.find(&["[role=tab][data-tab=", &tab, "]"].concat()).is_none() {
        "cards".clone_into(&mut tab);
    }
    for button in all::<Element>(&page.root, "[role=tab]") {
        let on = attr(&button, "data-tab") == tab;
        set_attr(&button, "aria-selected", Some(if on { "true" } else { "false" }));
        set_attr(&button, "tabindex", Some(if on { "0" } else { "-1" }));
        if on && focus {
            dom::focus(&button);
        }
    }
    for panel in all::<Element>(&page.root, "[data-panel]") {
        set_attr(&panel, "hidden", (attr(&panel, "data-panel") != tab).then_some(""));
    }
}

fn rows(page: &Page) -> Vec<Element> {
    all::<Element>(&page.root, ".dk-sortable > li")
}

/// The first card cannot go up, nor the last down.
fn ends(page: &Page) {
    let rows = rows(page);
    for (at, row) in rows.iter().enumerate() {
        for (act, off) in [("up", at == 0), ("down", at + 1 == rows.len())] {
            if let Some(button) = find::<Element>(row, &["[data-act=", act, "]"].concat()) {
                enable(&button, !off);
            }
        }
    }
}

fn step(page: &Rc<Page>, pressed: &Element, up: bool) {
    let Some(row) = closest(pressed, "li.dk-card") else { return };
    let other = if up { row.previous_element_sibling() } else { row.next_element_sibling() };
    let Some(other) = other else { return };
    let moved = if up { other.before_with_node_1(&row) } else { other.after_with_node_1(&row) };
    if moved.is_err() {
        return;
    }
    ends(page);
    // The button pressed may now be at an end.
    let still = find::<Element>(&row, if up { "[data-act=up]" } else { "[data-act=down]" });
    let target = still.filter(|b| !b.has_attribute("disabled"));
    let target = target.or_else(|| find::<Element>(&row, "[data-act=up]:not([disabled]), [data-act=down]"));
    if let Some(target) = target {
        dom::focus(&target);
    }
    save_order(page);
}

fn order(page: &Page) -> String {
    rows(page).iter().map(|row| attr(row, "data-id")).collect::<Vec<_>>().join(",")
}

fn wire_drag(page: &Rc<Page>) {
    let held = page.clone();
    listen(&page.root, "pointerdown", false, move |event| {
        let Some(grip) = target_of(&event).and_then(|t| closest(&t, ".dk-grip")) else { return };
        let Some(row) = closest(&grip, "li.dk-card") else { return };
        event.prevent_default();
        set_attr(&row, "data-dragging", Some(""));
        let before = order(&held);
        held.dragging.replace(Some((row, before)));
    });
    let held = page.clone();
    listen(&window(), "pointermove", false, move |event| {
        let Some((row, _)) = held.dragging.borrow().clone() else { return };
        let y = f64::from(event.unchecked_ref::<PointerEvent>().client_y());
        for other in rows(&held) {
            if other == row {
                continue;
            }
            let rect = other.get_bounding_client_rect();
            if y > rect.top() && y < rect.bottom() {
                let _ = if y < rect.top() + rect.height() / 2.0 {
                    other.before_with_node_1(&row)
                } else {
                    other.after_with_node_1(&row)
                };
                break;
            }
        }
    });
    for name in ["pointerup", "pointercancel"] {
        let held = page.clone();
        listen(&window(), name, false, move |_| {
            let Some((row, before)) = held.dragging.take() else { return };
            set_attr(&row, "data-dragging", None);
            ends(&held);
            if held.root.is_connected() && order(&held) != before {
                save_order(&held);
            }
        });
    }
}

/// One order is sent at a time, and the latest waits behind it.
fn save_order(page: &Rc<Page>) {
    if page.saving_order.replace(true) {
        page.order_again.set(true);
        return;
    }
    let page = page.clone();
    spawn_local(async move {
        loop {
            page.order_again.set(false);
            // A card waiting on its Undo is still the server's, so it is named too.
            let mut ids: Vec<String> = rows(&page).iter().map(|row| attr(row, "data-id")).collect();
            ids.extend(page.pending.borrow().iter().cloned());
            if send("PUT", &page.api("/order"), Some(json!({ "cardIds": ids }))).await.is_err() {
                toast::error(use_t("study-editor").s("reorder-failed", "Could not save the new order"));
                redraw(&page, &["list"]);
                break;
            }
            if !page.order_again.get() {
                break;
            }
        }
        page.saving_order.set(false);
    });
}

fn delete_card(page: &Rc<Page>, pressed: &Element) {
    let Some(row) = closest(pressed, "li.dk-card") else { return };
    let id = attr(&row, "data-id");
    let next = row.next_element_sibling().map(|n| attr(&n, "data-id"));
    page.pending.borrow_mut().push(id.clone());
    row.remove();
    ends(page);
    let undone = Rc::new(Cell::new(false));
    let restore: Rc<dyn Fn()> = {
        let (page, id, row) = (page.clone(), id.clone(), row.clone());
        Rc::new(move || {
            page.pending.borrow_mut().retain(|p| *p != id);
            // The list may have been drawn again meanwhile: the card goes back into the one that is there.
            let Some(list) = page.find(".dk-sortable") else { return };
            let before = next.as_ref().and_then(|id| page.find(&[".dk-sortable > li[data-id='", id, "']"].concat()));
            let _ = list.insert_before(&row, before.as_ref().map(|n| n.unchecked_ref()));
            ends(&page);
        })
    };
    let t = use_t("study-editor");
    let (back, flag) = (restore.clone(), undone.clone());
    toast::Toast::new(toast::Kind::Plain, t.s("card-deleted", "Card deleted"))
        .duration(8000.0)
        .action(t.s("undo", "Undo"), move || {
            if !flag.replace(true) {
                back();
            }
        })
        .show();
    let page = page.clone();
    set_timeout(
        move || {
            if undone.replace(true) {
                return;
            }
            spawn_local(async move {
                let path = ["/api/study/cards/", &encoded(&id)].concat();
                if send("DELETE", &path, None).await.is_ok() {
                    page.pending.borrow_mut().retain(|p| *p != id);
                    if page.root.is_connected() {
                        redraw(&page, &["tabs", "count", "list"]);
                    }
                } else {
                    restore();
                    toast::error(use_t("study-editor").s("card-delete-failed", "Could not delete the card"));
                }
            });
        },
        Duration::from_millis(8000),
    );
}

fn history(pressed: &Element) {
    let Some(row) = closest(pressed, "li.dk-card") else { return };
    let Some(note) = note_of(&row) else { return };
    super::review::history(&note.id, &note.front);
}

// ─── Settings ───────────────────────────────────────────────────────────

/// The switches' and fields' values, by name.
fn settings(form: &Element) -> (Map<String, Value>, bool) {
    let mut values = Map::new();
    let mut changed = false;
    for field in all::<Element>(form, "[name]") {
        let value = value_of(&field);
        changed |= value.trim() != attr(&field, "data-was").trim();
        values.insert(attr(&field, "name"), Value::from(value.trim()));
    }
    for switch in all::<Element>(form, "[role=switch]") {
        let on = attr(&switch, "aria-checked");
        changed |= on != attr(&switch, "data-was");
        values.insert(attr(&switch, "data-name"), Value::from(on == "true"));
    }
    (values, changed)
}

fn dirty(form: &Element) {
    let (values, changed) = settings(form);
    if let Some(save) = find::<Element>(form, "[type=submit]") {
        let titled = values.get("title").and_then(Value::as_str).is_some_and(|t| !t.is_empty());
        enable(&save, changed && titled && !form.has_attribute("data-busy"));
    }
}

fn flip(page: &Rc<Page>, switch: &Element) {
    let on = attr(switch, "aria-checked") != "true";
    set_attr(switch, "aria-checked", Some(if on { "true" } else { "false" }));
    set_attr(switch, "class", Some(&crate::ui::history::switch_class(on)));
    if let Some(thumb) = switch.first_element_child() {
        set_attr(&thumb, "class", Some(crate::ui::history::thumb_class(on)));
    }
    let Some(form) = closest(switch, "[data-settings]") else {
        preview(page);
        return;
    };
    if attr(switch, "data-name") == "isPublic"
        && let Some(row) = find::<Element>(&form, "[data-if-public]")
    {
        set_attr(&row, "hidden", (!on).then_some(""));
    }
    dirty(&form);
}

fn save_settings(page: &Rc<Page>, form: &Element) {
    let (mut values, changed) = settings(form);
    if !changed || form.has_attribute("data-busy") {
        return;
    }
    for name in ["frontLang", "backLang"] {
        if values.get(name).and_then(Value::as_str) == Some("") {
            values.insert(name.to_owned(), Value::Null);
        }
    }
    set_attr(form, "data-busy", Some(""));
    dirty(form);
    let (page, form) = (page.clone(), form.clone());
    spawn_local(async move {
        let t = use_t("study-editor");
        let answer = send("PATCH", &page.api(""), Some(Value::Object(values))).await;
        set_attr(&form, "data-busy", None);
        match answer {
            Ok(_) => {
                for field in all::<Element>(&form, "[name]") {
                    set_attr(&field, "data-was", Some(&value_of(&field)));
                }
                for switch in all::<Element>(&form, "[role=switch]") {
                    set_attr(&switch, "data-was", Some(&attr(&switch, "aria-checked")));
                }
                toast::success(t.s("settings-saved", "Deck saved"));
                redraw(&page, &["name", "tabs", "suggestions"]);
            }
            Err(_) => {
                toast::error(t.s("settings-failed", "Could not save the deck"));
            }
        }
        dirty(&form);
    });
}

// ─── Import ─────────────────────────────────────────────────────────────

fn read_file(page: &Rc<Page>, input: &Element) {
    let Some(input) = input.dyn_ref::<HtmlInputElement>() else { return };
    let Some(file) = input.files().and_then(|f| f.get(0)) else { return };
    input.set_value("");
    let t = use_t("study-editor");
    if file.size() > deck::IMPORT_BYTES as f64 {
        toast::error(t.s("file-too-large", "That file is over 1 MB"));
        return;
    }
    let page = page.clone();
    spawn_local(async move {
        let read = wasm_bindgen_futures::JsFuture::from(file.text()).await.ok().and_then(|v| v.as_string());
        let Some(text) = read else {
            toast::error(t.s("file-unreadable", "Could not read that file"));
            return;
        };
        if let Some(paste) = page.find("[data-paste]") {
            set_value(&paste, &text);
            preview(&page);
        }
    });
}

fn preview_later(page: &Rc<Page>) {
    let turn = page.typed.get() + 1;
    page.typed.set(turn);
    page.import.borrow_mut().clear();
    import_button(page, 0, false);
    let page = page.clone();
    set_timeout(
        move || {
            if page.typed.get() == turn && page.root.is_connected() {
                preview(&page);
            }
        },
        Duration::from_millis(500),
    );
}

fn import_button(page: &Page, count: usize, ready: bool) {
    let Some(button) = page.find("[data-act=import]") else { return };
    let words = use_t("study-editor").count("import-cards", "Import {{count}} card", "Import {{count}} cards", count);
    button.set_text_content(Some(&words));
    enable(&button, ready);
}

fn on(page: &Page, name: &str) -> bool {
    page.find(&["[data-name=", name, "]"].concat()).is_some_and(|s| attr(&s, "aria-checked") == "true")
}

/// The pasted text as the server's own parser reads it.
fn preview(page: &Page) {
    let turn = page.typed.get() + 1;
    page.typed.set(turn);
    page.import.borrow_mut().clear();
    import_button(page, 0, false);
    let Some(holder) = page.find("[data-preview-list]") else { return };
    let text = field_value(&page.root, "[data-paste]");
    if text.trim().is_empty() {
        holder.set_inner_html("");
        return;
    }
    let separator = field_value(&page.root, "[data-separator]");
    let (header, swap, skip) = (on(page, "hasHeader"), on(page, "swap"), on(page, "skip"));
    let mut body = json!({ "text": text, "hasHeader": header, "swap": swap });
    if !separator.is_empty() {
        body["separator"] = Value::from(separator.clone());
    }
    let Some(editor) = page.holder() else { return };
    let fronts: Vec<String> = serde_json::from_str(&attr(&editor, "data-fronts")).unwrap_or_default();
    let taken: usize = attr(&editor, "data-rows").parse().unwrap_or(0);
    let root = page.root.clone();
    spawn_local(async move {
        let answer = send("POST", "/api/study/import-preview", Some(body)).await;
        // A later keystroke has asked again.
        let Some(page) = current(&root, turn) else { return };
        let Ok(parsed) = answer else {
            holder.set_inner_html(
                &[
                    r#"<p class="dk-error" role="alert">"#,
                    &esc(use_t("study-editor").s("file-unreadable", "Could not read that file")),
                    "</p>",
                ]
                .concat(),
            );
            return;
        };
        show_preview(&page, &holder, &parsed, &fronts, taken, separator.is_empty(), swap, skip);
    });
}

thread_local!(static PREVIEWING: RefCell<Option<std::rc::Weak<Page>>> = const { RefCell::new(None) });

fn current(root: &Element, turn: u32) -> Option<Rc<Page>> {
    let page = PREVIEWING.with_borrow(|p| p.as_ref().and_then(std::rc::Weak::upgrade))?;
    (page.root == *root && root.is_connected() && page.typed.get() == turn).then_some(page)
}

#[allow(clippy::too_many_arguments)]
fn show_preview(
    page: &Page,
    holder: &Element,
    parsed: &Value,
    fronts: &[String],
    taken: usize,
    detected: bool,
    swap: bool,
    skip: bool,
) {
    let t = use_t("study-editor");
    let known: std::collections::HashSet<String> = fronts.iter().map(|f| f.trim().to_lowercase()).collect();
    let found = parsed["cards"].as_array().cloned().unwrap_or_default();
    let all_found = found.len();
    let text = |card: &Value, name: &str| card[name].as_str().unwrap_or_default().to_owned();
    // An occlusion card's front is a prompt, not what identifies it: it is never a duplicate by front.
    let cards: Vec<Value> = found
        .into_iter()
        .filter(|c| !skip || c["kind"] == "occlusion" || !known.contains(&text(c, "front").to_lowercase()))
        .collect();
    let duplicates = all_found - cards.len();
    let rejected = parsed["rejected"].as_array().cloned().unwrap_or_default();
    let new_rows: usize = cards
        .iter()
        .map(|c| {
            let masks = c["occlusion"]["masks"].as_array().map_or(0, Vec::len);
            deck::rows(c["kind"].as_str().unwrap_or("basic"), &text(c, "front"), masks)
        })
        .sum();
    let separator_name = |key: &str| match key {
        "tab" => t.s("sep-tab", "Tab"),
        "comma" => t.s("sep-comma", "Comma"),
        "semicolon" => t.s("sep-semicolon", "Semicolon"),
        "dash" => t.s("sep-dash", "Dash ( - )"),
        "equals" => t.s("sep-equals", "Equals (=)"),
        _ => t.s("sep-colon", "Colon (:)"),
    };
    if let Some(option) = page.find("[data-separator] option[value='']") {
        let words = match parsed["separator"].as_str().filter(|_| detected) {
            Some(found) => t.with("sep-auto-detected", "Detect ({{name}})", &[("name", &separator_name(found))]),
            None => t.s("sep-auto", "Detect").into(),
        };
        option.set_text_content(Some(&words));
    }
    let too_many = cards.len() > deck::IMPORT_MAX;
    let full = taken + new_rows > deck::DECK_MAX;
    let mut summary = t
        .count("preview-summary", "{{count}} card ready to import", "{{count}} cards ready to import", cards.len())
        .into_owned();
    if !rejected.is_empty() {
        summary += " · ";
        summary += &t.count("rejected-count", "{{count}} line rejected", "{{count}} lines rejected", rejected.len());
    }
    if duplicates > 0 {
        summary += " · ";
        summary +=
            &t.count("duplicates-count", "{{count}} already in the deck", "{{count}} already in the deck", duplicates);
    }
    let mut html = ["<p>", &esc(&summary), "</p>"].concat();
    let alert = |words: &str| [r#"<p class="dk-error" role="alert">"#, &esc(words), "</p>"].concat();
    if too_many {
        let words = t.count(
            "too-many",
            "One import adds at most {{max}} card. Split the list.",
            "One import adds at most {{max}} cards. Split the list.",
            deck::IMPORT_MAX,
        );
        html += &alert(&words.replace("{{max}}", &deck::IMPORT_MAX.to_string()));
    } else if full {
        let words = t.count(
            "deck-full",
            "A deck holds at most {{max}} card.",
            "A deck holds at most {{max}} cards.",
            deck::DECK_MAX,
        );
        html += &alert(&words.replace("{{max}}", &deck::DECK_MAX.to_string()));
    }
    let types = use_t("flashcard-types");
    let type_name = |kind: &str| match kind {
        "reversible" => types.s("type-reversible", "Reversible"),
        "cloze" => types.s("type-cloze", "Cloze"),
        "occlusion" => use_t("occlusion-cards").s("type-occlusion", "Picture occlusion"),
        _ => types.s("type-basic", "Basic"),
    };
    let typed = cards.iter().any(|c| c["kind"].is_string());
    let head = |words: &str| [r#"<th scope="col">"#, &esc(words), "</th>"].concat();
    if !cards.is_empty() {
        let caption = if cards.len() > 50 {
            t.count(
                "preview-caption-first",
                "Preview: the first {{count}} card",
                "Preview: the first {{count}} cards",
                50,
            )
            .into_owned()
        } else {
            t.s("preview-caption", "Preview").to_owned()
        };
        let (front, back) = (t.s("front", "Front"), t.s("back", "Back"));
        let (first, second) = if swap { (back, front) } else { (front, back) };
        let rows: String = cards
            .iter()
            .take(50)
            .map(|c| {
                let kind =
                    if typed { ["<td>", &esc(type_name(&text(c, "kind"))), "</td>"].concat() } else { String::new() };
                [
                    r#"<tr><td dir="auto">"#,
                    &esc(&text(c, "front")),
                    r#"</td><td dir="auto">"#,
                    &esc(&text(c, "back")),
                    "</td>",
                    &kind,
                    "</tr>",
                ]
                .concat()
            })
            .collect();
        let types_head = if typed { head(types.s("type", "Type")) } else { String::new() };
        html += &[
            r#"<table><caption class="dk-label">"#,
            &esc(&caption),
            "</caption><thead><tr>",
            &head(first),
            &head(second),
            &types_head,
            "</tr></thead><tbody>",
            &rows,
            "</tbody></table>",
        ]
        .concat();
    }
    if !rejected.is_empty() {
        let reason = |key: &str| match key {
            "missing-front" => t.s("reason-missing-front", "No front"),
            "missing-back" => t.s("reason-missing-back", "No back"),
            "front-too-long" => t.s("reason-front-too-long", "Front is over 500 characters"),
            "back-too-long" => t.s("reason-back-too-long", "Back is over 500 characters"),
            "invalid-cloze" => {
                types.s("reason-invalid-cloze", "The cloze text has a broken, nested or missing deletion")
            }
            "invalid-picture" => use_t("card-images").s(
                "reason-invalid-picture",
                "A picture has no description, is on a cloze front, or is not one of your uploads",
            ),
            _ => use_t("occlusion-cards").s(
                "reason-invalid-occlusion",
                "The masks are missing, outside the picture, too small or have no label",
            ),
        };
        let rows: String = rejected
            .iter()
            .map(|r| {
                [
                    r#"<tr><th scope="row">"#,
                    &r["line"].as_u64().unwrap_or(0).to_string(),
                    "</th><td>",
                    &esc(reason(&text(r, "reason"))),
                    "</td></tr>",
                ]
                .concat()
            })
            .collect();
        html += &[
            r#"<table><caption class="dk-label">"#,
            &esc(t.s("rejected-caption", "Rejected lines")),
            "</caption><thead><tr>",
            &head(t.s("line", "Line")),
            &head(t.s("reason", "Reason")),
            "</tr></thead><tbody>",
            &rows,
            "</tbody></table>",
        ]
        .concat();
    }
    holder.set_inner_html(&html);
    let ready = !cards.is_empty() && !too_many && !full;
    import_button(page, cards.len(), ready);
    *page.import.borrow_mut() = cards;
}

fn import(page: &Rc<Page>, pressed: &Element) {
    let cards = page.import.borrow().clone();
    if cards.is_empty() {
        return;
    }
    enable(pressed, false);
    let (page, count) = (page.clone(), cards.len());
    spawn_local(async move {
        let t = use_t("study-editor");
        match send("POST", &page.api("/cards"), Some(json!({ "cards": cards }))).await {
            Ok(answer) => {
                let created = answer["created"].as_u64().unwrap_or(0) as usize;
                toast::success(t.count("imported", "Added {{count}} card", "Added {{count}} cards", created));
                if let Some(paste) = page.find("[data-paste]") {
                    set_value(&paste, "");
                }
                preview(&page);
                "cards".clone_into(&mut page.tab.borrow_mut());
                show_tab(&page, true);
                redraw(&page, &["tabs", "count", "list"]);
            }
            Err(_) => {
                toast::error(t.s("import-failed", "Could not import these cards"));
                import_button(&page, count, true);
            }
        }
    });
}

// ─── The diff of an update ──────────────────────────────────────────────

fn word_diff(before: &str, after: &str) -> String {
    let t = use_t("deck-updates");
    let html: String = deck::diff(before, after)
        .iter()
        .map(|(op, value)| {
            let marked = |tag: &str, said: &str| {
                ["<", tag, r#"><span class="sr-only">"#, &esc(said), " </span>", &esc(value), "</", tag, ">"].concat()
            };
            match op {
                deck::Op::Insert => marked("ins", t.s("diff-added", "added:")),
                deck::Op::Delete => marked("del", t.s("diff-removed", "removed:")),
                deck::Op::Equal => esc(value),
            }
        })
        .collect();
    [r#"<p dir="auto" class="t-body whitespace-pre-wrap break-words">"#, &html, "</p>"].concat()
}

fn card_text(card: &Value) -> String {
    let line = |class: &str, text: &str| [r#"<p dir="auto" class=""#, class, r#"">"#, &esc(text), "</p>"].concat();
    let mut out =
        line("t-body whitespace-pre-wrap break-words font-medium", card["front"].as_str().unwrap_or_default());
    if let Some(back) = card["back"].as_str().filter(|b| !b.is_empty()) {
        out += &line("t-body whitespace-pre-wrap break-words text-site-text-muted", back);
    }
    if let Some(masks) = card["occlusion"]["masks"].as_array() {
        let labels: Vec<&str> = masks.iter().filter_map(|m| m["label"].as_str()).collect();
        out += &line("t-meta break-words", &labels.join(", "));
    }
    out
}

const UPDATE_TABS: [(&str, &str); 4] =
    [("new", "added"), ("changed", "changed"), ("conflicts", "conflicts"), ("removed", "removed")];

#[derive(Default)]
struct Chosen {
    diff: Value,
    tab: String,
    picked: Vec<String>,
    resolved: Vec<(String, String)>,
}

impl Chosen {
    fn list(&self, name: &str) -> Vec<Value> {
        self.diff[name].as_array().cloned().unwrap_or_default()
    }
}

fn update_key(tab: &str, row: &Value) -> String {
    let id = row[if tab == "new" { "sourceCardId" } else { "cardId" }].as_str().unwrap_or_default();
    [tab, ":", id].concat()
}

fn pictures_differ(row: &Value) -> bool {
    ["frontImage", "backImage"]
        .iter()
        .any(|k| row["mine"][k]["url"] != row["theirs"][k]["url"] || row["mine"][k]["alt"] != row["theirs"][k]["alt"])
}

fn updates(page: &Rc<Page>) {
    let t = use_t("deck-updates");
    let body = [
        r#"<div class="space-y-1"><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("dialog-title", "Updates from the author")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s(
            "dialog-description",
            "Changes keep your review progress. Cards you edited are never overwritten without your say.",
        )),
        r#"</p></div><div class="dk-dialog min-h-0 flex-1 overflow-y-auto" data-updates></div><div class="flex items-center justify-end gap-3 border-t border-site-border pt-3">"#,
        &button(Variant::Default, Size::Default, "dismiss", &esc(t.s("close", "Close")), ""),
        &button(Variant::Primary, Size::Default, "apply", &esc(t.s("apply-selected", "Apply selected")), " disabled"),
        "</div>",
    ]
    .concat();
    let Some(open) = Dialog::open(Look::new(dialog::LG), &body, || {}) else { return };
    let chosen = Rc::new(RefCell::new(Chosen { tab: "new".to_owned(), ..Chosen::default() }));
    let (page_held, open_held, held) = (page.clone(), open.clone(), chosen.clone());
    open.on("click", move |_, event| {
        let Some(pressed) = target_of(&event).and_then(|t| closest(&t, "[data-act]")) else { return };
        let key = attr(&pressed, "data-key");
        match attr(&pressed, "data-act").as_str() {
            "retry" => return load_updates(&page_held, &open_held, &held),
            "update-tab" => held.borrow_mut().tab = key,
            "pick" => {
                let mut chosen = held.borrow_mut();
                match chosen.picked.iter().position(|p| *p == key) {
                    Some(at) => {
                        chosen.picked.remove(at);
                    }
                    None => chosen.picked.push(key),
                }
            }
            "mine" | "theirs" => {
                let side = attr(&pressed, "data-act");
                let mut chosen = held.borrow_mut();
                let had = chosen.resolved.iter().position(|r| r.0 == key);
                let same = had.is_some_and(|at| chosen.resolved[at].1 == side);
                if let Some(at) = had {
                    chosen.resolved.remove(at);
                }
                if !same {
                    chosen.resolved.push((key, side));
                }
            }
            "apply" => return apply(&page_held, &open_held, &held),
            _ => return,
        }
        show_updates(&open_held, &held.borrow());
    });
    load_updates(page, &open, &chosen);
}

fn say(open: &Dialog, words: &str, retry: bool) {
    let Some(holder) = find::<Element>(open.content(), "[data-updates]") else { return };
    let again = if retry {
        button(Variant::Default, Size::Sm, "retry", &esc(use_t("deck-updates").s("retry", "Try again")), "")
    } else {
        String::new()
    };
    holder.set_inner_html(&[r#"<p class="t-body py-4" role="status">"#, &esc(words), "</p>", &again].concat());
}

fn load_updates(page: &Rc<Page>, open: &Dialog, chosen: &Rc<RefCell<Chosen>>) {
    let t = use_t("deck-updates");
    say(open, t.s("loading", "Loading updates"), false);
    let (path, open, chosen) = (page.api("/updates"), open.clone(), chosen.clone());
    spawn_local(async move {
        let Ok(detail) = api::get::<Value>(&path).await else {
            return say(&open, t.s("load-failed", "Could not load the updates"), true);
        };
        if detail["state"].as_str() == Some("unavailable") {
            return say(&open, t.s("unavailable", "The original is no longer shared."), false);
        }
        {
            let mut chosen = chosen.borrow_mut();
            chosen.diff = detail["diff"].clone();
            // New and changed rows start chosen; removals and conflicts are a choice to make.
            let picked = [("new", "added"), ("changed", "changed")]
                .iter()
                .flat_map(|(tab, name)| chosen.list(name).iter().map(|r| update_key(tab, r)).collect::<Vec<_>>())
                .collect();
            chosen.picked = picked;
            chosen.resolved.clear();
            let has = |tab: &str| UPDATE_TABS.iter().any(|(id, name)| *id == tab && !chosen.list(name).is_empty());
            if !has(&chosen.tab)
                && let Some((tab, _)) = UPDATE_TABS.iter().find(|(id, _)| has(id))
            {
                chosen.tab = (*tab).to_owned();
            }
        }
        show_updates(&open, &chosen.borrow());
    });
}

fn show_updates(open: &Dialog, chosen: &Chosen) {
    let t = use_t("deck-updates");
    let count = chosen.picked.len() + chosen.resolved.len();
    if let Some(apply) = find::<Element>(open.content(), "[data-act=apply]") {
        enable(&apply, count > 0);
    }
    if UPDATE_TABS.iter().all(|(_, name)| chosen.list(name).is_empty()) {
        return say(open, t.s("up-to-date", "This deck is up to date."), false);
    }
    let Some(holder) = find::<Element>(open.content(), "[data-updates]") else { return };
    let names = [
        t.s("tab-new", "New"),
        t.s("tab-changed", "Changed"),
        t.s("tab-conflicts", "Conflicts"),
        t.s("tab-removed", "Removed"),
    ];
    let tabs: String = UPDATE_TABS
        .iter()
        .zip(names)
        .map(|((id, list), label)| {
            let on = *id == chosen.tab;
            let variant = if on { Variant::Primary } else { Variant::Default };
            let words = [&esc(label), " ", &chosen.list(list).len().to_string()].concat();
            let more = [r#" data-key=""#, id, r#"" aria-pressed=""#, if on { "true\"" } else { "false\"" }].concat();
            button(variant, Size::Sm, "update-tab", &words, &more)
        })
        .collect();
    let tab = chosen.tab.as_str();
    let list = UPDATE_TABS.iter().find(|(id, _)| *id == tab).map_or("added", |t| t.1);
    let meta = |words: &str| [r#"<p class="t-meta">"#, &esc(words), "</p>"].concat();
    let rows: String = chosen
        .list(list)
        .iter()
        .map(|item| {
            let key = update_key(tab, item);
            if tab == "conflicts" {
                let id = item["cardId"].as_str().unwrap_or_default();
                let side = chosen.resolved.iter().find(|r| r.0 == id).map(|r| r.1.as_str());
                let choose = |value: &str, label: &str| {
                    let on = side == Some(value);
                    let more = [
                        r#" data-key=""#,
                        &esc(id),
                        r#"" aria-pressed=""#,
                        if on { "true\"" } else { "false\"" },
                    ]
                    .concat();
                    let variant = if on { Variant::Primary } else { Variant::Default };
                    button(variant, Size::Sm, value, &esc(label), &more)
                };
                let differ = if pictures_differ(item) {
                    meta(t.s("picture-changed", "Picture changed"))
                } else {
                    String::new()
                };
                return [
                    r#"<li class="space-y-3 border-b border-site-border py-3"><div><p class="t-label">"#,
                    &esc(t.s("your-version", "Your version")),
                    "</p>",
                    &card_text(&item["mine"]),
                    r#"</div><div><p class="t-label">"#,
                    &esc(t.s("their-version", "The author's version")),
                    "</p>",
                    &card_text(&item["theirs"]),
                    &differ,
                    r#"</div><div class="flex gap-2" role="group" aria-label=""#,
                    &esc(t.s("resolve-conflict", "Resolve this conflict")),
                    r#"">"#,
                    &choose("mine", t.s("keep-mine", "Keep mine")),
                    &choose("theirs", t.s("take-theirs", "Take theirs")),
                    "</div></li>",
                ]
                .concat();
            }
            let body = if tab == "changed" {
                let (mine, theirs) = (&item["mine"], &item["theirs"]);
                let text = |side: &Value, name: &str| side[name].as_str().unwrap_or_default().to_owned();
                let mut body = word_diff(&text(mine, "front"), &text(theirs, "front"));
                if !text(mine, "back").is_empty() || !text(theirs, "back").is_empty() {
                    body += &word_diff(&text(mine, "back"), &text(theirs, "back"));
                }
                if pictures_differ(item) {
                    body += &meta(t.s("picture-changed", "Picture changed"));
                }
                if mine["occlusion"] != theirs["occlusion"] {
                    body += &meta(use_t("occlusion-cards").s("masks-changed", "The masks changed"));
                }
                if mine["kind"] != theirs["kind"] {
                    body += &meta(t.s("kind-changed", "The card type changed too."));
                }
                body
            } else {
                card_text(&item["card"])
            };
            let label = if tab == "removed" {
                t.s("select-card-remove", "Remove this card")
            } else {
                t.s("select-card", "Select this card")
            };
            [
                r#"<li class="border-b border-site-border py-3"><label class="flex cursor-pointer items-start gap-3"><input type="checkbox" class="mt-1 size-5 shrink-0" data-act="pick" data-key=""#,
                &esc(&key),
                r#"" aria-label=""#,
                &esc(label),
                r#"""#,
                if chosen.picked.contains(&key) { " checked" } else { "" },
                r#"><div class="min-w-0 flex-1 space-y-1">"#,
                &body,
                "</div></label></li>",
            ]
            .concat()
        })
        .collect();
    let empty = match tab {
        "new" => t.s("empty-new", "No new cards."),
        "changed" => t.s("empty-changed", "No changed cards."),
        "conflicts" => t.s("empty-conflicts", "No conflicts."),
        _ => t.s("empty-removed", "No cards were removed by the author."),
    };
    let body = if rows.is_empty() { meta(empty) } else { ["<ul>", &rows, "</ul>"].concat() };
    holder.set_inner_html(
        &[
            r#"<div class="flex flex-wrap gap-2" role="group" aria-label=""#,
            &esc(t.s("tabs-label", "Kinds of update")),
            r#"">"#,
            &tabs,
            "</div>",
            &body,
        ]
        .concat(),
    );
}

fn apply(page: &Rc<Page>, open: &Dialog, chosen: &Rc<RefCell<Chosen>>) {
    let items: Vec<Value> = {
        let chosen = chosen.borrow();
        let picked = |tab: &str, row: &Value| chosen.picked.contains(&update_key(tab, row));
        let mut items = Vec::new();
        for r in chosen.list("added").iter().filter(|r| picked("new", r)) {
            items.push(json!({ "type": "new", "sourceCardId": r["sourceCardId"] }));
        }
        for r in chosen.list("changed").iter().filter(|r| picked("changed", r)) {
            items.push(json!({ "type": "changed", "cardId": r["cardId"], "expectedHash": r["expectedHash"] }));
        }
        for r in chosen.list("conflicts") {
            if let Some((_, side)) = chosen.resolved.iter().find(|s| Some(s.0.as_str()) == r["cardId"].as_str()) {
                items.push(json!({
                    "type": "conflict", "cardId": r["cardId"], "resolution": side,
                    "expectedHash": r["expectedHash"],
                }));
            }
        }
        for r in chosen.list("removed").iter().filter(|r| picked("removed", r)) {
            items.push(json!({ "type": "removed", "cardId": r["cardId"], "expectedHash": r["expectedHash"] }));
        }
        items
    };
    if items.is_empty() {
        return;
    }
    if let Some(apply) = find::<Element>(open.content(), "[data-act=apply]") {
        enable(&apply, false);
    }
    let (page, open, chosen) = (page.clone(), open.clone(), chosen.clone());
    spawn_local(async move {
        let t = use_t("deck-updates");
        match send("POST", &page.api("/updates"), Some(json!({ "items": items }))).await {
            Ok(answer) => {
                let many = |value: &Value| value.as_u64().unwrap_or(0) as usize;
                toast::success(t.count(
                    "applied",
                    "Applied {{count}} change",
                    "Applied {{count}} changes",
                    many(&answer["applied"]),
                ));
                let skipped = answer["skipped"].as_array().map_or(0, Vec::len);
                if skipped > 0 {
                    toast::info(t.count(
                        "skipped",
                        "{{count}} card changed meanwhile and was skipped",
                        "{{count}} cards changed meanwhile and were skipped",
                        skipped,
                    ));
                }
                let left = many(&answer["leftOut"]);
                if left > 0 {
                    toast::info(t.count(
                        "left-out",
                        "{{count}} new card did not fit in this deck and was left out",
                        "{{count}} new cards did not fit in this deck and were left out",
                        left,
                    ));
                }
                redraw(&page, &["hero", "notes", "cards"]);
                load_updates(&page, &open, &chosen);
            }
            Err(_) => {
                toast::error(t.s("apply-failed", "Could not apply the changes"));
                show_updates(&open, &chosen.borrow());
            }
        }
    });
}
