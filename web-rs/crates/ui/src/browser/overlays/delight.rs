//! April Fools mode and the scavenger hunt's clue (`components/delight/{DelightMount,FoolsPill,HuntMarker}.tsx`).

use leptos::prelude::*;
use serde_json::{Value, json};
use web_sys::Element;

use crate::browser::dom::{self, esc};
use crate::browser::{api, storage};
use crate::i18n::{URL_LOCALES, use_t};
use crate::icons::{Icon, markup};
use crate::islands::tooltip::tooltip;
use crate::ui::button::{GHOST_ICON_SM, GHOST_SM};

const CACHE: &str = "rmh-delight-cfg";
const TTL: f64 = 10.0 * 60_000.0;
/// `FOOLS_FLAG_KEY` and `FOOLS_OFF_KEY` of `lib/delight/season.ts`.
const FLAG: &str = "rmh-fools";
const OFF: &str = "rmh-fools-off";

pub fn start(member: bool) {
    let cached = storage::read_json::<Value>(CACHE);
    if let Some(config) = cached.filter(|c| js_sys::Date::now() - c["at"].as_f64().unwrap_or(0.0) < TTL) {
        return apply(&config, member);
    }
    leptos::task::spawn_local(async move {
        let Ok(mut config) = api::get::<Value>("/api/delight/config").await else { return };
        if !config.is_object() {
            return;
        }
        config["at"] = json!(js_sys::Date::now() as u64);
        storage::write_json(CACHE, &config);
        apply(&config, member);
    });
}

fn apply(config: &Value, member: bool) {
    let fools = config["fools"] == true;
    storage::write(FLAG, if fools { "1" } else { "0" });
    let on = fools && storage::read(OFF).as_deref() != Some("1");
    if let Some(root) = document().document_element() {
        let _ = root.class_list().toggle_with_force("fools", on);
    }
    if on {
        pill();
    }
    if config["hunt"] == true && member {
        leptos::task::spawn_local(marker());
    }
}

/// Inside the shell, where the floating stack's rules reach it.
fn place(html: &str) -> Option<Element> {
    let element = dom::build(html)?;
    let shell = document().query_selector(".site-shell").ok().flatten().or_else(|| dom::body().map(Into::into))?;
    shell.append_child(&element).ok()?;
    Some(element)
}

/// The off switch, there for as long as the mode is on.
fn pill() {
    let t = use_t("f-delight");
    let Some(pill) = place(
        &[
            r#"<div role="status" data-floating="feature-overlay" class="surface-overlay fixed inset-x-0 top-3 z-30 mx-auto flex w-fit max-w-[calc(100vw-2rem)] items-center gap-2 rounded-site px-3 py-1.5 text-sm text-site-text"><span>"#,
            &esc(t.s("fools-on", "April Fools mode is on")),
            r#"</span><button data-slot="button" data-variant="ghost" data-size="sm" class=""#,
            GHOST_SM,
            r#""><span data-slot="button-label" class="contents">"#,
            &esc(t.s("fools-off", "Turn off")),
            "</span></button></div>",
        ]
        .concat(),
    ) else {
        return;
    };
    let Some(button) = dom::find(&pill, "button") else { return };
    let listener = dom::on(&button, "click", move |_| {
        storage::write(OFF, "1");
        if let Some(root) = document().document_element() {
            let _ = root.class_list().remove_1("fools");
        }
        pill.remove();
    });
    std::mem::forget(listener);
}

/// The server answers only for the page that hides this member's clue.
async fn marker() {
    let path = window().location().pathname().unwrap_or_default();
    // Without its language address and trailing slashes, as the router has it.
    let mut page = path.as_str();
    for code in URL_LOCALES {
        if let Some(rest) = page.strip_prefix('/').and_then(|p| p.strip_prefix(code))
            && (rest.is_empty() || rest.starts_with('/'))
        {
            page = rest;
            break;
        }
    }
    let page = match page.trim_end_matches('/') {
        "" => "/",
        page => page,
    };
    let query = ["/api/hunt/marker?path=", &String::from(js_sys::encode_uri_component(page))].concat();
    let Ok(answer) = api::get::<Value>(&query).await else { return };
    let Some(clue) = answer["marker"]["text"].as_str().map(str::to_owned) else { return };
    let t = use_t("f-delight");
    let label = t.s("marker-label", "A hidden clue");
    let Some(holder) = place(
        &[
            r#"<div data-floating="feature-overlay" class="fixed bottom-24 end-3 z-40 flex flex-col items-end gap-2"><span role="presentation" class="inline-flex"><button data-slot="button" data-variant="ghost" data-size="icon-sm" aria-label=""#,
            &esc(label),
            r#"" class=""#,
            GHOST_ICON_SM,
            r#" opacity-40 hover:opacity-100 focus-visible:opacity-100"><span data-slot="button-label" class="contents">"#,
            &markup(Icon::Sparkles, ""),
            "</span></button></span></div>",
        ]
        .concat(),
    ) else {
        return;
    };
    let Some(wrapper) = dom::find(&holder, "span[role=presentation]") else { return };
    let Some(button) = dom::find(&wrapper, "button") else { return };
    let mut kept = tooltip(&wrapper, label);
    kept.push(dom::on(&button, "click", move |_| match dom::find::<Element>(&holder, "p") {
        Some(open) => open.remove(),
        None => {
            let text = [
                r#"<p class="surface-overlay max-w-64 rounded-site p-4 text-sm text-site-text" role="status">"#,
                &esc(&clue),
                "</p>",
            ]
            .concat();
            let _ = holder.insert_adjacent_html("afterbegin", &text);
        }
    }));
    std::mem::forget(kept);
}
