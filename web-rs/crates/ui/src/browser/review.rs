//! What works on /study/review: turning a card, grading it, taking the answer back, the keys, reading aloud, the
//! card's history. The whole batch is here from the start, so the next card never waits for anything.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::{document, set_timeout, window};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, HtmlAudioElement, HtmlElement, HtmlImageElement, HtmlSelectElement, KeyboardEvent,
    SpeechSynthesisUtterance, SpeechSynthesisVoice,
};

use super::dom::{self, all, find, set_attr};
use super::outbox::{self, Heard};
use super::{api, listen, page_locale, storage};
use crate::calc::html::esc;
use crate::calc::review::{self, Act, Batch, Card, Item, LEECH_THRESHOLD};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;
use crate::ui::button::{Size, Variant, html as button_html};

/// The keys of `lib/study/listen-prefs.ts` and `lib/reading/listen-prefs.ts`.
const LISTEN_KEY: &str = "rmh:study:listen";
const RATE_KEY: &str = "rmh-listen-prefs";
/// `CARD_SOUND_MAX_MS`.
const SOUND_MAX_S: f64 = 15.0;
/// A second press this soon after a grade was meant for the card that has gone.
const TWICE_MS: f64 = 300.0;

#[derive(Clone)]
struct Done {
    at: usize,
    act: Act,
}

struct State {
    cards: Vec<Card>,
    at: usize,
    next: Option<String>,
    learn_more: Vec<review::Paced>,
    revealed: bool,
    reviewed: usize,
    set_aside: usize,
    /// What `u` takes back.
    last: Option<Done>,
    graded_at: f64,
    last_key: (String, f64),
    listen: bool,
    delay: u32,
    rate: f32,
    /// What a finished side or a passed wait is checked against.
    turn: u32,
    sound: Option<HtmlAudioElement>,
    speaking: Option<(SpeechSynthesisUtterance, Closure<dyn FnMut()>)>,
    fetching: bool,
}

