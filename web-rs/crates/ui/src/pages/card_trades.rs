//! Trade offers (`TradesPage.tsx`), each a spread: what you give facing what you get. And the composer of a new one
//! (`TradeComposer.tsx`): two trays of cards, and a bar that keeps count and sends.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::cards_common::{self as common, plain, primary};
use super::steam;
use super::{Answers, Drawn, Head};
use crate::address::{Address, segment};
use crate::avatar;
use crate::calc::cards;
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::viewer::use_user;

/// `trade-rules.ts`.
const PER_SIDE: usize = 6;
const PER_CARD: i64 = 10;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stack {
    game_id: String,
    title: String,
    hue: i64,
    card_index: i64,
    foil: bool,
    qty: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    user_id: String,
    handle: Option<String>,
    name: String,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trade {
    id: String,
    status: String,
    partner: Person,
    your_cards: Vec<Stack>,
    their_cards: Vec<Stack>,
}

/// GET /api/games/trades.
#[derive(Deserialize)]
struct Trades {
    incoming: Vec<Trade>,
    outgoing: Vec<Trade>,
    history: Vec<Trade>,
}

/// GET /api/games/trades/composer/$id.
#[derive(Deserialize)]
struct Composer {
    partner: Person,
    inventories: Inventories,
}

#[derive(Deserialize)]
struct Inventories {
    mine: Vec<Stack>,
    theirs: Vec<Stack>,
}

pub fn trades_asks(_: &Address) -> Vec<String> {
    vec!["/api/games/trades".to_owned(), steam::SHELL_ASK.to_owned()]
}

pub fn composer_asks(address: &Address) -> Vec<String> {
    vec![["/api/games/trades/composer/", &segment(address.param("id"))].concat(), steam::SHELL_ASK.to_owned()]
}

fn strip(t: T, stacks: &[Stack], uid: &str) -> AnyView {
    if stacks.is_empty() {
        return view! { <p class="mq-note cx-nothing">{t.s("steam-trade-nothing", "Nothing")}</p> }.into_any();
    }
    let items = stacks
        .iter()
        .enumerate()
        .map(|(at, c)| {
            let art = cards::art(&c.game_id, &c.title, c.hue, c.card_index, c.foil, &format!("{uid}-{at}"));
            let tip = format!("{} · {}", cards::card_name(&c.game_id, c.card_index), c.title);
            view! {
                <li title=tip>
                    <span class="cx-face" inner_html=art></span>
                    {(c.qty > 1).then(|| view! { <b class="cx-times">{format!("×{}", c.qty)}</b> })}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="cx-strip">{items}</ul> }.into_any()
}

fn row(t: T, trade: &Trade, uid: &str, actions: AnyView) -> AnyView {
    let to = ["/games/profile/", &segment(trade.partner.handle.as_deref().unwrap_or(&trade.partner.user_id))].concat();
    let face = avatar::html(trade.partner.image.as_deref(), "", 32, "");
    view! {
        <li class="cx-trade">
            <a class="cx-seller" href=localized(&to)>
                <span inner_html=face></span>
                <bdi>{trade.partner.name.clone()}</bdi>
            </a>
            <div class="cx-sides">
                <div>
                    <h3>{t.s("steam-trade-you-give", "You give")}</h3>
                    {strip(t, &trade.your_cards, &[uid, "g"].concat())}
                </div>
                {icon(Icon::ArrowLeftRight, "cx-swap")}
                <div>
                    <h3>{t.s("steam-trade-you-get", "You get")}</h3>
                    {strip(t, &trade.their_cards, &[uid, "t"].concat())}
                </div>
            </div>
            <div class="cx-row">{actions}</div>
        </li>
    }
    .into_any()
}

/// A press that changes an offer. The page is read again whatever the app says, and when it says nothing.
fn act(t: T, path: &'static str, id: &str, done: &'static str, label: &'static str, class: String) -> AnyView {
    view! {
        <button
            type="button"
            data-slot="button"
            class=class
            data-post=path
            data-body=json!({"tradeId": id}).to_string()
            data-wait="15000"
            data-ok=done
            data-codes=common::trade_codes(t)
            data-fail=common::trade_fail(t)
            data-reread=""
        >
            {label}
        </button>
    }
    .into_any()
}

fn trades_body(data: &Trades) -> AnyView {
    let t = use_t("games-hub");
    let incoming: Vec<_> = data
        .incoming
        .iter()
        .enumerate()
        .map(|(at, tr)| {
            let actions = view! {
                {act(
                    t,
                    "/api/games/trades/accept",
                    &tr.id,
                    t.s("steam-trade-accepted", "Trade complete."),
                    t.s("steam-trade-accept", "Accept"),
                    primary(),
                )}
                {act(
                    t,
                    "/api/games/trades/decline",
                    &tr.id,
                    t.s("steam-trade-declined", "Offer declined."),
                    t.s("steam-trade-decline", "Decline"),
                    plain(),
                )}
            }
            .into_any();
            row(t, tr, &format!("i{at}"), actions)
        })
        .collect();
    let outgoing: Vec<_> = data
        .outgoing
        .iter()
        .enumerate()
        .map(|(at, tr)| {
            let cancel = act(
                t,
                "/api/games/trades/cancel",
                &tr.id,
                t.s("steam-trade-canceled", "Offer withdrawn."),
                t.s("steam-trade-cancel", "Cancel offer"),
                plain(),
            );
            row(t, tr, &format!("o{at}"), cancel)
        })
        .collect();
    let section = |id: &'static str, title: &'static str, rows: Vec<AnyView>, empty: &'static str| {
        let body = match rows.is_empty() {
            true => view! {
                <div class="cx-bare">
                    <div class="cx-slots cx-pair" aria-hidden="true"><i></i>{icon(Icon::ArrowLeftRight, "cx-swap")}<i></i></div>
                    <p>{empty}</p>
                </div>
            }
            .into_any(),
            false => view! { <ul class="cx-trades">{rows.into_iter().collect_view()}</ul> }.into_any(),
        };
        (id, title, body)
    };
    let block = |(id, title, body): (&'static str, &'static str, AnyView), count: usize| {
        view! {
            <section class="cx-panel" aria-labelledby=id>
                <h2 id=id class="cx-h">{title} <span class="cx-count">{count}</span></h2>
                {body}
            </section>
        }
    };
    let history = (!data.history.is_empty()).then(|| {
        let rows = data
            .history
            .iter()
            .enumerate()
            .map(|(at, tr)| {
                let status = match tr.status.as_str() {
                    "ACCEPTED" => t.s("steam-trade-status-accepted", "Accepted"),
                    "DECLINED" => t.s("steam-trade-status-declined", "Declined"),
                    "CANCELED" => t.s("steam-trade-status-canceled", "Withdrawn"),
                    _ => t.s("steam-trade-status-expired", "Expired"),
                };
                row(t, tr, &format!("h{at}"), view! { <span class="mq-note">{status}</span> }.into_any())
            })
            .collect_view();
        view! {
            <section class="cx-panel" aria-labelledby="stm-tr-hist">
                <h2 id="stm-tr-hist" class="cx-h">{t.s("steam-trades-history", "Recent")}</h2>
                <ul class="cx-trades">{rows}</ul>
            </section>
        }
    });
    let waiting = data.incoming.len();
    let badge = t.with("steam-pending-trades", "Pending trade offers: {{n}}", &[("n", &waiting)]).into_owned();
    view! {
        <span hidden="" data-pending=waiting data-label=badge></span>
        {block(
            section(
                "stm-tr-in",
                t.s("steam-trades-incoming", "Incoming"),
                incoming,
                t.s("steam-trades-none-in", "No offers waiting for you."),
            ),
            waiting,
        )}
        {block(
            section(
                "stm-tr-out",
                t.s("steam-trades-outgoing", "Outgoing"),
                outgoing,
                t.s("steam-trades-none-out", "You have no offers out."),
            ),
            data.outgoing.len(),
        )}
        {history}
    }
    .into_any()
}

fn head(title: &str, description: String, path: String) -> Head {
    Head {
        title: format!("{title} | RMH Studios"),
        description,
        path,
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }
}

pub const TRADES_ABOUT: &str = "Your incoming and outgoing trading card offers.";

pub fn trades(_: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    let data: Trades = answers.found(0)?;
    let t = use_t("games-hub");
    let body = view! {
        <p class="cx-lead">
            {t.s("steam-trades-blurb", "Offer cards to someone you follow or who follows you. Open their profile and choose Trade.")}
        </p>
        <div data-cards="" data-part="/api/rs/card-trades">{trades_body(&data)}</div>
    }
    .into_any();
    let title = t.s("steam-trades", "Trade Offers");
    let view = common::community("/games/trades", Some(title), steam::pending(answers, 1), body);
    let head = head("Trade Offers", TRADES_ABOUT.to_owned(), "/games/trades".to_owned());
    Some(Drawn { view, head: Some(head), status: 200 })
}

pub fn trades_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    super::drawn(trades_body(&answers.found(0)?))
}

fn tray(t: T, side: &'static str, heading: &'static str, stacks: &[Stack]) -> AnyView {
    let body = if stacks.is_empty() {
        view! { <p class="cx-quiet">{t.s("steam-trade-no-cards", "No trading cards.")}</p> }.into_any()
    } else {
        let items = stacks
            .iter()
            .enumerate()
            .map(|(at, c)| {
                let art = cards::art(&c.game_id, &c.title, c.hue, c.card_index, c.foil, &format!("{side}{at}"));
                let name = cards::card_name(&c.game_id, c.card_index);
                let item = json!({"gameId": c.game_id, "cardIndex": c.card_index, "foil": c.foil}).to_string();
                view! {
                    <li class="cx-tile" data-item=item data-cap=c.qty.min(PER_CARD)>
                        <span class="cx-face" inner_html=art></span>
                        <div class="cx-step">
                            <button
                                type="button"
                                data-slot="button"
                                class=plain()
                                data-step="-1"
                                aria-label=t.with("steam-trade-less", "Remove one {{name}}", &[("name", &name)]).into_owned()
                                disabled=true
                            >
                                {icon(Icon::Minus, "")}
                            </button>
                            <span aria-live="polite" dir="ltr">
                                <b data-n="">"0"</b>
                                "/"
                                {c.qty}
                            </span>
                            <button
                                type="button"
                                data-slot="button"
                                class=plain()
                                data-step="1"
                                aria-label=t.with("steam-trade-more", "Add one {{name}}", &[("name", &name)]).into_owned()
                            >
                                {icon(Icon::Plus, "")}
                            </button>
                        </div>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="cx-wall cx-small">{items}</ul> }.into_any()
    };
    view! {
        <section class="cx-panel cx-tray" data-side=side data-most=PER_SIDE>
            <h2 class="cx-h">{heading} <span class="cx-count" data-distinct="">"0"</span></h2>
            {body}
        </section>
    }
    .into_any()
}

pub fn composer(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    // A member who is not there, a stranger or yourself has no composer: React says so.
    let data: Composer = answers.found(0)?;
    let t = use_t("games-hub");
    let give = t.s("steam-trade-you-give", "You give");
    let get = t.s("steam-trade-you-get", "You get");
    let body = view! {
        <div data-cards="" data-codes=common::trade_codes(t) data-fail=common::trade_fail(t)>
            <form
                novalidate=""
                data-offer=data.partner.user_id.clone()
                data-post="/api/games/trades/propose"
                data-wait="15000"
                data-ok=t.s("steam-trade-sent", "Offer sent.")
                data-then=localized("/games/trades")
            >
                <div class="cx-trays">
                    {tray(t, "give", give, &data.inventories.mine)}
                    {tray(t, "ask", get, &data.inventories.theirs)}
                </div>
                <div class="cx-send">
                    <p>
                        <span>{give} " " <b data-total="give">"0"</b></span>
                        {icon(Icon::ArrowLeftRight, "cx-swap")}
                        <span>{get} " " <b data-total="ask">"0"</b></span>
                    </p>
                    <button type="submit" data-slot="button" class=primary() disabled=true>
                        {t.s("steam-trade-send", "Send offer")}
                    </button>
                    <p class="mq-note">{t.s("steam-trade-note", "Nothing moves until they accept. The offer expires in 14 days.")}</p>
                </div>
            </form>
        </div>
    }
    .into_any();
    let path = address.path.to_string();
    let title = t.with("steam-trade-with", "Trade with {{name}}", &[("name", &data.partner.name)]).into_owned();
    let view = common::community(&path, Some(&title), steam::pending(answers, 1), body);
    let head = head("New trade offer", "Choose cards to trade with another member.".to_owned(), path);
    Some(Drawn { view, head: Some(head), status: 200 })
}
