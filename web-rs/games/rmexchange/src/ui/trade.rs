//! The trading screen (`ui/TradeScreen.tsx` and what it holds): from 1280px the watchlist, the chart over the account's
//! lists, and the book and tape over the ticket; below that the phone's stack, with the ticket in a sheet.

use kit::{Html, act, html, use_t};

use super::*;
use crate::app::{App, Menu, Msg, TradeRef};
use crate::chart::{INDICATORS, PERIOD_MAX, PERIOD_MIN, Tool};
use crate::engine::decimal::{PRICE_DECIMALS, fixed, format_compact, format_dec, from_units, number, to_units};
use crate::engine::drawings::{Kind, TEXT_MAX};
use crate::engine::fees::format_rate;
use crate::engine::types::{MarginStatus, OrderKind, Side, Tif};
use crate::engine::{INTERVALS, TABLES, live, tick_bars};
use crate::store::Status;
use crate::when;

const PANEL_TH: &str = "t-meta px-3 py-1 text-start font-normal text-site-text-muted";
const PANEL_TH_END: &str = "t-meta px-3 py-1 text-end font-normal text-site-text-muted";
const TD: &str = "t-body px-3 py-1.5 tabular-nums";
const TD_END: &str = "t-body px-3 py-1.5 tabular-nums text-end";
const NAME_ROWS: usize = 8;
const TAPE_ROWS: usize = 17;

