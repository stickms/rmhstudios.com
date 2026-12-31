//! The composing table of /admin/email in the browser (`EmailComposer.tsx`): who it reaches is counted and the letter
//! rendered as it is written, then tested and sent. The words are on the page (`[data-mail-words]`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, FormData, HtmlIFrameElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, esc, find, set_attr};
use super::{api, lazy, listen, visible};
use crate::address::{href, segment};
use crate::calc::compose::trim;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

const MAX_IMAGES: usize = 4;
/// The model takes its time (`AI_TIMEOUT_MS`).
const AI_MS: u32 = 60_000;

#[derive(Default)]
struct Draft {
    images: Vec<String>,
    design: Option<Value>,
    /// What the design was made from.
    made_from: String,
    chosen: Vec<Value>,
    found: Vec<Value>,
    preview: Option<Value>,
    /// The highlighted range of the message, in UTF-16 units, kept while a chip has the focus.
    selection: Option<(u32, u32)>,
    count_turn: u32,
    render_turn: u32,
    search_turn: u32,
}

struct Desk {
    root: Element,
    draft: RefCell<Draft>,
}

type Shared = Rc<Desk>;

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-desk]") else { return };
    if find::<Element>(&page, "[data-mail-desk]").is_none() {
        return;
    }
    let desk: Shared = Rc::new(Desk { root: page.clone(), draft: RefCell::default() });
    {
        let desk = desk.clone();
        listen(&page, "input", false, move |event| input(&desk, &event));
    }
    {
        let desk = desk.clone();
        listen(&page, "change", false, move |event| change(&desk, &event));
    }
    {
        let desk = desk.clone();
        listen(&page, "click", false, move |event| click(&desk, &event));
    }
    for name in ["select", "keyup", "mouseup"] {
        let desk = desk.clone();
        listen(&page, name, false, move |event| selected(&desk, &event));
    }
    recount(&desk);
    poll(desk);
}

impl Desk {
    fn el(&self, selector: &str) -> Option<Element> {
        find::<Element>(&self.root, selector)
    }

    fn word(&self, name: &str) -> String {
        self.el("[data-mail-words]").and_then(|w| w.get_attribute(&["data-", name].concat())).unwrap_or_default()
    }

    fn held(&self, selector: &str) -> String {
        let Some(field) = self.el(selector) else { return String::new() };
        value(&field)
    }

    fn set_text(&self, selector: &str, words: &str) {
        if let Some(at) = self.el(selector) {
            at.set_text_content(Some(words));
        }
    }

    fn show(&self, selector: &str, yes: bool) {
        for at in all::<Element>(&self.root, selector) {
            set_attr(&at, "hidden", (!yes).then_some(""));
        }
    }

    fn radio(&self, name: &str) -> String {
        self.held(&["[name=", name, "]:checked"].concat())
    }

    fn subject(&self) -> String {
        trim(&self.held("[data-mail=subject]")).to_owned()
    }

    fn body(&self) -> String {
        trim(&self.held("[data-mail=body]")).to_owned()
    }

    fn ready(&self) -> bool {
        !self.subject().is_empty() && !self.body().is_empty()
    }

    fn category(&self) -> String {
        self.radio("category")
    }

    /// Past the frequency cap: never for a required notice, which has none.
    fn past_cap(&self) -> bool {
        self.category() != "service" && find::<HtmlInputElement>(&self.root, "[data-cap]").is_some_and(|c| c.checked())
    }

    fn filters(&self) -> Value {
        let mut out = Map::new();
        for field in all::<Element>(&self.root, "[data-filter]") {
            let name = field.get_attribute("data-filter").unwrap_or_default();
            if let Some(tick) = field.dyn_ref::<HtmlInputElement>().filter(|i| i.type_() == "checkbox") {
                if tick.checked() {
                    out.insert(name, true.into());
                }
                continue;
            }
            let typed = value(&field);
            let typed = trim(&typed);
            if typed.is_empty() {
                continue;
            }
            let value: Value = match name.as_str() {
                "emailDomain" => typed.trim_start_matches('@').to_lowercase().into(),
                "activeWithinDays" | "inactiveForDays" | "minFollowers" | "minPosts" => match typed.parse::<u32>() {
                    Ok(n) if n > 0 => n.into(),
                    _ => continue,
                },
                "emailVerified" => (typed == "yes").into(),
                _ => typed.into(),
            };
            out.insert(name, value);
        }
        Value::Object(out)
    }

