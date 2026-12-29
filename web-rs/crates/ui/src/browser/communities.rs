//! The communities directory in the browser (`CommunitiesColumn.tsx`, `RequestToJoin`): its search, the dialog that
//! starts a community, and asking to join a private one. The server draws every list, a search's too.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlTemplateElement};

use super::dom::{find, focus, set_attr};
use super::{api, listen};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;

/// How long a search waits for more typing.
const PAUSE: Duration = Duration::from_millis(250);

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-communities]") else { return };
    // Which search is the latest, so that a slower, older one is dropped.
    let latest = Rc::new(Cell::new(0));
    let (page, search_no) = (root.clone(), latest.clone());
    listen(&root, "input", false, move |_| search(&page, &search_no));
    let page = root.clone();
    listen(&root, "click", false, move |event| click(&page, &latest, &event));
}

fn say(root: &Element, name: &str) -> String {
    root.get_attribute(name).unwrap_or_default()
}

fn search(root: &Element, latest: &Rc<Cell<u32>>) {
    let Some(field) = find::<HtmlInputElement>(root, "input[type=search]") else { return };
    let query = field.value();
    if let Some(clear) = find::<Element>(root, "[data-slot=search-field] button") {
        set_attr(&clear, "hidden", query.is_empty().then_some(""));
    }
    let mine = latest.get() + 1;
    latest.set(mine);
    let (root, latest) = (root.clone(), latest.clone());
    set_timeout(
        move || {
            if latest.get() != mine {
                return;
            }
            leptos::task::spawn_local(async move {
                // A failed search keeps the list that is shown.
                let Some(list) = results(query.trim()).await else { return };
                if latest.get() == mine
                    && let Some(there) = find::<Element>(&root, RESULTS)
                {
                    there.set_outer_html(&list);
                }
            });
        },
        PAUSE,
    );
}

/// The list, or the words in its place.
const RESULTS: &str = "[data-search-row] + *";

/// The list as the server draws it for `query`.
async fn results(query: &str) -> Option<String> {
    let path = window().location().pathname().ok()?;
    let query = String::from(js_sys::encode_uri_component(query));
    let page = super::dom::served(&[&path, "?q=", &query].concat()).await?;
    Some(page.query_selector(RESULTS).ok()??.outer_html())
}

fn click(root: &Element, latest: &Rc<Cell<u32>>, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if target.closest("[data-slot=search-field] button").ok().flatten().is_some() {
        if let Some(field) = find::<HtmlInputElement>(root, "input[type=search]") {
            field.set_value("");
            let _ = field.focus();
            search(root, latest);
        }
        return;
    }
    let Some(button) = target.closest("[data-act]").ok().flatten() else { return };
    let card = button.closest("[data-join]").ok().flatten();
    match (button.get_attribute("data-act").as_deref(), card) {
        (Some("create"), _) => create(root),
        (Some("join"), _) => join(root, button),
        (Some("ask"), Some(card)) => ask(root, card),
        (Some("withdraw"), Some(card)) => withdraw(root, card, button),
        _ => {}
    }
}

/// Opens the dialog whose body is the template `name`.
fn open(root: &Element, name: &str, look: Look) -> Option<Dialog> {
    let template = find::<HtmlTemplateElement>(root, name)?;
    Dialog::open(look, &template.inner_html(), || {})
}

fn field(dialog: &Dialog, selector: &str) -> String {
    let found = find::<Element>(dialog.content(), selector);
    let value = found.and_then(|element| js_sys::Reflect::get(&element, &"value".into()).ok());
    value.and_then(|value| value.as_string()).unwrap_or_default().trim().to_owned()
}

/// Both of the dialog's buttons wait while the answer is on its way.
fn busy(dialog: &Dialog, act: &str, on: bool) {
    let selector = ["[data-act=", act, "]"].concat();
    if let Some(button) = find::<Element>(dialog.content(), &selector) {
        set_attr(&button, "disabled", on.then_some(""));
    }
}

#[derive(Deserialize)]
struct Made {
    slug: String,
}

fn create(root: &Element) {
    let look = Look { described: false, ..Look::new(dialog::SM_MD) };
    let Some(dialog) = open(root, "template[data-create]", look) else { return };
    busy(&dialog, "send", true);
    let own = dialog.clone();
    dialog.on("input", move |_, _| busy(&own, "send", field(&own, "[name=name]").chars().count() < 2));
    let own = dialog.clone();
    let root = root.clone();
    dialog.on("click", move |_, event| {
        if super::dom::act(&event).as_deref() != Some("send") {
            return;
        }
        let name = field(&own, "[name=name]");
        let text = field(&own, "[name=description]");
        let icon = field(&own, "[name=icon]");
        let mut body = json!({ "name": name });
        for (key, value) in [("description", text), ("icon", icon)] {
            if !value.is_empty() {
                body[key] = value.into();
            }
        }
        busy(&own, "send", true);
        busy(&own, "dismiss", true);
        let label = find::<Element>(own.content(), "[data-act=send] [data-slot=button-label]");
        let was = label.as_ref().and_then(|label| label.text_content());
        if let Some(label) = &label {
            label.set_text_content(Some(&say(&root, "data-say-creating")));
        }
        let (own, root) = (own.clone(), root.clone());
        leptos::task::spawn_local(async move {
            match api::send::<Made>("POST", "/api/communities", &body).await {
                Ok(made) => {
                    toast::success(say(&root, "data-say-created"));
                    own.close();
                    let here = window().location().pathname().unwrap_or_default();
                    // Keeps the address's language.
                    let to = here.replace("/communities", &["/c/", &made.slug].concat());
                    super::stay::go(&to);
                }
                Err(error) => {
                    toast::error(error.message.unwrap_or_else(|| say(&root, "data-say-uncreated")));
                    busy(&own, "send", false);
                    busy(&own, "dismiss", false);
                    if let Some(label) = label {
                        label.set_text_content(was.as_deref());
                    }
                }
            }
        });
    });
}

