//! /rmhladder/offers: what was offered, side by side, and the dialogs that record, change and decide on one.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use site_ui::Address;
use site_ui::calc::html::esc;
use site_ui::dates::{Day, Moment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn, Page, drawn};

use super::totals::{Amounts, Highest, highest, totals};
use super::{answer, head, kit, money};

/// `CURRENCY_CODES` of `lib/rmhladder/offers.ts`, which the server holds an offer to.
const CURRENCIES: &str = include_str!("currencies.txt");

pub const PAGE: Page = Page {
    path: "/rmhladder/offers",
    route: "/rmhladder/offers",
    title: "Offers | RMH Ladder | RMH Studios",
    script: true,
    bare: true,
    parts: &["ladder_desk"],
    member_asks: Some(|_| vec!["/api/rmhladder/offers".to_owned()]),
    draw,
    ..site_ui::pages::PAGE
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Read {
    offers: Vec<Offer>,
    pending: Vec<Pending>,
    open_applications: Vec<Open>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    id: String,
    application_id: String,
    #[serde(flatten)]
    amounts: Amounts,
    equity_note: Option<String>,
    location: Option<String>,
    remote: Option<String>,
    pto_days: Option<i64>,
    start_date: Option<String>,
    deadline: Option<String>,
    notes: Option<String>,
    state: String,
    revisions: Vec<Revision>,
    company: String,
    title: String,
    posting_pay: Option<Posting>,
}

#[derive(Deserialize)]
struct Revision {
    at: String,
    previous: Amounts,
}

#[derive(Deserialize)]
struct Posting {
    min: i64,
    max: i64,
    currency: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    application_id: String,
    company: String,
    title: String,
}

#[derive(Deserialize)]
struct Open {
    id: String,
    company: String,
    title: String,
}

/// `formatDay`: a calendar day, which no time zone moves.
fn day(value: &str) -> String {
    Moment::read(&format!("{value}T00:00:00Z")).map_or_else(|| value.to_owned(), |m| m.day(Day::Medium))
}

fn period(period: &str) -> &'static str {
    let words = use_t("ladder-offers");
    match period {
        "hour" => words.s("compare.perHour", "per hour"),
        "month" => words.s("compare.perMonth", "per month"),
        _ => words.s("compare.perYear", "per year"),
    }
}

fn none() -> AnyView {
    let words = use_t("ladder-offers");
    view! { <span aria-label=words.s("compare.notStated", "Not stated")>"—"</span> }.into_any()
}

fn meta(html: String) -> AnyView {
    view! { <span class="t-meta block" inner_html=html></span> }.into_any()
}

fn said(text: &str) -> String {
    esc(text).to_string()
}

fn mark(on: bool) -> Option<AnyView> {
    let words = use_t("ladder-offers");
    on.then(|| {
        view! { <span class="t-label ms-2 text-site-text">{words.s("compare.highest", "Highest")}</span> }.into_any()
    })
}

