//! The studio's back rooms: a build deleted from the shelf or written in the script, and on /drafts a post sent,
//! changed or thrown away. Every press that asks the server marks what it was pressed in before it waits, so a second
//! press sends nothing.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, HtmlButtonElement, HtmlElement, HtmlFormElement, HtmlImageElement, HtmlInputElement,
    HtmlSelectElement, HtmlTemplateElement, HtmlTextAreaElement, KeyboardEvent,
};

use super::dom::{all, find, set_attr};
use super::{api, lazy, listen, page_locale};
use crate::calc::earnings::countdown;
use crate::islands::dialogs::Confirm;

pub fn attach() {
    let Some(body) = document().body() else { return };
    local_times(&body);
    if find::<Element>(&body, ".mb-shelf").is_some() {
        shelf(&body);
    }
    if let Some(board) = find::<Element>(&body, "[data-office]") {
        schedule(board);
    }
    if let Some(form) = find::<HtmlFormElement>(&body, "form.ss-script") {
        script(form);
    }
}

fn pressed(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn say(root: &Element, selector: &str, words: &str) {
    if let Some(at) = find::<Element>(root, selector) {
        at.set_text_content(Some(words));
    }
}

/// The server's own words, or the line the element keeps for when there are none.
fn words(error: api::ApiError, fallback: &str) -> String {
    error.message.filter(|said| !said.is_empty() && error.status != 0).unwrap_or_else(|| fallback.to_owned())
}

/// What is in a field: an input, a textarea or a select.
fn value(root: &Element, name: &str) -> String {
    let selector = ["[name=", name, "]"].concat();
    find::<Element>(root, &selector).map(|field| held(&field)).unwrap_or_default()
}

fn held(field: &Element) -> String {
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

/// Asks in the site's own dialog.
async fn agreed(question: Confirm) -> bool {
    match lazy::confirm(question).await {
        Ok(asked) => asked.await,
        Err(_) => false,
    }
}

// ─── When ───────────────────────────────────────────────────────────────

fn moment(at: &str) -> Option<js_sys::Date> {
    let date = js_sys::Date::new(&JsValue::from_str(at));
    (!date.get_time().is_nan()).then_some(date)
}

fn said(at: &js_sys::Date) -> String {
    let options = js_sys::Object::new();
    for (key, value) in [("month", "short"), ("day", "numeric"), ("hour", "numeric"), ("minute", "2-digit")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    at.to_locale_string(page_locale().code, &options).into()
}

/// `YYYY-MM-DDTHH:MM` where the reader is, as a `datetime-local` field holds it.
fn field_time(at: &js_sys::Date) -> String {
    let two = |n: u32| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    [
        at.get_full_year().to_string(),
        "-".to_owned(),
        two(at.get_month() + 1),
        "-".to_owned(),
        two(at.get_date()),
        "T".to_owned(),
        two(at.get_hours()),
        ":".to_owned(),
        two(at.get_minutes()),
    ]
    .concat()
}

/// The server writes days in UTC and does not know the reader's zone.
fn local_times(root: &Element) {
    for time in all::<Element>(root, "time[data-local]") {
        if let Some(at) = moment(&attr(&time, "datetime")) {
            time.set_text_content(Some(&said(&at)));
        }
    }
    for line in all::<Element>(root, "[data-opens]") {
        let Some(at) = moment(&attr(&line, "data-opens")) else { continue };
        let left = countdown((at.get_time() - js_sys::Date::now()) as i64);
        let words = attr(&line, "data-line").replace("{{date}}", &said(&at)).replace("{{countdown}}", &left);
        line.set_text_content(Some(&words));
    }
    for field in all::<HtmlInputElement>(root, "input[data-at]") {
        if let Some(at) = moment(&attr(&field, "data-at")) {
            let time = field_time(&at);
            field.set_default_value(&time);
            field.set_value(&time);
        }
    }
}

// ─── The shelf ──────────────────────────────────────────────────────────

fn shelf(body: &HtmlElement) {
    let root = body.clone();
    listen(body, "click", false, move |event| {
        let Some(button) = pressed(&event, ".mb-take [data-delete]") else { return };
        let Some(take) = button.closest(".mb-take").ok().flatten() else { return };
        if take.has_attribute("data-busy") {
            return;
        }
        let _ = take.set_attribute("data-busy", "");
        let question = Confirm {
            title: attr(&button, "data-delete"),
            confirm_label: Some(button.text_content().unwrap_or_default().trim().to_owned()),
            danger: true,
            ..Confirm::default()
        };
        let root: Element = root.clone().into();
        spawn_local(async move {
            if !agreed(question).await {
                let _ = take.remove_attribute("data-busy");
                return;
            }
            say(&root, "[data-said]", "");
            let path = ["/api/user-builds/", &attr(&take, "data-id")].concat();
            match api::act::<IgnoredAny>("DELETE", &path).await {
                Ok(_) => {
                    let next = take.next_element_sibling().or_else(|| take.previous_element_sibling());
                    take.remove();
                    match next.and_then(|next| find::<HtmlElement>(&next, "h2 a")) {
                        Some(link) => {
                            let _ = link.focus();
                        }
                        None => {
                            if let Some(none) = find::<HtmlElement>(&root, ".mb-none") {
                                none.set_hidden(false);
                            }
                        }
                    }
                }
                Err(error) => {
                    let _ = take.remove_attribute("data-busy");
                    let said = words(error, &button.text_content().unwrap_or_default());
                    say(&root, "[data-said]", &said);
                }
            }
        });
    });
}

// ─── The schedule ───────────────────────────────────────────────────────

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Patch {
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    /// Outer None: not changed. Inner None: a draft again.
    #[serde(skip_serializing_if = "Option::is_none")]
    scheduled_at: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    audience: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_warning: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_sensitive: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_alts: Option<Vec<String>>,
}

/// Only what was changed. None when nothing was.
fn changes(form: &Element) -> Option<Patch> {
    let mut patch = Patch::default();
    let mut any = false;
    if let Some(area) = find::<HtmlTextAreaElement>(form, "[name=content]")
        && area.value().trim() != area.default_value().unwrap_or_default().trim()
    {
        patch.content = Some(area.value());
        any = true;
    }
    if let Some(time) = find::<HtmlInputElement>(form, "[name=time]")
        && time.value() != time.default_value()
    {
        let typed = time.value();
        patch.scheduled_at = Some(moment(&typed).map(|at| at.to_iso_string().into()));
        any = true;
    }
    if let Some(select) = find::<Element>(form, "[name=audience]") {
        let was = find::<Element>(&select, "option[selected]").map(|o| attr(&o, "value")).unwrap_or_default();
        if held(&select) != was {
            patch.audience = Some(held(&select));
            any = true;
        }
    }
    if let Some(warning) = find::<HtmlInputElement>(form, "[name=warning]")
        && warning.value().trim() != warning.default_value().trim()
    {
        let typed = warning.value().trim().to_owned();
        if typed.is_empty() {
            // Clearing the reason clears the whole warning, as the post editor does.
            patch.is_sensitive = Some(false);
        }
        patch.content_warning = Some(Some(typed).filter(|t| !t.is_empty()));
        any = true;
    }
    let alts = all::<HtmlInputElement>(form, "[name=alt]");
    if alts.iter().any(|alt| alt.value().trim() != alt.default_value().trim()) {
        patch.image_alts = Some(alts.iter().map(|alt| alt.value().trim().to_owned()).collect());
        any = true;
    }
    any.then_some(patch)
}

/// The lists as the server has them now.
async fn redraw(board: &Element) {
    let Ok(html) = api::part(&attr(board, "data-office")).await else {
        let _ = window().location().reload();
        return;
    };
    if let Some(inside) = find::<Element>(board, ".sc-board") {
        inside.set_inner_html(&html);
        local_times(&inside);
    }
}

/// One request for one entry, then the lists again. A refusal is said where `said_at` is.
fn ask(board: Element, entry: Element, method: &'static str, path: String, body: Option<Patch>) {
    if entry.has_attribute("data-busy") {
        return;
    }
    let _ = entry.set_attribute("data-busy", "");
    say(&entry, "[data-said]", "");
    say(&board, "[data-board-said]", "");
    spawn_local(async move {
        let answer = match &body {
            Some(body) => api::send::<IgnoredAny>(method, &path, body).await,
            None => api::act::<IgnoredAny>(method, &path).await,
        };
        match answer {
            Ok(_) => redraw(&board).await,
            Err(error) => {
                let gone = matches!(error.status, 404 | 409);
                let said = words(error, "—");
                if gone {
                    // It left the list: say so beside the lists, and read them again.
                    redraw(&board).await;
                    say(&board, "[data-board-said]", &said);
                } else if find::<HtmlElement>(&entry, "form.de").is_some_and(|form| !form.hidden()) {
                    say(&entry, "[data-said]", &said);
                } else {
                    say(&board, "[data-board-said]", &said);
                }
                let _ = entry.remove_attribute("data-busy");
            }
        }
    });
}

fn shut(entry: &Element) {
    if let Some(form) = find::<HtmlFormElement>(entry, "form.de") {
        form.reset();
        form.set_hidden(true);
        say(&form, "[data-said]", "");
    }
    if let Some(edit) = find::<HtmlElement>(entry, "[data-edit]") {
        set_attr(&edit, "aria-expanded", Some("false"));
        let _ = edit.focus();
    }
}

fn schedule(board: Element) {
    let held_board = board.clone();
    listen(&board, "click", false, move |event| {
        let Some(entry) = pressed(&event, "li[data-id]") else { return };
        let path = ["/api/scheduled/", &attr(&entry, "data-id")].concat();
        let board = held_board.clone();
        if pressed(&event, "[data-publish]").is_some() {
            ask(board, entry, "POST", [&path, "/publish"].concat(), None);
        } else if pressed(&event, "[data-discard]").is_some() {
            ask(board, entry, "DELETE", path, None);
        } else if let Some(edit) = pressed(&event, "[data-edit]") {
            let Some(form) = find::<HtmlElement>(&entry, "form.de") else { return };
            if form.hidden() {
                form.set_hidden(false);
                set_attr(&edit, "aria-expanded", Some("true"));
                if let Some(text) = find::<HtmlElement>(&form, "textarea") {
                    let _ = text.focus();
                }
            } else {
                shut(&entry);
            }
        } else if pressed(&event, "[data-cancel]").is_some() {
            shut(&entry);
        } else if pressed(&event, "[data-unseal]").is_some()
            && let Some(cans) = entry.closest(".sc-cans").ok().flatten()
        {
            let question = Confirm {
                title: attr(&cans, "data-ask"),
                description: Some(attr(&cans, "data-ask-said")),
                confirm_label: Some(attr(&cans, "data-ask-yes")),
                danger: true,
                ..Confirm::default()
            };
            spawn_local(async move {
                if agreed(question).await {
                    ask(board, entry, "DELETE", path, None);
                }
            });
        }
    });
    let held_board = board.clone();
    listen(&board, "submit", false, move |event| {
        event.prevent_default();
        let (Some(form), Some(entry)) = (pressed(&event, "form.de"), pressed(&event, "li[data-id]")) else { return };
        let Some(patch) = changes(&form) else {
            shut(&entry);
            return;
        };
        if let Some(Some(at)) = &patch.scheduled_at
            && moment(at).is_some_and(|at| at.get_time() <= js_sys::Date::now())
        {
            say(&form, "[data-said]", &attr(&form, "data-past"));
            return;
        }
        let path = ["/api/scheduled/", &attr(&entry, "data-id")].concat();
        ask(held_board.clone(), entry, "PATCH", path, Some(patch));
    });
}

// ─── The script ─────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    title: String,
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    readme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repo_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    demo_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thumbnail_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thumbnail_alt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    category_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    game_id: Option<String>,
    technologies: Vec<String>,
    tags: Vec<String>,
    visibility: String,
    price: i64,
}

#[derive(Deserialize)]
struct Saved {
    slug: String,
}

#[derive(Serialize)]
struct Shot {
    url: String,
    width: u32,
    height: u32,
    description: String,
}

#[derive(Serialize)]
struct Shots {
    screenshots: Vec<Shot>,
}

fn build_of(form: &Element) -> Build {
    let edit = !attr(form, "data-build").is_empty();
    let filled = |name: &str| Some(value(form, name)).filter(|v| !v.is_empty());
    let thumbnail_url = filled("thumbnailUrl");
    Build {
        title: value(form, "title"),
        description: value(form, "description"),
        readme: filled("readme"),
        repo_url: filled("repoUrl"),
        demo_url: filled("demoUrl"),
        thumbnail_alt: if thumbnail_url.is_some() { Some(value(form, "thumbnailAlt")) } else { edit.then(String::new) },
        thumbnail_url,
        category_id: filled("categoryId"),
        game_id: filled("gameId").or_else(|| edit.then(String::new)),
        technologies: all::<HtmlInputElement>(form, "input[name=tech]:checked")
            .iter()
            .map(HtmlInputElement::value)
            .collect(),
        tags: all::<Element>(form, "[data-tags] li").iter().map(|li| attr(li, "data-tag")).collect(),
        visibility: find::<HtmlInputElement>(form, "input[name=visibility]:checked")
            .map(|i| i.value())
            .unwrap_or_default(),
        price: value(form, "price").parse::<i64>().unwrap_or(0).max(0),
    }
}

fn copy(form: &Element, blank: &str) -> Option<Element> {
    let template = find::<HtmlTemplateElement>(form, blank)?;
    template.content().first_element_child()?.clone_node_with_deep(true).ok()?.dyn_into().ok()
}

fn count_tags(form: &Element) {
    let count = all::<Element>(form, "[data-tags] li").len();
    if let Some(at) = find::<Element>(form, "[data-tag-count]") {
        at.set_text_content(Some(&attr(&at, "data-tag-count").replace("{{count}}", &count.to_string())));
    }
    if let Some(field) = find::<HtmlInputElement>(form, "[data-new-tag]") {
        field.set_disabled(count >= 10);
    }
}

fn add_tag(form: &Element) {
    let Some(field) = find::<HtmlInputElement>(form, "[data-new-tag]") else { return };
    let word = field.value().trim().to_lowercase();
    let taken = all::<Element>(form, "[data-tags] li");
    if word.chars().count() < 3 || taken.len() >= 10 || taken.iter().any(|li| attr(li, "data-tag") == word) {
        return;
    }
    let (Some(item), Some(list)) = (copy(form, "[data-blank-tag]"), find::<Element>(form, "[data-tags]")) else {
        return;
    };
    set_attr(&item, "data-tag", Some(&word));
    say(&item, "[data-word]", &word);
    let label = attr(&list, "data-remove").replace("{{name}}", &word);
    if let Some(remove) = find::<Element>(&item, "[data-untag]") {
        set_attr(&remove, "aria-label", Some(&label));
    }
    let _ = list.append_child(&item);
    field.set_value("");
    count_tags(form);
}

fn count_techs(form: &Element) {
    let full = all::<Element>(form, "input[name=tech]:checked").len() >= 20;
    for chip in all::<HtmlInputElement>(form, "input[name=tech]") {
        chip.set_disabled(full && !chip.checked());
    }
}

fn add_tech(form: &Element) {
    let Some(field) = find::<HtmlInputElement>(form, "[data-new-tech]") else { return };
    let name = field.value().trim().to_owned();
    if name.is_empty() {
        return;
    }
    let chips = all::<HtmlInputElement>(form, "input[name=tech]");
    if chips.iter().filter(|c| c.checked()).count() >= 20 {
        return;
    }
    match chips.iter().find(|c| c.value().eq_ignore_ascii_case(&name)) {
        Some(chip) => chip.set_checked(true),
        None => {
            let (Some(chip), Some(list)) = (copy(form, "[data-blank-tech]"), find::<Element>(form, "[data-techs]"))
            else {
                return;
            };
            if let Some(input) = find::<HtmlInputElement>(&chip, "input") {
                input.set_default_value(&name);
                input.set_checked(true);
            }
            say(&chip, "[data-word]", &name);
            let _ = list.append_child(&chip);
        }
    }
    field.set_value("");
    count_techs(form);
}

fn shots_of(form: &Element) -> Vec<Shot> {
    all::<Element>(form, ".ss-shots ol li")
        .iter()
        .map(|li| Shot {
            url: attr(li, "data-url"),
            width: attr(li, "data-width").parse().unwrap_or(1),
            height: attr(li, "data-height").parse().unwrap_or(1),
            description: value(li, "shot"),
        })
        .collect()
}

/// What the list reads as, to tell whether there is anything to save.
fn reading(form: &Element) -> String {
    shots_of(form).iter().map(|s| [&s.url, "\n", &s.description, "\n"].concat()).collect()
}

/// The numbers, the arrows and the Save press follow the list as it is.
fn count_shots(form: &Element, saved: &str) {
    let items = all::<Element>(form, ".ss-shots ol li");
    for (at, item) in items.iter().enumerate() {
        if let Some(label) = find::<Element>(item, "[data-position]") {
            let words = attr(&label, "data-position").replace("{{position}}", &(at + 1).to_string());
            label.set_text_content(Some(&words));
        }
        for (act, off) in [("up", at == 0), ("down", at + 1 == items.len())] {
            if let Some(button) = find::<HtmlButtonElement>(item, &["[data-shot-act=", act, "]"].concat()) {
                button.set_disabled(off);
            }
        }
    }
    if let Some(count) = find::<Element>(form, "[data-shot-count]") {
        let words =
            attr(&count, "data-shot-count").replace("{{shown}}", &items.len().to_string()).replace("{{max}}", "8");
        count.set_text_content(Some(&words));
    }
    if let Some(none) = find::<HtmlElement>(form, "[data-no-shots]") {
        none.set_hidden(!items.is_empty());
    }
    if let Some(file) = find::<HtmlInputElement>(form, "[data-upload=shot]") {
        file.set_disabled(items.len() >= 8);
    }
    if let Some(save) = find::<HtmlElement>(form, "[data-save-shots]") {
        save.set_hidden(reading(form) == saved);
    }
}

struct Stored {
    url: String,
    width: u32,
    height: u32,
}

/// The server keeps the picture and says where. Its refusal is returned as words.
async fn upload(build: &str, file: web_sys::File, fallback: String) -> Result<Stored, String> {
    let Ok(data) = web_sys::FormData::new() else { return Err(fallback) };
    let _ = data.append_with_blob("image", &file);
    let path = ["/api/user-builds/", build, "/images"].concat();
    let Ok(answer) = api::raw("POST", &path, Some(data.into()), &[], None).await else { return Err(fallback) };
    let size = |name: &str| answer.body[name].as_u64().unwrap_or(1) as u32;
    match answer.body["url"].as_str() {
        Some(url) if answer.ok() => Ok(Stored { url: url.to_owned(), width: size("width"), height: size("height") }),
        _ => Err(answer.body["error"].as_str().map_or(fallback, str::to_owned)),
    }
}

fn cover(form: &Element) {
    let url = value(form, "thumbnailUrl");
    if let Some(image) = find::<HtmlImageElement>(form, ".ss-cover") {
        if url.is_empty() {
            let _ = image.remove_attribute("src");
        } else {
            image.set_src(&url);
        }
        image.set_hidden(url.is_empty());
    }
}

fn picked(form: &Element, input: HtmlInputElement, saved: StoredValue<String>) {
    let Some(file) = input.files().and_then(|files| files.get(0)) else { return };
    let kind = attr(&input, "data-upload");
    input.set_value("");
    if form.has_attribute("data-uploading") {
        return;
    }
    let _ = form.set_attribute("data-uploading", "");
    say(form, "[data-said]", "");
    let form = form.clone();
    spawn_local(async move {
        let answer = upload(&attr(&form, "data-build"), file, attr(&form, "data-upload-failed")).await;
        let _ = form.remove_attribute("data-uploading");
        match answer {
            Err(said) => say(&form, "[data-said]", &said),
            Ok(stored) if kind == "cover" => {
                if let Some(field) = find::<HtmlInputElement>(&form, "[name=thumbnailUrl]") {
                    field.set_value(&stored.url);
                }
                cover(&form);
            }
            Ok(stored) => {
                let list = find::<Element>(&form, ".ss-shots ol");
                let (Some(item), Some(list)) = (copy(&form, "[data-blank-shot]"), list) else { return };
                set_attr(&item, "data-url", Some(&stored.url));
                set_attr(&item, "data-width", Some(&stored.width.to_string()));
                set_attr(&item, "data-height", Some(&stored.height.to_string()));
                if let Some(image) = find::<HtmlImageElement>(&item, "img") {
                    image.set_src(&stored.url);
                    image.set_width(stored.width);
                    image.set_height(stored.height);
                }
                let _ = list.append_child(&item);
                saved.with_value(|saved| count_shots(&form, saved));
                if let Some(text) = find::<HtmlElement>(&item, "textarea") {
                    let _ = text.focus();
                }
            }
        }
    });
}

fn save_shots(form: Element, saved: StoredValue<String>) {
    let Some(list) = find::<Element>(&form, ".ss-shots") else { return };
    if list.has_attribute("data-busy") {
        return;
    }
    let shots = shots_of(&form);
    let mut bare = None;
    for (item, shot) in all::<Element>(&list, "ol li").iter().zip(&shots) {
        let missing = shot.description.trim().is_empty();
        if let Some(line) = find::<HtmlElement>(item, "[data-missing]") {
            line.set_hidden(!missing);
        }
        if let Some(text) = find::<HtmlElement>(item, "textarea") {
            set_attr(&text, "aria-invalid", missing.then_some("true"));
            if missing && bare.is_none() {
                bare = Some(text);
            }
        }
    }
    let said = |of: &str| find::<Element>(&form, "[data-shots-said]").map(|at| attr(&at, of)).unwrap_or_default();
    if let Some(text) = bare {
        say(&form, "[data-shots-said]", &said("data-describe"));
        let _ = text.focus();
        return;
    }
    let done = said("data-saved");
    let sent = reading(&form);
    let _ = list.set_attribute("data-busy", "");
    say(&form, "[data-shots-said]", "");
    spawn_local(async move {
        let path = ["/api/user-builds/", &attr(&form, "data-build"), "/screenshots"].concat();
        let answer = api::send::<IgnoredAny>("PUT", &path, &Shots { screenshots: shots }).await;
        let _ = list.remove_attribute("data-busy");
        match answer {
            Ok(_) => {
                saved.set_value(sent);
                saved.with_value(|saved| count_shots(&form, saved));
                say(&form, "[data-shots-said]", &done);
            }
            Err(error) => say(&form, "[data-shots-said]", &words(error, "—")),
        }
    });
}

fn save(form: Element) {
    if form.has_attribute("data-busy") {
        return;
    }
    let _ = form.set_attribute("data-busy", "");
    say(&form, "[data-said]", "");
    let body = build_of(&form);
    spawn_local(async move {
        let id = attr(&form, "data-build");
        let answer = if id.is_empty() {
            api::send::<Saved>("POST", "/api/user-builds", &body).await
        } else {
            api::send::<Saved>("PATCH", &["/api/user-builds/", &id].concat(), &body).await
        };
        match answer {
            // The mark stays: the page is leaving, and a second press must not make a second build.
            Ok(saved) => {
                let _ = window().location().assign(&["/builds/", &saved.slug].concat());
            }
            Err(error) => {
                let _ = form.remove_attribute("data-busy");
                say(&form, "[data-said]", &words(error, &attr(&form, "data-failed")));
            }
        }
    });
}

fn script(form: HtmlFormElement) {
    let root: Element = form.clone().into();
    let saved = StoredValue::new(reading(&root));
    saved.with_value(|saved| count_shots(&root, saved));
    count_tags(&root);
    count_techs(&root);
    // Come back to with the back button, the page is still marked as saving.
    let held = root.clone();
    listen(&window(), "pageshow", false, move |_| {
        let _ = held.remove_attribute("data-busy");
    });
    let held = root.clone();
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        save(held.clone());
    });
    let held = root.clone();
    listen(&form, "keydown", false, move |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
        if key.key() != "Enter" || key.is_composing() {
            return;
        }
        if pressed(&event, "[data-new-tag]").is_some() {
            event.prevent_default();
            add_tag(&held);
        } else if pressed(&event, "[data-new-tech]").is_some() {
            event.prevent_default();
            add_tech(&held);
        }
    });
    let held = root.clone();
    listen(&form, "input", false, move |event| {
        if pressed(&event, "[name=thumbnailUrl]").is_some() {
            cover(&held);
        }
        if pressed(&event, "[name=shot]").is_some() {
            saved.with_value(|saved| count_shots(&held, saved));
        }
    });
    let held = root.clone();
    listen(&form, "change", false, move |event| {
        if pressed(&event, "[name=tech]").is_some() {
            count_techs(&held);
        }
        if let Some(input) = pressed(&event, "[data-upload]").and_then(|i| i.dyn_into::<HtmlInputElement>().ok()) {
            picked(&held, input, saved);
        }
    });
    let held = root.clone();
    listen(&form, "click", false, move |event| {
        if pressed(&event, "[data-add-tag]").is_some() {
            add_tag(&held);
        } else if pressed(&event, "[data-add-tech]").is_some() {
            add_tech(&held);
        } else if let Some(remove) = pressed(&event, "[data-untag]") {
            if let Some(item) = remove.closest("li").ok().flatten() {
                item.remove();
                count_tags(&held);
                if let Some(field) = find::<HtmlElement>(&held, "[data-new-tag]") {
                    let _ = field.focus();
                }
            }
        } else if pressed(&event, "[data-save-shots]").is_some() {
            save_shots(held.clone(), saved);
        } else if let Some(button) = pressed(&event, "[data-shot-act]") {
            let Some(item) = button.closest("li").ok().flatten() else { return };
            match attr(&button, "data-shot-act").as_str() {
                "up" => {
                    if let Some(before) = item.previous_element_sibling() {
                        let _ = before.before_with_node_1(&item);
                    }
                }
                "down" => {
                    if let Some(after) = item.next_element_sibling() {
                        let _ = after.after_with_node_1(&item);
                    }
                }
                _ => {
                    let Some(list) = button.closest(".ss-shots").ok().flatten() else { return };
                    let question = Confirm {
                        title: attr(&list, "data-ask"),
                        description: Some(attr(&list, "data-ask-said")),
                        confirm_label: Some(attr(&list, "data-ask-yes")),
                        danger: true,
                        ..Confirm::default()
                    };
                    let held = held.clone();
                    spawn_local(async move {
                        if agreed(question).await {
                            item.remove();
                            saved.with_value(|saved| count_shots(&held, saved));
                        }
                    });
                    return;
                }
            }
            if let Some(again) = button.dyn_ref::<HtmlElement>() {
                let _ = again.focus();
            }
            saved.with_value(|saved| count_shots(&held, saved));
        }
    });
}
