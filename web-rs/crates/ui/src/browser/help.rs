//! The front desk of /help: a question is sent, its answer written in the ledger (`ConciergePanel.tsx`).

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlTextAreaElement, KeyboardEvent};

use super::dom::{all, esc, find, set_attr};
use super::{api, lazy, listen, member};
use crate::calc::compose::trim;
use crate::icons::{Icon, markup};
use crate::islands::toast;

/// The model takes its time (`AI_TIMEOUT_MS`).
const WAIT_MS: u32 = 60_000;
/// How much of the conversation is sent, and how much of each part (`assistantAskSchema`).
const PAST: usize = 20;
const PART: usize = 2_000;

#[derive(Serialize, Clone)]
struct Said {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct Reply {
    #[serde(default)]
    answer: String,
    #[serde(default)]
    links: Vec<Link>,
}

#[derive(Deserialize)]
struct Link {
    label: String,
    to: String,
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector(".hp-page") else { return };
    let Some(form) = find::<Element>(&page, "[data-form]") else { return };
    let Some(field) = find::<HtmlTextAreaElement>(&page, "#hp-field") else { return };
    // What the model has heard: questions it answered, and its answers.
    let history = StoredValue::new_local(Vec::<Said>::new());

    let ask = {
        let page = page.clone();
        let field = field.clone();
        move |question: String| {
            let question = trim(&question).to_owned();
            if question.is_empty() || page.has_attribute("data-busy") {
                return;
            }
            let word = |name: &str| page.get_attribute(name).unwrap_or_default();
            if member().is_none() {
                toast::error(word("data-signin"));
                return;
            }
            write(&page, &question, &[], true, false);
            field.set_value("");
            busy(&page, true);
            let failed = word("data-failed");
            let slow = word("data-slow");
            let page = page.clone();
            spawn_local(async move {
                #[derive(Serialize)]
                struct Ask<'a> {
                    question: &'a str,
                    history: &'a [Said],
                }
                let past = history.get_value();
                let sent = Ask { question: &question, history: &past };
                let answer = api::post_within::<Reply>("/api/assistant", &sent, WAIT_MS).await;
                match answer {
                    Ok(reply) if !reply.answer.is_empty() => {
                        history.update_value(|h| {
                            h.push(Said { role: "user", content: cut(&question) });
                            h.push(Said { role: "assistant", content: cut(&reply.answer) });
                            h.drain(..h.len().saturating_sub(PAST));
                        });
                        write(&page, &reply.answer, &reply.links, false, false);
                    }
                    Ok(_) => {
                        toast::error(failed.clone());
                        write(&page, &failed, &[], false, true);
                    }
                    Err(error) => {
                        let said = error.message.filter(|m| !m.is_empty() && error.status != 0).unwrap_or(failed);
                        toast::error(if error.status == 429 { slow } else { said.clone() });
                        write(&page, &said, &[], false, true);
                    }
                }
                busy(&page, false);
            });
        }
    };
    let ask = std::rc::Rc::new(ask);

    {
        let ask = ask.clone();
        let field = field.clone();
        listen(&form, "submit", false, move |event| {
            event.prevent_default();
            ask(field.value());
        });
    }
    {
        let ask = ask.clone();
        let typed = field.clone();
        listen(&field, "keydown", false, move |event| {
            let key = event.unchecked_ref::<KeyboardEvent>();
            if key.key() == "Enter" && !key.shift_key() && !key.is_composing() {
                event.prevent_default();
                ask(typed.value());
            }
        });
    }
    {
        let page = page.clone();
        listen(&field, "input", false, move |_| sendable(&page));
    }
    {
        let field = field.clone();
        listen(&page.clone(), "click", false, move |event: Event| {
            let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let near = |selector: &str| at.closest(selector).ok().flatten();
            if let Some(key) = near("[data-ask]") {
                ask(key.text_content().unwrap_or_default());
            } else if let Some(bell) = near("[data-bell]") {
                // Taken off and on again so that the swing starts over.
                set_attr(&bell, "data-rung", None);
                let _ = bell.unchecked_ref::<HtmlElement>().offset_width();
                set_attr(&bell, "data-rung", Some(""));
                let _ = field.focus();
            } else if near("[data-feedback]").is_some() {
                leptos::task::spawn_local(async { if let Ok(()) = lazy::feedback().await {} });
            }
        });
    }
}

/// The first `PART` characters as the schema counts them, in UTF-16.
fn cut(text: &str) -> String {
    let mut left = PART;
    text.chars().take_while(|c| left.checked_sub(c.len_utf16()).map(|now| left = now).is_some()).collect()
}

fn sendable(page: &Element) {
    let Some(field) = find::<HtmlTextAreaElement>(page, "#hp-field") else { return };
    let empty = trim(&field.value()).is_empty() || page.has_attribute("data-busy");
    if let Some(send) = find::<Element>(page, "[type=submit]") {
        set_attr(&send, "disabled", empty.then_some(""));
    }
}

fn busy(page: &Element, on: bool) {
    set_attr(page, "data-busy", on.then_some(""));
    if let Some(wait) = find::<Element>(page, "[data-wait]") {
        set_attr(&wait, "hidden", (!on).then_some(""));
    }
    for key in all::<Element>(page, "[data-ask]") {
        set_attr(&key, "disabled", on.then_some(""));
    }
    sendable(page);
}

fn write(page: &Element, words: &str, links: &[Link], mine: bool, error: bool) {
    let Some(ledger) = find::<Element>(page, "[data-ledger]") else { return };
    let mut html = ["<div class=\"hp-slip\"", if mine { " data-mine" } else { "" }].concat();
    html.push_str(if error { " data-error><p dir=\"auto\">" } else { "><p dir=\"auto\">" });
    html.push_str(&esc(words));
    html.push_str("</p>");
    if !links.is_empty() {
        html.push_str("<div class=\"hp-links\">");
        // Only paths of this site.
        for link in links.iter().filter(|l| l.to.starts_with('/') && !l.to.starts_with("//")) {
            html.extend(["<a href=\"", &esc(&link.to), "\">", &esc(&link.label)]);
            html.push_str(&markup(Icon::ArrowRight, "size-4 rtl:-scale-x-100"));
            html.push_str("</a>");
        }
        html.push_str("</div>");
    }
    html.push_str("</div>");
    if let Some(slip) = super::dom::build(&html) {
        let _ = ledger.append_child(&slip);
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        slip.scroll_into_view_with_scroll_into_view_options(&options);
    }
}
