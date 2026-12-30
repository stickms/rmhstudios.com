//! What is done on a build's page (`pages/builds.rs`): the like, the unlock, the delete, the awards, the watch level,
//! the screenshots, the releases and the comments. After a release or a comment changes, the server draws it again.
//! The issues page is in `build_issues.rs`, which rides in the same part.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent};

use super::dom::{all, find, set_attr};
use super::{api, lazy, listen, page_locale, stay};
use crate::address::segment;
use crate::calc::count::count_of;
use crate::calc::store::coins;
use crate::i18n::use_t;
use crate::islands::dialog::{Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::{dialog, toast};
use crate::ui::markdown;

thread_local! {
    /// The comment a reply is being written to.
    static REPLY: RefCell<Option<String>> = RefCell::default();
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn pressed(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

pub(super) fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// What is in the field of this name under `root`.
pub(super) fn value(root: &Element, name: &str) -> String {
    let Some(field) = find::<Element>(root, &["[name=", name, "]"].concat()) else { return String::new() };
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

pub(super) fn disable(element: &Element, yes: bool) {
    set_attr(element, "disabled", yes.then_some(""));
}

/// Asks in the site's own dialog.
pub(super) async fn agreed(question: Confirm) -> bool {
    match lazy::confirm(question).await {
        Ok(asked) => asked.await,
        Err(_) => false,
    }
}

/// A dialog of the site's, filled from `html`.
pub(super) async fn opened(html: &str) -> Option<Dialog> {
    lazy::dialog(Look::new(dialog::SM_LG), html.to_owned(), Box::new(|| {})).await.ok().flatten()
}

fn path(parts: &[&str]) -> String {
    parts.concat()
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-build]") else {
        return super::build_issues::attach();
    };
    let id = attr(&root, "data-build");
    REPLY.set(None);
    {
        let to = path(&["/api/user-builds/", &segment(&id), "/view"]);
        spawn_local(async move {
            let _ = api::act::<IgnoredAny>("POST", &to).await;
        });
    }
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        // A press anywhere else shuts an open menu.
        let open = pressed(&event, "details.bd-menu");
        for menu in all::<Element>(&held, "details.bd-menu[open]") {
            if open.as_ref() != Some(&menu) {
                set_attr(&menu, "open", None);
            }
        }
        if let Some(button) = pressed(&event, "[data-bd]") {
            press(&held, button);
        }
    });
    let held = root.clone();
    listen(&root, "keydown", false, move |event| {
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        if key == "Escape"
            && let Some(menu) = pressed(&event, "details.bd-menu[open]")
        {
            set_attr(&menu, "open", None);
            if let Some(summary) = find::<HtmlElement>(&menu, "summary") {
                let _ = summary.focus();
            }
        }
        let _ = &held;
    });
    let held = root.clone();
    listen(&root, "input", false, move |event| {
        if let Some(form) = pressed(&event, "[data-bd-comment], [data-bd-edit]") {
            let empty = value(&form, "content").trim().is_empty();
            if let Some(send) = find::<Element>(&form, "[type=submit]") {
                disable(&send, empty);
            }
        }
        let _ = &held;
    });
    let held = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        if let Some(form) = pressed(&event, "[data-bd-comment]") {
            comment(held.clone(), form);
        } else if let Some(form) = pressed(&event, "[data-bd-edit]") {
            edit(form);
        }
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        if let Some(select) = pressed(&event, "[data-bd-watch]") {
            watch(attr(&held, "data-build"), select.unchecked_into());
        }
    });
}

fn press(root: &Element, button: Element) {
    let id = attr(root, "data-build");
    match attr(&button, "data-bd").as_str() {
        "like" => like(id, button),
        "delete" => delete(id, button),
        "unlock" => unlock(id, button),
        "award" => award(root.clone(), id, button),
        "shot" => shot(&button),
        "earlier" => earlier(root, &button),
        "new-release" => new_release(root.clone()),
        "drop-release" => drop_release(root.clone(), id, button),
        "lock" => lock(root.clone(), id, button),
        "more" => more(root.clone(), id, button),
        "show" | "collapse" => fold(&button),
        "replies" => replies(&button),
        "reply" => reply(root, &button),
        "no-reply" => {
            REPLY.set(None);
            said_reply(root, None);
        }
        act => on_comment(root.clone(), id, act.to_owned(), button),
    }
}

