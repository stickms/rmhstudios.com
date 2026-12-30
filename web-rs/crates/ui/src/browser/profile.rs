//! What a profile does (`pages/profile.rs`): follow, message, the "…" and its dialogs, turning the pass over, and
//! what arrives after the page: the back of the pass, more posts, shelves and kudos.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, HtmlAudioElement, HtmlButtonElement, HtmlElement, HtmlTemplateElement, HtmlTextAreaElement,
    IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
};

use super::dom::{self, all, find, set_attr};
use super::menu::{self, Options};
use super::post_menu::refused;
use super::{ahead, api, lazy, listen, profile_dialogs as dialogs, profile_guestbook, profile_show, stay};
use crate::calc::html::esc;
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::islands::toast;

/// The person the page is of.
#[derive(Clone)]
pub struct Person {
    pub page: Element,
    pub id: String,
    pub handle: String,
    pub name: String,
}

thread_local! {
    static MENU: RefCell<Option<(menu::Open, HtmlElement)>> = const { RefCell::new(None) };
    static AUDIO: RefCell<Option<(HtmlAudioElement, Element)>> = const { RefCell::new(None) };
}

fn person() -> Option<Person> {
    let page = document().query_selector("[data-pass]").ok().flatten()?;
    let value = |name| page.get_attribute(name).unwrap_or_default();
    Some(Person { id: value("data-pass"), handle: value("data-handle"), name: value("data-name"), page })
}

fn here(person: &Person, selector: &str) -> Option<Element> {
    find::<Element>(&person.page, selector)
}

pub fn attach() {
    let Some(person) = person() else { return };
    // The guestbook's own link from a notification names it in the hash alone.
    if window().location().hash().as_deref() == Ok("#guestbook")
        && !window().location().search().unwrap_or_default().contains("tab=")
    {
        let _ = window().location().replace("?tab=guestbook#profile-tabs");
    }
    local_time(&person);
    let held = person.clone();
    listen(&person.page, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let closest = |selector| target.closest(selector).ok().flatten();
        if closest("[data-back]").is_some() {
            if let Ok(history) = window().history() {
                let _ = history.back();
            }
        } else if closest("[data-profile-edit]").is_some() {
            event.prevent_default();
            edit(&held, false);
        } else if closest("[data-showcase-edit]").is_some() {
            event.prevent_default();
            edit(&held, true);
        } else if let Some(button) = closest("[data-pass-menu]") {
            open_menu(&held, button);
        } else if let Some(button) = closest("[data-follow]") {
            follow(&held, button);
        } else if let Some(button) = closest("[data-message]") {
            message(&held, button);
        } else if let Some(button) = closest("[data-turn]") {
            turn(&held, &button);
        } else if let Some(button) = closest("[data-social]") {
            dialogs::social(&held, &button.get_attribute("data-social").unwrap_or_default());
        } else if let Some(button) = closest("[data-join]") {
            join(&held, button);
        } else if closest("[data-status-edit]").is_some() {
            dialogs::status(&held);
        } else if let Some(button) = closest("[data-audio]") {
            play(button);
        } else if let Some(button) = closest("[data-remove]") {
            unkudo(&held, &button);
        } else if let Some(button) = closest("[data-kudos-more]") {
            let cursor = button.get_attribute("data-kudos-more").unwrap_or_default();
            button.remove();
            kudos(&held, Some(cursor));
        }
    });
    let held = person.clone();
    listen(&person.page, "input", false, move |_| {
        let Some(form) = here(&held, "[data-give]") else { return };
        let words = find::<HtmlTextAreaElement>(&form, "textarea").map(|a| a.value()).unwrap_or_default();
        if let Some(send) = find::<HtmlButtonElement>(&form, "button") {
            send.set_disabled(words.trim().chars().count() < 3);
        }
    });
    let held = person.clone();
    listen(&person.page, "submit", false, move |event| {
        event.prevent_default();
        give(&held);
    });
    asked_for(&person);
    profile_show::attach(&person);
    profile_guestbook::attach(&person);
    back(&person);
    rows(&person);
    if here(&person, "[data-panel='kudos']").is_some() {
        kudos(&person, None);
    }
}

