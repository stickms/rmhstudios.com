//! Events in the browser (`RsvpButton.tsx`, `EventComposer.tsx`, `CohostsPanel.tsx`, `CohostInvite.tsx`,
//! `WaitlistPanel.tsx`, `PostUpdateDialog.tsx`, `OccurrenceDialog.tsx`). The panel they stand in is
//! `community_tabs.rs`'s.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlTemplateElement, KeyboardEvent};

use super::community_tabs::{Refusal, announce, call, instant, local_input, moment, once, once_then, refresh};
use super::dom::{all, esc, find, set_attr};
use super::{lazy, member};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// The value of a field.
fn value(of: &Element, selector: &str) -> String {
    let found = find::<Element>(of, selector);
    let value = found.and_then(|element| js_sys::Reflect::get(&element, &"value".into()).ok());
    value.and_then(|value| value.as_string()).unwrap_or_default().trim().to_owned()
}

fn set_value(of: &Element, selector: &str, value: &str) {
    if let Some(field) = find::<Element>(of, selector) {
        let _ = js_sys::Reflect::set(&field, &"value".into(), &value.into());
    }
}

fn show(within: &Element, selector: &str, shown: bool) {
    for element in all::<Element>(within, selector) {
        set_attr(&element, "hidden", (!shown).then_some(""));
    }
}

/// `/api/events/<card>…` for what was pressed.
fn of_event(at: &Element, rest: &str) -> Option<String> {
    let card = at.closest("[data-event]").ok().flatten()?;
    Some(["/api/events/", &crate::address::segment(&attr(&card, "data-event")), rest].concat())
}

fn query(value: &str) -> String {
    String::from(js_sys::encode_uri_component(value))
}

async fn confirmed(title: String, description: String, confirm: String, cancel: String, danger: bool) -> bool {
    let question = Confirm {
        title,
        description: Some(description),
        confirm_label: Some(confirm),
        cancel_label: Some(cancel),
        danger,
    };
    match lazy::confirm(question).await {
        Ok(agreed) => agreed.await,
        Err(_) => false,
    }
}

pub fn click(root: &Element, button: &Element, act: &str) {
    match act {
        "fold" | "past" => fold(root, button),
        "host" => compose(root, None),
        "edit" => compose(root, button.closest("[data-event]").ok().flatten()),
        "rsvp" => rsvp(root, button),
        "not-this-time" => not_this_time(root, button),
        "update-post" => post_update(root, button),
        "update-delete" => delete_update(root, button),
        "skip" | "restore" => change_date(root, button, act == "skip"),
        "move" => move_date(root, button),
        "cohost-accept" | "cohost-decline" => respond(root, button, act == "cohost-accept"),
        "step-down" => step_down(root, button),
        "cohost-remove" => remove_cohost(root, button),
        "pick" => invite(root, button),
        "waitlist-remove" => remove_waiting(root, button),
        _ => {}
    }
}

/// Shows or hides what `data-for` names; the button then says the other thing.
pub fn fold(root: &Element, button: &Element) {
    let Some(panel) = find::<Element>(root, &["#", &attr(button, "data-for")].concat()) else { return };
    let open = panel.has_attribute("hidden");
    set_attr(&panel, "hidden", (!open).then_some(""));
    set_attr(button, "aria-expanded", Some(if open { "true" } else { "false" }));
    // The past is only ever asked for, never put away.
    if button.get_attribute("data-act").as_deref() == Some("past") {
        set_attr(button, "hidden", Some(""));
    }
    if let Some(other) = button.get_attribute("data-alt") {
        set_attr(button, "data-alt", button.text_content().as_deref().map(str::trim));
        button.set_text_content(Some(&other));
    }
    if open {
        match attr(button, "data-load").as_str() {
            "waitlist" => waitlist(panel),
            "cohosts" => cohosts(panel),
            _ => {}
        }
    }
}

// ─── Answering ───────────────────────────────────────────────────────────

fn refused_rsvp(refusal: &Refusal) -> String {
    let t = use_t("site");
    match refusal.status {
        401 => t.s("sign-in-to-rsvp", "Sign in to RSVP.").to_owned(),
        409 => refusal.said().unwrap_or_else(|| t.s("event-full", "This event is full.").to_owned()),
        _ => refusal.said().unwrap_or_else(|| t.s("rsvp-error", "Could not update RSVP.").to_owned()),
    }
}

fn rsvp(root: &Element, button: &Element) {
    let (Some(path), Ok(Some(card))) = (of_event(button, "/rsvp"), button.closest("[data-event]")) else { return };
    let status = attr(button, "data-status");
    let withdrawing = attr(&card, "data-rsvp") == status;
    set_attr(button, "disabled", Some(""));
    let (root, button, id) = (root.clone(), button.clone(), attr(&card, "data-event"));
    leptos::task::spawn_local(async move {
        let answered = match withdrawing {
            true => call("DELETE", &path, None).await,
            false => call("POST", &path, Some(json!({ "status": status }))).await,
        };
        match answered {
            Ok(_) => {
                refresh(&root).await;
                if status == "waitlist" {
                    let said = match withdrawing {
                        true => Some(use_t("event-waitlist").s("left", "You left the waitlist").to_owned()),
                        false => find::<Element>(&root, &["[data-event='", &id, "'] .ct-answer > span"].concat())
                            .and_then(|line| line.text_content()),
                    };
                    announce(&said.unwrap_or_default());
                }
            }
            Err(refusal) => {
                toast::error(refused_rsvp(&refusal));
                set_attr(&button, "disabled", None);
                // The counts may not be the server's any more.
                if refusal.status != 401 {
                    refresh(&root).await;
                }
            }
        }
    });
}

fn occurrence(at: &Element) -> String {
    at.closest("[data-occurrence]").ok().flatten().map(|e| attr(&e, "data-occurrence")).unwrap_or_default()
}

fn refused_repeat(refusal: &Refusal) -> String {
    let words = use_t("f-calendar").s("rec-error", "Could not update your RSVP.");
    refusal.said().unwrap_or_else(|| words.to_owned())
}

