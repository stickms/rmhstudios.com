//! The service schedule as a carbonless form, with its credit calculator (`SlaPage.tsx`). The calculator and the
//! month drawn on canvas are `browser/brand_datacenter/`; the server writes the figures of three minutes down.

use leptos::prelude::*;

use super::shared::{ROOT, frame, grouped, panel_head};
use crate::calc::brand_datacenter::{CREDIT_TIERS, POWER_COOLING_SLA, allowance, availability, credit_for, percent};
use crate::i18n::use_t;

/// Availability with enough places to tell 99.999 from 99.998.
fn pct(a: f64) -> String {
    let text = format!("{:.4}", a * 100.0);
    format!("{}%", text.trim_end_matches('0').trim_end_matches('.'))
}

fn part(n: u32, label: &'static str, title: &'static str, body: impl IntoView + 'static) -> impl IntoView {
    let (id, labelled) = (format!("sl-p{n}"), format!("sl-p{n}"));
    view! {
        <section class="sl-part" aria-labelledby=labelled>
            <p class="sl-part-no sl-mono">{label}</p>
            <h2 id=id class="sl-part-title">{title}</h2>
            {body.into_view()}
        </section>
    }
}

fn commitments() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let seconds = allowance(POWER_COOLING_SLA, 30.0).round() as u32;
    let rows = [
        (
            t.s("sla-stat-power", "Power and cooling"),
            pct(POWER_COOLING_SLA),
            t.with("sla-stat-power-desc", "About {{s}} seconds a 30-day month", &[("s", &seconds)]).into_owned(),
        ),
        (
            t.s("sla-stat-network", "Blended transit"),
            "100%".to_string(),
            t.s("sla-stat-network-desc", "On diverse ports, both sides up").to_string(),
        ),
        (
            t.s("sla-stat-p1", "P1 remote hands"),
            "15 min".to_string(),
            t.s("sla-stat-p1-desc", "From ticket to an engineer at the cabinet").to_string(),
        ),
        (
            t.s("sla-stat-noc", "NOC acknowledgement"),
            "15 min".to_string(),
            t.s("sla-stat-noc-desc", "At any hour, by a named person").to_string(),
        ),
    ];
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, (label, figure, note))| {
            view! {
                <li class="sl-row">
                    <span class="sl-rn sl-mono">{format!("1.{}", i + 1)}</span>
                    <span class="sl-rt">
                        <b>{label}</b>
                        <span>{note}</span>
                    </span>
                    <span class="sl-fig sl-mono">{figure}</span>
                </li>
            }
        })
        .collect_view();
    view! { <ol class="sl-rows">{rows}</ol> }
}

fn credits() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let secs = |s: f64| {
        if s < 120.0 {
            t.with("sla-seconds", "{{n}} s", &[("n", &(s.round() as u32))]).into_owned()
        } else {
            t.with("sla-minutes", "{{n}} min", &[("n", &((s / 60.0).round() as u32))]).into_owned()
        }
    };
    let rows = CREDIT_TIERS
        .iter()
        .map(|&(below, credit)| {
            view! {
                <tr>
                    <th scope="row" class="sl-mono">{pct(below)}</th>
                    <td class="is-num sl-mono">{secs(allowance(below, 30.0))}</td>
                    <td class="is-num sl-mono sl-credit">{format!("{}%", percent(credit))}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <p class="sl-note">
            {t.s("sla-credits-lede", "Measured per calendar month, per cabinet feed, from our own metering. A minute is down when both the A and the B feed are out of tolerance at once, or when inlet air leaves the contracted envelope. Losing one side of a 2N pair is not an outage: the cabinet kept running, which is what you bought two sides for.")}
        </p>
        <table class="sl-table">
            <caption>{t.s("sla-table-caption", "Monthly availability and the credit it earns")}</caption>
            <thead>
                <tr>
                    <th scope="col">{t.s("sla-th-below", "Availability below")}</th>
                    <th scope="col" class="is-num">{t.s("sla-th-down", "Downtime past, 30 days")}</th>
                    <th scope="col" class="is-num">{t.s("sla-th-credit", "Credit")}</th>
                </tr>
            </thead>
            <tbody>{rows}</tbody>
        </table>
    }
}

fn response() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let rows = [
        (t.s("sla-p1", "P1 · service down"), t.with("sla-p1-desc", "An engineer at the cabinet within {{n}} minutes, at every campus, at any hour.", &[("n", &15)]).into_owned()),
        (t.s("sla-p2", "P2 · degraded"), t.with("sla-p2-desc", "Working on it within {{n}} minutes, with an update every hour until it is closed.", &[("n", &60)]).into_owned()),
        (t.s("sla-p3", "P3 · request"), t.s("sla-p3-desc", "Scheduled by the next business day; anything over an hour of hands is quoted first.").to_string()),
        (t.s("sla-maint", "Maintenance"), t.with("sla-maint-desc", "Planned windows published a quarter ahead. Emergency work announced within {{n}} minutes of the decision, never after it, and never counted against you.", &[("n", &30)]).into_owned()),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (term, body))| {
        view! {
            <div class="sl-row">
                <dt class="sl-rn sl-mono">{format!("3.{}", i + 1)}</dt>
                <dd class="sl-rt">
                    <b>{term}</b>
                    <span>{body}</span>
                </dd>
            </div>
        }
    })
    .collect_view();
    view! { <dl class="sl-rows sl-dl">{rows}</dl> }
}