/// The comparison's rows but the first-year total, which heads each sheet.
fn rows(o: &Offer, top: &Highest) -> Vec<(&'static str, AnyView)> {
    let words = use_t("ladder-offers");
    let amounts = &o.amounts;
    let currency = amounts.currency.as_str();
    let money_of = |minor: i64| money::minor(minor, currency);
    let count = totals(amounts);
    let state = match o.state.as_str() {
        "accepted" => words.s("compare.accepted", "Accepted"),
        "declined" => words.s("compare.declined", "Declined"),
        _ => words.s("compare.open", "Open"),
    };
    let hours = (amounts.pay_period == "hour").then_some(amounts.hours_per_week).flatten().filter(|h| *h > 0);
    let posting = o.posting_pay.as_ref().map(|p| {
        words
            .with(
                "compare.posting",
                "Posting: {{min}} to {{max}} per year",
                &[("min", &money::major(p.min, &p.currency)), ("max", &money::major(p.max, &p.currency))],
            )
            .into_owned()
    });
    let revised = o.revisions.last().map(|last| {
        let was = &last.previous;
        words
            .with(
                "compare.revised",
                "Revised on {{date}}, base was {{amount}} {{period}}",
                &[
                    ("date", &said(&day(&last.at.chars().take(10).collect::<String>()))),
                    ("amount", &money::minor(super::totals::minor(Some(&was.base_pay)), &was.currency)),
                    ("period", &period(&was.pay_period)),
                ],
            )
            .into_owned()
    });
    let base = view! {
        <span inner_html=format!("{} {}", money_of(super::totals::minor(Some(&amounts.base_pay))), period(&amounts.pay_period))></span>
        {hours
            .map(|hours| {
                view! {
                    <span class="t-meta block">
                        {words
                            .count(
                                "compare.hours",
                                "{{count}} hour a week",
                                "{{count}} hours a week",
                                usize::try_from(hours).unwrap_or(0),
                            )
                            .into_owned()}
                    </span>
                }
            })}
        {posting.map(meta)}
        {revised.map(meta)}
    }
    .into_any();
    let bonus = if amounts.bonus_amount.is_none() && amounts.bonus_percent.is_none() {
        none()
    } else {
        let percent = amounts.bonus_percent.map(|percent| {
            words.with("compare.bonusPercent", "{{percent}}% of base", &[("percent", &percent)]).into_owned()
        });
        view! {
            {money::html(money_of(count.bonus))}
            {percent.map(|text| view! { <span class="t-meta block">{text}</span> })}
        }
        .into_any()
    };
    let equity = match (&amounts.equity_grant, amounts.equity_years) {
        (Some(grant), Some(years)) => {
            let line = words
                .count(
                    "compare.equityGrant",
                    "{{grant}} over {{count}} year",
                    "{{grant}} over {{count}} years",
                    usize::try_from(years).unwrap_or(0),
                )
                .replace("{{grant}}", &money_of(super::totals::minor(Some(grant))));
            view! {
                {money::html(money_of(count.equity_per_year))}
                {meta(line)}
                {o
                    .equity_note
                    .clone()
                    .filter(|note| !note.is_empty())
                    .map(|note| view! { <span class="t-meta block">{note}</span> })}
            }
            .into_any()
        }
        _ => none(),
    };
    let strong = |amount: i64, on: bool| {
        view! {
            <span class="font-semibold">
                {money::html(money_of(amount))}
                {mark(on)}
            </span>
        }
        .into_any()
    };
    let plain = |text: Option<String>| text.map_or_else(none, |text| text.into_any());
    vec![
        (words.s("compare.state", "Status"), state.into_any()),
        (words.s("compare.base", "Base salary"), base),
        (words.s("compare.annualBase", "Base for a year"), money::html(money_of(count.annual_base))),
        (words.s("compare.bonus", "Target bonus"), bonus),
        (
            words.s("compare.signOn", "Sign-on"),
            amounts.sign_on.as_deref().map_or_else(none, |v| money::html(money_of(super::totals::minor(Some(v))))),
        ),
        (words.s("compare.equity", "Equity per year"), equity),
        (words.s("compare.yearly", "Yearly total after year one"), strong(count.yearly, top.yearly.contains(&o.id))),
        (words.s("compare.location", "Location"), plain(o.location.clone())),
        (
            words.s("compare.remote", "Work setup"),
            plain(match o.remote.as_deref() {
                Some("onsite") => Some(words.s("remote.onsite", "On-site").to_owned()),
                Some("hybrid") => Some(words.s("remote.hybrid", "Hybrid").to_owned()),
                Some("remote") => Some(words.s("remote.remote", "Remote").to_owned()),
                _ => None,
            }),
        ),
        (
            words.s("compare.pto", "Paid time off"),
            plain(o.pto_days.map(|days| {
                words
                    .count("compare.ptoDays", "{{count}} day", "{{count}} days", usize::try_from(days).unwrap_or(0))
                    .into_owned()
            })),
        ),
        (words.s("compare.start", "Start date"), plain(o.start_date.as_deref().map(day))),
        (words.s("compare.deadline", "Decision deadline"), plain(o.deadline.as_deref().map(day))),
        (
            words.s("compare.notes", "Notes"),
            o.notes
                .clone()
                .filter(|n| !n.is_empty())
                .map_or_else(none, |notes| view! { <span class="whitespace-pre-wrap">{notes}</span> }.into_any()),
        ),
    ]
}

fn small(label: &'static str, open: String) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="lx-button"
            data-variant="default"
            data-size="sm"
            class="lx-btn"
            data-lx-open=open
        >
            {label}
        </button>
    }
    .into_any()
}

