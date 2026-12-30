//! `HoldemTable.tsx`, `HoldemControls.tsx`, `HoldemSessionStats.tsx`, and the hand's name from `engine/holdem/logic.ts`
//! (the reader's own cards only: who wins is the hub's to say).

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::view::*;
use super::{Sent, Table, Time};
use crate::calc::html::esc;
use crate::i18n::use_t;

pub fn press(table: &mut Table, act: &str, arg: &str) -> Vec<Sent> {
    let sent = |event| vec![(event, Value::Null)];
    match act {
        "fold" => sent("fold"),
        "check" => sent("check"),
        "call" => sent("call"),
        "all-in" => sent("all_in"),
        "rebuy" => sent("rebuy"),
        "sit-in" => sent("sit_in"),
        "sit-out" => sent("sit_out"),
        "preset" => {
            table.ui.raise = arg.to_owned();
            Vec::new()
        }
        "raise" => {
            let minimum = num_at(table, "currentBet") + num_at(table, "minRaise");
            let amount = super::js_int(&table.ui.raise).filter(|n| *n != 0).unwrap_or(minimum);
            table.ui.raise.clear();
            vec![("raise", json!({ "amount": amount }))]
        }
        "card" => {
            let Some(shown) = arg.parse::<usize>().ok().and_then(|i| table.ui.showing.get_mut(i)) else {
                return Vec::new();
            };
            *shown = !*shown;
            let indices: Vec<usize> =
                table.ui.showing.iter().enumerate().filter_map(|(i, on)| on.then_some(i)).collect();
            vec![("show_cards", json!({ "indices": indices }))]
        }
        "both" => {
            let all = table.ui.showing == [true; 2];
            table.ui.showing = [!all; 2];
            let indices: &[usize] = if all { &[] } else { &[0, 1] };
            vec![("show_cards", json!({ "indices": indices }))]
        }
        _ => Vec::new(),
    }
}

fn num_at(table: &Table, key: &str) -> i64 {
    int(table.store.get(key))
}

// ── The hand's name ─────────────────────────────────────────────

const NAMES: [&str; 10] = [
    "High Card",
    "Pair",
    "Two Pair",
    "Three of a Kind",
    "Straight",
    "Flush",
    "Full House",
    "Four of a Kind",
    "Straight Flush",
    "Royal Flush",
];

const RANKS: [&str; 10] = [
    "high_card",
    "pair",
    "two_pair",
    "three_of_a_kind",
    "straight",
    "flush",
    "full_house",
    "four_of_a_kind",
    "straight_flush",
    "royal_flush",
];

fn order(rank: &str) -> u8 {
    match rank {
        "J" => 11,
        "Q" => 12,
        "K" => 13,
        "A" => 14,
        other => other.parse().unwrap_or_default(),
    }
}

/// Which of the ten hands five cards are (`evaluate5`).
fn five(cards: &[(u8, &str)]) -> usize {
    let mut values: Vec<u8> = cards.iter().map(|c| c.0).collect();
    values.sort_unstable_by(|a, b| b.cmp(a));
    let flush = cards.iter().all(|c| c.1 == cards[0].1);
    let mut counts = [0u8; 15];
    for &value in &values {
        counts[usize::from(value.min(14))] += 1;
    }
    let distinct = counts.iter().filter(|&&n| n > 0).count();
    let most = counts.iter().copied().max().unwrap_or_default();
    let wheel = values == [14, 5, 4, 3, 2];
    let straight = (distinct == 5 && values[0] - values[4] == 4) || wheel;
    match (straight, flush, most, distinct) {
        (true, true, ..) if values[0] == 14 && !wheel => 9,
        (true, true, ..) => 8,
        (_, _, 4, _) => 7,
        (_, _, 3, 2) => 6,
        (_, true, ..) => 5,
        (true, ..) => 4,
        (_, _, 3, _) => 3,
        (_, _, 2, 3) => 2,
        (_, _, 2, _) => 1,
        _ => 0,
    }
}

/// The best hand five of `cards` make (`evaluateBestHand`); with fewer than five it is a high card.
pub fn best(cards: &[&Value]) -> usize {
    let cards: Vec<(u8, &str)> = cards.iter().map(|c| (order(str(c, "rank")), str(c, "suit"))).collect();
    let n = cards.len().min(16);
    let mut best = 0;
    for mask in 0u32..(1 << n) {
        if mask.count_ones() == 5 {
            let five_of: Vec<_> = (0..n).filter(|i| mask & (1 << i) != 0).map(|i| cards[i]).collect();
            best = best.max(five(&five_of));
        }
    }
    best
}

