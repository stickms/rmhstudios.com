//! A community's page for a member (`CommunityColumn.tsx`, `CommunityPlusBody.tsx`): Join, Members and More, the
//! announcements, the flair of a new post, the public log, the offer of ownership, the questions a new member is asked
//! and the voice room.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement};

use super::compose::popover::{Menu, Popover};
use super::dom::{all, esc, find, set_attr};
use super::lazy::PostAsk;
use super::post_menu::Subject;
use super::{api, lazy, listen, stay};
use crate::address::segment;
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

#[derive(Clone)]
struct Page {
    root: Element,
    slug: String,
    id: String,
    name: String,
    joined: bool,
    menu: Popover,
}

impl Page {
    fn api(&self, rest: &str) -> String {
        ["/api/communities/", &segment(&self.slug), rest].concat()
    }
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-community-page]") else { return };
    let attr = |name: &str| root.get_attribute(name).unwrap_or_default();
    let page = Page {
        slug: attr("data-community-page"),
        id: attr("data-community-id"),
        name: attr("data-name"),
        joined: root.has_attribute("data-joined"),
        menu: Popover::default(),
        root: root.clone(),
    };
    until(&root);
    // A post written here is read back with the page.
    listen(&document(), "rmh:posted", false, |_| reload());
    let held = page.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    if page.joined {
        onboard(&page);
        voice(&page);
    }
}

/// The day or time a timeout ends, in the reader's own zone.
fn until(root: &Element) {
    let Some(line) = find::<Element>(root, "[data-until]") else { return };
    let (Some(at), Some(words)) = (line.get_attribute("data-until"), line.get_attribute("data-words")) else { return };
    let Ok(at) = at.parse::<f64>() else { return };
    let date = js_sys::Date::new(&at.into());
    let language = document().document_element().and_then(|e| e.get_attribute("lang")).unwrap_or_else(|| "en".into());
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"medium".into());
    if line.has_attribute("data-time") {
        let _ = js_sys::Reflect::set(&options, &"timeStyle".into(), &"short".into());
    }
    let said = String::from(date.to_locale_string(&language, &options));
    line.set_text_content(Some(&words.replace("{{date}}", &said)));
}

fn reload() {
    let location = window().location();
    let path = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
    stay::go(&path);
}

fn click(page: &Page, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Ok(Some(button)) = target.closest("[data-act]") else { return };
    let act = button.get_attribute("data-act").unwrap_or_default();
    let id = button.get_attribute("data-id").unwrap_or_default();
    match act.as_str() {
        "join" => join(page, button),
        "members" => members(page),
        "more" => more(page, &button),
        "moderate" => moderate(page),
        "announce" => announce(page),
        "unannounce" => unannounce(page, button, id),
        "pick-flair" => pick_flair(&page.root, &button, &id),
        "follow-flair" => follow_flair(page, button, id),
        "modlog" => mod_log(page),
        "accept" => handover(page, button, true),
        "decline" => handover(page, button, false),
        _ => {}
    }
}

/// A site admin's remove or edit. A community that is gone leaves for the directory.
fn moderate(page: &Page) {
    let subject = Subject { kind: "community", id: page.id.clone(), removed: false };
    let about = page.root.get_attribute("data-about").unwrap_or_default();
    let words = [&page.name, "\n", &about].concat();
    let done: Box<dyn Fn(&str)> = Box::new(|action| {
        if action == "remove" {
            stay::go(&super::localized("/communities"));
        } else {
            reload();
        }
    });
    spawn_local(async move {
        let _ = lazy::post_ask(PostAsk::Moderate(subject, words, done)).await;
    });
}

fn failed(error: api::ApiError, fallback: &str) {
    toast::error(error.message.unwrap_or_else(|| fallback.to_owned()));
}

/// Both buttons of a dialog wait while the answer is on its way.
fn busy(dialog: &Dialog, on: bool) {
    for button in all::<Element>(dialog.content(), "[data-slot=button]") {
        set_attr(&button, "disabled", on.then_some(""));
    }
}

fn button(act: &str, variant: Variant, size: Size, label: &str, attrs: &str) -> String {
    let (name, sized) = (variant.name(), if matches!(size, Size::Sm) { "sm" } else { "default" });
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        name,
        r#"" data-size=""#,
        sized,
        r#"" class=""#,
        variant.class(size),
        r#"" data-act=""#,
        act,
        "\"",
        attrs,
        ">",
        &esc(label),
        "</button>",
    ]
    .concat()
}