// The editors, which are a part of their own.

/// The profile's editor, or the showcase's.
fn edit(person: &Person, showcase: bool) {
    let person = person.clone();
    spawn_local(async move {
        let _ = if showcase { lazy::showcase_edit(person).await } else { lazy::profile_edit(person).await };
    });
}

/// `?edit=1` and `?showcase=1` open an editor on one's own profile, once: the address loses them.
fn asked_for(person: &Person) {
    if !person.page.has_attribute("data-own") {
        return;
    }
    let Ok(url) = web_sys::Url::new(&window().location().href().unwrap_or_default()) else { return };
    let asked = url.search_params();
    for (name, showcase) in [("edit", false), ("showcase", true)] {
        if asked.get(name).as_deref() != Some("1") {
            continue;
        }
        asked.delete(name);
        if let Ok(history) = window().history() {
            let state = history.state().unwrap_or(JsValue::NULL);
            let at = [url.pathname(), url.search(), url.hash()].concat();
            let _ = history.replace_state_with_url(&state, "", Some(&at));
        }
        edit(person, showcase);
    }
}

// The pass itself.

fn turn(person: &Person, button: &Element) {
    let Some(pass) = here(person, ".pass") else { return };
    let turned = !pass.has_attribute("data-turned");
    set_attr(&pass, "data-turned", turned.then_some(""));
    for button in all::<Element>(&pass, "[data-turn]") {
        set_attr(&button, "aria-expanded", Some(if turned { "true" } else { "false" }));
    }
    // The pressed button went with the face it was on.
    let other = if turned { ".pass-back [data-turn]" } else { ".pass-front [data-turn]" };
    if let Some(next) = find::<Element>(&pass, other)
        && next != *button
    {
        dom::focus(&next);
    }
}

/// The strip gains the Shelves tab, before the last.
fn add_shelves(person: &Person) {
    let Some(tabs) = here(person, "#profile-tabs") else { return };
    let href = tabs.get_attribute("data-shelves").unwrap_or_default();
    if find::<Element>(&tabs, &["a[href='", &href, "']"].concat()).is_some() {
        return;
    }
    let Some(last) = all::<Element>(&tabs, "[data-tab-active]").pop() else { return };
    let Ok(copy) = last.clone_node_with_deep(true) else { return };
    let copy: Element = copy.unchecked_into();
    set_attr(&copy, "data-tab-active", Some("false"));
    if let Some(link) = find::<Element>(&copy, "a") {
        set_attr(&link, "href", Some(&href));
        set_attr(&link, "aria-current", None);
        if let Some(words) = find::<Element>(&link, ".liquid-tabs__label") {
            words.set_text_content(tabs.get_attribute("data-shelves-words").as_deref());
        }
    }
    let _ = last.before_with_node_1(&copy);
}