fn mini(label: &'static str, mark: Icon, open: String) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="lx-button"
            data-variant="ghost"
            data-size="icon-xs"
            class="lx-btn"
            aria-label=label
            title=label
            data-lx-open=open
        >
            {icon(mark, "")}
        </button>
    }
    .into_any()
}

fn sheet(o: &Offer, top: &Highest, candidates: &[Open]) -> AnyView {
    let words = use_t("ladder-offers");
    let id = o.id.as_str();
    let heading = format!("offer-h-{id}");
    let labelled_by = heading.clone();
    let rows = rows(o, top);
    let span = format!("grid-row:span {}", rows.len() + 3);
    let open = o.state == "open";
    let failed = words.s("compare.actionFailed", "That did not work. Try again.").to_owned();
    let first = money::minor(totals(&o.amounts).first_year, &o.amounts.currency);
    let edit = format!("offer-{id}");
    view! {
        <section role="listitem" aria-labelledby=labelled_by class="lxo-sheet" data-state=o.state.clone() style=span>
            <header class="lxo-sheet__head">
                <h2 id=heading class="lxo-sheet__company" dir="auto">
                    {o.company.clone()}
                </h2>
                <p class="lxo-sheet__title" dir="auto">
                    {o.title.clone()}
                </p>
            </header>
            <div class="lxo-sheet__hero">
                <p class="lxo-sheet__label">{words.s("compare.firstYear", "First-year total")}</p>
                <p class="lxo-sheet__figure" inner_html=first></p>
                {top
                    .first_year
                    .contains(id)
                    .then(|| view! { <p class="lxo-sheet__top">{words.s("compare.highest", "Highest")}</p> })}
            </div>
            {rows
                .into_iter()
                .map(|(label, cell)| {
                    view! {
                        <dl class="lxo-row">
                            <dt class="lxo-row__k">{label}</dt>
                            <dd class="lxo-row__v">{cell}</dd>
                        </dl>
                    }
                })
                .collect_view()}
            <div class="lxo-sheet__actions">
                <div class="flex flex-wrap items-center gap-2">
                    {open
                        .then(|| {
                            view! {
                                {small(words.s("compare.accept", "Accept"), format!("accept-{id}"))}
                                {small(words.s("compare.decline", "Decline"), format!("decline-{id}"))}
                            }
                        })}
                    {mini(words.s("compare.edit", "Edit"), Icon::Pencil, edit.clone())}
                    {mini(words.s("compare.delete", "Delete"), Icon::Trash2, format!("delete-offer-{id}"))}
                </div>
            </div>
            {form(edit, Some(o))}
            {open.then(|| accept(o, candidates))}
            {open
                .then(|| {
                    kit::confirm(
                        format!("decline-{id}"),
                        words.s("compare.declineTitle", "Decline this offer?").to_owned(),
                        words
                            .with(
                                "compare.declineBody",
                                "The offer from {{company}} is marked declined and leaves the comparison.",
                                &[("company", &o.company)],
                            )
                            .into_owned(),
                        words.s("compare.decline", "Decline").to_owned(),
                        None,
                        false,
                        "offer-decline",
                        o.id.clone(),
                        [String::new(), failed.clone()],
                        None,
                    )
                })}
            {kit::confirm(
                format!("delete-offer-{id}"),
                words.s("compare.deleteTitle", "Delete this offer?").to_owned(),
                words
                    .with(
                        "compare.deleteBody",
                        "The offer from {{company}} and its revisions are removed. The application stays.",
                        &[("company", &o.company)],
                    )
                    .into_owned(),
                words.s("compare.delete", "Delete").to_owned(),
                None,
                true,
                "offer-delete",
                o.id.clone(),
                [String::new(), failed],
                None,
            )}
        </section>
    }
    .into_any()
}

