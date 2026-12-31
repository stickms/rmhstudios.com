//! "Make a card" (`components/reading/MakeCardDialog.tsx`): a highlight becomes a card of one of the member's decks,
//! a question with the passage as its answer or the passage with words blanked; several are stepped through.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent};

use crate::browser::api;
use crate::browser::dom::{self, all, esc, find, focus, set_attr};
use crate::calc::reading::{MAX_BLANKS, card_length, cloze_safe, words};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, GHOST, PRIMARY, html};

/// Highlights one step-through may carry (`MAX_HIGHLIGHT_CARD_BATCH`).
pub const BATCH: usize = 50;
const SIDE_MAX: usize = 500;
const CLOZE_MAX: usize = 1000;
const NEW_DECK: &str = "__new__";

#[derive(Clone)]
pub struct Source {
    pub id: String,
    pub exact: String,
    pub note: String,
}

#[derive(Deserialize, Clone)]
struct Deck {
    id: String,
    title: String,
}

#[derive(Deserialize)]
struct Decks {
    mine: Vec<Deck>,
}

struct Making {
    dialog: Dialog,
    sources: Vec<Source>,
    step: Cell<usize>,
    cloze: Cell<bool>,
    /// The cards filled in so far.
    items: RefCell<Vec<Value>>,
    /// None until they are here, `Err` when they did not come.
    decks: RefCell<Option<Result<Vec<Deck>, ()>>>,
    deck: RefCell<String>,
    new_title: RefCell<String>,
    busy: Cell<bool>,
    made: Box<dyn Fn()>,
}

pub fn open(sources: Vec<Source>, made: impl Fn() + 'static) {
    if sources.is_empty() {
        return;
    }
    let Some(dialog) = Dialog::open(Look::new(dialog::LG), "", || {}) else { return };
    let making = Rc::new(Making {
        dialog: dialog.clone(),
        sources,
        step: Cell::new(0),
        cloze: Cell::new(false),
        items: RefCell::default(),
        decks: RefCell::default(),
        deck: RefCell::default(),
        new_title: RefCell::default(),
        busy: Cell::new(false),
        made: Box::new(made),
    });
    draw(&making);
    let heard = making.clone();
    dialog.on("click", move |_, event| click(&heard, &event));
    for name in ["input", "change"] {
        let heard = making.clone();
        dialog.on(name, move |content, event| {
            let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
            if let Some(select) = at.dyn_ref::<HtmlSelectElement>() {
                *heard.deck.borrow_mut() = select.value();
                if let Some(field) = find::<Element>(content, "[data-new-deck]") {
                    set_attr(&field, "hidden", (select.value() != NEW_DECK).then_some(""));
                }
            } else if let Some(input) = at.dyn_ref::<HtmlInputElement>() {
                *heard.new_title.borrow_mut() = input.value();
            } else if at.has_attribute("data-passage") {
                // The blanks belong to the passage they were picked in.
                draw_words(&heard);
            }
            check(&heard);
        });
    }
    let heard = making.clone();
    dialog.on("keydown", move |_, event| arrows(&heard, event.unchecked_into()));
    leptos::task::spawn_local(async move { load(&making).await });
}

async fn load(making: &Rc<Making>) {
    let found = api::get::<Decks>("/api/study/decks").await;
    if !making.dialog.is_open() {
        return;
    }
    if let Ok(found) = &found {
        *making.deck.borrow_mut() = found.mine.first().map_or_else(|| NEW_DECK.to_owned(), |d| d.id.clone());
    }
    *making.decks.borrow_mut() = Some(found.map(|found| found.mine).map_err(|_| ()));
    draw_decks(making);
    check(making);
}

fn button(variant: (&str, &str), act: &str, label: &str) -> String {
    html(variant.0, "default", variant.1, act, label).replacen("<button ", "<button type=\"button\" ", 1)
}

