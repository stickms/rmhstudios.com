//! /rmhladder/referrals: the referrals members offer, the reader's own and the ones they asked for. A filter is this
//! page at `?q=`, which the browser asks for and takes the lists from.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::Address;
use site_ui::address::segment;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn, Head, Page, drawn};

use super::{answer, kit};

/// `REFERRAL_MAX_CAPACITY` of `lib/rmhladder/community.ts`.
const MAX_CAPACITY: usize = 10;

pub const PAGE: Page = Page {
    path: "/rmhladder/referrals",
    route: "/rmhladder/referrals",
    title: "Referral Board | RMH Ladder",
    description: "Offer a referral at your company, or ask a member for one.",
    script: true,
    bare: true,
    parts: &["ladder_desk"],
    member_asks: Some(|address| {
        vec![match address.query("q") {
            Some(q) => format!("/api/rmhladder/referrals?q={}", segment(q)),
            None => "/api/rmhladder/referrals".to_owned(),
        }]
    }),
    draw,
    ..site_ui::pages::PAGE
};

#[derive(Deserialize)]
struct Board {
    offers: Vec<Offer>,
    mine: Vec<Mine>,
    sent: Vec<Sent>,
}

#[derive(Deserialize)]
struct Person {
    id: String,
    name: Option<String>,
    username: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    id: String,
    company_name: String,
    roles: String,
    note: Option<String>,
    spots_left: usize,
    referrer: Person,
    my_request: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    id: String,
    company_name: String,
    roles: String,
    status: String,
    requests: Vec<Request>,
}

#[derive(Deserialize)]
struct Request {
    id: String,
    pitch: String,
    status: String,
    applicant: Person,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sent {
    id: String,
    status: String,
    company_name: String,
    roles: String,
    referrer: Person,
}

fn status_label(status: &str) -> String {
    let words = use_t("f-ladder-homes");
    match status {
        "pending" => words.s("rb-status-pending", "Waiting"),
        "accepted" => words.s("rb-status-accepted", "Accepted"),
        "passed" => words.s("rb-status-passed", "Passed"),
        "withdrawn" => words.s("rb-status-withdrawn", "Withdrawn"),
        other => return other.to_owned(),
    }
    .to_owned()
}

fn person(p: &Person) -> AnyView {
    let href = format!("/u/{}", segment(p.username.as_deref().unwrap_or(&p.id)));
    let name = p.name.as_deref().or(p.username.as_deref()).unwrap_or("Member").to_owned();
    view! {
        <a href=href class="lxh-person font-medium text-site-accent hover:underline">
            {name}
        </a>
    }
    .into_any()
}

fn badge(success: bool, class: &'static str, text: String) -> AnyView {
    let classes = if class.is_empty() { "lx-badge".to_owned() } else { format!("lx-badge {class}") };
    view! {
        <span data-slot="lx-badge" data-variant=if success { "success" } else { "default" } class=classes>
            {success.then(|| icon(Icon::Check, ""))}
            {text}
        </span>
    }
    .into_any()
}

fn act(
    class: &'static str,
    variant: &'static str,
    mark: Option<Icon>,
    label: &'static str,
    what: &'static str,
    id: &str,
) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="lx-button"
            data-variant=variant
            data-size="sm"
            class=format!("lx-btn {class}")
            data-lx-act=what
            data-id=id.to_owned()
        >
            {mark.map(|mark| icon(mark, ""))}
            {label}
        </button>
    }
    .into_any()
}

fn entry(data: &'static str, max: u32, required: bool) -> AnyView {
    view! { <input data-slot="lx-input" class="lx-field" name=data maxlength=max required=required /> }.into_any()
}

fn labelled(class: &'static str, label: &'static str, control: AnyView) -> AnyView {
    view! {
        <label class=class>
            <span class="text-site-text-muted">{label}</span>
            {control}
        </label>
    }
    .into_any()
}

fn offer_form() -> AnyView {
    let words = use_t("f-ladder-homes");
    let capacities = (1..=MAX_CAPACITY).map(|n| (n.to_string(), n.to_string())).collect();
    view! {
        <form
            class="mt-3 space-y-3 py-5"
            data-lx-form="referral-offer"
            data-say-done=words.s("rb-offer-posted", "Offer posted.")
            hidden=true
        >
            <div class="grid gap-3 sm:grid-cols-2">
                {labelled("space-y-1 text-sm", words.s("rb-company", "Company you work at"), entry("companyName", 120, true))}
                {labelled("space-y-1 text-sm", words.s("rb-roles", "Roles you can refer for"), entry("roles", 200, true))}
                {labelled(
                    "space-y-1 text-sm",
                    words.s("rb-capacity", "How many referrals can you give?"),
                    kit::select("", "default", None, "capacity", capacities, "3"),
                )}
            </div>
            {labelled(
                "block space-y-1 text-sm",
                words.s("rb-note", "What you look for in a request (optional)"),
                kit::textarea("", "note", 3, Some(500), ""),
            )}
            {kit::loading_button(
                "submit",
                "default",
                "default",
                "",
                words.s("rb-post", "Post offer").to_owned(),
                "",
                true,
            )}
        </form>
    }
    .into_any()
}