    /// None when nobody has been chosen by hand.
    fn audience(&self) -> Option<Value> {
        match self.radio("mode").as_str() {
            "filter" => Some(json!({ "mode": "filter", "filters": self.filters() })),
            "manual" => {
                let ids: Vec<Value> = self.draft.borrow().chosen.iter().map(|u| u["id"].clone()).collect();
                (!ids.is_empty()).then(|| json!({ "mode": "manual", "userIds": ids }))
            }
            _ => Some(json!({ "mode": "all" })),
        }
    }

    fn source(&self) -> String {
        [self.subject(), self.body(), self.draft.borrow().images.join(" ")].join("\0")
    }

    fn message(&self) -> Map<String, Value> {
        let draft = self.draft.borrow();
        let mut out = Map::new();
        out.insert("subject".into(), self.subject().into());
        out.insert("body".into(), self.body().into());
        out.insert("category".into(), self.category().into());
        out.insert("imageUrls".into(), draft.images.clone().into());
        out.insert("design".into(), draft.design.clone().unwrap_or(Value::Null));
        out
    }
}

fn value(field: &Element) -> String {
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

fn set_value(desk: &Desk, selector: &str, words: &str) {
    let Some(field) = desk.el(selector) else { return };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.set_value(words);
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.set_value(words);
    }
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn near(of: &Element, selector: &str) -> Option<Element> {
    of.closest(selector).ok().flatten()
}

/// Something changed: the count and the letter follow after a pause.
fn recount(desk: &Shared) {
    buttons(desk);
    count(desk);
    render(desk);
}

fn buttons(desk: &Desk) {
    let ready = desk.ready();
    let (design, stale) = {
        let draft = desk.draft.borrow();
        (draft.design.is_some(), !draft.made_from.is_empty())
    };
    let model = desk.radio("model");
    if let Some(run) = desk.el("[data-design-run]") {
        set_attr(&run, "disabled", (!ready || model.is_empty() || run.has_attribute("data-busy")).then_some(""));
    }
    if let Some(test) = desk.el("[data-test]") {
        set_attr(&test, "disabled", (!ready).then_some(""));
    }
    for chip in all::<Element>(&desk.root, "[data-rewrite]") {
        set_attr(&chip, "disabled", (desk.body().chars().count() < 3).then_some(""));
    }
    desk.show("[data-design-plain]", design);
    desk.show("[data-design-said]", design);
    if design && stale {
        let now = desk.source();
        let old = desk.draft.borrow().made_from != now;
        if let Some(said) = desk.el("[data-design-said]") {
            let key = if old { "data-stale" } else { "data-active" };
            said.set_text_content(said.get_attribute(key).as_deref());
            set_attr(&said, "data-old", old.then_some(""));
        }
    }
    sendable(desk);
}

fn sendable(desk: &Desk) {
    let eligible = desk.draft.borrow().preview.as_ref().and_then(|p| p["eligible"].as_u64()).unwrap_or(0);
    let can = desk.ready() && desk.audience().is_some() && eligible > 0;
    if let Some(send) = desk.el("[data-send-mail]") {
        set_attr(&send, "disabled", (!can || send.has_attribute("data-busy")).then_some(""));
        let danger = desk.category() == "service";
        send.set_class_name(if danger { "dk-btn dk-btn--danger" } else { "dk-btn dk-btn--primary" });
    }
}

fn count(desk: &Shared) {
    let turn = {
        let mut draft = desk.draft.borrow_mut();
        draft.count_turn += 1;
        draft.preview = None;
        draft.count_turn
    };
    sendable(desk);
    let desk = desk.clone();
    let Some(audience) = desk.audience() else {
        desk.set_text("[data-count]", &desk.word("none"));
        desk.show("[data-override]", false);
        if let Some(sample) = desk.el("[data-sample]") {
            sample.set_inner_html("");
        }
        return;
    };
    set_timeout(
        move || {
            if desk.draft.borrow().count_turn != turn {
                return;
            }
            desk.set_text("[data-count]", &desk.word("counting"));
            let mut body = Map::new();
            body.insert("audience".into(), audience);
            body.insert("category".into(), desk.category().into());
            if desk.past_cap() {
                body.insert("ignoreFrequencyCap".into(), true.into());
            }
            if desk.ready() {
                let mut message = desk.message();
                message.remove("category");
                body.extend(message);
            }
            let desk = desk.clone();
            spawn_local(async move {
                let answer = api::send::<Value>("POST", "/api/admin/email/preview", &body).await;
                if desk.draft.borrow().count_turn != turn {
                    return;
                }
                match answer {
                    Ok(preview) => counted(&desk, preview),
                    Err(error) => desk.set_text("[data-count]", error.message.as_deref().unwrap_or_default()),
                }
            });
        },
        Duration::from_millis(600),
    );
}

fn counted(desk: &Desk, preview: Value) {
    let n = |key: &str| preview[key].as_u64().unwrap_or(0);
    let say = |name: &str, count: u64| desk.word(name).replace("{{count}}", &count.to_string());
    let eligible = n("eligible");
    let mut said = say(if eligible == 1 { "count-one" } else { "count" }, eligible);
    for (key, name) in [("optedOut", "opted-out"), ("duplicates", "duplicates"), ("throttled", "throttled")] {
        if n(key) > 0 {
            said.push(' ');
            said.push_str(&say(name, n(key)));
        }
    }
    if desk.past_cap() {
        said.push(' ');
        said.push_str(&desk.word("includes"));
    }
    desk.set_text("[data-count]", &said);
    let capped = find::<HtmlInputElement>(&desk.root, "[data-cap]").is_some_and(|c| c.checked());
    desk.show("[data-override]", desk.category() != "service" && (n("throttled") > 0 || capped));
    if let Some(sample) = desk.el("[data-sample]") {
        let rows: String = preview["sample"].as_array().into_iter().flatten().map(|u| person(u, "")).collect();
        sample.set_inner_html(&rows);
    }
    desk.draft.borrow_mut().preview = Some(preview);
    sendable(desk);
}

/// A person's row: who, their address, and what is beside them.
fn person(u: &Value, beside: &str) -> String {
    let handle = u["handle"].as_str().filter(|h| !h.is_empty()).map(|h| format!("@{h}"));
    let email = u["email"].as_str();
    let name =
        u["name"].as_str().filter(|n| !n.is_empty()).map(str::to_owned).or(handle).or_else(|| email.map(str::to_owned));
    [
        "<li><div class=\"dk-rows__what\"><p dir=\"auto\">",
        &esc(&name.unwrap_or_default()),
        "</p><p class=\"dk-note\">",
        &esc(email.unwrap_or("-")),
        "</p></div>",
        beside,
        "</li>",
    ]
    .concat()
}

fn render(desk: &Shared) {
    let turn = {
        let mut draft = desk.draft.borrow_mut();
        draft.render_turn += 1;
        draft.render_turn
    };
    let empty = desk.subject().is_empty() && desk.body().is_empty();
    if empty {
        desk.show("[data-frame]", false);
        desk.show("[data-rendered-none]", true);
        desk.set_text("[data-rendered-subject]", "");
        return;
    }
    let desk = desk.clone();
    set_timeout(
        move || {
            if desk.draft.borrow().render_turn != turn {
                return;
            }
            let body = desk.message();
            let desk = desk.clone();
            spawn_local(async move {
                let Ok(letter) = api::send::<Value>("POST", "/api/admin/email/render", &body).await else { return };
                if desk.draft.borrow().render_turn != turn {
                    return;
                }
                if let Some(frame) = find::<HtmlIFrameElement>(&desk.root, "[data-frame]") {
                    frame.set_srcdoc(letter["html"].as_str().unwrap_or_default());
                }
                desk.show("[data-frame]", true);
                desk.show("[data-rendered-none]", false);
                if let Some(at) = desk.el("[data-rendered-subject]") {
                    let said = at.get_attribute("data-said").unwrap_or_default();
                    at.set_text_content(Some(
                        &said.replace("{{subject}}", letter["subject"].as_str().unwrap_or_default()),
                    ));
                }
            });
        },
        Duration::from_millis(500),
    );
}

fn selected(desk: &Desk, event: &Event) {
    let Some(area) = event.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) else { return };
    if area.get_attribute("data-mail").as_deref() != Some("body") {
        return;
    }
    let range = area.selection_start().ok().flatten().zip(area.selection_end().ok().flatten()).filter(|(a, b)| b > a);
    desk.draft.borrow_mut().selection = range;
    if let Some(note) = desk.el("[data-rewrite-note]") {
        if note.get_attribute("data-hint").is_none() {
            let hint = note.text_content().unwrap_or_default();
            set_attr(&note, "data-hint", Some(&hint));
        }
        let key = if range.is_some() { "data-selection" } else { "data-hint" };
        note.set_text_content(note.get_attribute(key).as_deref());
    }
}

