//! A profile's showcase in the browser (`pages/profile_show.rs`): the blocks that are asked for after the page, the
//! visitor counter, a stamp's dialog and endorsing a skill.

use leptos::prelude::document;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlSelectElement};

use super::dom::{self, all, find, set_attr};
use super::post_menu::{heading, refused};
use super::profile::Person;
use super::{api, lazy, listen, when_idle};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::{Size, Variant};

fn showcase(person: &Person) -> Option<Element> {
    find::<Element>(&person.page, "[data-showcase]")
}

pub fn attach(person: &Person) {
    let Some(show) = showcase(person) else { return };
    if show.get_attribute("data-showcase").is_some_and(|kinds| !kinds.is_empty()) {
        load(person);
    }
    let held = person.clone();
    listen(&show, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(button) = target.closest("[data-stamp]").ok().flatten() {
            stamp(button);
        } else if let Some(button) = target.closest("[data-skill]").ok().flatten() {
            let skill = button.get_attribute("data-skill").unwrap_or_default();
            let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
            set_attr(&button, "disabled", Some(""));
            endorse(&held, skill, on);
        }
    });
    let held = person.clone();
    listen(&show, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        if select.has_attribute("data-skills") && !select.value().is_empty() {
            select.set_disabled(true);
            endorse(&held, select.value(), true);
        }
    });
}

/// Where the part is asked for, with the blocks named.
fn address(person: &Person, kinds: &str, made: Option<&str>) -> String {
    let encoded = |text: &str| String::from(js_sys::encode_uri_component(text));
    let mut path = ["/api/rs/profile-showcase?id=", &encoded(&person.id), "&kinds=", &encoded(kinds)].concat();
    if let Some(made) = made {
        path.push_str("&made=");
        path.push_str(&encoded(made));
    }
    path
}

fn asked(person: &Person, show: &Element) -> String {
    let kinds = show.get_attribute("data-showcase").unwrap_or_default();
    address(person, &kinds, show.get_attribute("data-made").as_deref())
}

/// The whole showcase as it now is, in the place of what stands there.
pub fn load(person: &Person) {
    let Some(show) = showcase(person) else { return };
    let path = asked(person, &show);
    let person = person.clone();
    spawn_local(async move {
        let Ok(html) = api::part(&path).await else {
            for waiting in all::<Element>(&show, "[aria-busy]") {
                let _ = waiting.remove_attribute("aria-busy");
            }
            return;
        };
        show.set_inner_html(&html);
        if let Some(counter) = find::<Element>(&show, "[data-kind='counter']") {
            let person = person.clone();
            when_idle(move || visit(&person, counter.clone()));
        }
        if let Some(start) = find::<Element>(&person.page, "[data-showcase-start]") {
            let empty = find::<Element>(&show, "[data-showcase-edit]").is_none();
            set_attr(&start, "hidden", (!empty).then_some(""));
        }
    });
}

