//! /emoji-packs and /rmhbox-packs: a pack installed, made, filled, checked line by line, removed or reported.

use std::cell::Cell;

use js_sys::JsString;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

use super::dom::{act, all, esc, find, set_attr};
use super::post::prompt_sign_in;
use super::{api, document, fetch, lazy, listen, member};
use crate::address::segment;
use crate::calc::packs::{Game, LineError, Parsed, Why, parse};
use crate::i18n::use_t;
use crate::islands::toast;

pub fn attach() {
    let Some(body) = document().body() else { return };
    for root in all::<Element>(&body, "[data-packs=emoji]") {
        emoji(root);
    }
    for root in all::<Element>(&body, "[data-packs=box]") {
        boxes(root);
    }
}

fn closest(target: Option<web_sys::EventTarget>, selector: &str) -> Option<Element> {
    target?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn value(within: &Element, selector: &str) -> String {
    let Some(control) = find::<Element>(within, selector) else { return String::new() };
    js_sys::Reflect::get(&control, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

fn disable(button: &Element, yes: bool) {
    set_attr(button, "disabled", yes.then_some(""));
}

async fn again(root: &Element) {
    let Some(part) = root.get_attribute("data-part") else { return };
    if let Ok(html) = api::part(&part).await {
        root.set_inner_html(&html);
    }
}

// ---- emoji and sticker packs ----------------------------------------------

fn emoji(root: Element) {
    // What was typed before this part arrived counts.
    nameable(&root);
    let held = root.clone();
    listen(&root, "input", false, move |_| nameable(&held));
    let held = root.clone();
    listen(&root, "submit", true, move |event| {
        event.prevent_default();
        make(held.clone());
    });
    listen(&root, "click", false, move |event| {
        let Some(button) = closest(event.target(), "[data-act=install]") else { return };
        install(button);
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(input) = closest(event.target(), "input[type=file]") else { return };
        add_item(held.clone(), input.unchecked_into());
    });
}

/// The create button is on once there is a name.
fn nameable(root: &Element) {
    let Some(form) = find::<Element>(root, "form[data-new]") else { return };
    let Some(send) = find::<Element>(&form, "button[type=submit]") else { return };
    disable(&send, value(&form, "input[name=name]").trim().is_empty() || form.has_attribute("data-busy"));
}

fn make(root: Element) {
    let Some(form) = find::<Element>(&root, "form[data-new]") else { return };
    let name = value(&form, "input[name=name]").trim().to_owned();
    if name.is_empty() || form.has_attribute("data-busy") {
        return;
    }
    if member().is_none() {
        return prompt_sign_in(use_t("feed").s("pack-create-failed", "Could not create that pack."));
    }
    set_attr(&form, "data-busy", Some(""));
    if let Some(send) = find::<Element>(&form, "button[type=submit]") {
        disable(&send, true);
    }
    spawn_local(async move {
        let t = use_t("feed");
        let body = json!({ "name": name, "kind": "emoji", "visibility": "public" });
        match api::send::<Value>("POST", "/api/emoji-packs", &body).await {
            Ok(_) => {
                again(&root).await;
                toast::success(t.s("pack-created-2", "Pack created. Add some items"));
            }
            Err(refused) => {
                // 402 is the membership refusal.
                if refused.status == 402 {
                    if let Some(upsell) = find::<Element>(&root, ".pk-upsell") {
                        set_attr(&upsell, "hidden", None);
                    }
                    toast::error(t.s("pack-needs-membership", "Building packs needs a membership."));
                } else {
                    toast::error(t.s("pack-create-failed", "Could not create that pack."));
                }
                set_attr(&form, "data-busy", None);
                if let Some(send) = find::<Element>(&form, "button[type=submit]") {
                    disable(&send, false);
                }
            }
        }
    });
}

fn install(button: Element) {
    let t = use_t("feed");
    if button.has_attribute("disabled") {
        return;
    }
    if member().is_none() {
        return prompt_sign_in(t.s("pack-toggle-failed", "Could not update that pack."));
    }
    let Some(tile) = button.closest("[data-slug]").ok().flatten() else { return };
    let slug = tile.get_attribute("data-slug").unwrap_or_default();
    let on = button.get_attribute("aria-pressed").as_deref() == Some("true");
    disable(&button, true);
    spawn_local(async move {
        let path = ["/api/emoji-packs/", &segment(&slug), "/subscribe"].concat();
        match api::act::<Value>(if on { "DELETE" } else { "POST" }, &path).await {
            Ok(_) => {
                let now = !on;
                set_attr(&button, "aria-pressed", Some(if now { "true" } else { "false" }));
                set_attr(&button, "data-variant", Some(if now { "default" } else { "primary" }));
                let class = if now { crate::ui::button::DEFAULT } else { crate::ui::button::PRIMARY };
                button.set_class_name(class);
                let said = if now { t.s("pack-installed", "Installed") } else { t.s("pack-install", "Install") };
                let mark = if now { crate::icons::markup(crate::icons::Icon::Check, "") } else { String::new() };
                button.set_inner_html(&[&mark, "<span>", &esc(said), "</span>"].concat());
                toast::success(if now {
                    t.s("pack-added", "Pack installed")
                } else {
                    t.s("pack-removed", "Pack removed")
                });
            }
            Err(_) => {
                toast::error(t.s("pack-toggle-failed", "Could not update that pack."));
            }
        }
        disable(&button, false);
    });
}

/// `SHORTCODE_RE`.
fn shortcode(code: &str) -> bool {
    let mut chars = code.chars();
    let first = chars.next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    first
        && (2..=32).contains(&code.len())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '+' | '-'))
}

fn add_item(root: Element, input: HtmlInputElement) {
    let file = input.files().and_then(|files| files.get(0));
    input.set_value("");
    let (Some(file), Some(own)) = (file, input.closest("[data-slug]").ok().flatten()) else { return };
    let t = use_t("feed");
    let code = value(&own, "input[name=shortcode]").trim().to_lowercase();
    if !shortcode(&code) {
        toast::error(t.s("pack-bad-shortcode", "Shortcodes are 2\u{2013}32 characters: letters, numbers, _ + and -"));
        return;
    }
    if own.has_attribute("data-busy") {
        return;
    }
    set_attr(&own, "data-busy", Some(""));
    input.set_disabled(true);
    let slug = own.get_attribute("data-slug").unwrap_or_default();
    let kind = if own.get_attribute("data-kind").as_deref() == Some("sticker") { "sticker" } else { "emoji" };
    spawn_local(async move {
        let failed = |refused: api::ApiError| {
            let needs = use_t("feed").s("pack-needs-membership", "Building packs needs a membership.");
            let lost = use_t("feed").s("pack-item-failed", "Could not add that item.");
            toast::error(match refused.message {
                _ if refused.status == 402 => needs.to_owned(),
                Some(message) if refused.status > 0 && message.len() < 120 => message,
                _ => lost.to_owned(),
            });
        };
        let path = ["/api/emoji-packs/", &segment(&slug)].concat();
        match upload(&[&path, "/upload"].concat(), &file, kind).await {
            Ok(media) => {
                let alt: String = code.chars().map(|c| if matches!(c, '-' | '_' | '+') { ' ' } else { c }).collect();
                let item = json!({ "name": code, "mediaId": media, "alt": alt, "kind": kind });
                match api::send::<Value>("POST", &[&path, "/items"].concat(), &item).await {
                    Ok(_) => {
                        again(&root).await;
                        toast::success(use_t("feed").s("pack-item-added", "Added"));
                    }
                    Err(refused) => failed(refused),
                }
            }
            Err(refused) => failed(refused),
        }
        set_attr(&own, "data-busy", None);
        input.set_disabled(false);
    });
}

/// The picture first, on its own: it becomes a `Media` row, which the item then names.
async fn upload(path: &str, file: &web_sys::File, kind: &str) -> Result<String, api::ApiError> {
    let lost = |_| api::ApiError { status: 0, message: None };
    let form = web_sys::FormData::new().map_err(lost)?;
    form.append_with_blob("image", file).map_err(lost)?;
    form.append_with_str("kind", kind).map_err(lost)?;
    let answer = api::raw("POST", path, Some(form.into()), &[], None).await?;
    match answer.body["mediaId"].as_str() {
        Some(id) if answer.ok() => Ok(id.to_owned()),
        _ => Err(api::ApiError { status: answer.status, message: answer.body["error"].as_str().map(str::to_owned) }),
    }
}

// ---- prompt packs ----------------------------------------------------------

fn boxes(root: Element) {
    thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
    preview(&root, false);
    let held = root.clone();
    listen(&root, "input", false, move |_| preview(&held, BUSY.get()));
    let held = root.clone();
    listen(&root, "change", false, move |_| preview(&held, BUSY.get()));
    let held = root.clone();
    listen(&root, "submit", true, move |event| {
        event.prevent_default();
        let Some(desk) = find::<Element>(&held, "[data-pk-desk]") else { return };
        let Some((game, parsed)) = read(&desk) else { return };
        let name = value(&desk, "input[name=name]").trim().to_owned();
        if BUSY.get() || !parsed.ok || name.chars().count() < 3 {
            return;
        }
        BUSY.set(true);
        preview(&held, true);
        let prompts: Vec<String> =
            value(&desk, "textarea").split('\n').map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
        let root = held.clone();
        spawn_local(async move {
            let body = json!({ "name": name, "game": game.id(), "prompts": prompts });
            let t = use_t("f-party");
            match api::send::<Value>("POST", "/api/rmhbox/packs", &body).await {
                Ok(made) => {
                    let code = made["pack"]["code"].as_str().unwrap_or_default();
                    toast::success(
                        t.with("created", "Pack created. Share code {{code}}.", &[("code", &code)]).into_owned(),
                    );
                    for selector in ["input[name=name]", "textarea"] {
                        if let Some(field) = find::<Element>(&desk, selector) {
                            let _ = js_sys::Reflect::set(&field, &"value".into(), &"".into());
                        }
                    }
                    shelves(&root).await;
                }
                Err(refused) => {
                    let lost = || t.s("create-failed", "Could not create the pack.").to_owned();
                    toast::error(refused.message.filter(|_| refused.status > 0).unwrap_or_else(lost));
                }
            }
            BUSY.set(false);
            preview(&root, false);
        });
    });
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(name) = act(&event) else { return };
        let Some(button) = closest(event.target(), "[data-act]") else { return };
        if name == "copy" {
            let code = button.get_attribute("data-copy").unwrap_or_default();
            let write = leptos::prelude::window().navigator().clipboard().write_text(&code);
            return spawn_local(async move {
                if wasm_bindgen_futures::JsFuture::from(write).await.is_ok() {
                    toast::success(use_t("c-ui").s("copied", "Copied"));
                } else {
                    toast::error(use_t("c-ui").s("copy-failed", "Couldn't copy"));
                }
            });
        }
        let Some(ticket) = button.closest("[data-id]").ok().flatten() else { return };
        let id = ticket.get_attribute("data-id").unwrap_or_default();
        if name == "report" {
            return fetch(lazy::report("rmhbox-pack", id));
        }
        if button.has_attribute("disabled") {
            return;
        }
        disable(&button, true);
        let on = |attr: &str| ticket.get_attribute(attr).as_deref() == Some("true");
        let change = match name.as_str() {
            "feature" => Some(json!({ "featured": !on("data-featured") })),
            "hide" => Some(json!({ "hidden": !on("data-hidden") })),
            _ => None,
        };
        let root = held.clone();
        spawn_local(async move {
            let path = ["/api/rmhbox/packs/", &segment(&id)].concat();
            let answer = match &change {
                Some(change) => api::send::<Value>("PATCH", &path, change).await,
                None => api::act::<Value>("DELETE", &path).await,
            };
            match answer {
                Ok(_) => shelves(&root).await,
                Err(_) => {
                    toast::error(use_t("f-party").s("action-failed", "That did not work."));
                    disable(&button, false);
                }
            }
        });
    });
}

