//! The dialogs of a conversation, a part of their own: forwarding, its options, a new poll or checklist, the saved
//! replies, a message waiting to be sent and the descriptions of one already sent.

mod alts;
mod forward;
mod make;
mod options;
mod replies;
mod scheduled;
mod thread;

use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Element, Event};

use crate::browser::api::ApiError;
use crate::browser::dom::{self, esc};
use crate::browser::lazy::{Chat, Sheet};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, PRIMARY, html};

/// What the page behind does again once something here changed it.
type Done = Rc<dyn Fn()>;

pub fn open(sheet: Sheet, chat: Chat, done: Done) {
    match sheet {
        Sheet::Forward { message, many } => forward::open(chat, message, many),
        Sheet::Options => options::open(chat, done),
        Sheet::Poll => make::poll(chat, done),
        Sheet::Checklist => make::checklist(chat, done),
        Sheet::Replies(from) => replies::open(from),
        Sheet::Scheduled { id, content, at } => scheduled::open(id, content, at, done),
        Sheet::Alts { message, pictures } => alts::open(chat.id, message, pictures, done),
        Sheet::Thread { message } => thread::open(chat, message, done),
    }
}

/// A dialog under a heading, and a sentence of what it is where one is needed.
fn sheet(title: &str, about: &str, body: &str) -> Option<Dialog> {
    let look = Look { described: !about.is_empty(), ..Look::new(dialog::SM_MD) };
    let about = if about.is_empty() {
        String::new()
    } else {
        ["<p data-dialog-description class=\"text-sm text-site-text-muted\">", &esc(about), "</p>"].concat()
    };
    let head = [
        "<div class=\"",
        dialog::HEADER,
        "\"><h2 data-dialog-title class=\"t-heading\">",
        &esc(title),
        "</h2>",
        &about,
        "</div>",
    ]
    .concat();
    Dialog::open(look, &[&head, "<div class=\"talk-sheet\">", body, "</div>"].concat(), || {})
}

fn button(primary: bool, act: &str, label: &str) -> String {
    let (variant, class) = if primary { ("primary", PRIMARY) } else { ("default", DEFAULT) };
    let button = html(variant, "default", class, act, &esc(label));
    // Enter in a field presses the form's first button that sends: the primary one, never "Cancel".
    if primary { button } else { button.replacen("<button ", "<button type=\"button\" ", 1) }
}

/// The act of a press, and what was pressed.
fn pressed(event: &Event) -> Option<(String, Element)> {
    let at = event.target()?.dyn_into::<Element>().ok()?.closest("[data-act]").ok()??;
    Some((at.get_attribute("data-act")?, at))
}

fn value(within: &Element, selector: &str) -> String {
    let Some(at) = dom::find::<Element>(within, selector) else { return String::new() };
    if let Some(input) = at.dyn_ref::<web_sys::HtmlInputElement>() {
        input.value()
    } else if let Some(area) = at.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        area.value()
    } else if let Some(select) = at.dyn_ref::<web_sys::HtmlSelectElement>() {
        select.value()
    } else {
        String::new()
    }
}

/// The server's own words for a refusal, or `otherwise`.
fn failed(error: ApiError, otherwise: &str) {
    toast::error(error.message.unwrap_or_else(|| otherwise.into()));
}

/// A date as `datetime-local` takes it, on the reader's clock.
fn local_input(at: &str) -> String {
    let at = js_sys::Date::new(&at.into());
    let two = |n: u32| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    [
        &at.get_full_year().to_string(),
        "-",
        &two(at.get_month() + 1),
        "-",
        &two(at.get_date()),
        "T",
        &two(at.get_hours()),
        ":",
        &two(at.get_minutes()),
    ]
    .concat()
}
