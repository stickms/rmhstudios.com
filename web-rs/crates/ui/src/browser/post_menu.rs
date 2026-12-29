//! A post's "..." menu and what it opens (`components/feed/RMHarkOverflowMenu.tsx`). A part of its own, fetched when
//! a trigger is first pointed at or focused.
//!
//! Not here yet: reminders, conversation and repost mutes, tips, moderation, pins, insights, image descriptions, poll
//! extension, community rules in a report and the share dialog (QR, embed).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use super::dom::{self, all, esc, find, set_attr};
use super::post::{CARD, copy, go};
use super::{api, field, member, menu};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::menu::{Align, Side};
use crate::islands::toast::{self, Kind, Toast};
use crate::ui::button::{DEFAULT, GHOST, html};

const ROW: &str = "relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center \
    gap-2.5 rounded-none px-3 py-2 text-start text-sm outline-none transition-colors duration-(--m1) ease-[ease] \
    hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50 \
    aria-disabled:pointer-events-none aria-disabled:opacity-50";
const LINE: &str = r#"<div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border"></div>"#;

thread_local!(static OPEN: RefCell<Option<(menu::Open, HtmlElement)>> = const { RefCell::new(None) });

/// What a row needs to know of its post, from the card the server drew.
#[derive(Clone)]
struct Post {
    card: Element,
    trigger: Element,
    id: String,
    author: String,
    name: String,
    /// The post's own address.
    to: String,
}

fn close() {
    if let Some((held, panel)) = OPEN.with(|open| open.borrow_mut().take()) {
        // Gone from the page before `held` hands focus back.
        panel.remove();
        drop(held);
        for trigger in
            document().document_element().map(|page| all::<Element>(&page, "[data-act='menu']")).unwrap_or_default()
        {
            set_attr(&trigger, "aria-expanded", Some("false"));
        }
    }
}

