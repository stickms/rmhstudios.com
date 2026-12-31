//! What a post's poll, code snippet, vibe and trade card do (`components/feed/PollDisplay.tsx`, `RankedBallot.tsx`,
//! `components/code-embed/RunnableEmbed.tsx`, `components/rmhvibe/VibeEmbedCard.tsx`,
//! `components/feed/TradeShareCard.tsx`). A part of its own: `post.rs` fetches it where a page has one of them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, HtmlElement, HtmlIFrameElement, IntersectionObserver, IntersectionObserverEntry,
    IntersectionObserverInit, MessageEvent, PointerEvent,
};

use super::dom::{all, build, esc, find, set_attr};
use super::post::CARD;
use super::{api, field, listen, select};
use crate::calc::ballot::{BALLOT_OFF, BALLOT_ON, NAME_OFF, NAME_ON};
use crate::calc::embed::srcdoc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::toast;

/// The vibe frame's loader and the word its messages are told by (`lib/rmhvibe/frame-protocol.ts`).
const FRAME_URL: &str = "/vibe-frame";
const FRAME_TAG: &str = "__rmhvibeFrame";

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
    /// Snippets whose frame has not asked for its document yet.
    static WAITING: RefCell<Vec<(HtmlIFrameElement, String)>> = const { RefCell::new(Vec::new()) };
}

/// Starts what is in the page and was not before. Listens once.
pub fn attach() {
    if !STARTED.replace(true) {
        listen(&document(), "click", false, |event| click(&event));
        listen(&document(), "submit", false, submit);
        listen(&document(), "change", false, |event| ranked(&event));
        listen(&document(), "pointerdown", false, |event| drag(&event));
        listen(&window(), "message", false, |event| frame_ready(&event));
    }
    watch();
}

fn watch() {
    let Some(page) = document().document_element() else { return };
    for ballot in all::<Element>(&page, "[data-ballot]:not([data-wired])") {
        wire(&ballot);
    }
    let found =
        all::<Element>(&page, "[data-extra='vibe']:not([data-watched]), [data-extra='trade']:not([data-watched])");
    if found.is_empty() {
        return;
    }
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    observer.unobserve(&entry.target());
                    arrive(entry.target());
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(super::ahead::ROW);
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for one in found {
        set_attr(&one, "data-watched", Some(""));
        observer.observe(&one);
    }
}

fn post_of(element: &Element) -> Option<String> {
    element.closest("article[data-post]").ok().flatten()?.get_attribute("data-post")
}

