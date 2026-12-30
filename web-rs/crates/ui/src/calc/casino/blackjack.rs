//! `BlackjackTable.tsx`, `BlackjackControls.tsx` and `BlackjackSessionStats.tsx`.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::view::*;
use super::{Sent, Table, Time};
use crate::calc::html::esc;
use crate::i18n::use_t;

const MAX_HANDS: usize = 4;
/// Where a card's flip starts, and how long it takes.
const FLIP: u32 = 500;

fn rank_value(rank: &str) -> u32 {
    match rank {
        "A" => 11,
        "J" | "Q" | "K" => 10,
        other => other.parse().unwrap_or_default(),
    }
}

/// `handValue`: the total, and whether an ace still counts eleven.
pub fn hand_value(hand: &[Value]) -> (u32, bool) {
    let mut total = 0;
    let mut aces = 0;
    for card in hand {
        total += rank_value(str(card, "rank"));
        aces += u32::from(card["rank"] == "A");
    }
    while total > 21 && aces > 0 {
        total -= 10;
        aces -= 1;
    }
    (total, aces > 0)
}

/// `formatHandValue`.
pub fn format_hand(hand: &[Value]) -> String {
    if hand.is_empty() {
        return String::new();
    }
    let (value, soft) = hand_value(hand);
    if value > 21 {
        "BUST".into()
    } else if hand.len() == 2 && value == 21 {
        "BJ".into()
    } else if soft {
        format!("soft {value}")
    } else {
        value.to_string()
    }
}

/// The hand being played: a split one once `activeSplitIndex` is 0 or more, otherwise the main one.
fn active(player: &Value) -> (&[Value], i64) {
    let index = num(player, "activeSplitIndex");
    if player["hasSplit"] == true && index >= 0 {
        let split = &player["splitHands"][index as usize];
        if split.is_object() {
            return (list(split, "hand"), num(split, "bet"));
        }
    }
    (list(player, "hand"), num(player, "bet"))
}

fn my_turn(table: &Table) -> bool {
    table.store.get("currentTurnUserId") == table.store.get("myUserId")
}

pub fn can_double(table: &Table, coins: i64) -> bool {
    let (cards, bet) = active(table.mine());
    my_turn(table) && cards.len() == 2 && coins >= bet
}

pub fn can_split(table: &Table, coins: i64) -> bool {
    let mine = table.mine();
    let (cards, bet) = active(mine);
    let hands = 1 + list(mine, "splitHands").len();
    let ten = |card: &Value| {
        let rank = str(card, "rank");
        if matches!(rank, "10" | "J" | "Q" | "K") { "10".to_owned() } else { rank.to_owned() }
    };
    my_turn(table) && cards.len() == 2 && hands < MAX_HANDS && ten(&cards[0]) == ten(&cards[1]) && coins >= bet
}

/// `Math.max(1, Math.min(parseInt(betInput, 10) || 1, coins))`.
pub fn stake(typed: &str, coins: i64) -> i64 {
    super::js_int(typed).filter(|n| *n != 0).unwrap_or(1).min(coins).max(1)
}

pub fn press(table: &mut Table, act: &str, arg: &str, coins: i64) -> Vec<Sent> {
    let sent = |event| vec![(event, Value::Null)];
    match act {
        "bet" => vec![("place_bet", json!({ "amount": stake(&table.ui.bet, coins) }))],
        "quick" => {
            table.ui.bet = super::js_int(arg).unwrap_or_default().min(coins).to_string();
            Vec::new()
        }
        "ins-yes" => sent("take_insurance"),
        "ins-no" => sent("decline_insurance"),
        "hit" => sent("hit"),
        "stand" => sent("stand"),
        "double" => sent("double_down"),
        "split" => sent("split"),
        _ => Vec::new(),
    }
}