fn input(desk: &Shared, event: &Event) {
    let Some(field) = target(event) else { return };
    if field.has_attribute("data-people") {
        search(desk);
    } else if field.has_attribute("data-mail") {
        if field.get_attribute("data-mail").as_deref() == Some("body") {
            desk.draft.borrow_mut().selection = None;
        }
        recount(desk);
    } else if field.has_attribute("data-filter") {
        count(desk);
    }
}

fn change(desk: &Shared, event: &Event) {
    let Some(field) = target(event) else { return };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        if input.has_attribute("data-mail-files") {
            if let Some(files) = input.files().filter(|f| f.length() > 0) {
                let Ok(form) = FormData::new() else { return };
                let room = MAX_IMAGES.saturating_sub(desk.draft.borrow().images.len()) as u32;
                for at in 0..files.length().min(room) {
                    if let Some(file) = files.get(at) {
                        let _ = form.append_with_blob_and_filename("images", &file, &file.name());
                    }
                }
                input.set_value("");
                if room > 0 {
                    upload(desk, form);
                }
            }
            return;
        }
        match input.name().as_str() {
            "mode" => {
                let mode = desk.radio("mode");
                for part in all::<Element>(&desk.root, "[data-mode]") {
                    set_attr(
                        &part,
                        "hidden",
                        (part.get_attribute("data-mode").as_deref() != Some(&mode)).then_some(""),
                    );
                }
                count(desk);
            }
            "category" => {
                let category = desk.category();
                for part in all::<Element>(&desk.root, "[data-category-help]") {
                    set_attr(
                        &part,
                        "hidden",
                        (part.get_attribute("data-category-help").as_deref() != Some(&category)).then_some(""),
                    );
                }
                recount(desk);
            }
            "model" => {
                desk.show("[data-model-hint]", desk.radio("model") == "deepseek-reasoning");
                buttons(desk);
            }
            "width" => {
                if let Some(frame) = desk.el("[data-frame]") {
                    set_attr(&frame, "data-phone", (desk.radio("width") == "phone").then_some(""));
                }
            }
            _ if input.has_attribute("data-cap") || input.has_attribute("data-filter") => count(desk),
            _ => {}
        }
    } else if field.has_attribute("data-filter") {
        count(desk);
    }
}