fn my_hand(table: &Table) -> String {
    let t = use_t("c-rmhcoins");
    let hole = list(table.mine(), "holeCards");
    let community = table.store.list("communityCards");
    let held: Vec<&Value> = hole.iter().filter(|c| !c.is_null()).collect();
    if hole.len() < 2 || community.len() < 3 || held.len() < 2 {
        return String::new();
    }
    let all: Vec<&Value> = held.into_iter().chain(community).collect();
    format!(
        r#"<span data-key="hand" class="text-xs text-site-text-muted">{}<span class="font-bold text-site-text" dir="auto">{}</span></span>"#,
        esc(t.s("your-hand", "Your hand:")),
        NAMES[best(&all)]
    )
}

// ── Controls ────────────────────────────────────────────────────

fn action(act: &str, class: &str, text: &str) -> String {
    let drop = "bg-site-surface text-site-text hover:bg-site-bg-subtle font-medium";
    button(act, &cn(drop, &format!("font-bold rounded-site-sm text-sm {class}")), "", &label(text))
}

pub fn controls(table: &Table, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let phase = table.phase();
    let mine = table.mine();
    let seated = mine.is_object();
    let my_turn = table.store.get("currentTurnUserId") == table.store.get("myUserId");
    let current_bet = num_at(table, "currentBet");
    let to_call = current_bet - num(mine, "currentBet");
    let chips = num(mine, "totalChips");
    let minimum = current_bet + num_at(table, "minRaise");
    let out_of = if seated { mine["sittingOut"] == true } else { true };
    let busted = seated && chips == 0 && out_of;
    let room = table.store.get("roomInfo");
    let buy_in = num(room, "buyIn");
    let pot = num_at(table, "pot");

    let accent = "bg-site-accent hover:bg-site-accent-hover text-site-accent-fg";
    let rebuy = if busted {
        let words = t.count("rebuy-coins", "Rebuy ({{count}} coin)", "Rebuy ({{count}} coins)", buy_in.max(0) as usize);
        action("rebuy", &format!("min-h-11 {accent}"), &words)
    } else {
        String::new()
    };
    let sit = if seated && out_of && !busted {
        action("sit-in", &format!("min-h-11 {accent}"), t.s("sit-in", "Sit In"))
    } else if seated && !out_of && matches!(phase, "waiting" | "results") {
        let class = cn("", "min-h-10 rounded-site-sm text-sm");
        button("sit-out", &class, "", &label(t.s("sit-out", "Sit Out")))
    } else {
        String::new()
    };
    let out_of_chips = |second: &str| {
        format!(
            r#"<p class="text-sm font-semibold text-site-danger">{}</p><p class="text-xs">{}<span class="font-bold text-site-text">{buy_in}</span> {}.</p>"#,
            esc(t.s("out-of-chips", "You're out of chips!")),
            esc(t.s("buy-back-in-for", "Buy back in for")),
            esc(second),
        )
    };
    let coins_word = t.s("coins", "coins");
    let keep = t.s("coins-to-keep-playing", "coins to keep playing");

    if phase == "waiting" {
        let mut out = String::from(
            r#"<div data-key="waiting" class="text-center text-site-text-muted py-4 flex flex-col items-center gap-2">"#,
        );
        if busted {
            out += &out_of_chips(coins_word);
        } else {
            let words = if out_of {
                t.s("sit-in-to-play", "Sit in to start playing!")
            } else {
                t.s("waiting-for-players-holdem-controls", "Waiting for more players to sit in...")
            };
            let _ = write!(out, r#"<p class="text-sm">{}</p>"#, esc(words));
        }
        out += if busted { &rebuy } else { &sit };
        if room.is_object() {
            let _ = write!(
                out,
                r#"<p class="text-xs mt-1">{}<span class="text-site-text font-bold">{buy_in}</span> {}"#,
                esc(t.s("buy-in-label", "Buy-in:")),
                esc(coins_word),
            );
            let code = str(room, "joinCode");
            if !code.is_empty() {
                let _ = write!(
                    out,
                    r#"<span class="ml-2">{}<span class="font-mono font-bold text-site-accent" dir="ltr">{}</span></span>"#,
                    esc(t.s("code-label", "Code:")),
                    esc(code),
                );
            }
            out += "</p>";
        }
        return out + "</div>";
    }

    if phase == "results" {
        let mut out = String::from(
            r#"<div data-key="results" class="text-center text-site-text-muted py-4 flex flex-col items-center gap-2">"#,
        );
        if let Some(left) = time.results.filter(|left| *left > 0) {
            let _ = write!(
                out,
                r#"<p class="text-xs font-mono text-site-text-muted">{}<span class="font-bold text-site-text">{left}s</span></p>"#,
                esc(t.s("next-hand-in", "Next hand in"))
            );
        }
        if busted {
            out += &out_of_chips(keep);
            out += &rebuy;
        } else {
            let cards = list(mine, "holeCards").len() == 2;
            if cards && !out_of && mine["folded"] != true {
                let showing = table.ui.showing;
                let toggle = |act: &str, on: bool, text: &str| {
                    let extra = if on { "" } else { "text-site-text-muted hover:border-site-accent" };
                    let drop =
                        if on { "h-9 px-4 text-sm font-medium" } else { "h-9 px-4 text-sm font-medium text-site-text" };
                    let class = cn(drop, &format!("h-auto min-h-10 px-3 py-1.5 text-xs font-semibold {extra}"));
                    let pressed = if on { r#"aria-pressed="true""# } else { r#"aria-pressed="false""# };
                    button(act, &class, pressed, &label(text))
                };
                let _ = write!(
                    out,
                    r#"<div data-key="show" class="flex flex-col items-center gap-1.5"><p class="text-xs text-site-text-muted">{}</p><div class="flex gap-2">{}{}{}</div></div>"#,
                    esc(t.s("show-your-cards", "Show your cards?")),
                    toggle("card:0", showing[0], t.s("card-1", "Card 1")),
                    toggle("card:1", showing[1], t.s("card-2", "Card 2")),
                    toggle("both", showing == [true; 2], t.s("both", "Both")),
                );
            }
            out += &sit;
        }
        return out + "</div>";
    }

    if out_of {
        let mut out = String::from(
            r#"<div data-key="out" class="text-center text-site-text-muted py-4 flex flex-col items-center gap-2">"#,
        );
        if busted {
            out += &out_of_chips(keep);
            out += &rebuy;
        } else {
            let _ =
                write!(out, r#"<p class="text-sm">{}</p>"#, esc(t.s("you-are-sitting-out", "You are sitting out.")));
            out += &sit;
        }
        return out + "</div>";
    }

    if !my_turn || !seated || mine["folded"] == true {
        let current = table.seat(table.store.get("currentTurnUserId").as_str());
        let mut out = String::from(
            r#"<div data-key="watching" class="text-center text-site-text-muted py-4 flex flex-col items-center gap-1">"#,
        );
        if mine["folded"] == true {
            let _ = write!(out, r#"<p class="text-sm">{}</p>"#, esc(t.s("you-folded", "You folded this hand.")));
        } else if current.is_object() {
            let _ = write!(
                out,
                r#"<p class="text-sm">{}<span class="text-site-text font-bold">{}</span>...</p>"#,
                esc(t.s("waiting-for-player", "Waiting for")),
                esc(str(current, "userName")),
            );
        } else {
            let _ = write!(out, r#"<p class="text-sm animate-pulse">{}</p>"#, esc(t.s("dealing", "Dealing...")));
        }
        return out + &my_hand(table) + "</div>";
    }

    let mut out = format!(
        r#"<div data-key="turn" class="flex flex-col gap-3"><div class="text-center"><p role="status" class="text-sm text-site-accent font-bold animate-pulse">{}</p><p class="text-xs text-site-text-muted">{}<span class="font-bold text-site-text">{chips}</span>"#,
        esc(t.s("your-turn", "Your turn!")),
        esc(t.s("your-chips", "Your chips:")),
    );
    if to_call > 0 {
        let _ = write!(
            out,
            r#"<span> | {}<span class="font-bold text-site-warning">{}</span></span>"#,
            esc(t.s("to-call", "To call:")),
            to_call.min(chips)
        );
    }
    out += r#"</p></div><div class="grid grid-cols-3 gap-2">"#;
    out += &action(
        "fold",
        "min-h-12 bg-site-surface-active hover:bg-site-surface-hover text-site-text",
        t.s("fold", "Fold"),
    );
    if to_call <= 0 {
        out +=
            &action("check", "min-h-12 bg-casino-seat-1 hover:bg-casino-seat-1 text-casino-ink", t.s("check", "Check"));
    } else {
        let drop = "bg-site-surface text-site-text hover:bg-site-bg-subtle font-medium";
        let class = cn(
            drop,
            "min-h-12 bg-casino-green-hover hover:bg-casino-green text-casino-ink font-bold rounded-site-sm text-sm",
        );
        let words = format!("{} {}", t.s("call", "Call"), to_call.min(chips));
        out += &button("call", &class, "", &esc(&words));
    }
    out += &action("all-in", "min-h-12 bg-casino-red hover:bg-casino-red text-casino-ink", t.s("all-in", "All In"));
    out += "</div>";

    if chips > to_call {
        let preset = cn(
            "h-9 px-4 text-sm font-medium text-site-text",
            "h-auto min-h-9 px-2.5 py-1 text-xs font-semibold text-site-text-muted hover:border-site-accent hover:text-site-accent",
        );
        out += r#"<div data-key="raise" class="flex flex-col gap-2"><div class="flex gap-1.5 flex-wrap">"#;
        let shares = [
            ("\u{BC} Pot", pot.div_euclid(4)),
            ("\u{BD} Pot", pot.div_euclid(2)),
            ("\u{BE} Pot", (pot * 3).div_euclid(4)),
            ("Pot", pot),
            ("2\u{D7}", pot * 2),
        ];
        for (name, value) in shares {
            if value >= minimum && value < chips + num(mine, "currentBet") {
                out += &button(&format!("preset:{value}"), &preset, &format!(r#"data-key="{name}""#), &label(name));
            }
        }
        out += &button(&format!("preset:{minimum}"), &preset, r#"data-key="min""#, &label("Min"));
        let hint = t.with("min-raise-placeholder", "Min {{min}}", &[("min", &minimum)]);
        let raise = cn("shrink-0 font-medium", "shrink-0 min-h-11 font-bold rounded-site-sm");
        let _ = write!(
            out,
            r#"</div><div class="flex gap-2"><div class="relative flex-1"><input aria-label="{}" type="number" dir="ltr" inputmode="numeric" min="{minimum}" max="{}" placeholder="{}" value="{}" data-field="raise" class="surface-field border w-full rounded-site-sm px-3 py-2.5 text-site-text text-sm focus:outline-none focus:ring-2 focus:ring-site-accent/40">{}</div>{}</div></div>"#,
            esc(t.s("field-raise-amount", "Raise amount")),
            chips + num(mine, "currentBet"),
            esc(&hint),
            esc(&table.ui.raise),
            coin("absolute right-3 top-1/2 -translate-y-1/2 w-4 h-4 pointer-events-none"),
            button("raise", &raise, "", &label(t.s("raise", "Raise"))),
        );
    }
    out + &my_hand(table) + &error_line(table) + "</div>"
}

// ── The table ───────────────────────────────────────────────────

fn seat(table: &Table, player: &Value, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let turn = table.store.get("currentTurnUserId") == &player["userId"];
    let me = table.store.get("myUserId") == &player["userId"];
    let folded = player["folded"] == true;
    let sitting = player["sittingOut"] == true;
    let ring = if turn { " ring-2 ring-site-accent bg-site-bg-subtle animate-pulse" } else { "" };
    let faded = if folded || sitting { " opacity-40" } else { "" };
    let own = if me { " bg-site-surface/50" } else { "" };
    let ink = if me { "text-site-accent" } else { "text-site-text" };
    let name = if me { t.s("you", "You") } else { str(player, "userName") };
    let mut out = format!(
        r#"<div data-key="{}" class="flex flex-col items-center gap-1 p-2 rounded-site-sm transition shrink-0 min-w-0{ring}{faded}{own}"><div class="flex items-center gap-1 flex-wrap justify-center">{}<span class="text-xs font-bold truncate max-w-14 sm:max-w-20 {ink}">{}</span>"#,
        esc(str(player, "userId")),
        avatar(player, "w-4 h-4 rounded-full shrink-0"),
        esc(name),
    );
    for (key, tag, colour) in [
        ("isDealer", "D", "bg-site-bg-subtle text-site-accent"),
        ("isSmallBlind", "SB", "bg-casino-seat-1/30 text-casino-seat-1"),
        ("isBigBlind", "BB", "bg-casino-seat-2/30 text-casino-seat-2"),
    ] {
        if player[key] == true {
            let _ = write!(out, r#"<span class="text-nano sm:text-tiny font-bold {colour} px-1 rounded">{tag}</span>"#);
        }
    }
    if let Some(left) = time.turn.filter(|_| turn) {
        let tone = if left <= 5 {
            "bg-site-danger/30 text-site-danger animate-pulse"
        } else {
            "bg-site-bg-subtle text-site-accent"
        };
        let _ = write!(
            out,
            r#"<span class="text-nano sm:text-tiny font-bold tabular-nums px-1 rounded {tone}">{left}s</span>"#
        );
    }
    out += r#"</div><div class="flex gap-0.5">"#;
    if let Some(cards) = player["holeCards"].as_array() {
        for (i, card) in cards.iter().enumerate() {
            if card.is_null() {
                out += &card_back(true);
            } else {
                let key = format!("{}{}{i}", str(card, "rank"), str(card, "suit"));
                out += &flip_card(card, true, i * 400, time, &esc(&key), 700);
            }
        }
    } else if !folded && !sitting {
        out += &card_back(true);
        out += &card_back(true);
    }
    let _ = write!(
        out,
        r#"</div><div class="flex items-center gap-0.5">{}<span class="text-micro text-site-text font-bold">{}</span></div>"#,
        coin("w-3 h-3"),
        num(player, "totalChips")
    );
    let bet = num(player, "currentBet");
    if bet > 0 {
        let words = t.with("bet-amount-holdem-table", "Bet: {{amount}}", &[("amount", &bet)]);
        let _ = write!(
            out,
            r#"<span data-key="bet" class="text-micro text-site-warning font-bold">{}</span>"#,
            esc(&words)
        );
    }
    let last = str(player, "lastAction");
    if !last.is_empty() && !folded {
        let (text, colour) = match last {
            "fold" => (t.s("action-fold", "Fold"), "text-site-text-muted"),
            "check" => (t.s("action-check", "Check"), "text-casino-seat-1"),
            "call" => (t.s("action-call", "Call"), "text-site-success"),
            "raise" => (t.s("action-raise", "Raise"), "text-site-accent"),
            "all_in" => (t.s("action-all-in", "ALL IN"), "text-site-danger"),
            _ => ("", ""),
        };
        let _ = write!(out, r#"<span data-key="last" class="text-micro font-bold {colour}">{}</span>"#, esc(text));
    }
    if sitting {
        let _ = write!(
            out,
            r#"<span class="text-micro text-casino-seat-3 font-bold">{}</span>"#,
            esc(t.s("sitting-out", "Sitting Out"))
        );
    }
    if folded && !sitting {
        let _ = write!(
            out,
            r#"<span class="text-micro text-site-text-muted font-bold">{}</span>"#,
            esc(t.s("folded", "Folded"))
        );
    }
    if player["allIn"] == true {
        let _ = write!(
            out,
            r#"<span class="text-micro text-site-danger font-bold animate-pulse">{}</span>"#,
            esc(t.s("action-all-in", "ALL IN"))
        );
    }
    out + "</div>"
}

pub fn felt(table: &Table, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let phase = table.phase();
    let pot = num_at(table, "pot");
    let mut out = String::from(r#"<div class="flex flex-col items-center gap-3 sm:gap-4">"#);
    if pot > 0 {
        let _ = write!(
            out,
            r#"<div data-key="pot" class="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-site-bg-subtle border border-site-border">{}<span class="text-sm font-bold text-site-warning">{pot}</span></div>"#,
            coin("w-4 h-4")
        );
    }
    out += r#"<div data-key="board" class="flex items-center gap-1 sm:gap-1.5 p-2.5 sm:p-3 rounded-site bg-site-bg-subtle border border-site-border min-h-18 sm:min-h-20">"#;
    let community = table.store.list("communityCards");
    if community.is_empty() {
        let words = if phase == "waiting" {
            t.s("waiting-for-players", "Waiting for players...")
        } else {
            t.s("cards-will-appear", "Cards will appear here")
        };
        let _ = write!(out, r#"<span class="text-xs text-site-text-muted px-4">{}</span>"#, esc(words));
    }
    for (i, card) in community.iter().enumerate() {
        let key = format!("{}{}{i}", str(card, "rank"), str(card, "suit"));
        out += &flip_card(card, false, i * 500, time, &esc(&key), 700);
    }
    out += "</div>";

    if phase == "results" && table.store.get("lastHandResults").is_array() {
        out += r#"<div data-key="results" role="status" class="flex flex-col gap-1 text-center">"#;
        for result in table.store.list("lastHandResults") {
            let player = table.seat(result["userId"].as_str());
            let me = player.is_object() && table.store.get("myUserId") == &player["userId"];
            let name = if me { t.s("you", "You") } else { str(player, "userName") };
            let net = num(result, "netGain");
            if net == 0 && num(result, "payout") == 0 {
                continue;
            }
            let tone = match net {
                1.. => "text-site-success",
                ..=-1 => "text-site-danger",
                0 => "text-site-text",
            };
            let _ = write!(out, r#"<div class="text-xs"><span class="font-bold {tone}">{}</span>"#, esc(name));
            let _ = match net {
                1.. => write!(out, r#"<span class="font-bold text-site-success"> +{net}</span>"#),
                ..=-1 => write!(out, r#"<span class="font-bold text-site-danger"> {net}</span>"#),
                0 => write!(
                    out,
                    r#"<span class="text-site-text-muted"> {}</span>"#,
                    esc(t.s("broke-even", "broke even"))
                ),
            };
            if let Some(i) = RANKS.iter().position(|rank| result["handRank"] == *rank) {
                let _ = write!(out, r#"<span class="text-site-text-muted"> — {}</span>"#, NAMES[i]);
            }
            out += "</div>";
        }
        out += "</div>";
    }

    let players = by_seat(table);
    if players.is_empty() {
        let _ = write!(
            out,
            r#"<p class="text-sm text-site-text-muted">{}</p>"#,
            esc(t.s("no-players", "No players at the table yet."))
        );
    } else {
        out += r#"<div data-key="seats" class="w-full"><div class="flex flex-wrap justify-center gap-2">"#;
        for player in players {
            out += &seat(table, player, time);
        }
        out += "</div></div>";
    }
    out + "</div>"
}

pub fn session(table: &Table) -> String {
    let t = use_t("c-rmhcoins");
    let net = |p: &Value| num(p, "totalChips") - num(&p["sessionStats"], "totalBuyIn");
    let mut players: Vec<&Value> = table.store.list("players").iter().collect();
    players.sort_by_key(|p| -net(p));
    if !players.iter().any(|p| num(&p["sessionStats"], "handsPlayed") > 0) {
        return String::new();
    }
    let mut rows = String::new();
    for player in players {
        let me = table.store.get("myUserId") == &player["userId"];
        let stats = &player["sessionStats"];
        let tone = if me { "text-site-accent" } else { "text-site-text" };
        let name = if me { t.s("you", "You") } else { str(player, "userName") };
        let sitting = if player["sittingOut"] == true {
            format!(
                r#"<span class="text-casino-seat-3 ml-1 text-tiny">{}</span>"#,
                esc(t.s("sitting-out-holdem-session-stats", "(out)"))
            )
        } else {
            String::new()
        };
        let _ = write!(
            rows,
            r#"<tr class="{tone}"><td class="py-1 font-bold truncate max-w-20">{}{sitting}</td>{}{}{}<td class="text-end py-1 text-site-text-muted" dir="ltr">{}/{}</td></tr>"#,
            esc(name),
            coins_cell(num(stats, "totalBuyIn")),
            coins_cell(num(player, "totalChips")),
            net_cell(net(player)),
            num(stats, "handsWon"),
            num(stats, "handsPlayed"),
        );
    }
    let head = [
        t.s("col-player", "Player"),
        t.s("col-buy-in", "Buy-in"),
        t.s("col-stack", "Stack"),
        t.s("col-net", "Net"),
        t.s("col-wl", "W/L"),
    ];
    stats(table, t.s("session-ledger", "Session Ledger"), head, &rows)
}
