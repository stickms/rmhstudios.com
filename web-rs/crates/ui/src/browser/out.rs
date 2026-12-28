//! /out: asks how risky the link's domain is, and takes "Go back" (`components/safety/OutPage.tsx`).

use leptos::prelude::*;
use serde::Serialize;
use serde_json::Value;
use web_sys::{Element, Url};

use super::dom::find;
use super::{api, listen};
use crate::calc::link_risk::normalize_host;
use crate::i18n::use_t;

#[derive(Serialize)]
struct Hosts {
    hosts: [String; 1],
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-slot=page-content]") else { return };
    if let Some(back) = find::<Element>(&page, "button") {
        listen(&back, "click", false, |_| {
            if let Ok(history) = window().history() {
                let _ = history.back();
            }
        });
    }
    let Some(url) = find::<Element>(&page, "p.surface-field").and_then(|p| p.text_content()) else { return };
    let Some(host) = Url::new(&url).ok().and_then(|url| normalize_host(&url.hostname())) else { return };
    leptos::task::spawn_local(async move {
        let body = Hosts { hosts: [host.clone()] };
        let Ok(said) = api::send::<Value>("POST", "/api/links/check", &body).await else { return };
        if said["risk"][&host] != "deny" {
            return;
        }
        let t = use_t("f-safety");
        if let Some(heading) = find::<Element>(&page, "h2") {
            heading.set_text_content(Some(t.s("out-deny", "This site has been flagged as unsafe")));
        }
        if let Some(body) = find::<Element>(&page, ".py-5 > p") {
            let text = t.with(
                "out-deny-body",
                "Moderators have flagged {{host}}. Only continue if you know what you are opening.",
                &[("host", &host)],
            );
            body.set_text_content(Some(&text));
        }
    });
}