fn draw(making: &Rc<Making>) {
    let t = use_t("highlight-cards");
    let batch = making.sources.len() > 1;
    let step = making.step.get();
    let source = &making.sources[step];
    let title = if batch {
        t.with(
            "title-batch",
            "Make cards: {{step}} of {{total}}",
            &[("step", &(step + 1)), ("total", &making.sources.len())],
        )
        .into_owned()
    } else {
        t.s("title", "Make a card").to_owned()
    };
    let cloze = making.cloze.get();
    let pressed = |on: bool| if on { "true" } else { "false" };
    let shapes = if batch {
        String::new()
    } else {
        let tab = |act: &str, on: bool, label: &str| {
            button(("default", DEFAULT), act, label).replacen(
                "<button ",
                &["<button aria-pressed=\"", pressed(on), "\" "].concat(),
                1,
            )
        };
        [
            "<div class=\"lbc-words\" role=\"group\" aria-label=\"",
            &esc(t.s("shape-label", "Kind of card")),
            "\">",
            &tab("basic", !cloze, t.s("shape-basic", "Question and passage")),
            &tab("cloze", cloze, t.s("shape-cloze", "Fill in the blank")),
            "</div>",
        ]
        .concat()
    };
    let front = if cloze {
        String::new()
    } else {
        let note: String = source.note.chars().take(SIDE_MAX).collect();
        [
            "<label>",
            &esc(t.s("front-label", "Question")),
            "<textarea data-front dir=\"auto\" rows=\"2\" maxlength=\"500\" placeholder=\"",
            &esc(t.s("front-placeholder", "What does this passage answer?")),
            "\">",
            &esc(&note),
            "</textarea></label>",
        ]
        .concat()
    };
    let passage =
        if cloze { t.s("passage-label-cloze", "Passage") } else { t.s("passage-label-basic", "Answer (the passage)") };
    let skip = if batch { button(("default", DEFAULT), "skip", t.s("skip", "Skip")) } else { String::new() };
    let submit = if !batch {
        t.s("add-card", "Add card").to_owned()
    } else if step + 1 == making.sources.len() {
        t.with("add-cards", "Add {{total}} cards", &[("total", &(making.items.borrow().len() + 1))]).into_owned()
    } else {
        t.s("next-card", "Next card").to_owned()
    };
    making.dialog.fill(
        &[
            "<div class=\"",
            dialog::HEADER,
            "\"><h2 data-dialog-title class=\"t-heading\">",
            &esc(&title),
            "</h2><p data-dialog-description class=\"text-sm text-site-text-muted\">",
            &esc(t.s("dialog-hint", "The card keeps a private link back to this highlight.")),
            "</p></div><div class=\"lbc-ask\"><div data-decks></div>",
            &shapes,
            &front,
            "<label>",
            &esc(passage),
            "<textarea data-passage data-autofocus dir=\"auto\" rows=\"5\">",
            &esc(&source.exact),
            "</textarea></label><p class=\"t-meta\" role=\"status\" data-said></p><div data-blanks></div></div><div class=\"",
            dialog::FOOTER,
            "\">",
            &button(("ghost", GHOST), "dismiss", t.s("cancel", "Cancel")),
            &skip,
            &button(("primary", PRIMARY), "add", &submit),
            "</div>",
        ]
        .concat(),
    );
    draw_decks(making);
    draw_words(making);
    check(making);
}

fn draw_decks(making: &Rc<Making>) {
    let Some(at) = find::<Element>(making.dialog.content(), "[data-decks]") else { return };
    let t = use_t("highlight-cards");
    let label = esc(t.s("deck-label", "Deck"));
    let html = match &*making.decks.borrow() {
        None => ["<label>", &label, "<select disabled></select></label>"].concat(),
        Some(Err(())) => [
            "<p class=\"t-body\" role=\"alert\">",
            &esc(t.s("decks-failed", "Could not load your decks.")),
            "</p>",
            &button(("default", DEFAULT), "retry", t.s("retry", "Try again")),
        ]
        .concat(),
        Some(Ok(decks)) => {
            let deck = making.deck.borrow();
            let option = |id: &str, title: &str| {
                let selected = if *deck == id { " selected" } else { "" };
                ["<option value=\"", &esc(id), "\"", selected, ">", &esc(title), "</option>"].concat()
            };
            let options: String = decks.iter().map(|d| option(&d.id, &d.title)).collect();
            let hidden = if *deck == NEW_DECK { "" } else { " hidden" };
            let name = esc(t.s("new-deck-name", "New deck name"));
            [
                "<label>",
                &label,
                "<select>",
                &options,
                &option(NEW_DECK, t.s("new-deck", "New deck…")),
                "</select></label><input data-new-deck dir=\"auto\" maxlength=\"100\" aria-label=\"",
                &name,
                "\" placeholder=\"",
                &name,
                "\" value=\"",
                &esc(&making.new_title.borrow()),
                "\"",
                hidden,
                ">",
            ]
            .concat()
        }
    };
    at.set_inner_html(&html);
}

fn passage(making: &Making) -> String {
    find::<HtmlTextAreaElement>(making.dialog.content(), "[data-passage]").map(|at| at.value()).unwrap_or_default()
}

fn in_highlight(making: &Making, text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && making.sources[making.step.get()].exact.contains(trimmed)
}