/// One row: `act` is what a press does.
fn row(act: &str, icon: Option<Icon>, label: &str, danger: bool) -> String {
    let (tone, ink) = if danger { ("danger", " text-site-danger") } else { ("default", " text-site-text") };
    let icon = icon.map(|icon| {
        let ink = if danger { "h-4 w-4 shrink-0 text-site-danger" } else { "h-4 w-4 shrink-0 text-site-text-muted" };
        markup(icon, ink)
    });
    [
        r#"<button data-menu-item="" data-slot="menu-item" data-tone=""#,
        tone,
        r#"" role="menuitem" type="button" data-act=""#,
        act,
        r#"" class=""#,
        ROW,
        ink,
        "\">",
        &icon.unwrap_or_default(),
        r#"<span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">"#,
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

/// A panel by the post's trigger, holding `rows`.
fn panel(post: &Post, label: &str, width: &str, rows: &str) {
    close();
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(label),
        r#"" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="end" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 "#,
        width,
        r#"" style="top:0;left:0;visibility:hidden">"#,
        rows,
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = menu::Options { side: Side::Bottom, align: Align::End, over: None, focus: true };
    let held = menu::open(panel.clone(), post.trigger.clone(), options, Rc::new(close));
    set_attr(&post.trigger, "aria-expanded", Some("true"));
    let chosen = post.clone();
    // The listener lives as long as the panel, which is removed on close.
    super::listen(&panel, "click", false, move |event| {
        if let Some(act) = dom::act(&event) {
            event.stop_propagation();
            close();
            choose(&chosen, &act);
        }
    });
    OPEN.with(|open| *open.borrow_mut() = Some((held, panel)));
}

/// The trigger was pressed.
pub fn toggle(trigger: Element) {
    let open = trigger.get_attribute("aria-expanded").as_deref() == Some("true");
    close();
    if open {
        return;
    }
    let Some(card) = trigger.closest(CARD).ok().flatten() else { return };
    let Some(holder) = trigger.parent_element() else { return };
    let value = |name| holder.get_attribute(name).unwrap_or_default();
    let post = Post {
        id: card.get_attribute("data-post").unwrap_or_default(),
        author: value("data-by"),
        name: value("data-name"),
        to: card.get_attribute("data-open").unwrap_or_default(),
        card,
        trigger,
    };
    let t = use_t("feed");
    let me = member();
    let mine = me.as_deref() == Some(post.author.as_str());
    let mut rows = String::new();
    if me.is_some() {
        let saved = holder.has_attribute("data-saved");
        let label = if saved { t.s("bookmark-saved-label", "Saved") } else { t.s("bookmark-label", "Bookmark") };
        rows += &row("bookmark", Some(Icon::Bookmark), label, false);
        if saved {
            rows = rows.replacen("text-site-text-muted", "fill-site-accent text-site-accent", 1);
        }
        rows += LINE;
    }
    rows += &row("share", Some(Icon::Share2), t.s("share", "Share"), false);
    rows += &row("copy", Some(Icon::Link2), t.s("copy-link", "Copy link"), false);
    rows += LINE;
    rows += &row("likes", Some(Icon::Heart), t.s("liked-by", "Liked by"), false);
    rows += &row("reposts", Some(Icon::Repeat), t.s("rermharkd-by", "reRMHark'd by"), false);
    if mine {
        rows += LINE;
        rows += &row("edit", Some(Icon::Pencil), t.s("edit", "Edit"), false);
        if holder.has_attribute("data-poll-open") {
            let words = use_t("poll-lifecycle").s("end-poll", "End poll now");
            rows += &row("end-poll", Some(Icon::CircleStop), words, false);
        }
        rows += LINE;
        rows += &row("delete", Some(Icon::Trash2), t.s("delete", "Delete"), true);
    } else if me.is_some() {
        rows += LINE;
        rows += &row("report", Some(Icon::Flag), t.s("report", "Report"), false);
        rows += &row("mute", Some(Icon::VolumeX), t.s("mute", "Mute"), false);
        rows += &row("block", Some(Icon::Ban), t.s("block", "Block"), true);
    }
    panel(&post, t.s("post-actions", "Post actions"), "w-52", &rows);
}

/// Takes the post from view. On its own page there is nothing left to show.
fn remove(post: &Post) {
    if window().location().pathname().as_deref() == Ok(post.to.as_str()) {
        go("/");
    } else {
        post.card.remove();
    }
}

/// The address of the composer for an edit is not there yet.
fn edit_post(_id: &str) {}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Target<'a> {
    target_user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    mute: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration: Option<&'a str>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    bookmarked: bool,
    blocked: bool,
    already_reported: bool,
}

fn url(post: &Post, rest: &str) -> String {
    ["/api/rmharks/", &post.id, rest].concat()
}

fn choose(post: &Post, act: &str) {
    let t = use_t("feed");
    let link = [&window().location().origin().unwrap_or_default(), post.to.as_str()].concat();
    let post = post.clone();
    match act {
        "copy" => copy(&link),
        "share" => share(&post, &link),
        "likes" => engaged(&post, "/like", t.s("liked-by", "Liked by"), t.s("no-likes-yet", "No likes yet")),
        "reposts" => {
            engaged(&post, "/repost", t.s("rermharkd-by", "reRMHark'd by"), t.s("no-rermharks-yet", "No reRMHarks yet"))
        }
        "bookmark" => bookmark(post),
        "edit" => edit_post(&post.id),
        "delete" => spawn_local(async move {
            let t = use_t("feed");
            let ask = Confirm {
                title: t.s("delete-confirm", "Delete this RMHark?").into(),
                danger: true,
                ..Confirm::default()
            };
            // React says nothing when this is refused.
            if confirm(ask).await && api::act::<Answer>("DELETE", &url(&post, "")).await.is_ok() {
                remove(&post);
            }
        }),
        "end-poll" => spawn_local(end_poll(post)),
        "report" => report(&post),
        "mute" => durations(&post),
        "block" => spawn_local(async move {
            let t = use_t("feed");
            let body = Target { target_user_id: &post.author, mute: None, duration: None };
            match api::send::<Answer>("POST", "/api/moderation/block", &body).await {
                Ok(said) if said.blocked => {
                    toast::success(t.s("user-blocked", "User blocked"));
                    remove(&post);
                }
                Ok(_) => {
                    toast::success(t.s("user-unblocked", "User unblocked"));
                }
                Err(_) => {
                    toast::error(t.s("block-error", "Could not block user"));
                }
            }
        }),
        "day" | "week" | "month" | "forever" => mute(post, act),
        _ => {}
    }
}

fn share(post: &Post, link: &str) {
    let name = if post.name.is_empty() { "someone" } else { &post.name };
    let navigator: JsValue = window().navigator().into();
    let Ok(share) = field(&navigator, "share").dyn_into::<js_sys::Function>() else {
        // The share dialog is not ported: the link is what it was opened for.
        return copy(link);
    };
    let data = js_sys::Object::new();
    let text = ["Check out what ", name, " RMHark'd on RMH Studios!"].concat();
    for (key, value) in [("title", "RMH"), ("text", &text), ("url", link)] {
        let _ = js_sys::Reflect::set(&data, &key.into(), &value.into());
    }
    if let Ok(promise) = share.call1(&navigator, &data)
        && let Ok(promise) = promise.dyn_into::<js_sys::Promise>()
    {
        // Closing the sheet rejects it: nothing went wrong.
        spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
        });
    }
}

