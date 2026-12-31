//! /predictions (`components/predictions/`, `RMHCoinsPage.tsx`): the departures board; in `predictions_more.rs` its
//! Forecasting tab and the notice to a self-excluded member; in `predictions_casino.rs` the coin games.

use leptos::prelude::*;
use serde::Deserialize;

use super::predictions_casino as casino;
use super::predictions_more::{excluded, forecasting};
use super::{Answers, Drawn, drawn, exclusion};
use crate::address::Address;
use crate::calc::flaps::flaps;
use crate::calc::html::{apart, esc, isolated};
use crate::calc::lmsr::{State, cents, quote, tenths};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};
use crate::viewer::Viewer;

const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text placeholder:text-site-text-muted disabled:cursor-not-allowed disabled:opacity-50";

pub(super) const COIN: &str = r##"<svg class="dep-coin" viewBox="0 0 16 16" fill="none" aria-hidden="true"><circle cx="8" cy="8" r="7" fill="#F5A623" stroke="#D4920B"/><text x="8" y="11.5" text-anchor="middle" fill="#3d2c05" font-size="9" font-weight="bold" font-family="sans-serif">R</text></svg>"##;

#[derive(Deserialize)]
struct List {
    markets: Vec<Market>,
}

#[derive(Deserialize)]
struct Balance {
    #[serde(default)]
    coins: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    id: String,
    title: String,
    description: Option<String>,
    status: String,
    is_ai_generated: bool,
    is_auto: bool,
    subject_url: Option<String>,
    yes_percent: i64,
    q_yes: f64,
    q_no: f64,
    b: f64,
    volume: i64,
    closes_at: Option<String>,
    position: Option<Position>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Position {
    yes_shares: f64,
    no_shares: f64,
    spent: i64,
    received: i64,
}

fn filter(address: &Address) -> &'static str {
    match address.query("filter") {
        Some("resolved") => "resolved",
        Some("mine") => "mine",
        _ => "open",
    }
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    vec![["/api/predictions?filter=", filter(address)].concat()]
}

fn seasons(address: &Address) -> bool {
    address.query("tab") == Some("forecasting")
}

fn playing(address: &Address) -> bool {
    address.query("tab") == Some("games")
}

pub(super) fn page_asks(address: &Address) -> Vec<String> {
    if playing(address) {
        return casino::asks(address);
    }
    if seasons(address) {
        // The open markets are what an admin makes a season of.
        return vec!["/api/forecasting/seasons".to_owned(), "/api/predictions?filter=open".to_owned()];
    }
    asks(address)
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    let mut asks = vec!["/api/coins".to_owned(), "/api/settings/play-limits".to_owned()];
    if seasons(address) {
        asks.push("/api/forecasting/calibration".to_owned());
    }
    asks
}

fn viewer() -> Viewer {
    use_context::<StoredValue<Viewer>>().map(|v| v.get_value()).unwrap_or_default()
}

fn button(variant: Variant, size: Size, extra: &str, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant.name(),
        r#"" data-size=""#,
        size.name(),
        r#"" class=""#,
        variant.class(size),
        r#"" "#,
        extra,
        r#"><span data-slot="button-label" class="contents">"#,
        label,
        "</span></button>",
    ]
    .concat()
}