fn click(desk: &Shared, event: &Event) {
    let Some(at) = target(event) else { return };
    let hit = |selector: &str| near(&at, selector).filter(|b| !b.has_attribute("disabled"));
    if let Some(button) = hit("[data-ai]") {
        generate(desk, &button);
    } else if let Some(button) = hit("[data-rewrite]") {
        rewrite(desk, &button);
    } else if let Some(button) = hit("[data-ai-image]") {
        picture(desk, &button);
    } else if let Some(button) = hit("[data-picture]") {
        let url = button.get_attribute("data-picture").unwrap_or_default();
        desk.draft.borrow_mut().images.retain(|u| *u != url);
        pictures(desk);
    } else if let Some(button) = hit("[data-design-run]") {
        design(desk, &button);
    } else if hit("[data-design-plain]").is_some() {
        {
            let mut draft = desk.draft.borrow_mut();
            draft.design = None;
            draft.made_from.clear();
        }
        recount(desk);
    } else if hit("[data-filter-clear]").is_some() {
        for field in all::<Element>(&desk.root, "[data-filter]") {
            if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
                input.set_value("");
                input.set_checked(false);
            } else if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
                select.set_value("");
            }
        }
        count(desk);
    } else if let Some(button) = hit("[data-add-person]") {
        let id = button.get_attribute("data-add-person").unwrap_or_default();
        let found = desk.draft.borrow().found.iter().find(|u| u["id"] == id.as_str()).cloned();
        if let Some(user) = found {
            desk.draft.borrow_mut().chosen.push(user);
            people(desk);
            count(desk);
        }
    } else if let Some(button) = hit("[data-drop-person]") {
        let id = button.get_attribute("data-drop-person").unwrap_or_default();
        desk.draft.borrow_mut().chosen.retain(|u| u["id"] != id.as_str());
        people(desk);
        count(desk);
    } else if let Some(button) = hit("[data-test]") {
        test(desk, &button);
    } else if let Some(button) = hit("[data-send-mail]") {
        send(desk, &button);
    } else if let Some(button) = hit("[data-resume]") {
        resume(desk, &button);
    }
}