/// The pitch form, cloned into an offer when the reader asks.
fn request_form() -> AnyView {
    let words = use_t("f-ladder-homes");
    view! {
        <template data-lx-request="">
            <form class="space-y-2" data-lx-form="referral-ask" data-say-done=words.s("rb-request-sent", "Request sent.")>
                <textarea
                    data-slot="lx-textarea"
                    dir="auto"
                    class="lx-field lx-field--area"
                    name="pitch"
                    maxlength="600"
                    rows="4"
                    aria-label=words.s("rb-pitch-label", "Your pitch")
                    placeholder=words
                        .s("rb-pitch", "Who you are, the role you are targeting, and why you fit (20–600 characters).")
                ></textarea>
                <div class="flex gap-2">
                    {kit::loading_button(
                        "submit",
                        "default",
                        "sm",
                        "",
                        words.s("rb-send", "Send request").to_owned(),
                        "",
                        true,
                    )}
                    <button
                        type="button"
                        data-slot="lx-button"
                        data-variant="ghost"
                        data-size="sm"
                        class="lx-btn"
                        data-lx-act="referral-ask-cancel"
                    >
                        {words.s("rb-cancel", "Cancel")}
                    </button>
                </div>
            </form>
        </template>
    }
    .into_any()
}

fn mine(offers: &[Mine]) -> Option<AnyView> {
    let words = use_t("f-ladder-homes");
    (!offers.is_empty()).then(|| {
        view! {
            <section aria-labelledby="rb-mine" class="space-y-3">
                <h2 id="rb-mine" class="lxh-h">
                    {words.s("rb-mine", "Your offers")}
                </h2>
                {offers
                    .iter()
                    .map(|o| {
                        let open = o.status == "open";
                        let waiting = o.requests.iter().any(|r| r.status == "pending");
                        view! {
                            <div class="lxh-card grid gap-3" data-action=waiting.then_some("")>
                                <div class="flex flex-row items-center justify-between gap-2">
                                    <div class="lxh-card__title">
                                        <span class="lxh-card__company">{o.company_name.clone()}</span>
                                        <span class="lxh-card__roles">{o.roles.clone()}</span>
                                    </div>
                                    <div class="flex items-center gap-2">
                                        {badge(
                                            open,
                                            "",
                                            if open { words.s("rb-open", "Open") } else { words.s("rb-closed", "Closed") }
                                                .to_owned(),
                                        )}
                                        {open
                                            .then(|| {
                                                act(
                                                    "min-h-11",
                                                    "ghost",
                                                    None,
                                                    words.s("rb-close", "Close offer"),
                                                    "referral-close",
                                                    &o.id,
                                                )
                                            })}
                                    </div>
                                </div>
                                <div class="space-y-2">
                                    {if o.requests.is_empty() {
                                        view! {
                                            <p class="text-sm text-site-text-muted">
                                                {words.s("rb-no-requests", "No requests yet.")}
                                            </p>
                                        }
                                            .into_any()
                                    } else {
                                        o
                                            .requests
                                            .iter()
                                            .map(|r| {
                                                view! {
                                                    <div class="lxh-req text-sm">
                                                        <div class="flex flex-wrap items-center gap-2">
                                                            {person(&r.applicant)}
                                                            {badge(false, "", status_label(&r.status))}
                                                            {(r.status == "pending")
                                                                .then(|| {
                                                                    view! {
                                                                        <span class="ms-auto flex gap-2">
                                                                            {act(
                                                                                "min-h-11",
                                                                                "default",
                                                                                Some(Icon::Check),
                                                                                words.s("rb-accept", "Accept"),
                                                                                "referral-accept",
                                                                                &r.id,
                                                                            )}
                                                                            {act(
                                                                                "min-h-11",
                                                                                "default",
                                                                                Some(Icon::X),
                                                                                words.s("rb-pass", "Pass"),
                                                                                "referral-pass",
                                                                                &r.id,
                                                                            )}
                                                                        </span>
                                                                    }
                                                                })}
                                                        </div>
                                                        <p class="mt-2 whitespace-pre-line text-site-text-muted">
                                                            {r.pitch.clone()}
                                                        </p>
                                                    </div>
                                                }
                                            })
                                            .collect_view()
                                            .into_any()
                                    }}
                                </div>
                            </div>
                        }
                    })
                    .collect_view()}
            </section>
        }
        .into_any()
    })
}

