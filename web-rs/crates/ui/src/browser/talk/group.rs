//! What only a group chat does: its own stream, the `@` list over the field, leaving, and going to a message a
//! mention's notification named.

use leptos::task::spawn_local;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element, EventSource, KeyboardEvent, MessageEvent};

use super::{Held, back, compose, find, heard_of, menus, rich, set_attr};
use crate::browser::dom::{self, Listener, all, esc};
use crate::browser::{api, document, lazy, visible, window};
use crate::calc::mentions;
use crate::islands::toast;

/// The group's stream, and what hears it. Dropping it closes it.
pub(super) struct Live {
    source: EventSource,
    _heard: Vec<Listener>,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.source.close();
    }
}

fn data(event: &web_sys::Event) -> Value {
    let text = event.dyn_ref::<MessageEvent>().and_then(|e| e.data().as_string()).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Listens to the group on screen, while it is on screen. The browser connects again by itself when a connection ends.
pub(super) fn listen(talk: &Held) {
    let was = talk.live.borrow_mut().take();
    drop(was);
    if !talk.group() || !visible() {
        return;
    }
    let path = talk.path("/stream");
    let Ok(source) = EventSource::new(&path) else { return };
    let mut heard = Vec::new();
    for name in ["message", "reaction", "chat-update"] {
        let held = talk.clone();
        heard.push(dom::on(&source, name, move |event| {
            let said = data(&event);
            if said["op"] == "group" && said["change"] == "removed" {
                // Leaving is told the same way; the reader who asked is already on the way to the list.
                if held.pane("data-leaving").is_empty() && said["userId"].as_str() == Some(&held.pane("data-viewer")) {
                    let words = held.word("removed").replace("{{name}}", &held.pane("data-name"));
                    toast::success(words);
                    // The page now says the group is not there.
                    let _ = window().location().reload();
                }
                return;
            }
            // The open thread asks again for itself.
            if said["op"] == "thread"
                && let Some(parent) = said["parentId"].as_str()
            {
                crate::browser::inbox::tell("rmh:thread", parent);
            }
            heard_of(&held, said["messageId"].as_str());
        }));
    }
    // A connection made again may have missed something.
    let held = talk.clone();
    let mut first = true;
    heard.push(dom::on(&source, "open", move |event| {
        // The server's own first message is named "open" too.
        if !event.has_type::<MessageEvent>() && !std::mem::take(&mut first) {
            back(&held);
        }
    }));
    *talk.live.borrow_mut() = Some(Live { source, _heard: heard });
}

struct Offered {
    handle: String,
    name: String,
    face: String,
}

fn members(talk: &Held) -> Vec<Offered> {
    let Some(holder) = find::<web_sys::HtmlTemplateElement>(&talk.root, ".talk-members") else { return Vec::new() };
    let Ok(rows) = holder.content().query_selector_all("li") else { return Vec::new() };
    (0..rows.length())
        .filter_map(|i| rows.get(i)?.dyn_into::<Element>().ok())
        .map(|row| {
            let get = |name| row.get_attribute(name).unwrap_or_default();
            Offered { handle: get("data-handle"), name: get("data-name"), face: row.inner_html() }
        })
        .collect()
}

fn list(talk: &Held) -> Option<Element> {
    talk.within(".talk-mentions")
}

pub(super) fn close(talk: &Held) {
    if let Some(list) = list(talk) {
        list.remove();
        if let Some(field) = talk.field() {
            set_attr(&field, "aria-activedescendant", None);
        }
    }
}

/// The field up to its caret, and what is after it. The caret is counted in UTF-16 units.
fn halves(talk: &Held) -> Option<(String, String)> {
    let field = talk.field()?;
    let units: Vec<u16> = field.value().encode_utf16().collect();
    let caret = (field.selection_end().ok().flatten()? as usize).min(units.len());
    Some((String::from_utf16_lossy(&units[..caret]), String::from_utf16_lossy(&units[caret..])))
}

/// The list follows what is typed after an `@`.
pub(super) fn typed(talk: &Held) {
    let Some((before, _)) = halves(talk).filter(|_| talk.group()) else { return };
    let Some((_, what)) = mentions::trigger(&before) else { return close(talk) };
    talk.state.borrow_mut().mention = 0;
    draw(talk, what);
}

fn found(talk: &Held, what: &str) -> Vec<Offered> {
    let mut all = members(talk);
    let named: Vec<(&str, &str)> = all.iter().map(|m| (m.handle.as_str(), m.name.as_str())).collect();
    let ranked = mentions::rank(&named, what);
    let mut taken: Vec<Option<Offered>> = all.drain(..).map(Some).collect();
    ranked.into_iter().filter_map(|i| taken[i].take()).collect()
}

fn draw(talk: &Held, what: &str) {
    let Some(field) = talk.field() else { return };
    let offered = found(talk, what);
    if offered.is_empty() {
        return close(talk);
    }
    let chosen = talk.state.borrow().mention.min(offered.len() - 1);
    let rows: String = offered
        .iter()
        .enumerate()
        .map(|(at, m)| {
            [
                "<li role=\"option\" id=\"talk-mention-",
                &at.to_string(),
                "\" data-act=\"mention\" data-handle=\"",
                &esc(&m.handle),
                "\" aria-selected=\"",
                if at == chosen { "true" } else { "false" },
                "\">",
                &m.face,
                "<bdi>",
                &esc(&m.name),
                "</bdi><span dir=\"ltr\">@",
                &esc(&m.handle),
                "</span></li>",
            ]
            .concat()
        })
        .collect();
    let holder = list(talk).or_else(|| {
        let holder = document().create_element("ul").ok()?;
        holder.set_class_name("talk-commands talk-mentions");
        let _ = holder.set_attribute("role", "listbox");
        let _ = holder.set_attribute("aria-label", &talk.word("members"));
        field.parent_element()?.insert_before(&holder, Some(&field)).ok()?;
        Some(holder)
    });
    let Some(holder) = holder else { return };
    holder.set_inner_html(&rows);
    set_attr(&field, "aria-activedescendant", Some(&["talk-mention-", &chosen.to_string()].concat()));
}

/// Puts `@handle ` where the `@` being typed stands.
pub(super) fn pick(talk: &Held, handle: &str) {
    let Some((before, after)) = halves(talk) else { return };
    let Some((at, _)) = mentions::trigger(&before) else { return };
    close(talk);
    let head = [&before[..at], "@", handle, " "].concat();
    let Some(field) = talk.field() else { return };
    compose::fill(talk, &[head.as_str(), &after].concat());
    let caret = head.encode_utf16().count() as u32;
    let _ = field.set_selection_range(caret, caret);
}

/// Whether the key was the list's.
pub(super) fn key(talk: &Held, event: &KeyboardEvent) -> bool {
    let Some(holder) = list(talk) else { return false };
    let rows: Vec<Element> = all(&holder, "li");
    if rows.is_empty() || event.is_composing() {
        return false;
    }
    let chosen = talk.state.borrow().mention.min(rows.len() - 1);
    match event.key().as_str() {
        "ArrowDown" | "ArrowUp" => {
            let step = if event.key() == "ArrowDown" { 1 } else { rows.len() - 1 };
            talk.state.borrow_mut().mention = (chosen + step) % rows.len();
            if let Some((before, _)) = halves(talk)
                && let Some((_, what)) = mentions::trigger(&before)
            {
                draw(talk, what);
            }
        }
        "Escape" => close(talk),
        "Enter" | "Tab" if !event.shift_key() => {
            pick(talk, &rows[chosen].get_attribute("data-handle").unwrap_or_default())
        }
        _ => return false,
    }
    event.prevent_default();
    true
}

pub(super) fn leave(talk: &Held) {
    let talk = talk.clone();
    spawn_local(async move {
        if !menus::agreed(talk.word("leave-title"), String::new(), talk.word("leave-do")).await {
            return;
        }
        let path = talk.path("/leave");
        dom::leaving(true);
        match api::act::<Value>("POST", &path).await {
            Ok(_) => crate::browser::go("/messages?tab=groups"),
            Err(error) => {
                dom::leaving(false);
                toast::error(error.message.unwrap_or_else(|| talk.word("leave-failed")));
            }
        }
    });
}

/// Who is in the group and what may be done with it, a part of its own.
pub(super) fn info(talk: &Held) {
    let id = talk.id();
    let held = talk.clone();
    // A new name or one member more: the whole page is drawn again.
    let changed: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(move || super::switch(&held, held.id(), false));
    spawn_local(async move {
        let _ = lazy::talk_group(id, changed).await;
    });
}

/// The message a mention's notification pointed at.
pub(super) fn arrive(talk: &Held) {
    let hash = window().location().hash().unwrap_or_default();
    if let Some(id) = hash.strip_prefix("#group-message-").filter(|id| talk.group() && !id.is_empty()) {
        rich::jump_or_say(talk, id.to_owned(), talk.word("older-mention"));
    }
}