fn say(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// A vibe's card or a trade's, drawn by the server. One that is gone, or not this reader's to see, leaves nothing.
fn arrive(place: Element) {
    let (Some(post), Some(kind)) = (post_of(&place), place.get_attribute("data-extra")) else { return };
    spawn_local(async move {
        let url = ["/api/rs/post-", &kind, "?id=", &crate::address::segment(&post)].concat();
        let drawn = api::part(&url).await.ok().and_then(|html| build(&html));
        let Some(drawn) = drawn else { return place.remove() };
        if kind == "trade" {
            // The place stays as the card's marker, so that it is asked for once.
            for time in all::<Element>(&drawn, "time[data-trade-day]") {
                day(&time);
            }
            let _ = place.append_child(&drawn);
        } else {
            let _ = place.replace_with_with_node_1(&drawn);
        }
    });
}

/// The reader's own day, hour and minute.
fn day(time: &Element) {
    let Ok(ms) = say(time, "data-trade-day").parse::<f64>() else { return };
    let options = js_sys::Object::new();
    for (name, value) in [("month", "short"), ("day", "numeric"), ("hour", "2-digit"), ("minute", "2-digit")] {
        let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
    }
    let _ = js_sys::Reflect::set(&options, &"hour12".into(), &false.into());
    let date = js_sys::Date::new(&JsValue::from_f64(ms));
    // With no locale named, the browser's own.
    let format = field(&date, "toLocaleString").dyn_into::<js_sys::Function>().ok();
    let said = format.and_then(|f| f.call2(&date, &js_sys::Array::new(), &options).ok()?.as_string());
    if let Some(said) = said {
        time.set_text_content(Some(&said));
    }
}

fn click(event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    // What a warned post's cover held back.
    if target.closest(CARD).ok().flatten().is_none() {
        return;
    }
    let closest = |selector: &str| target.closest(selector).ok().flatten();
    if let Some(button) = closest("[data-vote-option]") {
        vote(button);
    } else if let Some(button) = closest("[data-change]") {
        change(&button);
    } else if let Some(button) = closest("[data-ballot-cancel]") {
        cancel(&button);
    } else if let Some(button) = closest("[data-move]") {
        step(&button);
    } else if let Some(button) = closest("[data-embed-run]") {
        embed(button);
    } else if let Some(button) = closest("[data-vibe-run]") {
        vibe(button);
    } else if let Some(button) = closest("[data-trade-copy]") {
        copy(button);
    }
    watch();
}

// Polls.

fn redraw(poll: Element) {
    let Some(post) = post_of(&poll) else { return };
    spawn_local(async move {
        let url = ["/api/rs/post-poll?id=", &crate::address::segment(&post)].concat();
        let Some(fresh) = api::part(&url).await.ok().and_then(|html| build(&html)) else { return };
        let _ = poll.replace_with_with_node_1(&fresh);
        super::post_polls::attach();
        watch();
    });
}

/// An option of an open poll as the reader left it: its words, its count, and whether it is theirs.
struct Choice {
    button: Element,
    words: String,
    count: u64,
    mine: bool,
}

fn options_of(poll: &Element) -> Vec<Choice> {
    all::<Element>(poll, "[data-vote-option]")
        .into_iter()
        .map(|button| Choice {
            words: find::<Element>(&button, "[data-text]").map(|w| w.inner_html()).unwrap_or_default(),
            count: say(&button, "data-n").parse().unwrap_or(0),
            mine: button.has_attribute("data-mine"),
            button,
        })
        .collect()
}

/// An open poll drawn again from its options: the choices, or once the reader has voted, the results.
fn draw_poll(poll: &Element, options: &[Choice], total: u64) {
    let results = options.iter().any(|option| option.mine);
    for option in options {
        let button = &option.button;
        set_attr(button, "data-n", Some(&option.count.to_string()));
        set_attr(button, "data-mine", option.mine.then_some(""));
        let words = ["<span data-text>", &option.words, "</span>"].concat();
        if !results {
            set_attr(
                button,
                "class",
                Some(
                    "w-full text-left px-3 py-2 rounded-site-sm border border-site-border text-sm text-site-text hover:border-site-accent hover:bg-site-accent/5 transition-colors disabled:opacity-50",
                ),
            );
            button.set_inner_html(&words);
            continue;
        }
        let share = if total > 0 { (option.count * 200 + total) / (total * 2) } else { 0 };
        let (bar, pct) = if option.mine {
            ("bg-site-accent/20", "text-site-accent font-semibold")
        } else {
            ("bg-site-surface-hover", "text-site-text-muted")
        };
        set_attr(
            button,
            "class",
            Some(
                "w-full text-left relative overflow-hidden rounded-site-sm border border-site-border transition-colors hover:border-site-accent/50 disabled:opacity-70",
            ),
        );
        let tick = option.mine.then(|| markup(Icon::Check, "w-3.5 h-3.5 text-site-accent shrink-0"));
        button.set_inner_html(
            &[
                r#"<div class="absolute inset-0 origin-left transition-[transform,background-color] duration-site-slow "#,
                bar,
                r#"" style="transform:scaleX("#,
                &(share as f64 / 100.0).to_string(),
                r#")"></div><div class="relative flex items-center justify-between px-3 py-2"><span class="flex items-center gap-2 text-sm text-site-text">"#,
                &tick.unwrap_or_default(),
                &words,
                r#"</span><span class="text-xs font-mono shrink-0 "#,
                pct,
                "\">",
                &share.to_string(),
                "%</span></div>",
            ]
            .concat(),
        );
    }
    set_attr(poll, "data-total", Some(&total.to_string()));
    if let Some(note) = find::<Element>(poll, "[data-select-note]") {
        set_attr(&note, "hidden", results.then_some(""));
    }
    if let Some(votes) = find::<Element>(poll, "[data-votes]") {
        let words = use_t("feed").count("vote-count", "{{count}} vote", "{{count}} votes", total as usize);
        votes.set_text_content(Some(&words.replace("{{count}}", &total.to_string())));
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Counted {
    id: String,
    vote_count: u64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Voted {
    options: Option<Vec<Counted>>,
    total_votes: u64,
    my_votes: Vec<String>,
}

fn vote(button: Element) {
    let Some(poll) = button.closest("[data-poll]").ok().flatten() else { return };
    let (Some(post), Some(chosen)) = (post_of(&poll), button.get_attribute("data-vote-option")) else { return };
    if poll.has_attribute("data-busy") {
        return;
    }
    let kind = say(&poll, "data-poll");
    let quiz = kind == "quiz";
    let before = if quiz { Vec::new() } else { options_of(&poll) };
    let total: u64 = say(&poll, "data-total").parse().unwrap_or(0);
    // A quiz answer is final and its verdict is the server's, so nothing is guessed for it.
    let mut shown = options_of(&poll);
    if !quiz {
        let was =
            shown.iter().any(|o| o.mine && o.button.get_attribute("data-vote-option").as_deref() == Some(&chosen));
        let had = shown.iter().any(|o| o.mine);
        let mut total = total;
        for option in &mut shown {
            let this = option.button.get_attribute("data-vote-option").as_deref() == Some(chosen.as_str());
            if this {
                option.mine = !was;
                option.count = if was { option.count.saturating_sub(1) } else { option.count + 1 };
            } else if !was && kind == "one" && option.mine {
                option.mine = false;
                option.count = option.count.saturating_sub(1);
            }
        }
        if was {
            total = total.saturating_sub(1);
        } else if kind == "multi" || !had {
            total += 1;
        }
        draw_poll(&poll, &shown, total);
    }
    set_attr(&poll, "data-busy", Some(""));
    let buttons = all::<Element>(&poll, "[data-vote-option]");
    buttons.iter().for_each(|b| set_attr(b, "disabled", Some("")));
    spawn_local(async move {
        let url = ["/api/rmharks/", &post, "/vote"].concat();
        let body = json!({ "optionId": chosen }).to_string();
        let headers = [("Content-Type", "application/json")];
        let answer = api::raw("POST", &url, Some(body.into()), &headers, Some(15_000)).await;
        let _ = poll.remove_attribute("data-busy");
        buttons.iter().for_each(|b| set_attr(b, "disabled", None));
        match answer {
            Ok(answer) if answer.ok() => {
                if quiz {
                    return redraw(poll);
                }
                let voted: Voted = serde_json::from_value(answer.body).unwrap_or_default();
                let now = say(&poll, "data-total").parse().unwrap_or(0);
                let mut kept = options_of(&poll);
                for option in &mut kept {
                    let id = say(&option.button, "data-vote-option");
                    option.mine = voted.my_votes.contains(&id);
                    if let Some(said) = voted.options.iter().flatten().find(|o| o.id == id) {
                        option.count = said.vote_count;
                    }
                }
                // An un-vote on a post no longer readable brings no tallies: the counts drawn stay.
                draw_poll(&poll, &kept, if voted.options.is_some() { voted.total_votes } else { now });
            }
            answer => {
                if !quiz {
                    draw_poll(&poll, &before, total);
                }
                let code = answer.as_ref().ok().filter(|a| a.status == 409).map(|a| a.body["code"].clone());
                if code == Some(Value::from("ALREADY_ANSWERED")) {
                    toast::error(use_t("quiz-polls").s("quiz-already-answered", "You already answered this quiz"));
                } else if code == Some(Value::from("POLL_CLOSED")) {
                    toast::error(use_t("poll-lifecycle").s("poll-ended-error", "This poll has ended"));
                    redraw(poll);
                }
            }
        }
    });
}

// The ranking ballot.

/// "Change": the ballot in place of the ranking and the first preferences.
fn change(button: &Element) {
    let Some(poll) = button.closest("[data-poll]").ok().flatten() else { return };
    let Some(again) = find::<web_sys::HtmlTemplateElement>(&poll, "template[data-again]") else { return };
    let Some(ballot) = again.content().first_element_child().and_then(|f| f.clone_node_with_deep(true).ok()) else {
        return;
    };
    let _ = again.before_with_node_1(&ballot);
    for kept in all::<Element>(&poll, "[data-while-kept]") {
        set_attr(&kept, "hidden", Some(""));
    }
    wire(ballot.unchecked_ref());
}

fn cancel(button: &Element) {
    let Some(poll) = button.closest("[data-poll]").ok().flatten() else { return };
    if let Some(ballot) = find::<Element>(&poll, ":scope > [data-ballot]") {
        ballot.remove();
    }
    for kept in all::<Element>(&poll, "[data-while-kept]") {
        set_attr(&kept, "hidden", None);
    }
}

fn rows(list: &str, ballot: &Element) -> Vec<Element> {
    find::<Element>(ballot, list).map(|list| all::<Element>(&list, ":scope > [data-option]")).unwrap_or_default()
}

/// The ranks a row may be given, and leaving it out: after them for a ranked row, before them for another.
fn choices(row: &Element) -> Vec<(String, String)> {
    let Some(ballot) = row.closest("[data-ballot]").ok().flatten() else { return Vec::new() };
    let ranked = rows("[data-ranked]", &ballot).len();
    let on = row.has_attribute("data-rank");
    let out = ("0".to_owned(), use_t("ranked-polls").s("not-ranked", "Not ranked").to_owned());
    let mut list: Vec<(String, String)> =
        (1..=ranked + usize::from(!on)).map(|n| (n.to_string(), n.to_string())).collect();
    if on {
        list.push(out);
    } else {
        list.insert(0, out);
    }
    list
}

fn wire(ballot: &Element) {
    set_attr(ballot, "data-wired", Some(""));
    for trigger in all::<HtmlElement>(ballot, "[data-slot='select']") {
        let Some(row) = trigger.closest("[data-option]").ok().flatten() else { continue };
        select::wire_with(trigger, move || Rc::new(choices(&row)));
    }
}

/// Each row as its place says: numbered and movable in the ranking, muted below it.
fn paint(ballot: &Element) {
    let order = all::<Element>(&ballot.clone(), "[data-option]");
    let unranked = find::<Element>(ballot, "[data-unranked]");
    let ranked = rows("[data-ranked]", ballot);
    let out = use_t("ranked-polls").s("not-ranked", "Not ranked");
    for row in order {
        let rank = ranked.iter().position(|r| *r == row).map(|at| at + 1);
        let on = rank.is_some();
        set_attr(&row, "class", Some(if on { BALLOT_ON } else { BALLOT_OFF }));
        set_attr(&row, "data-rank", rank.map(|r| r.to_string()).as_deref());
        for part in all::<Element>(&row, "[data-grip], [data-number], [data-moves]") {
            set_attr(&part, "hidden", (!on).then_some(""));
        }
        if let Some(number) = find::<Element>(&row, "[data-number]") {
            number.set_text_content(rank.map(|r| r.to_string()).as_deref());
        }
        set_attr_on(&row, "[data-text]", "class", Some(if on { NAME_ON } else { NAME_OFF }));
        if let Some(trigger) = find::<Element>(&row, "[data-slot='select']") {
            set_attr(&trigger, "data-value", Some(&rank.unwrap_or(0).to_string()));
            if let Some(shown) = find::<Element>(&trigger, "span") {
                shown.set_text_content(Some(&rank.map_or_else(|| out.to_owned(), |r| r.to_string())));
            }
        }
        set_attr_on(&row, "[data-move='up']", "disabled", (rank == Some(1)).then_some(""));
        set_attr_on(&row, "[data-move='down']", "disabled", (rank == Some(ranked.len())).then_some(""));
    }
    if let Some(unranked) = unranked {
        // Those left out stand in the poll's own order.
        let mut left = rows("[data-unranked]", ballot);
        left.sort_by_key(|row| say(row, "data-at").parse::<usize>().unwrap_or(0));
        for row in left {
            let _ = unranked.append_child(&row);
        }
    }
    if let Some(submit) = find::<Element>(ballot, "button[type='submit']") {
        set_attr(&submit, "disabled", ranked.is_empty().then_some(""));
    }
}

fn set_attr_on(within: &Element, selector: &str, name: &str, value: Option<&str>) {
    if let Some(element) = find::<Element>(within, selector) {
        set_attr(&element, name, value);
    }
}

fn announce(ballot: &Element, row: &Element) {
    let Some(place) = find::<Element>(ballot, "[data-announce]") else { return };
    let t = use_t("ranked-polls");
    let name = say(row, "data-name");
    let words = match row.get_attribute("data-rank") {
        Some(rank) => t.with("moved-to-rank", "{{name}} moved to rank {{rank}}", &[("name", &name), ("rank", &rank)]),
        None => t.with("removed-from-ranking", "{{name}} removed from your ranking", &[("name", &name)]),
    };
    place.set_text_content(Some(&words));
}

/// Puts `row` at `rank` (from 1) in the ranking, or leaves it out at 0.
fn set_rank(ballot: &Element, row: &Element, rank: usize) {
    let (Some(ranked), Some(unranked)) =
        (find::<Element>(ballot, "[data-ranked]"), find::<Element>(ballot, "[data-unranked]"))
    else {
        return;
    };
    if rank == 0 {
        let _ = unranked.append_child(row);
    } else {
        let rest: Vec<Element> = rows("[data-ranked]", ballot).into_iter().filter(|r| r != row).collect();
        let _ = ranked.insert_before(row, rest.get(rank - 1).map(|r| r.unchecked_ref()));
    }
    paint(ballot);
    announce(ballot, row);
}

/// A rank chosen in a row's list.
fn ranked(event: &Event) {
    let Some(trigger) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(row)) = trigger.closest("[data-option]") else { return };
    let Ok(Some(ballot)) = row.closest("[data-ballot]") else { return };
    set_rank(&ballot, &row, say(&trigger, "data-value").parse().unwrap_or(0));
    if let Some(trigger) = find::<Element>(&row, "[data-slot='select']") {
        super::dom::focus(&trigger);
    }
}

/// "Move up" and "Move down".
fn step(button: &Element) {
    let Ok(Some(row)) = button.closest("[data-option]") else { return };
    let Ok(Some(ballot)) = row.closest("[data-ballot]") else { return };
    let Some(rank) = row.get_attribute("data-rank").and_then(|r| r.parse::<usize>().ok()) else { return };
    let up = button.get_attribute("data-move").as_deref() == Some("up");
    set_rank(&ballot, &row, if up { rank.saturating_sub(1).max(1) } else { rank + 1 });
    // At an end its button is off: the other one takes the focus.
    let same = if button.has_attribute("disabled") { "[data-move]:not([disabled])" } else { "" };
    match find::<Element>(&row, same) {
        Some(other) => super::dom::focus(&other),
        None => super::dom::focus(button),
    }
}

/// A row taken by its handle goes where the pointer is, among the ranked.
fn drag(event: &Event) {
    let Some(grip) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(grip)) = grip.closest("[data-grip]") else { return };
    let Ok(Some(row)) = grip.closest("[data-option]") else { return };
    let Ok(Some(ballot)) = row.closest("[data-ballot]") else { return };
    let pointer: &PointerEvent = event.unchecked_ref();
    if pointer.button() != 0 {
        return;
    }
    event.prevent_default();
    let _ = grip.set_pointer_capture(pointer.pointer_id());
    let moved = Rc::new(Cell::new(false));
    let held = Rc::new(RefCell::new(Vec::new()));
    let (over, list, shifted) = (row.clone(), ballot.clone(), moved.clone());
    let follow = super::dom::on(&grip, "pointermove", move |event| {
        let y = f64::from(event.unchecked_ref::<PointerEvent>().client_y());
        let others = rows("[data-ranked]", &list);
        let Some(from) = others.iter().position(|r| *r == over) else { return };
        let middle = |r: &Element| {
            let rect = r.get_bounding_client_rect();
            rect.top() + rect.height() / 2.0
        };
        let to = others.iter().enumerate().filter(|(i, r)| *i != from && middle(r) < y).count();
        if to != from
            && let Some(ranked) = find::<Element>(&list, "[data-ranked]")
        {
            let rest: Vec<&Element> = others.iter().filter(|r| **r != over).collect();
            let _ = ranked.insert_before(&over, rest.get(to).map(|r| r.unchecked_ref()));
            paint(&list);
            shifted.set(true);
        }
    });
    let done = held.clone();
    let up = move |_: Event| {
        if moved.replace(false) {
            announce(&ballot, &row);
        }
        // Dropped from a task of its own: a listener is not taken off while it runs.
        let done = done.clone();
        spawn_local(async move { done.borrow_mut().clear() });
    };
    let lifted = up.clone();
    let listeners = [follow, super::dom::on(&grip, "pointerup", lifted), super::dom::on(&grip, "pointercancel", up)];
    held.borrow_mut().extend(listeners);
}

fn submit(event: Event) {
    let Some(ballot) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if !ballot.has_attribute("data-ballot") {
        return;
    }
    event.prevent_default();
    let Ok(Some(poll)) = ballot.closest("[data-poll]") else { return };
    let Some(post) = post_of(&poll) else { return };
    let ranking: Vec<String> = rows("[data-ranked]", &ballot).iter().map(|row| say(row, "data-option")).collect();
    if ranking.is_empty() || ballot.has_attribute("data-busy") {
        return;
    }
    set_attr(&ballot, "data-busy", Some(""));
    let buttons = all::<Element>(&ballot, "button[type='submit'], [data-ballot-cancel]");
    buttons.iter().for_each(|b| set_attr(b, "disabled", Some("")));
    spawn_local(async move {
        let url = ["/api/rmharks/", &post, "/vote"].concat();
        let body = json!({ "ranking": ranking }).to_string();
        let headers = [("Content-Type", "application/json")];
        let answer = api::raw("POST", &url, Some(body.into()), &headers, Some(15_000)).await;
        match answer {
            Ok(answer) if answer.ok() => return redraw(poll),
            answer => {
                let t = use_t("ranked-polls");
                let closed = answer.is_ok_and(|a| a.body["code"] == "POLL_CLOSED");
                toast::error(if closed {
                    t.s("poll-ended", "This poll has ended")
                } else {
                    t.s("submit-failed", "Your ranking could not be saved. Try again.")
                });
            }
        }
        let _ = ballot.remove_attribute("data-busy");
        buttons.iter().for_each(|b| set_attr(b, "disabled", None));
    });
}

// Code snippets.

fn face(button: &Element, icon: Icon, words: &str) {
    button.set_inner_html(&[&markup(icon, ""), "<span>", &esc(words), "</span>"].concat());
}

/// An opaque-origin frame over the site's loader, which is handed `html` when it asks.
fn frame(html: String, title: &str, class: &str) -> Option<HtmlIFrameElement> {
    let frame: HtmlIFrameElement = document().create_element("iframe").ok()?.unchecked_into();
    for (name, value) in [
        ("title", title),
        ("sandbox", "allow-scripts"),
        ("referrerpolicy", "no-referrer"),
        ("loading", "lazy"),
        ("class", class),
    ] {
        let _ = frame.set_attribute(name, value);
    }
    frame.set_src(FRAME_URL);
    WAITING.with_borrow_mut(|waiting| waiting.push((frame.clone(), html)));
    Some(frame)
}

fn frame_ready(event: &Event) {
    let message: &MessageEvent = event.unchecked_ref();
    if field(&message.data(), FRAME_TAG).as_string().as_deref() != Some("ready") {
        return;
    }
    let Some(source) = message.source() else { return };
    let found = WAITING.with_borrow_mut(|waiting| {
        // A frame stopped before it asked is dropped.
        waiting.retain(|(frame, _)| frame.is_connected());
        let at = waiting.iter().position(|(frame, _)| {
            frame.content_window().is_some_and(|window| js_sys::Object::is(window.as_ref(), source.as_ref()))
        })?;
        Some(waiting.swap_remove(at))
    });
    let Some((frame, html)) = found else { return };
    let said = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&said, &FRAME_TAG.into(), &"html".into());
    let _ = js_sys::Reflect::set(&said, &"html".into(), &html.into());
    if let Some(window) = frame.content_window() {
        let _ = window.post_message(&said, "*");
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Snippet {
    html: String,
    css: String,
    js: String,
}

fn embed(button: Element) {
    let Ok(Some(holder)) = button.closest("[data-extra='embed']") else { return };
    if let Some(shown) = find::<Element>(&holder, "iframe") {
        shown.remove();
        return face(&button, Icon::Play, &say(&button, "data-say-run"));
    }
    let Some(post) = post_of(&holder) else { return };
    if let Some(failed) = find::<Element>(&holder, "[data-failed]") {
        failed.remove();
    }
    set_attr(&button, "disabled", Some(""));
    face(&button, Icon::Play, &say(&button, "data-say-loading"));
    spawn_local(async move {
        let found = api::get::<Snippet>(&["/api/rmharks/", &post, "/embed"].concat()).await;
        set_attr(&button, "disabled", None);
        let shown = found.ok().and_then(|found| {
            let doc = srcdoc(&found.html, &found.css, &found.js);
            frame(doc, &say(&button, "data-say-frame"), "block h-60 w-full border-0 arrive")
        });
        match shown {
            Some(shown) => {
                let _ = holder.append_child(&shown);
                face(&button, Icon::Square, &say(&button, "data-say-stop"));
            }
            None => {
                failed(&holder, &say(&button, "data-say-failed"), "px-3 pb-2 text-xs text-site-danger");
                face(&button, Icon::Play, &say(&button, "data-say-run"));
            }
        }
    });
}

fn failed(holder: &Element, words: &str, class: &str) {
    if let Some(said) = build("<p data-failed></p>") {
        set_attr(&said, "class", Some(class));
        said.set_text_content(Some(words));
        let _ = holder.append_child(&said);
    }
}

// Vibes.

fn tell(name: &str, on: &Element) {
    let init = web_sys::CustomEventInit::new();
    init.set_bubbles(true);
    if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict(name, &init) {
        let _ = on.dispatch_event(&event);
    }
}

/// The frame, the bridge to the vibe's store and its knobs are the site's own TypeScript
/// (`components/rmhvibe/feed-widget.ts`), asked for at the first Run.
fn script(src: &str) {
    if document().query_selector("script[data-vibe-feed]").ok().flatten().is_some() {
        return;
    }
    if let (Ok(script), Some(head)) = (document().create_element("script"), document().head()) {
        set_attr(&script, "type", Some("module"));
        set_attr(&script, "data-vibe-feed", Some(""));
        set_attr(&script, "src", Some(src));
        let _ = head.append_child(&script);
    }
}

fn vibe(button: Element) {
    let Ok(Some(card)) = button.closest("[data-extra='vibe']") else { return };
    let Some(shape) = find::<Element>(&card, "[data-box]") else { return };
    let poster = find::<Element>(&shape, "img");
    if let Some(running) = find::<Element>(&shape, "[data-vibe-mount]") {
        tell("rmh:vibe-stop", &running);
        running.remove();
        if let Some(poster) = poster {
            set_attr(&poster, "hidden", None);
        }
        return face(&button, Icon::Play, &say(&button, "data-say-run"));
    }
    let widget = say(&card, "data-widget");
    if button.has_attribute("disabled") || widget.is_empty() {
        return;
    }
    if let Some(failed) = find::<Element>(&card, "[data-failed]") {
        failed.remove();
    }
    set_attr(&button, "disabled", Some(""));
    face(&button, Icon::LoaderCircle, &say(&button, "data-say-run"));
    set_attr_on(&button, "svg", "class", Some("animate-spin"));
    let url = [
        "/api/vibe/page/",
        &crate::address::segment(&say(&card, "data-slug")),
        "?versionId=",
        &crate::address::segment(&say(&card, "data-version")),
    ]
    .concat();
    spawn_local(async move {
        let found = api::get::<Value>(&url).await;
        set_attr(&button, "disabled", None);
        let Ok(run) = found else {
            failed(&card, &say(&button, "data-say-failed"), "t-meta text-site-danger");
            return face(&button, Icon::Play, &say(&button, "data-say-run"));
        };
        let Some(mount) = build("<div data-vibe-mount class=\"absolute inset-0\"></div>") else { return };
        if run["title"].as_str().unwrap_or_default().is_empty() {
            set_attr(&mount, "data-title", Some(&say(&button, "data-say-frame")));
        }
        set_attr(&mount, "data-run", Some(&run.to_string()));
        if let Some(poster) = poster {
            set_attr(&poster, "hidden", Some(""));
        }
        let _ = shape.append_child(&mount);
        face(&button, Icon::Square, &say(&button, "data-say-stop"));
        script(&widget);
        tell("rmh:vibe-run", &mount);
    });
}

// Trade cards.

fn copy(button: Element) {
    let url = window().location().origin().unwrap_or_default() + &say(&button, "data-trade-copy");
    let clipboard = field(&window().navigator().into(), "clipboard");
    let write = field(&clipboard, "writeText").dyn_into::<js_sys::Function>().ok();
    let copied = write.and_then(|write| write.call1(&clipboard, &url.into()).ok()?.dyn_into::<js_sys::Promise>().ok());
    spawn_local(async move {
        let Some(copied) = copied else { return };
        if wasm_bindgen_futures::JsFuture::from(copied).await.is_err() {
            return;
        }
        let done = say(&button, "data-say-done");
        toast::success(done.clone());
        let was = button.inner_html();
        button.set_inner_html(
            &[
                &markup(Icon::Check, "text-site-success"),
                r#"<span class="sr-only" role="status" aria-live="polite">"#,
                &esc(&done),
                "</span>",
            ]
            .concat(),
        );
        set_timeout(move || button.set_inner_html(&was), Duration::from_secs(2));
    });
}
