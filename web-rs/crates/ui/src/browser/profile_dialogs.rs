//! The dialogs a profile opens: followers and following, a tip, a gifted membership, the lists, the share card, a
//! report of impersonation and one's own status.

use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use web_sys::{Element, HtmlInputElement, HtmlTextAreaElement};

use super::api;
use super::dom::{self, all, find, set_attr};
use super::post_menu::{heading, refused};
use super::profile::Person;
use crate::avatar::proxied;
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::{Size, Variant};

fn open(look: &'static str, title: &str, under: Option<&str>, body: &str) -> Option<Dialog> {
    let html = [&heading(title, under, ""), body].concat();
    Dialog::open(Look::new(look), &html, || {})
}

fn button(variant: Variant, act: &str, words: &str, more: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant.name(),
        r#"" class=""#,
        variant.class(Size::Default),
        r#"" data-act=""#,
        act,
        "\"",
        more,
        ">",
        &esc(words),
        "</button>",
    ]
    .concat()
}

/// Cancel and the act, at a dialog's foot.
fn foot(cancel: &str, act: &str, words: &str, more: &str) -> String {
    [
        r#"<div class=""#,
        dialog::FOOTER,
        "\">",
        &button(Variant::Ghost, "cancel", cancel, ""),
        &button(Variant::Default, act, words, more),
        "</div>",
    ]
    .concat()
}

/// A row of choices of which one is taken.
fn choices(name: &str, label: &str, options: &[(&str, String)], on: &str) -> String {
    let mut html = [
        r#"<p class="t-label">"#,
        &esc(label),
        r#"</p><div class="pass-choices" role="group" data-group=""#,
        name,
        "\">",
    ]
    .concat();
    for (value, words) in options {
        let pressed = if *value == on { "true" } else { "false" };
        html += &[
            r#"<button type="button" data-pick=""#,
            &esc(value),
            r#"" aria-pressed=""#,
            pressed,
            "\">",
            &esc(words),
            "</button>",
        ]
        .concat();
    }
    html + "</div>"
}

/// Takes the choice a press made. Its group's value.
fn pick(target: &web_sys::Event) -> Option<(String, String)> {
    let button = target.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<Element>(t).ok())?;
    let button = button.closest("[data-pick]").ok().flatten()?;
    let group = button.closest("[data-group]").ok().flatten()?;
    for other in all::<Element>(&group, "[data-pick]") {
        set_attr(&other, "aria-pressed", Some("false"));
    }
    set_attr(&button, "aria-pressed", Some("true"));
    Some((group.get_attribute("data-group")?, button.get_attribute("data-pick")?))
}

fn chosen(content: &Element, group: &str) -> String {
    find::<Element>(content, &["[data-group='", group, "'] [aria-pressed='true']"].concat())
        .and_then(|b| b.get_attribute("data-pick"))
        .unwrap_or_default()
}

fn busy(content: &Element, on: bool) {
    for button in all::<Element>(content, "[data-act]:not([data-act='cancel'])") {
        set_attr(&button, "disabled", on.then_some(""));
    }
}

