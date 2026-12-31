//! `/rmhcode` (copy, install tabs, the token panel) and `/rmhcode/auth` (letting the CLI in).

use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::browser::dom::{self, on, set_attr};
use site_ui::browser::motion::{Play, animate, motion_still};
use site_ui::browser::{api, glide};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, markup};
use site_ui::islands::toast;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Element, Event, HtmlButtonElement, HtmlElement, HtmlInputElement, IntersectionObserver, IntersectionObserverEntry,
    KeyboardEvent,
};

pub fn attach() {
    if let Ok(Some(root)) = document().query_selector("[data-odds-code]") {
        page(root);
    }
    if let Ok(Some(root)) = document().query_selector("[data-odds-auth]") {
        authorize(&root);
    }
}

fn lang() -> String {
    document().document_element().and_then(|html| html.get_attribute("lang")).unwrap_or_else(|| "en".to_owned())
}

async fn write_clipboard(text: &str) -> bool {
    let clipboard = window().navigator().clipboard();
    if !clipboard.is_undefined() && JsFuture::from(clipboard.write_text(text)).await.is_ok() {
        return true;
    }
    // An insecure context, or a refusal: the old way still works inside the press.
    let Some(area) = dom::append(r#"<textarea readonly style="position:fixed;opacity:0"></textarea>"#) else {
        return false;
    };
    let area: web_sys::HtmlTextAreaElement = area.unchecked_into();
    area.set_value(text);
    area.select();
    let done = document().unchecked_into::<web_sys::HtmlDocument>().exec_command("copy").unwrap_or(false);
    area.remove();
    done
}

/// `CopyButton`.
fn copy(button: Element) {
    let Some(text) = button.get_attribute("data-copy") else { return };
    leptos::task::spawn_local(async move {
        if !write_clipboard(&text).await {
            return;
        }
        let done = use_t("c-ui").s("copied", "Copied");
        let idle = button.get_attribute("title").unwrap_or_default();
        let mark = |icon: Icon, class: &str, label: &str, said: &str| {
            if let Some(mark) = dom::find::<Element>(&button, "[data-mark]") {
                mark.set_inner_html(&markup(icon, class));
            }
            if let Some(status) = dom::find::<Element>(&button, "[role=status]") {
                status.set_text_content(Some(said));
            }
            set_attr(&button, "aria-label", Some(label));
        };
        mark(Icon::Check, "text-site-success", done, done);
        set_attr(&button, "data-copied", Some("true"));
        toast::success(done);
        let button = button.clone();
        set_timeout(
            move || {
                if let Some(mark) = dom::find::<Element>(&button, "[data-mark]") {
                    mark.set_inner_html(&markup(Icon::Copy, ""));
                }
                if let Some(status) = dom::find::<Element>(&button, "[role=status]") {
                    status.set_text_content(Some(""));
                }
                set_attr(&button, "aria-label", Some(&idle));
                set_attr(&button, "data-copied", None);
            },
            Duration::from_millis(2000),
        );
    });
}

fn choose(root: &Element, strip: &Element, chosen: &str, focus: bool) {
    let tabs = dom::all::<Element>(strip, "[role=tab]");
    let Some(old) = tabs.iter().find(|tab| tab.get_attribute("aria-selected").as_deref() == Some("true")) else {
        return;
    };
    let Some(new) = tabs.iter().find(|tab| tab.get_attribute("data-tab").as_deref() == Some(chosen)) else { return };
    if old != new {
        let (all, new) = (tabs.clone(), new.clone());
        let index = all.iter().position(|tab| *tab == new).unwrap_or(0);
        glide::glide(strip, old, move || {
            for tab in &all {
                let on = *tab == new;
                set_attr(tab, "aria-selected", Some(if on { "true" } else { "false" }));
                set_attr(tab, "data-tab-active", Some(if on { "true" } else { "false" }));
                set_attr(tab, "tabindex", Some(if on { "0" } else { "-1" }));
                let classes = tab.class_list();
                let _ = classes.toggle_with_force("text-site-text", on);
                let _ = classes.toggle_with_force("text-site-text-muted", !on);
                let _ = classes.toggle_with_force("hover:text-site-text", !on);
                let _ = classes.toggle_with_force("after:opacity-100", on);
                let _ = classes.toggle_with_force("after:opacity-0", !on);
            }
            new.clone()
        });
        dom::set_style(strip, "--tab-i", Some(&index.to_string()));
        for panel in dom::all::<Element>(root, "[data-panel]") {
            set_attr(&panel, "hidden", (panel.get_attribute("data-panel").as_deref() != Some(chosen)).then_some(""));
        }
    }
    if focus {
        dom::focus(new);
    }
}

