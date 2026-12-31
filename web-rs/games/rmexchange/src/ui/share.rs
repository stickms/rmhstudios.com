//! Share a trade to the feed (`ui/ShareTradeDialog.tsx`, `components/feed/TradeShareCard.tsx`). The server prices the
//! card from the member's own fills; here it is only shown.

use kit::{Html, act, html, use_t};

use super::{DEFAULT, PRIMARY, X_ICON, icon, switch};
use crate::app::{App, CAPTION_MAX, Msg, Phase};
use crate::engine::decimal::{fixed, number};
use crate::engine::share::{Card, bp_to_pct, grouped, hold_label, spark};
use crate::when;

const LINK_ICON: &str = r#"<path d="m11 6 1.5-1.5a5 5 0 0 1 8.415 3.51A5 5 0 0 1 19.5 11.5L18 13"></path><path d="m13 18-1.5 1.5a5 5 0 0 1-8.415-3.51A5 5 0 0 1 4.5 12.5L6 11"></path><path d="m9 15 6-6"></path>"#;

fn origin() -> String {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::window().location().origin().unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    "https://rmhstudios.com".into()
}

fn link(card: &Card) -> Msg {
    Msg::CopyLink([&origin(), "/rmexchange/trade/", &card.id].concat())
}

fn card_view(card: &Card, amount_hidden: bool) -> Html {
    let t = use_t("rmexchange");
    let tone = if card.pnl_bp >= 0 { "text-site-success" } else { "text-site-danger" };
    let open = card.status == "open";
    let (entry, exit) = (number(&card.entry_px) * 100.0, number(&card.exit_px) * 100.0);
    let g = spark(&card.chart.points, (card.entry_at.0, entry), (card.exit_at.0, exit), 320.0, 88.0, 6.0);
    let path: String = g
        .line
        .iter()
        .enumerate()
        .map(|(i, (x, y))| [if i == 0 { "M" } else { " L" }, &fixed(*x, 1), " ", &fixed(*y, 1)].concat())
        .collect();
    let handle = card.author.handle.as_deref().filter(|h| !h.is_empty());
    let who = match card.author.name.as_deref().filter(|n| !n.is_empty()) {
        Some(name) => name.to_owned(),
        None => handle.map(|h| ["@", h].concat()).unwrap_or_default(),
    };
    let amount = card
        .pnl
        .as_ref()
        .filter(|_| !amount_hidden)
        .map(|pnl| [if card.pnl_bp >= 0 { "+" } else { "" }, &grouped(pnl), " RMHUSD"].concat());
    let qty = card.qty.as_ref().filter(|_| !amount_hidden);
    html! {
        figure class="m-0 shrink-0 overflow-hidden rounded-site border border-site-border bg-site-bg" {
            a href={ "/rmexchange?symbol=" (card.symbol) } class="block px-3 pt-3 no-underline focus-visible:outline-2 focus-visible:outline-site-text"
                aria-label=(t.with("share.open", "Open {{symbol}} on RMexcHange", &[("symbol", &card.symbol)])) {
                div class="flex items-baseline justify-between gap-3" {
                    p class="min-w-0 truncate" { span class="t-heading text-site-text" { (card.symbol) } " " span class="t-body text-site-text-muted" { (card.name) } }
                    span class="t-meta shrink-0 text-site-text-muted" {
                        (t.s("share.long", "Long")) " · " (if open { t.s("share.status-open", "Open") } else { t.s("share.status-closed", "Closed") })
                    }
                }
                p class={ "mt-1 flex flex-wrap items-baseline gap-x-3 " (tone) } {
                    bdi dir="ltr" class="t-title tabular-nums" { (bp_to_pct(card.pnl_bp)) "%" }
                    @if let Some(amount) = &amount { bdi dir="ltr" class="t-body tabular-nums" { (amount) } }
                }
                svg viewBox="0 0 320 88" preserveAspectRatio="none" class="mt-2 block h-[88px] w-full" role="img"
                    aria-label=(t.with("share.chart", "{{symbol}} price from {{from}} to {{to}}", &[("symbol", &card.symbol), ("from", &card.entry_px), ("to", &card.exit_px)])) {
                    @if !path.is_empty() {
                        path d=(path) fill="none" stroke="currentColor" stroke-width="1.5" vector-effect="non-scaling-stroke" class="text-site-text-muted" {}
                    }
                    line x1=(fixed(g.entry.0, 1)) x2=(fixed(g.exit.0, 1)) y1=(fixed(g.entry.1, 1)) y2=(fixed(g.exit.1, 1)) stroke="currentColor" stroke-dasharray="3 3" vector-effect="non-scaling-stroke" class=(tone) {}
                    circle cx=(fixed(g.entry.0, 1)) cy=(fixed(g.entry.1, 1)) r="4" class="fill-site-text" {}
                    circle cx=(fixed(g.exit.0, 1)) cy=(fixed(g.exit.1, 1)) r="4" fill="currentColor" class=(tone) {}
                }
                dl class="mt-2 grid grid-cols-3 gap-2 border-t border-site-border py-2" {
                    div class="min-w-0" {
                        dt class="t-meta text-site-text-muted" { (t.s("share.bought", "Bought")) }
                        dd class="t-body tabular-nums text-site-text" { (grouped(&card.entry_px)) }
                        dd class="t-meta truncate text-site-text-muted" { (when::minute(card.entry_at.0)) }
                    }
                    div class="min-w-0" {
                        dt class="t-meta text-site-text-muted" { (if open { t.s("share.now", "Now") } else { t.s("share.sold", "Sold") }) }
                        dd class="t-body tabular-nums text-site-text" { (grouped(&card.exit_px)) }
                        dd class="t-meta truncate text-site-text-muted" { (when::minute(card.exit_at.0)) }
                    }
                    div class="min-w-0" {
                        dt class="t-meta text-site-text-muted" { (t.s("share.held", "Held")) }
                        dd class="t-body tabular-nums text-site-text" { (hold_label(card.exit_at.0 - card.entry_at.0)) }
                        @if let Some(qty) = qty { dd class="t-meta truncate text-site-text-muted" { (t.with("share.qty", "Qty {{qty}}", &[("qty", qty)])) } }
                    }
                }
            }
            div class="flex items-center gap-2 border-t border-site-border px-3 py-2" {
                @if let Some(image) = card.author.image.as_deref().filter(|i| !i.is_empty()) {
                    img src=(image) alt="" width="20" height="20" class="size-5 rounded-full object-cover";
                } @else {
                    span aria-hidden="true" class="t-meta flex size-5 items-center justify-center rounded-full bg-site-bg-subtle" { (who.trim_start_matches('@').chars().next().unwrap_or('?').to_uppercase().to_string()) }
                }
                p class="t-meta min-w-0 flex-1 text-site-text-muted" {
                    span class="block truncate" {
                        @if let Some(handle) = handle { bdi dir="ltr" { "@" (handle) } } @else { (who) }
                        " · " (t.with("share.brand", "RMexcHange season {{season}}", &[("season", &card.season)]))
                    }
                    // Never cut: it is what keeps the card honest.
                    span class="block" { (t.s("share.play-money", "Simulated, play money")) }
                }
                @if !card.id.is_empty() {
                    button type="button" class="flex size-11 shrink-0 items-center justify-center" aria-label=(t.s("share.copy-link", "Copy link")) data-do=(act(&link(card))) { (icon(LINK_ICON)) }
                }
            }
        }
    }
}

