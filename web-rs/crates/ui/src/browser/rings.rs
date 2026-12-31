//! /rings and /rings/$slug: starting a ring, joining and leaving one, closing and reporting it.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlInputElement, HtmlTextAreaElement};

use super::dom::find;
use super::{api, lazy, listen};
use crate::address::segment;
use crate::i18n::use_t;
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

#[derive(Deserialize)]
struct Made {
    ring: Slug,
}

#[derive(Deserialize)]
struct Slug {
    slug: String,
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-rings], [data-ring]") else { return };
    if let Some(form) = find::<Element>(&page, "[data-ring-new]") {
        start(form);
    }
    let held = page.clone();
    listen(&page, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button[data-act]") else { return };
        let slug = held.get_attribute("data-ring").unwrap_or_default();
        match button.get_attribute("data-act").as_deref() {
            Some("join") => membership(button, slug, "POST"),
            Some("leave") => membership(button, slug, "DELETE"),
            Some("close") => close(button, slug),
            Some("report") => {
                let id = held.get_attribute("data-ring-id").unwrap_or_default();
                spawn_local(async move {
                    let _ = lazy::report("webring", id).await;
                });
            }
            _ => {}
        }
    });
}

fn busy(button: &Element, yes: bool) {
    button.unchecked_ref::<HtmlButtonElement>().set_disabled(yes);
}

fn membership(button: Element, slug: String, method: &'static str) {
    busy(&button, true);
    spawn_local(async move {
        let path = ["/api/webrings/", &segment(&slug), "/membership"].concat();
        match api::act::<serde::de::IgnoredAny>(method, &path).await {
            Ok(_) => {
                let _ = window().location().reload();
            }
            Err(error) => {
                busy(&button, false);
                let words = use_t("f-profile-plus").s("ring-join-failed", "Couldn't update that");
                toast::error(error.message.unwrap_or_else(|| words.to_owned()));
            }
        }
    });
}

fn close(button: Element, slug: String) {
    spawn_local(async move {
        let t = use_t("f-profile-plus");
        let question = Confirm {
            title: t.s("ring-close-title", "Close this ring?").to_owned(),
            description: Some(t.s("ring-close-desc", "It disappears for everyone in it. This can’t be undone.").into()),
            confirm_label: Some(t.s("ring-close-confirm", "Close ring").into()),
            danger: true,
            ..Confirm::default()
        };
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        busy(&button, true);
        let path = ["/api/webrings/", &segment(&slug)].concat();
        if api::act::<serde::de::IgnoredAny>("DELETE", &path).await.is_ok() {
            super::stay::go(&super::localized("/rings"));
        } else {
            busy(&button, false);
            toast::error(t.s("ring-close-failed", "Couldn't close the ring"));
        }
    });
}

fn start(form: Element) {
    let name = find::<HtmlInputElement>(&form, "input[name=name]");
    let about = find::<HtmlTextAreaElement>(&form, "textarea");
    let submit = find::<Element>(&form, "button[type=submit]");
    let (Some(name), Some(about), Some(submit)) = (name, about, submit) else { return };
    let (held, send) = (name.clone(), submit.clone());
    listen(&form, "input", false, move |_| busy(&send, held.value().trim().chars().count() < 3));
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let (name, description) = (name.value(), about.value());
        if name.trim().chars().count() < 3 {
            return;
        }
        let submit = submit.clone();
        busy(&submit, true);
        spawn_local(async move {
            let t = use_t("f-profile-plus");
            let body = json!({ "name": name, "description": description });
            match api::send::<Made>("POST", "/api/webrings", &body).await {
                Ok(made) => {
                    toast::success(t.s("ring-created", "Ring started"));
                    super::stay::go(&super::localized(&["/rings/", &segment(&made.ring.slug)].concat()));
                }
                Err(error) => {
                    busy(&submit, false);
                    let words = t.s("ring-create-failed", "Couldn't start that ring");
                    toast::error(error.message.unwrap_or_else(|| words.to_owned()));
                }
            }
        });
    });
}
