//! The views that do not trade: leaderboard, street, account and API (`ui/Views.tsx`, `ui/Margin.tsx`).

use kit::{Html, html, use_t};

use super::{bar, num, switch, tone, trade::margin_banner};
use crate::app::{App, Msg};
use crate::engine::decimal::{format_compact, format_dec, number, number_text};
use crate::engine::fees::{format_rate, tier};
use crate::engine::types::MarginStatus;
use crate::engine::{TABLES, live};
use crate::when;

const TH: &str = "t-meta px-3 py-1 text-start font-normal text-site-text-muted";
const TH_END: &str = "t-meta px-3 py-1 text-end font-normal text-site-text-muted";
const TD: &str = "t-body px-3 py-2 tabular-nums";
const TD_END: &str = "t-body px-3 py-2 tabular-nums text-end";

fn page(title: &str, lede: Option<&str>, lede_pending: bool, body: Html) -> Html {
    html! {
        div data-key=(title) class="mx-auto flex w-full max-w-4xl flex-col gap-4 px-4 py-6" {
            header class="flex flex-col gap-1" {
                h1 class="t-title" { (title) }
                @if let Some(lede) = lede {
                    p class="t-body text-site-text-muted" { (lede) }
                } @else if lede_pending {
                    div class="t-body flex h-[1lh] items-center" aria-hidden="true" { (bar("h-[0.72em] w-[72%]")) }
                }
            }
            (body)
        }
    }
}

fn skeleton_rows(columns: usize, rows: usize) -> Html {
    html! {
        tbody aria-hidden="true" {
            @for _ in 0..rows {
                tr class="border-b border-site-border" {
                    @for _ in 0..columns { td class=(TD) { span class="flex h-[1lh] items-center" { (bar("h-[0.72em] w-full max-w-16")) } } }
                }
            }
        }
    }
}

pub fn leaderboard(app: &App) -> Html {
    let t = use_t("rmexchange");
    let lede = app.season.as_ref().map(|s| {
        t.with(
            "leaderboard.lede",
            "Season {{id}}, {{from}} to {{to}}. Ranked by return; members with at least one trade.",
            &[("id", &s.id.0), ("from", &when::date(s.starts_at.0)), ("to", &when::date(s.ends_at.0))],
        )
    });
    let body = html! {
        div class="overflow-x-auto" {
            table class="w-full" aria-busy=[app.leaders.is_none().then_some("true")] {
                thead { tr class="border-b border-site-border" {
                    th class=(TH) { (t.s("leaderboard.rank", "Rank")) }
                    th class=(TH) { (t.s("leaderboard.member", "Member")) }
                    th class=(TH_END) { (t.s("leaderboard.return", "Return")) }
                    th class=(TH_END) { (t.s("leaderboard.equity", "Equity")) }
                } }
                @if let Some(rows) = &app.leaders {
                    tbody {
                        @for r in rows {
                            // Only the rows near the window are laid out, however many there are.
                            tr data-key=(r.rank) class="border-b border-site-border [content-visibility:auto]" {
                                td class=(TD) { (r.rank) }
                                td class="t-body max-w-[40vw] truncate px-3 py-2" {
                                    (r.name.as_deref().unwrap_or_else(|| t.s("leaderboard.unnamed", "Member")))
                                    @if let Some(handle) = r.handle.as_deref().filter(|h| !h.is_empty()) {
                                        span class="t-meta ms-2 text-site-text-muted" { a href={ "/u/" (handle) } { bdi dir="ltr" { "@" (handle) } } }
                                    }
                                }
                                td class={ (TD_END) " " (tone(Some(&r.return_pct.0))) } { bdi dir="ltr" { (format_dec(Some(&r.return_pct.0), 2, true)) "%" } }
                                td class=(TD_END) { (format_dec(Some(&r.equity), 2, false)) }
                            }
                        }
                    }
                } @else {
                    (skeleton_rows(4, 10))
                }
            }
        }
    };
    page(t.s("leaderboard.title", "Leaderboard"), lede.as_deref(), app.season.is_none(), body)
}