fn sector_label(sector: &'static str) -> &'static str {
    let t = use_t("rmexchange");
    match sector {
        "tech" => t.s("sector.tech", "Tech"),
        "banks" => t.s("sector.banks", "Banks"),
        "pharma" => t.s("sector.pharma", "Pharma"),
        "energy" => t.s("sector.energy", "Energy"),
        "consumer" => t.s("sector.consumer", "Consumer"),
        "auto" => t.s("sector.auto", "Auto"),
        "media" => t.s("sector.media", "Media"),
        "crypto" => t.s("sector.crypto", "Crypto"),
        other => other,
    }
}

fn hms(ms: f64) -> String {
    let s = (ms / 1000.0).floor().max(0.0) as i64;
    format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

fn session(app: &App) -> Html {
    let t = use_t("rmexchange");
    let Some(market) = app.store.market(&app.store.symbol) else { return html! {} };
    let next = market.next_change.map(|n| n.0);
    let open = market.status == "open" && next.is_none_or(|n| n == 0.0 || n > app.now);
    let said = match next {
        None => t.s("session.always", "Open 24/7").into(),
        Some(next) if open => t.with("session.openFor", "Open, closes in {{time}}", &[("time", &hms(next - app.now))]),
        Some(next) => t.with("session.closedFor", "Closed, opens in {{time}}", &[("time", &hms(next - app.now))]),
    };
    html! {
        span class="t-meta inline-flex items-center gap-1.5 whitespace-nowrap tabular-nums" {
            span aria-hidden="true" class=(if open { "text-site-success" } else { "text-site-text-muted" }) { (if open { "●" } else { "○" }) }
            (said)
        }
    }
}

fn picker(app: &App) -> Html {
    let t = use_t("rmexchange");
    let symbol = &app.store.symbol;
    html! {
        div class="w-60 max-w-full" {
            select class=(SELECT) aria-label=(t.s("header.symbol", "Symbol")) value=(symbol) data-change=(act(&Msg::Symbol("$value".into()))) {
                @for sector in TABLES.sectors.iter() {
                    optgroup label=(sector_label(sector.0)) {
                        @for i in TABLES.instruments.iter().filter(|i| i.sector == *sector) {
                            option value=(i.symbol) selected[i.symbol.0 == symbol] { (i.symbol) " · " (i.name) }
                        }
                    }
                }
            }
        }
    }
}

fn header(app: &App) -> Html {
    let t = use_t("rmexchange");
    let tk = app.store.tickers.get(&app.store.symbol);
    let change = tk.and_then(|tk| tk.change.as_deref());
    let up = change.map_or(0.0, number);
    let glyph = if up > 0.0 {
        "▲"
    } else if up < 0.0 {
        "▼"
    } else {
        ""
    };
    let percent = tk.and_then(|tk| tk.change_pct.as_deref()).filter(|p| !p.is_empty());
    let last = format_dec(tk.and_then(|tk| tk.last.as_deref()), 2, false);
    html! {
        div class="flex flex-wrap items-center gap-x-5 gap-y-2 py-2" {
            (picker(app))
            div class="flex items-baseline gap-3 tabular-nums" {
                span class="t-heading text-site-text" data-rmx-last="" { (last) }
                span class={ "t-body " (tone(change)) } {
                    span aria-hidden="true" { (glyph) " " }
                    bdi dir="ltr" { @if let Some(p) = percent { (format_dec(Some(p), 2, true)) "%" } @else { "–" } }
                }
            }
            @if app.wide {
                dl class="t-meta flex gap-4 tabular-nums text-site-text-muted" {
                    div class="flex gap-1" { dt { (t.s("header.high", "H")) } dd class="text-site-text" { (format_dec(tk.and_then(|tk| tk.high.as_deref()), 2, false)) } }
                    div class="flex gap-1" { dt { (t.s("header.low", "L")) } dd class="text-site-text" { (format_dec(tk.and_then(|tk| tk.low.as_deref()), 2, false)) } }
                    div class="flex gap-1" { dt { (t.s("header.volume", "Vol")) } dd class="text-site-text" { (format_compact(tk.and_then(|tk| tk.volume.as_deref()))) } }
                }
            }
            (session(app))
            @if app.wide {
                span class="t-meta ms-auto whitespace-nowrap tabular-nums text-site-text-muted" {
                    (t.s("header.equity", "Equity")) " "
                    span class="text-site-text" { (format_dec(app.store.account.as_ref().map(|a| live::live_equity(a, &app.store.tickers)).as_deref(), 2, false)) }
                }
            }
        }
    }
}

fn value_skeleton() -> Html {
    html! {
        span aria-hidden="true" class="flex flex-col items-end" {
            span class="t-body flex h-[1lh] items-center" { (bar("h-[0.72em] w-14")) }
            span class="t-meta flex h-[1lh] items-center" { (bar("h-[0.72em] w-10")) }
        }
    }
}

fn watchlist(app: &App) -> Html {
    let t = use_t("rmexchange");
    let index = app.store.index.as_ref();
    let loading = app.store.status == Status::Loading;
    let change = index.map(|i| (number(&i.c) / number(&i.o) - 1.0) * 100.0);
    let index_tone = match change {
        Some(c) if c > 0.0 => "text-site-success",
        Some(c) if c < 0.0 => "text-site-danger",
        Some(_) => "text-site-text-muted",
        None => "",
    };
    html! {
        nav aria-label=(t.s("watchlist.title", "Watchlist")) class="flex min-h-0 flex-1 flex-col" {
            h2 class="t-label px-3 py-2 text-site-text-muted" { (t.s("watchlist.title", "Watchlist")) }
            div class="flex items-center justify-between border-b border-site-border px-3 py-2 tabular-nums" {
                span class="t-body" title=(t.s("watchlist.indexHint", "Equal-weighted index of the 20 stocks; not tradable")) { "RMH20" }
                @if loading && index.is_none() {
                    (value_skeleton())
                } @else {
                    span class="flex flex-col items-end" {
                        span class="t-body" { @if let Some(i) = index { (format_dec(Some(&i.c), 2, false)) } @else { "–" } }
                        span class={ "t-meta " (index_tone) } {
                            bdi dir="ltr" {
                                @if let Some(c) = change { (if c > 0.0 { "+" } else if c < 0.0 { "−" } else { "" }) (fixed(c.abs(), 2)) "%" }
                                @else { "–" }
                            }
                        }
                    }
                }
            }
            div class="min-h-0 flex-1 overflow-y-auto" data-key="watch" {
                @for sector in TABLES.sectors.iter() {
                    section aria-label=(sector_label(sector.0)) {
                        h3 class="t-meta border-b border-site-border px-3 pb-1 pt-3 text-site-text-muted" { (sector_label(sector.0)) }
                        ul {
                            @for i in TABLES.instruments.iter().filter(|i| i.sector == *sector) {
                                @let tk = app.store.tickers.get(i.symbol.0);
                                @let selected = app.store.symbol == i.symbol.0;
                                li data-key=(i.symbol) {
                                    button type="button" data-do=(act(&Msg::Symbol(i.symbol.0.into()))) aria-current=[selected.then_some("true")]
                                        class={ "flex min-h-9 w-full items-center justify-between gap-3 px-3 py-1 text-start tabular-nums text-site-text hover:bg-site-bg-subtle pointer-coarse:min-h-11 " (if selected { "font-semibold" } else { "" }) } {
                                        span class="t-body" { (i.symbol) }
                                        @if loading && tk.is_none() {
                                            (value_skeleton())
                                        } @else {
                                            @let pct = tk.and_then(|tk| tk.change_pct.as_deref()).filter(|p| !p.is_empty());
                                            span class="flex flex-col items-end" {
                                                span class="t-body" { (format_dec(tk.and_then(|tk| tk.last.as_deref()), 2, false)) }
                                                span class={ "t-meta " (tone(tk.and_then(|tk| tk.change_pct.as_deref()))) } {
                                                    bdi dir="ltr" { @if let Some(p) = pct { (format_dec(Some(p), 2, true)) "%" } @else { "–" } }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn book(app: &App) -> Html {
    let t = use_t("rmexchange");
    let qd = app.store.market(&app.store.symbol).map_or(0, |m| m.qty_decimals);
    let asks = app.store.book_levels(false);
    let bids = app.store.book_levels(true);
    let cents = |l: Option<&(String, String)>| l.and_then(|l| to_units(&l.0, PRICE_DECIMALS));
    let spread =
        cents(bids.first()).zip(cents(asks.first())).map(|(b, a)| format_dec(Some(&from_units(a - b, 2)), 2, false));
    let row = |level: &(String, String), ask: bool| {
        html! {
            li data-key=(level.0) {
                button type="button" data-do=(act(&Msg::Level(level.0.clone())))
                    aria-label=(t.with("book.useLevel", "Use {{px}} in the ticket", &[("px", &level.0)]))
                    class="grid h-6 w-full grid-cols-2 items-center px-3 text-start tabular-nums transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle pointer-coarse:h-11" {
                    span class={ "t-body " (if ask { "text-site-danger" } else { "text-site-success" }) } { (format_dec(Some(&level.0), 2, false)) }
                    span class="t-body text-end text-site-text" { (format_dec(Some(&level.1), qd, false)) }
                }
            }
        }
    };
    let placeholder = || {
        html! {
            ul aria-hidden="true" {
                @for i in 0..NAME_ROWS {
                    li class="grid h-6 grid-cols-2 items-center px-3 pointer-coarse:h-11" {
                        (bar("h-3 w-12"))
                        (bar(["h-3 justify-self-end ", ["w-8", "w-12", "w-16"][i * 7 % 3]].concat().as_str()))
                    }
                }
            }
        }
    };
    let rule = |said: &str| {
        html! {
            div class="t-meta flex items-center justify-between border-y border-site-border px-3 py-1 tabular-nums text-site-text-muted" {
                span { (t.s("book.spread", "Spread")) }
                span { (said) }
            }
        }
    };
    html! {
        section aria-label=(t.s("book.title", "Order book")) class="flex flex-col" {
            div class="t-meta grid grid-cols-2 px-3 py-1 text-site-text-muted" {
                span { (t.s("book.price", "Price")) }
                span class="text-end" { (t.s("book.size", "Size")) }
            }
            @if app.store.book.is_none() {
                div role="status" aria-busy="true" {
                    span class="sr-only" { (t.s("book.loading", "Loading the book…")) }
                    (placeholder()) (rule("–")) (placeholder())
                }
            } @else {
                div {
                    ul aria-label=(t.s("book.asks", "Asks")) data-key="asks" { @for l in asks.iter().take(NAME_ROWS).rev() { (row(l, true)) } }
                    (rule(spread.as_deref().unwrap_or("–")))
                    ul aria-label=(t.s("book.bids", "Bids")) data-key="bids" { @for l in bids.iter().take(NAME_ROWS) { (row(l, false)) } }
                }
            }
        }
    }
}

fn tape(app: &App) -> Html {
    let t = use_t("rmexchange");
    let qd = app.store.market(&app.store.symbol).map_or(0, |m| m.qty_decimals);
    let ready = app.store.loaded.trades || !app.store.trades.is_empty();
    html! {
        section aria-label=(t.s("tape.title", "Trades")) class="flex flex-col" {
            div class="t-meta grid grid-cols-[1fr_auto_4.5rem] gap-2 px-3 py-1 text-site-text-muted" {
                span { (t.s("book.price", "Price")) }
                span class="text-end" { (t.s("book.size", "Size")) }
                span class="text-end" { (t.s("tape.time", "Time")) }
            }
            @if !ready {
                div role="status" aria-busy="true" {
                    span class="sr-only" { (t.s("tape.loading", "Loading trades…")) }
                    ul aria-hidden="true" {
                        @for _ in 0..TAPE_ROWS {
                            li class="grid h-6 grid-cols-[1fr_auto_4.5rem] items-center gap-2 px-3" { (bar("h-3 w-12")) (bar("h-3 w-8")) (bar("h-2.5 w-14 justify-self-end")) }
                        }
                    }
                }
            } @else {
                ul {
                    @for trade in app.store.trades.iter().take(TAPE_ROWS) {
                        li data-key=(trade.id.0) class="grid h-6 grid-cols-[1fr_auto_4.5rem] items-center gap-2 px-3 tabular-nums" {
                            span class={ "t-body " (if trade.aggressor == Side::Buy { "text-site-success" } else { "text-site-danger" }) } {
                                span class="sr-only" { (if trade.aggressor == Side::Buy { t.s("tape.buy", "Buy") } else { t.s("tape.sell", "Sell") }) " " }
                                (format_dec(Some(&trade.px), 2, false))
                            }
                            span class="t-body text-end" { (format_dec(Some(&trade.qty), qd, false)) }
                            span class="t-meta text-end text-site-text-muted" { (when::time(trade.ts.0)) }
                        }
                    }
                }
            }
        }
    }
}

/// A warning when equity nears (or fell under) maintenance, and a notice of a buy-in in the last day.
pub fn margin_banner(app: &App) -> Html {
    let t = use_t("rmexchange");
    let status = app.store.account.as_ref().and_then(|a| live::margin_status(a, &app.store.tickers));
    let near = matches!(status, Some(MarginStatus::Warning | MarginStatus::BuyIn));
    let recent = app.recent_buy_in();
    if !near && recent.is_none() {
        return html! {};
    }
    html! {
        div role="status" data-rmx-margin-banner="" class="t-meta flex flex-col gap-1 rounded-site-sm border border-site-danger/40 bg-site-danger/10 px-2.5 py-2 text-site-text" {
            @if near {
                p {
                    strong class="text-site-danger" { (t.s("margin.nearTitle", "Close to a buy-in.")) } " "
                    (t.s("margin.nearBody", "Your equity is near 30% of your shorts’ value. Below it the exchange buys your shorts back at market."))
                }
            }
            @if let Some(b) = recent {
                p { (t.with("margin.boughtIn", "Bought in: {{qty}} {{symbol}} covered at market (mark {{mark}}).", &[("qty", &b.qty), ("symbol", &b.symbol), ("mark", &format_dec(Some(&b.mark), 2, false))])) }
            }
        }
    }
}

fn side_button(app: &App, side: Side, label: &str) -> Html {
    let on = app.form.side == side;
    let class = match (on, side) {
        (true, Side::Buy) => "border-site-success text-site-success",
        (true, Side::Sell) => "border-site-danger text-site-danger",
        _ => "border-site-border text-site-text-muted",
    };
    let base = button!("bg-site-surface hover:bg-site-bg-subtle", "h-9 px-4 pointer-coarse:h-11");
    html! { button type="button" aria-pressed=(if on { "true" } else { "false" }) data-do=(act(&Msg::Side(side))) class={ (base) " " (class) } { (label) } }
}

fn ticket(app: &App) -> Html {
    let t = use_t("rmexchange");
    let form = &app.form;
    let symbol = &app.store.symbol;
    let tier = app.store.account.as_ref().map_or(0, |a| a.fee_tier);
    let market_order = form.kind == OrderKind::Market;
    app.with_ticket(|x| {
        let qd = x.qty_decimals;
        let side_label = match form.side {
            Side::Buy if x.covers => t.s("ticket.cover", "Cover"),
            Side::Buy => t.s("ticket.buy", "Buy"),
            Side::Sell if x.opens_short && x.held_units > 0 => t.s("ticket.sellAndShort", "Sell & short"),
            Side::Sell if x.opens_short => t.s("ticket.short", "Short"),
            Side::Sell => t.s("ticket.sell", "Sell"),
        };
        let price = format_dec(Some(x.limit_px), 2, false);
        let vars: [(&str, &dyn std::fmt::Display); 4] = [("side", &side_label), ("qty", &form.qty), ("symbol", symbol), ("price", &price)];
        let submit = if !x.valid {
            t.with("ticket.submitIdle", "{{side}} {{symbol}}", &vars)
        } else if market_order {
            t.with("ticket.submitMarket", "{{side}} {{qty}} {{symbol}} at market", &vars)
        } else {
            t.with("ticket.submitLimit", "{{side}} {{qty}} {{symbol}} @ {{price}}", &vars)
        };
        let liquidity = if x.crosses { t.s("ticket.taker", "taker") } else { t.s("ticket.maker", "maker") };
        let rate = x.rate.map(|(stock, micro)| {
            let rate = format_rate(stock, micro);
            if stock {
                t.with("ticket.ratePerShare", "{{rate}} / share", &[("rate", &rate)]).into_owned()
            } else {
                t.with("ticket.rateOfNotional", "{{rate}} of notional", &[("rate", &rate)]).into_owned()
            }
        });
        let estimate = x.fee.as_deref().map(|f| format_dec(Some(f), 2, false)).or(rate).unwrap_or_else(|| "–".into());
        let qty_bad = x.qty_ok == Some(false);
        let price_bad = x.price_ok == Some(false);
        let cents = |n: f64| format_dec(Some(&live::money(n)), 2, false);
        html! {
            form data-submit=(act(&Msg::Submit)) novalidate aria-label=(t.s("ticket.title", "Order ticket")) data-rmx-ticket="" class="flex flex-col gap-3 px-3 py-3" {
                (margin_banner(app))
                div role="group" aria-label=(t.s("ticket.side", "Side")) class="grid grid-cols-2 gap-2" {
                    (side_button(app, Side::Buy, t.s("ticket.buy", "Buy")))
                    (side_button(app, Side::Sell, t.s("ticket.sellShort", "Sell / Short")))
                }
                div class="grid grid-cols-2 gap-2" {
                    label class="flex flex-col gap-1" {
                        span class="t-meta text-site-text-muted" { (t.s("ticket.type", "Type")) }
                        select class=(SELECT) value=(if market_order { "market" } else { "limit" }) data-change=(act(&Msg::Kind("$value".into()))) {
                            option value="limit" selected[!market_order] { (t.s("ticket.limit", "Limit")) }
                            option value="market" selected[market_order] { (t.s("ticket.market", "Market")) }
                        }
                    }
                    label class="flex flex-col gap-1" {
                        span class="t-meta text-site-text-muted" { (t.s("ticket.tif", "Time in force")) }
                        @let tif = if market_order { Tif::Ioc } else { form.tif };
                        select class=(SELECT) value=(tif.word()) disabled[market_order] data-change=(act(&Msg::Tif("$value".into()))) {
                            option value="gtc" selected[tif == Tif::Gtc] { (t.s("ticket.gtc", "GTC")) }
                            option value="ioc" selected[tif == Tif::Ioc] { (t.s("ticket.ioc", "IOC")) }
                            option value="day" selected[tif == Tif::Day] { (t.s("ticket.day", "Day")) }
                        }
                    }
                }
                div class="grid grid-cols-2 gap-2" {
                    label class="flex flex-col gap-1" {
                        span class="t-meta text-site-text-muted" { (t.s("ticket.qty", "Quantity")) }
                        input id="rmx-qty" class={ (INPUT) " h-9 tabular-nums pointer-coarse:h-11" } inputmode="decimal" autocomplete="off"
                            value=(form.qty) data-input=(act(&Msg::Qty("$value".into()))) aria-invalid=[qty_bad.then_some("true")] aria-describedby="rmx-qty-note";
                    }
                    label class="flex flex-col gap-1" {
                        span class="t-meta text-site-text-muted" { (t.s("ticket.price", "Price")) }
                        input class={ (INPUT) " h-9 tabular-nums pointer-coarse:h-11" } inputmode="decimal" autocomplete="off"
                            value=(if market_order { "" } else { &form.price })
                            placeholder=(if market_order { t.s("ticket.atMarket", "Market") } else { x.touch.unwrap_or("") })
                            disabled[market_order] data-input=(act(&Msg::Price("$value".into()))) aria-invalid=[price_bad.then_some("true")] aria-describedby="rmx-px-note";
                    }
                }
                div class="t-meta min-h-4 text-site-danger" aria-live="polite" {
                    span id="rmx-qty-note" {
                        @if qty_bad {
                            @if qd == 0 { (t.s("ticket.qtyWhole", "Whole shares only.")) }
                            @else { (t.with("ticket.qtyDecimals", "Up to {{n}} decimal places.", &[("n", &qd)])) }
                        }
                    }
                    span id="rmx-px-note" {
                        @if price_bad { (t.with("ticket.priceTick", "Price must be a multiple of {{tick}}.", &[("tick", &x.tick)])) }
                        @if form.post_only && x.crosses && !market_order { (t.s("ticket.wouldCross", "Post-only would cross the book.")) }
                    }
                }
                label class="t-body flex items-center gap-2 pointer-coarse:min-h-11" {
                    input type="checkbox" class=(CHECKBOX) checked[form.post_only] disabled[market_order] data-change=(act(&Msg::PostOnly));
                    (t.s("ticket.postOnly", "Post-only"))
                }
                @if let Some(short) = x.short.filter(|_| x.opens_short) {
                    div data-rmx-short-preview="" class="t-meta flex flex-col gap-1 rounded-site-sm border border-site-danger/40 px-2.5 py-2 tabular-nums" {
                        p class="text-site-text" {
                            @let opened = from_units(short.short_units, qd);
                            @if x.held_units > 0 {
                                (t.with("ticket.flipNote", "Sells your {{held}} and opens a short of {{short}}.", &[("held", &format_dec(Some(&from_units(x.held_units, qd)), qd, false)), ("short", &opened)]))
                            } @else {
                                (t.with("ticket.shortNote", "Opens a short of {{short}}.", &[("short", &opened)]))
                            }
                        }
                        dl class="grid grid-cols-[1fr_auto] gap-x-3 gap-y-0.5 text-site-text-muted" {
                            dt { (t.s("ticket.marginRequired", "Margin required (50%)")) }
                            dd class={ "text-end " (if x.no_margin { "text-site-danger" } else { "text-site-text" }) } { (num(&cents(short.required))) }
                            dt { (t.s("ticket.marginAvailable", "Free cash")) }
                            dd class="text-end text-site-text" { (num(&cents(short.available))) }
                            dt { (t.s("ticket.marginLocked", "Locked until covered")) }
                            dd class="text-end text-site-text" { (num(&cents(short.locked))) }
                            dt { (t.s("ticket.buyInAt", "Bought in near")) }
                            dd class="text-end text-site-text" { (num(&short.buy_in_px.map_or("–".into(), cents))) }
                        }
                        @if x.no_margin { p class="text-site-danger" { (t.s("ticket.noMargin", "Not enough free cash for this short’s margin.")) } }
                    }
                }
                dl class="t-meta flex items-baseline justify-between gap-3 tabular-nums text-site-text-muted" {
                    dt { (t.with("ticket.estFee", "Est. fee ({{liq}}, tier {{tier}})", &[("liq", &liquidity), ("tier", &tier)])) }
                    dd class="text-end text-site-text" { (estimate) }
                }
                button type="submit" class={ (PRIMARY) " w-full" } disabled[!x.valid || app.placing] aria-busy=[app.placing.then_some("true")] {
                    @if app.placing {
                        span class="size-4 animate-spin rounded-full border-2 border-current border-t-transparent" aria-hidden="true" {}
                        span class="sr-only" { (submit) }
                    } @else {
                        (submit)
                    }
                }
            }
        }
    })
}

fn loading_table(label: &str, head: &Html, columns: &[&str]) -> Html {
    html! {
        div role="status" aria-busy="true" {
            span class="sr-only" { (label) }
            table class="w-full" aria-hidden="true" {
                thead { (head) }
                tbody {
                    @for _ in 0..3 {
                        tr class="border-b border-site-border" {
                            @for extra in columns { td class={ "t-body px-3 py-1.5 " (extra) } { span class="flex h-[1lh] items-center" { (bar("h-[0.72em] w-full max-w-16")) } } }
                        }
                    }
                }
            }
        }
    }
}

fn qty_decimals(app: &App, symbol: &str) -> u32 {
    app.store.market(symbol).map_or(0, |m| m.qty_decimals)
}

fn positions(app: &App) -> Html {
    let t = use_t("rmexchange");
    let head = html! {
        tr class="border-b border-site-border" {
            th class=(PANEL_TH) { (t.s("col.symbol", "Symbol")) }
            th class=(PANEL_TH_END) { (t.s("col.qty", "Qty")) }
            th class=(PANEL_TH_END) { (t.s("col.avg", "Avg")) }
            th class={ (PANEL_TH_END) " hidden sm:table-cell" } { (t.s("col.last", "Last")) }
            th class={ (PANEL_TH_END) " hidden lg:table-cell" } { (t.s("col.value", "Value")) }
            th class=(PANEL_TH_END) { (t.s("col.pnl", "P&L")) }
            th class=(PANEL_TH) { span class="sr-only" { (t.s("col.actions", "Actions")) } }
        }
    };
    let account = app.store.account.as_ref();
    if !app.store.loaded.account && account.is_none() {
        return loading_table(
            t.s("positions.loading", "Loading positions…"),
            &head,
            &["", "", "", "hidden sm:table-cell", "hidden lg:table-cell", "", ""],
        );
    }
    let Some(account) = account.filter(|a| !a.positions.is_empty()) else {
        return empty(t.s("positions.empty", "No positions yet"));
    };
    let tickers = &app.store.tickers;
    html! {
        table class="w-full" {
            thead { (head) }
            tbody {
                @for p in &account.positions {
                    @let short = p.short();
                    @let pnl = live::position_pnl(p, tickers);
                    @let buy_in = live::position_buy_in(account, p, tickers).filter(|b| short && !b.is_empty());
                    tr data-key=(p.symbol) data-rmx-position=(if short { "short" } else { "long" }) class={ "border-b border-site-border " (if short { "bg-site-danger/5" } else { "" }) } {
                        td class=(TD) {
                            span class="inline-flex items-center gap-1.5" {
                                (p.symbol)
                                @if short { span class="t-meta rounded-site-sm border border-site-danger/50 px-1 leading-4 text-site-danger max-sm:sr-only" { (t.s("positions.short", "Short")) } }
                            }
                            @if let Some(px) = &buy_in {
                                span class="t-meta hidden text-site-text-muted sm:block" { (t.with("positions.buyInAt", "Buy-in near {{px}}", &[("px", &format_dec(Some(px), 2, false))])) }
                            }
                        }
                        td class={ (TD_END) " " (if short { "text-site-danger" } else { "" }) } { (format_dec(Some(&p.qty), qty_decimals(app, &p.symbol), false)) }
                        td class=(TD_END) { (format_dec(Some(&p.avg_px), 2, false)) }
                        td class={ (TD_END) " hidden sm:table-cell" } { (format_dec(live::position_last(p, tickers).as_deref(), 2, false)) }
                        td class={ (TD_END) " hidden lg:table-cell" } { (num(&format_dec(Some(&live::position_value(p, tickers)), 2, false))) }
                        td class={ (TD_END) " " (tone(Some(&pnl))) } {
                            (num(&format_dec(Some(&pnl), 2, true)))
                            @if let Some(pct) = live::position_pnl_pct(p, tickers) {
                                span class="t-meta ms-1.5 max-sm:block max-sm:ms-0" { bdi dir="ltr" { "(" (format_dec(Some(&pct), 2, true)) "%)" } }
                            }
                        }
                        td class={ (TD_END) " whitespace-nowrap" } {
                            button type="button" class=(XS_GHOST) data-slot="button" data-variant="ghost" data-size="xs" data-do=(act(&Msg::Share(TradeRef { symbol: p.symbol.clone(), order: None }))) { (t.s("share.action", "Share")) }
                            " "
                            button type="button" class=(XS) data-do=(act(&Msg::Close(p.symbol.clone()))) disabled[app.closing.contains_key(&p.symbol)] {
                                (if short { t.s("positions.cover", "Cover") } else { t.s("positions.close", "Close") })
                            }
                        }
                    }
                }
            }
        }
    }
}

fn side_word(side: Side) -> (&'static str, &'static str) {
    let t = use_t("rmexchange");
    match side {
        Side::Buy => ("text-site-success", t.s("ticket.buy", "Buy")),
        Side::Sell => ("text-site-danger", t.s("ticket.sell", "Sell")),
    }
}

fn open_orders(app: &App) -> Html {
    let t = use_t("rmexchange");
    let head = html! {
        tr class="border-b border-site-border" {
            th class=(PANEL_TH) { (t.s("col.symbol", "Symbol")) }
            th class=(PANEL_TH) { (t.s("col.side", "Side")) }
            th class=(PANEL_TH_END) { (t.s("col.price", "Price")) }
            th class=(PANEL_TH_END) { (t.s("col.filled", "Filled / qty")) }
            th class=(PANEL_TH) { (t.s("col.tif", "TIF")) }
            th class=(PANEL_TH) { span class="sr-only" { (t.s("col.actions", "Actions")) } }
        }
    };
    if app.store.orders.is_empty() {
        return if app.store.loaded.orders {
            empty(t.s("orders.empty", "No open orders"))
        } else {
            loading_table(t.s("orders.loading", "Loading open orders…"), &head, &["", "", "", "", "", ""])
        };
    }
    html! {
        table class="w-full" {
            thead { (head) }
            tbody {
                @for o in &app.store.orders {
                    @let qd = qty_decimals(app, &o.symbol);
                    @let (class, side) = side_word(o.side);
                    tr data-key=(o.id.0) class="border-b border-site-border" {
                        td class=(TD) { (o.symbol) }
                        td class={ (TD) " " (class) } { (side) }
                        td class=(TD_END) {
                            @if let Some(price) = o.price.as_deref().filter(|p| !p.is_empty()) { (format_dec(Some(price), 2, false)) }
                            @else { (t.s("ticket.market", "Market")) }
                        }
                        td class=(TD_END) { (format_dec(Some(o.filled_qty.as_deref().unwrap_or("0")), qd, false)) " / " (format_dec(Some(&o.qty), qd, false)) }
                        td class={ (TD) " uppercase" } { (o.tif.word()) }
                        td class=(TD_END) {
                            button type="button" class=(XS) data-do=(act(&Msg::Cancel(o.id.0.clone()))) disabled[app.cancelling.contains(&o.id.0) || app.cancelling_all] { (t.s("orders.cancel", "Cancel")) }
                        }
                    }
                }
            }
        }
    }
}

fn fills(app: &App) -> Html {
    let t = use_t("rmexchange");
    let head = html! {
        tr class="border-b border-site-border" {
            th class=(PANEL_TH) { (t.s("col.time", "Time")) }
            th class=(PANEL_TH) { (t.s("col.symbol", "Symbol")) }
            th class=(PANEL_TH) { (t.s("col.side", "Side")) }
            th class=(PANEL_TH_END) { (t.s("col.price", "Price")) }
            th class=(PANEL_TH_END) { (t.s("col.qty", "Qty")) }
            th class=(PANEL_TH_END) { (t.s("col.fee", "Fee")) }
            th class=(PANEL_TH) { (t.s("col.liquidity", "Liquidity")) }
            th class=(PANEL_TH) { span class="sr-only" { (t.s("col.actions", "Actions")) } }
        }
    };
    if app.store.fills.is_empty() {
        return if app.store.loaded.fills {
            empty(t.s("fills.empty", "No fills yet"))
        } else {
            loading_table(t.s("fills.loading", "Loading fills…"), &head, &["", "", "", "", "", "", "", ""])
        };
    }
    // A sell order closes a round trip: one Share per sell order, on its newest fill.
    let mut seen = std::collections::BTreeSet::new();
    let share: std::collections::BTreeSet<&str> = app
        .store
        .fills
        .iter()
        .filter(|f| f.side == Side::Sell && seen.insert(f.order_id.0.as_str()))
        .map(|f| f.id.0.as_str())
        .collect();
    html! {
        table class="w-full" {
            thead { (head) }
            tbody {
                @for f in app.store.fills.iter().take(50) {
                    @let (class, side) = side_word(f.side);
                    tr data-key=(f.id.0) class="border-b border-site-border" {
                        td class={ (TD) " text-site-text-muted" } { (when::time(f.ts.0)) }
                        td class=(TD) { (f.symbol) }
                        td class={ (TD) " " (class) } { (side) }
                        td class=(TD_END) { (format_dec(Some(&f.px), 2, false)) }
                        td class=(TD_END) { (format_dec(Some(&f.qty), qty_decimals(app, &f.symbol), false)) }
                        td class=(TD_END) { (format_dec(Some(&f.fee), 2, false)) }
                        td class=(TD) { (if f.liquidity == "maker" { t.s("ticket.maker", "maker") } else { t.s("ticket.taker", "taker") }) }
                        td class=(TD_END) {
                            @if share.contains(f.id.0.as_str()) {
                                button type="button" class=(XS_GHOST) data-slot="button" data-variant="ghost" data-size="xs" data-do=(act(&Msg::Share(TradeRef { symbol: f.symbol.clone(), order: Some(f.order_id.0.clone()) }))) { (t.s("share.action", "Share")) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn news(app: &App) -> Html {
    let t = use_t("rmexchange");
    if app.store.news.is_empty() {
        return if app.store.loaded.news {
            empty(t.s("news.empty", "No news yet"))
        } else {
            html! {
                div role="status" aria-busy="true" {
                    span class="sr-only" { (t.s("news.loading", "Loading news…")) }
                    ul aria-hidden="true" {
                        @for _ in 0..3 {
                            li class="flex items-baseline gap-3 border-b border-site-border px-3 py-1.5" {
                                span class="t-meta flex h-[1lh] items-center" { (bar("h-[0.72em] w-14")) }
                                span class="t-body flex h-[1lh] flex-1 items-center" { (bar("h-[0.72em] w-3/4")) }
                            }
                        }
                    }
                }
            }
        };
    }
    html! {
        ul {
            @for n in app.store.news.iter().take(40) {
                li data-key=(n.id.0) class="flex items-baseline gap-3 border-b border-site-border px-3 py-1.5" {
                    span class="t-meta tabular-nums text-site-text-muted" { (when::time(n.ts.0)) }
                    span class="t-body flex-1" { (n.headline) }
                    @for s in &n.symbols {
                        button type="button" class=(XS_GHOST) data-slot="button" data-variant="ghost" data-size="xs" data-do=(act(&Msg::Symbol(s.clone()))) { (s) }
                    }
                }
            }
        }
    }
}

/// A strip of tabs over one panel.
fn tabs(id: &str, label: &str, items: &[(&str, Option<usize>)], on: u8, msg: fn(u8) -> Msg) -> Html {
    html! {
        div role="tablist" aria-label=(label) class="flex gap-[22px] overflow-x-auto border-b border-site-border px-3" {
            @for (i, (name, count)) in items.iter().enumerate() {
                @let i = i as u8;
                button type="button" role="tab" id={ (id) "-tab-" (i) } aria-selected=(if i == on { "true" } else { "false" })
                    aria-controls={ (id) "-panel" } data-do=(act(&msg(i))) class={ (TAB) " " (if i == on { TAB_ON } else { TAB_OFF }) } {
                    (name)
                    @if let Some(n) = count { span class="text-xs tabular-nums" { (n) } }
                }
            }
        }
    }
}

fn bottom_tabs(app: &App) -> Html {
    let t = use_t("rmexchange");
    let open = app.store.orders.len();
    let items = [
        (t.s("bottom.positions", "Positions"), None),
        (t.s("bottom.orders", "Open orders"), (open > 0).then_some(open)),
        (t.s("bottom.fills", "Fills"), None),
        (t.s("bottom.news", "News"), None),
    ];
    html! {
        div class="flex min-h-0 flex-1 flex-col" {
            (tabs("rmx-bottom", t.s("bottom.label", "Account activity"), &items, app.bottom, Msg::Bottom))
            div role="tabpanel" id="rmx-bottom-panel" data-key=(app.bottom) aria-labelledby={ "rmx-bottom-tab-" (app.bottom) } tabindex="0" class="min-h-0 flex-1 overflow-auto" {
                @match app.bottom {
                    0 => (positions(app)),
                    1 => (open_orders(app)),
                    2 => (fills(app)),
                    _ => (news(app)),
                }
            }
        }
    }
}

const TOOLS: [(Tool, &str, &str, &str); 7] = [
    (
        Tool::Select,
        "chart.tool.select",
        "Select",
        r#"<path d="M13.97 15.76a3 3 0 0 1 1.8-1.8l5.71-2.08a1 1 0 0 0-.1-1.8l-17-7a1 1 0 0 0-1.3 1.3l7 17a1 1 0 0 0 1.86-.04z"></path>"#,
    ),
    (
        Tool::Draw(Kind::Trend),
        "chart.tool.trend",
        "Trend line",
        r#"<path d="M16 7h6v6"></path><path d="m22 7-8.5 8.5-5-5L2 17"></path>"#,
    ),
    (Tool::Draw(Kind::Ray), "chart.tool.ray", "Ray", r#"<path d="M13 5h6v6"></path><path d="M19 5 5 19"></path>"#),
    (Tool::Draw(Kind::Hline), "chart.tool.hline", "Horizontal line", r#"<path d="M5 12h14"></path>"#),
    (
        Tool::Draw(Kind::Rect),
        "chart.tool.rect",
        "Rectangle",
        r#"<rect width="18" height="18" x="3" y="3" rx="2"></rect>"#,
    ),
    (
        Tool::Draw(Kind::Fib),
        "chart.tool.fib",
        "Fibonacci retracement",
        r#"<line x1="19" x2="5" y1="5" y2="19"></line><circle cx="6.5" cy="6.5" r="2.5"></circle><circle cx="17.5" cy="17.5" r="2.5"></circle>"#,
    ),
    (
        Tool::Draw(Kind::Text),
        "chart.tool.text",
        "Text note",
        r#"<path d="M12 4v16"></path><path d="M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2"></path><path d="M9 20h6"></path>"#,
    ),
];
const MAGNET: &str = r#"<path d="m12 15 4 4"></path><path d="M2.352 10.648a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.029-6.029a1 1 0 1 1 3 3l-6.029 6.029a1.205 1.205 0 0 0 0 1.704l2.296 2.296a1.205 1.205 0 0 0 1.704 0l6.365-6.367A1 1 0 0 0 8.716 4.282z"></path><path d="m5 8 4 4"></path>"#;
const TRASH: &str = r#"<path d="M10 11v6"></path><path d="M14 11v6"></path><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"></path><path d="M3 6h18"></path><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path>"#;
const ERASER: &str = r#"<path d="M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21"></path><path d="m5.082 11.09 8.828 8.828"></path>"#;
const PEN: &str = r#"<path d="M13 21h8"></path><path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"></path>"#;
const ACTIVITY: &str = r#"<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"></path>"#;

fn rail(app: &App, disabled: bool) -> Html {
    let t = use_t("rmexchange");
    let chart = &app.chart;
    let button = |label: &str, paths: &'static str, pressed: Option<bool>, msg: Msg, off: bool| {
        html! {
            button type="button" aria-label=(label) title=(label) aria-pressed=[pressed.map(|p| if p { "true" } else { "false" })]
                disabled[disabled || off] data-do=(act(&msg))
                class={ "inline-flex size-9 shrink-0 items-center justify-center rounded-site hover:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-45 pointer-coarse:size-11 " (if pressed == Some(true) { "bg-site-bg-subtle text-site-text" } else { "text-site-text-muted" }) } {
                (icon(paths))
            }
        }
    };
    html! {
        div role="toolbar" aria-orientation="vertical" aria-label=(t.s("chart.drawTools", "Drawing tools"))
            class="hidden min-h-0 shrink-0 flex-col items-center gap-0.5 overflow-y-auto border-e border-site-border px-0.5 py-1 [scrollbar-width:thin] sm:flex" {
            @for (tool, key, english, paths) in TOOLS { (button(t.s(key, english), paths, Some(chart.tool == tool), Msg::Tool(tool), false)) }
            div class="my-1 h-px w-6 shrink-0 bg-site-border" {}
            (button(t.s("chart.magnet", "Magnet: snap to open, high, low, close"), MAGNET, Some(chart.magnet), Msg::Magnet, false))
            (button(t.s("chart.deleteDrawing", "Delete the selected drawing (Del)"), TRASH, None, Msg::DeleteDrawing, chart.selected.is_none()))
            (button(t.s("chart.clearDrawings", "Clear all drawings"), ERASER, None, Msg::ClearDrawings, chart.drawings.is_empty()))
        }
    }
}

/// A panel under its button, closed by a press elsewhere or Escape.
fn popover(role: &str, label: &str, class: &str, body: Html) -> Html {
    html! {
        button type="button" class="fixed inset-0 z-30 cursor-default" tabindex="-1" aria-hidden="true" data-do=(act(&Msg::Menu(None))) {}
        div role=(role) aria-label=(label) class={ "surface-overlay anchored-menu absolute start-0 top-full z-40 max-h-[60dvh] overflow-y-auto rounded-site border border-site-border bg-site-surface py-1.5 " (class) } {
            (body)
        }
    }
}

fn draw_menu(app: &App, disabled: bool) -> Html {
    let t = use_t("rmexchange");
    let chart = &app.chart;
    let open = app.menu == Some(Menu::Draw);
    let label = t.s("chart.drawMenu", "Drawing tools");
    let active =
        TOOLS.iter().find(|x| x.0 == chart.tool).map_or(PEN, |x| if chart.tool == Tool::Select { PEN } else { x.3 });
    let item = |name: &str, paths: &'static str, checked: Option<bool>, msg: Msg, danger: bool, off: bool| {
        html! {
            button type="button" role=(if checked.is_some() { "menuitemradio" } else { "menuitem" }) aria-checked=[checked.map(|c| if c { "true" } else { "false" })]
                disabled[off] data-do=(act(&msg))
                class={ "flex min-h-9 w-full items-center gap-2.5 px-3 py-2 text-start text-sm hover:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50 pointer-coarse:min-h-11 " (if danger { "text-site-danger" } else { "text-site-text" }) } {
                (icon(paths))
                span class="min-w-0 flex-1 truncate" { (name) }
                @if checked == Some(true) { (icon(r#"<path d="M20 6 9 17l-5-5"></path>"#)) }
            }
        }
    };
    html! {
        div class="relative sm:hidden" {
            button type="button" aria-haspopup="menu" aria-expanded=(if open { "true" } else { "false" }) aria-label=(label) disabled[disabled]
                data-do=(act(&Msg::Menu((!open).then_some(Menu::Draw))))
                class={ "inline-flex size-9 items-center justify-center rounded-site disabled:opacity-45 pointer-coarse:size-11 " (if chart.tool == Tool::Select { "text-site-text-muted" } else { "bg-site-bg-subtle text-site-text" }) } {
                (icon(active))
            }
            @if open {
                (popover("menu", label, "w-60", html! {
                    @for (tool, key, english, paths) in TOOLS { (item(t.s(key, english), paths, Some(chart.tool == tool), Msg::Tool(tool), false, false)) }
                    div role="separator" class="my-1 h-px bg-site-border" {}
                    (item(t.s("chart.magnetShort", "Magnet (snap to OHLC)"), MAGNET, Some(chart.magnet), Msg::Magnet, false, false))
                    (item(t.s("chart.deleteShort", "Delete selected"), TRASH, None, Msg::DeleteDrawing, true, chart.selected.is_none()))
                    (item(t.s("chart.clearDrawings", "Clear all drawings"), ERASER, None, Msg::ClearDrawings, true, chart.drawings.is_empty()))
                }))
            }
        }
    }
}

fn indicator_name(which: &str) -> &'static str {
    let t = use_t("rmexchange");
    match which {
        "ma" => t.s("chart.ind.ma", "Moving average"),
        "ema" => t.s("chart.ind.ema", "Exponential MA"),
        "vwap" => t.s("chart.ind.vwap", "VWAP"),
        "bb" => t.s("chart.ind.bb", "Bollinger Bands (20, 2)"),
        "volume" => t.s("chart.ind.volume", "Volume"),
        "rsi" => t.s("chart.ind.rsi", "RSI (14)"),
        _ => t.s("chart.ind.macd", "MACD (12, 26, 9)"),
    }
}

fn indicators_menu(app: &App, disabled: bool) -> Html {
    let t = use_t("rmexchange");
    let prefs = &app.chart.prefs;
    let open = app.menu == Some(Menu::Indicators);
    let label = t.s("chart.indicators", "Indicators");
    let count = INDICATORS.iter().filter(|k| prefs.on(k)).count();
    html! {
        div class="relative" {
            button type="button" data-slot="button" data-variant="ghost" data-affordance="none" data-size="xs" aria-haspopup="dialog" aria-expanded=(if open { "true" } else { "false" }) disabled[disabled]
                data-do=(act(&Msg::Menu((!open).then_some(Menu::Indicators))))
                class={ (XS_GHOST) " shrink-0 gap-1 px-2 text-site-text-muted no-underline" } {
                (icon(ACTIVITY))
                (label)
                @if count > 0 { span class="text-site-text" { (count) } }
            }
            @if open {
                (popover("dialog", label, "w-72 max-w-[85vw]", html! {
                    ul class="py-1" {
                        @for k in INDICATORS {
                            li class="flex min-h-9 items-stretch gap-2 px-3 pointer-coarse:min-h-11" {
                                label class="flex flex-1 cursor-pointer items-center gap-2 text-sm text-site-text" {
                                    input type="checkbox" class=(CHECKBOX) checked[prefs.on(k)] data-change=(act(&Msg::Indicator(k.into())));
                                    (indicator_name(k))
                                }
                                @if k == "ma" || k == "ema" {
                                    @let period = if k == "ma" { prefs.ma.period } else { prefs.ema.period };
                                    input type="number" inputmode="numeric" min=(PERIOD_MIN) max=(PERIOD_MAX) value=(period)
                                        aria-label=(t.with("chart.period", "{{name}} period", &[("name", &indicator_name(k))]))
                                        data-change=(act(&Msg::Period(k.into(), "$value".into())))
                                        class="h-8 w-16 self-center rounded-site border border-site-border bg-site-surface px-2 text-sm text-site-text pointer-coarse:h-11";
                                }
                            }
                        }
                    }
                }))
            }
        }
    }
}

fn draw_status(app: &App) -> Html {
    let t = use_t("rmexchange");
    let chart = &app.chart;
    if let Tool::Draw(kind) = chart.tool {
        let two = kind.points() == 2;
        let placed = chart.pending.as_ref().map_or(0, |p| p.points.len());
        let said = if two && placed == 1 {
            t.s("chart.placeSecond", "Now the second point. Esc cancels.")
        } else if two {
            t.s("chart.placeFirst", "Click or tap the first point.")
        } else {
            t.s("chart.placeOne", "Click or tap where it goes.")
        };
        return html! { p data-key="status" class="px-3 pb-1 text-xs text-site-text-muted" aria-live="polite" { (said) } };
    }
    let Some(selected) = chart.selected_drawing() else { return html! {} };
    html! {
        div data-key={ "selected-" (selected.id) } class="flex items-center gap-2 px-3 pb-1" {
            @if selected.kind == Kind::Text {
                input aria-label=(t.s("chart.noteText", "Note text")) placeholder=(t.s("chart.notePlaceholder", "Type a note")) maxlength=(TEXT_MAX)
                    value=(selected.text.as_deref().unwrap_or("")) data-input=(act(&Msg::Note("$value".into())))
                    class={ (INPUT) " h-8 max-w-64 pointer-coarse:h-11" };
            }
            button type="button" class="inline-flex size-9 items-center justify-center rounded-site hover:bg-site-bg-subtle pointer-coarse:size-11" aria-label=(t.s("chart.deleteDrawing", "Delete the selected drawing (Del)")) data-do=(act(&Msg::DeleteDrawing)) { (icon(TRASH)) }
        }
    }
}

fn chart(app: &App) -> Html {
    let t = use_t("rmexchange");
    let interval = app.store.interval;
    let tick = interval == "tick";
    let loaded = if tick { app.store.loaded.trades } else { app.store.loaded.candles };
    let note = match interval {
        "tick" => Some(t.s("chart.historyTick", "Live trades: the last 1,000").into()),
        "1s" => Some(t.s("chart.history1s", "1s history: last 2 hours").into()),
        "5s" => Some(t.s("chart.history5s", "5s history: last 6 hours").into()),
        "15s" => Some(t.s("chart.history15s", "15s history: last 12 hours").into()),
        other => tick_bars::per_bar(other)
            .map(|n| t.with("chart.historyTickBars", "{{n}} trades per bar, from recent trade history", &[("n", &n)])),
    };
    let name = t.with("chart.title", "{{symbol}} chart", &[("symbol", &app.store.symbol)]);
    // What the picture shows, in words.
    let said = match (tick, app.store.candles.last(), app.store.ticks.last()) {
        (false, Some(c), _) => format!("{name}, {interval}: O {} H {} L {} C {}", c.o, c.h, c.l, c.c),
        (true, _, Some(trade)) => format!("{name}, {interval}: {}", trade.px),
        _ => name.to_string(),
    };
    let held = app.chart.tool != Tool::Select || app.chart.selected.is_some();
    html! {
        section aria-label=(name) class="flex min-h-0 min-w-0 flex-1 flex-col" {
            div class="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1 px-3 py-1.5 pointer-coarse:gap-y-4 pointer-coarse:py-3" {
                div role="group" aria-label=(t.s("chart.interval", "Interval")) class="-mx-1 flex max-w-full min-w-0 gap-1 overflow-x-auto px-1 [scrollbar-width:none] pointer-coarse:-my-3.5 pointer-coarse:gap-0 pointer-coarse:py-3.5" {
                    @for iv in INTERVALS {
                        // A 44px slot a chip on touch, so that neighbouring targets do not overlap.
                        span class="flex shrink-0 justify-center pointer-coarse:w-11" {
                            button type="button" data-slot="button" data-variant="ghost" data-affordance="none" data-size="xs" aria-pressed=(if interval == iv { "true" } else { "false" }) data-do=(act(&Msg::Interval(iv.into())))
                                class={ (XS_GHOST) " px-2 no-underline " (if interval == iv { "font-semibold text-site-text" } else { "text-site-text-muted" }) } {
                                (if iv == "tick" { t.s("chart.tick", "Tick") } else if iv == "1d" { "1D" } else { iv })
                            }
                        }
                    }
                }
                div class="flex items-center gap-2" {
                    (draw_menu(app, tick))
                    (indicators_menu(app, tick))
                }
                @if let Some(note) = &note { p class="text-xs text-site-text-muted" { (note) } }
            }
            (draw_status(app))
            div data-key="plot" class="flex min-h-64 min-w-0 flex-1" {
                (rail(app, tick))
                div class="relative flex min-h-64 min-w-0 flex-1" dir="ltr" {
                    canvas data-canvas data-pointer="canvas" data-pointer="canvas" data-key="chart" role="img" aria-label=(said) class={ "absolute inset-0 h-full w-full " (if held { "touch-none" } else { "touch-pan-y" }) } {}
                    @if !loaded {
                        div role="status" aria-busy="true" class="absolute inset-0 z-10 bg-site-bg px-3 pb-3" {
                            span class="sr-only" { (t.s("chart.loading", "Loading the chart…")) }
                            (bar("size-full"))
                        }
                    }
                }
            }
        }
    }
}

fn desktop(app: &App) -> Html {
    html! {
        div data-key="desktop" class="grid min-h-0 flex-1 grid-cols-[220px_minmax(0,1fr)_360px]" {
            aside class="flex min-h-0 flex-col border-e border-site-border" { (watchlist(app)) }
            div class="grid min-h-0 grid-rows-[minmax(0,1fr)_240px]" {
                div class="flex min-h-0 min-w-0 flex-col" { (chart(app)) }
                div class="flex min-h-0 flex-col overflow-hidden border-t border-site-border" { (bottom_tabs(app)) }
            }
            aside class="flex min-h-0 flex-col border-s border-site-border" {
                div class="grid min-h-0 flex-1 grid-cols-2 overflow-hidden" {
                    div class="min-h-0 overflow-hidden border-e border-site-border" { (book(app)) }
                    div class="min-h-0 overflow-hidden" { (tape(app)) }
                }
                div class="min-h-0 overflow-y-auto border-t border-site-border" { (ticket(app)) }
            }
        }
    }
}

fn phone(app: &App) -> Html {
    let t = use_t("rmexchange");
    let shown = if app.sheet { 1 } else { app.phone };
    let items = [
        (t.s("phone.book", "Book"), None),
        (t.s("phone.ticket", "Ticket"), None),
        (t.s("bottom.positions", "Positions"), None),
        (t.s("bottom.news", "News"), None),
    ];
    html! {
        div data-key="phone" class="flex flex-col" {
            div class="flex min-h-80 flex-col" { (chart(app)) }
            div class="grid grid-cols-2 gap-2 border-y border-site-border px-3 py-2" {
                button type="button" data-do=(act(&Msg::Sheet(Some(Side::Buy)))) class={ (button!("border-site-success bg-site-surface text-site-success hover:bg-site-bg-subtle", "h-9 px-4 pointer-coarse:h-11")) } { (t.s("ticket.buy", "Buy")) }
                button type="button" data-do=(act(&Msg::Sheet(Some(Side::Sell)))) class={ (button!("border-site-danger bg-site-surface text-site-danger", "h-9 px-4 pointer-coarse:h-11")) } { (t.s("ticket.sell", "Sell")) }
            }
            (tabs("rmx-phone", t.s("phone.tabs", "Trade panels"), &items, shown, Msg::Phone))
            div role="tabpanel" id="rmx-phone-panel" data-key=(app.phone) aria-labelledby={ "rmx-phone-tab-" (app.phone) } class="pb-[env(safe-area-inset-bottom)]" {
                @match app.phone {
                    0 => {
                        div class="grid grid-cols-2" {
                            div class="border-e border-site-border" { (book(app)) }
                            (tape(app))
                        }
                    }
                    2 => {
                        div class="overflow-x-auto" {
                            (positions(app))
                            h2 class="t-label px-3 pb-1 pt-4 text-site-text-muted" { (t.s("bottom.orders", "Open orders")) }
                            (open_orders(app))
                        }
                    }
                    _ => { (news(app)) }
                }
            }
            @if app.sheet {
                (dialog("sheet", t.s("ticket.title", "Order ticket"), &Msg::SheetClose, "max-w-xl rounded-t-site pb-[env(safe-area-inset-bottom)]", "items-end", html! {
                    div class="flex items-center justify-between px-3 pt-3" {
                        h2 class="t-heading" { (t.s("ticket.title", "Order ticket")) }
                        button type="button" class="flex size-11 items-center justify-center" aria-label=(use_t("rmexchange").s("dialog.close", "Close")) data-do=(act(&Msg::SheetClose)) { (icon(X_ICON)) }
                    }
                    div class="min-h-0 flex-1 overflow-y-auto" { (ticket(app)) }
                }))
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    html! {
        div data-key="header" class="border-b border-site-border px-3" { (header(app)) }
        @if app.wide { (desktop(app)) } @else { (phone(app)) }
    }
}