/* ── The programme ───────────────────────────────────────────────────────── */

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Liked {
    liked: bool,
    like_count: u64,
}

fn show_like(button: &Element, liked: bool, count: u64) {
    set_attr(button, "aria-pressed", Some(if liked { "true" } else { "false" }));
    if let Some(figure) = find::<Element>(button, "[data-likes]") {
        set_attr(&figure, "data-n", Some(&count.to_string()));
        figure.set_text_content(Some(&count_of(count).unwrap_or_else(|| "0".to_owned())));
    }
}

fn like(id: String, button: Element) {
    if button.has_attribute("data-busy") {
        return;
    }
    let was = attr(&button, "aria-pressed") == "true";
    let count: u64 =
        find::<Element>(&button, "[data-likes]").map(|f| attr(&f, "data-n")).and_then(|n| n.parse().ok()).unwrap_or(0);
    let _ = button.set_attribute("data-busy", "");
    show_like(&button, !was, if was { count.saturating_sub(1) } else { count + 1 });
    spawn_local(async move {
        match api::act::<Liked>("POST", &path(&["/api/user-builds/", &segment(&id), "/like"])).await {
            Ok(said) => show_like(&button, said.liked, said.like_count),
            Err(error) => {
                show_like(&button, was, count);
                toast::error(error.message.unwrap_or_else(|| {
                    use_t("build-comments").s("error-generic", "Something went wrong. Try again.").to_owned()
                }));
            }
        }
        let _ = button.remove_attribute("data-busy");
    });
}

fn delete(id: String, button: Element) {
    let question = Confirm { title: attr(&button, "data-ask"), danger: true, ..Confirm::default() };
    spawn_local(async move {
        if !agreed(question).await {
            return;
        }
        disable(&button, true);
        match api::act::<IgnoredAny>("DELETE", &path(&["/api/user-builds/", &segment(&id)])).await {
            Ok(_) => stay::go("/create/builds"),
            Err(error) => {
                disable(&button, false);
                if let Some(said) = error.message {
                    toast::error(said);
                }
            }
        }
    });
}

/// The price on the button is what is charged, or nothing is.
fn unlock(id: String, button: Element) {
    if BUSY.replace(true) {
        return;
    }
    disable(&button, true);
    let price: i64 = attr(&button, "data-price").parse().unwrap_or(0);
    spawn_local(async move {
        let body = JsValue::from_str(&json!({ "expectedPrice": price }).to_string());
        let to = path(&["/api/user-builds/", &segment(&id), "/unlock"]);
        let answer = api::raw("POST", &to, Some(body), &[("content-type", "application/json")], Some(15_000)).await;
        BUSY.set(false);
        match answer {
            Ok(said) if said.ok() => {
                // The server draws what was behind the wall.
                let at = window().location().pathname().unwrap_or_default();
                stay::go(&at);
                return;
            }
            Ok(said) => {
                if said.body["code"] == "BUILD_PRICE_CHANGED"
                    && let Some(current) = said.body["price"].as_i64()
                {
                    set_attr(&button, "data-price", Some(&current.to_string()));
                    let words = attr(&button, "data-words").replace("{{price}}", &coins(page_locale().code, current));
                    button.set_text_content(Some(&words));
                }
                if let Some(words) = said.body["error"].as_str() {
                    toast::error(words);
                }
            }
            Err(_) => {
                toast::error(use_t("build-comments").s("error-generic", "Something went wrong. Try again."));
            }
        }
        disable(&button, false);
    });
}

fn award(root: Element, id: String, button: Element) {
    let Some(template) = find::<Element>(&root, "[data-medals]") else { return };
    let html = template.inner_html();
    spawn_local(async move {
        let Some(sheet) = opened(&html).await else { return };
        let held = sheet.clone();
        let on = Box::new(move |content: &Element, event: Event| {
            let Some(medal) = pressed(&event, "[data-give]") else { return };
            if BUSY.replace(true) {
                return;
            }
            disable(&medal, true);
            let anonymous = find::<HtmlInputElement>(content, "[name=anonymous]").is_some_and(|b| b.checked());
            let body = json!({ "awardId": attr(&medal, "data-give"), "entityType": "build", "entityId": id, "anonymous": anonymous });
            let (held, root, button) = (held.clone(), root.clone(), button.clone());
            spawn_local(async move {
                let t = use_t("c-awards");
                let answer = api::send::<IgnoredAny>("POST", "/api/awards", &body).await;
                BUSY.set(false);
                match answer {
                    Ok(_) => {
                        given(&root, &button, &medal);
                        let _ = lazy::dialog_close(held).await;
                        toast::success(t.s("given", "Award given — thank you!"));
                    }
                    Err(error) => {
                        disable(&medal, false);
                        let said = error.message.unwrap_or_default();
                        toast::error(if said.contains("INSUFFICIENT_COINS") {
                            t.s("insufficient", "You don't have enough coins")
                        } else if said.contains("SELF_AWARD") {
                            t.s("self", "You can't award your own content")
                        } else {
                            t.s("error", "Couldn't give the award")
                        });
                    }
                }
            });
        });
        let _ = lazy::dialog_on(sheet, "click", on).await;
    });
}

