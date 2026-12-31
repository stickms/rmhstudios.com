//! "Make a card" from a saved highlight (`MakeCardDialog.tsx`): a question with the passage as the answer, or the
//! passage with words blanked, into one of the member's decks. The widget splits, blanks and measures the words.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent};

use super::super::api;
use super::super::dom::{self, all, esc, find, set_attr};
use super::Tools;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{GHOST, PRIMARY};
use crate::ui::history::tab_class;

const SIDE_MAX: usize = 500;
const BLANKS_MAX: usize = 5;
const NEW_DECK: &str = "__new__";
const FIELD: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2 text-base sm:text-sm \
    text-site-text placeholder:text-site-text-muted";
const WORD: &str = "t-body min-h-9 pointer-coarse:min-h-11 rounded-site border px-2 text-start";

#[derive(Deserialize)]
struct Word {
    text: String,
    selectable: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Measure {
    in_highlight: bool,
    words: Vec<Word>,
    built: bool,
    ok: bool,
    length: usize,
    max: usize,
}

#[derive(Deserialize)]
struct Deck {
    id: String,
    title: String,
}

#[derive(Default)]
struct State {
    cloze: bool,
    /// The blanked words, and the passage they were picked in: edit it and they are gone.
    picks: BTreeSet<usize>,
    picked_in: String,
    /// The decks, once they are here.
    decks: Option<Vec<Deck>>,
    /// The word the arrow keys are on.
    active: usize,
    busy: bool,
}

struct Card {
    tools: Tools,
    id: String,
    exact: String,
    dialog: Dialog,
    state: RefCell<State>,
}

pub fn open(tools: &Tools, id: &str, exact: &str, note: Option<&str>) {
    let t = use_t("highlight-cards");
    let front: String = note.unwrap_or_default().chars().take(SIDE_MAX).collect();
    let tab = |name: &str, on: bool, words: &str| {
        [
            r#"<button type="button" role="tab" aria-selected=""#,
            if on { "true" } else { "false" },
            r#"" class=""#,
            &tab_class(on),
            r#"" data-act=""#,
            name,
            "\">",
            &esc(words),
            "</button>",
        ]
        .concat()
    };
    let label = |id: &str, words: &str| {
        [r#"<label for=""#, id, r#"" class="t-label block">"#, &esc(words), "</label>"].concat()
    };
    let html = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("title", "Make a card")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("dialog-hint", "The card keeps a private link back to this highlight.")),
        r#"</p></div><div class="space-y-1.5">"#,
        &label("hc-deck", t.s("deck-label", "Deck")),
        r#"<div data-decks=""><div data-slot="skeleton" aria-hidden="true" class="h-10 w-full rounded-site bg-site-bg-subtle"></div></div></div><div class="space-y-4"><div role="tablist" class="flex gap-4" aria-label=""#,
        &esc(t.s("shape-label", "Kind of card")),
        "\">",
        &tab("basic", true, t.s("shape-basic", "Question and passage")),
        &tab("cloze", false, t.s("shape-cloze", "Fill in the blank")),
        r#"</div><div class="space-y-1.5" data-front="">"#,
        &label("hc-front", t.s("front-label", "Question")),
        r#"<textarea data-slot="textarea" id="hc-front" dir="auto" rows="2" maxlength="500" class=""#,
        FIELD,
        r#"" placeholder=""#,
        &esc(t.s("front-placeholder", "What does this passage answer?")),
        "\">",
        &esc(&front),
        r#"</textarea></div><div class="space-y-1.5"><label for="hc-passage" class="t-label block" data-passage-label=""></label><textarea data-slot="textarea" id="hc-passage" dir="auto" rows="5" class=""#,
        FIELD,
        r#"" aria-describedby="hc-note">"#,
        &esc(exact),
        r#"</textarea><p id="hc-note" class="t-meta" role="status"></p></div><div data-words=""></div><div class="flex flex-wrap justify-end gap-2"><button type="button" data-slot="button" data-variant="primary" data-size="default" class=""#,
        PRIMARY,
        r#"" data-act="add" disabled>"#,
        &esc(t.s("add-card", "Add card")),
        r#"</button></div></div><div class=""#,
        dialog::FOOTER,
        r#""><button type="button" data-slot="button" data-variant="ghost" data-size="default" class=""#,
        GHOST,
        r#"" data-act="dismiss">"#,
        &esc(t.s("cancel", "Cancel")),
        "</button></div>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::LG), &html, || {}) else { return };
    let card = Rc::new(Card {
        tools: tools.clone(),
        id: id.to_owned(),
        exact: exact.to_owned(),
        dialog: dialog.clone(),
        state: RefCell::default(),
    });
    let this = card.clone();
    dialog.on("click", move |_, event| {
        if let Some(act) = dom::act(&event) {
            press(&this, &act);
        }
    });
    let this = card.clone();
    dialog.on("input", move |_, _| refresh(&this));
    let this = card.clone();
    dialog.on("change", move |_, _| refresh(&this));
    let this = card.clone();
    dialog.on("keydown", move |_, event| arrows(&this, event.unchecked_ref()));
    refresh(&card);
    decks(card);
}

fn decks(card: Rc<Card>) {
    spawn_local(async move {
        #[derive(Deserialize)]
        struct Decks {
            mine: Vec<Deck>,
        }
        let answer = api::get::<Decks>("/api/study/decks").await;
        let Some(host) = find::<Element>(card.dialog.content(), "[data-decks]") else { return };
        let t = use_t("highlight-cards");
        match answer {
            Ok(decks) => {
                let mut options = String::new();
                for deck in &decks.mine {
                    options += &[r#"<option value=""#, &esc(&deck.id), "\">", &esc(&deck.title), "</option>"].concat();
                }
                let name = esc(t.s("new-deck-name", "New deck name"));
                host.set_inner_html(
                    &[
                        r#"<div class="space-y-1.5 arrive"><select data-slot="select" id="hc-deck" class="h-10 cursor-pointer "#,
                        FIELD,
                        "\">",
                        &options,
                        r#"<option value=""#,
                        NEW_DECK,
                        "\">",
                        &esc(t.s("new-deck", "New deck…")),
                        r#"</option></select><input data-slot="input" id="hc-new" dir="auto" maxlength="100" class="h-10 "#,
                        FIELD,
                        r#"" aria-label=""#,
                        &name,
                        r#"" placeholder=""#,
                        &name,
                        "\"></div>",
                    ]
                    .concat(),
                );
                card.state.borrow_mut().decks = Some(decks.mine);
            }
            Err(_) => host.set_inner_html(
                &[
                    r#"<p class="t-body text-site-text-muted" role="alert">"#,
                    &esc(t.s("decks-failed", "Could not load your decks.")),
                    r#" <button type="button" data-slot="button" data-variant="ghost" data-size="default" class=""#,
                    GHOST,
                    r#"" data-act="retry">"#,
                    &esc(t.s("retry", "Try again")),
                    "</button></p>",
                ]
                .concat(),
            ),
        }
        refresh(&card);
    });
}

fn value(card: &Card, selector: &str) -> String {
    let Some(element) = find::<Element>(card.dialog.content(), selector) else { return String::new() };
    if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        element.dyn_ref::<HtmlInputElement>().map(HtmlInputElement::value).unwrap_or_default()
    }
}

fn measure(card: &Card) -> Option<Measure> {
    let state = card.state.borrow();
    let picks: Vec<usize> = state.picks.iter().copied().collect();
    let shape = if state.cloze { "cloze" } else { "basic" };
    let args = [
        shape.into(),
        value(card, "#hc-passage").into(),
        card.exact.as_str().into(),
        serde_json::to_string(&picks).ok()?.into(),
    ];
    card.tools.read("card", &args)
}

/// The labels, the note under the passage, the words and whether the card can be added.
fn refresh(card: &Card) {
    let content = card.dialog.content();
    let passage = value(card, "#hc-passage").trim().to_owned();
    {
        let mut state = card.state.borrow_mut();
        if state.picked_in != passage {
            state.picks.clear();
            state.active = 0;
            state.picked_in = passage;
        }
    }
    let Some(measure) = measure(card) else { return };
    let t = use_t("highlight-cards");
    let (cloze, busy, has_decks) = {
        let state = card.state.borrow();
        (state.cloze, state.busy, state.decks.is_some())
    };
    if let Some(label) = find::<Element>(content, "[data-passage-label]") {
        label.set_text_content(Some(if cloze {
            t.s("passage-label-cloze", "Passage")
        } else {
            t.s("passage-label-basic", "Answer (the passage)")
        }));
    }
    if let Some(front) = find::<Element>(content, "[data-front]") {
        set_attr(&front, "hidden", cloze.then_some(""));
    }
    let count: [(&str, &dyn std::fmt::Display); 2] = [("used", &measure.length), ("max", &measure.max)];
    let note = if !measure.in_highlight {
        t.s("not-in-highlight", "The text must stay part of your highlight. Trim it; do not rewrite it.").into()
    } else if !measure.ok {
        t.with("too-long", "Too long: {{used}} of {{max}} characters. Trim the passage.", &count)
    } else {
        t.with("length", "{{used}} of {{max}} characters", &count)
    };
    if let Some(said) = find::<Element>(content, "#hc-note") {
        said.set_text_content(Some(&note));
    }
    if let Some(area) = find::<Element>(content, "#hc-passage") {
        set_attr(&area, "aria-invalid", (!measure.in_highlight || !measure.ok).then_some("true"));
    }
    let new = value(card, "#hc-deck") == NEW_DECK;
    if let Some(input) = find::<Element>(content, "#hc-new") {
        set_attr(&input, "hidden", (!new).then_some(""));
    }
    words(card, &measure, cloze);
    let front = value(card, "#hc-front").trim().chars().count();
    let deck = has_decks && (!new || !value(card, "#hc-new").trim().is_empty());
    let ready = deck
        && !busy
        && measure.in_highlight
        && measure.ok
        && if cloze { measure.built } else { front > 0 && front <= SIDE_MAX };
    if let Some(add) = find::<Element>(content, "[data-act=add]") {
        set_attr(&add, "disabled", (!ready).then_some(""));
    }
}

/// The words of the passage as toggles: one tab stop, arrows between them.
fn words(card: &Card, measure: &Measure, cloze: bool) {
    let Some(host) = find::<Element>(card.dialog.content(), "[data-words]") else { return };
    if !cloze || !measure.in_highlight {
        host.set_inner_html("");
        return;
    }
    let t = use_t("highlight-cards");
    let held = document().active_element().filter(|a| host.contains(Some(a))).is_some();
    let state = card.state.borrow();
    let full = state.picks.len() >= BLANKS_MAX;
    let current = if measure.words.get(state.active).is_some_and(|w| w.selectable) {
        state.active
    } else {
        measure.words.iter().position(|w| w.selectable).unwrap_or(0)
    };
    let mut buttons = String::new();
    for (at, word) in measure.words.iter().enumerate() {
        let on = state.picks.contains(&at);
        let off = !word.selectable || (!on && full);
        let look =
            if on { " border-site-text bg-site-text text-site-bg" } else { " border-site-border text-site-text" };
        buttons += &[
            r#"<button type="button" aria-pressed=""#,
            if on { "true" } else { "false" },
            "\"",
            if off { r#" aria-disabled="true""# } else { "" },
            r#" tabindex=""#,
            if at == current { "0" } else { "-1" },
            r#"" data-act="word:"#,
            &at.to_string(),
            r#"" class=""#,
            WORD,
            look,
            if off { " text-site-text-muted" } else { "" },
            "\">",
            &esc(&word.text),
            "</button>",
        ]
        .concat();
    }
    let blanks =
        t.count("blank-count", "{{count}} blank, one card", "{{count}} blanks, one card each", state.picks.len());
    host.set_inner_html(
        &[
            r#"<div class="space-y-1.5"><p class="t-label">"#,
            &esc(&t.with("pick-words", "Choose up to {{max}} words to blank", &[("max", &BLANKS_MAX)])),
            r#"</p><div role="group" dir="auto" class="flex flex-wrap gap-1.5" aria-label=""#,
            &esc(t.s("words-group", "Words in the passage")),
            "\">",
            &buttons,
            r#"</div><p class="t-meta">"#,
            &esc(&blanks),
            "</p></div>",
        ]
        .concat(),
    );
    if held && let Some(button) = find::<Element>(&host, "button[tabindex=\"0\"]") {
        dom::focus(&button);
    }
}

fn arrows(card: &Card, event: &KeyboardEvent) {
    let Some(host) = find::<Element>(card.dialog.content(), "[data-words] [role=group]") else { return };
    let active = document().active_element();
    if !host.contains(active.as_deref()) {
        return;
    }
    let buttons = all::<Element>(&host, "button");
    let open: Vec<usize> = (0..buttons.len())
        .filter(|&at| measure(card).is_some_and(|m| m.words.get(at).is_some_and(|w| w.selectable)))
        .collect();
    let at = buttons.iter().position(|b| active.as_ref().is_some_and(|a| a.is_same_node(Some(b))));
    let Some(here) = at.and_then(|at| open.iter().position(|&o| o == at)) else { return };
    let to = match event.key().as_str() {
        "ArrowRight" | "ArrowDown" => open.get(here + 1),
        "ArrowLeft" | "ArrowUp" => here.checked_sub(1).and_then(|i| open.get(i)),
        "Home" => open.first(),
        "End" => open.last(),
        _ => return,
    };
    event.prevent_default();
    let Some(&to) = to else { return };
    card.state.borrow_mut().active = to;
    for (at, button) in buttons.iter().enumerate() {
        set_attr(button, "tabindex", Some(if at == to { "0" } else { "-1" }));
    }
    if let Some(button) = buttons.get(to) {
        dom::focus(button);
    }
}

fn press(card: &Rc<Card>, act: &str) {
    match act {
        "basic" | "cloze" => {
            card.state.borrow_mut().cloze = act == "cloze";
            for name in ["basic", "cloze"] {
                if let Some(tab) = find::<Element>(card.dialog.content(), &["[data-act=", name, "]"].concat()) {
                    set_attr(&tab, "aria-selected", Some(if name == act { "true" } else { "false" }));
                    set_attr(&tab, "class", Some(&tab_class(name == act)));
                }
            }
            refresh(card);
        }
        "retry" => decks(card.clone()),
        "add" => add(card.clone()),
        other => {
            let Some(at) = other.strip_prefix("word:").and_then(|at| at.parse::<usize>().ok()) else { return };
            {
                let mut state = card.state.borrow_mut();
                state.active = at;
                if !state.picks.remove(&at) && state.picks.len() < BLANKS_MAX {
                    state.picks.insert(at);
                }
            }
            refresh(card);
        }
    }
}

fn add(card: Rc<Card>) {
    let passage = value(&card, "#hc-passage").trim().to_owned();
    let item = {
        let state = card.state.borrow();
        if state.cloze {
            let deletions: Vec<Value> = state.picks.iter().map(|&i| json!({ "from": i, "to": i })).collect();
            json!({ "highlightId": card.id, "shape": "cloze", "text": passage, "deletions": deletions })
        } else {
            let front = value(&card, "#hc-front").trim().to_owned();
            json!({ "highlightId": card.id, "shape": "basic", "text": passage, "front": front })
        }
    };
    let chosen = value(&card, "#hc-deck");
    let title = value(&card, "#hc-new").trim().to_owned();
    card.state.borrow_mut().busy = true;
    refresh(&card);
    spawn_local(async move {
        #[derive(Deserialize)]
        struct Made {
            created: usize,
        }
        #[derive(Deserialize)]
        struct NewDeck {
            id: String,
        }
        let answer = async {
            let (deck, name) = if chosen == NEW_DECK {
                let made: NewDeck = api::send("POST", "/api/study/decks", &json!({ "title": title })).await?;
                // A retry after a failed save must not make a second deck.
                if let Some(select) = find::<HtmlSelectElement>(card.dialog.content(), "#hc-deck") {
                    let option = [r#"<option value=""#, &esc(&made.id), "\">", &esc(&title), "</option>"].concat();
                    let _ = select.insert_adjacent_html("afterbegin", &option);
                    select.set_value(&made.id);
                }
                if let Some(decks) = card.state.borrow_mut().decks.as_mut() {
                    decks.push(Deck { id: made.id.clone(), title: title.clone() });
                }
                (made.id, title)
            } else {
                let name = card
                    .state
                    .borrow()
                    .decks
                    .as_ref()
                    .and_then(|d| d.iter().find(|d| d.id == chosen).map(|d| d.title.clone()));
                (chosen, name.unwrap_or_default())
            };
            let body = json!({ "deckId": deck, "items": [item] });
            let made: Made = api::send("POST", "/api/study/highlight-cards", &body).await?;
            Ok::<_, api::ApiError>((made.created, name))
        }
        .await;
        let t = use_t("highlight-cards");
        match answer {
            Ok((created, deck)) => {
                let words = t.count("made", "Card added to {{deck}}.", "{{count}} cards added to {{deck}}.", created);
                toast::success(words.replace("{{deck}}", &deck));
                card.dialog.close();
            }
            Err(_) => {
                toast::error(t.s("failed", "Could not add the card. Try again."));
                card.state.borrow_mut().busy = false;
                refresh(&card);
            }
        }
    });
}