/// The back of the pass, the shop and another's shelves: asked with the person's id, which the page has and the
/// address may not.
fn back(person: &Person) {
    let own = person.page.has_attribute("data-own");
    let key = if person.handle.is_empty() { &person.id } else { &person.handle };
    let mine = if own { "&own=1" } else { "" };
    let path = ["/api/rs/profile-back?id=", &person.id, "&key=", key, mine].concat();
    let person = person.clone();
    spawn_local(async move {
        let Ok(html) = api::part(&path).await else { return };
        let Some(holder) = document().create_element("div").ok() else { return };
        holder.set_inner_html(&html);
        for template in all::<HtmlTemplateElement>(&holder, "template[data-for]") {
            let which = template.get_attribute("data-for").unwrap_or_default();
            let selector = match which.as_str() {
                "activity" => "[data-activity]",
                "shop" => "[data-shop]",
                _ => "[data-panel='shelves']",
            };
            if which == "shelves" && template.get_attribute("data-count").is_some_and(|n| n != "0") {
                add_shelves(&person);
            }
            if let Some(place) = here(&person, selector) {
                place.set_inner_html(&template.inner_html());
                let _ = place.remove_attribute("aria-busy");
            }
        }
    });
    // A member sees whether the person is away. Only the end date is ever told.
    if super::member().is_some()
        && !own
        && let Some(line) = here_owned(&document(), "[data-away]")
    {
        let path = ["/api/messages/away/", &person_id(), "/status?context=profile"].concat();
        spawn_local(async move {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct Away {
                active: bool,
                ends_at: Option<String>,
                tz: Option<String>,
            }
            let Ok(Away { active: true, ends_at: Some(ends), tz: Some(tz) }) = api::get::<Away>(&path).await else {
                return;
            };
            // The last day they are away is the one before the moment it ends, where they are.
            let last = js_sys::Date::new(&JsValue::from_f64(js_sys::Date::new(&ends.into()).get_time() - 1.0));
            let Some(date) = written(&last, &[("day", "numeric"), ("month", "short"), ("timeZone", &tz)]) else {
                return;
            };
            let words = use_t("away-message").with("away-until", "Away until {{date}}", &[("date", &date)]);
            line.set_text_content(Some(&words));
            let _ = line.remove_attribute("hidden");
        });
    }
}

fn person_id() -> String {
    person().map(|p| p.id).unwrap_or_default()
}

fn here_owned(page: &web_sys::Document, selector: &str) -> Option<Element> {
    page.query_selector(selector).ok().flatten()
}

/// `Intl.DateTimeFormat` in the page's language. None for a time zone the browser does not know.
fn written(at: &js_sys::Date, options: &[(&str, &str)]) -> Option<String> {
    let lang = document().document_element()?.get_attribute("lang")?;
    let with = js_sys::Object::new();
    for (name, value) in options {
        let _ = js_sys::Reflect::set(&with, &(*name).into(), &(*value).into());
    }
    let call = js_sys::Reflect::get(at, &"toLocaleString".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
    call.call2(at, &lang.into(), &with).ok()?.as_string()
}

fn local_time(person: &Person) {
    let Some(place) = here(person, "[data-zone]") else { return };
    let zone = place.get_attribute("data-zone").unwrap_or_default();
    let now = js_sys::Date::new_0();
    let Some(time) = written(&now, &[("hour", "numeric"), ("minute", "2-digit"), ("timeZone", &zone)]) else { return };
    let words = use_t("f-profile-plus")
        .with("local-time", "It's {{time}} for {{name}}", &[("time", &time), ("name", &person.name)])
        .into_owned();
    place.set_text_content(Some(&words));
    let _ = place.remove_attribute("hidden");
}

/// One sound at a time, fetched when it is asked for.
fn play(button: Element) {
    let url = button.get_attribute("data-audio").unwrap_or_default();
    if url.is_empty() {
        // No preview clip: Spotify's own player, loaded on this press.
        let id = button.get_attribute("data-spotify").unwrap_or_default();
        if !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return;
        }
        let frame = [
            r#"<iframe class="pass-embed" height="80" loading="lazy" allow="encrypted-media" title=""#,
            &esc(&button.get_attribute("title").unwrap_or_default()),
            r#"" src="https://open.spotify.com/embed/track/"#,
            &id,
            r#""></iframe>"#,
        ]
        .concat();
        if let Some(front) = button.closest(".pass-id").ok().flatten() {
            let _ = front.insert_adjacent_html("afterend", &frame);
            button.remove();
        }
        return;
    }
    let held = AUDIO.with_borrow_mut(Option::take);
    if let Some((audio, was)) = held {
        let _ = audio.pause();
        set_attr(&was, "aria-pressed", Some("false"));
        if was == button {
            return;
        }
    }
    let Ok(audio) = HtmlAudioElement::new_with_src(&url) else { return };
    let ended = button.clone();
    listen(&audio, "ended", false, move |_| {
        AUDIO.with_borrow_mut(Option::take);
        set_attr(&ended, "aria-pressed", Some("false"));
    });
    let _ = audio.play();
    set_attr(&button, "aria-pressed", Some("true"));
    AUDIO.with_borrow_mut(|held| *held = Some((audio, button)));
}

