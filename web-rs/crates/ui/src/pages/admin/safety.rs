//! /admin/safety (`safety.tsx`, `LinkRulesAdmin.tsx`, `ViewAsAdmin.tsx`): the domains behind the /out warning, and
//! what a member sees. `?tab=view-as&user=<handle or id>`; every such look is written to the audit log by the server.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href};
use crate::i18n::use_t;

#[derive(Deserialize)]
struct Rules {
    items: Vec<Rule>,
}

#[derive(Deserialize)]
struct Rule {
    domain: String,
    kind: String,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewAs {
    member: Member,
    entitlements: Entitlements,
    mutes: Vec<Brief>,
    blocks: Vec<Brief>,
    blocked_by: Vec<Brief>,
    muted_words: Vec<String>,
    feed: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    created_at: String,
    banned_until: Option<String>,
}

#[derive(Deserialize)]
struct Entitlements {
    tier: String,
}

#[derive(Deserialize)]
struct Brief {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    author: Option<String>,
    text: String,
}

fn label(handle: Option<&str>, name: Option<&str>, id: &str) -> String {
    handle.or(name).filter(|s| !s.is_empty()).unwrap_or(id).to_owned()
}

fn view_as(address: &Address) -> bool {
    address.query("tab") == Some("view-as")
}

fn user(address: &Address) -> Option<&str> {
    address.query("user").map(str::trim).filter(|v| !v.is_empty() && !v.find('@').is_some_and(|at| at > 0))
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    if view_as(address) {
        desk::asks(user(address).map(|u| href("/api/admin/view-as", &[("user", Some(u))])))
    } else {
        desk::asks(["/api/admin/link-rules".to_owned()])
    }
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-safety");
    let current = if view_as(address) { "view-as" } else { "links" };
    let tabs = desk::tabs(
        t.s("admin-title", "Safety Tools"),
        "/admin/safety",
        "tab",
        current,
        vec![
            ("links", t.s("admin-tab-links", "Link warnings").to_owned(), None),
            ("view-as", t.s("admin-tab-view-as", "View as member").to_owned(), None),
        ],
    );
    let body = if view_as(address) { looking(address, answers) } else { links(answers) };
    let frame = Frame::of("/admin/safety").title(t.s("admin-title", "Safety Tools"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn links(answers: &Answers) -> AnyView {
    let t = use_t("f-safety");
    let add = view! {
        <form class="dk-form" data-send="POST" data-to="/api/admin/link-rules">
            <div class="dk-form__row">
                {desk::field(
                    t.s("rules-domain-label", "Domain"),
                    view! { <input name="domain" minlength="3" required="" placeholder=t.s("rules-domain", "example.com") /> },
                )}
                {desk::field(
                    t.s("rules-kind-label", "Rule type"),
                    view! {
                        <select name="kind">
                            <option value="DENY">{t.s("rules-deny", "Block")}</option>
                            <option value="ALLOW">{t.s("rules-allow", "Allow")}</option>
                        </select>
                    },
                )}
                {desk::field(t.s("rules-note", "Note (optional)"), view! { <input name="note" maxlength="200" /> })}
            </div>
            <button type="submit" class="dk-btn">{t.s("rules-add", "Add rule")}</button>
        </form>
    };
    let list = match answers.found::<Rules>(1) {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => desk::empty(t.s("rules-empty", "No rules yet.")),
        Some(of) => {
            let rows = of
                .items
                .into_iter()
                .map(|r| {
                    let kind = if r.kind == "DENY" {
                        desk::badge(t.s("rules-deny", "Block"), Tone::Bad)
                    } else {
                        desk::badge(t.s("rules-allow", "Allow"), Tone::Good)
                    };
                    let remove = Act::new(
                        t.s("rules-remove", "Remove rule"),
                        "DELETE",
                        href("/api/admin/link-rules", &[("domain", Some(&r.domain))]),
                    )
                    .view();
                    view! {
                        <tr>
                            {desk::cell(kind)}
                            {desk::cell(view! { <code>{r.domain}</code> })}
                            {desk::cell(view! { <span dir="auto">{r.note}</span> })}
                            {desk::cell(remove)}
                        </tr>
                    }
                    .into_any()
                })
                .collect();
            // A rule another admin removed first is refused: the list is drawn again.
            let table = desk::table(
                t.s("admin-tab-links", "Link warnings"),
                vec![
                    desk::col(t.s("rules-kind-label", "Rule type")),
                    desk::col(t.s("rules-domain-label", "Domain")),
                    desk::col(t.s("desk-col-note", "Note")),
                    desk::col(""),
                ],
                rows,
            );
            view! { <div class="dk-rules" data-stale="">{table}</div> }.into_any()
        }
    };
    let intro = t.s(
        "rules-intro",
        "Links to blocked domains, and to domains that only just started appearing, open a warning page first. Allowed domains skip the new-domain warning.",
    );
    view! { <p class="dk-about">{intro}</p> {add} {list} }.into_any()
}

fn looking(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-safety");
    let value = user(address).unwrap_or_default().to_owned();
    let form = desk::filters(
        "/admin/safety",
        vec![("tab", "view-as".to_owned())],
        desk::field(
            t.s("viewas-placeholder", "Handle or user id"),
            view! { <input name="user" value=value required="" autocomplete="off" autocapitalize="none" spellcheck="false" /> },
        ),
    );
    let found = user(address).map(|_| match answers.found::<ViewAs>(1) {
        Some(of) => member(of),
        None => {
            let said = answers
                .0
                .get(1)
                .and_then(|a| serde_json::from_slice::<serde_json::Value>(&a.body).ok())
                .and_then(|v| v["error"].as_str().map(str::to_owned))
                .unwrap_or_else(|| t.s("viewas-failed", "Lookup failed").to_owned());
            view! { <p class="dk-empty" role="alert">{said}</p> }.into_any()
        }
    });
    let intro = t.s(
        "viewas-intro",
        "See a member’s mutes, blocks, plan and the top of their For You feed. Read-only, and every lookup is recorded in the audit log.",
    );
    view! { <p class="dk-about">{intro}</p> {form} {found} }.into_any()
}

fn member(of: ViewAs) -> AnyView {
    let t = use_t("f-safety");
    let day = |at: &str| at.get(..10).unwrap_or(at).to_owned();
    let m = of.member;
    let mut meta = t
        .with(
            "viewas-meta",
            "Plan: {{tier}} · joined {{date}}",
            &[("tier", &of.entitlements.tier), ("date", &day(&m.created_at))],
        )
        .into_owned();
    if let Some(until) = m.banned_until.as_deref() {
        meta.push_str(" · ");
        meta.push_str(&t.with("viewas-banned", "suspended until {{date}}", &[("date", &day(until))]));
    }
    let list = |title: &'static str, users: &[Brief]| {
        let said = users.iter().map(|u| label(u.handle.as_deref(), u.name.as_deref(), &u.id)).collect::<Vec<_>>();
        let said = if said.is_empty() { t.s("viewas-none", "None").to_owned() } else { said.join(", ") };
        desk::section(format!("{title} ({})", users.len()), view! { <p dir="auto">{said}</p> })
    };
    let words = if of.muted_words.is_empty() { "—".to_owned() } else { of.muted_words.join(", ") };
    let feed = of
        .feed
        .into_iter()
        .map(|i| {
            let who = i.author.unwrap_or_else(|| i.kind.clone());
            let text = if i.text.is_empty() { format!("({})", i.kind) } else { i.text };
            view! { <li><div class="dk-rows__what"><p dir="auto"><b>{who}</b> " " {text}</p></div></li> }
        })
        .collect_view();
    view! {
        <section class="dk-section">
            <h2 dir="auto">{label(m.handle.as_deref(), m.name.as_deref(), &m.id)}</h2>
            <p class="dk-note">{meta}</p>
        </section>
        {list(t.s("viewas-mutes", "Muted accounts"), &of.mutes)}
        {list(t.s("viewas-blocks", "Blocked accounts"), &of.blocks)}
        {list(t.s("viewas-blocked-by", "Blocked by"), &of.blocked_by)}
        {desk::section(
            format!("{} ({})", t.s("viewas-words", "Muted words"), of.muted_words.len()),
            view! { <p dir="auto">{words}</p> },
        )}
        {desk::section(t.s("viewas-feed", "Top of their For You feed"), view! { <ul class="dk-rows">{feed}</ul> })}
    }
    .into_any()
}
