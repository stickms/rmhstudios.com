//! Blackjack (`BlackjackTable.tsx`, `BlackjackControls.tsx`, `BlackjackSessionStats.tsx`).

use serde_json::{Value, json};
use web_sys::{Element, HtmlInputElement};

use super::cards::{back, countdown, face, ledger, net, seconds, who};
use super::{Spec, Table, act, coins, int, list, said, seated, text};
use crate::browser::dom::find;
use crate::calc::casino::{blackjack_said, card};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::Variant;

pub fn attach() {
    super::table(Spec { id: "blackjack", prefix: "bj", rejoin: true, max_seats: 6, apply, room, act: pressed });
}

fn push(list: &mut Value, item: Value) {
    match list.as_array_mut() {
        Some(list) => list.push(item),
        None => *list = json!([item]),
    }
}

fn apply(t: &mut Value, event: &str, data: &Value) {
    match event {
        "table_state" => t["lastRoundResults"] = Value::Null,
        "betting_phase" => {
            t["phase"] = "betting".into();
            t["roundNumber"] = data["roundNumber"].clone();
            t["bettingCountdown"] = data["countdown"].clone();
            for name in ["lastRoundResults", "dealerValue", "currentTurnUserId", "insuranceTimeout"] {
                t[name] = Value::Null;
            }
            t["dealerHand"] = json!([]);
        }
        "turn" => {
            t["currentTurnUserId"] = data["userId"].clone();
            t["turnTimeout"] = data["timeoutSeconds"].clone();
        }
        "card_dealt" => {
            if data["target"] == "dealer" {
                push(&mut t["dealerHand"], data["card"].clone());
            } else if let Some(players) = t["players"].as_array_mut() {
                for player in players.iter_mut().filter(|p| p["userId"] == data["userId"]) {
                    push(&mut player["hand"], data["card"].clone());
                    player["handValue"] = data["handValue"].clone();
                }
            }
        }
        "dealer_reveal" => {
            t["dealerHand"] = data["dealerHand"].clone();
            t["dealerValue"] = data["dealerValue"].clone();
            t["phase"] = "dealer_turn".into();
        }
        "round_results" => {
            t["phase"] = "results".into();
            t["dealerValue"] = data["dealerValue"].clone();
        }
        "insurance_offer" => {
            t["phase"] = "insurance".into();
            t["insuranceTimeout"] = data["timeoutSeconds"].clone();
        }
        "insurance_resolved" => t["insuranceTimeout"] = Value::Null,
        _ => {}
    }
}