async fn shelves(root: &Element) {
    if let Some(shelves) = find::<Element>(root, "[data-shelves]") {
        again(&shelves).await;
    }
}

fn read(desk: &Element) -> Option<(Game, Parsed)> {
    let game = Game::of(&value(desk, "select"))?;
    let decompose = |line: &str| String::from(JsString::from(line).normalize("NFKD"));
    Some((game, parse(game, &value(desk, "textarea"), decompose)))
}

fn sentence(error: &LineError) -> String {
    let t = use_t("more-packs");
    let said = match error.why {
        Why::TooShort => t.s("line-too-short", "Line {{line}} is too short: at least {{limit}} characters."),
        Why::TooLong => t.s("line-too-long", "Line {{line}} is too long: at most {{limit}} characters."),
        Why::Empty => t.s("line-empty-after-normalising", "Line {{line}} has no letters once it is cleaned up."),
        Why::AliasTooShort => t.s("line-alias-too-short", "Line {{line}} has an alias under {{limit}} characters."),
        Why::AliasTooLong => t.s("line-alias-too-long", "Line {{line}} has an alias over {{limit}} characters."),
        Why::TooManyAliases => t.s("line-too-many-aliases", "Line {{line}} has more than {{limit}} aliases."),
    };
    said.replace("{{line}}", &error.line.to_string()).replace("{{limit}}", &error.limit.to_string())
}

