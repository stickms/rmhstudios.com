//! Baccarat (`BaccaratTable.tsx`, `BaccaratControls.tsx`).

use serde_json::{Value, json};
use web_sys::Element;

use super::cards::{back, countdown, face, who};
use super::{Spec, Table, button, coins, int, list, said, seated, text};
use crate::calc::casino::baccarat_value;
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::Variant;

pub fn attach() {
    super::table(Spec { id: "baccarat", prefix: "bacc", rejoin: true, max_seats: 10, apply, room, act: pressed });
}

/// Every bet: its name on the wire, on the button and on a seat, and what it pays.
const BETS: [(&str, &str, &str, &str); 7] = [
    ("player", "Player", "P", "1:1"),
    ("banker", "Banker", "B", "1:1*"),
    ("tie", "Tie", "T", "8:1"),
    ("playerPair", "P Pair", "PP", "11:1"),
    ("bankerPair", "B Pair", "BP", "11:1"),
    ("playerDragon", "P Dragon", "PD", "Var"),
    ("bankerDragon", "B Dragon", "BD", "Var"),
];

fn apply(t: &mut Value, event: &str, data: &Value) {
    match event {
        "betting_phase" => {
            t["phase"] = "betting".into();
            t["roundNumber"] = data["roundNumber"].clone();
            t["bettingCountdown"] = data["countdown"].clone();
            t["playerHand"] = json!([]);
            t["bankerHand"] = json!([]);
            t["lastResult"] = Value::Null;
            t["bets"] = Value::Null;
        }
        "card_reveal" => {
            t["phase"] = if data["cardIndex"].as_u64().unwrap_or_default() <= 1 { "dealing" } else { "drawing" }.into();
            let hand = if data["target"] == "player" { "playerHand" } else { "bankerHand" };
            let mut cards = list(t, hand).to_vec();
            cards.push(data["card"].clone());
            t[hand] = cards.into();
        }
        "round_result" => {
            t["phase"] = "results".into();
            t["lastResult"] = data.clone();
            t["playerHand"] = data["playerHand"].clone();
            t["bankerHand"] = data["bankerHand"].clone();
            let mut history = list(t, "history").to_vec();
            history.push(data["result"].clone());
            t["history"] = history.into();
        }
        _ => {}
    }
}

fn winner(result: &str) -> Option<(&'static str, &'static str)> {
    let t = use_t("c-rmhcoins");
    match result {
        "player" => Some((t.s("player-wins", "Player Wins!"), "cs-bad")),
        "banker" => Some((t.s("banker-wins", "Banker Wins!"), "cs-blue")),
        "tie" => Some((t.s("tie", "Tie!"), "cs-good")),
        _ => None,
    }
}

