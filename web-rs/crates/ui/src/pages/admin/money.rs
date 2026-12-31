//! /admin/economy (`economy.tsx`): coins made against coins destroyed. `?days=7|90`.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame};
use crate::address::Address;
use crate::i18n::use_t;

#[derive(Deserialize)]
struct Economy {
    snapshot: Snapshot,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    faucet: f64,
    sink: f64,
    net_issuance: f64,
    sink_ratio: f64,
    total_float: f64,
    holders: u64,
    mean_balance: f64,
    #[serde(rename = "top1PctShare")]
    top_share: f64,
    by_type: Vec<Flow>,
    negative_balances: usize,
}

#[derive(Deserialize)]
struct Flow {
    r#type: String,
    faucet: f64,
    sink: f64,
    transfer: f64,
}

fn days_of(address: &Address) -> &'static str {
    match address.query("days") {
        Some("7") => "7",
        Some("90") => "90",
        _ => "30",
    }
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([["/api/admin/economy?days=", days_of(address)].concat()])
}

fn percent(of: f64) -> String {
    format!("{}%", desk::decimal((of * 100.0).round()))
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let days = days_of(address);
    let window = |n: usize| t.count("economy-window-days", "{{count}} day", "{{count}} days", n).into_owned();
    // The first tab is the bare address, and the bare address is 30 days.
    let tabs = desk::tabs(
        t.s("economy-window", "Time window"),
        "/admin/economy",
        "days",
        days,
        vec![("30", window(30), None), ("7", window(7), None), ("90", window(90), None)],
    );
    let body = match answers.found::<Economy>(1) {
        None => desk::empty(t.s("economy-unavailable", "Could not load economy data.")),
        Some(Economy { snapshot: s }) => {
            let alarm = (s.negative_balances > 0).then(|| {
                let title = t
                    .count("economy-negative-title", "{{count}} account has a negative balance", "{{count}} accounts have a negative balance", s.negative_balances)
                    .into_owned();
                view! {
                    <div class="dk-sheet" role="alert">
                        <p>{desk::badge(title, desk::Tone::Bad)}</p>
                        <p>
                            {t.s("economy-negative-body", "This should be impossible — a debit path is bypassing the ledger. Every spend must go through lib/economy/ledger.server.ts.")}
                        </p>
                    </div>
                }
            });
            let of = |key: &str, english: &'static str, value: String, hint: &str, hint_english: &'static str| {
                let note = if hint.is_empty() { String::new() } else { t.s(hint, hint_english).to_owned() };
                (t.s(key, english).to_owned(), value, note)
            };
            let sign = if s.net_issuance >= 0.0 { "+" } else { "" };
            let stats = desk::stats(vec![
                of(
                    "economy-faucet",
                    "Created",
                    desk::decimal(s.faucet),
                    "economy-faucet-hint",
                    "rewards, payouts, refunds",
                ),
                of("economy-sink", "Destroyed", desk::decimal(s.sink), "economy-sink-hint", "purchases, unlocks, fees"),
                of(
                    "economy-net",
                    "Net issuance",
                    format!("{sign}{}", desk::decimal(s.net_issuance)),
                    "economy-net-hint",
                    "positive = supply growing",
                ),
                of("economy-ratio", "Sink ratio", percent(s.sink_ratio), "economy-ratio-hint", "destroyed ÷ created"),
                of("economy-float", "Total float", desk::decimal(s.total_float), "", ""),
                of("economy-holders", "Holders", desk::num(s.holders), "", ""),
                of("economy-mean", "Mean balance", desk::decimal(s.mean_balance), "", ""),
                of("economy-top1", "Top 1% share", percent(s.top_share), "", ""),
            ]);
            let flows = if s.by_type.is_empty() {
                desk::empty(t.s("economy-no-flow", "No coin movement in this window."))
            } else {
                let rows = s
                    .by_type
                    .iter()
                    .map(|f| {
                        view! {
                            <tr>
                                {desk::cell(view! { <code>{f.r#type.clone()}</code> })}
                                {desk::num_cell(f.faucet)}
                                {desk::num_cell(f.sink)}
                                {desk::num_cell(f.transfer)}
                            </tr>
                        }
                        .into_any()
                    })
                    .collect();
                desk::table(
                    t.s("economy-by-type", "Flow by transaction type"),
                    vec![
                        desk::col(t.s("economy-col-type", "Type")),
                        desk::num_col(t.s("economy-col-created", "Created")),
                        desk::num_col(t.s("economy-col-destroyed", "Destroyed")),
                        desk::num_col(t.s("economy-col-moved", "Moved")),
                    ],
                    rows,
                )
            };
            view! { {alarm} {stats} {desk::section(t.s("economy-by-type", "Flow by transaction type"), flows)} }
                .into_any()
        }
    };
    let frame = Frame::of("/admin/economy").title(t.s("economy-title", "Coin Economy")).about(t.s(
        "economy-description",
        "Coins created versus destroyed. If faucets outrun sinks for long, prices drift and the shop stops being a goal.",
    ));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}