/// A value shown once the last card has turned.
fn after(words: &str, cards: usize, delay: usize) -> String {
    let said = if cards == 0 { String::new() } else { esc(words) };
    format!(r#"<span class="cs-value cs-after" data-k="v{cards}" style="--d:{delay}ms">{said}</span>"#)
}

fn result(result: &str) -> String {
    let t = use_t("c-rmhcoins");
    let (words, class) = match result {
        "win" => (t.s("result-win", "WIN"), "cs-good"),
        "lose" => (t.s("result-lose", "LOSE"), "cs-bad"),
        "push" => (t.s("result-push", "PUSH"), ""),
        "blackjack" => (t.s("result-blackjack", "BLACKJACK!"), "cs-lit"),
        _ => return String::new(),
    };
    format!(r#"<span class="cs-badge {class}">{}</span>"#, esc(words))
}

fn split_hand(hand: &Value, n: usize, active: bool) -> String {
    let t = use_t("c-rmhcoins");
    let cards = list(hand, "hand");
    let mut out = format!(
        r#"<div class="cs-hand"{}><span class="cs-dim">{}</span><span class="cs-cards">"#,
        if active { " data-active" } else { "" },
        esc(&t.with("hand-n", "Hand {{n}}", &[("n", &(n + 2))])),
    );
    for (i, card) in cards.iter().enumerate() {
        out += &face(card, i * 300 + 100, true);
    }
    out += "</span>";
    out += &after(&blackjack_said(cards), cards.len(), cards.len().saturating_sub(1) * 300 + 680);
    if int(hand, "bet") > 0 {
        out += &format!(r#"<span class="cs-sum">{}</span>"#, int(hand, "bet"));
    }
    out += &result(text(hand, "result"));
    if int(hand, "payout") > 0 {
        out += &format!(r#"<b class="cs-good">+{}</b>"#, int(hand, "payout"));
    }
    out + "</div>"
}

fn seat(table: &Table, player: &Value, turn: bool, left: Option<i64>) -> String {
    let t = use_t("c-rmhcoins");
    let id = text(player, "userId");
    let me = table.me(id);
    let split = player["hasSplit"] == true;
    let active = player["activeSplitIndex"].as_i64().unwrap_or(-1);
    let mut out = format!(
        r#"<li class="cs-seat" data-k="{}"{}{}><p class="cs-who">{}{}</p>"#,
        esc(id),
        if turn { " data-turn" } else { "" },
        if me { " data-me" } else { "" },
        who(player, me),
        left.filter(|_| turn).map(seconds).unwrap_or_default(),
    );
    let cards = list(player, "hand");
    if !cards.is_empty() {
        out += &format!(r#"<div class="cs-hand"{}>"#, if split && active == -1 && turn { " data-active" } else { "" });
        if split {
            out += &format!(r#"<span class="cs-dim">{}</span>"#, esc(t.s("hand-1", "Hand 1")));
        }
        out += r#"<span class="cs-cards">"#;
        for (i, card) in cards.iter().enumerate() {
            out += &face(card, i * 300 + 100, true);
        }
        out += "</span>";
        out += &after(&blackjack_said(cards), cards.len(), (cards.len() - 1) * 300 + 680);
        out += "</div>";
    }
    for (n, hand) in list(player, "splitHands").iter().enumerate() {
        out += &split_hand(hand, n, active == n as i64 && turn);
    }
    if int(player, "bet") > 0 {
        out += &format!(r#"<span class="cs-sum">{}</span>"#, int(player, "bet"));
    }
    let insured = int(player, "insuranceBet");
    if insured > 0 {
        let outcome = match text(player, "insuranceResult") {
            "won" => format!(" +{}", insured * 2),
            "lost" => [" ", t.s("insurance-lost", "lost")].concat(),
            _ => String::new(),
        };
        out += &format!(r#"<span class="cs-badge">INS: {insured}{}</span>"#, esc(&outcome));
    }
    let ended = text(player, "result");
    if ended.is_empty() {
        let (words, class) = match text(player, "status") {
            "betting" => (t.s("status-bet-placed", "Bet placed"), "cs-lit"),
            "playing" => (t.s("status-thinking", "Thinking..."), ""),
            "standing" => (t.s("status-stand", "Stand"), ""),
            "busted" => (t.s("status-bust", "Bust!"), "cs-bad"),
            "blackjack" => (t.s("bj-short", "BJ!"), "cs-lit"),
            _ => ("", ""),
        };
        if !words.is_empty() {
            out += &format!(r#"<span class="cs-badge {class}">{}</span>"#, esc(words));
        }
    } else {
        out += &result(ended);
        if int(player, "payout") > 0 {
            out += &format!(r#"<b class="cs-good cs-paid">+{}</b>"#, int(player, "payout"));
        }
    }
    out + "</li>"
}

fn felt(table: &Table, t_state: &Value, left: Option<i64>) -> String {
    let t = use_t("c-rmhcoins");
    let phase = text(t_state, "phase");
    let hidden = !matches!(phase, "dealer_turn" | "results" | "payout");
    let cards = list(t_state, "dealerHand");
    let mut out =
        format!(r#"<div class="cs-bank" data-k="dealer"><h3 class="cs-dim">{}</h3>"#, esc(t.s("dealer", "Dealer")));
    if cards.is_empty() {
        out += &said(t.s("waiting-to-deal", "Waiting to deal..."));
    } else {
        out += r#"<span class="cs-cards">"#;
        for (i, card) in cards.iter().enumerate() {
            out += &if hidden && i == 1 { back(false) } else { face(card, i * 200, false) };
        }
        out += "</span>";
        if !hidden {
            let value = t_state["dealerValue"].as_u64().map_or_else(|| blackjack_said(cards), |v| v.to_string());
            out += &after(&value, cards.len(), (cards.len() - 1) * 200 + 580);
        }
    }
    out += "</div>";
    let players = seated(t_state);
    if players.is_empty() {
        return out + &said(t.s("no-players", "No players at the table yet."));
    }
    out += r#"<ul class="cs-seats" data-k="seats">"#;
    let turn = text(t_state, "currentTurnUserId");
    for player in players {
        out += &seat(table, player, turn == text(player, "userId"), left);
    }
    out + "</ul>"
}

fn controls(table: &Table, state: &Value, t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let players = list(t_state, "players");
    let mine = players.iter().find(|p| table.me(text(p, "userId")));
    let turn = text(t_state, "currentTurnUserId");
    let my_turn = !turn.is_empty() && table.me(turn);
    let phase = text(t_state, "phase");
    let have = coins();
    match phase {
        "idle" | "" => said(t.s("waiting-next-round", "Waiting for the next round to start...")),
        "betting" => {
            let left = table.clock(
                "bet",
                t_state["bettingCountdown"].as_i64().map(|n| format!("{}:{n}", t_state["roundNumber"])),
                int(t_state, "bettingCountdown"),
            );
            let mut out = countdown(left);
            if mine.is_some_and(|p| p["status"] == "betting") {
                let bet = mine.map_or(0, |p| int(p, "bet"));
                let words = t.count(
                    "bet-placed",
                    "Bet placed: {{coins}} coin",
                    "Bet placed: {{coins}} coins",
                    usize::try_from(bet).unwrap_or_default(),
                );
                out += &format!(
                    r#"<p class="cs-said cs-good" data-k="placed">✓ {}</p>{}"#,
                    esc(&words.replace("{{coins}}", &bet.to_string())),
                    said(t.s("waiting-other-players", "Waiting for other players...")),
                );
            } else {
                let value = state["ui"]["bet"].as_str().unwrap_or("5");
                out += &format!(
                    r#"<input name="bet" data-k="bet" class="dep-input" type="number" inputmode="numeric" min="1" aria-label="{}" value="{}"><div class="cs-four" data-k="chips">"#,
                    esc(t.s("field-bet-amount", "Bet amount")),
                    esc(value),
                );
                for amount in [5, 25, 100, 500] {
                    out += &super::button(
                        Variant::Default,
                        "",
                        &format!(r#"data-cs="chip" data-amount="{amount}""#),
                        &amount.to_string(),
                    );
                }
                out += "</div>";
                out += &act("bet", t.s("place-bet", "Place Bet"), Variant::Primary, have < 1);
            }
            out
        }
        "insurance" => {
            let left = table.clock(
                "insurance",
                t_state["insuranceTimeout"].as_i64().map(|n| format!("{}:{n}", t_state["roundNumber"])),
                int(t_state, "insuranceTimeout"),
            );
            let bet = mine.map_or(0, |p| int(p, "bet"));
            let in_round = mine.is_some_and(|p| text(p, "status") != "waiting") && bet > 0;
            if !in_round || mine.is_some_and(|p| p["status"] == "blackjack") {
                let mut out = said(
                    t.s("dealer-ace-insurance-others", "Dealer showing Ace — Insurance offered to other players..."),
                );
                if let Some(left) = left {
                    out += &format!(r#"<p class="cs-said">{}</p>"#, seconds(left));
                }
                return out;
            }
            let cost = bet / 2;
            let words = t.count(
                "insurance-description",
                "Dealer showing Ace. Insurance costs {{cost}} coin (half your bet). Pays 2:1 if dealer has blackjack.",
                "Dealer showing Ace. Insurance costs {{cost}} coins (half your bet). Pays 2:1 if dealer has blackjack.",
                usize::try_from(cost).unwrap_or_default(),
            );
            let mut out = format!(
                r#"<p class="cs-said cs-lit">{}</p>{}"#,
                esc(t.s("insurance-question", "Insurance?")),
                said(&words.replace("{{cost}}", &cost.to_string())),
            );
            if let Some(left) = left {
                let words = t.count(
                    "seconds-remaining",
                    "{{count}}s remaining",
                    "{{count}}s remaining",
                    usize::try_from(left).unwrap_or_default(),
                );
                out += &said(&words);
            }
            if mine.is_some_and(|p| int(p, "insuranceBet") > 0) {
                out +=
                    &format!(r#"<p class="cs-said cs-good">✓ {}</p>"#, esc(t.s("insurance-taken", "Insurance taken!")));
            } else {
                let take = t.with("take-insurance", "Take ({{cost}})", &[("cost", &cost)]);
                out += &format!(
                    r#"<div class="cs-two">{}{}</div>"#,
                    act("insure", &take, Variant::Primary, have < cost),
                    act("decline", t.s("no-thanks", "No Thanks"), Variant::Default, false),
                );
            }
            out
        }
        "player_turns" if my_turn => {
            let split = mine.and_then(|p| {
                let at = usize::try_from(p["activeSplitIndex"].as_i64()?).ok()?;
                (p["hasSplit"] == true).then(|| list(p, "splitHands").get(at))?
            });
            let cards = split.map_or_else(|| mine.map_or(&[][..], |p| list(p, "hand")), |s| list(s, "hand"));
            let bet = split.or(mine).map_or(0, |s| int(s, "bet"));
            let hands = 1 + mine.map_or(0, |p| list(p, "splitHands").len());
            let double = cards.len() == 2 && have >= bet;
            let tens = |c: &Value| card(c).map(|(r, _)| if matches!(r, "J" | "Q" | "K") { "10" } else { r }.to_owned());
            let split = double && hands < 4 && tens(&cards[0]) == tens(&cards[1]);
            let mut out = format!(
                r#"<p class="cs-said cs-lit" role="status">▶ {}</p><div class="cs-two">"#,
                esc(t.s("your-turn", "Your turn!"))
            );
            out += &act("hit", t.s("hit", "Hit"), Variant::Primary, false);
            out += &act("stand", t.s("stand", "Stand"), Variant::Danger, false);
            if double {
                out += &act("double", t.s("double", "Double"), Variant::Default, false);
            }
            if split {
                out += &act("split", t.s("split", "Split"), Variant::Default, false);
            }
            out + "</div>"
        }
        "player_turns" => {
            let name = players.iter().find(|p| text(p, "userId") == turn).map_or("player", |p| text(p, "userName"));
            said(&t.with("waiting-for-player-blackjack-controls", "Waiting for {{name}}...", &[("name", &name)]))
        }
        "dealer_turn" => said(t.s("dealer-drawing", "Dealer is drawing...")),
        "results" => {
            let Some(mine) = mine.filter(|p| !text(p, "result").is_empty()) else {
                return said(t.s("round-complete", "Round complete. Next round starting soon..."));
            };
            let (words, class) = match text(mine, "result") {
                "blackjack" => (t.s("result-blackjack-blackjack-controls", "Blackjack! (3:2)"), "cs-lit"),
                "win" => (t.s("result-win-blackjack-controls", "You win!"), "cs-good"),
                "push" => (t.s("result-push-blackjack-controls", "Push"), ""),
                _ => (t.s("result-lose-blackjack-controls", "You lose"), "cs-bad"),
            };
            let mut out = format!(r#"<p class="cs-verdict {class}" role="status">{}</p>"#, esc(words));
            let paid = int(mine, "payout");
            if paid > 0 {
                out += &said(&t.with("payout-coins", "+{{payout}} coins", &[("payout", &paid)]));
            }
            if int(mine, "insuranceBet") > 0 {
                match text(mine, "insuranceResult") {
                    "won" => out += &said(t.s("insurance-paid-out", "Insurance paid out!")),
                    "lost" => out += &said(t.s("insurance-lost-blackjack-controls", "Insurance lost")),
                    _ => {}
                }
            }
            out + &said(t.s("next-round-soon", "Next round starting soon..."))
        }
        _ => said(t.s("dealing", "Dealing...")),
    }
}

fn stats(table: &Table, state: &Value, t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let number = |p: &Value, name: &str| int(&p["sessionStats"], name);
    let mut players: Vec<&Value> = list(t_state, "players").iter().collect();
    if !players.iter().any(|p| number(p, "handsPlayed") > 0) {
        return String::new();
    }
    players.sort_by_key(|p| number(p, "totalBet") - number(p, "totalWon"));
    let rows: Vec<(bool, [String; 5])> = players
        .iter()
        .map(|p| {
            let me = table.me(text(p, "userId"));
            let name = if me { t.s("you", "You") } else { text(p, "userName") };
            let mut record = format!("{}/{}", number(p, "handsWon"), number(p, "handsPlayed"));
            if number(p, "blackjacks") > 0 {
                record += &format!(" ({} BJ)", number(p, "blackjacks"));
            }
            let cells = [
                format!("<bdi>{}</bdi>", esc(name)),
                number(p, "totalBet").to_string(),
                number(p, "totalWon").to_string(),
                net(number(p, "totalWon") - number(p, "totalBet")),
                record,
            ];
            (me, cells)
        })
        .collect();
    let heads = [t.s("player", "Player"), t.s("bet", "Bet"), t.s("won", "Won"), t.s("net", "Net"), t.s("wl", "W/L")];
    ledger(t.s("session-stats", "Session Stats"), state["ui"]["ledger"] == true, heads, &rows)
}

fn room(table: &Table) -> (String, String) {
    let state = table.state();
    let t_state = &state["t"];
    let turn = (text(t_state, "phase") == "player_turns")
        .then(|| text(t_state, "currentTurnUserId"))
        .filter(|id| !id.is_empty())
        .zip(t_state["turnTimeout"].as_i64());
    // A new player, a new allowance or another card begins the count again.
    let what = turn.map(|(id, seconds)| {
        let cards: usize = list(t_state, "players")
            .iter()
            .filter(|p| text(p, "userId") == id)
            .map(|p| list(p, "hand").len() + list(p, "splitHands").iter().map(|h| list(h, "hand").len()).sum::<usize>())
            .sum();
        format!("{id}:{seconds}:{cards}")
    });
    let left = table.clock("turn", what, turn.map_or(0, |t| t.1));
    let side = controls(table, &state, t_state) + &stats(table, &state, t_state);
    (felt(table, t_state, left), side)
}

fn pressed(table: &Table, what: &str, element: &Element) {
    let field = || find::<HtmlInputElement>(table.root(), "[name=bet]");
    match what {
        "chip" => {
            let amount: i64 = element.get_attribute("data-amount").and_then(|a| a.parse().ok()).unwrap_or_default();
            let amount = amount.min(coins()).to_string();
            if let Some(field) = field() {
                field.set_value(&amount);
            }
            table.change(|s| s["ui"]["bet"] = amount.into());
        }
        "bet" => {
            let typed = field().and_then(|f| f.value().trim().parse::<i64>().ok()).unwrap_or(1);
            table.emit("place_bet", json!({ "amount": typed.min(coins()).max(1) }));
        }
        "hit" => table.emit("hit", Value::Null),
        "stand" => table.emit("stand", Value::Null),
        "double" => table.emit("double_down", Value::Null),
        "split" => table.emit("split", Value::Null),
        "insure" => table.emit("take_insurance", Value::Null),
        "decline" => table.emit("decline_insurance", Value::Null),
        "ledger" => table.change(|s| s["ui"]["ledger"] = (s["ui"]["ledger"] != true).into()),
        _ => {}
    }
}