fn hand(t_state: &Value, name: &str, label: &str, show: bool) -> String {
    let t = use_t("c-rmhcoins");
    let cards = list(t_state, name);
    let mut out = format!(
        r#"<div class="cs-side-hand" data-k="{name}"><h3 class="cs-dim">{}</h3><span class="cs-cards">"#,
        esc(label)
    );
    if cards.is_empty() {
        out += &back(false);
        out += &back(false);
    }
    for card in cards {
        out += &face(card, 60, false);
    }
    out += "</span>";
    if show && !cards.is_empty() {
        let value = baccarat_value(cards);
        out +=
            &format!(r#"<span class="cs-point cs-after" data-k="v{}" style="--d:720ms">{value}</span>"#, cards.len());
        if cards.len() == 2 && value >= 8 {
            out += &format!(r#"<span class="cs-badge cs-lit">{}</span>"#, esc(t.s("natural", "Natural")));
        }
    }
    out + "</div>"
}

fn history(t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let history = list(t_state, "history");
    let Some(last) = history.last() else { return String::new() };
    let mut out = String::from(r#"<div class="cs-history" data-k="history"><ol class="cs-wrap">"#);
    for result in &history[history.len().saturating_sub(30)..] {
        let name = result.as_str().unwrap_or_default();
        let (letter, title) = match name {
            "player" => ("P", "Player"),
            "banker" => ("B", "Banker"),
            _ => ("T", "Tie"),
        };
        out += &format!(r#"<li class="cs-road" data-r="{letter}" title="{title}">{letter}</li>"#);
    }
    let count = |of: &str| history.iter().filter(|r| *r == of).count();
    out += &format!(r#"</ol><p class="cs-said">P: {} · B: {} · T: {}"#, count("player"), count("banker"), count("tie"));
    let streak = history.iter().rev().take_while(|&r| r == last).count();
    if streak > 1 {
        out += &format!(" · {}", esc(&t.count("streak", "Streak: {{count}}", "Streak: {{count}}", streak)));
    }
    out + "</p></div>"
}

fn felt(table: &Table, t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let phase = text(t_state, "phase");
    let mut out = String::new();
    if phase == "results"
        && let Some((words, class)) = winner(text(&t_state["lastResult"], "result"))
    {
        out += &format!(r#"<p class="cs-verdict {class}" data-k="won" role="status">{}</p>"#, esc(words));
    }
    if phase == "dealing" {
        out += &said(t.s("dealing", "Dealing..."));
    } else if phase == "drawing" {
        out += &said(t.s("drawing-third-card", "Drawing third card..."));
    }
    let show = matches!(phase, "dealing" | "drawing" | "results");
    out += &format!(
        r#"<div class="cs-bank cs-duel" data-k="hands">{}<span class="cs-dim">{}</span>{}</div>"#,
        hand(t_state, "playerHand", t.s("player", "Player"), show),
        esc(t.s("vs", "VS")),
        hand(t_state, "bankerHand", t.s("banker", "Banker"), show),
    );
    let betting: Vec<&Value> = seated(t_state).into_iter().filter(|p| int(p, "totalBetThisRound") > 0).collect();
    if !betting.is_empty() {
        out += &format!(
            r#"<h3 class="cs-dim" data-k="laid">{}</h3><ul class="cs-seats" data-k="seats">"#,
            esc(t.s("bets-at-table", "Bets at Table"))
        );
        for player in betting {
            let id = text(player, "userId");
            let me = table.me(id);
            out += &format!(
                r#"<li class="cs-seat" data-k="{}"{}><p class="cs-who">{}<span class="cs-sum">{}</span></p><p class="cs-wrap">"#,
                esc(id),
                if me { " data-me" } else { "" },
                who(player, me),
                int(player, "totalBetThisRound"),
            );
            for (kind, _, short, _) in BETS {
                let amount = int(&player["bets"], kind);
                if amount > 0 {
                    out += &format!(r#"<span class="cs-badge">{short} {amount}</span>"#);
                }
            }
            out += "</p></li>";
        }
        out += "</ul>";
    }
    out + &history(t_state)
}

fn laid(t_state: &Value) -> i64 {
    BETS.iter().map(|b| int(&t_state["bets"], b.0)).sum()
}

fn controls(table: &Table, state: &Value, t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let total = laid(t_state);
    match text(t_state, "phase") {
        "idle" | "" => said(t.s("waiting-next-round-baccarat-controls", "Waiting for the next round...")),
        "betting" => {
            let chip = state["ui"]["chip"].as_i64().unwrap_or(5);
            let left = table.clock(
                "bet",
                t_state["bettingCountdown"].as_i64().map(|n| format!("{}:{n}", t_state["roundNumber"])),
                int(t_state, "bettingCountdown"),
            );
            let short = if coins() - total < chip { " disabled" } else { "" };
            let mut out = countdown(left) + r#"<div class="cs-three" data-k="main">"#;
            for (n, (kind, label, _, pays)) in BETS.iter().enumerate() {
                if n == 3 {
                    out += &format!(
                        r#"</div><p class="cs-said" data-k="note">{}</p><div class="cs-two" data-k="side">"#,
                        esc(t.s("no-commission-note", "No commission · Banker win on 6 pays ½"))
                    );
                }
                out += &format!(
                    r#"<button type="button" class="cs-spot" data-cs="lay" data-bet="{kind}"{short}><b>{label}</b><span>{pays}</span></button>"#
                );
            }
            out += &format!(
                r#"</div><div class="cs-chips" role="group" aria-label="{}" data-k="chips"><span class="cs-dim">{}</span>"#,
                esc(t.s("chip-label", "Chip:")),
                esc(t.s("chip-label", "Chip:"))
            );
            for amount in [5, 25, 100, 500] {
                out += &format!(
                    r#"<button type="button" class="cs-chip" data-cs="chip" data-amount="{amount}" aria-pressed="{}">{amount}</button>"#,
                    chip == amount
                );
            }
            out += "</div>";
            if total > 0 {
                out += &format!(
                    r#"<div class="cs-laid" data-k="mine"><p class="cs-said">{} <b class="cs-sum">{total}</b></p><p class="cs-wrap">"#,
                    esc(t.s("your-bets-this-round", "Your bets this round:"))
                );
                for (kind, ..) in BETS {
                    let amount = int(&t_state["bets"], kind);
                    if amount > 0 {
                        out += &format!(r#"<span class="cs-badge">{kind}: {amount}</span>"#);
                    }
                }
                out += "</p>";
                out +=
                    &button(Variant::Danger, "", r#"data-cs="clear""#, &esc(t.s("clear-all-bets", "Clear All Bets")));
                out += "</div>";
            }
            out
        }
        "dealing" | "drawing" => said(t.s("dealing-cards", "Dealing cards...")),
        "results" => {
            let mine = list(t_state, "players").iter().find(|p| table.me(text(p, "userId")));
            let payout = mine.map_or(0, |p| int(p, "lastPayout"));
            let result = &t_state["lastResult"];
            let mut out = String::new();
            if let Some((words, class)) = winner(text(result, "result")) {
                out += &format!(r#"<p class="cs-verdict {class}">{}</p>"#, esc(words));
            }
            if result["isNatural"] == true {
                out += &said(t.s("natural-baccarat-controls", "Natural!"));
            }
            if payout > 0 {
                out += &said(&t.with("payout-positive", "+{{payout}} coins", &[("payout", &payout)]));
            }
            if total > 0 && payout == 0 {
                out += &said(&t.with("payout-negative", "-{{totalBet}} coins", &[("totalBet", &total)]));
            }
            out + &said(t.s("next-round-soon", "Next round starting soon..."))
        }
        _ => said(t.s("dealing", "Dealing...")),
    }
}

fn room(table: &Table) -> (String, String) {
    let state = table.state();
    let t_state = &state["t"];
    (felt(table, t_state), controls(table, &state, t_state))
}

fn pressed(table: &Table, what: &str, element: &Element) {
    match what {
        "chip" => {
            if let Some(amount) = element.get_attribute("data-amount").and_then(|a| a.parse::<i64>().ok()) {
                table.change(|s| s["ui"]["chip"] = amount.into());
            }
        }
        "lay" => {
            let Some(kind) = element.get_attribute("data-bet") else { return };
            let (chip, total, before) = {
                let state = table.state();
                let t_state = &state["t"];
                (state["ui"]["chip"].as_i64().unwrap_or(5), laid(t_state), int(&t_state["bets"], &kind))
            };
            let amount = chip.min(coins() - total);
            if amount <= 0 {
                return;
            }
            table.change(|s| s["t"]["bets"][kind.as_str()] = (before + amount).into());
            table.emit("place_bet", json!({ "type": kind, "amount": amount }));
        }
        "clear" => {
            if laid(&table.state()["t"]) <= 0 {
                return;
            }
            table.change(|s| s["t"]["bets"] = Value::Null);
            table.emit("clear_bets", Value::Null);
        }
        _ => {}
    }
}