fn said(error: api::ApiError, fallback: String) -> String {
    error.message.filter(|m| !m.is_empty() && error.status != 0).unwrap_or(fallback)
}

/// A model writes the subject or the message.
fn generate(desk: &Shared, button: &Element) {
    let mode = button.get_attribute("data-ai").unwrap_or_default();
    let body = json!({ "mode": mode, "subject": desk.subject(), "body": desk.body(), "category": desk.category() });
    set_attr(button, "disabled", Some(""));
    let (desk, button) = (desk.clone(), button.clone());
    spawn_local(async move {
        match api::post_within::<Value>("/api/rmharks/ai-generate", &body, AI_MS).await {
            Ok(answer) => {
                if let Some(words) = answer["content"].as_str().filter(|w| !w.trim().is_empty()) {
                    let field = if mode == "email-subject" { "[data-mail=subject]" } else { "[data-mail=body]" };
                    set_value(&desk, field, words);
                    recount(&desk);
                }
            }
            Err(error) => {
                toast::error(said(error, desk.word("generate-failed")));
            }
        }
        set_attr(&button, "disabled", None);
    });
}

/// The highlighted passage while there is one, otherwise the whole message.
fn rewrite(desk: &Shared, button: &Element) {
    let action = button.get_attribute("data-rewrite").unwrap_or_default();
    let whole: Vec<u16> = desk.held("[data-mail=body]").encode_utf16().collect();
    let range = desk.draft.borrow().selection.filter(|(a, b)| {
        (*b as usize) <= whole.len() && !String::from_utf16_lossy(&whole[*a as usize..*b as usize]).trim().is_empty()
    });
    let text = match range {
        Some((a, b)) => String::from_utf16_lossy(&whole[a as usize..b as usize]),
        None => String::from_utf16_lossy(&whole),
    };
    let mut body = json!({ "text": text, "action": action });
    if !desk.subject().is_empty() {
        body["subject"] = desk.subject().into();
    }
    for chip in all::<Element>(&desk.root, "[data-rewrite]") {
        set_attr(&chip, "disabled", Some(""));
    }
    let desk = desk.clone();
    spawn_local(async move {
        match api::post_within::<Value>("/api/admin/email/ai/rewrite", &body, AI_MS).await {
            Ok(answer) => {
                let next = answer["text"].as_str().unwrap_or_default();
                if next.is_empty() {
                    toast::error(desk.word("rewrite-failed"));
                } else if let Some((a, b)) = range {
                    let head = String::from_utf16_lossy(&whole[..a as usize]);
                    let tail = String::from_utf16_lossy(&whole[b as usize..]);
                    set_value(&desk, "[data-mail=body]", &[&head, next, &tail].concat());
                    let end = a + next.encode_utf16().count() as u32;
                    if let Some(area) = find::<HtmlTextAreaElement>(&desk.root, "[data-mail=body]") {
                        let _ = area.focus();
                        let _ = area.set_selection_range(a, end);
                    }
                    desk.draft.borrow_mut().selection = Some((a, end));
                } else {
                    set_value(&desk, "[data-mail=body]", next);
                }
                recount(&desk);
            }
            Err(error) => {
                toast::error(said(error, desk.word("rewrite-failed")));
                buttons(&desk);
            }
        }
    });
}