pub fn street(app: &App) -> Html {
    let t = use_t("rmexchange");
    let as_of = app.firms.as_ref().and_then(|f| f.first()).map(|f| f.as_of.0).filter(|at| *at != 0.0);
    let body = html! {
        @if let Some(at) = as_of { p class="t-meta text-site-text-muted" { (t.with("street.asOf", "As of {{time}}", &[("time", &when::time(at))])) } }
        div class="overflow-x-auto" tabindex="0" role="region" aria-label=(t.s("street.title", "The Street")) {
            table class="w-full min-w-[640px]" aria-busy=[app.firms.is_none().then_some("true")] {
                thead { tr class="border-b border-site-border" {
                    th class=(TH) { (t.s("street.firm", "Firm")) }
                    @for (key, english) in [("street.quotes", "Quotes"), ("street.equity", "Equity"), ("street.pnlDay", "P&L today"), ("street.pnlSeason", "P&L season"), ("street.volume", "Volume (season)"), ("street.share", "Share (season)"), ("street.spread", "Avg spread (season)")] {
                        th class=(TH_END) { (t.s(key, english)) }
                    }
                } }
                @if let Some(firms) = &app.firms {
                    tbody {
                        @for f in firms {
                            tr data-key=(f.id) class="border-b border-site-border" {
                                td class=(TD) { (f.name) }
                                td class=(TD_END) title=(f.instruments.join(", ")) { (f.instruments.len()) }
                                td class=(TD_END) { (format_compact(Some(&f.equity))) }
                                td class={ (TD_END) " " (tone(Some(&f.pnl_day))) } { (num(&format_dec(Some(&f.pnl_day), 0, true))) }
                                td class={ (TD_END) " " (tone(Some(&f.pnl_season))) } { (num(&format_dec(Some(&f.pnl_season), 0, true))) }
                                td class=(TD_END) { (format_compact(Some(&f.volume))) }
                                td class=(TD_END) { (f.market_share_pct.0) "%" }
                                td class=(TD_END) { (t.with("street.bps", "{{n}} bp", &[("n", &f.avg_spread_bp.0)])) }
                            }
                        }
                    }
                } @else {
                    (skeleton_rows(8, 5))
                }
            }
        }
    };
    let lede = t.s(
        "street.lede",
        "The five market-making firms that keep the books full. They trade with real balances and pay fees like everyone else. Stats are 15 minutes delayed during the session; positions are never published.",
    );
    page(t.s("street.title", "The Street"), Some(lede), false, body)
}

fn section(title: &str, body: Html) -> Html {
    html! { section class="rule-section" aria-label=(title) { h2 class="t-heading text-site-text" { (title) } (body) } }
}

fn definition(label: &str, value: Html) -> Html {
    html! { div { dt class="t-label" { (label) } dd class="t-body text-site-text" { (value) } } }
}

fn margin_section(app: &App) -> Html {
    let t = use_t("rmexchange");
    let Some(account) = app.store.account.as_ref().filter(|a| a.margin_used.is_some()) else { return html! {} };
    let tickers = &app.store.tickers;
    let short_value = live::live_short_value(account, tickers);
    let maintenance = live::live_maintenance(account, tickers);
    let status = live::margin_status(account, tickers).unwrap_or(MarginStatus::None);
    let (word, label) = match status {
        MarginStatus::None => ("none", t.s("margin.statusNone", "No shorts")),
        MarginStatus::Ok => ("ok", t.s("margin.statusOk", "OK")),
        MarginStatus::Warning => ("warning", t.s("margin.statusWarning", "Close to a buy-in")),
        MarginStatus::BuyIn => ("buy_in", t.s("margin.statusBuyIn", "Being bought in")),
    };
    let rate =
        account.borrow_rate_pct.as_deref().filter(|r| !r.is_empty()).map_or("0.02".into(), |r| number_text(number(r)));
    let body = html! {
        dl class="rule-defs" {
            (definition(t.s("margin.used", "Locked for shorts"), num(&format_dec(account.margin_used.as_deref(), 2, false))))
            (definition(t.s("margin.available", "Free cash"), num(&format_dec(account.available.as_deref(), 2, false))))
            (definition(t.s("margin.shortValue", "Shorts’ market value"), num(&format_dec(short_value.as_deref(), 2, false))))
            (definition(t.s("margin.maintenance", "Maintenance (equity needed)"), num(&format_dec(maintenance.as_deref(), 2, false))))
            (definition(t.s("margin.status", "Status"), html! {
                span data-rmx-margin-status=(word) class=[matches!(status, MarginStatus::Warning | MarginStatus::BuyIn).then_some("text-site-danger")] { (label) }
            }))
            (definition(t.s("margin.borrowFees", "Borrow fees this season"), num(&format_dec(account.borrow_fees.as_deref(), 2, false))))
        }
        p class="t-meta text-site-text-muted" {
            (t.with("margin.rules", "A sell beyond what you hold opens a short. It needs 150% of its value: the proceeds plus 50% from free cash, locked until you cover. If your equity falls below 30% of your shorts’ value, the exchange cancels your open orders and buys the shorts back at market. Shorts pay {{rate}}% of their value a day.", &[("rate", &rate)]))
        }
    };
    section(t.s("margin.title", "Margin"), body)
}