/// One more of this medal in the row.
fn given(root: &Element, button: &Element, medal: &Element) {
    let id = attr(medal, "data-give");
    if let Some(chip) = find::<Element>(root, &["[data-award=\"", &id, "\"] b"].concat()) {
        let count: u64 = chip.text_content().and_then(|n| n.parse().ok()).unwrap_or(0);
        chip.set_text_content(Some(&(count + 1).to_string()));
        return;
    }
    let Ok(chip) = document().create_element("span") else { return };
    let _ = chip.set_attribute("class", "bd-award");
    let _ = chip.set_attribute("data-award", &id);
    let _ = chip.set_attribute("title", &attr(medal, "data-name"));
    for (tag, text) in [("span", attr(medal, "data-emoji")), ("b", "1".to_owned())] {
        if let Ok(part) = document().create_element(tag) {
            part.set_text_content(Some(&text));
            let _ = chip.append_child(&part);
        }
    }
    if let Some(row) = find::<Element>(root, "[data-awards]") {
        let _ = row.insert_before(&chip, Some(button));
    }
}

fn watch(id: String, select: HtmlSelectElement) {
    let was = attr(&select, "data-was");
    let next = select.value();
    if was == next {
        return;
    }
    set_attr(&select, "data-was", Some(&next));
    spawn_local(async move {
        let body = json!({ "kind": "build", "targetId": id, "level": next });
        if api::send::<IgnoredAny>("PUT", "/api/discovery/watch", &body).await.is_err() {
            select.set_value(&was);
            set_attr(&select, "data-was", Some(&was));
            toast::error(use_t("f-discovery").s("watch-failed", "Could not change your watch setting."));
        }
    });
}

/* ── The screenshots ─────────────────────────────────────────────────────── */

fn shot(button: &Element) {
    let Some(section) = button.closest(".bd-shots").ok().flatten() else { return };
    let tiles = all::<Element>(&section, "[data-bd=shot]");
    let shots: Vec<(String, String, String)> = tiles
        .iter()
        .filter_map(|tile| {
            let picture = find::<Element>(tile, "img")?;
            Some((attr(&picture, "src"), attr(&picture, "alt"), attr(tile, "data-title")))
        })
        .collect();
    let start: usize = attr(button, "data-at").parse().unwrap_or(0);
    let many = shots.len() > 1;
    let step = |act: &str, words: String| {
        [
            r#"<button type="button" data-slot="button" class="bd-step" data-act=""#,
            act,
            "\">",
            &super::dom::esc(&words),
            "</button>",
        ]
        .concat()
    };
    let foot = if many {
        [
            "<div class=\"bd-form__foot\">",
            &step("previous", attr(&section, "data-previous")),
            &step("next", attr(&section, "data-next")),
            "</div>",
        ]
        .concat()
    } else {
        String::new()
    };
    let html = [
        r#"<h2 data-dialog-title class="t-heading"></h2><div class="bd-view"><img alt="" decoding="async"></div><p dir="auto" class="t-body" data-said></p>"#,
        &foot,
    ]
    .concat();
    spawn_local(async move {
        let Some(sheet) = opened(&html).await else { return };
        let at = std::rc::Rc::new(Cell::new(start.min(shots.len().saturating_sub(1))));
        let shots = std::rc::Rc::new(shots);
        let show = {
            let (at, shots) = (at.clone(), shots.clone());
            move |content: &Element| {
                let Some((src, alt, title)) = shots.get(at.get()) else { return };
                if let Some(picture) = find::<Element>(content, ".bd-view img") {
                    set_attr(&picture, "src", Some(src));
                    set_attr(&picture, "alt", Some(alt));
                }
                for (selector, words) in [("h2", title), ("[data-said]", alt)] {
                    if let Some(at) = find::<Element>(content, selector) {
                        at.set_text_content(Some(words));
                    }
                }
            }
        };
        show(sheet.content());
        let count = shots.len();
        let turn = {
            let (at, show) = (at.clone(), show.clone());
            move |content: &Element, to: &str| {
                let now = at.get();
                at.set(match to {
                    "next" => (now + 1) % count,
                    "previous" => (now + count - 1) % count,
                    "first" => 0,
                    _ => count - 1,
                });
                show(content);
            }
        };
        let click = turn.clone();
        let _ = lazy::dialog_on(
            sheet.clone(),
            "click",
            Box::new(move |content, event| {
                if let Some(button) = pressed(&event, ".bd-step") {
                    click(content, &attr(&button, "data-act"));
                }
            }),
        )
        .await;
        let rtl = page_locale().dir() == "rtl";
        let _ = lazy::dialog_on(
            sheet,
            "keydown",
            Box::new(move |content, event| {
                let to = match event.unchecked_ref::<KeyboardEvent>().key().as_str() {
                    "ArrowRight" => {
                        if rtl {
                            "previous"
                        } else {
                            "next"
                        }
                    }
                    "ArrowLeft" => {
                        if rtl {
                            "next"
                        } else {
                            "previous"
                        }
                    }
                    "Home" => "first",
                    "End" => "last",
                    _ => return,
                };
                event.prevent_default();
                turn(content, to);
            }),
        )
        .await;
    });
}