// The acts.

/// Adds to the followers shown.
fn counted(person: &Person, by: i64) {
    if let Some(count) = here(person, ".pass-stats .pass-count b") {
        let n = count.text_content().and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
        count.set_text_content(Some(&(n + by).max(0).to_string()));
    }
}

fn followed(button: &Element, on: bool) {
    set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    set_attr(button, "data-variant", Some(if on { "default" } else { "primary" }));
    let class = if on { crate::ui::Variant::Default } else { crate::ui::Variant::Primary };
    set_attr(button, "class", Some(class.class(crate::ui::Size::Default)));
    button.set_text_content(button.get_attribute(if on { "data-on" } else { "data-off" }).as_deref());
}

fn follow(person: &Person, button: Element) {
    if button.has_attribute("data-busy") {
        return;
    }
    set_attr(&button, "data-busy", Some(""));
    let was = button.get_attribute("aria-pressed").as_deref() == Some("true");
    followed(&button, !was);
    counted(person, if was { -1 } else { 1 });
    let person = person.clone();
    spawn_local(async move {
        let path = ["/api/profile/", &person.id, "/follow"].concat();
        if let Err(error) = api::act::<serde::de::IgnoredAny>("POST", &path).await {
            followed(&button, was);
            counted(&person, if was { 1 } else { -1 });
            refused(&error, use_t("errors").s("generic", "Something went wrong"));
        }
        let _ = button.remove_attribute("data-busy");
    });
}

fn message(person: &Person, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    let alert = here(person, "[data-error]");
    if let Some(alert) = &alert {
        set_attr(alert, "hidden", Some(""));
    }
    let id = person.id.clone();
    spawn_local(async move {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Sent {
            conversation_id: String,
        }
        match api::send::<Sent>("POST", "/api/messages", &json!({ "recipientId": id })).await {
            Ok(sent) => stay::go(&super::localized(&["/messages/", &sent.conversation_id].concat())),
            Err(error) => {
                if let Some(alert) = alert {
                    let words = super::post_menu::refusal(&error).unwrap_or_else(|| {
                        use_t("feed").s("failed-to-start-conversation", "Failed to start conversation").into()
                    });
                    alert.set_text_content(Some(&words));
                    let _ = alert.remove_attribute("hidden");
                }
                let _ = button.remove_attribute("disabled");
            }
        }
    });
}

fn join(person: &Person, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    let price: u64 = button.get_attribute("data-join").and_then(|p| p.parse().ok()).unwrap_or(0);
    let id = person.id.clone();
    spawn_local(async move {
        let path = ["/api/profile/", &id, "/membership"].concat();
        let t = use_t("feed");
        match api::send::<serde::de::IgnoredAny>("POST", &path, &json!({ "expectedPrice": price })).await {
            Ok(_) => {
                toast::success(t.s("membership-joined", "You're now a member! 🎉"));
                if let Some(block) = button.closest(".pass-block").ok().flatten() {
                    let words = esc(t.s("you-are-a-member", "You're a member"));
                    if let Some(said) = find::<Element>(&block, "p") {
                        said.set_inner_html(&["<b>", &words, "</b>"].concat());
                    }
                }
                button.remove();
            }
            Err(error) => {
                refused(&error, t.s("membership-failed", "Could not join"));
                // The price may have changed: the page is asked again, nothing was charged.
                if error.status == 409 {
                    stay::go(&window().location().href().unwrap_or_default());
                }
                let _ = button.remove_attribute("disabled");
            }
        }
    });
}