/// One departure: the board's face, and the counter under it.
fn market(market: &Market, signed_in: bool, now: i64, n: usize) -> String {
    let t = use_t("c-predictions");
    let trades = use_t("prediction-trades");
    let closes = market.closes_at.as_deref().and_then(Moment::read);
    let closed = closes.is_some_and(|at| at.ms() <= now);
    let resolved = market.status.starts_with("RESOLVED_");
    let tradable = market.status == "OPEN" && !closed;
    let state = match market.status.as_str() {
        "RESOLVED_YES" => "yes",
        "RESOLVED_NO" => "no",
        "PENDING" => "pending",
        "DENIED" => "denied",
        _ if closed => "closed",
        _ => "open",
    };
    let word = match state {
        "yes" | "no" => t.s("departed", "Departed"),
        "pending" => t.s("in-review", "In review"),
        "denied" => t.s("denied", "Denied"),
        "closed" => t.s("gate-closed", "Closed"),
        _ => t.s("filter-open", "Open"),
    };
    let held = market.position.as_ref().filter(|p| p.yes_shares > 0.5 || p.no_shares > 0.5);
    let lmsr = State { yes: market.q_yes, no: market.q_no, b: market.b };
    let yes = market.yes_percent.to_string();
    let id = esc(&market.id);

    let mut out = [
        r#"<li><article class="dep" data-id=""#,
        &id,
        r#"" data-state=""#,
        state,
        r#"" data-qy=""#,
        &market.q_yes.to_string(),
        r#"" data-qn=""#,
        &market.q_no.to_string(),
        r#"" data-b=""#,
        &market.b.to_string(),
        r#"" data-yh=""#,
        &held.map_or(0.0, |p| p.yes_shares).to_string(),
        r#"" data-nh=""#,
        &held.map_or(0.0, |p| p.no_shares).to_string(),
        r#"" style="--i:"#,
        &n.min(6).to_string(),
        r#""><div class="dep-face"><p class="dep-strip"><span class="dep-status">"#,
        &esc(word),
        "</span>",
    ]
    .concat();
    if let Some(at) = closes.filter(|_| !resolved) {
        let day = at.day(Day::Medium);
        let line = t.with("closes", "Closes {{date}}", &[("date", &apart(day))]);
        out += &[r#"<time dir="auto" datetime=""#, &at.iso(), r#"">"#, &isolated(&line), "</time>"].concat();
    }
    let volume = t.with("volume", "{{n}} vol", &[("n", &apart(market.volume))]);
    out += &[r#"<span dir="auto">"#, COIN, "<span>", &isolated(&volume), "</span></span>"].concat();
    if market.is_auto {
        let hint = t.s("auto-market-hint", "Settles automatically from RMH data — no admin or AI judge");
        out += &[r#"<span class="dep-tag" title=""#, &esc(hint), r#"">"#, &esc(t.s("auto-market", "Auto")), "</span>"]
            .concat();
    }
    if market.is_ai_generated {
        out += &[r#"<span class="dep-tag">"#, &esc(t.s("ai-seeded", "AI-seeded market")), "</span>"].concat();
    }
    out += &[r#"</p><div class="dep-what"><h2 class="dep-q" dir="auto">"#, &esc(&market.title), "</h2>"].concat();
    if let Some(text) = market.description.as_deref().filter(|d| !d.is_empty()) {
        out += &[r#"<p class="dep-desc" dir="auto">"#, &esc(text), "</p>"].concat();
    }
    if let Some(url) = market.subject_url.as_deref().filter(|u| u.starts_with('/') && !u.starts_with("//")) {
        out += &[
            r#"<a class="dep-subject" href=""#,
            &esc(&localized(url)),
            r#"">"#,
            &esc(t.s("view-subject", "View the subject")),
            " <span aria-hidden=\"true\">↗</span></a>",
        ]
        .concat();
    }
    let chance = t.s("chance-yes", "chance");
    out += &[
        r#"</div><p class="dep-odds"><span class="sr-only">YES "#,
        &yes,
        "% ",
        &esc(chance),
        "</span>",
        &flaps(&[&yes, "%"].concat()),
        r#"<span class="dep-legend" aria-hidden="true">YES · "#,
        &esc(chance),
        r#"</span></p><div class="dep-split" aria-hidden="true"><i style="transform:scaleX("#,
        &cents(market.yes_percent as f64 / 100.0),
        r#")"></i></div></div><div class="dep-counter">"#,
    ]
    .concat();

    if resolved {
        let (key, english) =
            if state == "yes" { ("resolved-yes", "Resolved: YES") } else { ("resolved-no", "Resolved: NO") };
        out += &[
            r#"<p class="dep-result"><span aria-hidden="true">"#,
            if state == "yes" { "✓" } else { "✕" },
            "</span> ",
            &esc(t.s(key, english)),
            "</p>",
        ]
        .concat();
    } else if !tradable {
        out +=
            &[r#"<p class="dep-note">"#, &esc(t.s("trading-closed", "Trading closed — awaiting resolution.")), "</p>"]
                .concat();
    } else {
        let amount = esc(t.s("amount", "Amount in coins"));
        out += &[r#"<div class="dep-stake" role="group" aria-label=""#, &amount, r#"">"#].concat();
        for a in ["5", "10", "25", "50"] {
            let pressed = if a == "10" { "true" } else { "false" };
            let extra = [r#"data-act="chip" data-amount=""#, a, r#"" aria-pressed=""#, pressed, "\""].concat();
            out += &button(Variant::Default, Size::Sm, &extra, a);
        }
        out += &[
            r#"<label class="dep-amount">"#,
            COIN,
            r#"<input data-slot="input" class=""#,
            INPUT,
            r#"" type="number" inputmode="numeric" min="1" value="10" aria-label=""#,
            &amount,
            r#""></label></div><div class="dep-buys">"#,
        ]
        .concat();
        for (side, percent, key, english) in
            [("YES", market.yes_percent, "buy-yes", "Buy YES"), ("NO", 100 - market.yes_percent, "buy-no", "Buy NO")]
        {
            let quoted = quote(lmsr, side == "YES", 10);
            let describe = ["dep-", &id, "-", side].concat();
            let extra = [r#"data-act="buy" data-side=""#, side, r#"" aria-describedby=""#, &describe, "\""].concat();
            let label = [&esc(t.s(key, english)), " · ", &percent.to_string(), "%"].concat();
            out += &[
                r#"<div class="dep-buy" data-side=""#,
                side,
                r#"">"#,
                &button(Variant::Default, Size::Default, &extra, &label),
                r#"<p class="dep-quote" id=""#,
                &describe,
                r#"">"#,
                &quoted,
                "</p></div>",
            ]
            .concat();
        }
        out += "</div>";
    }

    out += r#"<div class="dep-held">"#;
    if let Some(position) = held {
        let mine = t.with(
            "your-position",
            "You: {{yes}} YES / {{no}} NO",
            &[("yes", &apart(position.yes_shares.round() as i64)), ("no", &apart(position.no_shares.round() as i64))],
        );
        let money = trades.with(
            "spent-received",
            "spent {{spent}}, received {{received}}",
            &[("spent", &apart(position.spent)), ("received", &apart(position.received))],
        );
        out += &[
            r#"<p><strong dir="auto">"#,
            &isolated(&mine),
            r#"</strong> <span dir="auto">"#,
            &isolated(&money),
            "</span></p>",
        ]
        .concat();
        if tradable && signed_in {
            out += &button(Variant::Default, Size::Sm, r#"data-act="sell""#, &esc(trades.s("sell", "Sell")));
        }
    }
    let talk = use_t("f-forecasting");
    out + &[
        "</div>",
        &button(
            Variant::Ghost,
            Size::Sm,
            r#"data-act="discuss" aria-expanded="false""#,
            &esc(talk.s("discuss", "Discuss")),
        ),
        r#"<div class="dep-talk" hidden></div></div></article></li>"#,
    ]
    .concat()
}

/// The server's clock: only the server draws.
fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The board's rows, or what stands where they would.
fn rows(markets: &[Market], filter: &str, signed_in: bool) -> String {
    let t = use_t("c-predictions");
    if markets.is_empty() {
        let (key, english) = match filter {
            "mine" => ("empty-mine", "You haven't created or traded any predictions yet."),
            "resolved" => ("empty-resolved", "No resolved markets yet."),
            _ => ("empty-open", "No open markets right now. Create the first one!"),
        };
        return [r#"<li class="dep-empty" data-slot="empty-state"><p>"#, &esc(t.s(key, english)), "</p></li>"].concat();
    }
    let now = now_ms();
    markets.iter().enumerate().map(|(n, m)| market(m, signed_in, now, n)).collect()
}

fn list(address: &Address, answers: &Answers) -> Option<String> {
    let found: List = answers.found(0)?;
    Some(rows(&found.markets, filter(address), viewer().user.is_some()))
}

/// The rows alone, for after a trade and for a reader who comes back.
pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let rows = list(address, answers)?;
    drawn(view! { <ol class="dep-list" inner_html=rows></ol> })
}

fn balance(signed_in: bool, coins: Option<i64>) -> AnyView {
    let t = use_t("c-rmhcoins");
    if !signed_in {
        return view! {
            <div class="dep-purse dep-purse--out">
                <p dir="auto">{t.s("signed-out-balance", "Sign in to claim free RMH Coins and back your calls.")}</p>
                <a
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Default)
                    href="/login?callbackURL=%2Fpredictions"
                >
                    {t.s("sign-in", "Sign in")}
                </a>
            </div>
        }
        .into_any();
    }
    let Some(coins) = coins else {
        return view! { <div class="dep-purse"><Waiting height="4.5rem" /></div> }.into_any();
    };
    let number = coins.to_string();
    let words = [&number, " ", t.s("rmh-coins", "RMH Coins")].concat();
    let claim = button(
        Variant::Default,
        Size::Sm,
        if coins < 10 { r#"data-act="claim""# } else { r#"data-act="claim" hidden"# },
        &esc(t.s("claim-free-coins", "Claim 10 Free Coins")),
    );
    view! {
        <div class="dep-purse">
            <p class="dep-balance" data-coins=number.clone() role="status">
                <span class="sr-only">{words}</span>
                <span class="dep-balance__shown" inner_html=[COIN, &flaps(&number)].concat()></span>
                <span class="dep-legend" aria-hidden="true">{t.s("rmh-coins", "RMH Coins")}</span>
            </p>
            <div class="contents" inner_html=claim></div>
        </div>
    }
    .into_any()
}

/// The sale and new-market dialogs' bodies, which the browser only fills in.
fn templates() -> String {
    let t = use_t("c-predictions");
    let s = use_t("prediction-trades");
    let head = |title: &str, text: &str| {
        [
            r#"<div class=""#,
            crate::islands::dialog::HEADER,
            r#""><h2 data-dialog-title class="t-heading t-title">"#,
            &esc(title),
            r#"</h2><p data-dialog-description class="t-body text-site-text-muted">"#,
            &esc(text),
            "</p></div>",
        ]
        .concat()
    };
    let foot = |buttons: &str| [r#"<div class=""#, crate::islands::dialog::FOOTER, r#"">"#, buttons, "</div>"].concat();
    let input = |attributes: &str| [r#"<input data-slot="input" class=""#, INPUT, r#"" "#, attributes, ">"].concat();
    let field = |label: &str, control: &str| {
        [r#"<label class="dep-field"><span class="t-label">"#, &esc(label), "</span>", control, "</label>"].concat()
    };
    let submit = |variant: Variant, label: &str| {
        button(variant, Size::Default, "data-submit", &esc(label)).replacen(r#"type="button""#, r#"type="submit""#, 1)
    };

    let question = input(
        &[
            r#"name="title" maxlength="160" placeholder=""#,
            &esc(t.s("title-placeholder-v2", "Will RMH Box hit 1,000 daily players by August?")),
            "\"",
        ]
        .concat(),
    );
    let details = [
        r#"<textarea data-slot="textarea" class=""#,
        &INPUT.replace("h-10", "py-2"),
        r#"" name="description" maxlength="1000" rows="3" placeholder=""#,
        &esc(t.s("details-placeholder", "How this resolves, sources, edge cases…")),
        r#""></textarea>"#,
    ]
    .concat();
    let create = [
        r#"<form class="dep-form" novalidate>"#,
        &head(
            t.s("new-prediction", "New prediction"),
            t.s("phrase-hint", "Phrase it as a yes/no question that will clearly resolve. Submissions are reviewed by an admin before they go live."),
        ),
        &field(t.s("question", "Question"), &question),
        &field(t.s("details-optional", "Details (optional)"), &details),
        &field(t.s("closes-optional", "Trading closes (optional)"), &input(r#"name="closes" type="datetime-local""#)),
        &foot(&submit(Variant::Default, t.s("submit", "Submit for review"))),
        "</form>",
    ]
    .concat();

    let side = [
        r#"<select data-slot="select" name="side" class=""#,
        INPUT,
        r#""><option value="YES">"#,
        &esc(s.s("side-yes", "YES")),
        r#"</option><option value="NO">"#,
        &esc(s.s("side-no", "NO")),
        "</option></select>",
    ]
    .concat();
    let sell = [
        r#"<form class="dep-form" novalidate>"#,
        &head(
            s.s("sell-title", "Sell shares"),
            s.s("sell-description", "You get coins back at today’s price. Whole coins only, rounded down."),
        ),
        &field(s.s("sell-side", "Side"), &side).replacen("dep-field", "dep-field dep-field--side", 1),
        r#"<div class="dep-field"><label class="t-label" for="dep-shares">"#,
        &esc(s.s("sell-shares", "Shares to sell")),
        r#"</label><div class="dep-row">"#,
        &input(r#"id="dep-shares" name="shares" type="number" min="0" step="any" inputmode="decimal""#),
        &button(Variant::Default, Size::Default, r#"data-act="all""#, &esc(s.s("sell-all", "All"))),
        r#"</div></div><p class="t-meta" data-quote aria-live="polite"></p><p class="t-meta" data-small hidden>"#,
        &esc(s.s("sell-too-small", "That is less than one coin. Sell more shares")),
        "</p>",
        &foot(
            &[
                button(Variant::Default, Size::Default, r#"data-act="cancel""#, &esc(s.s("sell-cancel", "Cancel"))),
                submit(Variant::Primary, s.s("sell-confirm", "Sell")),
            ]
            .concat(),
        ),
        "</form>",
    ]
    .concat();
    [r#"<template class="dep-create">"#, &create, r#"</template><template class="dep-sell">"#, &sell, "</template>"]
        .concat()
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let viewer = viewer();
    let signed_in = viewer.user.is_some();
    let admin = viewer.user.as_ref().is_some_and(|user| user.is_admin);
    let title = use_t("site").s("predictions-title", "Predictions");
    let tab = if playing(address) { 1 } else { usize::from(seasons(address)) * 2 };
    // The member's answers come after the page's own: the balance, the limits, the calibration.
    let asked = page_asks(address).len();
    // The limits say it, not the menus' flag alone, which is off when it could not be read.
    if viewer.risk_hidden || (signed_in && !early() && exclusion::until(answers, asked + 1)?.is_some()) {
        let limits = if early() { None } else { Some(answers.found(asked + 1)?) };
        return excluded(title, limits);
    }
    let coins = if signed_in && !early() { Some(answers.found::<Balance>(asked)?.coins) } else { None };
    let current = filter(address);
    let body = match tab {
        _ if early() => None,
        0 => Some(list(address, answers)?),
        1 => Some(casino::games(address, answers, signed_in)),
        _ => Some(forecasting(answers, signed_in.then_some(asked + 2), admin)?),
    };

    let t = use_t("c-predictions");
    let c = use_t("c-rmhcoins");
    let sections = [
        (c.s("tab-markets", "Markets"), "/predictions"),
        (c.s("tab-games", "Games"), "/predictions?tab=games"),
        (use_t("f-forecasting").s("tab", "Forecasting"), "/predictions?tab=forecasting"),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, (label, to))| Tab { label: label.to_owned(), to: to.to_owned(), current: n == tab })
    .collect::<Vec<_>>();
    let filters = [
        ("open", t.s("filter-open", "Open"), "/predictions"),
        ("resolved", t.s("filter-resolved", "Resolved"), "/predictions?filter=resolved"),
        ("mine", t.s("filter-mine", "Mine"), "/predictions?filter=mine"),
    ]
    .into_iter()
    .map(|(id, label, to)| Tab { label: label.to_owned(), to: to.to_owned(), current: id == current })
    .collect::<Vec<_>>();
    let create =
        button(Variant::Default, Size::Sm, r#"data-act="create""#, &["+ ", &esc(t.s("create", "Create"))].concat());

    drawn(view! {
        <div data-slot="site-main-column" class="dep-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="dep-head">
                <h1 class="dep-title" style=crate::layout::poster(title)>{title}</h1>
                {balance(signed_in, coins)}
            </header>
            <PageTabs label=c.s("tabs-aria", "Predictions sections") tabs=sections />
            {if tab == 0 {
                view! {
                    <div class="dep-board" data-filter=current data-signed=signed_in.then_some("")>
                        <div class="dep-tools">
                            <PageTabs label=t.s("filter-aria-label", "Filter markets") tabs=filters />
                            <div class="contents" inner_html=create></div>
                        </div>
                        {match body {
                            Some(rows) => view! { <ol class="dep-list" inner_html=rows></ol> }.into_any(),
                            None => view! { <Waiting count=4 class="dep-list" height="19rem" /> }.into_any(),
                        }}
                        <div hidden inner_html=templates()></div>
                    </div>
                }
                .into_any()
            } else if tab == 1 {
                view! {
                    <div class="dep-board">
                        {casino::strip(address)}
                        {match body {
                            Some(game) => view! { <div class="contents" inner_html=game></div> }.into_any(),
                            None => view! { <Waiting height="28rem" /> }.into_any(),
                        }}
                    </div>
                }
                .into_any()
            } else {
                match body {
                    Some(sheets) => view! { <div class="dep-board dep-sheets" inner_html=sheets></div> }.into_any(),
                    None => view! { <div class="dep-board dep-sheets"><Waiting count=2 height="14rem" /></div> }.into_any(),
                }
            }}
        </div>
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Talk {
    comments: Vec<Comment>,
    next_cursor: Option<String>,
    #[serde(default)]
    ai_available: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    body: String,
    side: Option<String>,
    #[serde(default)]
    shares: f64,
    created_at: String,
    user: Writer,
}

#[derive(Deserialize)]
struct Writer {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

pub(super) fn talk_asks(address: &Address) -> Vec<String> {
    let mut ask = ["/api/predictions/", &crate::address::segment(address.param("id")), "/comments"].concat();
    if let Some(cursor) = address.query("cursor") {
        ask += &["?cursor=", &crate::address::segment(cursor)].concat();
    }
    vec![ask]
}

/// One market's discussion (`MarketPanel.tsx`, `CommentMenu.tsx`).
pub(super) fn talk(address: &Address, answers: &Answers) -> Option<Drawn> {
    let talk: Talk = answers.found(0)?;
    let t = use_t("f-forecasting");
    let more = use_t("prediction-comments");
    let user = viewer().user;
    let now = Moment::from_ms(now_ms());

    let mut out = String::new();
    if let Some(user) = &user {
        if talk.ai_available {
            // Argue for the side they do not hold; with no position, NO.
            let (side, key, english) = if address.query("held") == Some("NO") {
                ("YES", "advocate-yes", "Devil's advocate: the case for YES")
            } else {
                ("NO", "advocate-no", "Devil's advocate: the case for NO")
            };
            let extra = [r#"data-act="advocate" data-side=""#, side, "\""].concat();
            out += &button(Variant::Default, Size::Sm, &extra, &esc(t.s(key, english)));
            let note = t.s("advocate-note", "AI-written, no sources checked. Verify before you trade on it.");
            out +=
                &[r#"<div class="dep-argument" hidden><p dir="auto"></p><p class="t-meta">"#, &esc(note), "</p></div>"]
                    .concat();
        }
        let placeholder = esc(t.s("placeholder", "Share your reasoning"));
        out += &[
            r#"<textarea data-slot="textarea" class=""#,
            &INPUT.replace("h-10", "py-2"),
            r#"" maxlength="500" rows="2" placeholder=""#,
            &placeholder,
            r#"" aria-label=""#,
            &placeholder,
            r#""></textarea>"#,
            &button(Variant::Default, Size::Sm, r#"data-act="post" disabled"#, &esc(t.s("post", "Post"))),
        ]
        .concat();
        let _ = user;
    }
    if talk.comments.is_empty() {
        out += &[r#"<p class="t-meta dep-none">"#, &esc(t.s("no-comments", "No comments yet.")), "</p>"].concat();
    }
    out += r#"<ul class="dep-comments">"#;
    for comment in &talk.comments {
        let name = comment.user.name.as_deref().or(comment.user.handle.as_deref()).unwrap_or_default();
        out += &[r#"<li data-id=""#, &esc(&comment.id), r#""><p class="dep-who"><bdi>"#, &esc(name), "</bdi>"].concat();
        if let Some(side) = comment.side.as_deref().filter(|s| matches!(*s, "YES" | "NO")) {
            let held =
                t.with("held", "Held {{n}} {{side}}", &[("n", &apart(tenths(comment.shares))), ("side", &apart(side))]);
            out += &[r#"<span class="dep-pill" data-side=""#, side, r#"" dir="auto">"#, &isolated(&held), "</span>"]
                .concat();
        }
        if let Some(at) = Moment::read(&comment.created_at) {
            let ago = crate::dates::ago(at, now);
            out += &[r#"<time datetime=""#, &at.iso(), r#"">"#, &esc(&ago), "</time>"].concat();
        }
        if let Some(user) = &user {
            let own = user.id == comment.user.id;
            if !own {
                out += &button(Variant::Ghost, Size::Sm, r#"data-act="report""#, &esc(more.s("report", "Report")));
            }
            if own || user.is_admin {
                out += &button(Variant::Ghost, Size::Sm, r#"data-act="delete""#, &esc(more.s("delete", "Delete")));
            }
        }
        out += &[r#"</p><p class="dep-said" dir="auto">"#, &esc(&comment.body), "</p></li>"].concat();
    }
    out += "</ul>";
    if let Some(cursor) = &talk.next_cursor {
        let extra = [r#"data-act="earlier" data-cursor=""#, &esc(cursor), "\""].concat();
        out += &button(Variant::Ghost, Size::Sm, &extra, &esc(more.s("show-earlier", "Show earlier comments")));
    }
    drawn(view! { <div class="dep-thread" inner_html=out></div> })
}