fn manual(root: &Element, button: &Element) {
    let which = button.get_attribute("data-manual").unwrap_or_default();
    let open = button.get_attribute("aria-expanded").as_deref() != Some("true");
    set_attr(button, "aria-expanded", Some(if open { "true" } else { "false" }));
    if let Some(mark) = dom::find::<Element>(button, "[data-mark]") {
        mark.set_inner_html(&markup(if open { Icon::ChevronUp } else { Icon::ChevronDown }, "w-3.5 h-3.5"));
    }
    if let Some(shown) = dom::find::<Element>(root, &["[data-shows=", &which, "]"].concat()) {
        set_attr(&shown, "hidden", (!open).then_some(""));
    }
}

/// The dates the server could only write as days, in the reader's own zone and words.
fn dates(root: &Element) {
    let options = js_sys::Object::new();
    for (key, value) in [("month", "short"), ("day", "numeric"), ("year", "numeric")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    for place in dom::all::<Element>(root, "[data-date]") {
        let (Some(at), Some(line)) = (place.get_attribute("data-date"), place.get_attribute("data-line")) else {
            continue;
        };
        let day = js_sys::Date::new(&JsValue::from_str(&at));
        let day: String = day.to_locale_date_string(&lang(), &options).into();
        place.set_text_content(Some(&line.replace("{{date}}", &day)));
    }
}

/// The list as the server draws it now.
async fn redraw(root: &Element) {
    let Some(page) = dom::served("/rmhcode").await else { return };
    let new = page.query_selector("[data-token-list]").ok().flatten();
    if let (Some(new), Some(old)) = (new, dom::find::<Element>(root, "[data-token-list]")) {
        dates(&new);
        let _ = old.replace_with_with_node_1(&new);
    }
}

fn say_error(root: &Element, words: Option<&str>) {
    let Some(place) = dom::find::<Element>(root, "[data-token-error]") else { return };
    dom::set_style(&place, "display", words.is_none().then_some("none"));
    if let Some(text) = place.last_element_child() {
        text.set_text_content(words);
    }
}

#[derive(Deserialize)]
struct Minted {
    token: String,
}

fn minted(root: &Element, token: &str) {
    let t = use_t("c-rmhcode");
    let Some(place) = dom::find::<Element>(root, "[data-new-token]") else { return };
    let copy = t.s("copy-token-label", "Copy token");
    let class = [site_ui::ui::button::DEFAULT_ICON_SM, " shrink-0"].concat();
    let html = [
        r#"<div class="p-4 rounded-site-sm bg-site-bg-subtle border border-site-border"><div class="flex items-center gap-2 text-sm text-site-accent mb-2">"#,
        &markup(Icon::Check, "w-4 h-4"),
        &dom::esc(t.s("token-generated-notice", "Token generated! Copy it now - it won't be shown again.")),
        r#"</div><div class="flex items-center gap-2"><code class="surface-field flex-1 rounded-site-sm p-2 text-sm font-mono text-site-text break-all">"#,
        &dom::esc(token),
        r#"</code><button data-slot="button" data-variant="default" data-size="icon-sm" type="button" class=""#,
        &dom::esc(&class),
        r#"" aria-label=""#,
        &dom::esc(copy),
        r#"" title=""#,
        &dom::esc(copy),
        r#"" data-copy=""#,
        &dom::esc(token),
        r#""><span class="contents" data-mark>"#,
        &markup(Icon::Copy, ""),
        r#"</span><span class="sr-only" role="status" aria-live="polite"></span></button></div><p class="text-xs text-site-text-muted mt-2">"#,
        &dom::esc(t.s("token-auth-instruction-pre", "Run")),
        r#" <code class="break-all text-site-accent">rmhcode login --token YOUR_TOKEN</code> "#,
        &dom::esc(t.s("token-auth-instruction-post", "to authenticate.")),
        "</p></div>",
    ]
    .concat();
    place.set_inner_html(&html);
}

fn generate(root: Element, button: HtmlButtonElement) {
    leptos::task::spawn_local(async move {
        let name = dom::find::<HtmlInputElement>(&root, "[data-token-name]");
        let typed = name.as_ref().map(HtmlInputElement::value).unwrap_or_default();
        let idle = button.inner_html();
        button.set_disabled(true);
        button.set_inner_html(&markup(Icon::RefreshCw, "w-4 h-4 animate-spin"));
        say_error(&root, None);
        let body = if typed.is_empty() { json!({}) } else { json!({ "name": typed }) };
        let answer = api::send::<Minted>("POST", "/api/rmhcode/auth/generate", &body).await;
        button.set_disabled(false);
        button.set_inner_html(&idle);
        match answer {
            Ok(made) => {
                minted(&root, &made.token);
                if let Some(name) = name {
                    name.set_value("");
                }
                redraw(&root).await;
            }
            Err(error) => say_error(&root, Some(error.message.as_deref().unwrap_or("Failed to generate token"))),
        }
    });
}

fn revoke(root: Element, row: Element) {
    let Some(id) = row.get_attribute("data-token") else { return };
    leptos::task::spawn_local(async move {
        if api::send::<Value>("POST", "/api/rmhcode/auth/revoke", &json!({ "tokenId": id })).await.is_ok() {
            row.remove();
            redraw(&root).await;
        }
    });
}

/// `useBackOrFallback`: back when the page before is one of ours.
fn came_from_here() -> bool {
    let origin = window().location().origin().unwrap_or_default();
    let from = document().referrer();
    from.starts_with(&[&origin, "/"].concat()) && window().history().and_then(|h| h.length()).is_ok_and(|n| n > 1)
}

/// The sections below the fold arrive as they are reached (`whileInView`).
fn rise(root: &Element) {
    let calm = motion_still() || site_ui::browser::motion::media("(prefers-reduced-motion: reduce)");
    if calm {
        return;
    }
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if !entry.is_intersecting() {
                    continue;
                }
                let target = entry.target();
                observer.unobserve(&target);
                animate(
                    &target,
                    &[
                        &[("opacity", "0"), ("transform", "translateY(16px)")],
                        &[("opacity", "1"), ("transform", "none")],
                    ],
                    Play { ms: 400.0, easing: "ease-out", ..Play::default() },
                );
            }
        },
    );
    let Ok(observer) = IntersectionObserver::new(seen.into_js_value().unchecked_ref()) else { return };
    let fold = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
    for section in dom::all::<HtmlElement>(root, "[data-rise]") {
        if section.get_bounding_client_rect().top() > fold {
            observer.observe(&section);
        }
    }
}