fn pictures(desk: &Shared) {
    let images = desk.draft.borrow().images.clone();
    let remove = esc(&desk.word("picture-remove"));
    if let Some(list) = desk.el("[data-pictures]") {
        let html: String = images
            .iter()
            .map(|url| {
                let url = esc(url);
                [
                    "<li><img src=\"",
                    &url,
                    "\" alt=\"\"><button type=\"button\" class=\"dk-btn\" data-picture=\"",
                    &url,
                    "\" aria-label=\"",
                    &remove,
                    "\" title=\"",
                    &remove,
                    "\">✕</button></li>",
                ]
                .concat()
            })
            .collect();
        list.set_inner_html(&html);
    }
    let count = desk
        .word("picture-said")
        .replace("{{n}}", &images.len().to_string())
        .replace("{{max}}", &MAX_IMAGES.to_string());
    desk.set_text("[data-picture-count]", &count);
    let full = images.len() >= MAX_IMAGES;
    for selector in ["[data-mail-files]", "[data-ai-image]"] {
        if let Some(control) = desk.el(selector) {
            set_attr(&control, "disabled", full.then_some(""));
        }
    }
    recount(desk);
}

fn upload(desk: &Shared, form: FormData) {
    let desk = desk.clone();
    spawn_local(async move {
        match api::raw("POST", "/api/rmharks/image", Some(form.into()), &[], None).await {
            Ok(answer) if answer.ok() => {
                {
                    let mut draft = desk.draft.borrow_mut();
                    let urls = answer.body["urls"].as_array().into_iter().flatten().filter_map(Value::as_str);
                    draft.images.extend(urls.map(str::to_owned));
                    draft.images.truncate(MAX_IMAGES);
                }
                pictures(&desk);
            }
            Ok(answer) => {
                toast::error(answer.body["error"].as_str().map_or_else(|| desk.word("upload-failed"), str::to_owned));
            }
            Err(_) => {
                toast::error(desk.word("upload-failed"));
            }
        }
    });
}

fn picture(desk: &Shared, button: &Element) {
    let draft: String = trim(&[desk.subject(), desk.body()].join("\n\n")).chars().take(1000).collect();
    if draft.is_empty() {
        return;
    }
    set_attr(button, "disabled", Some(""));
    let (desk, button) = (desk.clone(), button.clone());
    spawn_local(async move {
        match api::post_within::<Value>("/api/admin/email/ai/image", &json!({ "body": draft }), AI_MS * 2).await {
            Ok(answer) => {
                set_attr(&button, "disabled", None);
                if let Some(url) = answer["url"].as_str() {
                    let mut draft = desk.draft.borrow_mut();
                    draft.images.push(url.to_owned());
                    draft.images.truncate(MAX_IMAGES);
                }
                pictures(&desk);
            }
            Err(error) => {
                toast::error(said(error, desk.word("generate-failed")));
                set_attr(&button, "disabled", None);
            }
        }
    });
}