pub fn controls(table: &Table, coins: i64, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let store = &table.store;
    let mine = table.mine();
    let seated = mine.is_object();
    match table.phase() {
        "idle" => quiet(t.s("waiting-next-round", "Waiting for the next round to start..."), false),
        "betting" => {
            let mut out = format!(r#"<div data-key="betting" class="flex flex-col gap-3">{}"#, countdown(time));
            if mine["status"] == "betting" {
                let bet = num(mine, "bet");
                let words = t
                    .count(
                        "bet-placed",
                        "Bet placed: {{coins}} coin",
                        "Bet placed: {{coins}} coins",
                        bet.max(0) as usize,
                    )
                    .replace("{{coins}}", &bet.to_string());
                let _ = write!(
                    out,
                    r#"<div class="text-center py-2"><p role="status" class="text-sm text-site-success font-bold">{}</p><p class="text-xs text-site-text-muted mt-1">{}</p></div>"#,
                    esc(&words),
                    esc(t.s("waiting-other-players", "Waiting for other players...")),
                );
            } else {
                let _ = write!(
                    out,
                    r#"<div class="flex flex-col gap-2"><div class="relative"><input aria-label="{}" type="number" dir="ltr" inputmode="numeric" min="1" max="{coins}" value="{}" data-field="bet" class="surface-field border w-full rounded-site-sm px-3 py-2.5 text-site-text text-sm focus:outline-none focus:ring-2 focus:ring-site-accent/40">{}</div><div class="grid grid-cols-4 gap-1.5">"#,
                    esc(t.s("field-bet-amount", "Bet amount")),
                    esc(&table.ui.bet),
                    coin("absolute right-3 top-1/2 -translate-y-1/2 w-4 h-4 pointer-events-none"),
                );
                let quick = cn(
                    "h-9 px-4 text-sm font-medium text-site-text",
                    "h-auto min-h-10 px-0 text-xs font-bold text-site-text-muted hover:text-site-text",
                );
                for amount in [5, 25, 100, 500] {
                    out += &button(&format!("quick:{amount}"), &quick, "", &label(&amount.to_string()));
                }
                let place =
                    cn("shrink-0 text-sm font-medium", "shrink-0 w-full min-h-11 font-bold rounded-site-sm text-base");
                let _ = write!(
                    out,
                    "</div></div>{}",
                    button("bet", &place, off(coins < 1), &label(t.s("place-bet", "Place Bet")))
                );
            }
            out + &error_line(table) + "</div>"
        }
        "insurance" => insurance(table, coins, time),
        "player_turns" if my_turn(table) => {
            let (double, split) = (can_double(table, coins), can_split(table, coins));
            let columns = match 2 + usize::from(double) + usize::from(split) {
                3 => "grid-cols-3",
                _ => "grid-cols-2",
            };
            let drop = "bg-site-surface text-site-text hover:bg-site-bg-subtle font-medium";
            let action = |act: &str, class: &str, text: &str| {
                button(act, &cn(drop, &format!("min-h-12 font-bold rounded-site-sm text-sm {class}")), "", &label(text))
            };
            let mut out = format!(
                r#"<div data-key="turn" class="flex flex-col gap-3"><p role="status" class="text-sm text-center text-site-accent font-bold animate-pulse">{}</p><div class="grid {columns} gap-2">"#,
                esc(t.s("your-turn", "Your turn!"))
            );
            out += &action("hit", "bg-casino-green-hover hover:bg-casino-green text-casino-ink", t.s("hit", "Hit"));
            out += &action("stand", "bg-casino-red hover:bg-casino-red text-casino-ink", t.s("stand", "Stand"));
            if double {
                out += &action(
                    "double",
                    "bg-site-accent hover:bg-site-accent-hover text-site-accent-fg",
                    t.s("double", "Double"),
                );
            }
            if split {
                out +=
                    &action("split", "bg-casino-seat-1 hover:bg-casino-seat-1 text-casino-ink", t.s("split", "Split"));
            }
            out + "</div>" + &error_line(table) + "</div>"
        }
        "player_turns" => {
            let current = table.seat(store.get("currentTurnUserId").as_str());
            let name = current["userName"].as_str().unwrap_or("player");
            let words = t.with("waiting-for-player-blackjack-controls", "Waiting for {{name}}...", &[("name", &name)]);
            quiet(&words, false)
        }
        "dealer_turn" => quiet(t.s("dealer-drawing", "Dealer is drawing..."), true),
        "results" => {
            if !seated || mine["result"].is_null() {
                return quiet(t.s("round-complete", "Round complete. Next round starting soon..."), false);
            }
            let (text, colour) = match str(mine, "result") {
                "blackjack" => (t.s("result-blackjack-blackjack-controls", "Blackjack! (3:2)"), "text-site-accent"),
                "win" => (t.s("result-win-blackjack-controls", "You win!"), "text-site-success"),
                "push" => (t.s("result-push-blackjack-controls", "Push"), "text-casino-seat-1"),
                "lose" => (t.s("result-lose-blackjack-controls", "You lose"), "text-site-danger"),
                _ => ("", ""),
            };
            let mut out = format!(
                r#"<div data-key="results" class="text-center py-4"><p role="status" class="text-lg font-bold {colour}">{}</p>"#,
                esc(text)
            );
            let payout = num(mine, "payout");
            if payout > 0 {
                let words = t.with("payout-coins", "+{{payout}} coins", &[("payout", &payout)]);
                let _ = write!(out, r#"<p class="text-sm text-site-text-muted mt-1">{}</p>"#, esc(&words));
            }
            if num(mine, "insuranceBet") > 0 && !str(mine, "insuranceResult").is_empty() {
                let won = mine["insuranceResult"] == "won";
                let (colour, words) = if won {
                    ("text-casino-seat-1", t.s("insurance-paid-out", "Insurance paid out!"))
                } else {
                    ("text-site-text-muted", t.s("insurance-lost-blackjack-controls", "Insurance lost"))
                };
                let _ = write!(out, r#"<p class="text-xs mt-1 {colour}">{}</p>"#, esc(words));
            }
            let _ = write!(
                out,
                r#"<p class="text-xs text-site-text-muted mt-2">{}</p></div>"#,
                esc(t.s("next-round-soon", "Next round starting soon..."))
            );
            out
        }
        _ => quiet(t.s("dealing", "Dealing..."), true),
    }
}

fn insurance(table: &Table, coins: i64, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let mine = table.mine();
    let bet = num(mine, "bet");
    let cost = bet.div_euclid(2);
    let decided = num(mine, "insuranceBet") > 0;
    let in_round = mine.is_object() && mine["status"] != "waiting" && bet > 0;
    if !in_round || mine["status"] == "blackjack" {
        let left = time
            .insurance
            .map_or_else(String::new, |left| format!(r#"<span class="text-xs text-site-accent">{left}s</span>"#));
        return format!(
            r#"<div data-key="others" class="text-center text-site-text-muted py-4"><p class="text-sm">{}</p>{left}</div>"#,
            esc(t.s("dealer-ace-insurance-others", "Dealer showing Ace — Insurance offered to other players..."))
        );
    }
    let description = t
        .count(
            "insurance-description",
            "Dealer showing Ace. Insurance costs {{cost}} coin (half your bet). Pays 2:1 if dealer has blackjack.",
            "Dealer showing Ace. Insurance costs {{cost}} coins (half your bet). Pays 2:1 if dealer has blackjack.",
            cost.max(0) as usize,
        )
        .replace("{{cost}}", &cost.to_string());
    let left = time.insurance.map_or_else(String::new, |left| {
        let words = t.count("seconds-remaining", "{{count}}s remaining", "{{count}}s remaining", left.max(0) as usize);
        format!(r#"<span class="text-xs text-site-text-muted mt-1 block">{}</span>"#, esc(&words))
    });
    let mut out = format!(
        r#"<div data-key="insurance" class="flex flex-col gap-3"><div class="text-center"><p class="text-sm font-bold text-site-accent">{}</p><p class="text-xs text-site-text-muted mt-1">{}</p>{left}</div>"#,
        esc(t.s("insurance-question", "Insurance?")),
        esc(&description),
    );
    if decided {
        let _ = write!(
            out,
            r#"<p role="status" class="text-sm text-site-success text-center font-bold">{}</p>"#,
            esc(t.s("insurance-taken", "Insurance taken!"))
        );
    } else {
        let take = cn("text-sm font-medium", "min-h-11 font-bold rounded-site-sm text-sm");
        let no = cn(
            "bg-site-surface hover:bg-site-bg-subtle font-medium",
            "min-h-11 bg-site-surface-active hover:bg-site-surface-hover font-bold rounded-site-sm",
        );
        let words = t.with("take-insurance", "Take ({{cost}})", &[("cost", &cost)]);
        let _ = write!(
            out,
            r#"<div class="grid grid-cols-2 gap-2">{}{}</div>"#,
            button("ins-yes", &take, off(coins < cost), &label(&words)),
            button("ins-no", &no, "", &label(t.s("no-thanks", "No Thanks"))),
        );
    }
    out + &error_line(table) + "</div>"
}

fn split_hand(split: &Value, index: usize, active: bool, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let cards = list(split, "hand");
    let ring = if active { " ring-1 ring-site-accent rounded p-0.5" } else { "" };
    let mut out = format!(
        r#"<div data-key="split-{index}" class="flex flex-col items-center gap-0.5{ring}"><span class="text-nano text-site-text-muted uppercase">{}</span><div class="flex gap-0.5">"#,
        esc(&t.with("hand-n", "Hand {{n}}", &[("n", &(index + 2))]))
    );
    for (i, card) in cards.iter().enumerate() {
        let key = format!("s{index}-{}{}{i}", str(card, "rank"), str(card, "suit"));
        out += &flip_card(card, true, i * 300 + 100, time, &esc(&key), FLIP);
    }
    let settled = cards.len().saturating_sub(1) * 300 + 100 + FLIP as usize + 80;
    let total = if time.live && !cards.is_empty() { format_hand(cards) } else { String::new() };
    let _ = write!(
        out,
        r#"</div><span data-key="total-{}" class="text-micro text-site-text-muted font-mono min-h-3"{}>{total}</span>"#,
        cards.len(),
        settles(time, settled),
    );
    let bet = num(split, "bet");
    if bet > 0 {
        let _ = write!(
            out,
            r#"<div class="flex items-center gap-0.5">{}<span class="text-tiny text-site-warning font-bold">{bet}</span></div>"#,
            coin("w-2.5 h-2.5")
        );
    }
    let result = str(split, "result");
    if !result.is_empty() {
        let tone = match result {
            "win" => "bg-site-success/25 text-site-success",
            "blackjack" => "bg-site-bg-subtle text-site-accent",
            "push" => "bg-casino-seat-1/30 text-casino-seat-1",
            _ => "bg-site-danger/25 text-site-danger",
        };
        let words = if result == "blackjack" { t.s("bj-short", "BJ!").to_owned() } else { result.to_uppercase() };
        let _ =
            write!(out, r#"<span class="text-tiny font-bold px-1 py-0.5 rounded-full {tone}">{}</span>"#, esc(&words));
    }
    let payout = num(split, "payout");
    if payout > 0 {
        let _ = write!(out, r#"<span class="text-tiny text-site-success font-bold">+{payout}</span>"#);
    }
    out + "</div>"
}

fn seat(table: &Table, player: &Value, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let turn = table.store.get("currentTurnUserId") == &player["userId"];
    let me = table.store.get("myUserId") == &player["userId"];
    let badge = match str(player, "result") {
        "" => match str(player, "status") {
            "betting" => Some((t.s("status-bet-placed", "Bet placed"), "bg-site-bg-subtle text-site-accent")),
            "playing" => Some((t.s("status-thinking", "Thinking..."), "bg-casino-seat-1/20 text-casino-seat-1")),
            "standing" => Some((t.s("status-stand", "Stand"), "bg-site-surface-active text-site-text-muted")),
            "busted" => Some((t.s("status-bust", "Bust!"), "bg-site-danger/20 text-site-danger")),
            "blackjack" => Some((t.s("bj-short", "BJ!"), "bg-site-bg-subtle text-site-accent")),
            _ => None,
        },
        "win" => Some((t.s("result-win", "WIN"), "bg-site-success/25 text-site-success")),
        "lose" => Some((t.s("result-lose", "LOSE"), "bg-site-danger/25 text-site-danger")),
        "push" => Some((t.s("result-push", "PUSH"), "bg-casino-seat-1/30 text-casino-seat-1")),
        "blackjack" => Some((t.s("result-blackjack", "BLACKJACK!"), "bg-site-bg-subtle text-site-accent")),
        _ => None,
    };
    let ring = if turn { " ring-2 ring-site-accent bg-site-bg-subtle animate-pulse" } else { "" };
    let own = if me { " bg-site-surface/50" } else { "" };
    let ink = if me { "text-site-accent" } else { "text-site-text" };
    let name = if me { t.s("you", "You") } else { str(player, "userName") };
    let mut out = format!(
        r#"<div data-key="{}" class="flex flex-col items-center gap-1 p-2 rounded-site-sm transition min-w-0 shrink-0{ring}{own}"><div class="flex items-center gap-1">{}<span class="text-xs font-bold truncate max-w-16 sm:max-w-20 {ink}">{}</span>"#,
        esc(str(player, "userId")),
        avatar(player, "w-4 h-4 rounded-full shrink-0"),
        esc(name),
    );
    if let Some(left) = time.turn.filter(|_| turn) {
        let tone = if left <= 5 {
            "bg-site-danger/30 text-site-danger animate-pulse"
        } else {
            "bg-site-bg-subtle text-site-accent"
        };
        let _ = write!(
            out,
            r#"<span class="text-micro font-bold tabular-nums px-1.5 py-0.5 rounded-full {tone}">{left}s</span>"#
        );
    }
    out += "</div>";

    let split = player["hasSplit"] == true;
    let index = num(player, "activeSplitIndex");
    let cards = list(player, "hand");
    if !cards.is_empty() {
        let ring = if split && index == -1 && turn { " ring-1 ring-site-accent rounded p-0.5" } else { "" };
        let _ = write!(out, r#"<div data-key="main" class="flex flex-col items-center gap-0.5{ring}">"#);
        if split {
            let _ = write!(
                out,
                r#"<span class="text-nano text-site-text-muted uppercase">{}</span>"#,
                esc(t.s("hand-1", "Hand 1"))
            );
        }
        out += r#"<div class="flex gap-0.5">"#;
        for (i, card) in cards.iter().enumerate() {
            let key = format!("{}{}{i}", str(card, "rank"), str(card, "suit"));
            out += &flip_card(card, true, i * 300 + 100, time, &esc(&key), FLIP);
        }
        let settled = (cards.len() - 1) * 300 + 100 + FLIP as usize + 80;
        let total = if time.live { format_hand(cards) } else { String::new() };
        let _ = write!(
            out,
            r#"</div><span data-key="total-{}" class="text-micro text-site-text-muted font-mono min-h-3"{}>{total}</span></div>"#,
            cards.len(),
            settles(time, settled),
        );
    }
    for (i, hand) in list(player, "splitHands").iter().enumerate() {
        out += &split_hand(hand, i, index == i as i64 && turn, time);
    }
    let bet = num(player, "bet");
    if bet > 0 {
        let _ = write!(
            out,
            r#"<div data-key="bet" class="flex items-center gap-0.5">{}<span class="text-micro text-site-warning font-bold">{bet}</span></div>"#,
            coin("w-3 h-3")
        );
    }
    let insured = num(player, "insuranceBet");
    if insured > 0 {
        let after = match str(player, "insuranceResult") {
            "won" => format!(" +{}", insured * 2),
            "lost" => format!(" {}", t.s("insurance-lost", "lost")),
            _ => String::new(),
        };
        let _ = write!(
            out,
            r#"<div data-key="ins" class="flex items-center gap-0.5"><span class="text-micro text-casino-seat-1 font-bold">INS: {insured}{}</span></div>"#,
            esc(&after)
        );
    }
    if let Some((text, colour)) = badge {
        let _ = write!(
            out,
            r#"<span data-key="badge" class="text-micro font-bold px-1.5 py-0.5 rounded-full {colour}">{}</span>"#,
            esc(text)
        );
    }
    let payout = num(player, "payout");
    if !str(player, "result").is_empty() && payout > 0 {
        let _ = write!(
            out,
            r#"<span data-key="payout" class="text-micro text-site-success font-bold animate-bounce">+{payout}</span>"#
        );
    }
    out + "</div>"
}

pub fn felt(table: &Table, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let phase = table.phase();
    let dealer = table.store.list("dealerHand");
    let hidden = !matches!(phase, "dealer_turn" | "results" | "payout");
    let ring = if phase == "dealer_turn" { " ring-2 ring-site-accent/50" } else { "" };
    let mut out = format!(
        r#"<div class="flex flex-col items-center gap-3 sm:gap-4"><div class="flex flex-col items-center gap-1 p-2.5 sm:p-3 rounded-site bg-site-bg-subtle border border-site-border min-h-18 sm:min-h-20 w-full transition{ring}"><span class="text-micro sm:text-xs text-site-text-muted font-bold uppercase tracking-wider">{}</span>"#,
        esc(t.s("dealer", "Dealer"))
    );
    if dealer.is_empty() {
        let _ = write!(
            out,
            r#"<span class="text-xs text-site-text-muted">{}</span>"#,
            esc(t.s("waiting-to-deal", "Waiting to deal..."))
        );
    } else {
        out += r#"<div data-key="dealer" class="flex flex-col items-center gap-1"><div class="flex gap-0.5 sm:gap-1">"#;
        for (i, card) in dealer.iter().enumerate() {
            if hidden && i == 1 {
                out += &card_back(false);
            } else {
                let key = format!("{}{}{i}", str(card, "rank"), str(card, "suit"));
                out += &flip_card(card, false, i * 200, time, &esc(&key), FLIP);
            }
        }
        out += "</div>";
        if !hidden && time.live {
            let value = table.store.get("dealerValue");
            let shown = if value.is_null() { format_hand(dealer) } else { int(value).to_string() };
            let settled = (dealer.len() - 1) * 200 + FLIP as usize + 80;
            let _ = write!(
                out,
                r#"<span data-key="value-{}" class="text-xs text-site-text-muted font-mono"{}>{shown}</span>"#,
                dealer.len(),
                settles(time, settled)
            );
        }
        out += "</div>";
    }
    out += "</div>";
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
    let net = |p: &Value| num(&p["sessionStats"], "totalWon") - num(&p["sessionStats"], "totalBet");
    // The felt has put them in the order of their seats by then, as React's does in the store itself.
    let mut players = by_seat(table);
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
        let blackjacks = num(stats, "blackjacks");
        let naturals = if blackjacks > 0 {
            format!(r#"<span class="text-site-accent ml-0.5">({blackjacks} BJ)</span>"#)
        } else {
            String::new()
        };
        let _ = write!(
            rows,
            r#"<tr class="{tone}"><td class="py-1 font-bold truncate max-w-20">{}</td>{}{}{}<td class="text-end py-1 text-site-text-muted" dir="ltr">{}/{}{naturals}</td></tr>"#,
            esc(name),
            coins_cell(num(stats, "totalBet")),
            coins_cell(num(stats, "totalWon")),
            net_cell(net(player)),
            num(stats, "handsWon"),
            num(stats, "handsPlayed"),
        );
    }
    let head = [t.s("player", "Player"), t.s("bet", "Bet"), t.s("won", "Won"), t.s("net", "Net"), t.s("wl", "W/L")];
    stats(table, t.s("session-stats", "Session Stats"), head, &rows)
}
