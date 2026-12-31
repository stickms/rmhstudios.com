//! The slash commands: the list over the field while a name is typed, and what a whole line does when sent
//! (`components/chat-plus/useSlashCommands.tsx`).

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlInputElement, KeyboardEvent};

use super::{Held, bottom, compose, menus, refresh, set_attr};
use crate::browser::dom::{self, esc};
use crate::browser::{api, document, lazy, page_locale};
use crate::calc::chat_commands::{self as commands, COMMANDS, When};
use crate::i18n::use_t;
use crate::islands::toast;

fn list(talk: &Held) -> Option<Element> {
    talk.within(".talk-commands:not(.talk-mentions)")
}

/// Takes the list off the page.
pub fn close(talk: &Held) {
    if let Some(list) = list(talk) {
        list.remove();
    }
    if let Some(field) = talk.field() {
        set_attr(&field, "aria-activedescendant", None);
    }
}

/// The list follows what is typed.
pub fn typed(talk: &Held) {
    let Some(field) = talk.field() else { return };
    let found = commands::suggest(&field.value(), talk.group());
    // A request is one line of text to a stranger.
    if found.is_empty() || talk.state.borrow().editing.is_some() || talk.within(".talk-composer .talk-notice").is_some()
    {
        return close(talk);
    }
    talk.state.borrow_mut().command = 0;
    draw(talk, &found);
}