struct Page {
    table: Element,
    user: String,
    folder: Option<String>,
    /// The deck's address, when the review is of one deck.
    home: Option<String>,
    state: RefCell<State>,
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn zone() -> String {
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    super::field(&format.resolved_options(), "timeZone").as_string().unwrap_or_else(|| "UTC".to_owned())
}

fn encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

pub fn attach() {
    let Some(table) = document().query_selector(".rv-table[data-review]").ok().flatten() else { return };
    let Some(data) = find::<Element>(&table, "[data-batch]").and_then(|s| s.text_content()) else { return };
    let Ok(mut batch) = serde_json::from_str::<Batch>(&data) else { return };
    let user = attr(&table, "data-user");
    let folder = web_sys::UrlSearchParams::new_with_str(&window().location().search().unwrap_or_default())
        .ok()
        .and_then(|q| q.get("folder"));
    // What was answered and has not reached the server is not asked again.
    let waiting = outbox::change(|items| {
        review::release(items);
        items.clone()
    });
    let drawn = batch.cards.first().map(|c| c.id.clone());
    review::without_answered(&mut batch.cards, &waiting, &user);
    let (listen_on, delay) = listen_prefs();
    let page = Rc::new(Page {
        home: table.get_attribute("data-home"),
        table,
        user,
        folder,
        state: RefCell::new(State {
            cards: batch.cards,
            at: 0,
            next: batch.next,
            learn_more: batch.learn_more,
            revealed: false,
            reviewed: 0,
            set_aside: 0,
            last: None,
            graded_at: -1e9,
            last_key: (String::new(), -1e9),
            listen: listen_on && synth().is_some(),
            delay,
            rate: rate(),
            turn: 0,
            sound: None,
            speaking: None,
            fetching: false,
        }),
    });
    hear(&page);
    wire(&page);
    controls(&page);
    let first = page.state.borrow().cards.first().map(|c| c.id.clone());
    if first != drawn {
        show(&page);
    } else {
        ahead(&page);
        speak(&page);
    }
    outbox::pump(page.user.clone());
    waiting_line(&page);
    // The server counted a paced deck's new cards in UTC.
    if page.home.is_some() {
        retarget(&page);
    } else if zone() != "UTC" && !page.state.borrow().cards.is_empty() {
        again_in_zone(page);
    }
}

/// The same queue in the reader's zone, taken only while nothing has been done with this one.
fn again_in_zone(page: Rc<Page>) {
    spawn_local(async move {
        let Some(mut batch) = fetch(&page, None).await.ok() else { return };
        review::without_answered(&mut batch.cards, &outbox::items(), &page.user);
        let changed = {
            let mut s = page.state.borrow_mut();
            let untouched = s.at == 0 && s.reviewed == 0 && s.set_aside == 0 && !s.revealed;
            let differs = batch.cards.iter().map(|c| &c.id).ne(s.cards.iter().map(|c| &c.id));
            if untouched {
                s.next = batch.next;
                s.learn_more = batch.learn_more;
                if differs {
                    s.cards = batch.cards;
                }
            }
            untouched && differs
        };
        if changed {
            show(&page);
        }
    });
}

async fn fetch(page: &Page, after: Option<&str>) -> Result<Batch, u16> {
    let mut path = ["/api/study/review?tz=", &encoded(&zone())].concat();
    if let Some(after) = after {
        path += &["&after=", &encoded(after)].concat();
    }
    if let Some(folder) = &page.folder {
        path += &["&folder=", &encoded(folder)].concat();
    }
    api::get::<Batch>(&path).await.map_err(|e| e.status)
}

// ─── The card ───────────────────────────────────────────────────────────

fn part(page: &Page, selector: &str) -> Option<Element> {
    find::<Element>(&page.table, selector)
}

/// The card at `at`, or what stands where there is none.
fn show(page: &Rc<Page>) {
    hush(page);
    let (card, at, total) = {
        let mut s = page.state.borrow_mut();
        s.revealed = false;
        (s.cards.get(s.at).cloned(), s.at, s.cards.len())
    };
    set_attr(&page.table, "data-revealed", None);
    if let Some(bar) = part(page, ".rv-bar span") {
        let done = if total == 0 { 0.0 } else { at as f64 / total as f64 };
        dom::set_style(&bar, "transform", Some(&["scaleX(", &done.to_string(), ")"].concat()));
    }
    if let Some(count) = part(page, ".rv-count") {
        let text = card.as_ref().map(|_| [(at + 1).to_string(), total.to_string()].join(" / "));
        count.set_text_content(text.as_deref());
    }
    let Some(card) = card else { return finish(page) };
    set_attr(&page.table, "data-mode", None);
    if let Some(holder) = part(page, "[data-card]") {
        holder.set_inner_html(&review::face(&card));
        dom::set_style(&holder, "scroll-margin-top", Some("8rem"));
    }
    ahead(page);
    speak(page);
}

/// The next card's pictures, and no more.
fn ahead(page: &Page) {
    let s = page.state.borrow();
    let Some(next) = s.cards.get(s.at + 1) else { return };
    for picture in [&next.front_image, &next.back_image].into_iter().flatten() {
        if let Ok(image) = HtmlImageElement::new() {
            image.set_src(&picture.url);
        }
    }
}

fn blank(page: &Page, html: &str) {
    set_attr(&page.table, "data-mode", Some("blank"));
    let Some(blank) = part(page, "[data-blank]") else { return };
    blank.set_inner_html(html);
    retarget(page);
}

/// In a deck's review "Back to decks" is the way back to that deck.
fn retarget(page: &Page) {
    let Some(home) = &page.home else { return };
    let list = super::localized("/study");
    for link in all::<Element>(&page.table, "[data-blank] a") {
        if link.get_attribute("href").as_deref() == Some(list.as_str()) {
            set_attr(&link, "href", Some(home));
            link.set_text_content(Some(use_t("study-editor").s("back-to-deck", "Back to deck")));
        }
    }
}

fn finish(page: &Rc<Page>) {
    let html = {
        let s = page.state.borrow();
        if s.cards.is_empty() && s.reviewed == 0 && s.set_aside == 0 {
            review::empty()
        } else {
            review::finished(s.reviewed, s.set_aside, &s.learn_more, s.next.is_some())
        }
    };
    blank(page, &html);
    if let Some(bar) = part(page, ".rv-bar span") {
        dom::set_style(&bar, "transform", Some("scaleX(1)"));
    }
    // A deck's review ends on the deck, once its answers are there.
    if page.home.is_some() && page.state.borrow().reviewed + page.state.borrow().set_aside > 0 {
        return send_all(page);
    }
    // The last answer can still be taken back for a moment, then it goes without being asked.
    let (held, last) = (page.clone(), page.state.borrow().reviewed + page.state.borrow().set_aside);
    set_timeout(
        move || {
            let s = held.state.borrow();
            if s.reviewed + s.set_aside == last && s.at >= s.cards.len() {
                drop(s);
                send_all(&held);
            }
        },
        Duration::from_secs(8),
    );
}

fn send_all(page: &Page) {
    outbox::change(|items| review::release(items));
    page.state.borrow_mut().last = None;
    undo_button(page);
    outbox::pump(page.user.clone());
}

fn reveal(page: &Rc<Page>) {
    {
        let mut s = page.state.borrow_mut();
        if s.revealed || s.cards.get(s.at).is_none() {
            return;
        }
        s.revealed = true;
    }
    hush(page);
    let held = document().active_element().filter(|a| a.get_attribute("data-act").as_deref() == Some("show"));
    set_attr(&page.table, "data-revealed", Some(""));
    // The button that was pressed is gone. Not onto a grade: a second Space would give it.
    if held.is_some()
        && let Some(card) = part(page, "[data-card]")
    {
        set_attr(&card, "tabindex", Some("-1"));
        dom::focus(&card);
    }
    speak(page);
}

// ─── Answers ────────────────────────────────────────────────────────────

fn add(page: &Page, card: &str, act: Act) {
    let item = Item { user: page.user.clone(), card: card.to_owned(), act, at: outbox::now(), held: true, unsure: 0.0 };
    outbox::change(|items| {
        review::release(items);
        items.push(item);
    });
}

fn notice(page: &Page, text: &str, undo: bool) {
    let Some(line) = part(page, "[data-notice]") else { return };
    set_attr(&line, "hidden", text.is_empty().then_some(""));
    let button = if undo && !text.is_empty() {
        button_html("ghost", "sm", Variant::Ghost.class(Size::Sm), "undo", &esc(&attr(&page.table, "data-undo")))
    } else {
        String::new()
    };
    line.set_inner_html(&[esc(text), " ".to_owned(), button].concat());
}

fn undo_button(page: &Page) {
    if let Some(button) = part(page, ".rv-progress [data-act=undo]") {
        set_attr(&button, "hidden", page.state.borrow().last.is_none().then_some(""));
    }
}

fn waiting_line(page: &Page) {
    let Some(line) = part(page, "[data-waiting]") else { return };
    // Only what has been tried and not heard of: an answer still held, or in the air, is not news.
    let count = outbox::items().iter().filter(|i| i.user == page.user && !i.held).count();
    let offline = !window().navigator().on_line() || line.has_attribute("data-failed");
    set_attr(&line, "hidden", (count == 0 || !offline).then_some(""));
    let words = attr(&page.table, if count == 1 { "data-waiting-one" } else { "data-waiting-many" });
    line.set_text_content(Some(&words.replace("{{count}}", &count.to_string())));
}

/// The card is answered and the next one is here.
fn act(page: &Rc<Page>, act: Act, at_time: f64) {
    let card = {
        let mut s = page.state.borrow_mut();
        let Some(card) = s.cards.get(s.at).cloned() else { return };
        s.last = Some(Done { at: s.at, act });
        match act {
            Act::Grade(_) => s.reviewed += 1,
            Act::Suspend(_) => s.set_aside += 1,
        }
        s.graded_at = at_time;
        s.at += 1;
        card
    };
    add(page, &card.id, act);
    match act {
        Act::Suspend(_) => notice(page, &attr(&page.table, "data-suspended"), true),
        Act::Grade(_) => notice(page, "", false),
    }
    undo_button(page);
    show(page);
    outbox::pump(page.user.clone());
}

fn undo(page: &Rc<Page>) {
    let Some(done) = page.state.borrow_mut().last.take() else { return };
    let card = page.state.borrow().cards.get(done.at).map(|c| c.id.clone());
    let Some(card) = card else { return };
    let taken = outbox::change(|items| {
        let held = items.iter().rposition(|i| i.user == page.user && i.card == card && i.held);
        held.map(|at| items.remove(at))
    });
    // A suspension that has already gone is lifted again; a grade that has gone stays.
    if taken.is_none() {
        if !matches!(done.act, Act::Suspend(_)) {
            undo_button(page);
            return;
        }
        add(page, &card, Act::Suspend(false));
        send_all(page);
        toast::success(attr(&page.table, "data-unsuspended"));
    }
    {
        let mut s = page.state.borrow_mut();
        s.at = done.at;
        match done.act {
            Act::Grade(_) => s.reviewed = s.reviewed.saturating_sub(1),
            Act::Suspend(_) => s.set_aside = s.set_aside.saturating_sub(1),
        }
    }
    notice(page, "", false);
    undo_button(page);
    show(page);
    // A grade taken back is given again from the answer's side.
    if matches!(done.act, Act::Grade(_)) {
        reveal(page);
        toast::info(attr(&page.table, "data-undone"));
    }
}

/// What the queue of answers says back.
fn hear(page: &Rc<Page>) {
    let held = page.clone();
    outbox::listen_with(move |heard| {
        if !held.table.is_connected() {
            return;
        }
        match heard {
            Heard::Saved { item, leech } => {
                if leech {
                    let front = held
                        .state
                        .borrow()
                        .cards
                        .iter()
                        .find(|c| c.id == item.card)
                        .map_or_else(String::new, |c| c.front.chars().take(60).collect());
                    held.state.borrow_mut().set_aside += 1;
                    let words = attr(&held.table, "data-leech")
                        .replace("{{count}}", &LEECH_THRESHOLD.to_string())
                        .replace("{{card}}", &front);
                    notice(&held, &words, false);
                }
                if let Some(line) = part(&held, "[data-waiting]") {
                    set_attr(&line, "data-failed", None);
                }
            }
            Heard::Refused(item) => {
                if let Act::Suspend(_) = item.act {
                    toast::error(attr(&held.table, "data-suspend-failed"));
                }
            }
            Heard::Kept => {
                if let Some(line) = part(&held, "[data-waiting]") {
                    set_attr(&line, "data-failed", Some(""));
                }
            }
            Heard::SignedOut => {
                toast::error(attr(&held.table, "data-signed-out"));
            }
        }
        waiting_line(&held);
        let done = {
            let s = held.state.borrow();
            s.at >= s.cards.len() && s.reviewed + s.set_aside > 0
        };
        let sent = !outbox::items().iter().any(|i| i.user == held.user);
        if let Some(home) = held.home.as_ref().filter(|_| done && sent) {
            super::stay::go(home);
        }
    });
}

// ─── Presses and keys ───────────────────────────────────────────────────

fn wire(page: &Rc<Page>) {
    let held = page.clone();
    listen(&page.table, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        match target.closest("[data-act]").ok().flatten() {
            Some(button) => press(&held, &button, event.time_stamp()),
            // The card itself turns.
            None => {
                let inside = target.closest("[data-card]").ok().flatten().is_some();
                let marked =
                    window().get_selection().ok().flatten().is_some_and(|s| !String::from(s.to_string()).is_empty());
                if inside && !marked && event.time_stamp() - held.state.borrow().graded_at > TWICE_MS {
                    reveal(&held);
                }
            }
        }
    });
    let held = page.clone();
    listen(&page.table, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        if select.has_attribute("data-delay") {
            held.state.borrow_mut().delay = select.value().parse().unwrap_or(5);
            keep_listen(&held);
            speak(&held);
        } else if select.has_attribute("data-rate") {
            let rate: f32 = select.value().parse().unwrap_or(1.0);
            held.state.borrow_mut().rate = rate;
            keep_rate(rate);
        }
    });
    let held = page.clone();
    listen(&window(), "keydown", false, move |event| {
        if held.table.is_connected() {
            key(&held, event.unchecked_into());
        }
    });
    let held = page.clone();
    listen(&window(), "online", false, move |_| outbox::pump(held.user.clone()));
    let held = page.clone();
    listen(&window(), "offline", false, move |_| waiting_line(&held));
    let held = page.clone();
    listen(&window(), "pagehide", false, move |_| {
        hush(&held);
        held.state.borrow_mut().last = None;
        outbox::farewell(&held.user);
    });
    let held = page.clone();
    listen(&window(), "pageshow", false, move |_| {
        undo_button(&held);
        outbox::pump(held.user.clone());
    });
    // A phone put away: what was held goes now, while it can.
    let held = page.clone();
    listen(&document(), "visibilitychange", false, move |_| {
        if document().visibility_state() == web_sys::VisibilityState::Hidden {
            send_all(&held);
        }
    });
}