// The "…".

fn close_menu() {
    if let Some((held, panel)) = MENU.with_borrow_mut(Option::take) {
        panel.remove();
        drop(held);
        if let Some(button) = here_owned(&document(), "[data-pass-menu]") {
            set_attr(&button, "aria-expanded", Some("false"));
        }
    }
}

fn open_menu(person: &Person, button: Element) {
    let open = button.get_attribute("aria-expanded").as_deref() == Some("true");
    close_menu();
    if open {
        return;
    }
    let Some(template) = find::<HtmlTemplateElement>(&person.page, "template[data-pass-rows]") else { return };
    let label = template.get_attribute("data-label").unwrap_or_default();
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(&label),
        r#"" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="end" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-64 pass-panelmenu" style="top:0;left:0;visibility:hidden">"#,
        &template.inner_html(),
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = Options { side: Side::Bottom, align: Align::End, over: None, focus: true };
    let held = menu::open(panel.clone(), button.clone(), options, Rc::new(close_menu));
    set_attr(&button, "aria-expanded", Some("true"));
    let chosen = person.clone();
    let trigger = button;
    listen(&panel, "click", false, move |event| {
        let Some(row) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if row.closest("a[href]").ok().flatten().is_some() {
            return close_menu();
        }
        if let Some(act) = dom::act(&event) {
            event.stop_propagation();
            close_menu();
            choose(&chosen, &act, &trigger);
        }
    });
    later_rows(person, &panel);
    MENU.with_borrow_mut(|open| *open = Some((held, panel)));
}

