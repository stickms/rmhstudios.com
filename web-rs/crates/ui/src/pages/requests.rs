//! /messages/requests: the desk where a stranger's one message waits, still sealed to its sender. Reading it here
//! marks nothing; only Accept opens the conversation.

use leptos::prelude::*;
use serde::Deserialize;

use super::messages::{Person, button, face, name_of, now, when};
use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::Variant;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    requests: Vec<Request>,
    #[serde(default)]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    sender: Person,
    content: String,
    created_at: String,
}

pub fn asks(address: &Address) -> Vec<String> {
    let cursor = address.query("cursor").map_or_else(String::new, |c| ["?cursor=", &segment(c)].concat());
    vec!["/api/auth/get-session".into(), ["/api/messages/requests", &cursor].concat()]
}

fn act(name: &str, variant: Variant, label: &str, about: &str) -> String {
    button(variant, name, None, label, &["aria-label=\"", &esc(about), "\""].concat())
}

fn row(request: &Request) -> String {
    let t = use_t("message-requests");
    let name = name_of(&request.sender);
    let named = |key: &str, english: &'static str| t.s(key, english).replace("{{name}}", name);
    [
        "<li class=\"mail-hole mail-ask\" data-id=\"",
        &esc(&request.id),
        "\" data-sender=\"",
        &esc(&request.sender.id),
        "\" data-name=\"",
        &esc(name),
        "\"><div class=\"mail-ask__who\">",
        &face(request.sender.image.as_deref(), 44),
        "<span class=\"mail-name\"><bdi>",
        &esc(name),
        "</bdi></span>",
        &when(&request.created_at, now()),
        "</div><p class=\"mail-ask__words\" dir=\"auto\">",
        &esc(&request.content),
        "</p><div class=\"mail-ask__acts\">",
        &act(
            "accept",
            Variant::Primary,
            t.s("accept", "Accept"),
            &named("accept-label", "Accept message request from {{name}}"),
        ),
        &act(
            "decline",
            Variant::Default,
            t.s("decline", "Decline"),
            &named("decline-label", "Decline message request from {{name}}"),
        ),
        &act("block", Variant::Default, t.s("block", "Block"), &named("block-label", "Block {{name}}")),
        &act(
            "report",
            Variant::Default,
            use_t("notifications-inbox").s("talk-report", "Report"),
            &use_t("notifications-inbox").s("talk-report-person", "Report {{name}}").replace("{{name}}", name),
        ),
        "</div></li>",
    ]
    .concat()
}

/// The words the browser writes itself.
fn words() -> String {
    let t = use_t("message-requests");
    let pairs = [
        ("block-title", t.s("block-confirm-title", "Block {{name}}?")),
        (
            "block-about",
            t.s(
                "block-confirm-description",
                "They will not be able to message you or see your posts, and this request is declined.",
            ),
        ),
        ("block", t.s("block", "Block")),
        ("blocked", t.s("blocked", "Blocked {{name}}.")),
        ("declined", t.s("declined", "Request declined.")),
        ("accepted", t.s("accepted", "Accepted. You can now message {{name}}.")),
        ("failed", t.s("decide-failed", "Could not update the request.")),
    ];
    let mut html = String::from("<template class=\"talk-t-words\"><p");
    for (name, said) in pairs {
        html += &[" data-", name, "=\"", &esc(said), "\""].concat();
    }
    html + "></p></template>"
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("message-requests");
    let title = t.s("page-title", "Message requests");
    let about = t.s(
        "page-description",
        "First messages from people who cannot message you directly. Declining does not tell them.",
    );
    if answers.0.is_empty() {
        return super::messages::for_a_visitor(address, title, about);
    }
    let found: Page = answers.found(1)?;
    let empty = [
        "<div class=\"mail-ask__none\"><h2>",
        &esc(t.s("empty-title", "No message requests")),
        "</h2><p>",
        &esc(t.s("empty-description", "When someone who cannot message you directly writes to you, it waits here.")),
        "</p></div>",
    ]
    .concat();
    let rows: String = found.requests.iter().map(row).collect();
    let more = found.next_cursor.as_deref().map_or_else(String::new, |c| {
        [
            "<a class=\"talk-link\" href=\"/messages/requests?cursor=",
            &esc(&segment(c)),
            "\">",
            &esc(t.s("load-more", "Load more")),
            "</a>",
        ]
        .concat()
    });
    let html = [
        "<header class=\"mail-ask__head\"><a class=\"talk-icon\" href=\"/messages\" aria-label=\"",
        &esc(t.s("back-to-messages", "Messages")),
        "\">",
        &markup(Icon::ArrowLeft, "size-5 rtl:-scale-x-100"),
        "</a><h1>",
        &esc(title),
        "</h1></header><p class=\"mail-ask__about\">",
        &esc(about),
        "</p><ul class=\"mail-rows\" aria-label=\"",
        &esc(t.s("list-label", "Message requests")),
        "\"",
        if rows.is_empty() { " hidden" } else { "" },
        ">",
        &rows,
        "</ul><div class=\"mail-ask__empty\"",
        if rows.is_empty() { "" } else { " hidden" },
        ">",
        &empty,
        "</div>",
        &more,
        &words(),
    ]
    .concat();
    let view = view! {
        <div data-slot="site-main-column" class="mail-page w-full min-w-0">
            <div class="mail-desk mail-requests" inner_html=html></div>
        </div>
    };
    Some(drawn(view)?.with_head(Head {
        title: format!("{title} | RMH Studios"),
        description: about.to_owned(),
        path: address.path.to_string(),
        hidden: true,
        ..Head::default()
    }))
}
