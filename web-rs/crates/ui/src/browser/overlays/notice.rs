//! A notice an admin aimed at this member (`components/site/TargetedNoticeBanner.tsx`), fetched a few seconds in.

use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};

use crate::browser::api;
use crate::browser::dom::{self, esc};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::tooltip::tooltip;
use crate::ui::button::GHOST_ICON_SM;

pub fn start(member: bool) {
    if member {
        set_timeout(|| leptos::task::spawn_local(fetch()), Duration::from_secs(4));
    }
}

async fn fetch() {
    let language: String = crate::browser::page_locale().code.chars().take(2).collect();
    let path = ["/api/notices/active?locale=", &language].concat();
    if let Ok(answer) = api::get::<Value>(&path).await
        && answer["notice"].is_object()
    {
        show(&answer["notice"]);
    }
}

fn show(notice: &Value) {
    let t = use_t("f-ops");
    let dismiss = esc(t.s("banner-dismiss", "Dismiss"));
    let link = notice["linkUrl"].as_str().map(|url| {
        [
            r#"<a href=""#,
            &esc(url),
            r#"" class="text-sm text-site-accent underline-offset-4 hover:underline">"#,
            &esc(t.s("banner-learn-more", "Learn more")),
            "</a>",
        ]
        .concat()
    });
    let Some(body) = dom::body() else { return };
    let Some(aside) = dom::build(
        &[
            r#"<aside role="status" data-floating="notice" class="surface-overlay bottom-above-dock fixed inset-x-4 z-40 mx-auto flex max-w-md items-start gap-3 rounded-site p-5 md:left-auto md:right-4 arrive"><div class="min-w-0 flex-1 space-y-1"><p class="text-sm font-semibold text-site-text">"#,
            &esc(notice["title"].as_str().unwrap_or_default()),
            r#"</p><p class="break-words text-sm text-site-text-muted">"#,
            &esc(notice["body"].as_str().unwrap_or_default()),
            "</p>",
            &link.unwrap_or_default(),
            r#"</div><span role="presentation" class="inline-flex"><button data-slot="button" data-variant="ghost" data-size="icon-sm" aria-label=""#,
            &dismiss,
            r#"" class=""#,
            GHOST_ICON_SM,
            r#""><span data-slot="button-label" class="contents">"#,
            &markup(Icon::X, ""),
            "</span></button></span></aside>",
        ]
        .concat(),
    ) else {
        return;
    };
    // Inside the shell, where the floating stack's rules reach it (comfort-suite.css).
    let shell = document().query_selector(".site-shell").ok().flatten().unwrap_or_else(|| body.into());
    if shell.append_child(&aside).is_err() {
        return;
    }
    let Some(wrapper) = dom::find(&aside, "span[role=presentation]") else { return };
    let Some(button) = dom::find(&wrapper, "button") else { return };
    let mut kept = tooltip(&wrapper, t.s("banner-dismiss", "Dismiss"));
    let id = notice["id"].clone();
    let gone = aside.clone();
    kept.push(dom::on(&button, "click", move |_| {
        let body = json!({ "id": id });
        leptos::task::spawn_local(async move {
            let _ = api::send::<Value>("POST", "/api/notices/dismiss", &body).await;
        });
        // The bubble goes with its button.
        if let Ok(event) = web_sys::Event::new("mouseleave") {
            let _ = wrapper.dispatch_event(&event);
        }
        gone.remove();
    }));
    // For as long as the page.
    std::mem::forget(kept);
}