/// The rows that depend on a second question: office hours, and whether builds are already asked for.
fn later_rows(person: &Person, panel: &HtmlElement) {
    if let Some(office) = find::<Element>(panel, "[data-office]") {
        let path = ["/api/office-hours/host/", &person.id, "/summary"].concat();
        spawn_local(async move {
            #[derive(Deserialize)]
            struct Summary {
                available: bool,
            }
            if api::get::<Summary>(&path).await.is_ok_and(|s| s.available) {
                let _ = office.remove_attribute("hidden");
            }
        });
    }
    if let Some(builds) = find::<Element>(panel, "[data-act='builds']") {
        let id = person.id.clone();
        spawn_local(async move {
            let on = wished(&id).await;
            set_attr(&builds, "aria-pressed", Some(if on { "true" } else { "false" }));
        });
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wish {
    entity_type: String,
    entity_id: String,
}

#[derive(Deserialize)]
struct Wishes {
    items: Vec<Wish>,
}

/// Whether the reader's wishlist names this person's builds.
async fn wished(id: &str) -> bool {
    api::get::<Wishes>("/api/wishlist")
        .await
        .is_ok_and(|list| list.items.iter().any(|w| w.entity_type == "creator_builds" && w.entity_id == id))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Target<'a> {
    target_user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    mute: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<bool>,
}

fn choose(person: &Person, act: &str, trigger: &Element) {
    let ui = use_t("c-ui");
    match act {
        "copy" => {
            let key = if person.handle.is_empty() { &person.id } else { &person.handle };
            let link = [&window().location().origin().unwrap_or_default(), "/u/", key].concat();
            let done = window().navigator().clipboard().write_text(&link);
            spawn_local(async move {
                if wasm_bindgen_futures::JsFuture::from(done).await.is_ok() {
                    toast::success(use_t("c-ui").s("copied", "Copied"));
                } else {
                    crate::islands::dialogs::copy_fallback(ui.s("copy-link-manually", "Copy this link"), &link);
                }
            });
        }
        "call" => {
            let who = super::call::Person {
                id: person.id.clone(),
                name: Some(person.name.clone()),
                image: here(person, ".pass-face img").and_then(|i| i.get_attribute("src")),
                handle: (!person.handle.is_empty()).then(|| person.handle.clone()),
            };
            spawn_local(async move {
                if let Ok(rung) = lazy::call(who).await {
                    rung.await;
                }
            });
        }
        "group" => {
            let id = person.id.clone();
            spawn_local(async move {
                let _ = lazy::group_call(id).await;
            });
        }
        "report" => {
            let id = person.id.clone();
            spawn_local(async move {
                let _ = lazy::report("user", id).await;
            });
        }
        "mute" => durations(person, trigger),
        "day" | "week" | "month" | "forever" => mute(person, Some(act.to_owned())),
        "unmute" => mute(person, None),
        "block" => block(person),
        "tip" => dialogs::tip(person),
        "gift" => dialogs::gift(person),
        "list" => dialogs::lists(person),
        "card" => dialogs::card(person),
        "impersonation" => dialogs::impersonation(person),
        "builds" => builds(person),
        _ => {}
    }
}

fn durations(person: &Person, trigger: &Element) {
    let t = use_t("timed-mutes");
    let row = |act: &str, words: &str| {
        [
            r#"<button type="button" data-menu-item="" data-slot="menu-item" role="menuitem" class="pass-row" data-act=""#,
            act,
            "\">",
            &esc(words),
            "</button>",
        ]
        .concat()
    };
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(t.s("mute-menu", "Mute this account")),
        r#"" tabindex="-1" data-slot="anchored-menu" data-state="open" class="anchored-menu surface-overlay py-1.5 w-64" style="top:0;left:0;visibility:hidden">"#,
        &row("day", t.s("mute-day", "Mute for 24 hours")),
        &row("week", t.s("mute-week", "Mute for 7 days")),
        &row("month", t.s("mute-month", "Mute for 30 days")),
        &row("forever", t.s("mute-forever", "Mute until I unmute")),
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = Options { side: Side::Bottom, align: Align::End, over: None, focus: true };
    let held = menu::open(panel.clone(), trigger.clone(), options, Rc::new(close_menu));
    let (chosen, trigger) = (person.clone(), trigger.clone());
    listen(&panel, "click", false, move |event| {
        if let Some(act) = dom::act(&event) {
            close_menu();
            choose(&chosen, &act, &trigger);
        }
    });
    MENU.with_borrow_mut(|open| *open = Some((held, panel)));
}

/// The menu's words follow what was done, so it is offered the other way next.
fn relabel(person: &Person, act: &str, to: &str, words: &str) {
    let Some(template) = find::<HtmlTemplateElement>(&person.page, "template[data-pass-rows]") else { return };
    if let Ok(Some(row)) = template.content().query_selector(&["[data-act='", act, "']"].concat()) {
        set_attr(&row, "data-act", Some(to));
        if let Ok(Some(said)) = row.query_selector("span") {
            said.set_text_content(Some(words));
        }
    }
}

fn mute(person: &Person, duration: Option<String>) {
    let person = person.clone();
    spawn_local(async move {
        let t = use_t("profile-reports");
        let mut body = json!({ "targetUserId": person.id, "mute": duration.is_some() });
        if let Some(duration) = &duration {
            body["duration"] = duration.as_str().into();
        }
        match api::send::<serde::de::IgnoredAny>("POST", "/api/moderation/mute", &body).await {
            Ok(_) => {
                let timed = use_t("timed-mutes");
                toast::success(match duration.as_deref() {
                    Some("day") => timed.s("toast-muted-day", "Muted for 24 hours."),
                    Some("week") => timed.s("toast-muted-week", "Muted for 7 days."),
                    Some("month") => timed.s("toast-muted-month", "Muted for 30 days."),
                    Some(_) => timed.s("toast-muted-forever", "Muted until you unmute."),
                    None => t.s("unmuted", "Unmuted"),
                });
                if duration.is_some() {
                    relabel(&person, "mute", "unmute", t.s("unmute", "Unmute"));
                } else {
                    relabel(&person, "unmute", "mute", t.s("mute", "Mute"));
                }
            }
            Err(error) => refused(
                &error,
                if duration.is_some() {
                    t.s("mute-error", "Could not mute this account")
                } else {
                    t.s("unmute-error", "Could not unmute this account")
                },
            ),
        }
    });
}

fn block(person: &Person) {
    let person = person.clone();
    spawn_local(async move {
        let t = use_t("profile-reports");
        let blocking = !person.page.has_attribute("data-blocked");
        if blocking {
            let who = if person.handle.is_empty() { person.name.clone() } else { ["@", &person.handle].concat() };
            let question = crate::islands::dialogs::Confirm {
                title: t.with("block-confirm-title", "Block {{who}}?", &[("who", &who)]).into_owned(),
                description: Some(
                    t.s(
                        "block-confirm-description",
                        "You will not see their posts and they will not see yours. Any follow between you is removed.",
                    )
                    .into(),
                ),
                confirm_label: Some(t.s("block", "Block").into()),
                cancel_label: None,
                danger: true,
            };
            let Ok(agreed) = lazy::confirm(question).await else { return };
            if !agreed.await {
                return;
            }
        }
        let body = Target { target_user_id: &person.id, mute: None, block: Some(blocking) };
        match api::send::<serde::de::IgnoredAny>("POST", "/api/moderation/block", &body).await {
            Ok(_) => {
                set_attr(&person.page, "data-blocked", blocking.then_some(""));
                relabel(
                    &person,
                    "block",
                    "block",
                    if blocking { t.s("unblock", "Unblock") } else { t.s("block", "Block") },
                );
                if blocking && let Some(button) = here(&person, "[data-follow][aria-pressed='true']") {
                    followed(&button, false);
                    counted(&person, -1);
                }
                toast::success(if blocking {
                    t.s("blocked", "Account blocked")
                } else {
                    t.s("unblocked", "Account unblocked")
                });
            }
            Err(error) => refused(
                &error,
                if blocking {
                    t.s("block-error", "Could not block this account")
                } else {
                    t.s("unblock-error", "Could not unblock this account")
                },
            ),
        }
    });
}

fn builds(person: &Person) {
    let id = person.id.clone();
    spawn_local(async move {
        let t = use_t("c-wishlist");
        let on = wished(&id).await;
        let method = if on { "DELETE" } else { "POST" };
        let body = json!({ "entityType": "creator_builds", "entityId": id });
        match api::send::<serde::de::IgnoredAny>(method, "/api/wishlist", &body).await {
            Ok(_) if !on => {
                toast::success(t.s("added", "Added to wishlist"));
            }
            Ok(_) => {}
            Err(error) => refused(&error, t.s("error", "Couldn't update your wishlist")),
        }
    });
}

// What arrives later.

/// The next posts, asked as the end of the list comes near.
fn rows(person: &Person) {
    let Some(more) = here(person, "[data-more]") else { return };
    let busy = Rc::new(std::cell::Cell::new(false));
    let held = person.clone();
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            let near = entries.iter().any(|e| e.unchecked_into::<IntersectionObserverEntry>().is_intersecting());
            if !near || busy.replace(true) {
                return;
            }
            let Some(more) = here(&held, "[data-more]") else { return };
            let Some(list) = here(&held, "[data-rows]") else { return };
            let cursor = more.get_attribute("data-more").unwrap_or_default();
            let of = more.get_attribute("data-of").unwrap_or_default();
            let under = all::<Element>(&list, ".pass-period").last().and_then(|e| e.text_content()).unwrap_or_default();
            let path = [
                "/api/rs/profile-rows?id=",
                &held.id,
                "&of=",
                &of,
                "&cursor=",
                &String::from(js_sys::encode_uri_component(&cursor)),
                "&heading=",
                &String::from(js_sys::encode_uri_component(&under)),
            ]
            .concat();
            let (busy, observer) = (busy.clone(), observer.clone());
            spawn_local(async move {
                let Ok(html) = api::part(&path).await else {
                    // Asked again in a while: the end is far off, and may stay as near as it is.
                    let again = move || {
                        busy.set(false);
                        observer.unobserve(&more);
                        observer.observe(&more);
                    };
                    set_timeout(again, Duration::from_secs(4));
                    return;
                };
                let Some(holder) = document().create_element("div").ok() else { return };
                holder.set_inner_html(&html);
                if let Some(rows) = find::<Element>(&holder, "[data-rows]") {
                    ahead::pour(&list, &ahead::children(&rows), || true).await;
                }
                match find::<Element>(&holder, "[data-next]").and_then(|n| n.get_attribute("data-next")) {
                    Some(next) => {
                        set_attr(&more, "data-more", Some(&next));
                        busy.set(false);
                        // Still in view: watched afresh, it says so again.
                        observer.unobserve(&more);
                        observer.observe(&more);
                    }
                    None => {
                        observer.disconnect();
                        more.set_class_name("pass-end");
                        more.set_text_content(Some(use_t("feed").s("reached-the-end", "You've reached the end")));
                    }
                }
            });
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(ahead::PAGE);
    let Ok(observer) = IntersectionObserver::new_with_options(seen.as_ref().unchecked_ref(), &options) else { return };
    ahead::opened(move || observer.observe(&more));
    seen.forget();
}

// Kudos.

fn kudos(person: &Person, cursor: Option<String>) {
    let Some(panel) = here(person, "[data-panel='kudos']") else { return };
    let mut path = ["/api/rs/profile-kudos?id=", &person.id].concat();
    if let Some(cursor) = &cursor {
        path.push_str("&cursor=");
        path.push_str(&String::from(js_sys::encode_uri_component(cursor)));
    }
    let person = person.clone();
    spawn_local(async move {
        let Ok(html) = api::part(&path).await else {
            toast::error(use_t("f-gifting").s("kudos-error", "Couldn't send kudos right now"));
            return;
        };
        if cursor.is_none() {
            panel.set_inner_html(&html);
            let _ = panel.remove_attribute("aria-busy");
            return;
        }
        let Some(holder) = document().create_element("div").ok() else { return };
        holder.set_inner_html(&html);
        if let (Some(list), Some(new)) = (here(&person, ".pass-kudos"), find::<Element>(&holder, ".pass-kudos")) {
            let _ = list.insert_adjacent_html("beforeend", &new.inner_html());
        }
        if let Some(more) = find::<Element>(&holder, "[data-kudos-more]") {
            let _ = panel.append_child(&more);
        }
    });
}

fn give(person: &Person) {
    let Some(form) = here(person, "[data-give]") else { return };
    let reason = find::<HtmlTextAreaElement>(&form, "textarea").map(|a| a.value()).unwrap_or_default();
    let reason = reason.trim().to_owned();
    if reason.chars().count() < 3 || form.has_attribute("data-busy") {
        return;
    }
    set_attr(&form, "data-busy", Some(""));
    let person = person.clone();
    spawn_local(async move {
        let t = use_t("f-gifting");
        let path = ["/api/profile/", &person.id, "/kudos"].concat();
        match api::send::<serde::de::IgnoredAny>("POST", &path, &json!({ "reason": reason })).await {
            Ok(_) => {
                toast::success(t.s("kudos-sent", "Kudos sent"));
                kudos(&person, None);
            }
            Err(error) => {
                refused(&error, t.s("kudos-error", "Couldn't send kudos right now"));
                let _ = form.remove_attribute("data-busy");
            }
        }
    });
}

fn unkudo(person: &Person, button: &Element) {
    let Some(row) = button.closest("[data-kudo]").ok().flatten() else { return };
    let path = ["/api/kudos/", &row.get_attribute("data-kudo").unwrap_or_default()].concat();
    let _ = person;
    spawn_local(async move {
        if api::act::<serde::de::IgnoredAny>("DELETE", &path).await.is_ok() {
            row.remove();
        }
    });
}