fn press(page: &Rc<Page>, button: &Element, at_time: f64) {
    let twice = at_time - page.state.borrow().graded_at <= TWICE_MS;
    match attr(button, "data-act").as_str() {
        "show" if !twice => reveal(page),
        "grade" if !twice => {
            if let Ok(grade) = attr(button, "data-grade").parse() {
                act(page, Act::Grade(grade), at_time);
            }
        }
        "suspend" => act(page, Act::Suspend(true), at_time),
        "undo" => undo(page),
        "info" => info(page),
        "sound" => play(page, button),
        "zoom" => zoom(button),
        "listen" => toggle_listen(page),
        "replay" => speak(page),
        "more" => more(page),
        "again" => more(page),
        "learn" => learn(page, button),
        _ => {}
    }
}

fn key(page: &Rc<Page>, event: KeyboardEvent) {
    let pressed = event.key();
    let after_g = {
        let mut s = page.state.borrow_mut();
        let after = s.last_key.0 == "g" && event.time_stamp() - s.last_key.1 < 1500.0;
        s.last_key = (pressed.clone(), event.time_stamp());
        after
    };
    if event.meta_key() || event.alt_key() || event.default_prevented() {
        return;
    }
    let target = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok());
    let tag = target.as_ref().map(|t| t.tag_name()).unwrap_or_default();
    if matches!(tag.as_str(), "INPUT" | "TEXTAREA" | "SELECT") || target.is_some_and(|t| t.is_content_editable()) {
        return;
    }
    // While a dialog is open the keys are its own.
    if document().query_selector("[role=dialog]").ok().flatten().is_some() {
        return;
    }
    if event.ctrl_key() {
        if pressed == "z" && page.state.borrow().last.is_some() {
            event.prevent_default();
            undo(page);
        }
        return;
    }
    let (revealed, card) = {
        let s = page.state.borrow();
        (s.revealed, s.cards.get(s.at).cloned())
    };
    if pressed == "u" && page.state.borrow().last.is_some() {
        event.prevent_default();
        return undo(page);
    }
    let Some(card) = card else { return };
    // `g` then `p`, `a` or `i` is the site's own.
    match pressed.as_str() {
        "i" if !after_g => {
            event.prevent_default();
            info(page);
        }
        "p" if !after_g => {
            let selector = if revealed && card.back_sound.is_some() {
                "[data-act=sound][data-side=back]"
            } else {
                "[data-act=sound][data-side=front]"
            };
            if let Some(button) = part(page, selector) {
                event.prevent_default();
                play(page, &button);
            }
        }
        "a" if !after_g => {
            if page.state.borrow().listen {
                event.prevent_default();
                speak(page);
            }
        }
        " " | "Enter" if !revealed && tag != "BUTTON" && tag != "A" => {
            event.prevent_default();
            reveal(page);
        }
        // The answer is showing: a Space meant to turn the card must not scroll it away.
        " " if revealed && tag != "BUTTON" && tag != "A" => event.prevent_default(),
        "1" | "2" | "3" | "4" if revealed && !event.repeat() => {
            event.prevent_default();
            let grade: u8 = pressed.parse().unwrap_or(1);
            // Far enough from any press that a key is never taken for its echo.
            act(page, Act::Grade(grade - 1), event.time_stamp() - TWICE_MS);
        }
        _ => {}
    }
}

