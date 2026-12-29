//! The sheet a shaken phone opens: the feedback form (`components/access/FeedbackSheet.tsx`,
//! `components/feedback/FeedbackForm.tsx`). It sends only what stays ticked.

use leptos::prelude::*;
use serde_json::{Map, Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, PointerEvent};

use super::dom::{self, esc};
use super::{api, localized};
use crate::calc::compose::trim;
use crate::calc::upkeep::edition;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{Dialog, Look};
use crate::islands::toast;
use crate::ui::button;

const SHEET: &str = "surface-overlay fixed z-50 flex flex-col text-site-text bottom-2 left-1/2 \
    max-h-[calc(100dvh-1rem)] w-[calc(100dvw-1rem)] -translate-x-1/2 rounded-site px-4 \
    pb-[max(1rem,env(safe-area-inset-bottom))] pt-2 md:inset-x-auto md:bottom-auto md:left-1/2 md:top-1/2 md:h-auto \
    md:w-full md:max-w-lg md:-translate-x-1/2 md:-translate-y-1/2 md:rounded-site md:p-6";
const FIELD: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted";
const LABEL: &str = "text-sm font-medium leading-snug tracking-[-0.01em] text-site-text";
fn word(key: &str, english: &'static str) -> &'static str {
    use_t("feedback-inbox").s(key, english)
}

/// Each call names its key, which is how the build finds the words to send (`build.rs`).
fn items() -> [(&'static str, &'static str); 6] {
    [
        ("path", word("context-path", "Page")),
        ("viewport", word("context-viewport", "Screen size")),
        ("edition", word("context-edition", "Day or Night")),
        ("locale", word("context-locale", "Language")),
        ("build", word("context-build", "Site version")),
        ("errors", word("context-errors", "Recent errors")),
    ]
}

/// What could be sent, as it stands now.
fn context() -> Map<String, Value> {
    let root = document().document_element();
    let class = root.as_ref().map(Element::class_name).unwrap_or_default();
    let lang = root.and_then(|r| r.get_attribute("lang")).filter(|l| !l.is_empty()).unwrap_or_else(|| "en".to_owned());
    let size = |v: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
        v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0).round()
    };
    let (width, height) = (size(window().inner_width()), size(window().inner_height()));
    let path: String = window().location().pathname().unwrap_or_default().chars().take(200).collect();
    let screen = [width.to_string(), height.to_string()].join("x");
    let all = json!({
        "path": path,
        "viewport": screen,
        "edition": edition(&class),
        "locale": lang,
        "build": "current",
        "errors": super::report::recent(),
    });
    match all {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn select(id: &str, options: &[(&str, &str)]) -> String {
    let mut html = [
        r#"<span class="relative block" data-slot="select-control"><select data-slot="select" id="feedback-"#,
        id,
        r#"" class="h-10 py-2 pe-9 cursor-pointer appearance-none "#,
        FIELD,
        "\">",
    ]
    .concat();
    for (value, words) in options {
        html.extend([r#"<option value=""#, value, "\">", &esc(words), "</option>"]);
    }
    html.push_str("</select>");
    html.push_str(&markup(Icon::ChevronDown, "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2"));
    html.push_str("</span>");
    html
}

fn field(id: &str, label: &str, control: &str, extra: &str) -> String {
    [
        r#"<div class="space-y-1.5""#,
        extra,
        r#"><label data-slot="label" class=""#,
        LABEL,
        r#"" for="feedback-"#,
        id,
        "\">",
        &esc(label),
        "</label>",
        control,
        "</div>",
    ]
    .concat()
}

fn form() -> String {
    let categories = [
        ("bug", word("category-bug", "Bug")),
        ("accessibility", word("category-accessibility", "Accessibility")),
        ("feature", word("category-feature", "Idea")),
        ("general", word("category-general", "General")),
        ("other", word("category-other", "Other")),
    ];
    let tech = [
        ("", word("tech-none", "Not sure or none")),
        ("screen_reader", word("tech-screen-reader", "Screen reader")),
        ("magnifier", word("tech-magnifier", "Magnifier")),
        ("voice_control", word("tech-voice-control", "Voice control")),
        ("keyboard", word("tech-keyboard", "Keyboard only")),
        ("switch", word("tech-switch", "Switch device")),
        ("other", word("tech-other", "Something else")),
    ];
    let now = context();
    let place = esc(now.get("path").and_then(Value::as_str).unwrap_or_default());
    let mut ticks = String::new();
    for (item, words) in items() {
        let value = match item {
            "errors" => match now.get("errors").and_then(Value::as_array).filter(|a| !a.is_empty()) {
                Some(said) => said.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" / "),
                None => word("context-errors-none", "None in this tab").to_owned(),
            },
            "build" => word("context-build-value", "The version you are using").to_owned(),
            _ => now.get(item).and_then(Value::as_str).unwrap_or_default().to_owned(),
        };
        ticks.extend([
            r#"<div class="flex items-start gap-3 py-1.5 pointer-coarse:py-2.5"><input type="checkbox" data-slot="checkbox" checked value=""#,
            item,
            r#"" id="feedback-ctx-"#,
            item,
            r#"" aria-describedby="feedback-ctx-"#,
            item,
            r#"-value" class="size-4 cursor-pointer pointer-coarse:size-5 rounded-site-sm mt-0.5 shrink-0"><span class="min-w-0"><label for="feedback-ctx-"#,
            item,
            r#"" class="t-body block">"#,
            &esc(words),
            r#"</label><span id="feedback-ctx-"#,
            item,
            r#"-value" class="t-meta block break-words">"#,
            &esc(&value),
            "</span></span></div>",
        ]);
    }
    let textarea = [
        r#"<textarea data-slot="textarea" dir="auto" id="feedback-message" rows="5" maxlength="2000" placeholder=""#,
        &esc(word("message-placeholder", "At least 10 characters")),
        r#"" class="min-h-28 py-2.5 leading-relaxed "#,
        FIELD,
        "\"></textarea>",
    ]
    .concat();
    let input = [
        r#"<input data-slot="input" id="feedback-where" maxlength="200" class="h-10 "#,
        FIELD,
        r#"" value=""#,
        &place,
        "\">",
    ]
    .concat();
    [
        r#"<form class="space-y-4">"#,
        &field("category", word("field-category", "Category"), &select("category", &categories), ""),
        &field(
            "tech",
            word("field-tech", "What were you using?"),
            &select("tech", &tech),
            " data-for=\"accessibility\" hidden",
        ),
        &field("where", word("field-where", "Where"), &input, " data-for=\"accessibility\" hidden"),
        &field("message", word("field-message", "What happened?"), &textarea, ""),
        r#"<p class="t-meta" data-for="feature" hidden>"#,
        &esc(word("feature-hint", "Ideas are also voted on at the")),
        r#" <a href=""#,
        &esc(&localized("/roadmap")),
        r#"" class="underline">"#,
        &esc(word("feature-link", "roadmap")),
        r#"</a>.</p><fieldset class="space-y-1 border-t border-site-border pt-3"><legend class="t-label pr-2">"#,
        &esc(word("context-legend", "Sent with your feedback")),
        r#"</legend><p class="t-meta pb-1">"#,
        &esc(word("context-hint", "Untick anything you do not want to send.")),
        "</p>",
        &ticks,
        r#"</fieldset><button type="submit" data-slot="button" data-variant="primary" disabled class=""#,
        button::PRIMARY,
        r#" w-full">"#,
        &esc(word("send", "Send feedback")),
        "</button></form>",
    ]
    .concat()
}

fn value(content: &Element, id: &str) -> String {
    let Some(element) = dom::find::<Element>(content, &["#feedback-", id].concat()) else { return String::new() };
    if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        element.dyn_ref::<HtmlInputElement>().map(HtmlInputElement::value).unwrap_or_default()
    }
}

fn body(content: &Element) -> Value {
    let category = value(content, "category");
    let mut picked = context();
    picked.retain(|key, v| {
        let ticked =
            dom::find::<HtmlInputElement>(content, &["#feedback-ctx-", key].concat()).is_some_and(|b| b.checked());
        ticked && v.as_array().is_none_or(|said| !said.is_empty())
    });
    let mut body = json!({ "category": category, "message": value(content, "message") });
    if category == "accessibility" {
        let tech = value(content, "tech");
        if !tech.is_empty() {
            body["assistiveTech"] = tech.into();
        }
        let place = trim(&value(content, "where")).to_owned();
        if !place.is_empty() {
            picked.insert("where".to_owned(), place.into());
        }
    }
    if !picked.is_empty() {
        body["context"] = picked.into();
    }
    body
}

/// Send waits for ten characters and for the last send to end.
fn ready(content: &Element) {
    let short = trim(&value(content, "message")).encode_utf16().count() < 10;
    if let Some(send) = dom::find::<Element>(content, "button[type=submit]") {
        let busy = send.has_attribute("data-busy");
        dom::set_attr(&send, "disabled", (short || busy).then_some(""));
    }
}

/// A pull of more than 80px down on the handle closes the sheet.
fn handle(dialog: &Dialog) {
    let from = std::rc::Rc::new(std::cell::Cell::new(None::<i32>));
    let start = from.clone();
    dialog.on("pointerdown", move |_, event| {
        let pointer: &PointerEvent = event.unchecked_ref();
        let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if on.has_attribute("data-gesture") {
            start.set(Some(pointer.client_y()));
            let _ = on.set_pointer_capture(pointer.pointer_id());
        }
    });
    let (moving, sheet) = (from.clone(), dialog.content().clone());
    dialog.on("pointermove", move |_, event| {
        let Some(start) = moving.get() else { return };
        let by = (event.unchecked_ref::<PointerEvent>().client_y() - start).max(0).to_string();
        let _ = sheet.set_attribute(
            "style",
            &["pointer-events: auto; transition: none; transform: translateY(", &by, "px)"].concat(),
        );
    });
    let (sheet, held) = (dialog.content().clone(), dialog.clone());
    dialog.on("pointerup", move |_, event| {
        let Some(start) = from.take() else { return };
        if event.unchecked_ref::<PointerEvent>().client_y() - start > 80 {
            held.dismiss();
        } else {
            let _ = sheet.set_attribute("style", "pointer-events: auto;");
        }
    });
}

pub fn open() {
    if document().query_selector("[data-part=feedback]").ok().flatten().is_some() {
        return;
    }
    let access = use_t("f-access");
    let html = [
        r#"<div data-gesture="" aria-hidden="true" class="mx-auto mb-2 h-1.5 w-10 shrink-0 cursor-grab touch-none rounded-full bg-site-text md:hidden"></div><div data-part="feedback" class="min-h-0 flex-1 overflow-y-auto"><div class="flex flex-col gap-1 pb-3 pe-11 text-start"><h2 data-dialog-title class="t-heading">"#,
        &esc(access.s("fb-title", "Report a problem")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(access.s("fb-desc", "You shook your phone. Tell us what went wrong or what you wish worked.")),
        r#"</p></div><div class="max-h-[70dvh] overflow-y-auto px-1 pb-2">"#,
        &form(),
        r#"</div></div><button type="button" data-act="dismiss" class="absolute right-3 top-2 md:top-3 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle hover:text-site-text">"#,
        &markup(Icon::X, "h-4 w-4"),
        r#"<span class="sr-only">"#,
        &esc(use_t("c-ui").s("close", "Close")),
        "</span></button>",
    ]
    .concat();
    let look = Look { bare: true, ..Look::new(SHEET) };
    let Some(dialog) = Dialog::open(look, &html, || {}) else { return };
    handle(&dialog);
    dialog.on("input", |content, _| ready(content));
    dialog.on("change", |content, _| {
        let category = value(content, "category");
        for part in dom::all::<Element>(content, "[data-for]") {
            let shown = part.get_attribute("data-for").as_deref() == Some(category.as_str());
            dom::set_attr(&part, "hidden", (!shown).then_some(""));
        }
    });
    let held = dialog.clone();
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(send) = dom::find::<Element>(content, "button[type=submit]") else { return };
        if send.has_attribute("disabled") {
            return;
        }
        let said = body(content);
        let _ = send.set_attribute("data-busy", "");
        ready(content);
        let (content, held) = (content.clone(), held.clone());
        leptos::task::spawn_local(async move {
            match api::send::<Value>("POST", "/api/feedback", &said).await {
                Ok(_) => {
                    toast::success(word("sent", "Thanks, feedback sent."));
                    held.close();
                }
                Err(error) => {
                    let said = if error.status == 401 {
                        word("sign-in", "Sign in to send feedback.").to_owned()
                    } else {
                        error.message.unwrap_or_else(|| word("failed", "Could not send feedback.").to_owned())
                    };
                    toast::error(said);
                    let _ = send.remove_attribute("data-busy");
                    ready(&content);
                }
            }
        });
    });
}
