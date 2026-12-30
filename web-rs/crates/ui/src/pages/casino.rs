//! /predictions?tab=games (`PlayTab.tsx`, `SignedOutLobby.tsx`): the head of the page, the choice of game and where it
//! is played. The tables themselves are drawn in the browser (`browser/casino`, `calc/casino`): they are a socket's.

use leptos::prelude::*;

use super::predictions::{Balance, balance, viewer};
use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::i18n::use_t;
use crate::layout::{Waiting, early};
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};

const GAMES: [(&str, &str); 5] = [
    ("plinko", "Plinko"),
    ("blackjack", "Blackjack"),
    ("holdem", "Hold'em"),
    ("baccarat", "Baccarat"),
    ("roulette", "Roulette"),
];

const TAB: &str = "relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-['']";
const CHOICE: &str = "flex min-h-11 flex-1 items-center justify-center gap-1.5 px-4 py-2.5 text-sm font-medium whitespace-nowrap transition-colors";

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let viewer = viewer();
    // A member who shut themselves out of money games gets React's page, with its notice.
    if viewer.risk_hidden {
        return None;
    }
    let signed_in = viewer.user.is_some();
    // The member's answers come after the page's own.
    let coins = if signed_in && !early() {
        Some(answers.found::<Balance>(super::predictions::asks(address).len())?.coins)
    } else {
        None
    };
    let game = address.query("game").and_then(|g| GAMES.iter().position(|(id, _)| *id == g)).unwrap_or(0);

    let c = use_t("c-rmhcoins");
    let title = use_t("site").s("predictions-title", "Predictions");
    let sections = [
        (c.s("tab-markets", "Markets"), "/predictions"),
        (c.s("tab-games", "Games"), "/predictions?tab=games"),
        (use_t("f-forecasting").s("tab", "Forecasting"), "/predictions?tab=forecasting"),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, (label, to))| Tab { label: label.to_owned(), to: to.to_owned(), current: n == 1 })
    .collect::<Vec<_>>();

    let choices = GAMES
        .iter()
        .enumerate()
        .map(|(n, &(id, name))| {
            let on = n == game;
            let ink = if on { "text-site-text" } else { "text-site-text-muted" };
            let line = if on { "after:opacity-100" } else { "after:opacity-0" };
            view! {
                <div data-tab-active=on.to_string() class=format!("{TAB} {line}")>
                    <button
                        type="button"
                        role="tab"
                        id=format!("rmhcoins-play-tab-{id}")
                        data-game=id
                        aria-selected=on.to_string()
                        aria-controls=format!("rmhcoins-play-panel-{id}")
                        tabindex=if on { "0" } else { "-1" }
                        class=format!("{CHOICE} {ink}")
                    >
                        <span class="liquid-tabs__label relative z-1">{name}</span>
                    </button>
                </div>
            }
        })
        .collect_view();
    let id = GAMES[game].0;

    drawn(view! {
        <div data-slot="site-main-column" class="dep-page w-full min-w-0 pb-dock">
            <style inner_html=include_str!("../../sheets/casino.css")></style>
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="dep-head">
                <h1 class="dep-title" style=crate::layout::poster(title)>{title}</h1>
                {balance(signed_in, coins)}
            </header>
            <PageTabs label=c.s("tabs-aria", "Predictions sections") tabs=sections />
            <div class="cas" data-casino=id data-visitor=(!signed_in).then_some("")>
                <div
                    role="tablist"
                    aria-label=c.s("play-games-aria", "Casino games")
                    data-slot="liquid-tabs"
                    data-tab-size="default"
                    data-tab-fit="content"
                    data-tab-appearance="rule"
                    class="cas-games relative w-full min-w-0"
                    style=format!("--tab-i:{game};--tab-n:{}", GAMES.len())
                >
                    {choices}
                </div>
                <div
                    role="tabpanel"
                    id=format!("rmhcoins-play-panel-{id}")
                    aria-labelledby=format!("rmhcoins-play-tab-{id}")
                >
                    {if signed_in {
                        view! { <div data-table><Waiting height="28rem" /></div> }.into_any()
                    } else {
                        visitor(game == 0).into_any()
                    }}
                </div>
            </div>
        </div>
    })
}

/// The ask to sign in, and the place of the open tables (none for Plinko, which is played alone).
fn visitor(solo: bool) -> impl IntoView {
    let c = use_t("c-rmhcoins");
    view! {
        <div class="flex flex-col gap-4 py-4 sm:py-6">
            <div class="py-5 flex items-start gap-3">
                <span class="mt-0.5 h-5 w-5 shrink-0 text-site-accent">
                    {crate::icons::icon(crate::icons::Icon::LogIn, "h-5 w-5")}
                </span>
                <div class="min-w-0">
                    <h3 class="text-sm font-semibold text-site-text">
                        {c.s("signed-out-lobby-title", "Sign in to take a seat")}
                    </h3>
                    <p class="mt-1 text-sm text-site-text-muted" data-for="lobby" hidden=solo>
                        {c.s(
                            "signed-out-lobby-body",
                            "You can watch the lobby from here. Joining a table or opening one of your own needs an account — tables are played with RMH Coins, which are free to claim.",
                        )}
                    </p>
                    <p class="mt-1 text-sm text-site-text-muted" data-for="solo" hidden=!solo>
                        {c.s(
                            "signed-out-solo-body",
                            "This one is played with RMH Coins, which are free to claim once you have an account.",
                        )}
                    </p>
                    <a
                        data-slot="button"
                        data-variant="default"
                        class=format!("{} mt-3", Variant::Default.class(Size::Sm))
                        href="/login?callbackURL=%2Fpredictions%3Ftab%3Dgames"
                    >
                        {c.s("signed-out-lobby-cta", "Sign in")}
                    </a>
                </div>
            </div>
            <div class="max-w-125 mx-auto w-full" data-rooms hidden=solo>
                <h4 class="mb-2 text-sm font-semibold text-site-text">{c.s("open-tables", "Open tables")}</h4>
                <template inner_html=r#"<div class="flex items-center justify-center py-8"><span class="inline-block shrink-0 animate-spin motion-reduce:animate-none rounded-full border-2 border-current border-t-transparent opacity-80 text-site-accent" style="width:20px;height:20px" role="status" aria-label="Loading…"></span></div>"#></template>
                <div data-list></div>
            </div>
        </div>
    }
}