// ─── The end of a batch ─────────────────────────────────────────────────

fn more(page: &Rc<Page>) {
    if std::mem::replace(&mut page.state.borrow_mut().fetching, true) {
        return;
    }
    send_all(page);
    let after = page.state.borrow().next.clone();
    let held = page.clone();
    spawn_local(async move {
        let answer = fetch(&held, after.as_deref()).await;
        held.state.borrow_mut().fetching = false;
        match answer {
            Ok(mut batch) => {
                review::without_answered(&mut batch.cards, &outbox::items(), &held.user);
                {
                    let mut s = held.state.borrow_mut();
                    s.cards = batch.cards;
                    s.next = batch.next;
                    s.learn_more = batch.learn_more;
                    s.at = 0;
                }
                notice(&held, "", false);
                show(&held);
            }
            Err(404) if held.folder.is_some() => {
                blank(&held, &review::blank(&attr(&held.table, "data-folder-missing"), ""))
            }
            Err(_) => blank(&held, &review::failed()),
        }
    });
}

fn learn(page: &Rc<Page>, button: &Element) {
    let deck = attr(button, "data-deck");
    if button.has_attribute("disabled") {
        return;
    }
    set_attr(button, "disabled", Some(""));
    send_all(page);
    let (held, button) = (page.clone(), button.clone());
    spawn_local(async move {
        let path = ["/api/study/decks/", &encoded(&deck), "/pace"].concat();
        match api::send::<Value>("PATCH", &path, &json!({ "learnMore": true, "tz": zone() })).await {
            Ok(_) => {
                held.state.borrow_mut().next = None;
                more(&held);
            }
            Err(_) => {
                set_attr(&button, "disabled", None);
                toast::error(attr(&held.table, "data-learn-failed"));
            }
        }
    });
}

