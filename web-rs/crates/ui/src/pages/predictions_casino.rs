//! /predictions?tab=games (`components/rmhcoins/PlayTab.tsx`): the coin games, one to an address (`&game=`). Here the
//! strip of games, the plinko board, a table's still face and what a visitor sees; `browser/casino/` plays them.

use leptos::prelude::*;
use serde_json::Value;

use super::Answers;
use crate::address::Address;
use crate::calc::casino::{GAMES, open_tables, plinko};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};

/// The game an address names: a table invite names its own (`TableInvite.tsx`).
fn game(address: &Address) -> &'static str {
    GAMES.iter().map(|g| g.0).find(|&g| address.query("game") == Some(g)).unwrap_or("plinko")
}

/// A visitor's view of a table has its open rooms; plinko has none.
pub(super) fn asks(address: &Address) -> Vec<String> {
    if game(address) == "plinko" { Vec::new() } else { vec!["/api/casino/rooms".to_owned()] }
}

pub(super) fn strip(address: &Address) -> impl IntoView + use<> {
    let current = game(address);
    let tabs = GAMES
        .map(|(id, label)| Tab {
            label: label.to_owned(),
            to: ["/predictions?tab=games&game=", id].concat(),
            current: id == current,
        })
        .into();
    view! { <PageTabs label=use_t("c-rmhcoins").s("play-games-aria", "Casino games") tabs=tabs /> }
}

fn button(variant: Variant, extra: &str, label: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="{}" data-size="default" class="{}" {extra}><span data-slot="button-label" class="contents">{label}</span></button>"#,
        variant.name(),
        variant.class(Size::Default),
    )
}

/// The board, its pegs and the five bins under it. The ball is the browser's.
fn board() -> String {
    let t = use_t("c-rmhcoins");
    let mut pegs = String::new();
    for (x, y) in plinko::pegs() {
        pegs += &format!(
            r#"<circle class="cs-glow" cx="{x}" cy="{y:.1}" r="12"/><circle class="cs-peg" cx="{x}" cy="{y:.1}" r="4"/>"#
        );
    }
    let bins: String = (0..plinko::BINS)
        .map(|n| {
            format!(
                r#"<button type="button" class="cs-bin" data-cs="bin" data-bin="{n}" aria-pressed="false" aria-label="{} {}">{}</button>"#,
                esc(t.s("select-a-bin", "Select a bin:")),
                n + 1,
                n + 1
            )
        })
        .collect();
    let amounts: String = ["1", "5", "10"]
        .iter()
        .map(|a| button(Variant::Default, &format!(r#"data-cs="quick" data-amount="{a}""#), a))
        .collect();
    let all = button(Variant::Default, r#"data-cs="quick" data-amount="all""#, &esc(t.s("bet-all", "All")));
    let drop = button(Variant::Primary, r#"data-cs="drop" disabled"#, &esc(t.s("drop-ball", "Drop Ball")));
    format!(
        r#"<div class="cs cs-plinko" data-casino="plinko" data-no-keep><div class="cs-stage"><div class="cs-field" dir="ltr"><svg viewBox="0 0 390 380" aria-hidden="true">{pegs}</svg><i class="cs-ball" hidden></i></div><div class="cs-bins" role="group" aria-label="{}" dir="ltr">{bins}</div><p class="cs-result" role="status"></p></div><div class="cs-side"><label class="cs-label" for="cs-bet">{}</label><input id="cs-bet" class="dep-input" type="number" inputmode="numeric" min="1" value="1" aria-label="{}"><div class="cs-four">{amounts}{all}</div>{drop}<p class="cs-dim cs-broke" hidden>{} <b>{}</b> {}</p></div></div>"#,
        esc(t.s("select-a-bin", "Select a bin:")),
        esc(t.s("bet-amount", "Bet amount:")),
        esc(t.s("field-bet-amount", "Bet amount")),
        esc(t.s("out-of-coins", "You're out of coins! Visit the")),
        esc(t.s("shop-tab", "Shop")),
        esc(t.s("out-of-coins-suffix", "tab to get more.")),
    )
}

fn visitor(game: &str, answers: &Answers) -> String {
    let t = use_t("c-rmhcoins");
    let lobby = game != "plinko";
    let body = if lobby {
        t.s(
            "signed-out-lobby-body",
            "You can watch the lobby from here. Joining a table or opening one of your own needs an account — tables are played with RMH Coins, which are free to claim.",
        )
    } else {
        t.s(
            "signed-out-solo-body",
            "This one is played with RMH Coins, which are free to claim once you have an account.",
        )
    };
    let mut out = format!(
        r#"<div class="cs cs-door"><section class="dep-sheet"><h2>{}</h2><p>{}</p><a data-slot="button" data-variant="default" class="{}" href="/login?callbackURL=%2Fpredictions%3Ftab%3Dgames">{}</a></section>"#,
        esc(t.s("signed-out-lobby-title", "Sign in to take a seat")),
        esc(body),
        Variant::Default.class(Size::Default),
        esc(t.s("signed-out-lobby-cta", "Sign in")),
    );
    if lobby {
        let rooms = answers.found::<Value>(0).unwrap_or_default();
        out += &format!(
            r#"<section><h3 class="cs-label">{}</h3><div data-casino="watch" data-game="{game}">{}</div></section>"#,
            esc(t.s("open-tables", "Open tables")),
            open_tables(rooms[game].as_array().map(Vec::as_slice).unwrap_or_default()),
        );
    }
    out + "</div>"
}

pub(super) fn games(address: &Address, answers: &Answers, signed_in: bool) -> String {
    let game = game(address);
    if !signed_in {
        return visitor(game, answers);
    }
    if game == "plinko" {
        return board();
    }
    // A table needs its socket: what is drawn is its place, at the size of a lobby.
    format!(
        r#"<div class="cs cs-table" data-casino="{game}" data-no-keep><p class="cs-wait" role="status">{}</p></div>"#,
        esc(use_t("c-rmhcoins").s("connecting", "Connecting...")),
    )
}