/// The passage's words as toggles, for a card to fill in.
fn draw_words(making: &Making) {
    let Some(at) = find::<Element>(making.dialog.content(), "[data-blanks]") else { return };
    let text = passage(making);
    if !making.cloze.get() || !in_highlight(making, &text) {
        at.set_inner_html("");
        return;
    }
    let t = use_t("highlight-cards");
    let mut tabbed = false;
    let buttons: String = words(&text)
        .enumerate()
        .map(|(i, (word, can))| {
            let tab = if can && !std::mem::replace(&mut tabbed, true) { "0" } else { "-1" };
            let off = if can { "" } else { " aria-disabled=\"true\"" };
            [
                "<button type=\"button\" data-word=\"",
                &i.to_string(),
                "\" aria-pressed=\"false\" tabindex=\"",
                tab,
                "\"",
                off,
                ">",
                &esc(word),
                "</button>",
            ]
            .concat()
        })
        .collect();
    let pick = t.with("pick-words", "Choose up to {{max}} words to blank", &[("max", &MAX_BLANKS)]);
    at.set_inner_html(
        &[
            "<p class=\"t-label\">",
            &esc(&pick),
            "</p><div class=\"lbc-words\" role=\"group\" dir=\"auto\" aria-label=\"",
            &esc(t.s("words-group", "Words in the passage")),
            "\">",
            &buttons,
            "</div><p class=\"t-meta\" data-blank-count></p>",
        ]
        .concat(),
    );
}

fn picked(making: &Making) -> Vec<usize> {
    all::<Element>(making.dialog.content(), "[data-word][aria-pressed=true]")
        .iter()
        .filter_map(|at| at.get_attribute("data-word")?.parse().ok())
        .collect()
}

/// What is said under the passage, and whether the card can be added.
fn check(making: &Making) -> bool {
    let content = making.dialog.content();
    let t = use_t("highlight-cards");
    let text = passage(making);
    let cloze = making.cloze.get();
    let blanks = picked(making);
    let inside = in_highlight(making, &text);
    let (length, max) =
        (card_length(&text, if cloze { blanks.len() } else { 0 }), if cloze { CLOZE_MAX } else { SIDE_MAX });
    let fits = length <= max;
    let said = if !inside {
        t.s("not-in-highlight", "The text must stay part of your highlight. Trim it; do not rewrite it.").to_owned()
    } else if !fits {
        t.with(
            "too-long",
            "Too long: {{used}} of {{max}} characters. Trim the passage.",
            &[("used", &length), ("max", &max)],
        )
        .into_owned()
    } else {
        t.with("length", "{{used}} of {{max}} characters", &[("used", &length), ("max", &max)]).into_owned()
    };
    if let Some(at) = find::<Element>(content, "[data-said]") {
        at.set_text_content(Some(&said));
    }
    if let Some(at) = find::<Element>(content, "[data-passage]") {
        set_attr(&at, "aria-invalid", (!inside || !fits).then_some("true"));
    }
    if let Some(at) = find::<Element>(content, "[data-blank-count]") {
        at.set_text_content(Some(&t.count(
            "blank-count",
            "{{count}} blank, one card",
            "{{count}} blanks, one card each",
            blanks.len(),
        )));
    }
    for word in all::<Element>(content, "[data-word]") {
        let off = word.get_attribute("aria-pressed").as_deref() == Some("false")
            && (blanks.len() >= MAX_BLANKS
                || !word.text_content().unwrap_or_default().chars().any(char::is_alphanumeric));
        set_attr(&word, "aria-disabled", off.then_some("true"));
    }
    let deck = making.deck.borrow();
    let has_deck = matches!(&*making.decks.borrow(), Some(Ok(_)))
        && (*deck != NEW_DECK || !making.new_title.borrow().trim().is_empty());
    let answered = if cloze {
        !blanks.is_empty() && cloze_safe(&text)
    } else {
        find::<HtmlTextAreaElement>(content, "[data-front]").is_some_and(|at| !at.value().trim().is_empty())
    };
    let ready = has_deck && inside && fits && answered && !making.busy.get();
    if let Some(add) = find::<Element>(content, "[data-act=add]") {
        set_attr(&add, "disabled", (!ready).then_some(""));
    }
    ready
}