// ─── Sounds and reading aloud ───────────────────────────────────────────

fn synth() -> Option<web_sys::SpeechSynthesis> {
    if !js_sys::Reflect::has(&window(), &"speechSynthesis".into()).unwrap_or(false) {
        return None;
    }
    window().speech_synthesis().ok()
}

fn envelope(key: &str) -> Value {
    storage::read_json::<Value>(key).map_or(Value::Null, |v| v["d"].clone())
}

fn listen_prefs() -> (bool, u32) {
    let kept = envelope(LISTEN_KEY);
    let delay = kept["delay"].as_u64().filter(|d| [0, 3, 5, 8].contains(d)).unwrap_or(5);
    (kept["on"].as_bool().unwrap_or(false), delay as u32)
}

fn keep_listen(page: &Page) {
    let s = page.state.borrow();
    storage::write_json(LISTEN_KEY, &json!({ "v": 1, "d": { "on": s.listen, "delay": s.delay } }));
}

fn rate() -> f32 {
    envelope(RATE_KEY)["rate"].as_f64().filter(|r| (0.75..=2.0).contains(r)).map_or(1.0, |r| r as f32)
}

fn keep_rate(rate: f32) {
    let voice = envelope(RATE_KEY)["voiceURI"].clone();
    storage::write_json(RATE_KEY, &json!({ "v": 1, "d": { "rate": rate, "voiceURI": voice } }));
}

fn controls(page: &Page) {
    let s = page.state.borrow();
    if let Some(switch) = part(page, "[data-act=listen]") {
        set_attr(&switch, "aria-checked", Some(if s.listen { "true" } else { "false" }));
        set_attr(&switch, "class", Some(&crate::ui::history::switch_class(s.listen)));
        if let Some(thumb) = switch.first_element_child() {
            set_attr(&thumb, "class", Some(crate::ui::history::thumb_class(s.listen)));
        }
        if synth().is_none() {
            set_attr(&switch, "disabled", Some(""));
        }
    }
    if let Some(line) = part(page, "[data-unsupported]") {
        set_attr(&line, "hidden", synth().is_some().then_some(""));
    }
    if let Some(more) = part(page, ".rv-listening") {
        set_attr(&more, "hidden", (!s.listen).then_some(""));
    }
    for (name, value) in [("[data-delay]", s.delay.to_string()), ("[data-rate]", s.rate.to_string())] {
        if let Some(select) = find::<HtmlSelectElement>(&page.table, name) {
            select.set_value(&value);
        }
    }
}