fn heading(title: &str, described: &str) -> String {
    let described = match described {
        "" => String::new(),
        words => [r#"<p data-dialog-description class="text-sm text-site-text-muted">"#, &esc(words), "</p>"].concat(),
    };
    [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-slot="dialog-title" class="t-heading">"#,
        &esc(title),
        "</h2>",
        &described,
        "</div>",
    ]
    .concat()
}

async fn open(class: &'static str, described: bool, html: String) -> Option<Dialog> {
    let look = Look { described, ..Look::new(class) };
    lazy::dialog(look, html, Box::new(|| {})).await.ok().flatten()
}

// ---- Joining --------------------------------------------------------------------------------------------------------

#[derive(Deserialize, Clone)]
struct Rule {
    position: u32,
    title: String,
    description: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rules {
    require_agreement: bool,
    rules: Vec<Rule>,
}

/// The numbered list, a description opening under its title.
fn rules_list(rules: &[Rule], class: &str) -> String {
    let rows: String = rules
        .iter()
        .map(|rule| {
            let number = rule.position.to_string();
            match &rule.description {
                Some(text) if !text.is_empty() => [
                    r#"<li class="border-b border-(--lq-rule) last:border-b-0"><details><summary class="flex min-h-9 cursor-pointer items-center gap-2 py-2 pointer-coarse:min-h-11"><span class="t-meta w-5 shrink-0">"#,
                    &number,
                    r#"</span><span class="t-body min-w-0 flex-1 text-site-text" dir="auto">"#,
                    &esc(&rule.title),
                    r#"</span></summary><p dir="auto" class="t-body ps-7 pb-3 text-site-text-muted">"#,
                    &esc(text),
                    "</p></details></li>",
                ]
                .concat(),
                _ => [
                    r#"<li class="flex min-h-9 items-center gap-2 border-b border-(--lq-rule) py-2 last:border-b-0"><span class="t-meta w-5 shrink-0">"#,
                    &number,
                    r#"</span><span class="t-body min-w-0 flex-1 text-site-text" dir="auto">"#,
                    &esc(&rule.title),
                    "</span></li>",
                ]
                .concat(),
            }
        })
        .collect();
    [r#"<ol class="flex flex-col "#, class, "\">", &rows, "</ol>"].concat()
}

fn join(page: &Page, pressed: Element) {
    let page = page.clone();
    set_attr(&pressed, "disabled", Some(""));
    spawn_local(async move {
        if !page.joined {
            // Rules unavailable: try the join; the server still enforces agreement.
            if let Ok(rules) = api::get::<Rules>(&page.api("/rules")).await
                && rules.require_agreement
                && !rules.rules.is_empty()
            {
                set_attr(&pressed, "disabled", None);
                return agree(&page, pressed, rules.rules).await;
            }
        }
        commit_join(&page, &pressed, false).await;
    });
}

async fn commit_join(page: &Page, pressed: &Element, accept: bool) {
    let t = use_t("feed");
    let will = !page.joined;
    let label = |joined: bool| if joined { t.s("joined", "Joined") } else { t.s("join", "Join") };
    set_attr(pressed, "disabled", Some(""));
    pressed.set_text_content(Some(label(will)));
    set_attr(pressed, "aria-pressed", Some(if will { "true" } else { "false" }));
    let body = if accept { json!({ "acceptRules": true }) } else { json!({}) };
    match api::send::<Value>("POST", &page.api("/join"), &body).await {
        // Joining unlocks the composer and what else only a member has.
        Ok(_) => reload(),
        Err(error) => {
            pressed.set_text_content(Some(label(page.joined)));
            set_attr(pressed, "aria-pressed", Some(if page.joined { "true" } else { "false" }));
            set_attr(pressed, "disabled", None);
            failed(error, t.s("could-not-update-membership", "Could not update membership"));
        }
    }
}

async fn agree(page: &Page, pressed: Element, rules: Vec<Rule>) {
    let t = use_t("community-rules");
    let title = t.with("agree-title", "Join {{name}}", &[("name", &page.name)]).into_owned();
    let html = [
        heading(&title, t.s("agree-description", "This community asks every member to read its rules first.")),
        rules_list(&rules, "max-h-[50vh] overflow-y-auto"),
        [
            r#"<label class="t-body flex min-h-11 cursor-pointer items-center gap-3 text-site-text"><input type="checkbox" class="cp-check" data-agree><span>"#,
            &esc(t.s("agree-label", "I have read the rules")),
            "</span></label>",
        ]
        .concat(),
        [
            r#"<div class=""#,
            dialog::FOOTER,
            "\">",
            &button("dismiss", Variant::Ghost, Size::Default, t.s("agree-cancel", "Cancel"), ""),
            &button("agree", Variant::Primary, Size::Default, t.s("agree-join", "Join"), " disabled"),
            "</div>",
        ]
        .concat(),
    ]
    .concat();
    let Some(dialog) = open(dialog::SM_MD, true, html).await else { return };
    let own = dialog.clone();
    let _ = lazy::dialog_on(
        dialog.clone(),
        "change",
        Box::new(move |_, _| {
            let on = find::<HtmlInputElement>(own.content(), "[data-agree]").is_some_and(|b| b.checked());
            if let Some(agree) = find::<Element>(own.content(), "[data-act=agree]") {
                set_attr(&agree, "disabled", (!on).then_some(""));
            }
        }),
    )
    .await;
    let (page, own) = (page.clone(), dialog.clone());
    let _ = lazy::dialog_on(
        dialog,
        "click",
        Box::new(move |_, event| {
            if super::dom::act(&event).as_deref() != Some("agree") {
                return;
            }
            let (page, pressed, own) = (page.clone(), pressed.clone(), own.clone());
            spawn_local(async move {
                let _ = lazy::dialog_close(own).await;
                commit_join(&page, &pressed, true).await;
            });
        }),
    )
    .await;
}

// ---- Announcements --------------------------------------------------------------------------------------------------

fn announce(page: &Page) {
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("feed");
        let html = [
            heading(t.s("post-announcement-title", "Post an announcement"), ""),
            [
                r#"<textarea aria-label=""#,
                &esc(t.s("field-announcement", "Announcement")),
                r#"" maxlength="2000" rows="4" class="surface-field w-full rounded-site-sm border px-3 py-2 text-base text-site-text placeholder:text-site-text-muted sm:text-sm" placeholder=""#,
                &esc(t.s("announcement-placeholder", "Share an update with the community…")),
                r#""></textarea><div class=""#,
                dialog::FOOTER,
                "\">",
                &button("dismiss", Variant::Ghost, Size::Default, t.s("cancel-button", "Cancel"), ""),
                &button("post", Variant::Default, Size::Default, t.s("post-button", "Post"), " disabled"),
                "</div>",
            ]
            .concat(),
        ]
        .concat();
        let Some(dialog) = open(dialog::SM_MD, false, html).await else { return };
        let text = |dialog: &Dialog| {
            find::<web_sys::HtmlTextAreaElement>(dialog.content(), "textarea")
                .map(|field| field.value().trim().to_owned())
                .unwrap_or_default()
        };
        let own = dialog.clone();
        let _ = lazy::dialog_on(
            dialog.clone(),
            "input",
            Box::new(move |_, _| {
                if let Some(post) = find::<Element>(own.content(), "[data-act=post]") {
                    set_attr(&post, "disabled", text(&own).is_empty().then_some(""));
                }
            }),
        )
        .await;
        let own = dialog.clone();
        let _ = lazy::dialog_on(
            dialog,
            "click",
            Box::new(move |_, event| {
                if super::dom::act(&event).as_deref() != Some("post") {
                    return;
                }
                let body = json!({ "body": text(&own) });
                let (page, own) = (page.clone(), own.clone());
                busy(&own, true);
                spawn_local(async move {
                    let t = use_t("feed");
                    match api::send::<IgnoredAny>("POST", &page.api("/announcements"), &body).await {
                        Ok(_) => {
                            let _ = lazy::dialog_close(own).await;
                            reload();
                        }
                        Err(error) => {
                            busy(&own, false);
                            failed(error, t.s("could-not-post", "Could not post"));
                        }
                    }
                });
            }),
        )
        .await;
    });
}

fn unannounce(page: &Page, pressed: Element, id: String) {
    let path = page.api(&["/announcements/", &segment(&id)].concat());
    set_attr(&pressed, "disabled", Some(""));
    spawn_local(async move {
        match api::act::<IgnoredAny>("DELETE", &path).await {
            Ok(_) => {
                if let Ok(Some(row)) = pressed.closest("li") {
                    row.remove();
                }
            }
            Err(_) => {
                set_attr(&pressed, "disabled", None);
                toast::error(use_t("feed").s("could-not-delete", "Could not delete"));
            }
        }
    });
}

// ---- Flairs ---------------------------------------------------------------------------------------------------------

/// One flair, or none, for the post being written.
fn pick_flair(root: &Element, pressed: &Element, id: &str) {
    let Some(area) = find::<Element>(root, "[data-community-compose]") else { return };
    let on = pressed.get_attribute("aria-pressed").as_deref() != Some("true");
    for chip in all::<Element>(&area, "[data-act=pick-flair]") {
        set_attr(&chip, "aria-pressed", Some("false"));
    }
    set_attr(pressed, "aria-pressed", Some(if on { "true" } else { "false" }));
    set_attr(&area, "data-flair", on.then_some(id));
}

fn follow_flair(page: &Page, pressed: Element, id: String) {
    let mut ids: Vec<String> =
        pressed.get_attribute("data-followed").and_then(|list| serde_json::from_str(&list).ok()).unwrap_or_default();
    let following = ids.contains(&id);
    if following {
        ids.retain(|had| *had != id);
    } else {
        ids.push(id);
    }
    let path = page.api("/flair-follows");
    set_attr(&pressed, "disabled", Some(""));
    spawn_local(async move {
        let sent = api::send::<IgnoredAny>("PUT", &path, &json!({ "flairIds": ids })).await;
        set_attr(&pressed, "disabled", None);
        if sent.is_ok() {
            let words = if following { "data-say-off" } else { "data-say-on" };
            pressed.set_text_content(pressed.get_attribute(words).as_deref());
            set_attr(&pressed, "data-followed", serde_json::to_string(&ids).ok().as_deref());
        }
    });
}

// ---- The More menu --------------------------------------------------------------------------------------------------

const ROW: &str = "flex w-full min-h-9 pointer-coarse:min-h-11 items-center gap-2 rounded-site-sm px-3 text-start \
    text-sm text-site-text hover:bg-site-surface-hover";

#[derive(Deserialize)]
struct Watch {
    level: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Alerts {
    level: String,
    #[serde(default)]
    too_large: bool,
}

fn item(tag: &str, icon: Icon, label: &str, attrs: &str, checked: Option<bool>) -> String {
    let role = match checked {
        Some(true) => r#" role="menuitemradio" aria-checked="true""#,
        Some(false) => r#" role="menuitemradio" aria-checked="false""#,
        None => r#" role="menuitem""#,
    };
    let mark =
        if checked == Some(true) { markup(Icon::Check, "h-4 w-4 shrink-0 text-site-accent") } else { String::new() };
    [
        "<",
        tag,
        r#" data-menu-item="" data-slot="menu-item""#,
        role,
        " class=\"",
        ROW,
        "\"",
        attrs,
        ">",
        &markup(icon, "h-4 w-4 shrink-0 text-site-text-muted"),
        r#"<span class="min-w-0 flex-1 truncate">"#,
        &esc(label),
        "</span>",
        &mark,
        "</",
        tag,
        ">",
    ]
    .concat()
}

fn label(words: &str) -> String {
    [r#"<p class="t-label px-3 pt-2 pb-1">"#, &esc(words), "</p>"].concat()
}

fn menu_rows(page: &Page, watch: Option<&str>, alerts: Option<&Alerts>) -> String {
    let mut rows = String::new();
    if page.joined {
        let calendar = use_t("f-calendar").s("find-a-time", "Find a time");
        let to = super::localized("/when");
        let href = [" href=\"", &to, "?communityId=", &segment(&page.id), "\""].concat();
        rows.push_str(&item("a", Icon::CalendarCheck, calendar, &href, None));
    }
    if let Some(watch) = watch {
        let t = use_t("f-discovery");
        rows.push_str(&label(t.s("watch-label", "Watch level")));
        for (level, icon, key, english) in [
            ("nothing", Icon::EyeOff, "watch-nothing", "Not watching"),
            ("important", Icon::Eye, "watch-important", "Important only"),
            ("all", Icon::Eye, "watch-all", "Everything"),
        ] {
            let attrs = [r#" type="button" data-watch=""#, level, "\""].concat();
            rows.push_str(&item("button", icon, t.s(key, english), &attrs, Some(watch == level)));
        }
    }
    if let Some(alerts) = alerts {
        let t = use_t("community-alerts");
        rows.push_str(&label(t.s("menu-label", "Post alerts")));
        for (level, icon, key, english) in
            [("off", Icon::BellOff, "level-off", "Off"), ("all", Icon::Bell, "level-all", "All new posts")]
        {
            let attrs = [r#" type="button" data-alerts=""#, level, "\""].concat();
            rows.push_str(&item("button", icon, t.s(key, english), &attrs, Some(alerts.level == level)));
        }
        if alerts.too_large {
            let words = t.s("too-large", "This community is too large to alert for every post. Use the feed.");
            rows.push_str(&[r#"<p class="t-meta px-3 py-1">"#, &esc(words), "</p>"].concat());
        }
    }
    if let Some(feed) = page.root.get_attribute("data-rss") {
        let attrs = [" href=\"", &esc(&feed), "\" data-native=\"\""].concat();
        rows.push_str(&item("a", Icon::Rss, "RSS", &attrs, None));
    }
    rows
}

fn more(page: &Page, anchor: &Element) {
    if page.menu.is_open() {
        page.menu.close();
        return set_attr(anchor, "aria-expanded", Some("false"));
    }
    let (page, anchor) = (page.clone(), anchor.clone());
    spawn_local(async move {
        let (mut watch, mut alerts) = (None, None);
        if page.joined {
            let query = ["/api/discovery/watch?kind=community&targetId=", &segment(&page.id)].concat();
            watch = api::get::<Watch>(&query).await.ok().map(|w| w.level);
            alerts = api::get::<Alerts>(&page.api("/alerts")).await.ok();
        }
        let t = use_t("feed");
        let label = t.s("community-more", "More for this community");
        let spec = Menu { role: "menu", label, class: "w-64 p-1", side: Side::Bottom, align: Align::End, focus: true };
        let rows = menu_rows(&page, watch.as_deref(), alerts.as_ref());
        let Some(panel) = page.menu.open(&anchor, &spec, &rows) else { return };
        set_attr(&anchor, "aria-expanded", Some("true"));
        let shut = {
            let (menu, anchor) = (page.menu.clone(), anchor.clone());
            move || {
                set_attr(&anchor, "aria-expanded", Some("false"));
                menu.close();
            }
        };
        let held = page.clone();
        let listener = super::dom::on(&panel, "click", move |event| {
            let Some(row) = event
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .and_then(|t| t.closest("[data-menu-item]").ok().flatten())
            else {
                return;
            };
            if let Some(level) = row.get_attribute("data-watch") {
                let body = json!({ "kind": "community", "targetId": held.id, "level": level });
                spawn_local(async move {
                    if api::send::<IgnoredAny>("PUT", "/api/discovery/watch", &body).await.is_err() {
                        toast::error(use_t("f-discovery").s("watch-failed", "Could not change your watch setting."));
                    }
                });
            }
            if let Some(level) = row.get_attribute("data-alerts") {
                let path = held.api("/alerts");
                spawn_local(async move {
                    if api::send::<IgnoredAny>("PUT", &path, &json!({ "level": level })).await.is_err() {
                        let t = use_t("community-alerts");
                        toast::error(t.s("save-failed", "Could not change your post alerts."));
                    }
                });
            }
            shut();
        });
        page.menu.listen([listener]);
    });
}

// ---- Members --------------------------------------------------------------------------------------------------------

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Person {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    role: String,
}

impl Person {
    fn called(&self) -> String {
        self.name
            .clone()
            .or_else(|| self.handle.as_ref().map(|handle| ["@", handle].concat()))
            .unwrap_or_else(|| use_t("feed").s("someone", "Someone").to_owned())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Roster {
    members: Vec<Person>,
    viewer_role: Option<String>,
    created_by_id: Option<String>,
}

#[derive(Default)]
struct Held {
    members: Vec<Person>,
    viewer: Option<String>,
    role: String,
    owner: String,
    /// Who is timed out, and until when as the reader writes it.
    out: HashMap<String, String>,
    notes: HashMap<String, u64>,
}

impl Held {
    fn moderates(&self) -> bool {
        matches!(self.role.as_str(), "ADMIN" | "MOD")
    }
}

fn icon_button(act: &str, id: &str, icon: Icon, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class=""#,
        Variant::Ghost.class(Size::IconSm),
        r#"" data-act=""#,
        act,
        r#"" data-id=""#,
        &esc(id),
        r#"" aria-label=""#,
        &esc(label),
        r#"" title=""#,
        &esc(label),
        "\">",
        &markup(icon, ""),
        "</button>",
    ]
    .concat()
}

fn roster(held: &Held) -> String {
    let t = use_t("feed");
    let rows: String = held
        .members
        .iter()
        .map(|m| {
            let admin = held.role == "ADMIN";
            let owner = m.id == held.owner;
            let touch = held.moderates() && !owner && Some(&m.id) != held.viewer.as_ref() && m.role != "ADMIN";
            // Moderators manage members; only the owner demotes or removes a moderator.
            let alter = touch && (admin || m.role == "MEMBER");
            let role = match m.role.as_str() {
                "ADMIN" => t.s("role-owner", "Owner"),
                "MOD" => t.s("role-mod", "Mod"),
                _ => t.s("role-member", "Member"),
            };
            let image = m.image.as_deref().filter(|i| !i.is_empty()).unwrap_or("/images/social/default_avatar.png");
            let mut buttons = String::new();
            if held.moderates() {
                let count = held.notes.get(&m.id).copied().unwrap_or_default() as usize;
                let n = use_t("community-notes");
                let words = n
                    .count("notes-button", "Notes ({{count}})", "Notes ({{count}})", count)
                    .replace("{{count}}", &count.to_string());
                let named = n
                    .count("notes-aria", "Notes about {{name}}: {{count}}", "Notes about {{name}}: {{count}}", count)
                    .replace("{{name}}", &m.called())
                    .replace("{{count}}", &count.to_string());
                let attrs = [r#" data-id=""#, &esc(&m.id), r#"" aria-label=""#, &esc(&named), "\""].concat();
                buttons.push_str(&button("notes", Variant::Ghost, Size::Sm, &words, &attrs));
            }
            if alter {
                let words = use_t("community-bans")
                    .with("menu-label", "Moderation actions for {{name}}", &[("name", &m.called())])
                    .into_owned();
                buttons.push_str(&icon_button("sanction", &m.id, Icon::Ellipsis, &words));
                let (icon, words) = if m.role == "MOD" {
                    (Icon::ShieldOff, t.s("remove-mod", "Remove mod"))
                } else {
                    (Icon::Shield, t.s("make-mod", "Make mod"))
                };
                buttons.push_str(&icon_button("role", &m.id, icon, words));
            }
            if touch && (m.role == "MEMBER" || admin) {
                buttons.push_str(&icon_button("kick", &m.id, Icon::UserX, t.s("remove-member", "Remove")));
            }
            let out = held.out.get(&m.id).map(|date| {
                let words = use_t("community-bans").with("timed-out-until", "Timed out until {{date}}", &[("date", date)]);
                [r#"<p class="t-meta">"#, &esc(&words), "</p>"].concat()
            });
            [
                r#"<li class="flex flex-wrap items-center gap-3 py-2.5"><img alt="" width="32" height="32" class="size-8 rounded-full object-cover" src=""#,
                &esc(image),
                r#""><div class="min-w-0 flex-1"><p class="truncate text-sm font-medium text-site-text" dir="auto">"#,
                &esc(&m.called()),
                r#"</p><p class="text-xs text-site-text-muted">"#,
                role,
                "</p>",
                &out.unwrap_or_default(),
                "</div>",
                &buttons,
                "</li>",
            ]
            .concat()
        })
        .collect();
    [r#"<ul class="max-h-[60vh] divide-y divide-(--lq-rule) overflow-y-auto" data-roster>"#, &rows, "</ul>"].concat()
}

fn draw_roster(dialog: &Dialog, held: &Held) {
    if let Some(there) = find::<Element>(dialog.content(), "[data-roster]") {
        there.set_outer_html(&roster(held));
    }
}

/// Timeouts and note counts, for moderators; the roster works without them.
async fn extras(page: &Page, held: &Rc<RefCell<Held>>) {
    #[derive(Deserialize)]
    struct Who {
        id: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Sanction {
        kind: String,
        ends_at: Option<String>,
        member: Option<Who>,
    }
    #[derive(Deserialize)]
    struct Sanctions {
        sanctions: Vec<Sanction>,
    }
    #[derive(Deserialize)]
    struct Counts {
        counts: HashMap<String, u64>,
    }
    if !held.borrow().moderates() {
        return;
    }
    if let Ok(found) = api::get::<Sanctions>(&page.api("/bans?status=active")).await {
        let language =
            document().document_element().and_then(|e| e.get_attribute("lang")).unwrap_or_else(|| "en".into());
        let out = found.sanctions.into_iter().filter(|s| s.kind == "timeout").filter_map(|s| {
            let at = js_sys::Date::new(&s.ends_at?.into());
            Some((s.member?.id, String::from(at.to_locale_string(&language, &js_sys::Object::new()))))
        });
        held.borrow_mut().out = out.collect();
    }
    let ids: Vec<String> = held.borrow().members.iter().map(|m| m.id.clone()).collect();
    // `NOTE_COUNTS_MAX_IDS`: a longer list is refused.
    for some in ids.chunks(50) {
        let list = some.iter().map(|id| segment(id)).collect::<Vec<_>>().join(",");
        if let Ok(found) = api::get::<Counts>(&page.api(&["/notes/counts?userIds=", &list].concat())).await {
            held.borrow_mut().notes.extend(found.counts);
        }
    }
}

fn members(page: &Page) {
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("feed");
        let html = [
            heading(t.s("members-title", "Members"), ""),
            [
                r#"<p class="t-meta" data-roster aria-busy="true">"#,
                &esc(t.s("members-loading", "Loading members…")),
                "</p>",
            ]
            .concat(),
        ]
        .concat();
        let Some(dialog) = open(dialog::SM_MD, false, html).await else { return };
        let held = Rc::new(RefCell::new(Held { viewer: super::member(), ..Held::default() }));
        // A roster that does not come is an empty one.
        if let Ok(found) = api::get::<Roster>(&page.api("/members")).await {
            let mut now = held.borrow_mut();
            now.members = found.members;
            now.role = found.viewer_role.unwrap_or_default();
            now.owner = found.created_by_id.unwrap_or_default();
        }
        draw_roster(&dialog, &held.borrow());
        extras(&page, &held).await;
        draw_roster(&dialog, &held.borrow());
        let own = dialog.clone();
        let _ = lazy::dialog_on(
            dialog,
            "click",
            Box::new(move |_, event| {
                let Some(pressed) = event
                    .target()
                    .and_then(|t| t.dyn_into::<Element>().ok())
                    .and_then(|t| t.closest("[data-act][data-id]").ok().flatten())
                else {
                    return;
                };
                let id = pressed.get_attribute("data-id").unwrap_or_default();
                let Some(person) = held.borrow().members.iter().find(|m| m.id == id).cloned() else { return };
                let act = pressed.get_attribute("data-act").unwrap_or_default();
                member_act(&page, &own, &held, person, act, pressed);
            }),
        )
        .await;
    });
}

fn member_act(page: &Page, dialog: &Dialog, held: &Rc<RefCell<Held>>, person: Person, act: String, pressed: Element) {
    let (page, dialog, held) = (page.clone(), dialog.clone(), held.clone());
    spawn_local(async move {
        let t = use_t("feed");
        let path = page.api(&["/members/", &segment(&person.id)].concat());
        match act.as_str() {
            "role" => {
                let role = if person.role == "MOD" { "MEMBER" } else { "MOD" };
                match api::send::<IgnoredAny>("PATCH", &path, &json!({ "role": role })).await {
                    Ok(_) => {
                        for m in held.borrow_mut().members.iter_mut().filter(|m| m.id == person.id) {
                            m.role = role.to_owned();
                        }
                        draw_roster(&dialog, &held.borrow());
                    }
                    Err(error) => failed(error, t.s("action-failed", "Action failed")),
                }
            }
            "kick" => {
                let name = person.name.clone().or(person.handle.clone()).unwrap_or_else(|| "this member".into());
                let title = t.with("kick-confirm", "Remove {{name}} from the community?", &[("name", &name)]);
                let question = Confirm { title: title.into_owned(), danger: true, ..Confirm::default() };
                let Ok(agreed) = lazy::confirm(question).await else { return };
                if !agreed.await {
                    return;
                }
                match api::act::<IgnoredAny>("DELETE", &path).await {
                    Ok(_) => {
                        held.borrow_mut().members.retain(|m| m.id != person.id);
                        draw_roster(&dialog, &held.borrow());
                    }
                    Err(error) => failed(error, t.s("action-failed", "Action failed")),
                }
            }
            "sanction" => {
                let (slug, id, gone) = (page.slug.clone(), person.id.clone(), person.id.clone());
                let (shown, roster) = (dialog.clone(), held.clone());
                let again = page.clone();
                let done: Rc<dyn Fn(&'static str)> = Rc::new(move |kind| {
                    if kind == "ban" {
                        roster.borrow_mut().members.retain(|m| m.id != gone);
                        draw_roster(&shown, &roster.borrow());
                    } else {
                        let (again, shown, roster) = (again.clone(), shown.clone(), roster.clone());
                        spawn_local(async move {
                            extras(&again, &roster).await;
                            draw_roster(&shown, &roster.borrow());
                        });
                    }
                });
                let _ = lazy::community_sanction_menu(pressed, slug, id, person.called(), done).await;
            }
            "notes" => {
                let (slug, id, counted) = (page.slug.clone(), person.id.clone(), person.id.clone());
                let (shown, roster) = (dialog.clone(), held.clone());
                let done: Box<dyn Fn(usize)> = Box::new(move |count| {
                    roster.borrow_mut().notes.insert(counted.clone(), count as u64);
                    draw_roster(&shown, &roster.borrow());
                });
                let _ = lazy::community_notes(slug, id, person.called(), done).await;
            }
            _ => {}
        }
    });
}

// ---- The public log ---------------------------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    action: String,
    #[serde(default)]
    target_type: Option<String>,
    #[serde(default)]
    rule_title: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    entries: Vec<Entry>,
    next_cursor: Option<String>,
}

fn sentence(e: &Entry) -> String {
    let t = use_t("community-modlog");
    let comment = e.target_type.as_deref() == Some("comment");
    match e.action.as_str() {
        "post_pinned" => use_t("community-pins").s("public-post-pinned", "Post pinned"),
        "post_unpinned" => use_t("community-pins").s("public-post-unpinned", "Post unpinned"),
        "pins_reordered" => use_t("community-pins").s("public-pins-reordered", "Pinned posts reordered"),
        "event_hosted" => use_t("community-events").s("public-event-hosted", "A moderator hosted an event"),
        "event_cancelled" => use_t("community-events").s("public-event-cancelled", "A moderator cancelled an event"),
        "read_along_started" => use_t("read-alongs").s("public-started", "A moderator started a read-along"),
        "read_along_cancelled" => use_t("read-alongs").s("public-cancelled", "A moderator cancelled a read-along"),
        "content_removed" if comment => t.s("public-comment-removed", "A moderator removed a comment"),
        "content_removed" => t.s("public-post-removed", "A moderator removed a post"),
        _ if comment => t.s("public-comment-approved", "A moderator approved a comment"),
        _ => t.s("public-post-approved", "A moderator approved a post"),
    }
    .to_owned()
}

fn entries(list: &[Entry]) -> String {
    let t = use_t("community-modlog");
    let now = js_sys::Date::now() as i64;
    list.iter()
        .map(|e| {
            let meta = |words: String| [r#"<p class="t-meta" dir="auto">"#, &esc(&words), "</p>"].concat();
            let rule = e
                .rule_title
                .as_ref()
                .filter(|r| !r.is_empty())
                .map(|title| meta(t.with("rule", "Rule: {{title}}", &[("title", title)]).into_owned()));
            let reason = e
                .reason
                .as_ref()
                .filter(|r| !r.is_empty())
                .map(|reason| meta(t.with("reason", "Reason: {{reason}}", &[("reason", reason)]).into_owned()));
            let ago = crate::dates::Moment::read(&e.created_at)
                .map(|at| crate::dates::ago(at, crate::dates::Moment::from_ms(now)))
                .unwrap_or_default();
            [
                r#"<li class="flex flex-col gap-1 border-b border-(--lq-rule) py-3"><p class="t-body text-site-text">"#,
                &esc(&sentence(e)),
                "</p>",
                &rule.unwrap_or_default(),
                &reason.unwrap_or_default(),
                &meta(ago),
                "</li>",
            ]
            .concat()
        })
        .collect()
}

fn mod_log(page: &Page) {
    let page = page.clone();
    spawn_local(async move {
        let t = use_t("community-modlog");
        let title = t.with("public-title", "Moderation log of {{name}}", &[("name", &page.name)]).into_owned();
        let intro = t.s(
            "public-intro",
            "Content the moderators removed or approved, with the rule and the reason. Moderators and members are not named.",
        );
        let html = [heading(&title, intro), r#"<div data-log aria-busy="true"></div>"#.to_owned()].concat();
        let Some(dialog) = open(dialog::SM_MD, true, html).await else { return };
        let cursor = Rc::new(RefCell::new(None::<String>));
        log_page(&page, &dialog, &cursor).await;
        let own = dialog.clone();
        let _ = lazy::dialog_on(
            dialog,
            "click",
            Box::new(move |_, event| {
                if let Some("log-more" | "log-retry") = super::dom::act(&event).as_deref() {
                    let (page, own, cursor) = (page.clone(), own.clone(), cursor.clone());
                    busy(&own, true);
                    spawn_local(async move { log_page(&page, &own, &cursor).await });
                }
            }),
        )
        .await;
    });
}

/// The next page of the log, or the first.
async fn log_page(page: &Page, dialog: &Dialog, cursor: &Rc<RefCell<Option<String>>>) {
    let t = use_t("community-modlog");
    let at = cursor.borrow().clone();
    let mut path = page.api("/modlog?scope=public");
    if let Some(at) = &at {
        path = [&path, "&cursor=", &segment(at)].concat();
    }
    let Some(there) = find::<Element>(dialog.content(), "[data-log]") else { return };
    let Ok(log) = api::get::<Log>(&path).await else {
        let html = [
            r#"<p class="t-body text-site-text-muted">"#,
            &esc(t.s("load-error", "Couldn't load the moderation log.")),
            "</p>",
            &button("log-retry", Variant::Default, Size::Sm, t.s("retry", "Try again"), ""),
        ]
        .concat();
        return there.set_inner_html(&html);
    };
    let _ = there.remove_attribute("aria-busy");
    if at.is_none() {
        there.set_inner_html(&match log.entries.is_empty() {
            true => {
                [r#"<p class="t-heading py-6 text-center">"#, &esc(t.s("public-empty", "Nothing yet")), "</p>"].concat()
            }
            false => {
                [r#"<ul class="flex max-h-[60vh] flex-col overflow-y-auto">"#, &entries(&log.entries), "</ul>"].concat()
            }
        });
    } else if let Some(list) = find::<Element>(&there, "ul") {
        let _ = list.insert_adjacent_html("beforeend", &entries(&log.entries));
    }
    if let Some(old) = find::<Element>(&there, "[data-act=log-more], [data-act=log-retry]") {
        old.remove();
    }
    if log.next_cursor.is_some() {
        let more = button("log-more", Variant::Default, Size::Sm, t.s("load-more", "Load more"), "");
        let _ = there.insert_adjacent_html("beforeend", &more);
    }
    *cursor.borrow_mut() = log.next_cursor;
}

// ---- The offer of ownership -------------------------------------------------------------------------------------------

fn handover(page: &Page, pressed: Element, accept: bool) {
    let Ok(Some(banner)) = pressed.closest("[data-handover]") else { return };
    let say = |name: &str| banner.get_attribute(name).unwrap_or_default();
    let (accepted, declined, lost) = (say("data-say-accepted"), say("data-say-declined"), say("data-say-failed"));
    let path = page.api("/handover/respond");
    for button in all::<Element>(&banner, "button") {
        set_attr(&button, "disabled", Some(""));
    }
    spawn_local(async move {
        let body = json!({ "action": if accept { "accept" } else { "decline" } });
        match api::send::<IgnoredAny>("POST", &path, &body).await {
            Ok(_) if accept => {
                toast::success(accepted);
                // Roles changed: read the new one.
                reload();
            }
            Ok(_) => {
                toast::success(declined);
                banner.remove();
            }
            Err(_) => {
                toast::error(lost);
                reload();
            }
        }
    });
}

// ---- The questions a new member is asked ------------------------------------------------------------------------------

#[derive(Deserialize)]
struct Option_ {
    id: String,
    label: String,
}

#[derive(Deserialize)]
struct Question {
    id: String,
    prompt: String,
    options: Vec<Option_>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Joined {
    joined_at: String,
    #[serde(default)]
    onboarding: Vec<Question>,
}

#[derive(Deserialize)]
struct Extras {
    #[serde(default)]
    rules: Vec<Rule>,
    member: Option<Joined>,
}

/// A rules-only sheet is offered to members who joined within this long.
const RULES_SHEET_MS: i64 = 60 * 60_000;

fn dismissed_key(slug: &str) -> String {
    ["community-onboarding-dismissed:", slug].concat()
}

fn onboard(page: &Page) {
    if super::storage::read(&dismissed_key(&page.slug)).as_deref() == Some("1") {
        return;
    }
    let page = page.clone();
    spawn_local(async move {
        let Ok(found) = api::get::<Extras>(&page.api("/extras")).await else { return };
        let Some(member) = found.member else { return };
        let just = crate::dates::Moment::read(&member.joined_at)
            .is_some_and(|at| (js_sys::Date::now() as i64) - at.ms() < RULES_SHEET_MS);
        let questions = member.onboarding;
        if !(!questions.is_empty() || !found.rules.is_empty() && just) {
            return;
        }
        welcome(page, found.rules, questions).await;
    });
}

async fn welcome(page: Page, rules: Vec<Rule>, questions: Vec<Question>) {
    let t = use_t("f-communities-plus");
    let r = use_t("community-rules");
    let title = t.with("onboarding-title", "Welcome to {{name}}", &[("name", &page.name)]).into_owned();
    let mut html = heading(&title, "");
    if !rules.is_empty() {
        html.push_str(r#"<h3 class="t-label">"#);
        html.push_str(&esc(r.s("rules-title", "Rules")));
        html.push_str("</h3>");
        html.push_str(&rules_list(&rules, "max-h-[35vh] overflow-y-auto"));
    }
    if !questions.is_empty() {
        let intro = t.s("onboarding-intro", "A few quick questions so we can tailor your feed. You can skip these.");
        html.push_str(&[r#"<p class="text-sm text-site-text-muted">"#, &esc(intro), "</p>"].concat());
        html.push_str(r#"<div class="flex max-h-[45vh] flex-col gap-5 overflow-y-auto">"#);
        for question in &questions {
            let options: String = question
                .options
                .iter()
                .map(|o| {
                    [
                        r#"<label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-site px-3 text-sm text-site-text has-[:checked]:ring-2 has-[:checked]:ring-site-accent"><input type="radio" class="cp-check" name="onb-"#,
                        &esc(&question.id),
                        r#"" value=""#,
                        &esc(&o.id),
                        r#""><span dir="auto">"#,
                        &esc(&o.label),
                        "</span></label>",
                    ]
                    .concat()
                })
                .collect();
            html.push_str(
                &[
                    r#"<fieldset data-question=""#,
                    &esc(&question.id),
                    r#""><legend class="mb-2 text-sm font-semibold text-site-text" dir="auto">"#,
                    &esc(&question.prompt),
                    r#"</legend><div class="flex flex-col gap-1.5">"#,
                    &options,
                    "</div></fieldset>",
                ]
                .concat(),
            );
        }
        html.push_str("</div>");
    }
    let buttons = if questions.is_empty() {
        button("dismiss", Variant::Primary, Size::Default, r.s("rules-got-it", "Got it"), "")
    } else {
        [
            button("dismiss", Variant::Ghost, Size::Default, t.s("onboarding-skip", "Skip for now"), ""),
            button("done", Variant::Primary, Size::Default, t.s("onboarding-done", "Done"), " disabled"),
        ]
        .concat()
    };
    html.push_str(&[r#"<div class=""#, dialog::FOOTER, "\">", &buttons, "</div>"].concat());
    let slug = page.slug.clone();
    let look = Look { described: false, ..Look::new(dialog::SM_MD) };
    // Shut any way, it is not offered again on this device.
    let dismissed = Box::new(move || super::storage::write(&dismissed_key(&slug), "1"));
    let Some(dialog) = lazy::dialog(look, html, dismissed).await.ok().flatten() else { return };
    let chosen = |dialog: &Dialog| -> Vec<Value> {
        all::<Element>(dialog.content(), "[data-question]")
            .iter()
            .filter_map(|q| {
                let picked = find::<HtmlInputElement>(q, "input:checked")?.value();
                Some(json!({ "questionId": q.get_attribute("data-question"), "optionId": picked }))
            })
            .collect()
    };
    let (own, wanted) = (dialog.clone(), questions.len());
    let _ = lazy::dialog_on(
        dialog.clone(),
        "change",
        Box::new(move |_, _| {
            if let Some(done) = find::<Element>(own.content(), "[data-act=done]") {
                set_attr(&done, "disabled", (chosen(&own).len() != wanted).then_some(""));
            }
        }),
    )
    .await;
    let own = dialog.clone();
    let _ = lazy::dialog_on(
        dialog,
        "click",
        Box::new(move |_, event| {
            if super::dom::act(&event).as_deref() != Some("done") {
                return;
            }
            let body = json!({ "answers": chosen(&own) });
            let (page, own) = (page.clone(), own.clone());
            busy(&own, true);
            spawn_local(async move {
                let t = use_t("f-communities-plus");
                match api::send::<IgnoredAny>("POST", &page.api("/onboarding"), &body).await {
                    Ok(_) => {
                        super::storage::write(&dismissed_key(&page.slug), "1");
                        toast::success(t.s("onboarding-saved", "Welcome aboard"));
                        let _ = lazy::dialog_close(own).await;
                        // The feed now leads with the flairs they follow.
                        reload();
                    }
                    Err(error) => {
                        busy(&own, false);
                        failed(error, t.s("onboarding-error", "Couldn't save your answers"));
                    }
                }
            });
        }),
    )
    .await;
}

// ---- The voice room -------------------------------------------------------------------------------------------------

/// Asks who is talking (`lib/call/held.ts`'s protocol: this document holds the calls, or the one it is framed in), and
/// draws the answer above the posts.
fn voice(page: &Page) {
    if !super::call::peer_supported() {
        return;
    }
    let root = page.root.clone();
    let id = page.id.clone();
    let holder = window().parent().ok().flatten().filter(|_| stay::framed()).unwrap_or_else(window);
    let heard = Rc::new(Cell::new(false));
    let answered = heard.clone();
    listen(&window(), "message", false, move |event| {
        let event = event.unchecked_into::<web_sys::MessageEvent>();
        if window().location().origin().ok().as_deref() != Some(event.origin().as_str()) {
            return;
        }
        let Some(data) = js_sys::JSON::stringify(&event.data()).ok().and_then(|s| s.as_string()) else { return };
        let Ok(data) = serde_json::from_str::<Value>(&data) else { return };
        if data["type"] == "rmh:room" && data["payload"]["originId"] == id.as_str() {
            answered.set(true);
            banner(&root, &data["payload"]);
        }
    });
    let held = holder.clone();
    let click_id = page.id.clone();
    listen(&page.root, "click", false, move |event| {
        let Some(pressed) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|t| t.closest("[data-voice]").ok().flatten())
        else {
            return;
        };
        let message = match pressed.get_attribute("data-voice").filter(|call| !call.is_empty()) {
            Some(call) => json!({ "type": "rmh:group-join", "callId": call }),
            None => json!({ "type": "rmh:group-start", "origin": "community", "originId": click_id }),
        };
        post(&held, &message);
    });
    // The call code is a part of its own; it hears the question once it is in.
    let id = page.id.clone();
    spawn_local(async move {
        let _ = lazy::calls().await;
        lookup(holder, id, heard, 0);
    });
}

/// The call socket takes a moment to join, and a question before that is lost: ask until it answers.
fn lookup(holder: web_sys::Window, id: String, heard: Rc<Cell<bool>>, tried: u32) {
    if heard.get() || tried >= 10 {
        return;
    }
    post(&holder, &json!({ "type": "rmh:room-lookup", "origin": "community", "originId": id }));
    set_timeout(move || lookup(holder, id, heard, tried + 1), Duration::from_secs(1));
}

fn post(to: &web_sys::Window, message: &Value) {
    let origin = window().location().origin().unwrap_or_default();
    if let Ok(message) = js_sys::JSON::parse(&message.to_string()) {
        let _ = to.post_message(&message, &origin);
    }
}

fn banner(root: &Element, room: &Value) {
    let t = use_t("c-groupcall");
    let Some(column) = find::<Element>(root, ".cp-column") else { return };
    if let Some(old) = find::<Element>(root, "[data-voice-room]") {
        old.remove();
    }
    let live = room["callId"].is_string();
    let count = room["participantCount"].as_u64().unwrap_or_default() as usize;
    let full = live && count >= 8;
    let words = if !live {
        t.s("voice-room-empty", "No one is talking yet").to_owned()
    } else if full {
        let max = "8";
        t.count(
            "room-full",
            "This call is full — it holds up to {{max}} person.",
            "This call is full — it holds up to {{max}} people.",
            8,
        )
        .replace("{{max}}", max)
    } else {
        t.count("participants", "{{count}} person", "{{count}} people", count).replace("{{count}}", &count.to_string())
    };
    let call = room["callId"].as_str().unwrap_or_default();
    let label = if live { t.s("join-voice", "Join voice") } else { t.s("start-voice", "Start voice") };
    let attrs = [" data-voice=\"", &esc(call), "\"", if full { " disabled" } else { "" }].concat();
    let html = [
        r#"<section data-voice-room class="flex flex-wrap items-center gap-3 border-b border-(--lq-rule) py-4" aria-label=""#,
        &esc(t.s("voice-room", "Voice room")),
        "\">",
        &markup(Icon::Volume2, "h-4 w-4 shrink-0 text-site-accent"),
        r#"<div class="min-w-0 flex-1"><p class="truncate text-sm font-semibold text-site-text">"#,
        &esc(t.s("voice-room", "Voice room")),
        r#"</p><p class="truncate text-xs text-site-text-muted">"#,
        &esc(&words),
        "</p></div>",
        &button("voice", Variant::Default, Size::Sm, label, &attrs),
        "</section>",
    ]
    .concat();
    let _ = column.insert_adjacent_html("afterbegin", &html);
}