fn mark_saved(post: &Post, saved: bool) {
    if let Some(holder) = post.trigger.parent_element() {
        set_attr(&holder, "data-saved", saved.then_some(""));
    }
}

fn bookmark(post: Post) {
    let was = post.trigger.parent_element().is_some_and(|holder| holder.has_attribute("data-saved"));
    mark_saved(&post, !was);
    spawn_local(async move {
        let t = use_t("feed");
        match api::act::<Answer>("POST", &url(&post, "/bookmark")).await {
            Ok(said) => {
                mark_saved(&post, said.bookmarked);
                toast::success(if said.bookmarked {
                    t.s("bookmark-saved", "Saved to bookmarks")
                } else {
                    t.s("bookmark-removed", "Removed from bookmarks")
                });
            }
            Err(refused) => {
                mark_saved(&post, was);
                if refused.status == 401 {
                    toast::error(t.s("bookmark-sign-in", "Please sign in to bookmark posts."));
                }
            }
        }
    });
}

async fn end_poll(post: Post) {
    let t = use_t("poll-lifecycle");
    let ask = Confirm {
        title: t.s("end-confirm-title", "End this poll now?").into(),
        description: Some(
            t.s(
                "end-confirm-description",
                "It shows its final results and takes no more votes. This cannot be undone.",
            )
            .into(),
        ),
        confirm_label: Some(t.s("end-confirm-action", "End poll").into()),
        danger: true,
        ..Confirm::default()
    };
    if !confirm(ask).await {
        return;
    }
    match api::act::<serde::de::IgnoredAny>("POST", &url(&post, "/poll/end")).await {
        Ok(_) => {
            toast::success(t.s("end-done", "Poll ended"));
            // The card's poll is the server's markup: the results come with the page.
            let _ = window().location().reload();
        }
        Err(refused) => {
            let said = refused.message.filter(|_| refused.status < 500);
            toast::error(said.unwrap_or_else(|| t.s("end-error", "Could not end the poll").into()));
        }
    }
}

/// `MuteDurationChoices`.
fn durations(post: &Post) {
    let t = use_t("timed-mutes");
    let rows = [
        row("day", None, t.s("mute-day", "Mute for 24 hours"), false),
        row("week", None, t.s("mute-week", "Mute for 7 days"), false),
        row("month", None, t.s("mute-month", "Mute for 30 days"), false),
        row("forever", None, t.s("mute-forever", "Mute until I unmute"), false),
    ]
    .concat();
    panel(post, t.s("mute-menu", "Mute this account"), "w-64", &rows);
}