fn every_time(root: &Element, input: HtmlInputElement) {
    let (Some(path), Ok(Some(card))) = (of_event(&input, "/rsvp"), input.closest("[data-event]")) else { return };
    let status = attr(&card, "data-rsvp");
    let on = input.checked();
    if status.is_empty() {
        input.set_checked(!on);
        let words = use_t("f-calendar").s("rec-pick-first", "Choose Going or Maybe first, then turn on every time.");
        toast::error(words.to_owned());
        return;
    }
    set_attr(&input, "disabled", Some(""));
    let at = occurrence(&input);
    let root = root.clone();
    leptos::task::spawn_local(async move {
        let body = json!({ "status": status, "everyTime": on, "occurrenceAt": at });
        // Off drops the standing answer and keeps this date.
        let dropped = match on {
            true => Ok(Value::Null),
            false => call("DELETE", &[&path, "?scope=all&occurrenceAt=", &query(&at)].concat(), None).await,
        };
        let answered = match dropped {
            Ok(_) => call("POST", &path, Some(body)).await,
            refused => refused,
        };
        match answered {
            Ok(_) => refresh(&root).await,
            Err(refusal) => {
                toast::error(refused_repeat(&refusal));
                input.set_checked(!on);
                set_attr(&input, "disabled", None);
            }
        }
    });
}

fn not_this_time(root: &Element, button: &Element) {
    let Some(path) = of_event(button, "/rsvp") else { return };
    let path = [&path, "?scope=occurrence&occurrenceAt=", &query(&occurrence(button))].concat();
    let failed = use_t("f-calendar").s("rec-error", "Could not update your RSVP.").to_owned();
    once(root, button, "DELETE", path, None, failed);
}

// ─── Co-hosts and the waitlist ───────────────────────────────────────────

/// `MAX_COHOSTS`.
const MAX_COHOSTS: usize = 5;

fn cohost_refusal(refusal: &Refusal) -> String {
    let t = use_t("event-cohosts");
    match refusal.code() {
        "full" => t.s("error-full", "An event can have at most {{max}} co-hosts.").replace("{{max}}", "5"),
        "blocked" | "banned" => t.s("error-ineligible", "That member can't be invited.").to_owned(),
        "not-member" => t.s("error-not-member", "That member has to join the community first.").to_owned(),
        "self" => t.s("error-self", "You already host this event.").to_owned(),
        "canceled" => t.s("error-canceled", "This event was canceled.").to_owned(),
        "no-invite" | "not-found" => t.s("error-gone", "That invitation is no longer open.").to_owned(),
        _ => t.s("error-generic", "Something went wrong. Try again.").to_owned(),
    }
}

fn person_name(person: &Value, someone: &str) -> String {
    let name = person["name"].as_str().filter(|n| !n.trim().is_empty()).map(str::to_owned);
    name.or_else(|| person["handle"].as_str().map(|h| ["@", h].concat())).unwrap_or_else(|| someone.to_owned())
}

fn face(person: &Value) -> String {
    crate::avatar::html(person["image"].as_str(), "", 24, "")
}

fn remove_button(act: &str, user: &str, label: &str, said: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=""#,
        crate::ui::button::GHOST_SM,
        r#"" data-act=""#,
        act,
        r#"" data-user=""#,
        &esc(user),
        r#"" aria-label=""#,
        &esc(said),
        r#"">"#,
        &esc(label),
        "</button>",
    ]
    .concat()
}