fn page(root: Element) {
    dates(&root);
    rise(&root);
    let held = root.clone();
    std::mem::forget(on(&root, "click", move |event: Event| {
        let Some(target) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        let within = |selector: &str| target.closest(selector).ok().flatten();
        if let Some(button) = within("[data-copy]") {
            copy(button);
        } else if let Some(tab) = within("[role=tab]") {
            if let (Some(strip), Some(id)) = (within("[role=tablist]"), tab.get_attribute("data-tab")) {
                choose(&held, &strip, &id, false);
            }
        } else if let Some(button) = within("[data-manual]") {
            manual(&held, &button);
        } else if let Some(button) = within("[data-generate]") {
            generate(held.clone(), button.unchecked_into());
        } else if within("[data-revoke]").is_some() {
            if let Some(row) = within("[data-token]") {
                revoke(held.clone(), row);
            }
        } else if within("[data-back]").is_some() && came_from_here() {
            event.prevent_default();
            if let Ok(history) = window().history() {
                let _ = history.back();
            }
        }
    }));
    let held = root.clone();
    std::mem::forget(on(&root, "keydown", move |event: Event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
        let Some(tab) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(strip)) = tab.closest("[role=tablist]") else { return };
        let ids: Vec<_> =
            dom::all::<Element>(&strip, "[role=tab]").iter().filter_map(|tab| tab.get_attribute("data-tab")).collect();
        let Some(at) = tab.get_attribute("data-tab").and_then(|id| ids.iter().position(|other| *other == id)) else {
            return;
        };
        let next = match key.as_str() {
            "ArrowRight" | "ArrowDown" => (at + 1) % ids.len(),
            "ArrowLeft" | "ArrowUp" => (at + ids.len() - 1) % ids.len(),
            "Home" => 0,
            "End" => ids.len() - 1,
            _ => return,
        };
        event.prevent_default();
        choose(&held, &strip, &ids[next], true);
    }));
}

/// `parseCliCallback`: a plain-http loopback address with a port and nothing else of note, read by the browser's own
/// parser. The callback comes from the query and ends in `location.href`, so the scheme is checked and not only the host.
fn parse_callback(callback: &str) -> Option<web_sys::Url> {
    let url = web_sys::Url::new(callback).ok()?;
    let loopback = matches!(url.hostname().as_str(), "127.0.0.1" | "localhost" | "[::1]");
    let port = url.port();
    let numbered = !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit());
    let bare = url.username().is_empty() && url.password().is_empty() && url.hash().is_empty();
    (url.protocol() == "http:" && loopback && numbered && bare).then_some(url)
}