fn request_path(card: &Element) -> String {
    ["/api/communities/", &card.get_attribute("data-join").unwrap_or_default(), "/join-request"].concat()
}

fn pending(card: &Element, on: bool) {
    for (selector, shown) in [("[data-pending]", on), ("[data-ask]", !on)] {
        if let Some(part) = find::<Element>(card, selector) {
            set_attr(&part, "hidden", (!shown).then_some(""));
        }
    }
}

fn ask(root: &Element, card: Element) {
    let Some(dialog) = open(root, "template[data-request]", Look::new(dialog::SM_MD)) else { return };
    let own = dialog.clone();
    let root = root.clone();
    dialog.on("click", move |_, event| {
        if super::dom::act(&event).as_deref() != Some("send") {
            return;
        }
        let message = field(&own, "textarea");
        let body = if message.is_empty() { json!({}) } else { json!({ "message": message }) };
        busy(&own, "send", true);
        busy(&own, "dismiss", true);
        let (own, root, card) = (own.clone(), root.clone(), card.clone());
        leptos::task::spawn_local(async move {
            let sent = api::send::<IgnoredAny>("POST", &request_path(&card), &body).await;
            own.close();
            match sent {
                Ok(_) => {
                    // A refusal before this one no longer counts.
                    if let Some(note) = find::<Element>(&card, "[data-ask] > span") {
                        note.remove();
                    }
                    pending(&card, true);
                    // The button that opened the dialog is gone: the one in its place takes the focus.
                    if let Some(button) = find::<HtmlElement>(&card, "[data-act=withdraw]") {
                        focus(&button);
                    }
                    toast::success(say(&root, "data-say-sent"));
                }
                Err(error) if error.status == 429 => {
                    toast::error(say(&root, "data-say-cooldown"));
                }
                Err(error) => {
                    toast::error(error.message.unwrap_or_else(|| say(&root, "data-say-failed")));
                }
            }
        });
    });
}

fn withdraw(root: &Element, card: Element, button: Element) {
    set_attr(&button, "disabled", Some(""));
    let root = root.clone();
    leptos::task::spawn_local(async move {
        match api::act::<IgnoredAny>("DELETE", &request_path(&card)).await {
            Ok(_) => pending(&card, false),
            Err(_) => {
                toast::error(say(&root, "data-say-kept"));
            }
        }
        set_attr(&button, "disabled", None);
    });
}

/// Joins from the wall. A community with something to agree to first refuses with a 400: its own page asks for that.
fn join(root: &Element, button: Element) {
    let Some(slug) = button.get_attribute("data-slug") else { return };
    set_attr(&button, "disabled", Some(""));
    let root = root.clone();
    leptos::task::spawn_local(async move {
        let path = ["/api/communities/", &slug, "/join"].concat();
        match api::send::<Joined>("POST", &path, &json!({})).await {
            Ok(Joined { joined: true }) => stitch(&button),
            // The call toggles: a stale wall offered Join to a member, who must not be left out of it.
            Ok(_) => match api::send::<Joined>("POST", &path, &json!({})).await {
                Ok(Joined { joined: true }) => stitch(&button),
                _ => refused(&root, &button, None),
            },
            Err(error) if error.status == 400 => {
                let here = window().location().pathname().unwrap_or_default();
                super::stay::go(&here.replace("/communities", &["/c/", &slug].concat()));
            }
            Err(error) => refused(&root, &button, error.message),
        }
    });
}

#[derive(Deserialize)]
struct Joined {
    joined: bool,
}

fn refused(root: &Element, button: &Element, message: Option<String>) {
    set_attr(button, "disabled", None);
    toast::error(message.unwrap_or_else(|| say(root, "data-say-unjoined")));
}

/// The patch is now the reader's: its edge is stitched and its count is one more.
fn stitch(button: &Element) {
    let Some(patch) = button.closest("li").ok().flatten() else { return };
    set_attr(&patch, "data-joined", Some(""));
    for (selector, shown) in [("[data-tag]", true), ("[data-count-after]", true), ("[data-count]", false)] {
        if let Some(part) = find::<Element>(&patch, selector) {
            set_attr(&part, "hidden", (!shown).then_some(""));
        }
    }
    // The button that was pressed goes away: the name takes its focus.
    if let Some(name) = find::<HtmlElement>(&patch, ".cm-name a") {
        focus(&name);
    }
    button.remove();
}