/// The host's list, and the field that invites.
fn cohosts(panel: Element) {
    leptos::task::spawn_local(async move {
        let t = use_t("event-cohosts");
        let Some(path) = of_event(&panel, "/cohosts") else { return };
        let Ok(listed) = call("GET", &path, None).await else {
            let words = esc(t.s("load-error", "Could not load the co-hosts."));
            panel.set_inner_html(&[r#"<p class="ct-off" role="alert">"#, &words, "</p>"].concat());
            return;
        };
        let entries = listed["cohosts"].as_array().cloned().unwrap_or_default();
        let used = t
            .s("used", "{{used}} of {{max}}")
            .replace("{{used}}", &entries.len().to_string())
            .replace("{{max}}", &MAX_COHOSTS.to_string());
        let rows: String = entries
            .iter()
            .map(|entry| {
                let name = person_name(entry, t.s("someone", "A member"));
                let status = match entry["status"].as_str() {
                    Some("accepted") => t.s("status-accepted", "Co-host"),
                    _ => t.s("status-invited", "Invited"),
                };
                let said = t.s("remove-aria", "Remove {{name}} as co-host").replace("{{name}}", &name);
                let id = entry["id"].as_str().unwrap_or_default();
                [
                    r#"<li class="ct-row" data-id=""#,
                    &esc(id),
                    r#"" data-name=""#,
                    &esc(&name),
                    "\">",
                    &face(entry),
                    r#"<div class="ct-who"><p>"#,
                    &esc(&name),
                    r#"</p><p class="t-meta">"#,
                    &esc(status),
                    "</p></div>",
                    &remove_button("cohost-remove", id, t.s("remove", "Remove"), &said),
                    "</li>",
                ]
                .concat()
            })
            .collect();
        let list = match entries.is_empty() {
            true => {
                let words = t.s("empty", "No co-hosts yet. A co-host can edit the event and look after its guests.");
                [r#"<p class="ct-quiet">"#, &esc(words), "</p>"].concat()
            }
            false => ["<ul>", &rows, "</ul>"].concat(),
        };
        let invite = match entries.len() < MAX_COHOSTS {
            true => {
                let hint = esc(t.s("invite-placeholder", "Search by name or handle"));
                [
                    r#"<div class="ct-find"><label class="ct-label">"#,
                    &esc(t.s("invite-label", "Invite a member")),
                    r#"<input class="ct-input" data-find="cohost" role="combobox" aria-expanded="false" aria-autocomplete="list" autocomplete="off" placeholder=""#,
                    &hint,
                    r#""></label><ul class="ct-found" data-found role="listbox" aria-label=""#,
                    &esc(t.s("results", "Matching members")),
                    r#"" hidden></ul></div>"#,
                ]
                .concat()
            }
            false => {
                let words = t
                    .s("full", "That is the most co-hosts an event can have ({{max}}).")
                    .replace("{{max}}", &MAX_COHOSTS.to_string());
                [r#"<p class="t-meta">"#, &esc(&words), "</p>"].concat()
            }
        };
        panel.set_inner_html(
            &[
                r#"<div class="ct-hosts"><div class="ct-between"><h4 class="t-heading">"#,
                &esc(t.s("heading", "Co-hosts")),
                r#"</h4><p class="t-meta">"#,
                &esc(&used),
                "</p></div>",
                &list,
                &invite,
                "</div>",
            ]
            .concat(),
        );
    });
}

/// A member chosen in the invite field.
fn invite(root: &Element, button: &Element) {
    let Some(path) = of_event(button, "/cohosts") else { return };
    let (user, name) = (attr(button, "data-user"), attr(button, "data-name"));
    set_attr(button, "disabled", Some(""));
    let root = root.clone();
    leptos::task::spawn_local(async move {
        match call("POST", &path, Some(json!({ "userId": user }))).await {
            Ok(_) => {
                let t = use_t("event-cohosts");
                announce(&t.s("invited-announce", "Invitation sent to {{name}}.").replace("{{name}}", &name));
                refresh(&root).await;
            }
            Err(refusal) => {
                toast::error(cohost_refusal(&refusal));
            }
        }
    });
}

fn remove_cohost(root: &Element, button: &Element) {
    let Some(path) = of_event(button, "/cohosts") else { return };
    let name = button.closest("li").ok().flatten().map(|row| attr(&row, "data-name")).unwrap_or_default();
    let user = attr(button, "data-user");
    let root = root.clone();
    leptos::task::spawn_local(async move {
        let t = use_t("event-cohosts");
        let agreed = confirmed(
            t.s("remove-title", "Remove {{name}}?").replace("{{name}}", &name),
            t.s("remove-body", "They lose access to this event right away. They are not told.").to_owned(),
            t.s("remove", "Remove").to_owned(),
            t.s("keep", "Keep").to_owned(),
            true,
        )
        .await;
        if !agreed {
            return;
        }
        match call("DELETE", &[&path, "?userId=", &query(&user)].concat(), None).await {
            Ok(_) => {
                announce(&t.s("removed-announce", "{{name}} was removed.").replace("{{name}}", &name));
                refresh(&root).await;
            }
            Err(refusal) => {
                toast::error(cohost_refusal(&refusal));
            }
        }
    });
}

fn respond(root: &Element, button: &Element, accept: bool) {
    let Some(path) = of_event(button, "/cohosts/respond") else { return };
    set_attr(button, "disabled", Some(""));
    let (root, button) = (root.clone(), button.clone());
    leptos::task::spawn_local(async move {
        let t = use_t("event-cohosts");
        match call("POST", &path, Some(json!({ "accept": accept }))).await {
            Ok(_) => {
                announce(match accept {
                    true => t.s("accepted-announce", "You are now a co-host."),
                    false => t.s("declined-announce", "Invitation declined."),
                });
                refresh(&root).await;
            }
            Err(refusal) => {
                toast::error(cohost_refusal(&refusal));
                set_attr(&button, "disabled", None);
                if refusal.code() == "no-invite" {
                    refresh(&root).await;
                }
            }
        }
    });
}

fn step_down(root: &Element, button: &Element) {
    let (Some(path), Some(me)) = (of_event(button, "/cohosts"), member()) else { return };
    let root = root.clone();
    leptos::task::spawn_local(async move {
        let t = use_t("event-cohosts");
        let agreed = confirmed(
            t.s("step-down-title", "Step down as co-host?").to_owned(),
            t.s(
                "step-down-body",
                "You will no longer be able to edit this event or manage its guests. The host can invite you again.",
            )
            .to_owned(),
            t.s("step-down", "Step down").to_owned(),
            t.s("keep-role", "Stay co-host").to_owned(),
            false,
        )
        .await;
        if !agreed {
            return;
        }
        match call("DELETE", &[&path, "?userId=", &query(&me)].concat(), None).await {
            Ok(_) => {
                announce(t.s("stepped-down-announce", "You stepped down as co-host."));
                refresh(&root).await;
            }
            Err(refusal) => {
                toast::error(cohost_refusal(&refusal));
            }
        }
    });
}

/// The host's view of the queue.
fn waitlist(panel: Element) {
    leptos::task::spawn_local(async move {
        let t = use_t("event-waitlist");
        let Some(path) = of_event(&panel, "/waitlist") else { return };
        let Ok(view) = call("GET", &path, None).await else {
            let words = esc(t.s("load-error", "Could not load the waitlist."));
            panel.set_inner_html(&[r#"<p class="ct-off" role="alert">"#, &words, "</p>"].concat());
            return;
        };
        let frozen = match view["closed"] == true {
            true => {
                let words = t.s("frozen", "The event has started. Nobody is promoted from the waitlist now.");
                [r#"<p class="t-meta">"#, &esc(words), "</p>"].concat()
            }
            false => String::new(),
        };
        let rows: String = view["waitlist"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|entry| {
                let name = person_name(entry, t.s("someone", "A member"));
                let at = entry["waitlistedAt"].as_str().unwrap_or_default();
                let when = moment(at, "datetime", None).unwrap_or_default();
                let joined = t.s("joined", "Joined {{time}}").replace("{{time}}", &when);
                let said = t.s("remove-aria", "Remove {{name}} from the waitlist").replace("{{name}}", &name);
                [
                    r#"<li class="ct-row"><span class="t-meta">"#,
                    &entry["position"].as_u64().unwrap_or_default().to_string(),
                    "</span>",
                    &face(entry),
                    r#"<div class="ct-who"><p>"#,
                    &esc(&name),
                    r#"</p><p class="t-meta">"#,
                    &esc(&joined),
                    "</p></div>",
                    &remove_button(
                        "waitlist-remove",
                        entry["userId"].as_str().unwrap_or_default(),
                        t.s("remove", "Remove"),
                        &said,
                    ),
                    "</li>",
                ]
                .concat()
            })
            .collect();
        let list = match rows.is_empty() {
            true => [r#"<p class="ct-quiet">"#, &esc(t.s("empty", "Nobody is waiting.")), "</p>"].concat(),
            false => ["<ol>", &rows, "</ol>"].concat(),
        };
        let heading = esc(t.s("heading", "Waitlist"));
        panel.set_inner_html(&[r#"<section aria-label=""#, &heading, "\">", &frozen, &list, "</section>"].concat());
    });
}

fn remove_waiting(root: &Element, button: &Element) {
    let Some(path) = of_event(button, "/waitlist") else { return };
    let path = [&path, "?userId=", &query(&attr(button, "data-user"))].concat();
    let t = use_t("event-waitlist");
    let failed = t.s("remove-error", "Could not remove them from the waitlist.").to_owned();
    let done = t.s("removed", "Removed from the waitlist.").to_owned();
    once_then(root, button, "DELETE", path, None, failed, Some(done));
}

// ─── Finding members ─────────────────────────────────────────────────────

/// How long a search waits for more typing.
const PAUSE: Duration = Duration::from_millis(150);

/// The field, its list and what needs no suggestion.
fn found_list(field: &Element) -> Option<Element> {
    let holder = field.closest("[data-repeats], .ct-find").ok().flatten()?;
    find::<Element>(&holder, "[data-found]")
}

fn suggest(field: &Element) {
    thread_local!(static LATEST: Cell<u32> = const { Cell::new(0) });
    let Some(list) = found_list(field) else { return };
    let kind = attr(field, "data-find");
    let value = js_sys::Reflect::get(field, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let term = value.trim().trim_start_matches('@').to_owned();
    let mine = LATEST.get() + 1;
    LATEST.set(mine);
    // The rotation waits for two letters, an invitation for one (`PersonPicker`, `useMemberSearch`).
    let least = if kind == "rotation" { 2 } else { 1 };
    if term.chars().count() < least {
        set_attr(&list, "hidden", Some(""));
        set_attr(field, "aria-expanded", Some("false"));
        return;
    }
    let field = field.clone();
    set_timeout(
        move || {
            if LATEST.get() != mine {
                return;
            }
            leptos::task::spawn_local(async move {
                let Ok(found) = call("GET", &["/api/users/search?q=", &query(&term)].concat(), None).await else {
                    return;
                };
                if LATEST.get() != mine {
                    return;
                }
                let mut skip: Vec<String> = Vec::new();
                if kind == "cohost" {
                    skip.extend(member());
                    let holder = field.closest(".ct-hosts").ok().flatten();
                    let listed = holder.map(|h| all::<Element>(&h, "li[data-id]")).unwrap_or_default();
                    skip.extend(listed.iter().map(|row| attr(row, "data-id")));
                } else if let Ok(Some(holder)) = field.closest("[data-repeats]") {
                    skip.extend(all::<Element>(&holder, "[data-picked] li").iter().map(|row| attr(row, "data-id")));
                }
                let rows: String = found["users"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default()
                    .iter()
                    .filter(|user| !skip.iter().any(|id| user["id"].as_str() == Some(id)))
                    .enumerate()
                    .map(|(at, user)| {
                        let name = person_name(user, "");
                        let handle = user["handle"].as_str().map(|h| ["@", h].concat()).unwrap_or_default();
                        [
                            r#"<li role="presentation"><button type="button" role="option" tabindex="-1" data-act="pick" aria-selected=""#,
                            if at == 0 { "true" } else { "false" },
                            r#"" data-user=""#,
                            &esc(user["id"].as_str().unwrap_or_default()),
                            r#"" data-name=""#,
                            &esc(&name),
                            "\">",
                            &face(user),
                            "<span>",
                            &esc(&name),
                            r#"</span><span class="t-meta">"#,
                            &esc(&handle),
                            "</span></button></li>",
                        ]
                        .concat()
                    })
                    .collect();
                list.set_inner_html(&rows);
                set_attr(&list, "hidden", rows.is_empty().then_some(""));
                set_attr(&field, "aria-expanded", Some(if rows.is_empty() { "false" } else { "true" }));
            });
        },
        PAUSE,
    );
}

/// The arrows, Enter and Escape in a search field.
pub fn suggest_keys(within: &Element, event: &KeyboardEvent) {
    let Some(field) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if !field.has_attribute("data-find") || !within.contains(Some(&field)) {
        return;
    }
    let Some(list) = found_list(&field) else { return };
    let options = all::<Element>(&list, "[role=option]");
    // Enter in a search field never sends the form around it.
    if event.key() == "Enter" {
        event.prevent_default();
    }
    if options.is_empty() || list.has_attribute("hidden") {
        return;
    }
    let at = options.iter().position(|o| attr(o, "aria-selected") == "true").unwrap_or(0);
    let to = match event.key().as_str() {
        "ArrowDown" => (at + 1) % options.len(),
        "ArrowUp" => (at + options.len() - 1) % options.len(),
        "Enter" => {
            if let Some(chosen) = options[at].dyn_ref::<HtmlElement>() {
                chosen.click();
            }
            return;
        }
        "Escape" => {
            // The list closes, not the dialog around it.
            event.prevent_default();
            event.stop_propagation();
            set_attr(&list, "hidden", Some(""));
            set_attr(&field, "aria-expanded", Some("false"));
            return;
        }
        _ => return,
    };
    event.prevent_default();
    for (i, option) in options.iter().enumerate() {
        set_attr(option, "aria-selected", Some(if i == to { "true" } else { "false" }));
    }
}

pub fn input(_root: &Element, event: &Event) {
    if let Some(field) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
        && field.has_attribute("data-find")
    {
        suggest(&field);
    }
}

pub fn change(root: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    if attr(&target, "data-act") == "every" {
        every_time(root, target);
    }
}

// ─── Hosting and editing ─────────────────────────────────────────────────

/// `MAX` of the rotation's picker.
const ROTATION: usize = 12;

/// The dialog that hosts an event, or edits the one on `card`.
fn compose(root: &Element, card: Option<Element>) {
    let Some(template) = find::<HtmlTemplateElement>(root, "template[data-event-form]") else { return };
    let look = Look { described: false, ..Look::new(dialog::SM_MD) };
    let Some(dialog) = Dialog::open(look, &template.inner_html(), || {}) else { return };
    let content = dialog.content().clone();
    let edit: Option<Value> = card.as_ref().and_then(|card| serde_json::from_str(&attr(card, "data-edit")).ok());
    show(&content, "[data-new]", edit.is_none());
    show(&content, "[data-old]", edit.is_some());
    if let Some(edit) = &edit {
        for (field, key) in [("[name=title]", "title"), ("[name=description]", "description")] {
            set_value(&content, field, edit[key].as_str().unwrap_or_default());
        }
        for (field, key) in [("[name=startsAt]", "startsAt"), ("[name=endsAt]", "endsAt")] {
            let at = edit[key].as_str().map(|at| local_input(js_sys::Date::new(&at.into()).get_time()));
            set_value(&content, field, &at.unwrap_or_default());
        }
        set_value(&content, "[name=venueKind]", edit["venueKind"].as_str().unwrap_or("IRL"));
        set_value(&content, "[name=venueRef]", edit["venueRef"].as_str().unwrap_or_default());
        let capacity = edit["capacity"].as_u64().map(|c| c.to_string()).unwrap_or_default();
        set_value(&content, "[name=capacity]", &capacity);
        // A series keeps its time: this form does not move it.
        show(&content, "[data-times]", edit["series"] != true);
    }
    venue_field(&content);
    check(&content, edit.as_ref());
    let edit = Rc::new(edit);
    let (own, kept) = (dialog.clone(), edit.clone());
    dialog.on("input", move |_, event| {
        input(own.content(), &event);
        check(own.content(), kept.as_ref().as_ref());
    });
    let (own, kept) = (dialog.clone(), edit.clone());
    dialog.on("change", move |_, event| {
        let content = own.content();
        let name = event.target().and_then(|t| t.dyn_into::<Element>().ok()).map(|t| attr(&t, "name"));
        match name.as_deref() {
            Some("venueKind") => venue_field(content),
            Some("rule") => show(content, "[data-repeats]", value(content, "[name=rule]") != "none"),
            _ => {}
        }
        check(content, kept.as_ref().as_ref());
    });
    let own = dialog.clone();
    dialog.on("keydown", move |_, event| suggest_keys(own.content(), &event.unchecked_into()));
    let own = dialog.clone();
    dialog.on("click", move |_, event| picked(own.content(), &event));
    let own = dialog.clone();
    let root = root.clone();
    let host = template.get_attribute("data-community");
    let id = card.map(|card| attr(&card, "data-event"));
    dialog.on("submit", move |_, event| {
        event.prevent_default();
        save(&root, &own, host.clone(), id.clone(), edit.as_ref().as_ref());
    });
}

/// The venue's own field says what kind it is.
fn venue_field(content: &Element) {
    let kind = value(content, "[name=venueKind]");
    let Some(option) = find::<Element>(content, &["[name=venueKind] option[value=", &kind, "]"].concat()) else {
        return;
    };
    if let Some(label) = find::<Element>(content, "[data-ref-label]") {
        label.set_text_content(Some(&attr(&option, "data-label")));
    }
    if let Some(field) = find::<Element>(content, "[name=venueRef]") {
        set_attr(&field, "placeholder", Some(&attr(&option, "data-hint")));
        set_attr(&field, "type", Some(if kind == "URL" { "url" } else { "text" }));
    }
}

fn complete(content: &Element, edit: Option<&Value>) -> bool {
    let series = edit.is_some_and(|edit| edit["series"] == true);
    value(content, "[name=title]").chars().count() >= 3
        && (series || !value(content, "[name=startsAt]").is_empty())
        && (value(content, "[name=venueKind]") != "URL" || !value(content, "[name=venueRef]").is_empty())
}

fn check(content: &Element, edit: Option<&Value>) {
    if let Some(button) = find::<Element>(content, "button[type=submit]") {
        set_attr(&button, "disabled", (!complete(content, edit)).then_some(""));
    }
}

/// A member chosen for the rotation, or taken out of it.
fn picked(content: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(button) = target.closest("[data-act]").ok().flatten() else { return };
    let Some(list) = find::<Element>(content, "[data-picked]") else { return };
    let field = find::<HtmlInputElement>(content, "[data-find=rotation]");
    match attr(&button, "data-act").as_str() {
        "pick" => {
            let (id, name) = (attr(&button, "data-user"), attr(&button, "data-name"));
            let t = use_t("f-calendar");
            let remove = t.s("picker-remove", "Remove {{name}}").replace("{{name}}", &name);
            let chip = [
                r#"<li class="ct-tag" data-id=""#,
                &esc(&id),
                "\">",
                &esc(&name),
                r#" <button type="button" data-act="unpick" aria-label=""#,
                &esc(&remove),
                r#"">×</button></li>"#,
            ]
            .concat();
            let _ = list.insert_adjacent_html("beforeend", &chip);
            show(content, "[data-found]", false);
            if let Some(field) = &field {
                field.set_value("");
                let _ = field.focus();
            }
        }
        "unpick" => {
            if let Ok(Some(chip)) = button.closest("li") {
                chip.remove();
            }
            if let Some(field) = &field {
                set_attr(field, "disabled", None);
                let _ = field.focus();
            }
        }
        _ => return,
    }
    if let Some(field) = &field {
        set_attr(field, "disabled", (all::<Element>(&list, "li").len() >= ROTATION).then_some(""));
    }
}

/// The viewer's time zone.
fn zone() -> String {
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    let options = format.resolved_options();
    js_sys::Reflect::get(&options, &"timeZone".into())
        .ok()
        .and_then(|zone| zone.as_string())
        .unwrap_or_else(|| "UTC".to_owned())
}

fn save(root: &Element, dialog: &Dialog, host: Option<String>, id: Option<String>, edit: Option<&Value>) {
    let content = dialog.content().clone();
    let Some(button) = find::<Element>(&content, "button[type=submit]") else { return };
    if button.has_attribute("disabled") || !complete(&content, edit) {
        return;
    }
    let of = |name: &str| value(&content, &["[name=", name, "]"].concat());
    let series = edit.is_some_and(|edit| edit["series"] == true);
    let (description, place, capacity) = (of("description"), of("venueRef"), of("capacity").parse::<u64>().ok());
    let mut body = json!({ "title": of("title"), "venueKind": of("venueKind") });
    if id.is_some() {
        body["description"] = description.into();
        body["venueRef"] = (!place.is_empty()).then_some(place).into();
        body["capacity"] = capacity.into();
        if !series {
            body["startsAt"] = instant(&of("startsAt")).into();
            body["endsAt"] = instant(&of("endsAt")).into();
        }
    } else {
        body["startsAt"] = instant(&of("startsAt")).into();
        if let Some(ends) = instant(&of("endsAt")) {
            body["endsAt"] = ends.into();
        }
        if !description.is_empty() {
            body["description"] = description.into();
        }
        if !place.is_empty() {
            body["venueRef"] = place.into();
        }
        if let Some(capacity) = capacity.filter(|c| *c > 0) {
            body["capacity"] = capacity.into();
        }
        if let Some(community) = host {
            body["communityId"] = community.into();
        }
        let rule = of("rule");
        if rule != "none" {
            let until = of("until");
            let until = (!until.is_empty()).then(|| instant(&[&until, "T23:59:59"].concat())).flatten();
            let rotation: Vec<String> =
                all::<Element>(&content, "[data-picked] li").iter().map(|row| attr(row, "data-id")).collect();
            body["recurrence"] = json!({ "rule": rule, "tz": zone(), "until": until, "rotatingHostIds": rotation });
        }
    }
    set_attr(&button, "disabled", Some(""));
    let (root, dialog) = (root.clone(), dialog.clone());
    leptos::task::spawn_local(async move {
        let saved = match &id {
            Some(id) => call("PATCH", &["/api/events/", &crate::address::segment(id)].concat(), Some(body)).await,
            None => call("POST", "/api/events", Some(body)).await,
        };
        let (t, edits) = (use_t("site"), use_t("event-cohosts"));
        match saved {
            Ok(_) => {
                dialog.close();
                toast::success(
                    match id {
                        Some(_) => edits.s("event-saved", "Event saved."),
                        None => t.s("event-created", "Event created!"),
                    }
                    .to_owned(),
                );
                refresh(&root).await;
            }
            Err(refusal) => {
                let words = match id {
                    Some(_) => edits.s("event-save-error", "Could not save the event."),
                    None => t.s("event-create-error", "Could not create event"),
                };
                toast::error(refusal.said().unwrap_or_else(|| words.to_owned()));
                set_attr(&button, "disabled", None);
            }
        }
    });
}

// ─── Updates ─────────────────────────────────────────────────────────────

fn update_refusal(refusal: &Refusal) -> String {
    let t = use_t("event-updates");
    match refusal.code() {
        "RATE_LIMITED" => match refusal.body["nextAt"].as_str().and_then(|at| moment(at, "daytime", None)) {
            Some(when) => t
                .s("error-rate-limited", "An event can have 3 updates a day. The next one can be posted {{when}}.")
                .replace("{{when}}", &when),
            None => t.s("error-rate-limited-soon", "An event can have 3 updates a day. Try again later.").to_owned(),
        },
        "CANCELED" => t.s("error-canceled", "This event was canceled, so it cannot get updates.").to_owned(),
        "FORBIDDEN" => t.s("error-forbidden", "Only the host or a co-host can post updates.").to_owned(),
        "BAD_OCCURRENCE" => t.s("error-bad-date", "That date is no longer on the calendar. Pick another.").to_owned(),
        _ => t.s("error-generic", "Something went wrong. Try again.").to_owned(),
    }
}

/// `UPDATE_MAX`.
const UPDATE_MAX: usize = 500;

fn dialog_button(label: &str, act: &str, submit: bool) -> String {
    let (kind, variant, class) = match submit {
        true => ("submit", "primary", crate::ui::button::PRIMARY_SM),
        false => ("button", "ghost", crate::ui::button::GHOST_SM),
    };
    [
        "<button type=\"",
        kind,
        r#"" data-slot="button" data-variant=""#,
        variant,
        r#"" data-size="sm" class=""#,
        class,
        r#"" data-act=""#,
        act,
        r#""><span data-slot="button-label" class="contents">"#,
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

fn heading(title: &str, body: &str) -> String {
    [
        r#"<div class="flex flex-col gap-2 pr-11 text-left"><h2 data-slot="dialog-title" class="t-heading">"#,
        &esc(title),
        r#"</h2><p data-dialog-description class="ct-quiet">"#,
        &esc(body),
        "</p></div>",
    ]
    .concat()
}

fn post_update(root: &Element, button: &Element) {
    let (Some(path), Ok(Some(section))) = (of_event(button, "/updates"), button.closest(".ct-updates")) else {
        return;
    };
    let t = use_t("event-updates");
    // A repeating event's dates, as `[original start, shown start]`.
    let dates: Option<Vec<(String, String)>> =
        section.get_attribute("data-dates").and_then(|d| serde_json::from_str(&d).ok());
    let tz = section.get_attribute("data-tz");
    let when = dates.as_ref().map_or_else(String::new, |dates| {
        let options: String = dates
            .iter()
            .map(|(original, shown)| {
                let words = moment(shown, "daytime", tz.as_deref()).unwrap_or_else(|| shown.clone());
                ["<option value=\"", &esc(original), "\">", &esc(&words), "</option>"].concat()
            })
            .collect();
        [
            r#"<label class="ct-label">"#,
            &esc(t.s("field-when", "About")),
            r#"<select class="ct-input" name="when">"#,
            &options,
            r#"<option value="series">"#,
            &esc(t.s("option-series", "Every date")),
            "</option></select></label>",
        ]
        .concat()
    });
    let html = [
        r#"<form class="ct-form">"#,
        &heading(
            t.s("dialog-title", "Post an update"),
            t.s("dialog-body", "Everyone going, maybe or on the waitlist is told. It stays on the event."),
        ),
        &when,
        r#"<label class="ct-label">"#,
        &esc(t.s("field-text", "Update")),
        r#"<textarea class="ct-input" name="text" rows="4" required maxlength="500" placeholder=""#,
        &esc(t.s("placeholder", "We moved to room 4")),
        r#""></textarea></label><p class="t-meta" data-left></p><p class="ct-off" role="alert" data-error hidden></p><div class="ct-end">"#,
        &dialog_button(t.s("cancel", "Cancel"), "dismiss", false),
        &dialog_button(t.s("post-plain", "Post update"), "", true),
        "</div></form>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_MD), &html, || {}) else { return };
    let repeats = dates.is_some();
    update_state(dialog.content());
    recipients(dialog.content().clone(), path.clone(), repeats);
    let own = dialog.clone();
    dialog.on("input", move |_, _| update_state(own.content()));
    let (own, about) = (dialog.clone(), path.clone());
    dialog.on("change", move |_, _| recipients(own.content().clone(), about.clone(), repeats));
    let (own, root) = (dialog.clone(), root.clone());
    dialog.on("submit", move |_, event| {
        event.prevent_default();
        let content = own.content().clone();
        let text = value(&content, "[name=text]");
        let Some(send) = find::<Element>(&content, "button[type=submit]") else { return };
        if text.is_empty() || send.has_attribute("disabled") {
            return;
        }
        let mut body = json!({ "body": text });
        if repeats {
            let when = value(&content, "[name=when]");
            body["occurrenceAt"] = (when != "series").then_some(when).into();
        }
        set_attr(&send, "disabled", Some(""));
        show(&content, "[data-error]", false);
        let (own, root, path) = (own.clone(), root.clone(), path.clone());
        leptos::task::spawn_local(async move {
            match call("POST", &path, Some(body)).await {
                Ok(_) => {
                    own.close();
                    toast::success(use_t("event-updates").s("posted", "Update posted.").to_owned());
                    refresh(&root).await;
                }
                Err(refusal) => {
                    if let Some(line) = find::<Element>(&content, "[data-error]") {
                        line.set_text_content(Some(&update_refusal(&refusal)));
                    }
                    show(&content, "[data-error]", true);
                    set_attr(&send, "disabled", None);
                }
            }
        });
    });
}

fn update_state(content: &Element) {
    let text = js_sys::Reflect::get(
        &find::<Element>(content, "[name=text]").map(JsValue::from).unwrap_or(JsValue::NULL),
        &"value".into(),
    );
    let text = text.ok().and_then(|v| v.as_string()).unwrap_or_default();
    let left = UPDATE_MAX.saturating_sub(text.encode_utf16().count());
    if let Some(line) = find::<Element>(content, "[data-left]") {
        let words =
            use_t("event-updates").count("remaining", "{{count}} character left", "{{count}} characters left", left);
        line.set_text_content(Some(&words));
    }
    if let Some(send) = find::<Element>(content, "button[type=submit]") {
        set_attr(&send, "disabled", text.trim().is_empty().then_some(""));
    }
}

/// Says on the button how many people a post will tell. A failed read leaves the count out.
fn recipients(content: Element, path: String, repeats: bool) {
    leptos::task::spawn_local(async move {
        let about = match repeats {
            true => ["?occurrenceAt=", &query(&value(&content, "[name=when]"))].concat(),
            false => String::new(),
        };
        let found = call("GET", &[&path, "/recipients", &about].concat(), None).await;
        let Some(count) = found.ok().and_then(|found| found["count"].as_u64()) else { return };
        let words = use_t("event-updates").count(
            "post-notify",
            "Post and notify {{count}} person",
            "Post and notify {{count}} people",
            count as usize,
        );
        if let Some(label) = find::<Element>(&content, "button[type=submit] [data-slot=button-label]") {
            label.set_text_content(Some(&words));
        }
    });
}

fn delete_update(root: &Element, button: &Element) {
    let (Some(path), Ok(Some(row))) = (of_event(button, "/updates/"), button.closest("[data-update]")) else { return };
    let path = [path, crate::address::segment(&attr(&row, "data-update"))].concat();
    let root = root.clone();
    leptos::task::spawn_local(async move {
        let t = use_t("event-updates");
        let agreed = confirmed(
            t.s("delete-title", "Delete this update?").to_owned(),
            t.s("delete-body", "It is removed from the event. People who were told keep their notification.")
                .to_owned(),
            t.s("delete", "Delete").to_owned(),
            t.s("cancel", "Cancel").to_owned(),
            true,
        )
        .await;
        if !agreed {
            return;
        }
        if call("DELETE", &path, None).await.is_err() {
            toast::error(t.s("error-delete", "That update can no longer be deleted.").to_owned());
        }
        refresh(&root).await;
    });
}

// ─── Dates of a series ───────────────────────────────────────────────────

fn date_refusal(code: &str) -> &'static str {
    let t = use_t("event-occurrences");
    match code {
        "COLLIDES" => t.s("error-collides", "That time is on or past another date of this event."),
        "MOVE_PAST" => t.s("error-move-past", "Pick a time in the future."),
        "PAST" => t.s("error-past", "That date has already passed."),
        "BAD_END" => t.s("error-bad-end", "The end has to be after the start."),
        "TOO_MANY" => t.s("error-too-many", "An event can have at most 52 changed dates."),
        "CANCELED" => t.s("error-canceled", "This event was canceled."),
        "FORBIDDEN" => t.s("error-forbidden", "Only the host or a co-host can change dates."),
        _ => t.s("error-generic", "Something went wrong. Try again."),
    }
}

fn change_date(root: &Element, button: &Element, skip: bool) {
    let (Some(path), Ok(Some(row))) = (of_event(button, "/occurrences"), button.closest("[data-date]")) else { return };
    let at = attr(&row, "data-date");
    let root = root.clone();
    leptos::task::spawn_local(async move {
        let t = use_t("event-occurrences");
        let changed = match skip {
            true => call("PUT", &path, Some(json!({ "occurrenceAt": at, "kind": "skip" }))).await,
            false => call("DELETE", &[&path, "?occurrenceAt=", &query(&at)].concat(), None).await,
        };
        match changed {
            Ok(_) => {
                toast::success(
                    match skip {
                        true => t.s("skipped-toast", "Date skipped. Everyone who answered was told."),
                        false => t.s("restored-toast", "Date restored."),
                    }
                    .to_owned(),
                );
                refresh(&root).await;
            }
            Err(refusal) => {
                toast::error(date_refusal(refusal.code()).to_owned());
            }
        }
    });
}

/// `YYYY-MM-DD HH:MM` on the wall in `zone`, at `ms`.
fn wall(ms: f64, zone: &str) -> Option<(String, String)> {
    let at = js_sys::Date::new(&ms.into());
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"timeZone".into(), &zone.into());
    let call = js_sys::Reflect::get(&at, &"toLocaleString".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
    // Swedish writes dates as ISO does.
    let text = call.call2(&at, &"sv-SE".into(), &options).ok()?.as_string()?;
    let (day, time) = text.split_once(' ')?;
    Some((day.to_owned(), time.get(..5)?.to_owned()))
}

/// The instant the wall in `zone` shows that day and time (`wallToUtcMs`, `lib/calendar/tz.ts`).
fn utc_of(day: &str, time: &str, zone: &str) -> Option<f64> {
    let as_utc = |day: &str, time: &str| js_sys::Date::parse(&[day, "T", time, ":00Z"].concat());
    let wanted = as_utc(day, time);
    if wanted.is_nan() {
        return None;
    }
    let mut at = wanted;
    for _ in 0..2 {
        let (shown_day, shown_time) = wall(at, zone)?;
        at += wanted - as_utc(&shown_day, &shown_time);
    }
    Some(at)
}

fn move_date(root: &Element, button: &Element) {
    let (Some(path), Ok(Some(row))) = (of_event(button, "/occurrences"), button.closest("[data-date]")) else { return };
    let Ok(Some(section)) = row.closest("[data-tz]") else { return };
    let tz = attr(&section, "data-tz");
    let t = use_t("event-occurrences");
    let ms = |name: &str| row.get_attribute(name).map(|at| js_sys::Date::new(&at.into()).get_time());
    let (day, from) = ms("data-starts").and_then(|at| wall(at, &tz)).unwrap_or_default();
    let to = ms("data-ends").and_then(|at| wall(at, &tz)).map(|(_, time)| time).unwrap_or_default();
    let at = attr(&row, "data-date");
    let original = moment(&at, "day", Some(&tz)).unwrap_or_default();
    let field = |label: &str, kind: &str, name: &str, value: &str, more: &str| {
        [
            r#"<label class="ct-label">"#,
            &esc(label),
            r#"<input class="ct-input" type=""#,
            kind,
            r#"" name=""#,
            name,
            r#"" value=""#,
            &esc(value),
            "\"",
            more,
            "></label>",
        ]
        .concat()
    };
    let note_more = [r#" maxlength="200" placeholder=""#, &esc(t.s("note-placeholder", "Why it moved")), "\""].concat();
    let html = [
        r#"<form class="ct-form" novalidate>"#,
        &heading(
            &t.s("dialog-title", "Change {{date}}").replace("{{date}}", &original),
            &t.s("dialog-body", "Only this date changes. Answers stay as they are. Times are in {{tz}}.")
                .replace("{{tz}}", &tz),
        ),
        &field(t.s("field-date", "Date"), "date", "day", &day, " required"),
        r#"<div class="ct-pair">"#,
        &field(t.s("field-start", "Start time"), "time", "from", &from, " required"),
        &field(t.s("field-end", "End time"), "time", "to", &to, ""),
        "</div>",
        &field(t.s("field-note", "Note (optional)"), "text", "note", &attr(&row, "data-note"), &note_more),
        r#"<p class="ct-off" role="alert" data-error hidden></p><div class="ct-end">"#,
        &dialog_button(t.s("cancel", "Cancel"), "dismiss", false),
        &dialog_button(t.s("save", "Save"), "", true),
        "</div></form>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_MD), &html, || {}) else { return };
    let (own, root) = (dialog.clone(), root.clone());
    dialog.on("submit", move |_, event| {
        event.prevent_default();
        let content = own.content().clone();
        let Some(send) = find::<Element>(&content, "button[type=submit]") else { return };
        if send.has_attribute("disabled") {
            return;
        }
        let complain = |content: &Element, words: &str| {
            if let Some(line) = find::<Element>(content, "[data-error]") {
                line.set_text_content(Some(words));
            }
            show(content, "[data-error]", true);
        };
        let (day, from, to) =
            (value(&content, "[name=day]"), value(&content, "[name=from]"), value(&content, "[name=to]"));
        let Some(starts) = utc_of(&day, &from, &tz) else {
            let words = use_t("event-occurrences").s("error-incomplete", "Choose a date and a start time.");
            return complain(&content, words);
        };
        let ends = utc_of(&day, &to, &tz);
        if ends.is_some_and(|ends| ends <= starts) {
            return complain(&content, date_refusal("BAD_END"));
        }
        let iso = |ms: f64| String::from(js_sys::Date::new(&ms.into()).to_iso_string());
        let note = value(&content, "[name=note]");
        let body = json!({
            "occurrenceAt": at,
            "kind": "move",
            "startsAt": iso(starts),
            "endsAt": ends.map(iso),
            "note": (!note.is_empty()).then_some(note),
        });
        set_attr(&send, "disabled", Some(""));
        show(&content, "[data-error]", false);
        let (own, root, path) = (own.clone(), root.clone(), path.clone());
        leptos::task::spawn_local(async move {
            match call("PUT", &path, Some(body)).await {
                Ok(_) => {
                    own.close();
                    let words = use_t("event-occurrences").s("saved", "Date changed. Everyone who answered was told.");
                    toast::success(words.to_owned());
                    refresh(&root).await;
                }
                Err(refusal) => {
                    complain(&content, date_refusal(refusal.code()));
                    set_attr(&send, "disabled", None);
                }
            }
        });
    });
}

// ─── Links ───────────────────────────────────────────────────────────────

/// Sends an update's link through `/out` when the site flags its host (`SafeLink.tsx`).
pub fn outward(root: &Element) {
    let host = |link: &Element| {
        let url = web_sys::Url::new(&attr(link, "href")).ok()?;
        crate::calc::link_risk::normalize_host(&url.hostname())
    };
    let out = |link: &Element| {
        let href = attr(link, "href");
        set_attr(link, "href", Some(&["/out?url=", &query(&href)].concat()));
    };
    let mut asked: Vec<(Element, String)> = Vec::new();
    for link in all::<Element>(root, "a[data-outward]") {
        match host(&link) {
            Some(host) => asked.push((link, host)),
            None => out(&link),
        }
    }
    if asked.is_empty() {
        return;
    }
    let mut hosts: Vec<String> = asked.iter().map(|(_, host)| host.clone()).collect();
    hosts.sort();
    hosts.dedup();
    hosts.truncate(20);
    leptos::task::spawn_local(async move {
        let Ok(said) = call("POST", "/api/links/check", Some(json!({ "hosts": hosts }))).await else { return };
        for (link, host) in asked {
            let risk = &said["risk"][&host];
            if risk == "deny" || risk == "new" {
                out(&link);
            }
        }
    });
}