fn draw(talk: &Held, found: &[usize]) {
    let Some(field) = talk.field() else { return };
    let t = use_t("f-messaging");
    let chosen = talk.state.borrow().command.min(found.len() - 1);
    let rows: String = found
        .iter()
        .enumerate()
        .map(|(at, &i)| {
            let (name, usage, key, english) = COMMANDS[i];
            [
                "<li role=\"option\" id=\"talk-command-",
                name,
                "\" data-act=\"command\" data-name=\"",
                name,
                "\" aria-selected=\"",
                if at == chosen { "true" } else { "false" },
                "\"><code dir=\"ltr\">/",
                name,
                " ",
                &esc(usage),
                "</code><span>",
                &esc(said(t, key, english)),
                "</span></li>",
            ]
            .concat()
        })
        .collect();
    let holder = list(talk).or_else(|| {
        let label = t.s("slash-commands", "Commands");
        let holder = dom::build(
            &["<ul class=\"talk-commands\" role=\"listbox\" aria-label=\"", &esc(label), "\"></ul>"].concat(),
        )?;
        field.parent_element()?.insert_before(&holder, Some(&field)).ok()?;
        Some(holder)
    });
    let Some(holder) = holder else { return };
    holder.set_inner_html(&rows);
    if talk.state.borrow().stuck {
        bottom(talk);
    }
    if let Ok(Some(row)) = holder.query_selector("[aria-selected=true]") {
        set_attr(&field, "aria-activedescendant", Some(&row.id()));
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        row.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

/// The catalog's words for a command's line; `said` keeps its English from the table.
fn said(t: crate::i18n::T, key: &str, english: &'static str) -> &'static str {
    t.own(key).unwrap_or(english)
}

/// Puts the name in the field, ready for what follows it.
pub fn complete(talk: &Held, name: &str) {
    close(talk);
    compose::fill(talk, &["/", name, " "].concat());
}

/// Whether the key was the list's.
pub fn key(talk: &Held, event: &KeyboardEvent) -> bool {
    let Some(holder) = list(talk) else { return false };
    let Some(field) = talk.field() else { return false };
    let found = commands::suggest(&field.value(), talk.group());
    if found.is_empty() {
        return false;
    }
    let chosen = talk.state.borrow().command.min(found.len() - 1);
    let typed = field.value().get(1..).unwrap_or_default().to_ascii_lowercase();
    match event.key().as_str() {
        "ArrowDown" | "ArrowUp" => {
            let step = if event.key() == "ArrowDown" { 1 } else { found.len() - 1 };
            talk.state.borrow_mut().command = (chosen + step) % found.len();
            draw(talk, &found);
        }
        "Escape" => holder.remove(),
        // Enter on a name already whole runs it.
        "Tab" => complete(talk, COMMANDS[found[chosen]].0),
        "Enter" if !event.shift_key() && COMMANDS[found[chosen]].0 != typed => {
            complete(talk, COMMANDS[found[chosen]].0)
        }
        _ => return false,
    }
    event.prevent_default();
    true
}

fn clear(talk: &Held) {
    close(talk);
    compose::fill(talk, "");
}

/// Runs `text` if it is a command; a command is never sent as a message.
pub fn run(talk: &Held, text: &str) -> bool {
    let Some((name, args)) = commands::resolve(text, talk.group()) else { return false };
    close(talk);
    match name {
        "gif" => {
            clear(talk);
            gif(talk, args.to_owned());
        }
        "remind" => remind(talk, args),
        "poll" | "checklist" if args.is_empty() => {
            clear(talk);
            menus::sheet(talk, if name == "poll" { lazy::Sheet::Poll } else { lazy::Sheet::Checklist });
        }
        // The server reads the rest; a refused line stays to be put right.
        _ => post(talk, text.to_owned(), true),
    }
    true
}

/// Sends a line to the server's command runner.
pub fn post(talk: &Held, text: String, from_field: bool) {
    let path = talk.chat().path("/command");
    let talk = talk.clone();
    spawn_local(async move {
        match api::send::<Value>("POST", &path, &json!({ "text": text })).await {
            Ok(_) => {
                if from_field {
                    clear(&talk);
                }
                refresh(talk.clone()).await;
                bottom(&talk);
            }
            Err(error) => {
                let said = use_t("f-messaging").s("command-failed", "That command did not work");
                toast::error(error.message.unwrap_or_else(|| said.into()));
            }
        }
    });
}

fn gif(talk: &Held, query: String) {
    let Some(anchor) = talk.within(".talk-tools [data-act=gif]") else { return };
    // Under 480px the button is in the "add" menu, and the picker hangs off that one.
    let anchor = if anchor.client_width() > 0 { Some(anchor) } else { talk.within("[data-act=add]") };
    let Some(anchor) = anchor else { return };
    menus::gif(talk, &anchor, query);
}

/// Sets the picker's search once it is on the page.
pub fn search(query: &str) {
    let found = document().query_selector(".anchored-menu input").ok().flatten();
    let Some(input) = found.and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) else { return };
    input.set_value(query);
    if let Ok(event) = web_sys::Event::new("input") {
        let _ = input.dispatch_event(&event);
    }
}

fn remind(talk: &Held, args: &str) {
    let t = use_t("f-messaging");
    let now = js_sys::Date::now();
    let at = commands::remind(args).map(|(when, label)| {
        let day = |ahead: u32, hour: u32| {
            let at = js_sys::Date::new_0();
            at.set_date(at.get_date() + ahead);
            at.set_hours(hour);
            at.set_minutes(0);
            at.set_seconds(0);
            at.get_time()
        };
        let at = match when {
            When::In(ms) => now + ms,
            // Eight this evening, or in an hour once that is all but here.
            When::Tonight => Some(day(0, 20)).filter(|at| *at > now + 900_000.0).unwrap_or(now + 3_600_000.0),
            When::Tomorrow => day(1, 9),
            When::Week => day(7, 9),
        };
        (at, label)
    });
    // At least a minute away, at most a year.
    let Some((at, label)) = at.filter(|(at, _)| *at >= now + 60_000.0 && *at <= now + 366.0 * 86_400_000.0) else {
        toast::error(t.s("remind-usage", "Use /remind 2h call back (or tonight, tomorrow, 1d, 1h30m)"));
        return;
    };
    let date = js_sys::Date::new(&JsValue::from_f64(at));
    let chat = talk.chat();
    let body = json!({
        "kind": "page",
        "targetId": (["chat-", chat.kind(), "-", &chat.id, "-", &dom::number(now)].concat()),
        "label": label,
        "url": ([if chat.group { "/groups/" } else { "/messages/" }, &chat.id].concat()),
        "remindAt": String::from(date.to_iso_string()),
    });
    let when = String::from(date.to_locale_string(page_locale().code, &JsValue::UNDEFINED));
    let talk = talk.clone();
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/reminders", &body).await {
            Ok(_) => {
                clear(&talk);
                let said = t.with("remind-set", "Reminder set for {{when}}", &[("when", &when)]);
                toast::success(said.into_owned());
            }
            Err(error) => {
                let said = t.s("remind-failed", "Could not set that reminder");
                toast::error(error.message.unwrap_or_else(|| said.into()));
            }
        }
    });
}