fn design(desk: &Shared, button: &Element) {
    let model = desk.radio("model");
    let mut body = json!({
        "subject": desk.subject(),
        "body": desk.body(),
        "category": desk.category(),
        "imageCount": desk.draft.borrow().images.len(),
        "model": model,
    });
    let direction = desk.held("[data-direction]");
    if !trim(&direction).is_empty() {
        body["direction"] = trim(&direction).into();
    }
    let from = desk.source();
    // The reasoning model thinks first: the longer wait.
    let wait = AI_MS * if model == "deepseek-reasoning" { 3 } else { 2 };
    set_attr(button, "data-busy", Some(""));
    set_attr(button, "disabled", Some(""));
    let (desk, button) = (desk.clone(), button.clone());
    spawn_local(async move {
        match api::post_within::<Value>("/api/admin/email/ai/design", &body, wait).await {
            Ok(answer) => {
                {
                    let mut draft = desk.draft.borrow_mut();
                    draft.design = Some(answer["design"].clone());
                    draft.made_from = from;
                }
                if let Some(again) = button.get_attribute("data-again") {
                    button.set_text_content(Some(&again));
                }
            }
            Err(error) => {
                toast::error(said(error, desk.word("design-failed")));
            }
        }
        set_attr(&button, "data-busy", None);
        recount(&desk);
    });
}

fn search(desk: &Shared) {
    let q = trim(&desk.held("[data-people]")).to_owned();
    let turn = {
        let mut draft = desk.draft.borrow_mut();
        draft.search_turn += 1;
        draft.search_turn
    };
    if q.is_empty() {
        desk.draft.borrow_mut().found.clear();
        people(desk);
        return;
    }
    let desk = desk.clone();
    set_timeout(
        move || {
            if desk.draft.borrow().search_turn != turn {
                return;
            }
            let desk = desk.clone();
            let path = href("/api/admin/email/users", &[("q", Some(&q))]);
            spawn_local(async move {
                let Ok(answer) = api::get::<Value>(&path).await else { return };
                if desk.draft.borrow().search_turn != turn {
                    return;
                }
                desk.draft.borrow_mut().found = answer["users"].as_array().cloned().unwrap_or_default();
                people(&desk);
            });
        },
        Duration::from_millis(250),
    );
}

fn people(desk: &Desk) {
    let draft = desk.draft.borrow();
    if let Some(list) = desk.el("[data-results]") {
        let add = list.get_attribute("data-add").unwrap_or_default();
        let added = list.get_attribute("data-added").unwrap_or_default();
        let html: String = draft
            .found
            .iter()
            .map(|u| {
                let have = draft.chosen.iter().any(|c| c["id"] == u["id"]);
                let off = have || u["email"].as_str().is_none();
                let button = [
                    "<button type=\"button\" class=\"dk-btn\" data-add-person=\"",
                    &esc(u["id"].as_str().unwrap_or_default()),
                    if off { "\" disabled>" } else { "\">" },
                    &esc(if have { &added } else { &add }),
                    "</button>",
                ]
                .concat();
                person(u, &button)
            })
            .collect();
        list.set_inner_html(&html);
    }
    if let Some(list) = desk.el("[data-chosen]") {
        let remove = esc(&list.get_attribute("data-remove").unwrap_or_default());
        let html: String = draft
            .chosen
            .iter()
            .map(|u| {
                let button = [
                    "<button type=\"button\" class=\"dk-btn dk-btn--quiet\" data-drop-person=\"",
                    &esc(u["id"].as_str().unwrap_or_default()),
                    "\" aria-label=\"",
                    &remove,
                    "\" title=\"",
                    &remove,
                    "\">✕</button>",
                ]
                .concat();
                person(u, &button)
            })
            .collect();
        list.set_inner_html(&html);
    }
    if let Some(at) = desk.el("[data-chosen-count]") {
        let said = at.get_attribute("data-said").unwrap_or_default();
        at.set_text_content(Some(&said.replace("{{count}}", &draft.chosen.len().to_string())));
    }
}

fn test(desk: &Shared, button: &Element) {
    let body = desk.message();
    set_attr(button, "disabled", Some(""));
    let (desk, button) = (desk.clone(), button.clone());
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/admin/email/test", &body).await {
            Ok(answer) => match answer["to"].as_str().filter(|_| answer["ok"] == true) {
                Some(to) => {
                    toast::success(desk.word("test-sent").replace("{{to}}", to));
                }
                None => {
                    toast::error(desk.word("test-failed"));
                }
            },
            Err(error) => {
                toast::error(said(error, desk.word("test-failed")));
            }
        }
        set_attr(&button, "disabled", None);
    });
}