// Followers and following.

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Filed {
    already_reported: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Listed {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    is_following: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Page {
    users: Vec<Listed>,
    next_cursor: Option<String>,
    has_more: bool,
}

fn listed(user: &Listed) -> String {
    let t = use_t("feed");
    let name = user
        .name
        .as_deref()
        .filter(|n| !n.is_empty())
        .or(user.username.as_deref())
        .unwrap_or_else(|| t.s("unknown-user", "Unknown"));
    let key = user.handle.as_deref().unwrap_or(&user.id);
    let to = super::localized(&["/u/", &String::from(js_sys::encode_uri_component(key))].concat());
    let picture = user.image.as_deref().filter(|i| !i.is_empty()).map_or_else(String::new, |i| {
        [r#"<img src=""#, &esc(&proxied(i, 96)), r#"" alt="" width="40" height="40">"#].concat()
    });
    let follow = if super::member().is_some_and(|me| me != user.id) {
        let (on, words) = if user.is_following {
            ("true", t.s("following", "Following"))
        } else {
            ("false", t.s("follow", "Follow"))
        };
        [
            r#"<button type="button" data-slot="button" data-variant="default" class=""#,
            Variant::Default.class(Size::Sm),
            r#"" data-toggle=""#,
            &esc(&user.id),
            r#"" aria-pressed=""#,
            on,
            "\">",
            &esc(words),
            "</button>",
        ]
        .concat()
    } else {
        String::new()
    };
    [r#"<li><a href=""#, &esc(&to), "\">", &picture, "<bdi>", &esc(name), "</bdi></a>", &follow, "</li>"].concat()
}

pub fn social(person: &Person, which: &str) {
    let t = use_t("feed");
    let followers = which == "followers";
    let title = if followers { t.s("followers", "Followers") } else { t.s("following", "Following") };
    let manage = if person.page.has_attribute("data-own") {
        let words = use_t("feed").s("pass-manage-follows", "Manage followers and following");
        [r#"<a class="pass-manage" href=""#, &esc(&super::localized("/follows")), "\">", &esc(words), "</a>"].concat()
    } else {
        String::new()
    };
    let body = [r#"<ul class="pass-people" data-list></ul><p class="t-meta" data-note></p>"#, &manage].concat();
    let Some(dialog) = open(dialog::MD, title, None, &body) else { return };
    let base = ["/api/profile/", &person.id, if followers { "/followers" } else { "/following" }].concat();
    let none = t.with("no-list-yet", "No {{title}} yet", &[("title", &title.to_lowercase())]).into_owned();
    load(dialog.clone(), base.clone(), None, none.clone());
    let open = dialog.clone();
    dialog.on("click", move |content, event| {
        let Some(target) = event.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<Element>(t).ok()) else {
            return;
        };
        if let Some(button) = target.closest("[data-toggle]").ok().flatten() {
            let id = button.get_attribute("data-toggle").unwrap_or_default();
            let was = button.get_attribute("aria-pressed").as_deref() == Some("true");
            let t = use_t("feed");
            let show = move |button: &Element, on: bool| {
                set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
                button.set_text_content(Some(if on { t.s("following", "Following") } else { t.s("follow", "Follow") }));
            };
            show(&button, !was);
            spawn_local(async move {
                let path = ["/api/profile/", &id, "/follow"].concat();
                if api::act::<serde::de::IgnoredAny>("POST", &path).await.is_err() {
                    show(&button, was);
                }
            });
        } else if let Some(button) = target.closest("[data-next]").ok().flatten() {
            let cursor = button.get_attribute("data-next");
            button.remove();
            load(open.clone(), base.clone(), cursor, none.clone());
        } else {
            let _ = content;
        }
    });
}

fn load(dialog: Dialog, base: String, cursor: Option<String>, none: String) {
    spawn_local(async move {
        let mut path = base;
        if let Some(cursor) = &cursor {
            path.push_str("?cursor=");
            path.push_str(&String::from(js_sys::encode_uri_component(cursor)));
        }
        let t = use_t("feed");
        let content = dialog.content();
        let (Some(list), Some(note)) =
            (find::<Element>(content, "[data-list]"), find::<Element>(content, "[data-note]"))
        else {
            return;
        };
        match api::get::<Page>(&path).await {
            Ok(page) => {
                let rows: String = page.users.iter().map(listed).collect();
                let _ = list.insert_adjacent_html("beforeend", &rows);
                if page.has_more
                    && let Some(next) = &page.next_cursor
                {
                    let more = [
                        r#"<button type="button" data-slot="button" data-variant="ghost" class=""#,
                        Variant::Ghost.class(Size::Sm),
                        r#"" data-next=""#,
                        &esc(next),
                        "\">",
                        &esc(t.s("show-more", "Show more")),
                        "</button>",
                    ]
                    .concat();
                    let _ = list.insert_adjacent_html("afterend", &more);
                }
                if list.child_element_count() == 0 {
                    note.set_text_content(Some(&none));
                }
            }
            Err(error) => {
                let words = super::post_menu::refusal(&error);
                note.set_text_content(Some(words.as_deref().unwrap_or(&none)));
            }
        }
    });
}

// A tip.

const TIP_MAX: u32 = 1000;

pub fn tip(person: &Person) {
    let t = use_t("c-economy");
    let amounts = [5, 10, 25, 50, 100].map(|n: u32| n.to_string());
    let options: Vec<(&str, String)> = amounts.iter().map(|n| (n.as_str(), n.clone())).collect();
    let note = esc(t.s("note-placeholder", "Add a note (optional)"));
    let body = [
        &choices("amount", t.s("tip-amount-group-label", "Tip amount"), &options, "10"),
        r#"<label class="t-label">"#,
        &esc(t.s("custom-amount", "Custom amount")),
        r#"<input data-slot="input" type="number" min="1" max="1000" value="10" class="pass-field"></label>"#,
        r#"<textarea data-slot="textarea" class="pass-field" dir="auto" rows="2" maxlength="200" aria-label=""#,
        &esc(t.s("field-tip-note", "Tip note")),
        r#"" placeholder=""#,
        &note,
        r#""></textarea>"#,
        &foot(t.s("cancel", "Cancel"), "send", t.s("tip-dialog-title", "Send a tip"), ""),
    ]
    .concat();
    let under = t.with("tip-dialog-to", "To {{name}}", &[("name", &person.name)]).into_owned();
    let Some(dialog) = open(dialog::SM_MD, t.s("tip-dialog-title", "Send a tip"), Some(&under), &body) else { return };
    let (open, id, name) = (dialog.clone(), person.id.clone(), person.name.clone());
    dialog.on("click", move |content, event| {
        let Some(input) = find::<HtmlInputElement>(content, "input") else { return };
        if let Some((_, amount)) = pick(&event) {
            input.set_value(&amount);
            return;
        }
        match dom::act(&event).as_deref() {
            Some("cancel") => open.close(),
            Some("send") => {
                let t = use_t("c-economy");
                let amount = input.value().parse::<u32>().unwrap_or(0);
                if !(1..=TIP_MAX).contains(&amount) {
                    toast::error(t.s("tip-invalid", "That tip amount isn't allowed."));
                    return;
                }
                let mut body = json!({ "recipientId": id, "amount": amount, "entityType": "profile", "entityId": id });
                let note = find::<HtmlTextAreaElement>(content, "textarea").map(|a| a.value()).unwrap_or_default();
                if !note.trim().is_empty() {
                    body["note"] = note.trim().into();
                }
                busy(content, true);
                let (open, name) = (open.clone(), name.clone());
                spawn_local(async move {
                    match api::send::<serde::de::IgnoredAny>("POST", "/api/coins/tip", &body).await {
                        Ok(_) => {
                            let words = t
                                .count(
                                    "tip-success",
                                    "Tipped {{amount}} coin{{recipient}}!",
                                    "Tipped {{amount}} coins{{recipient}}!",
                                    amount as usize,
                                )
                                .replace("{{amount}}", &amount.to_string())
                                .replace("{{recipient}}", &[" to ", &name].concat());
                            toast::success(words);
                            open.close();
                        }
                        Err(error) => {
                            if error.status == 401 {
                                toast::error(t.s("tip-sign-in", "Please sign in to tip."));
                            } else {
                                refused(&error, t.s("tip-error", "Could not send tip"));
                            }
                            busy(open.content(), false);
                        }
                    }
                });
            }
            _ => {}
        }
    });
}

// A membership, gifted. The prices are `GIFT_PRICES`; the server charges its own.

fn gift_words(t: &crate::i18n::T, content: &Element) -> String {
    let months: u32 = chosen(content, "months").parse().unwrap_or(1);
    let price = if chosen(content, "tier") == "pro" { 1800 } else { 600 };
    [t.s("gift-for", "Gift for"), " ", &(price * months).to_string()].concat()
}

pub fn gift(person: &Person) {
    let t = use_t("c-economy");
    let tiers = [("starter", "Pro".to_owned()), ("pro", "Max".to_owned())];
    let months = ["1", "3", "6", "12"].map(|n| (n, n.to_owned()));
    let body = [
        choices("tier", t.s("tier", "Tier"), &tiers, "starter").as_str(),
        choices("months", t.s("duration", "Duration"), &months, "1").as_str(),
        &foot(t.s("cancel", "Cancel"), "send", &[t.s("gift-for", "Gift for"), " 600"].concat(), ""),
    ]
    .concat();
    let under = t.with("gift-to", "To {{name}}", &[("name", &person.name)]).into_owned();
    let title = use_t("feed").s("gift-a-membership", "Gift a membership");
    let Some(dialog) = open(dialog::SM_MD, title, Some(&under), &body) else { return };
    let (open, id, name) = (dialog.clone(), person.id.clone(), person.name.clone());
    dialog.on("click", move |content, event| {
        let t = use_t("c-economy");
        if pick(&event).is_some() {
            if let Some(send) = find::<Element>(content, "[data-act='send']") {
                send.set_text_content(Some(&gift_words(&t, content)));
            }
            return;
        }
        match dom::act(&event).as_deref() {
            Some("cancel") => open.close(),
            Some("send") => {
                let tier = chosen(content, "tier");
                let months: u32 = chosen(content, "months").parse().unwrap_or(1);
                let body = json!({ "recipient": id, "tier": tier, "months": months });
                busy(content, true);
                let (open, name) = (open.clone(), name.clone());
                spawn_local(async move {
                    match api::send::<serde::de::IgnoredAny>("POST", "/api/gift-sub", &body).await {
                        Ok(_) => {
                            let words = t
                                .s("gift-success-named", "Gifted {{months}} month{{s}} of {{tier}} to {{name}}!")
                                .replace("{{months}}", &months.to_string())
                                .replace("{{s}}", if months > 1 { "s" } else { "" })
                                .replace("{{tier}}", if tier == "pro" { "Max" } else { "Pro" })
                                .replace("{{name}}", &name);
                            toast::success(words);
                            open.close();
                        }
                        Err(error) => {
                            if error.status == 401 {
                                toast::error(t.s("gift-sign-in", "Please sign in to gift a membership."));
                            } else {
                                refused(&error, t.s("gift-error", "Could not gift membership"));
                            }
                            busy(open.content(), false);
                        }
                    }
                });
            }
            _ => {}
        }
    });
}

// The lists.

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListRow {
    id: String,
    name: String,
    #[serde(default)]
    contains_target: bool,
}

#[derive(Deserialize)]
struct Lists {
    lists: Vec<ListRow>,
}

pub fn lists(person: &Person) {
    let t = use_t("c-lists");
    let body =
        [r#"<div class="pass-people" data-list><p class="t-meta">"#, &esc(t.s("loading", "Loading…")), "</p></div>"]
            .concat();
    let Some(dialog) = open(dialog::SM_MD, t.s("add-to-list", "Add to list"), None, &body) else { return };
    let (id, shown) = (person.id.clone(), dialog.clone());
    spawn_local(async move {
        let t = use_t("c-lists");
        let Some(list) = find::<Element>(shown.content(), "[data-list]") else { return };
        let path = ["/api/lists?member=", &id].concat();
        let Ok(said) = api::get::<Lists>(&path).await else {
            toast::error(t.s("load-error", "Couldn't load your lists"));
            return;
        };
        let rows: String = said
            .lists
            .iter()
            .map(|row| {
                let on = if row.contains_target { "true" } else { "false" };
                [
                    r#"<button type="button" class="pass-row" data-in=""#,
                    &esc(&row.id),
                    r#"" aria-pressed=""#,
                    on,
                    "\">",
                    &esc(&row.name),
                    "</button>",
                ]
                .concat()
            })
            .collect();
        if rows.is_empty() {
            let words = esc(t.s("no-lists", "Create a list first from the Lists page."));
            list.set_inner_html(&[r#"<a href="/lists">"#, &words, "</a>"].concat());
        } else {
            list.set_inner_html(&rows);
        }
    });
    let id = person.id.clone();
    dialog.on("click", move |_, event| {
        let Some(button) = event
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<Element>(t).ok())
            .and_then(|t| t.closest("[data-in]").ok().flatten())
        else {
            return;
        };
        let was = button.get_attribute("aria-pressed").as_deref() == Some("true");
        set_attr(&button, "aria-pressed", Some(if was { "false" } else { "true" }));
        let path = ["/api/lists/", &button.get_attribute("data-in").unwrap_or_default(), "/members"].concat();
        let body = json!({ "userId": id });
        spawn_local(async move {
            let method = if was { "DELETE" } else { "PUT" };
            if let Err(error) = api::send::<serde::de::IgnoredAny>(method, &path, &body).await {
                set_attr(&button, "aria-pressed", Some(if was { "true" } else { "false" }));
                refused(&error, use_t("c-lists").s("update-error", "Couldn't update the list"));
            }
        });
    });
}

// The share card.

pub fn card(person: &Person) {
    let t = use_t("f-profile-plus");
    let key = if person.handle.is_empty() { &person.id } else { &person.handle };
    let src = esc(&["/api/profile/", &String::from(js_sys::encode_uri_component(key)), "/card"].concat());
    let body = [
        r#"<img class="pass-card" src=""#,
        &src,
        r#"" alt=""#,
        &esc(t.s("card-alt", "Your profile card with a QR code")),
        r#""><a data-slot="button" data-variant="default" class=""#,
        Variant::Default.class(Size::Default),
        r#"" href=""#,
        &src,
        r#"?download=1" download>"#,
        &esc(t.s("card-download", "Download PNG")),
        "</a>",
    ]
    .concat();
    let under = t.s("card-qr", "An image with a QR code that opens your profile.");
    let _ = open(dialog::SM_MD, t.s("card-title", "Your profile card"), Some(under), &body);
}

// Pretending to be someone.

pub fn impersonation(person: &Person) {
    let t = use_t("profile-reports");
    let body = [
        r#"<label class="t-label">"#,
        &esc(t.s("impersonation-who", "Who are they pretending to be?")),
        r#"<input data-slot="input" class="pass-field" type="text" dir="ltr" placeholder=""#,
        &esc(t.s("impersonation-handle-placeholder", "@handle")),
        r#""></label><div class="pass-choices" data-group="who"><button type="button" data-pick="me" aria-pressed="false">"#,
        &esc(t.s("impersonation-me", "Me")),
        r#"</button></div><textarea data-slot="textarea" class="pass-field" dir="auto" rows="3" maxlength="500" aria-label=""#,
        &esc(t.s("impersonation-note-label", "Note for the moderators")),
        r#"" placeholder=""#,
        &esc(t.s("impersonation-note-placeholder", "Add any details (optional)")),
        r#""></textarea>"#,
        &foot(t.s("cancel", "Cancel"), "send", t.s("impersonation-submit", "Send report"), ""),
    ]
    .concat();
    let title = t.s("impersonation-title", "Pretending to be someone");
    let Some(dialog) = open(dialog::SM_MD, title, None, &body) else { return };
    let (open, accused) = (dialog.clone(), person.id.clone());
    dialog.on("click", move |content, event| {
        let Some(input) = find::<HtmlInputElement>(content, "input") else { return };
        if pick(&event).is_some() {
            // "Me" takes the place of a handle.
            input.set_value(use_t("profile-reports").s("impersonation-me-chosen", "You"));
            input.set_read_only(true);
            return;
        }
        match dom::act(&event).as_deref() {
            Some("cancel") => open.close(),
            Some("send") => {
                let mut body = json!({ "accusedUserId": accused });
                if input.read_only() {
                    body["impersonatedUserId"] = super::member().unwrap_or_default().into();
                } else {
                    let handle = input.value();
                    let handle = handle.trim().trim_start_matches('@');
                    if handle.is_empty() {
                        dom::focus(&input);
                        return;
                    }
                    body["impersonatedHandle"] = handle.into();
                }
                let note = find::<HtmlTextAreaElement>(content, "textarea").map(|a| a.value()).unwrap_or_default();
                if !note.trim().is_empty() {
                    body["note"] = note.trim().into();
                }
                busy(content, true);
                let open = open.clone();
                spawn_local(async move {
                    let t = use_t("profile-reports");
                    match api::send::<Filed>("POST", "/api/handles/impersonation", &body).await {
                        Ok(Filed { already_reported: true }) => {
                            toast::info(
                                use_t("my-reports").s("already-reported", "You already have an open report on this."),
                            );
                            open.close();
                        }
                        Ok(_) => {
                            toast::success(t.s("reported", "Thanks. Our team will compare the two accounts."));
                            open.close();
                        }
                        Err(error) => {
                            if error.status == 429 {
                                toast::error(t.s("rate-limited", "You have sent a lot of reports. Try again later."));
                            } else {
                                refused(&error, t.s("report-error", "Could not send the report. Please try again."));
                            }
                            busy(open.content(), false);
                        }
                    }
                });
            }
            _ => {}
        }
    });
}

// One's own status.

/// `STATUS_PRESETS` (`lib/profile/status.ts`).
fn presets() -> [(&'static str, &'static str); 5] {
    let t = use_t("c-status");
    [
        ("🎮", t.s("preset-gaming", "Grinding the pass")),
        ("📚", t.s("preset-studying", "Studying")),
        ("🎧", t.s("preset-vibing", "Vibing")),
        ("💤", t.s("preset-afk", "AFK")),
        ("🛠️", t.s("preset-building", "Building something")),
    ]
}

pub fn status(person: &Person) {
    let t = use_t("c-status");
    let was = find::<Element>(&person.page, ".pass-status")
        .map(|s| all::<Element>(&s, "span").iter().map(|e| e.text_content().unwrap_or_default()).collect::<Vec<_>>())
        .unwrap_or_default();
    let presets: String = presets()
        .iter()
        .map(|(emoji, words)| {
            [
                r#"<button type="button" data-preset=""#,
                emoji,
                r#"" data-words=""#,
                &esc(words),
                "\">",
                emoji,
                " ",
                &esc(words),
                "</button>",
            ]
            .concat()
        })
        .collect();
    let lasts = [
        ("none", t.s("expiry-none", "Don't clear").to_owned()),
        ("30m", t.s("expiry-30m", "30 min").to_owned()),
        ("1h", t.s("expiry-1h", "1 hour").to_owned()),
        ("today", t.s("expiry-today", "Today").to_owned()),
    ];
    let body = [
        r#"<div class="pass-statusline"><input data-slot="input" class="pass-field" data-emoji-in maxlength="16" aria-label=""#,
        &esc(t.s("emoji", "Emoji")),
        r#"" value=""#,
        &esc(was.first().map_or("", String::as_str)),
        r#""><input data-slot="input" class="pass-field" data-text maxlength="80" dir="auto" aria-label=""#,
        &esc(t.s("status-text", "Status")),
        r#"" placeholder=""#,
        &esc(t.s("placeholder", "What's up?")),
        r#"" value=""#,
        &esc(was.get(1).map_or("", String::as_str)),
        r#""></div><div class="pass-choices">"#,
        &presets,
        "</div>",
        &choices("lasts", t.s("clear-after", "Clear after"), &lasts, "none"),
        r#"<div class=""#,
        dialog::FOOTER,
        "\">",
        &button(Variant::Ghost, "clear", t.s("clear", "Clear status"), ""),
        &button(Variant::Default, "save", t.s("save", "Save"), ""),
        "</div>",
    ]
    .concat();
    let Some(dialog) = open(dialog::SM_MD, t.s("title", "Set a status"), None, &body) else { return };
    let open = dialog.clone();
    let page = person.page.clone();
    dialog.on("click", move |content, event| {
        if pick(&event).is_some() {
            return;
        }
        let field = |selector| find::<HtmlInputElement>(content, selector);
        let (Some(emoji), Some(text)) = (field("[data-emoji-in]"), field("[data-text]")) else { return };
        if let Some(preset) = event
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<Element>(t).ok())
            .and_then(|t| t.closest("[data-preset]").ok().flatten())
        {
            emoji.set_value(&preset.get_attribute("data-preset").unwrap_or_default());
            text.set_value(&preset.get_attribute("data-words").unwrap_or_default());
            return;
        }
        let save = match dom::act(&event).as_deref() {
            Some("save") => true,
            Some("clear") => false,
            _ => return,
        };
        let lasts = chosen(content, "lasts");
        let body = json!({
            "emoji": Some(emoji.value()).filter(|e| !e.trim().is_empty()),
            "text": text.value().trim(),
            "expiresIn": Some(lasts).filter(|l| l != "none"),
        });
        busy(content, true);
        let shown = save.then(|| (emoji.value(), text.value().trim().to_owned()));
        let (open, page) = (open.clone(), page.clone());
        spawn_local(async move {
            let t = use_t("c-status");
            let said = if save {
                api::send::<serde::de::IgnoredAny>("PUT", "/api/profile/status", &body).await
            } else {
                api::act("DELETE", "/api/profile/status").await
            };
            match said {
                Ok(_) => {
                    toast::success(if save {
                        t.s("saved", "Status updated")
                    } else {
                        t.s("cleared", "Status cleared")
                    });
                    open.close();
                    show_status(&page, shown.as_ref());
                }
                Err(error) => {
                    refused(&error, t.s("save-error", "Couldn't update your status"));
                    busy(open.content(), false);
                }
            }
        });
    });
}

/// The status on the pass, changed where it stands: the profile the page is drawn from is cached for a moment, so asking
/// for the page again could show the old one.
fn show_status(page: &Element, now: Option<&(String, String)>) {
    if let Some(old) = find::<Element>(page, ".pass-facts .pass-status") {
        old.remove();
    }
    let Some((emoji, text)) = now.filter(|(e, t)| !e.is_empty() || !t.is_empty()) else { return };
    if let Some(facts) = find::<Element>(page, ".pass-facts") {
        let html = [
            r#"<span class="pass-status" data-slot="status-badge"><span aria-hidden="true">"#,
            &esc(emoji),
            "</span><span>",
            &esc(text),
            "</span></span>",
        ]
        .concat();
        let _ = facts.insert_adjacent_html("beforeend", &html);
    }
}