fn accept(o: &Offer, open: &[Open]) -> AnyView {
    let words = use_t("ladder-offers");
    let name = format!("accept-{}", o.id);
    let candidates: Vec<&Open> = open.iter().filter(|app| app.id != o.application_id).collect();
    // Each plural form of the toast, for the number the server answers.
    let mut forms = serde_json::Map::new();
    forms.insert(
        "one".to_owned(),
        json!(words.s("accept.done_one", "Offer accepted. {{count}} application withdrawn.")),
    );
    forms.insert(
        "other".to_owned(),
        json!(words.s("accept.done_other", "Offer accepted. {{count}} applications withdrawn.")),
    );
    for category in ["zero", "two", "few", "many"] {
        if let Some(form) = words.own(&format!("accept.done_{category}")) {
            forms.insert(category.to_owned(), json!(form));
        }
    }
    let description = words
        .with(
            "accept.description",
            "{{role}} at {{company}}. Tick any other applications to withdraw. Nothing is withdrawn unless you tick it.",
            &[("role", &o.title), ("company", &o.company)],
        )
        .into_owned();
    let body = view! {
        {kit::header(&name, words.s("accept.title", "Accept this offer?").to_owned(), description)}
        {if candidates.is_empty() {
            view! {
                <p class="t-body text-site-text-muted">
                    {words.s("accept.none", "You have no other open applications.")}
                </p>
            }
                .into_any()
        } else {
            view! {
                <fieldset class="max-h-64 overflow-y-auto">
                    <legend class="t-label pb-2">{words.s("accept.legend", "Withdraw these applications")}</legend>
                    {candidates
                        .iter()
                        .map(|app| {
                            view! {
                                <label class="flex min-h-11 items-center gap-3 border-b border-site-border py-2">
                                    <input type="checkbox" data-slot="lx-checkbox" class="lx-check" value=app.id.clone() />
                                    <span class="t-body">
                                        {app.title.clone()}
                                        <span class="t-meta block">{app.company.clone()}</span>
                                    </span>
                                </label>
                            }
                        })
                        .collect_view()}
                </fieldset>
            }
                .into_any()
        }}
        <div class="lx-dialog__footer">
            <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" data-lx-close="">
                {words.s("form.cancel", "Cancel")}
            </button>
            <button
                type="button"
                data-slot="lx-button"
                data-variant="primary"
                data-size="default"
                class="lx-btn"
                data-lx-act="offer-accept"
                data-id=o.id.clone()
                data-forms=Value::Object(forms).to_string()
                data-say-failed=words.s("compare.actionFailed", "That did not work. Try again.")
            >
                <span class="lx-btn__stack">
                    <span class="lx-btn__face">{words.s("accept.confirm", "Accept offer")}</span>
                    <span class="lx-btn__face is-invisible" aria-hidden="true">
                        {icon(Icon::LoaderCircle, "")}
                        {words.s("form.saving", "Saving…")}
                    </span>
                </span>
            </button>
        </div>
    }
    .into_any();
    kit::dialog(name, false, true, body)
}

fn labelled(wide: bool, id: &'static str, label: AnyView, control: AnyView, extra: Option<AnyView>) -> AnyView {
    view! {
        <div class=if wide { "space-y-2 sm:col-span-2" } else { "space-y-2" } data-lx-row=id>
            <label data-slot="lx-label" class="lx-label" for=id>
                {label}
            </label>
            {control}
            {extra}
        </div>
    }
    .into_any()
}

struct Entry {
    kind: &'static str,
    mode: Option<&'static str>,
    max: Option<u32>,
}

const DECIMAL: Entry = Entry { kind: "text", mode: Some("decimal"), max: None };
const NUMERIC: Entry = Entry { kind: "text", mode: Some("numeric"), max: None };
const DATE: Entry = Entry { kind: "date", mode: None, max: None };

/// `minor` is an amount the browser writes in the currency's own units when the form opens.
fn entry(id: &'static str, name: &'static str, of: Entry, value: String, minor: Option<String>) -> AnyView {
    view! {
        <input
            data-slot="lx-input"
            class="lx-field"
            id=id
            name=name
            type=of.kind
            inputmode=of.mode
            maxlength=of.max
            value=value
            data-minor=minor
        />
    }
    .into_any()
}

/// The dialog that records an offer on an application (filled in by the browser), and the pipeline's too.
pub fn record_form() -> AnyView {
    form("offer-new".to_owned(), None)
}