fn mute(post: Post, duration: &str) {
    let duration = duration.to_owned();
    spawn_local(async move {
        let t = use_t("timed-mutes");
        let body = Target { target_user_id: &post.author, mute: Some(true), duration: Some(&duration) };
        match api::send::<Answer>("POST", "/api/moderation/mute", &body).await {
            Ok(_) => {
                toast::success(match duration.as_str() {
                    "day" => t.s("toast-muted-day", "Muted for 24 hours."),
                    "week" => t.s("toast-muted-week", "Muted for 7 days."),
                    "month" => t.s("toast-muted-month", "Muted for 30 days."),
                    _ => t.s("toast-muted-forever", "Muted until you unmute."),
                });
                remove(&post);
            }
            Err(_) => {
                toast::error(use_t("feed").s("mute-error", "Could not mute user"));
            }
        }
    });
}

#[derive(Deserialize)]
struct Person {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

fn person(person: &Person) -> String {
    let filled = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
    let name = filled(&person.name).or_else(|| filled(&person.username));
    let name = name.unwrap_or_else(|| use_t("feed").s("unknown-user", "Unknown").into());
    let handle = filled(&person.handle);
    let face = match filled(&person.image) {
        Some(src) => {
            [r#"<img class="h-10 w-10 rounded-full object-cover shrink-0" alt="" src=""#, &esc(&src), "\">"].concat()
        }
        None => [
            r#"<span aria-hidden="true" class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-site-surface-hover text-sm font-semibold text-site-text">"#,
            &esc(&name.chars().take(1).collect::<String>().to_uppercase()),
            "</span>",
        ]
        .concat(),
    };
    let under = handle.as_deref().map(|handle| {
        [r#"<p class="text-xs text-site-text-muted truncate"><bdi>@"#, &esc(handle), "</bdi></p>"].concat()
    });
    [
        r#"<a class="flex items-center gap-3 px-5 py-3 hover:bg-site-surface-hover border-b border-site-border/50" href="/u/"#,
        &esc(handle.as_deref().unwrap_or(&person.id)),
        "\">",
        &face,
        r#"<div class="min-w-0"><p class="font-semibold text-site-text text-sm truncate">"#,
        &esc(&name),
        "</p>",
        &under.unwrap_or_default(),
        "</div></a>",
    ]
    .concat()
}

/// `EngagementListModal`.
fn engaged(post: &Post, path: &'static str, title: &str, none: &'static str) {
    let body = [
        r#"<div class="flex items-center justify-between px-5 py-4 border-b border-site-border shrink-0"><h2 data-dialog-title class="font-semibold text-lg text-site-text">"#,
        &esc(title),
        r#"</h2></div><div data-list class="overflow-y-auto flex-1"><p class="sr-only" role="status">"#,
        &esc(use_t("common").s("loading", "Loading…")),
        "</p></div>",
    ]
    .concat();
    const LOOK: &str = concat!(
        "fixed left-[50%] top-[50%] z-modal w-full max-w-md translate-x-[-50%] translate-y-[-50%] p-0 gap-0 flex ",
        "flex-col max-h-[80dvh] overflow-hidden surface-overlay"
    );
    let look = Look { described: false, ..Look::new(LOOK) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else { return };
    let from = url(post, path);
    spawn_local(async move {
        let people = api::get::<Vec<Person>>(&from).await.unwrap_or_default();
        let Some(list) = find::<Element>(dialog.content(), "[data-list]") else { return };
        if people.is_empty() {
            list.set_inner_html(&[
                r#"<div class="flex flex-col items-center justify-center py-12 px-5 text-center"><p class="text-site-text font-medium mb-1">"#,
                &esc(none),
                "</p></div>",
            ]
            .concat());
        } else {
            list.set_inner_html(&people.iter().map(person).collect::<String>());
        }
    });
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    entity_type: &'a str,
    entity_id: &'a str,
    reason: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<&'a str>,
}

const CHOICE: &str = "flex cursor-pointer items-center gap-3 rounded-site-sm border px-3 py-2 text-sm transition-colors \
    border-site-border text-site-text-muted hover:bg-site-surface-hover has-checked:border-site-accent \
    has-checked:bg-site-bg-subtle has-checked:text-site-text";

/// `ReportDialog`, with the site's reasons.
fn report(post: &Post) {
    let t = use_t("c-moderation");
    let reasons = [
        ("SPAM", t.s("reason-spam", "Spam or scam")),
        ("HARASSMENT", t.s("reason-harassment", "Harassment or bullying")),
        ("HATE", t.s("reason-hate", "Hate speech")),
        ("VIOLENCE", t.s("reason-violence", "Violence or threats")),
        ("SEXUAL", t.s("reason-sexual", "Sexual or explicit content")),
        ("SELF_HARM", t.s("reason-self-harm", "Self-harm")),
        ("MISINFORMATION", t.s("reason-misinformation", "Misinformation")),
        ("ILLEGAL", t.s("reason-illegal", "Illegal content")),
        ("OTHER", t.s("reason-other", "Something else")),
    ];
    let choices: String = reasons
        .iter()
        .map(|(value, words)| {
            [
                r#"<label class=""#,
                CHOICE,
                r#""><input type="radio" name="report-reason" class="accent-site-accent" value=""#,
                value,
                "\">",
                &esc(words),
                "</label>",
            ]
            .concat()
        })
        .collect();
    let send = html("default", "default", DEFAULT, "send", t.s("submit-report", "Submit report"));
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("dialog-title", "Report content")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("dialog-description", "Tell us what's wrong. Reports are anonymous to the person you're reporting.")),
        r#"</p></div><fieldset class="space-y-1.5">"#,
        &choices,
        r#"</fieldset><textarea rows="3" maxlength="1000" class="flex w-full rounded-site border border-site-border bg-site-surface text-base sm:text-sm text-site-text placeholder:text-site-text-muted min-h-0 resize-none px-3 py-2" aria-label=""#,
        &esc(t.s("field-report-details", "Report details")),
        r#"" placeholder=""#,
        &esc(t.s("details-placeholder", "Add any details (optional)")),
        r#""></textarea><div class=""#,
        dialog::FOOTER,
        "\">",
        &html("ghost", "default", GHOST, "cancel", t.s("cancel", "Cancel")),
        &send,
        "</div>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::MD), &body, || {}) else { return };
    let Some(send) = find::<Element>(dialog.content(), "[data-act='send']") else { return };
    set_attr(&send, "disabled", Some(""));
    let picked = send.clone();
    dialog.on("change", move |_, _| set_attr(&picked, "disabled", None));
    let (open, id) = (dialog.clone(), post.id.clone());
    dialog.on("click", move |content, event| match dom::act(&event).as_deref() {
        Some("cancel") => open.close(),
        Some("send") => {
            let Some(reason) = find::<HtmlInputElement>(content, "input:checked").map(|input| input.value()) else {
                return;
            };
            let details = find::<HtmlTextAreaElement>(content, "textarea").map(|area| area.value()).unwrap_or_default();
            set_attr(&send, "disabled", Some(""));
            let (open, send, id) = (open.clone(), send.clone(), id.clone());
            spawn_local(async move {
                if send_report(&id, &reason, details.trim()).await {
                    open.close();
                } else {
                    set_attr(&send, "disabled", None);
                }
            });
        }
        _ => {}
    });
}

async fn send_report(id: &str, reason: &str, details: &str) -> bool {
    let t = use_t("c-moderation");
    let tl = use_t("my-reports");
    let details = (!details.is_empty()).then_some(details);
    let body = Report { entity_type: "rmhark", entity_id: id, reason, details };
    match api::send::<Answer>("POST", "/api/moderation/report", &body).await {
        Ok(sent) => {
            let toast = if sent.already_reported {
                Toast::new(Kind::Info, tl.s("already-reported", "You already have an open report on this."))
            } else {
                Toast::new(Kind::Success, t.s("toast-success", "Thanks — our team will review this."))
            };
            toast.action(tl.s("view-reports", "Your reports"), || go("/settings/security")).show();
            true
        }
        Err(refused) => {
            toast::error(if refused.status == 401 {
                t.s("toast-sign-in", "Please sign in to report content.")
            } else {
                t.s("toast-error", "Could not submit report. Please try again.")
            });
            false
        }
    }
}