pub fn account(app: &App) -> Html {
    let t = use_t("rmexchange");
    let account = app.store.account.as_ref();
    let equity = account.map(|a| live::live_equity(a, &app.store.tickers));
    let fee_tier = account.map_or(0, |a| a.fee_tier);
    let volume = account.map_or(0.0, |a| number(&a.volume_30d));
    let next = account.and_then(|a| a.next_tier_at.as_deref()).filter(|n| !n.is_empty()).map(number);
    let floor = tier(fee_tier).min_volume as f64;
    let progress = next.filter(|n| *n != 0.0).map_or(1.0, |n| ((volume - floor) / (n - floor)).min(1.0));
    let percent = (progress * 100.0 + 0.5).floor() as i64;
    let money = |value: Option<&str>| html! { (format_dec(value, 2, false)) };
    let body = html! {
        (margin_banner(app))
        (section(t.s("account.balance", "Balance"), html! {
            dl class="rule-defs" {
                (definition(t.s("account.equity", "Equity"), html! { (format_dec(equity.as_deref(), 2, false)) " RMHUSD" }))
                (definition(t.s("account.cash", "Cash"), money(account.map(|a| a.cash.as_str()))))
                (definition(t.s("account.reserved", "Reserved for open orders"), money(account.map(|a| a.reserved.as_str()))))
                @if let Some(realized) = account.and_then(|a| a.realized_pnl.as_deref()) {
                    (definition(t.s("account.realized", "Realized P&L this season"), html! {
                        bdi dir="ltr" class=(tone(Some(realized))) { (format_dec(Some(realized), 2, true)) }
                    }))
                }
            }
        }))
        (margin_section(app))
        (section(t.s("account.fees", "Fee tier"), html! {
            p class="t-body" {
                (t.with("account.tierNow", "Tier {{tier}}. 30-day volume {{vol}} RMHUSD.", &[("tier", &fee_tier), ("vol", &format_dec(account.map(|a| a.volume_30d.as_str()), 2, false))]))
                " "
                @if next.is_some() {
                    (t.with("account.tierNext", "Tier {{tier}} at {{at}}.", &[("tier", &(fee_tier + 1)), ("at", &format_dec(account.and_then(|a| a.next_tier_at.as_deref()), 0, false))]))
                } @else {
                    (t.s("account.tierTop", "You are on the top tier."))
                }
            }
            div role="progressbar" aria-label=(t.s("account.tierProgress", "Progress to the next tier")) aria-valuemin="0" aria-valuemax="100" aria-valuenow=(percent) class="h-1.5 w-full rounded-full bg-site-bg-subtle" {
                div class="h-full rounded-full bg-site-text" style={ "width:" (kit::js::short(progress.max(0.0) * 100.0)) "%" } {}
            }
            div class="mt-2 overflow-x-auto" tabindex="0" role="region" aria-label=(t.s("account.fees", "Fee tier")) {
                table class="w-full min-w-[520px]" {
                    thead { tr class="border-b border-site-border" {
                        th class=(TH) { (t.s("account.tier", "Tier")) }
                        th class=(TH) { (t.s("account.volume", "30-day volume")) }
                        th class=(TH_END) { (t.s("account.stockRates", "Stocks maker / taker, per share")) }
                        th class=(TH_END) { (t.s("account.cryptoRates", "Crypto maker / taker")) }
                    } }
                    tbody {
                        @for row in TABLES.fee_tiers.iter() {
                            @let mine = account.is_some() && row.tier == fee_tier;
                            tr aria-current=[mine.then_some("true")] class={ "border-b border-site-border " (if mine { "font-semibold" } else { "" }) } {
                                td class=(TD) { (row.tier) }
                                td class=(TD) {
                                    @if row.min_volume != 0 { "≥ " (format_dec(Some(&row.min_volume.to_string()), 0, false)) }
                                    @else { "< " (format_dec(Some("1000000"), 0, false)) }
                                }
                                td class=(TD_END) { (format_rate(true, row.stock.maker)) " / " (format_rate(true, row.stock.taker)) }
                                td class=(TD_END) { (format_rate(false, row.crypto.maker)) " / " (format_rate(false, row.crypto.taker)) }
                            }
                        }
                    }
                }
            }
        }))
        (section(t.s("account.season", "Season and resets"), html! {
            p class="t-body" {
                @if let Some(a) = account {
                    (t.with("account.seasonDates", "Season {{id}} runs {{from}} to {{to}}.", &[("id", &a.season.id.0), ("from", &when::date(a.season.starts_at.0)), ("to", &when::date(a.season.ends_at.0))]))
                }
                " "
                (t.s("account.resetRules", "Every member starts a season with 100,000.00 RMHUSD. At season end the top 10 by return earn badges, then every account resets to 100,000.00 and the markets are redrawn. Your fee tier carries over. RMHUSD is play money: it cannot be bought, sold or turned into RMH Coins."))
            }
        }))
        (section(t.s("account.settings", "Settings"), html! {
            label class="flex items-center justify-between gap-4 pe-2 pointer-coarse:min-h-11" {
                span class="t-body" { (t.s("account.escConfirm", "Ask before Esc cancels all open orders in a symbol")) }
                (switch(app.esc_confirm, &Msg::EscConfirm, t.s("account.escConfirm", "Ask before Esc cancels all open orders in a symbol")))
            }
        }))
    };
    page(t.s("account.title", "Account"), None, false, body)
}