fn toggle_listen(page: &Rc<Page>) {
    let on = !page.state.borrow().listen && synth().is_some();
    page.state.borrow_mut().listen = on;
    keep_listen(page);
    controls(page);
    hush(page);
    speak(page);
}

/// Stops whatever is being heard and forgets what it would have led to.
fn hush(page: &Page) {
    let mut s = page.state.borrow_mut();
    s.turn += 1;
    if let Some(sound) = s.sound.take() {
        sound.pause().ok();
        let _ = sound.remove_attribute("src");
    }
    if let Some((utterance, _)) = s.speaking.take() {
        utterance.set_onend(None);
        utterance.set_onerror(None);
    }
    drop(s);
    if let Some(synth) = synth() {
        synth.cancel();
    }
    for button in all::<Element>(&page.table, "[data-act=sound][aria-pressed=true]") {
        set_attr(&button, "aria-pressed", None);
        set_attr(&button, "aria-label", button.get_attribute("data-play").as_deref());
    }
}

/// Plays one of the card's recordings, then `done`. Nothing exists until it is asked for.
fn sound(page: &Rc<Page>, url: &str, button: Option<Element>, done: impl Fn() + 'static) {
    let Ok(audio) = HtmlAudioElement::new_with_src(url) else { return };
    let turn = page.state.borrow().turn;
    let held = page.clone();
    let ended = Rc::new(move || {
        if held.state.borrow().turn == turn {
            hush(&held);
            done();
        }
    });
    for name in ["ended", "error"] {
        let ended = ended.clone();
        listen(&audio, name, false, move |_| ended());
    }
    let watched = audio.clone();
    listen(&audio, "timeupdate", false, move |_| {
        if watched.current_time() >= SOUND_MAX_S {
            ended();
        }
    });
    if let Some(button) = &button {
        set_attr(button, "aria-pressed", Some("true"));
        set_attr(button, "aria-label", button.get_attribute("data-stop").as_deref());
    }
    let playing = audio.play();
    page.state.borrow_mut().sound = Some(audio);
    let held = page.clone();
    spawn_local(async move {
        let refused = match playing {
            Ok(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_err(),
            Err(_) => true,
        };
        if refused && held.state.borrow().turn == turn {
            hush(&held);
            if button.is_some() {
                toast::error(use_t("card-sound").s("play-failed", "The sound could not be played."));
            }
        }
    });
}

fn play(page: &Rc<Page>, button: &Element) {
    let playing = button.get_attribute("aria-pressed").is_some();
    hush(page);
    if !playing {
        sound(page, &attr(button, "data-url"), Some(button.clone()), || {});
    }
}

/// The front waits, then the answer shows itself.
fn after_side(page: &Rc<Page>, turn: u32) {
    let (revealed, delay) = {
        let s = page.state.borrow();
        if s.turn != turn {
            return;
        }
        (s.revealed, s.delay)
    };
    if revealed || delay == 0 {
        return;
    }
    let held = page.clone();
    set_timeout(
        move || {
            if held.state.borrow().turn == turn && held.table.is_connected() {
                reveal(&held);
            }
        },
        Duration::from_secs(u64::from(delay)),
    );
}

/// Says the side showing, when Listen is on.
fn speak(page: &Rc<Page>) {
    let (on, card, back, rate) = {
        let s = page.state.borrow();
        (s.listen, s.cards.get(s.at).cloned(), s.revealed, s.rate)
    };
    let Some(card) = card.filter(|_| on) else { return };
    hush(page);
    let turn = page.state.borrow().turn;
    let recording = if back { &card.back_sound } else { &card.front_sound };
    if let Some(recording) = recording {
        let held = page.clone();
        // Hushing to end it moves the turn on; the wait is counted against the new one.
        return sound(page, &recording.url, None, move || {
            let turn = held.state.borrow().turn;
            after_side(&held, turn);
        });
    }
    let Some(text) = review::spoken(&card, back, &attr(&page.table, "data-blank")) else {
        let picture = card.occlusion.is_some() || (if back { &card.back_image } else { &card.front_image }).is_some();
        if picture {
            notice(page, &attr(&page.table, "data-picture"), false);
        }
        return;
    };
    let (Some(synth), Ok(utterance)) = (synth(), SpeechSynthesisUtterance::new_with_text(&text)) else {
        return after_side(page, turn);
    };
    let language = review::language(&card, back, page_locale().code).to_owned();
    utterance.set_lang(&language);
    utterance.set_rate(rate);
    // The voice chosen for reading is used only for a language it reads.
    let base = |tag: &str| tag.to_lowercase().split(['-', '_']).next().unwrap_or_default().to_owned();
    if let Some(chosen) = envelope(RATE_KEY)["voiceURI"].as_str()
        && let Some(voice) = synth
            .get_voices()
            .iter()
            .map(|v| v.unchecked_into::<SpeechSynthesisVoice>())
            .find(|v| v.voice_uri() == chosen && base(&v.lang()) == base(&language))
    {
        utterance.set_voice(Some(&voice));
    }
    let held = page.clone();
    let ended = Closure::<dyn FnMut()>::new(move || after_side(&held, turn));
    utterance.set_onend(Some(ended.as_ref().unchecked_ref()));
    utterance.set_onerror(Some(ended.as_ref().unchecked_ref()));
    synth.speak(&utterance);
    page.state.borrow_mut().speaking = Some((utterance, ended));
}

// ─── Dialogs ────────────────────────────────────────────────────────────

pub(super) fn zoom(button: &Element) {
    let Some(image) = find::<Element>(button, "img") else { return };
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

/// A moment as the reader writes it, where the reader is.
fn when(iso: &str, time: bool) -> String {
    let at = js_sys::Date::new(&JsValue::from_str(iso));
    if at.get_time().is_nan() {
        return iso.to_owned();
    }
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"medium".into());
    if time {
        let _ = js_sys::Reflect::set(&options, &"timeStyle".into(), &"short".into());
        return at.to_locale_string(page_locale().code, &options).into();
    }
    at.to_locale_date_string(page_locale().code, &options).into()
}

fn history_html(data: &Value) -> String {
    let t = use_t("card-history");
    let days = |n: u64| t.count("days", "{{count}} day", "{{count}} days", n as usize).into_owned();
    let number = |name: &str| data[name].as_f64().unwrap_or(0.0);
    let state = data["state"].as_str().unwrap_or("new");
    let state_text = match state {
        "learning" => t.s("state-learning", "Learning"),
        "review" => t.s("state-review", "Review"),
        "suspended" => t.s("state-suspended", "Suspended"),
        "leech" => t.s("state-leech", "Leech, set aside"),
        _ => t.s("state-new", "New"),
    };
    let due = match data["dueAt"].as_str() {
        Some(due) if state != "suspended" && state != "leech" => when(due, true),
        _ => t.s("not-due", "Not scheduled").to_owned(),
    };
    let ease = ((number("easeFactor") * 100.0).round() / 100.0).to_string();
    let row = |label: &str, value: &str| {
        [
            r#"<div class="flex items-baseline justify-between gap-4 py-2"><dt class="t-label">"#,
            &esc(label),
            r#"</dt><dd class="t-body">"#,
            &esc(value),
            "</dd></div>",
        ]
        .concat()
    };
    let mut html = [
        r#"<dl class="divide-y divide-site-border border-y border-site-border">"#.to_owned(),
        row(t.s("state", "State"), state_text),
        row(t.s("next-due", "Next due"), &due),
        row(t.s("interval", "Interval"), &days(number("intervalDays") as u64)),
        row(t.s("ease", "Ease"), &ease),
        row(t.s("lapses", "Lapses"), &(number("lapses") as u64).to_string()),
        row(t.s("total", "Reviews"), &(number("total") as u64).to_string()),
        "</dl>".to_owned(),
    ]
    .concat();
    if let Some(reset) = data["resetAt"].as_str() {
        let line = t.with("started-over", "Started over on {{date}}", &[("date", &when(reset, false))]);
        html += &[r#"<p class="t-meta border-b border-site-border py-2">"#, &esc(&line), "</p>"].concat();
    }
    let reviews = data["reviews"].as_array().cloned().unwrap_or_default();
    if reviews.is_empty() {
        let none = t.s("no-reviews", "No reviews yet. They appear here after you grade this card.");
        return html + &[r#"<p class="t-body py-4 text-site-text-muted">"#, &esc(none), "</p>"].concat();
    }
    let caption = if number("total") as usize > reviews.len() {
        t.count("reviews-latest", "Latest review", "Latest {{count}} reviews", reviews.len()).into_owned()
    } else {
        t.s("reviews", "Reviews").to_owned()
    };
    let head = |key: &str, english: &'static str, end: &str| {
        [r#"<th scope="col" class="t-label py-1.5 "#, end, r#"">"#, &esc(t.s(key, english)), "</th>"].concat()
    };
    html += &[
        r#"<table class="mt-4 w-full text-start"><caption class="t-label pb-2 text-start">"#,
        &esc(&caption),
        r#"</caption><thead><tr class="border-b border-site-border">"#,
        &head("col-date", "Date", "text-start"),
        &head("col-answer", "Answer", "text-start"),
        &head("col-interval", "Next in", "text-end"),
        "</tr></thead><tbody>",
    ]
    .concat();
    let q = use_t("card-history");
    let grades =
        [q.s("grade-again", "Again"), q.s("grade-hard", "Hard"), q.s("grade-good", "Good"), q.s("grade-easy", "Easy")];
    for review in &reviews {
        let grade = review["grade"].as_u64().unwrap_or(0);
        html += &[
            r#"<tr class="border-b border-site-border"><td class="t-meta py-1.5">"#,
            &esc(&when(review["reviewedAt"].as_str().unwrap_or_default(), true)),
            r#"</td><td class="t-body py-1.5">"#,
            &esc(grades.get(grade as usize).copied().unwrap_or("")),
            r#"</td><td class="t-meta py-1.5 text-end">"#,
            &esc(&days(review["intervalDays"].as_u64().unwrap_or(0))),
            "</td></tr>",
        ]
        .concat();
    }
    html + "</tbody></table>"
}

fn info(page: &Rc<Page>) {
    let card = {
        let s = page.state.borrow();
        s.cards.get(s.at).cloned()
    };
    let Some(card) = card else { return };
    // The history must hold what has been answered.
    send_all(page);
    let label = if card.kind == "occlusion" && card.front.is_empty() { &card.back } else { &card.front };
    history(&card.id, label);
}

/// One card's state, schedule and last reviews, and "Start this card over".
pub(super) fn history(id: &str, label: &str) {
    let t = use_t("card-history");
    let body = [
        r#"<div class="space-y-1"><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("title", "Card info")),
        r#"</h2><p data-dialog-description dir="auto" class="line-clamp-2 break-words text-sm text-site-text-muted">"#,
        &esc(label),
        r#"</p></div><div class="min-w-0" data-history></div><div class="flex justify-between gap-2">"#,
        &button_html(
            "default",
            "default",
            Variant::Default.class(Size::Default),
            "restart",
            &esc(t.s("restart", "Start this card over")),
        ),
        &button_html("ghost", "default", Variant::Ghost.class(Size::Default), "dismiss", &esc(t.s("close", "Close"))),
        "</div>",
    ]
    .concat();
    let Some(open) = Dialog::open(Look::new(dialog::SM_LG), &body, || {}) else { return };
    let held_id = id.to_owned();
    let held = open.clone();
    open.on("click", move |_, event| match dom::act(&event).as_deref() {
        Some("retry") => load_history(&held, &held_id),
        Some("restart") => restart(held.clone(), held_id.clone()),
        _ => {}
    });
    load_history(&open, id);
}

fn load_history(open: &Dialog, card: &str) {
    let t = use_t("card-history");
    let Some(holder) = find::<Element>(open.content(), "[data-history]") else { return };
    holder.set_inner_html(
        &[
            r#"<div class="space-y-2" role="status" aria-label=""#,
            &esc(t.s("loading", "Loading the history")),
            r#""><div class="wait" style="height:1.25rem;width:50%"></div><div class="wait" style="height:1.25rem;width:66%"></div></div>"#,
        ]
        .concat(),
    );
    if let Some(restart) = find::<Element>(open.content(), "[data-act=restart]") {
        set_attr(&restart, "disabled", Some(""));
    }
    let (open, path) = (open.clone(), ["/api/study/cards/", &encoded(card), "/history"].concat());
    spawn_local(async move {
        let answer = api::get::<Value>(&path).await;
        let Some(holder) = find::<Element>(open.content(), "[data-history]") else { return };
        match answer {
            Ok(data) => {
                holder.set_inner_html(&history_html(&data));
                if let Some(restart) = find::<Element>(open.content(), "[data-act=restart]") {
                    set_attr(&restart, "disabled", None);
                }
            }
            Err(_) => holder.set_inner_html(
                &[
                    r#"<div class="flex flex-col items-start gap-2"><p role="alert" class="t-body text-site-danger">"#,
                    &esc(t.s("error", "Could not load this card’s history.")),
                    "</p>",
                    &button_html(
                        "default",
                        "sm",
                        Variant::Default.class(Size::Sm),
                        "retry",
                        &esc(t.s("retry", "Try again")),
                    ),
                    "</div>",
                ]
                .concat(),
            ),
        }
    });
}

fn restart(open: Dialog, card: String) {
    spawn_local(async move {
        let t = use_t("card-history");
        let yes = confirm(Confirm {
            title: t.s("restart-confirm-title", "Start this card over?").to_owned(),
            description: Some(
                t.s(
                    "restart-confirm-description",
                    "It becomes a new card in your next session. Your past reviews stay in the history and in your stats. This cannot be undone.",
                )
                .to_owned(),
            ),
            confirm_label: Some(t.s("restart-confirm", "Start over").to_owned()),
            danger: true,
            ..Confirm::default()
        })
        .await;
        if !yes {
            return;
        }
        let path = ["/api/study/cards/", &encoded(&card), "/restart"].concat();
        match api::act::<Value>("POST", &path).await {
            Ok(_) => {
                load_history(&open, &card);
                toast::success(t.s("restarted", "Card started over"));
            }
            Err(_) => {
                toast::error(t.s("restart-failed", "Could not start that card over"));
            }
        }
    });
}