#[derive(Deserialize)]
struct Allowed {
    token: String,
    user: Value,
}

fn notice(root: &Element, words: Option<&str>) {
    if let Some(old) = dom::find::<Element>(root, "[data-refused]") {
        old.remove();
    }
    let Some(words) = words else { return };
    let html =
        [r#"<div class="rule-notice mb-6" data-tone="danger" role="alert" data-refused>"#, &dom::esc(words), "</div>"]
            .concat();
    if let (Some(actions), Some(new)) = (dom::find::<Element>(root, "[data-actions]"), dom::build(&html)) {
        let _ = actions.before_with_node_1(&new);
    }
}

fn allow_is(root: &Element, enabled: bool, working: bool) {
    let button = |selector: &str| dom::find::<HtmlButtonElement>(root, selector);
    if let Some(deny) = button("[data-deny]") {
        deny.set_disabled(working);
    }
    if let Some(allow) = button("[data-allow]") {
        allow.set_disabled(!enabled || working);
        let inside = if working {
            markup(Icon::Loader2, "w-4 h-4 animate-spin")
        } else {
            let words = use_t("r-rmhcode").s("authorize", "Authorize");
            [r#"<span data-slot="button-label" class="contents">"#, &dom::esc(words), "</span>"].concat()
        };
        allow.set_inner_html(&inside);
    }
}

fn authorized(root: &Element) {
    let t = use_t("r-rmhcode");
    let html = [
        r#"<div class="max-w-md w-full"><div class="text-center"><div class="flex justify-center mb-4">"#,
        &markup(Icon::Check, "w-8 h-8 text-site-success"),
        r#"</div><h1 class="text-xl font-semibold text-site-text mb-2">"#,
        &dom::esc(t.s("authorization-successful", "Authorization Successful!")),
        r#"</h1><p class="text-sm text-site-text-muted">"#,
        &dom::esc(t.s("redirecting-v2", "Redirecting back to RMH Code CLI...")),
        "</p></div></div>",
    ]
    .concat();
    root.set_inner_html(&html);
}

fn go(url: &web_sys::Url) {
    let _ = window().location().set_href(&url.href());
}

fn authorize(root: &Element) {
    let t = use_t("r-rmhcode");
    let callback = root.get_attribute("data-callback").unwrap_or_default();
    let session = root.get_attribute("data-session").unwrap_or_default();
    match parse_callback(&callback) {
        Some(_) => allow_is(root, true, false),
        None if web_sys::Url::new(&callback).is_ok() => {
            notice(root, Some(t.s("invalid-callback-url", "Invalid callback URL. Only localhost is allowed.")));
        }
        None => notice(root, Some(t.s("invalid-callback-url-format", "Invalid callback URL format."))),
    }
    let held = root.clone();
    std::mem::forget(on(root, "click", move |event: Event| {
        let Some(target) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        if matches!(target.closest("[data-deny]"), Ok(Some(_))) {
            // Only back to an allowed callback: anything else would make Deny an open redirect.
            match parse_callback(&callback) {
                Some(url) => {
                    url.search_params().set("error", "access_denied");
                    url.search_params().set("session", &session);
                    go(&url);
                }
                None => {
                    let _ = window().location().assign("/rmhcode");
                }
            }
        } else if matches!(target.closest("[data-allow]"), Ok(Some(_))) {
            // Read again here, before a token is minted.
            let Some(url) = parse_callback(&callback) else { return };
            let (root, session, callback) = (held.clone(), session.clone(), callback.clone());
            leptos::task::spawn_local(async move {
                let t = use_t("r-rmhcode");
                allow_is(&root, true, true);
                notice(&root, None);
                let body = json!({ "sessionId": session, "callback": callback });
                match api::send::<Allowed>("POST", "/api/rmhcode/auth/initiate", &body).await {
                    Ok(allowed) => {
                        let mut user = serde_json::Map::new();
                        for field in ["id", "name", "username"] {
                            if let Some(value) = allowed.user.get(field) {
                                user.insert(field.to_owned(), value.clone());
                            }
                        }
                        url.search_params().set("token", &allowed.token);
                        url.search_params().set("session", &session);
                        url.search_params().set("user", &Value::Object(user).to_string());
                        authorized(&root);
                        set_timeout(move || go(&url), Duration::from_millis(1000));
                    }
                    Err(error) => {
                        let words = error
                            .message
                            .unwrap_or_else(|| t.s("failed-to-generate-token", "Failed to generate token").to_owned());
                        notice(&root, Some(&words));
                        // As React: the button stays off while the refusal is shown.
                        allow_is(&root, false, false);
                    }
                }
            });
        }
    }));
}