const WS_SNIPPET: &str = "const ws = new WebSocket('wss://rmhstudios.com/exchange-ws/v1/stream');
ws.onopen = () => ws.send(JSON.stringify({
  op: 'subscribe',
  channels: ['ticker:PEAR', 'book:PEAR', 'trades:PEAR'],
}));
// {ch, type: 'snapshot' | 'update', seq, data}
// book:<SYM> deltas carry seq; a gap means resubscribe.
ws.onmessage = (e) => console.log(JSON.parse(e.data));";

pub fn api() -> Html {
    let t = use_t("rmexchange");
    let body = html! {
        (section(t.s("api.scopes", "Scopes"), html! {
            dl class="rule-defs" {
                (definition("read:market", html! { (t.s("api.scopeMarket", "Markets, tickers, books, trades, candles, news. Also open without a key at a lower rate limit.")) }))
                (definition("read:account", html! { (t.s("api.scopeAccount", "Your balance, positions, orders and fills.")) }))
                (definition("trade:orders", html! { (t.s("api.scopeTrade", "Place and cancel orders. 10 orders a second, bursts of 20.")) }))
            }
            p class="t-body flex flex-wrap gap-x-4" {
                a class="inline-flex items-center underline pointer-coarse:min-h-11" href="/developer" { (t.s("api.keys", "Manage developer keys")) }
                a class="inline-flex items-center underline pointer-coarse:min-h-11" href="/api/v1/openapi.json" { (t.s("api.openapi", "OpenAPI spec")) }
            }
        }))
        (section(t.s("api.ws", "WebSocket quick start"), html! {
            p class="t-body text-site-text-muted" {
                (t.s("api.wsPrivate", "Public channels need no token. For orders, fills and account, get a 5-minute token from POST /api/v1/exchange/stream-token and send {\"op\":\"auth\",\"token\":...} first."))
            }
            pre dir="ltr" tabindex="0" class="t-meta overflow-x-auto rounded-site bg-site-bg-subtle p-3 font-mono text-site-text" { code { (WS_SNIPPET) } }
        }))
    };
    let lede = t.s(
        "api.lede",
        "Trade the same markets from code with your developer API key: REST under /api/v1/exchange and a WebSocket stream.",
    );
    page(t.s("api.title", "API"), Some(lede), false, body)
}