/* ── The releases ────────────────────────────────────────────────────────── */

fn earlier(root: &Element, button: &Element) {
    let Some(list) = find::<Element>(root, "#bd-earlier") else { return };
    let open = attr(button, "aria-expanded") != "true";
    let other = attr(button, "data-hide");
    set_attr(button, "data-hide", button.text_content().as_deref());
    button.set_text_content(Some(&other));
    set_attr(button, "aria-expanded", Some(if open { "true" } else { "false" }));
    set_attr(&list, "hidden", (!open).then_some(""));
}

async fn redraw_releases(root: &Element) {
    let slug = attr(root, "data-slug");
    let Ok(html) = api::part(&path(&["/api/rs/build-releases?slug=", &segment(&slug)])).await else { return };
    if let (Some(host), Some(fresh)) = (find::<Element>(root, "[data-releases]"), super::dom::build(&html)) {
        host.set_inner_html(&fresh.inner_html());
    }
}

fn drop_release(root: Element, id: String, button: Element) {
    let t = use_t("build-releases");
    let question = Confirm {
        title: attr(&button, "data-ask"),
        description: Some(
            t.s(
                "delete-body",
                "The release leaves this page. Nobody is notified, and publishing the same version again does not notify either.",
            )
            .to_owned(),
        ),
        confirm_label: Some(t.s("delete", "Delete").to_owned()),
        danger: true,
        ..Confirm::default()
    };
    let release = attr(&button, "data-id");
    spawn_local(async move {
        if !agreed(question).await {
            return;
        }
        let to = path(&["/api/user-builds/", &segment(&id), "/releases/", &segment(&release)]);
        match api::act::<IgnoredAny>("DELETE", &to).await {
            Ok(_) => {
                redraw_releases(&root).await;
                toast::success(t.s("deleted", "Release deleted."));
            }
            Err(_) => {
                toast::error(t.s("delete-failed", "The release could not be deleted."));
            }
        }
    });
}

/// `isValidVersion`: an alphanumeric first, then letters, digits, `.`, `+` and `-`.
fn versioned(text: &str) -> bool {
    let mut chars = text.chars();
    text.len() <= 20
        && chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || ".+-".contains(c))
}