fn failed(status: u16) -> &'static str {
    let t = use_t("rmexchange");
    match status {
        429 => t.s("share.err-cap", "You have shared a lot of trades this hour. Try again later."),
        503 => t.s("share.err-offline", "The exchange is unavailable. Try again shortly."),
        401 => t.s("share.err-signin", "Sign in to share a trade."),
        _ => t.s("share.err-trade", "That trade cannot be shared."),
    }
}

pub fn dialog_body(app: &App) -> Option<(Html, String)> {
    let t = use_t("rmexchange");
    let share = app.share.as_ref()?;
    let title = t.s("share.title", "Share to the feed");
    let card = match &share.phase {
        Phase::Ready(card) | Phase::Posting(card) | Phase::Posted(card, _) => Some(card),
        _ => None,
    };
    let posted = matches!(share.phase, Phase::Posted(..));
    let held = app.posting.contains(&share.target);
    let body = html! {
        div class="flex items-start justify-between gap-3" {
            div class="flex flex-col gap-2" {
                h2 class="t-heading" { (title) }
                p class="text-sm text-site-text-muted" { (t.s("share.description", "The card is a snapshot of this trade now. It does not change after you post it.")) }
            }
            button type="button" class="flex size-11 shrink-0 items-center justify-center" aria-label=(use_t("rmexchange").s("dialog.close", "Close")) data-do=(act(&Msg::ShareClose)) { (icon(X_ICON)) }
        }
        @if matches!(share.phase, Phase::Loading) {
            p class="t-body text-site-text-muted" { (t.s("share.loading", "Pricing your trade…")) }
        }
        @if let Phase::Error(status) = &share.phase {
            p role="alert" class="t-body text-site-danger" { (failed(*status)) }
        }
        @if let Some(card) = card { (card_view(card, !share.show_amount && !posted)) }
        @if matches!(share.phase, Phase::Ready(_) | Phase::Posting(_)) {
            div class="flex flex-col gap-3" {
                textarea dir="auto" rows="2" maxlength=(CAPTION_MAX) data-input=(act(&Msg::Caption("$value".into())))
                    placeholder=(t.s("share.caption", "Add a caption")) aria-label=(t.s("share.caption", "Add a caption"))
                    class="flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text placeholder:text-site-text-muted" {}
                label class="t-body flex items-center justify-between gap-3 pointer-coarse:min-h-11" {
                    (t.s("share.show-amount", "Show the RMHUSD amount"))
                    (switch(share.show_amount, &Msg::ShowAmount, t.s("share.show-amount", "Show the RMHUSD amount")))
                }
            }
        }
        @if let Phase::Posted(_, url) = &share.phase {
            p class="t-body text-site-text" { (t.s("share.posted", "Posted to the feed.")) " " a href=(url) class="underline" { (t.s("share.view-post", "View the post")) } }
        }
        div class="flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end" {
            @if let Phase::Posted(card, _) = &share.phase {
                button type="button" class=(DEFAULT) data-do=(act(&link(card))) { (icon(LINK_ICON)) (t.s("share.copy-link", "Copy link")) }
                button type="button" class=(PRIMARY) data-do=(act(&Msg::ShareClose)) { (t.s("share.done", "Done")) }
            } @else {
                button type="button" class=(DEFAULT) data-do=(act(&Msg::ShareClose)) { (t.s("share.cancel", "Cancel")) }
                button type="button" class=(PRIMARY) data-do=(act(&Msg::Post)) disabled[!matches!(share.phase, Phase::Ready(_)) || held] {
                    (if held { t.s("share.posting", "Posting…") } else { t.s("share.post", "Post") })
                }
            }
        }
    };
    Some((body, title.to_owned()))
}

pub fn dialog(app: &App) -> Html {
    let Some((body, title)) = dialog_body(app) else { return html! {} };
    super::dialog("share", &title, &Msg::ShareClose, "max-w-md rounded-site p-4", "items-center p-4", body)
}