fn exclusions() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let rows = [
        t.s("sla-excl-1", "A single-corded device that lost its one feed. Buy the second cord."),
        t.s("sla-excl-2", "Load above the contracted kilowatts on a cabinet, once we have told you in writing."),
        t.s("sla-excl-3", "Work you asked for in a window you approved."),
        t.s(
            "sla-excl-4",
            "Nothing else. Weather, the utility and our suppliers are our problem, which is why there are two of each.",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, x)| {
        view! {
            <li class="sl-row">
                <span class="sl-rn sl-mono">{format!("4.{}", i + 1)}</span>
                <span class="sl-rt">
                    <span>{x}</span>
                </span>
            </li>
        }
    })
    .collect_view();
    view! { <ol class="sl-rows">{rows}</ol> }
}

fn stub() -> impl IntoView {
    let t = use_t("c-rmh-datacenter");
    let (minutes, days) = (3.0, 30.0);
    let available = availability(minutes * 60.0, days);
    let credit = credit_for(available);
    let all = grouped(30 * 1440);
    let figure = |key: &'static str, value: AnyView| {
        view! {
            <div>
                <dt class="sl-label sl-mono">{key}</dt>
                {value}
            </div>
        }
    };
    let dots_words =
        t.with("sla-calc-dots-v", "{{n}} of {{total}} dots", &[("n", &"%n%"), ("total", &"%total%")]).into_owned();
    view! {
        <section class="sl-stub" aria-labelledby="sl-stub-h">
            <div class="sl-perf" aria-hidden="true">
                <span>{t.s("sla-stub-tear", "Tear here: the stub is yours to keep")}</span>
            </div>
            <h2 id="sl-stub-h" class="sl-part-title">{t.s("sla-calc-heading", "A bad month, priced")}</h2>
            <p class="sl-note">
                {t.s("sla-calc-note", "A month is one dot a minute. Type the minutes both feeds were down and the downtime is blotted out from the top left. Nothing you type leaves this page.")}
            </p>
            <div class="sl-fields">
                <label class="sl-field" for="sl-minutes">
                    <span class="sl-label sl-mono">{t.s("sla-calc-minutes", "Minutes both feeds were down")}</span>
                    <input id="sl-minutes" class="sl-input sl-mono" type="number" inputmode="decimal" min="0" step="any" value="3" />
                </label>
                <label class="sl-field" for="sl-days">
                    <span class="sl-label sl-mono">{t.s("sla-calc-days", "Days in the month")}</span>
                    <select id="sl-days" class="sl-input sl-mono">
                        <option value="28">"28"</option>
                        <option value="29">"29"</option>
                        <option value="30" selected>"30"</option>
                        <option value="31">"31"</option>
                    </select>
                </label>
            </div>
            <div class="sl-slide">
                <label class="sl-label sl-mono" for="sl-range">{t.s("sla-calc-slider", "Slide it: 0 to 240 minutes")}</label>
                <input id="sl-range" class="sl-range" type="range" min="0" max="240" step="0.5" value="3" />
            </div>
            <div class="sl-grid">
                <figure class="sl-month">
                    <canvas
                        width="480"
                        height="360"
                        role="img"
                        aria-label=t.with("sla-grid-alt", "The month as {{n}} dots, one a minute, with the downtime blotted out", &[("n", &all)])
                        data-words=t.with("sla-grid-alt", "The month as {{n}} dots, one a minute, with the downtime blotted out", &[("n", &"%n%")])
                    ></canvas>
                    <figcaption
                        class="sl-mono"
                        data-words=t.with("sla-minutes-count", "{{n}} minutes", &[("n", &"%n%")])
                    >
                        {t.with("sla-minutes-count", "{{n}} minutes", &[("n", &all)])}
                    </figcaption>
                </figure>
                <figure class="sl-loupe">
                    <canvas width="288" height="72" aria-hidden="true"></canvas>
                </figure>
            </div>
            <p
                class="sl-loupe-note sl-mono"
                data-words=t.with("sla-loupe", "Loupe, top left: the first {{n}} minutes. The commitment allows {{s}} s a month.", &[("n", &144), ("s", &"%s%")])
            >
                {t.with(
                    "sla-loupe",
                    "Loupe, top left: the first {{n}} minutes. The commitment allows {{s}} s a month.",
                    &[("n", &144), ("s", &(allowance(POWER_COOLING_SLA, days).round() as u32))],
                )}
            </p>
            <dl class="sl-out" aria-live="polite">
                {figure(t.s("sla-calc-availability", "Availability"), view! { <dd class="sl-typed sl-mono">{pct(available)}</dd> }.into_any())}
                {figure(
                    t.s("sla-calc-credit", "Credit on the affected charge"),
                    view! {
                        <dd class="sl-typed sl-mono" data-credit=(credit > 0.0).then_some("true")>{format!("{}%", percent(credit))}</dd>
                    }
                        .into_any(),
                )}
                {figure(
                    t.s("sla-calc-dots", "Of the month, blotted"),
                    view! {
                        <dd class="sl-typed sl-mono" data-words=dots_words>
                            {t.with("sla-calc-dots-v", "{{n}} of {{total}} dots", &[("n", &3), ("total", &all)])}
                        </dd>
                    }
                        .into_any(),
                )}
            </dl>
        </section>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let main = view! {
        <div class="sl-page">
            <div class="sl-form">
                <header class="sl-head">
                    {panel_head("sla", None)}
                    <p class="dc-label sl-formno sl-mono">{t.s("sla-form-no", "Schedule C · Service levels · In three parts")}</p>
                    <h1 class="sl-h1">
                        <span>{t.s("sla-title-a", "What we sign")}</span>
                        " "
                        <em>{t.s("sla-title-b", "and what it costs us when we miss.")}</em>
                    </h1>
                    <p class="sl-lede">
                        {t.s("sla-lede", "An availability figure without a credit schedule is a slogan. These are the commitments in the master services agreement, the arithmetic behind the credits, and the things that do not count as an outage, stated before you need them.")}
                    </p>
                    <ul class="sl-copies sl-mono" aria-label=t.s("sla-copies", "Copies")>
                        <li data-copy="1">{t.s("sla-copy-1", "Customer")}</li>
                        <li data-copy="2">{t.s("sla-copy-2", "Network operations")}</li>
                        <li data-copy="3">{t.s("sla-copy-3", "Finance")}</li>
                    </ul>
                </header>
                {part(1, t.s("sla-part-1", "Part 1"), t.s("sla-part-1-title", "Commitments"), commitments())}
                {part(2, t.s("sla-part-2", "Part 2"), t.s("sla-credits-heading", "The schedule, from the first missed minute"), credits())}
                {part(3, t.s("sla-part-3", "Part 3"), t.s("sla-resp-heading", "Who answers, and how fast"), response())}
                {part(4, t.s("sla-part-4", "Part 4"), t.s("sla-excl-heading", "What does not count, said plainly"), exclusions())}
                {stub()}
            </div>
            <footer class="sl-sign">
                <p class="sl-sign-h">{t.s("sla-cta-heading", "Read the master services agreement first")}</p>
                <p class="sl-note">
                    {t.s("sla-cta-body", "We send the whole agreement, credits and exclusions included, before the quote rather than after it.")}
                </p>
                <div class="sl-sign-row">
                    <a href=format!("{ROOT}/contact") class="sl-btn">
                        <span aria-hidden="true">"✕"</span>
                        " " {t.s("sla-cta-button", "Ask for the agreement")}
                    </a>
                    <a href=format!("{ROOT}/platform") class="sl-link">{t.s("see-the-platform", "See the platform")}</a>
                </div>
            </footer>
        </div>
    };
    frame("sla", &format!("{ROOT}/sla"), main)
}