fn form(name: String, offer: Option<&Offer>) -> AnyView {
    let words = use_t("ladder-offers");
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let number = |value: Option<i64>| value.map(|n| n.to_string()).unwrap_or_default();
    let blank = Amounts { currency: "USD".to_owned(), pay_period: "year".to_owned(), ..Amounts::default() };
    let amounts = offer.map_or(&blank, |o| &o.amounts);
    let kind = if amounts.bonus_amount.is_some() {
        "amount"
    } else if amounts.bonus_percent.is_some() {
        "percent"
    } else {
        "none"
    };
    let some = |value: &str| (!value.is_empty()).then(|| value.to_owned());
    let title = match offer {
        Some(_) => words.s("form.editTitle", "Edit the offer"),
        None => words.s("form.recordTitle", "Record the offer"),
    };
    let template = words.s("form.description", "{{role}} at {{company}}. Amounts are in the currency you pick.");
    let description =
        offer.map_or_else(String::new, |o| template.replace("{{role}}", &o.title).replace("{{company}}", &o.company));
    let messages = json!({
        "basePay": words.s("form.errors.basePay", "Enter the base pay as a number."),
        "hoursPerWeek": words.s("form.errors.hoursPerWeek", "Enter hours per week, 1 to 168."),
        "bonusValue": words.s("form.errors.bonusValue", "Enter the bonus as a number."),
        "signOn": words.s("form.errors.signOn", "Enter the sign-on amount as a number."),
        "equityGrant": words.s("form.errors.equityGrant", "Enter both the equity grant value and the vesting years, or neither."),
        "equityYears": words.s("form.errors.equityYears", "Enter vesting years, 1 to 20."),
        "ptoDays": words.s("form.errors.ptoDays", "Enter paid time off as days, 0 to 365."),
        "save": words.s("form.saveFailed", "Could not save this offer. Try again."),
    })
    .to_string();
    let done = match offer {
        Some(_) => words.s("form.updated", "Offer updated"),
        None => words.s("form.recorded", "Offer recorded"),
    };
    let label = |key: &'static str| key.into_any();
    let currencies = CURRENCIES.split_whitespace().map(|code| (code.to_owned(), code.to_owned())).collect::<Vec<_>>();
    let periods = vec![
        ("year".to_owned(), words.s("period.year", "Year").to_owned()),
        ("month".to_owned(), words.s("period.month", "Month").to_owned()),
        ("hour".to_owned(), words.s("period.hour", "Hour").to_owned()),
    ];
    let bonuses = vec![
        ("none".to_owned(), words.s("form.bonusNone", "No bonus").to_owned()),
        ("amount".to_owned(), words.s("form.bonusAmount", "An amount per year").to_owned()),
        ("percent".to_owned(), words.s("form.bonusPercent", "A percent of base").to_owned()),
    ];
    let remotes = vec![
        (String::new(), words.s("form.notStated", "Not stated").to_owned()),
        ("onsite".to_owned(), words.s("remote.onsite", "On-site").to_owned()),
        ("hybrid".to_owned(), words.s("remote.hybrid", "Hybrid").to_owned()),
        ("remote".to_owned(), words.s("remote.remote", "Remote").to_owned()),
    ];
    let percent_label = words.s("form.bonusPercentValue", "Bonus, percent of base");
    let amount_label = words.s("form.bonusAmountValue", "Bonus per year");
    let bonus_label = view! {
        <span data-say-percent=percent_label data-say-amount=amount_label>
            {if kind == "percent" { percent_label } else { amount_label }}
        </span>
    }
    .into_any();
    let body = view! {
        <form class="grid gap-5" novalidate=true data-lx-form="offer" data-id=offer.map(|o| o.id.clone()) data-say-done=done data-messages=messages>
            <div class="lx-dialog__header">
                <h2 id=format!("{name}-title") class="lx-dialog__title">
                    {title}
                </h2>
                <p id=format!("{name}-description") class="lx-dialog__description" data-say=offer.is_none().then_some(template)>
                    {description}
                </p>
            </div>
            <div class="grid gap-4 sm:grid-cols-2">
                {labelled(
                    false,
                    "offer-currency",
                    label(words.s("form.currency", "Currency")),
                    kit::select("offer-currency", "default", None, "currency", currencies, &amounts.currency),
                    None,
                )}
                {labelled(
                    false,
                    "offer-payPeriod",
                    label(words.s("form.payPeriod", "Paid per")),
                    kit::select("offer-payPeriod", "default", None, "payPeriod", periods, &amounts.pay_period),
                    None,
                )}
                {labelled(
                    false,
                    "offer-basePay",
                    label(words.s("form.basePay", "Base salary")),
                    entry("offer-basePay", "basePay", DECIMAL, String::new(), some(&amounts.base_pay)),
                    None,
                )}
                {labelled(
                    false,
                    "offer-hoursPerWeek",
                    label(words.s("form.hoursPerWeek", "Hours per week")),
                    entry("offer-hoursPerWeek", "hoursPerWeek", NUMERIC, number(amounts.hours_per_week), None),
                    None,
                )}
                {labelled(
                    false,
                    "offer-bonusKind",
                    label(words.s("form.bonusKind", "Target bonus")),
                    kit::select("offer-bonusKind", "default", None, "bonusKind", bonuses, kind),
                    None,
                )}
                {labelled(
                    false,
                    "offer-bonusValue",
                    bonus_label,
                    entry(
                        "offer-bonusValue",
                        "bonusValue",
                        DECIMAL,
                        amounts.bonus_percent.filter(|_| kind == "percent").map(|p| p.to_string()).unwrap_or_default(),
                        amounts.bonus_amount.clone(),
                    ),
                    None,
                )}
                {labelled(
                    false,
                    "offer-signOn",
                    label(words.s("form.signOn", "Sign-on bonus")),
                    entry("offer-signOn", "signOn", DECIMAL, String::new(), amounts.sign_on.clone()),
                    None,
                )}
                {labelled(
                    false,
                    "offer-equityGrant",
                    label(words.s("form.equityGrant", "Equity grant value")),
                    entry("offer-equityGrant", "equityGrant", DECIMAL, String::new(), amounts.equity_grant.clone()),
                    None,
                )}
                {labelled(
                    false,
                    "offer-equityYears",
                    label(words.s("form.equityYears", "Vesting years")),
                    entry("offer-equityYears", "equityYears", NUMERIC, number(amounts.equity_years), None),
                    None,
                )}
                {labelled(
                    true,
                    "offer-equityNote",
                    label(words.s("form.equityNote", "Equity note (cliff, refreshers)")),
                    entry(
                        "offer-equityNote",
                        "equityNote",
                        Entry { kind: "text", mode: None, max: Some(300) },
                        offer.map(|o| text(&o.equity_note)).unwrap_or_default(),
                        None,
                    ),
                    None,
                )}
                {labelled(
                    false,
                    "offer-location",
                    label(words.s("form.location", "Location")),
                    entry(
                        "offer-location",
                        "location",
                        Entry { kind: "text", mode: None, max: Some(120) },
                        offer.map(|o| text(&o.location)).unwrap_or_default(),
                        None,
                    ),
                    None,
                )}
                {labelled(
                    false,
                    "offer-remote",
                    label(words.s("form.remote", "Work setup")),
                    kit::select(
                        "offer-remote",
                        "default",
                        None,
                        "remote",
                        remotes,
                        &offer.map(|o| text(&o.remote)).unwrap_or_default(),
                    ),
                    None,
                )}
                {labelled(
                    false,
                    "offer-ptoDays",
                    label(words.s("form.ptoDays", "Paid time off, days")),
                    entry("offer-ptoDays", "ptoDays", NUMERIC, number(offer.and_then(|o| o.pto_days)), None),
                    None,
                )}
                {labelled(
                    false,
                    "offer-startDate",
                    label(words.s("form.startDate", "Start date")),
                    entry("offer-startDate", "startDate", DATE, offer.map(|o| text(&o.start_date)).unwrap_or_default(), None),
                    None,
                )}
                {labelled(
                    false,
                    "offer-deadline",
                    label(words.s("form.deadline", "Decision deadline")),
                    entry("offer-deadline", "deadline", DATE, offer.map(|o| text(&o.deadline)).unwrap_or_default(), None),
                    Some(
                        view! {
                            <p class="t-meta">
                                {words.s("form.deadlineHint", "A follow-up reminder is set for the day before.")}
                            </p>
                        }
                            .into_any(),
                    ),
                )}
                {labelled(
                    true,
                    "offer-notes",
                    label(words.s("form.notes", "Notes")),
                    kit::textarea("offer-notes", "notes", 3, Some(2000), &offer.map(|o| text(&o.notes)).unwrap_or_default()),
                    None,
                )}
            </div>
            <p role="alert" class="t-body text-site-danger" data-lx-form-error="" hidden=true></p>
            <div class="lx-dialog__footer">
                <button type="button" data-slot="lx-button" data-variant="default" data-size="default" class="lx-btn" data-lx-close="">
                    {words.s("form.cancel", "Cancel")}
                </button>
                <button type="submit" data-slot="lx-button" data-variant="primary" data-size="default" class="lx-btn">
                    <span class="lx-btn__stack">
                        <span class="lx-btn__face">{words.s("form.save", "Save offer")}</span>
                        <span class="lx-btn__face is-invisible" aria-hidden="true">
                            {icon(Icon::LoaderCircle, "")}
                            {words.s("form.saving", "Saving…")}
                        </span>
                    </span>
                </button>
            </div>
        </form>
    }
    .into_any();
    kit::dialog(name, true, true, body)
}