fn committed(text: &str) -> bool {
    (7..=40).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn new_release(root: Element) {
    let Some(template) = find::<Element>(&root, "[data-release-form]") else { return };
    let html = template.inner_html();
    let id = attr(&root, "data-build");
    spawn_local(async move {
        let Some(sheet) = opened(&html).await else { return };
        let taken = std::rc::Rc::new(RefCell::new(String::new()));
        let check = {
            let taken = taken.clone();
            move |content: &Element| {
                let version = value(content, "version").trim().to_owned();
                let commit = value(content, "commit").trim().to_owned();
                let bad = !version.is_empty() && !versioned(&version);
                let used = !bad && !version.is_empty() && *taken.borrow() == version;
                let odd = !commit.is_empty() && !committed(&commit);
                if let Some(line) = find::<Element>(content, "[data-error=version]") {
                    let words = attr(&line, if used { "data-taken" } else { "data-bad" });
                    line.set_text_content(Some(&words));
                    set_attr(&line, "hidden", (!bad && !used).then_some(""));
                }
                if let Some(line) = find::<Element>(content, "[data-error=commit]") {
                    set_attr(&line, "hidden", (!odd).then_some(""));
                }
                for (name, wrong) in [("version", bad || used), ("commit", odd)] {
                    if let Some(field) = find::<Element>(content, &["[name=", name, "]"].concat()) {
                        set_attr(&field, "aria-invalid", wrong.then_some("true"));
                    }
                }
                if let Some(hint) = find::<Element>(content, "[data-hint]") {
                    let n = value(content, "changelog").chars().count();
                    hint.set_text_content(Some(&attr(&hint, "data-words").replace("%s", &n.to_string())));
                }
                if let Some(send) = find::<Element>(content, "[type=submit]") {
                    disable(&send, version.is_empty() || bad || used || odd);
                }
            }
        };
        let input = check.clone();
        let _ = lazy::dialog_on(sheet.clone(), "input", Box::new(move |content, _| input(content))).await;
        let _ = lazy::dialog_on(
            sheet.clone(),
            "click",
            Box::new(|content, event| {
                let Some(tab) = pressed(&event, "[data-mode]") else { return };
                let preview = attr(&tab, "data-mode") == "preview";
                for other in all::<Element>(content, "[data-mode]") {
                    set_attr(&other, "aria-selected", Some(if other == tab { "true" } else { "false" }));
                }
                let (Some(area), Some(shown)) =
                    (find::<Element>(content, "textarea"), find::<Element>(content, "[data-preview]"))
                else {
                    return;
                };
                if preview {
                    let text = value(content, "changelog");
                    if text.trim().is_empty() {
                        shown.set_text_content(Some(&attr(&shown, "data-none")));
                    } else {
                        shown.set_inner_html(&markdown::render(&text));
                    }
                }
                set_attr(&area, "hidden", preview.then_some(""));
                set_attr(&shown, "hidden", (!preview).then_some(""));
            }),
        )
        .await;
        let held = sheet.clone();
        let _ = lazy::dialog_on(
            sheet,
            "submit",
            Box::new(move |content, event| {
                event.prevent_default();
                if BUSY.replace(true) {
                    return;
                }
                let version = value(content, "version").trim().to_owned();
                let mut body = json!({ "version": version });
                let changelog = value(content, "changelog");
                if !changelog.trim().is_empty() {
                    body["changelog"] = Value::String(changelog);
                }
                let commit = value(content, "commit").trim().to_owned();
                if !commit.is_empty() {
                    body["commitHash"] = Value::String(commit);
                }
                let (held, root, content, taken, check) =
                    (held.clone(), root.clone(), content.clone(), taken.clone(), check.clone());
                let to = path(&["/api/user-builds/", &segment(&id), "/releases"]);
                spawn_local(async move {
                    let t = use_t("build-releases");
                    let answer = api::send::<IgnoredAny>("POST", &to, &body).await;
                    BUSY.set(false);
                    match answer {
                        Ok(_) => {
                            let _ = lazy::dialog_close(held).await;
                            redraw_releases(&root).await;
                            toast::success(
                                t.with("published", "Release {{version}} published.", &[("version", &version)])
                                    .into_owned(),
                            );
                        }
                        Err(error) if error.status == 409 => {
                            *taken.borrow_mut() = version;
                            check(&content);
                        }
                        Err(error) if error.status == 429 => {
                            toast::error(t.s("error-rate", "Too many releases this hour. Try again later."));
                        }
                        Err(_) => {
                            toast::error(t.s("error-publish", "The release could not be published."));
                        }
                    }
                });
            }),
        )
        .await;
    });
}

/* ── The comments ────────────────────────────────────────────────────────── */

/// The section as the server draws it now, with as many rows as are on it.
async fn redraw(root: &Element) {
    let Some(host) = find::<Element>(root, "[data-comments]") else { return };
    let shown = all::<Element>(&host, "[data-thread] > li").len().clamp(20, 50);
    let to = path(&["/api/rs/build-comments?id=", &segment(&attr(root, "data-build")), "&limit=", &shown.to_string()]);
    let Ok(html) = api::part(&to).await else { return };
    if let Some(fresh) = super::dom::build(&html) {
        host.set_inner_html(&fresh.inner_html());
    }
}

fn refused(root: Element, status: u16) {
    let t = use_t("build-comments");
    if matches!(status, 403 | 409) {
        toast::error(t.s("not-allowed", "You cannot do that any more."));
        spawn_local(async move { redraw(&root).await });
    } else {
        toast::error(t.s("error-generic", "Something went wrong. Try again."));
    }
}

fn said_reply(root: &Element, name: Option<String>) {
    let Some(line) = find::<Element>(root, "[data-replying]") else { return };
    set_attr(&line, "hidden", name.is_none().then_some(""));
    if let Some(words) = find::<Element>(&line, "span") {
        let said = attr(&line, "data-words").replace("{{name}}", name.as_deref().unwrap_or_default());
        words.set_text_content(Some(&said));
    }
    if let Some(field) = find::<Element>(root, "#comment-input") {
        let words = attr(&field, if name.is_some() { "data-reply" } else { "aria-label" });
        set_attr(&field, "placeholder", Some(&words));
    }
}

/// A reply goes under the thread's first comment, as the site's two levels have it.
fn reply(root: &Element, button: &Element) {
    let Some(item) = button.closest("[data-comment]").ok().flatten() else { return };
    REPLY.set(Some(attr(&item, "data-comment")));
    said_reply(root, Some(attr(&item, "data-name")));
    if let Some(field) = find::<HtmlElement>(root, "#comment-input") {
        let _ = field.focus();
    }
}

fn comment(root: Element, form: Element) {
    let content = value(&form, "content").trim().to_owned();
    if content.is_empty() || BUSY.replace(true) {
        return;
    }
    let mut body = json!({ "content": content });
    if let Some(parent) = REPLY.with_borrow(Clone::clone) {
        body["parentId"] = Value::String(parent);
    }
    let to = path(&["/api/user-builds/", &segment(&attr(&root, "data-build")), "/comments"]);
    spawn_local(async move {
        let answer = api::send::<IgnoredAny>("POST", &to, &body).await;
        BUSY.set(false);
        match answer {
            Ok(_) => {
                REPLY.set(None);
                redraw(&root).await;
            }
            Err(error) => {
                // The server's own words say more: a timeout, a block.
                match error.message.filter(|_| error.status == 403) {
                    Some(said) => {
                        toast::error(said);
                        redraw(&root).await;
                    }
                    None => refused(root, error.status),
                }
            }
        }
    });
}

fn fold(button: &Element) {
    let Some(what) = button.closest(".bd-comment__what").ok().flatten() else { return };
    let show = attr(button, "data-bd") == "show";
    if let Some(folded) = find::<Element>(&what, ".bd-folded") {
        set_attr(&folded, "hidden", show.then_some(""));
    }
    if let Some(body) = find::<Element>(&what, "[data-body]") {
        set_attr(&body, "hidden", (!show).then_some(""));
    }
}

fn replies(button: &Element) {
    let Some(list) = button.next_element_sibling() else { return };
    let open = attr(button, "aria-expanded") != "true";
    set_attr(button, "aria-expanded", Some(if open { "true" } else { "false" }));
    set_attr(&list, "hidden", (!open).then_some(""));
    button.set_text_content(Some(&attr(button, if open { "data-hide" } else { "data-show" })));
}

fn lock(root: Element, id: String, button: Element) {
    let locked = attr(&button, "data-locked") == "true";
    disable(&button, true);
    spawn_local(async move {
        let to = path(&["/api/user-builds/", &segment(&id), "/comments-lock"]);
        match api::send::<IgnoredAny>("PUT", &to, &json!({ "locked": !locked })).await {
            Ok(_) => redraw(&root).await,
            Err(error) => {
                disable(&button, false);
                refused(root, error.status);
            }
        }
    });
}

fn more(root: Element, id: String, button: Element) {
    let cursor = attr(&button, "data-cursor");
    disable(&button, true);
    spawn_local(async move {
        let from: String = js_sys::encode_uri_component(&cursor).into();
        let to = path(&["/api/rs/build-comments?id=", &segment(&id), "&cursor=", &from]);
        let Ok(html) = api::part(&to).await else { return disable(&button, false) };
        let Some(list) = find::<Element>(&root, "[data-thread]") else { return };
        let Ok(holder) = document().create_element("div") else { return };
        holder.set_inner_html(&html);
        for row in all::<Element>(&holder, ":scope > ul > li") {
            let _ = list.append_child(&row);
        }
        let next = find::<Element>(&holder, "[data-bd=more]");
        match next {
            Some(next) => {
                let _ = button.replace_with_with_node_1(&next);
            }
            None => button.remove(),
        }
    });
}

/// Edit, hide, unhide, report and delete, from a comment's menu.
fn on_comment(root: Element, id: String, act: String, button: Element) {
    let Some(item) = button.closest("[data-comment]").ok().flatten() else { return };
    if let Some(menu) = button.closest("details").ok().flatten() {
        set_attr(&menu, "open", None);
    }
    let comment = attr(&item, "data-comment");
    let base = path(&["/api/user-builds/", &segment(&id), "/comments/", &segment(&comment)]);
    let t = use_t("build-comments");
    match act.as_str() {
        "report" => spawn_local(async move {
            let _ = lazy::report("build-comment", comment).await;
        }),
        "edit" => editor(&item, &base),
        "cancel-edit" => {
            if let Some(form) = button.closest("form").ok().flatten() {
                if let Some(body) = form.previous_element_sibling() {
                    set_attr(&body, "hidden", None);
                }
                form.remove();
            }
        }
        "hide" | "unhide" => {
            let hidden = act == "hide";
            spawn_local(async move {
                let to = base + "/hide";
                match api::send::<IgnoredAny>("POST", &to, &json!({ "hidden": hidden })).await {
                    Ok(_) => redraw(&root).await,
                    Err(error) => refused(root, error.status),
                }
            });
        }
        "delete" => {
            let question = Confirm {
                title: t.s("delete-title", "Delete this comment?").to_owned(),
                description: Some(t.s("delete-description", "This cannot be undone.").to_owned()),
                confirm_label: Some(t.s("delete", "Delete").to_owned()),
                danger: true,
                ..Confirm::default()
            };
            spawn_local(async move {
                if !agreed(question).await {
                    return;
                }
                match api::act::<IgnoredAny>("DELETE", &base).await {
                    Ok(_) => redraw(&root).await,
                    Err(error) => refused(root, error.status),
                }
            });
        }
        _ => {}
    }
}

/// The comment's words become a field.
fn editor(item: &Element, base: &str) {
    let t = use_t("build-comments");
    let Some(body) = find::<Element>(item, "[data-body]") else { return };
    if find::<Element>(item, ":scope > .bd-comment__row form").is_some() {
        return;
    }
    let Ok(form) = document().create_element("form") else { return };
    let _ = form.set_attribute("class", "bd-edit");
    let _ = form.set_attribute("data-bd-edit", base);
    let esc = super::dom::esc;
    form.set_inner_html(
        &[
            r#"<input data-slot="input" name="content" maxlength="2000" dir="auto" aria-label=""#,
            &esc(t.s("edit-comment", "Edit your comment")),
            r#""><div><button type="submit" data-slot="button" class="bd-step">"#,
            &esc(t.s("save", "Save")),
            r#"</button><button type="button" data-slot="button" class="bd-step" data-bd="cancel-edit">"#,
            &esc(t.s("cancel", "Cancel")),
            "</button></div>",
        ]
        .concat(),
    );
    set_attr(&body, "hidden", Some(""));
    let _ = body.after_with_node_1(&form);
    if let Some(field) = find::<HtmlInputElement>(&form, "input") {
        field.set_value(&attr(item, "data-raw"));
        let _ = field.focus();
    }
}

fn edit(form: Element) {
    let base = attr(&form, "data-bd-edit");
    let content = value(&form, "content").trim().to_owned();
    if content.is_empty() || BUSY.replace(true) {
        return;
    }
    let Some(root) = form.closest("[data-build]").ok().flatten() else { return BUSY.set(false) };
    spawn_local(async move {
        let answer = api::send::<IgnoredAny>("PATCH", &base, &json!({ "content": content })).await;
        BUSY.set(false);
        match answer {
            Ok(_) => redraw(&root).await,
            Err(error) => refused(root, error.status),
        }
    });
}