fn send(desk: &Shared, button: &Element) {
    let eligible = desk.draft.borrow().preview.as_ref().and_then(|p| p["eligible"].as_u64()).unwrap_or(0);
    let Some(audience) = desk.audience().filter(|_| desk.ready() && eligible > 0) else { return };
    let service = desk.category() == "service";
    let past = desk.past_cap();
    let question = Confirm {
        title: desk
            .word(if eligible == 1 { "confirm-title-one" } else { "confirm-title" })
            .replace("{{count}}", &eligible.to_string()),
        description: Some(desk.word(if service {
            "confirm-service"
        } else if past {
            "confirm-override"
        } else {
            "confirm"
        })),
        confirm_label: Some(desk.word("send")),
        danger: service,
        ..Confirm::default()
    };
    let mut body = desk.message();
    body.insert("audience".into(), audience);
    if past {
        body.insert("ignoreFrequencyCap".into(), true.into());
    }
    let (desk, button) = (desk.clone(), button.clone());
    spawn_local(async move {
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        set_attr(&button, "data-busy", Some(""));
        set_attr(&button, "disabled", Some(""));
        match api::send::<Value>("POST", "/api/admin/email/campaigns", &body).await {
            Ok(answer) => {
                if answer["duplicate"] == true {
                    toast::info(desk.word("already"));
                } else {
                    let total = answer["total"].as_u64().unwrap_or(0);
                    let key = if total == 1 { "queued-one" } else { "queued" };
                    toast::success(desk.word(key).replace("{{count}}", &total.to_string()));
                }
                clear(&desk);
                set_attr(&button, "data-busy", None);
                history(&desk).await;
            }
            Err(error) => {
                toast::error(said(error, desk.word("send-failed")));
                set_attr(&button, "data-busy", None);
                sendable(&desk);
            }
        }
    });
}

fn clear(desk: &Shared) {
    set_value(desk, "[data-mail=subject]", "");
    set_value(desk, "[data-mail=body]", "");
    {
        let mut draft = desk.draft.borrow_mut();
        draft.images.clear();
        draft.design = None;
        draft.made_from.clear();
        draft.selection = None;
        draft.chosen.clear();
    }
    if let Some(cap) = find::<HtmlInputElement>(&desk.root, "[data-cap]") {
        cap.set_checked(false);
    }
    people(desk);
    pictures(desk);
}

/// The sent emails as the server has them now; the composer above stays.
async fn history(desk: &Desk) {
    let path = window().location().pathname().unwrap_or_default();
    let Some(fresh) = super::dom::served(&path).await else { return };
    let Ok(Some(new)) = fresh.query_selector("[data-history]") else { return };
    if let Some(old) = desk.el("[data-history]") {
        old.set_inner_html(&new.inner_html());
        super::admin::local_times_in(&old);
    }
}

fn resume(desk: &Shared, button: &Element) {
    let id = button.get_attribute("data-resume").unwrap_or_default();
    let done = button.get_attribute("data-done").unwrap_or_default();
    let failed = button.get_attribute("data-failed").unwrap_or_default();
    set_attr(button, "disabled", Some(""));
    let (desk, button) = (desk.clone(), button.clone());
    spawn_local(async move {
        let path = ["/api/admin/email/campaigns/", &segment(&id), "/resume"].concat();
        match api::act::<Value>("POST", &path).await {
            Ok(_) => {
                toast::success(done);
                history(&desk).await;
            }
            Err(error) => {
                toast::error(said(error, failed));
                set_attr(&button, "disabled", None);
            }
        }
    });
}

/// While something is being sent, its progress is asked for every four seconds, for as long as the page is here.
fn poll(desk: Shared) {
    let _ = set_interval_with_handle(
        move || {
            if desk.root.is_connected() && visible() && desk.el("[data-history] [data-sending]").is_some() {
                let desk = desk.clone();
                spawn_local(async move { history(&desk).await });
            }
        },
        Duration::from_secs(4),
    );
}