/// What the lines typed so far would make: the count, what is wrong, and the first of them.
fn preview(root: &Element, busy: bool) {
    let Some(desk) = find::<Element>(root, "form[data-pk-desk]") else { return };
    let Some((game, parsed)) = read(&desk) else { return };
    let more = use_t("more-packs");
    let (min, max) = game.limits();
    let help = match game {
        Game::WitWar => more.s("help-wit-war", "One prompt per line, 8 to 120 characters. Players write funny answers to them."),
        Game::IdentityCrisis => more.s("help-identity-crisis", "One person or character per line, 2 to 60 characters. Add other names a guess may use after a bar: Ada Lovelace | Lovelace."),
        Game::HumanKeyboard => more.s("help-human-keyboard", "One sentence per line. Each is cleaned up to lowercase letters and single spaces, then must be 20 to 60 characters."),
    };
    if let Some(at) = find::<Element>(&desk, "[data-help]") {
        at.set_text_content(Some(help));
    }
    let example = match game {
        Game::WitWar => {
            use_t("f-party").s("prompts-ph", "One prompt per line, e.g. The worst thing to say at a job interview")
        }
        Game::IdentityCrisis => more.s("ph-identity-crisis", "Ada Lovelace | Lovelace"),
        Game::HumanKeyboard => more.s("ph-human-keyboard", "the quick brown fox jumps over the lazy dog"),
    };
    if let Some(area) = find::<Element>(&desk, "textarea") {
        set_attr(&area, "placeholder", Some(example));
    }
    let count = parsed.lines.len();
    if let Some(at) = find::<Element>(&desk, "[data-usable]") {
        at.set_text_content(Some(&count.to_string()));
    }
    if let Some(at) = find::<Element>(&desk, "[data-need]") {
        let said = more
            .count(
                "usable-count",
                "{{count}} usable line (need {{min}} to {{max}})",
                "{{count}} usable lines (need {{min}} to {{max}})",
                count,
            )
            .replace("{{min}}", &min.to_string())
            .replace("{{max}}", &max.to_string());
        at.set_text_content(Some(&said));
    }
    let mut html = String::new();
    if parsed.too_many {
        let said = more.s("too-many-lines", "A pack holds at most {{max}} lines.").replace("{{max}}", &max.to_string());
        html += &["<p class=\"pk-bad\">", &esc(&said), "</p>"].concat();
    }
    if parsed.duplicates > 0 {
        let said = more.count(
            "duplicates",
            "{{count}} repeated line is counted once.",
            "{{count}} repeated lines are counted once.",
            parsed.duplicates,
        );
        html += &["<p class=\"pk-quiet\">", &esc(&said), "</p>"].concat();
    }
    if !parsed.errors.is_empty() {
        let label = more.s("errors-label", "Lines that cannot be used");
        html += &["<ul class=\"pk-errors\" aria-label=\"", &esc(label), "\">"].concat();
        for error in parsed.errors.iter().take(5) {
            html += &["<li class=\"pk-bad\">", &esc(&sentence(error)), "</li>"].concat();
        }
        if parsed.errors.len() > 5 {
            let said = more.count(
                "errors-more",
                "and {{count}} more line",
                "and {{count}} more lines",
                parsed.errors.len() - 5,
            );
            html += &["<li>", &esc(&said), "</li>"].concat();
        }
        html += "</ul>";
    } else if count > 0 {
        let label = more.s("preview-label", "First lines of the pack");
        html += &["<ul class=\"pk-errors\" aria-label=\"", &esc(label), "\">"].concat();
        for line in parsed.lines.iter().take(3) {
            html += &["<li dir=\"auto\">", &esc(line), "</li>"].concat();
        }
        html += "</ul>";
    }
    if let Some(at) = find::<Element>(&desk, "[data-checks]") {
        at.set_inner_html(&html);
    }
    if let Some(send) = find::<Element>(&desk, "button[type=submit]") {
        let named = value(&desk, "input[name=name]").trim().chars().count() >= 3;
        disable(&send, busy || !named || !parsed.ok);
    }
}