/// The retro hit counter: the visit is written once the page is idle, and the block shows only with a number.
fn visit(person: &Person, counter: Element) {
    let path = ["/api/profile/", &person.id, "/visit"].concat();
    spawn_local(async move {
        #[derive(Deserialize)]
        struct Count {
            count: u64,
        }
        let Ok(Count { count }) = api::act::<Count>("POST", &path).await else { return };
        let t = use_t("f-profile-plus");
        let words = t
            .count("counter-aria", "{{count}} visitor", "{{count}} visitors", count as usize)
            .replace("{{count}}", &count.to_string());
        let digits: String =
            format!("{count:06}").chars().map(|d| format!(r#"<span aria-hidden="true">{d}</span>"#)).collect();
        let html = [
            r#"<div class="pass-counter" role="img" aria-label=""#,
            &esc(&words),
            "\">",
            &digits,
            r#"<span class="t-meta">"#,
            &esc(t.s("counter-caption", "visitors")),
            "</span></div>",
        ]
        .concat();
        let _ = counter.insert_adjacent_html("beforeend", &html);
        let _ = counter.remove_attribute("hidden");
    });
}

fn endorse(person: &Person, skill: String, on: bool) {
    let person = person.clone();
    spawn_local(async move {
        let t = use_t("f-profile-plus");
        let path = ["/api/profile/", &person.id, "/endorsements"].concat();
        let said = api::send::<serde::de::IgnoredAny>("PUT", &path, &json!({ "skill": skill, "on": on })).await;
        if let Err(error) = said {
            refused(&error, t.s("endorse-failed", "Couldn't save that"));
        }
        // The one block, as the server now counts it. The others stay as they are.
        let Ok(html) = api::part(&address(&person, "endorsements", None)).await else { return };
        let (Some(show), Some(holder)) = (showcase(&person), document().create_element("div").ok()) else { return };
        holder.set_inner_html(&html);
        let selector = "[data-kind='endorsements']";
        if let Some(old) = find::<Element>(&show, selector) {
            match find::<Element>(&holder, selector) {
                Some(new) => {
                    let _ = old.replace_with_with_node_1(&new);
                }
                None => old.remove(),
            }
        }
    });
}

/// A stamp: who made it, and putting it on one's own wall or reporting it.
fn stamp(button: Element) {
    let t = use_t("f-profile-plus");
    let value = |name: &str| button.get_attribute(name).unwrap_or_default();
    let (id, name) = (value("data-stamp"), value("data-name"));
    let count = value("data-count").parse::<usize>().unwrap_or(0);
    let collected = t.count("stamp-collected", "on {{count}} wall", "on {{count}} walls", count);
    let under = [
        &*t.with("stamp-by", "Made by {{name}}", &[("name", &value("data-by"))]),
        " · ",
        &collected.replace("{{count}}", &count.to_string()),
    ]
    .concat();
    let picture = find::<Element>(&button, "img").map(|img| img.outer_html()).unwrap_or_default();
    let me = super::member();
    let foot = match &me {
        Some(me) => {
            let report = (*me != value("data-creator")).then(|| {
                let words = esc(t.s("stamp-report", "Report"));
                [
                    r#"<button type="button" data-slot="button" data-variant="ghost" class=""#,
                    Variant::Ghost.class(Size::IconSm),
                    r#"" data-act="report" aria-label=""#,
                    &words,
                    r#"" title=""#,
                    &words,
                    "\">",
                    &markup(Icon::Flag, ""),
                    "</button>",
                ]
                .concat()
            });
            [
                r#"<button type="button" data-slot="button" data-variant="default" class=""#,
                Variant::Default.class(Size::Default),
                r#"" data-act="wall"></button>"#,
                &report.unwrap_or_default(),
            ]
            .concat()
        }
        None => [r#"<p class="t-meta">"#, &esc(t.s("stamp-sign-in", "Sign in to collect stamps.")), "</p>"].concat(),
    };
    let body = [
        &heading(&name, Some(&under), ""),
        r#"<div class="pass-stamp">"#,
        &picture,
        r#"</div><div class=""#,
        dialog::FOOTER,
        "\">",
        &foot,
        "</div>",
    ]
    .concat();
    let Some(open) = Dialog::open(Look::new(dialog::SM_MD), &body, || {}) else { return };
    let words = |on: bool| {
        let t = use_t("f-profile-plus");
        let (which, words) = if on {
            (Icon::Minus, t.s("stamp-remove", "Remove from my wall"))
        } else {
            (Icon::Plus, t.s("stamp-add", "Add to my wall"))
        };
        [markup(which, ""), esc(words)].concat()
    };
    if let Some(toggle) = find::<Element>(open.content(), "[data-act='wall']") {
        toggle.set_inner_html(&words(button.has_attribute("data-on")));
    }
    open.on("click", move |content, event| match dom::act(&event).as_deref() {
        Some("report") => {
            let id = id.clone();
            spawn_local(async move {
                let _ = lazy::report("stamp", id).await;
            });
        }
        Some("wall") => {
            let Some(toggle) = find::<Element>(content, "[data-act='wall']") else { return };
            if toggle.has_attribute("disabled") {
                return;
            }
            set_attr(&toggle, "disabled", Some(""));
            let was = button.has_attribute("data-on");
            let (path, button) = (["/api/stamps/", &id, "/wall"].concat(), button.clone());
            spawn_local(async move {
                let t = use_t("f-profile-plus");
                let method = if was { "DELETE" } else { "POST" };
                match api::act::<serde::de::IgnoredAny>(method, &path).await {
                    Ok(_) => {
                        set_attr(&button, "data-on", (!was).then_some(""));
                        toggle.set_inner_html(&words(!was));
                        toast::success(if was {
                            t.s("stamp-removed", "Removed from your wall")
                        } else {
                            t.s("stamp-added", "Added to your wall")
                        });
                    }
                    Err(error) => refused(&error, t.s("stamp-failed", "Couldn't update your wall")),
                }
                let _ = toggle.remove_attribute("disabled");
            });
        }
        _ => {}
    });
}