fn draw(_address: &Address, answers: &Answers) -> Option<Drawn> {
    let read: Read = answer(answers)?;
    let words = use_t("ladder-offers");
    let top = highest(&read.offers.iter().map(|o| (o.id.as_str(), o.state.as_str(), &o.amounts)).collect::<Vec<_>>());
    let mut currencies: Vec<&str> = read.offers.iter().map(|o| o.amounts.currency.as_str()).collect();
    currencies.sort_unstable();
    currencies.dedup();
    let many = currencies.len() > 1;
    let pending = (!read.pending.is_empty()).then(|| {
        view! {
            <section aria-labelledby="offers-pending">
                <h2 id="offers-pending" class="lxo-pending__h">
                    {words.s("page.pendingTitle", "Offers to record")}
                </h2>
                <ul>
                    {read
                        .pending
                        .iter()
                        .map(|app| {
                            view! {
                                <li class="lxo-pending__row">
                                    <span class="t-body">
                                        {app.title.clone()}
                                        <span class="t-meta block">{app.company.clone()}</span>
                                    </span>
                                    <button
                                        type="button"
                                        data-slot="lx-button"
                                        data-variant="default"
                                        data-size="sm"
                                        class="lx-btn"
                                        data-lx-record=app.application_id.clone()
                                        data-role=app.title.clone()
                                        data-company=app.company.clone()
                                    >
                                        {words.s("page.record", "Record the offer")}
                                    </button>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
    });
    let compare = if read.offers.is_empty() {
        kit::empty_state(
            words.s("page.empty", "No offers recorded").to_owned(),
            words
                .s(
                    "page.emptyHint",
                    "Move an application to Offer on the pipeline, then record the pay to compare it here.",
                )
                .to_owned(),
            None,
        )
    } else {
        view! {
            <div class="lxo-compare">
                {many
                    .then(|| {
                        view! {
                            <p class="t-meta">
                                {words
                                    .s(
                                        "compare.currencies",
                                        "These offers are in different currencies. They are compared within each currency; nothing is converted.",
                                    )}
                            </p>
                        }
                    })}
                <div class="lxo-wall" role="list" aria-label=words.s("compare.region", "Offer comparison")>
                    {read.offers.iter().map(|o| sheet(o, &top, &read.open_applications)).collect_view()}
                </div>
            </div>
        }
        .into_any()
    };
    let export = (!read.offers.is_empty()).then(|| {
        view! {
            <a
                data-slot="lx-button"
                data-variant="default"
                data-size="sm"
                class="lx-btn"
                href="/api/rmhladder/export?kind=offers"
                download=""
            >
                {icon(Icon::Download, "")}
                " "
                {words.s("page.export", "Export CSV")}
            </a>
        }
    });
    let body = view! {
        <div class="lxp-offers lx-neutral" data-ground="paper" data-lx-desk="offers">
            <div class="lxo-wrap">
                <header class="lxo-head">
                    <h1 class="lxo-head__title">{words.s("page.title", "Pin them up and read across")}</h1>
                </header>
                <hr class="lxs-rule" aria-hidden="true" />
                <div class="space-y-6" data-lx-swap="offers">
                    <div class="lxo-bar">
                        <p class="lxo-intro">
                            {words
                                .s(
                                    "page.intro",
                                    "Compare what each offer pays in a year. Totals are per currency; nothing is converted.",
                                )}
                        </p>
                        {export}
                    </div>
                    {pending}
                    {compare}
                    {record_form()}
                </div>
            </div>
        </div>
    }
    .into_any();
    Some(drawn(crate::pages::shell::frame(body))?.with_head(head("Offers | RMH Ladder", PAGE.path)))
}