fn sent(requests: &[Sent]) -> Option<AnyView> {
    let words = use_t("f-ladder-homes");
    (!requests.is_empty()).then(|| {
        view! {
            <section aria-labelledby="rb-sent" class="space-y-3">
                <h2 id="rb-sent" class="lxh-h">
                    {words.s("rb-sent", "Your requests")}
                </h2>
                <ul class="space-y-2">
                    {requests
                        .iter()
                        .map(|r| {
                            view! {
                                <li
                                    class="lxh-sent flex flex-wrap items-center gap-2 text-sm"
                                    data-action=(r.status == "pending").then_some("")
                                >
                                    <span class="font-medium text-site-text">{r.company_name.clone()}</span>
                                    <span class="text-site-text-muted">{r.roles.clone()}</span>
                                    {badge(r.status == "accepted", "", status_label(&r.status))}
                                    {(r.status == "accepted")
                                        .then(|| {
                                            view! {
                                                <span class="text-site-text-muted">
                                                    {words.s("rb-accepted-by", "Reach out to")} " " {person(&r.referrer)}
                                                </span>
                                            }
                                        })}
                                    {(r.status == "pending")
                                        .then(|| {
                                            act(
                                                "ms-auto min-h-11",
                                                "ghost",
                                                None,
                                                words.s("rb-withdraw", "Withdraw"),
                                                "referral-withdraw",
                                                &r.id,
                                            )
                                        })}
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
        .into_any()
    })
}

fn open_offers(offers: &[Offer]) -> AnyView {
    let words = use_t("f-ladder-homes");
    if offers.is_empty() {
        return kit::empty_state(
            words.s("rb-empty-title", "No open offers").to_owned(),
            words.s("rb-empty-body", "Be the first: offer a referral at your company.").to_owned(),
            None,
        );
    }
    view! {
        <ul class="lxh-cabinet" data-ground="board">
            {offers
                .iter()
                .map(|o| {
                    let spots = words
                        .count("rb-spots", "{{count}} spot left", "{{count}} spots left", o.spots_left)
                        .into_owned();
                    let foot = match &o.my_request {
                        Some(status) => {
                            let asked = words
                                .with("rb-asked", "You asked — {{status}}", &[("status", &status_label(status))])
                                .into_owned();
                            Some(badge(false, "", asked))
                        }
                        None if o.spots_left == 0 => None,
                        None => {
                            Some(
                                act(
                                    "min-h-11",
                                    "default",
                                    None,
                                    words.s("rb-ask", "Ask for a referral"),
                                    "referral-ask",
                                    &o.id,
                                ),
                            )
                        }
                    };
                    view! {
                        <li class="lxh-hole">
                            <div class="lxh-hole__head">
                                <span class="lxh-hole__company">{o.company_name.clone()}</span>
                                <span class="lxh-hole__roles">{o.roles.clone()}</span>
                                {badge(false, "lxh-hole__spots", spots)}
                            </div>
                            <p class="lxh-hole__by">
                                {words.s("rb-by", "Offered by")} " " {person(&o.referrer)}
                            </p>
                            {o
                                .note
                                .clone()
                                .filter(|note| !note.is_empty())
                                .map(|note| {
                                    view! { <p class="mt-2 whitespace-pre-line text-sm text-site-text-muted">{note}</p> }
                                })}
                            <div class="lxh-hole__foot">{foot}</div>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
    .into_any()
}

fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let board: Board = answer(answers)?;
    let words = use_t("f-ladder-homes");
    let q = address.query("q").unwrap_or_default().to_owned();
    let body = view! {
        <div class="lxp-holes lx-neutral" data-ground="paper" data-lx-desk="referrals">
            <div class="lxh-wrap space-y-6">
                <header class="lxh-head space-y-3">
                    <h1 class="lxh-head__title">{words.s("rb-holes-title", "Someone on the inside, one pigeonhole each")}</h1>
                    <p class="lxh-intro">
                        {words
                            .s(
                                "rb-intro",
                                "Members offer a few referrals at their company. Ask with a short pitch; the member accepts or passes. Employers are self-reported and not verified.",
                            )}
                    </p>
                    <button
                        type="button"
                        data-slot="lx-button"
                        data-variant="default"
                        data-size="default"
                        class="lx-btn min-h-11"
                        aria-expanded="false"
                        data-lx-act="referral-offer"
                    >
                        {words.s("rb-offer-cta", "Offer a referral")}
                    </button>
                    {offer_form()}
                </header>
                <hr class="lxs-rule" aria-hidden="true" />
                <div class="contents" data-lx-swap="mine">
                    {mine(&board.mine)}
                    {sent(&board.sent)}
                </div>
                <section aria-labelledby="rb-board" class="space-y-3">
                    <div class="flex flex-wrap items-center justify-between gap-2">
                        <h2 id="rb-board" class="lxh-h">
                            {words.s("rb-board", "Open offers")}
                        </h2>
                        <input
                            data-slot="lx-input"
                            class="lx-field max-w-xs"
                            type="search"
                            name="q"
                            value=q
                            maxlength="120"
                            placeholder=words.s("rb-search", "Filter by company…")
                            aria-label=words.s("rb-search-label", "Filter offers by company")
                        />
                    </div>
                    <div data-lx-swap="board">
                        {open_offers(&board.offers)}
                    </div>
                </section>
            </div>
            {request_form()}
        </div>
    }
    .into_any();
    let head = Head {
        title: PAGE.title.to_owned(),
        description: PAGE.description.to_owned(),
        path: PAGE.path.to_owned(),
        hidden: true,
        ..Head::default()
    };
    Some(drawn(crate::pages::shell::frame(body))?.with_head(head))
}