fn click(making: &Rc<Making>, event: &Event) {
    let Some(target) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
    if let Ok(Some(word)) = target.closest("[data-word]") {
        if word.get_attribute("aria-disabled").is_none() {
            let on = word.get_attribute("aria-pressed").as_deref() == Some("true");
            set_attr(&word, "aria-pressed", Some(if on { "false" } else { "true" }));
            check(making);
        }
        return;
    }
    match dom::act(event).as_deref() {
        Some(shape @ ("basic" | "cloze")) => {
            making.cloze.set(shape == "cloze");
            draw(making);
        }
        Some("retry") => {
            *making.decks.borrow_mut() = None;
            draw_decks(making);
            let making = making.clone();
            leptos::task::spawn_local(async move { load(&making).await });
        }
        Some("skip") => advance(making),
        Some("add") => {
            if !check(making) {
                return;
            }
            let id = making.sources[making.step.get()].id.clone();
            let text = passage(making).trim().to_owned();
            let item = if making.cloze.get() {
                // The blanks count the words of the trimmed passage, as the server splits it.
                let deletions: Vec<Value> = picked(making).into_iter().map(|i| json!({ "from": i, "to": i })).collect();
                json!({ "highlightId": id, "shape": "cloze", "text": text, "deletions": deletions })
            } else {
                let front = find::<HtmlTextAreaElement>(making.dialog.content(), "[data-front]").map(|at| at.value());
                json!({ "highlightId": id, "shape": "basic", "text": text, "front": front.unwrap_or_default().trim() })
            };
            making.items.borrow_mut().push(item);
            advance(making);
        }
        _ => {}
    }
}

fn advance(making: &Rc<Making>) {
    if making.step.get() + 1 < making.sources.len() {
        making.step.set(making.step.get() + 1);
        making.cloze.set(false);
        draw(making);
    } else if making.items.borrow().is_empty() {
        making.dialog.close();
    } else {
        save(making);
    }
}

fn save(making: &Rc<Making>) {
    making.busy.set(true);
    check(making);
    let making = making.clone();
    leptos::task::spawn_local(async move {
        #[derive(Deserialize)]
        struct Created {
            id: String,
        }
        #[derive(Deserialize)]
        struct Made {
            created: usize,
        }
        let done = async {
            let mut deck = making.deck.borrow().clone();
            let title = if deck == NEW_DECK {
                let title = making.new_title.borrow().trim().to_owned();
                let created: Created = api::send("POST", "/api/study/decks", &json!({ "title": title })).await?;
                deck = created.id.clone();
                // A second try after a failed save must not make a second deck.
                *making.deck.borrow_mut() = created.id.clone();
                if let Some(Ok(decks)) = &mut *making.decks.borrow_mut() {
                    decks.push(Deck { id: created.id, title: title.clone() });
                }
                title
            } else {
                let decks = making.decks.borrow();
                let found = decks.as_ref().and_then(|d| d.as_ref().ok()).and_then(|d| d.iter().find(|d| d.id == deck));
                found.map(|d| d.title.clone()).unwrap_or_default()
            };
            let items = making.items.borrow().clone();
            let body = json!({ "deckId": deck, "items": items });
            let made: Made = api::send("POST", "/api/study/highlight-cards", &body).await?;
            Ok::<_, api::ApiError>((made.created, title))
        }
        .await;
        making.busy.set(false);
        let t = use_t("highlight-cards");
        match done {
            Ok((count, deck)) => {
                let words = t.count("made", "Card added to {{deck}}.", "{{count}} cards added to {{deck}}.", count);
                toast::success(words.replace("{{deck}}", &deck));
                making.dialog.close();
                (making.made)();
            }
            Err(_) => {
                toast::error(t.s("failed", "Could not add the card. Try again."));
                // The last card is filled in again.
                making.items.borrow_mut().pop();
                draw_decks(&making);
                check(&making);
            }
        }
    });
}

/// The arrow keys move between the words, one tab stop for them all.
fn arrows(making: &Making, event: KeyboardEvent) {
    let Some(at) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
    if !at.has_attribute("data-word") {
        return;
    }
    let words: Vec<Element> = all::<Element>(making.dialog.content(), "[data-word]")
        .into_iter()
        .filter(|w| w.text_content().unwrap_or_default().chars().any(char::is_alphanumeric))
        .collect();
    let Some(here) = words.iter().position(|w| *w == at) else { return };
    let to = match event.key().as_str() {
        "ArrowRight" | "ArrowDown" => (here + 1).min(words.len() - 1),
        "ArrowLeft" | "ArrowUp" => here.saturating_sub(1),
        "Home" => 0,
        "End" => words.len() - 1,
        _ => return,
    };
    event.prevent_default();
    set_attr(&at, "tabindex", Some("-1"));
    set_attr(&words[to], "tabindex", Some("0"));
    focus(&words[to]);
}
