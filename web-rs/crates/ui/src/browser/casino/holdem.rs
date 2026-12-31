//! Texas Hold'em (`HoldemTable.tsx`, `HoldemControls.tsx`, `HoldemSessionStats.tsx`).

use serde_json::{Value, json};
use web_sys::{Element, HtmlInputElement};

use super::cards::{back, face, ledger, net, seconds, who};
use super::{Spec, Table, act, button, int, list, said, seated, text};
use crate::browser::dom::find;
use crate::calc::casino::{hand_name, rank_label};
use crate::calc::flaps::flaps;
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::Variant;

pub fn attach() {
    super::table(Spec { id: "holdem", prefix: "holdem", rejoin: false, max_seats: 6, apply, room, act: pressed });
}

fn apply(t: &mut Value, event: &str, data: &Value) {
    match event {
        "table_state" => t["resultsCountdown"] = data["resultsCountdown"].clone(),
        "new_hand" => {
            t["handNumber"] = data["handNumber"].clone();
            t["communityCards"] = json!([]);
            t["pot"] = 0.into();
            t["lastHandResults"] = Value::Null;
        }
        "turn" => {
            t["currentTurnUserId"] = data["userId"].clone();
            t["turnTimeout"] = data["timeoutSeconds"].clone();
        }
        "community_cards" => {
            t["communityCards"] = data["communityCards"].clone();
            t["phase"] = data["phase"].clone();
        }
        "hand_result" => {
            t["phase"] = "results".into();
            t["lastHandResults"] = data["results"].clone();
        }
        _ => {}
    }
    // Which of one's cards are shown is a matter of one hand's results.
    if t["phase"] != "results" {
        t["show"] = Value::Null;
    }
}

fn action(name: &str) -> (&'static str, &'static str) {
    let t = use_t("c-rmhcoins");
    match name {
        "fold" => (t.s("action-fold", "Fold"), "cs-dim"),
        "check" => (t.s("action-check", "Check"), ""),
        "call" => (t.s("action-call", "Call"), "cs-good"),
        "raise" => (t.s("action-raise", "Raise"), "cs-lit"),
        "all_in" => (t.s("action-all-in", "ALL IN"), "cs-bad"),
        _ => ("", ""),
    }
}

fn seat(table: &Table, player: &Value, turn: bool, left: Option<i64>) -> String {
    let t = use_t("c-rmhcoins");
    let id = text(player, "userId");
    let me = table.me(id);
    let folded = player["folded"] == true;
    let out_of_it = player["sittingOut"] == true;
    let mut out = format!(
        r#"<li class="cs-seat" data-k="{}"{}{}{}><p class="cs-who">{}"#,
        esc(id),
        if turn { " data-turn" } else { "" },
        if me { " data-me" } else { "" },
        if folded || out_of_it { " data-out" } else { "" },
        who(player, me),
    );
    for (name, mark) in [("isDealer", "D"), ("isSmallBlind", "SB"), ("isBigBlind", "BB")] {
        if player[name] == true {
            out += &format!(r#"<span class="cs-badge">{mark}</span>"#);
        }
    }
    out += &left.filter(|_| turn).map(seconds).unwrap_or_default();
    out += r#"</p><span class="cs-cards">"#;
    let hole = list(player, "holeCards");
    if !player["holeCards"].is_null() {
        for (i, card) in hole.iter().enumerate() {
            out += &face(card, i * 400, true);
        }
    } else if !folded && !out_of_it {
        out += &back(true);
        out += &back(true);
    }
    out += &format!(r#"</span><span class="cs-sum">{}</span>"#, int(player, "totalChips"));
    let bet = int(player, "currentBet");
    if bet > 0 {
        let words = t.with("bet-amount-holdem-table", "Bet: {{amount}}", &[("amount", &bet)]);
        out += &format!(r#"<span class="cs-badge cs-lit">{}</span>"#, esc(&words));
    }
    let (word, class) = action(text(player, "lastAction"));
    if !word.is_empty() && !folded {
        out += &format!(r#"<span class="cs-badge {class}">{}</span>"#, esc(word));
    }
    if out_of_it {
        out += &format!(r#"<span class="cs-badge">{}</span>"#, esc(t.s("sitting-out", "Sitting Out")));
    } else if folded {
        out += &format!(r#"<span class="cs-badge">{}</span>"#, esc(t.s("folded", "Folded")));
    }
    if player["allIn"] == true {
        out += &format!(r#"<span class="cs-badge cs-bad">{}</span>"#, esc(t.s("action-all-in", "ALL IN")));
    }
    out + "</li>"
}

fn felt(table: &Table, t_state: &Value, left: Option<i64>) -> String {
    let t = use_t("c-rmhcoins");
    let phase = text(t_state, "phase");
    let mut out = String::new();
    let pot = int(t_state, "pot");
    if pot > 0 {
        out += &format!(
            r#"<p class="cs-pot" data-k="pot{pot}"><span class="sr-only">{pot}</span><span class="cs-huge" aria-hidden="true">{}</span></p>"#,
            flaps(&pot.to_string())
        );
    }
    out += r#"<div class="cs-bank" data-k="board">"#;
    let community = list(t_state, "communityCards");
    if community.is_empty() {
        out += &said(if phase == "waiting" || phase.is_empty() {
            t.s("waiting-for-players", "Waiting for players...")
        } else {
            t.s("cards-will-appear", "Cards will appear here")
        });
    } else {
        out += r#"<span class="cs-cards">"#;
        for (i, card) in community.iter().enumerate() {
            out += &face(card, i * 500, false);
        }
        out += "</span>";
    }
    out += "</div>";
    let players = seated(t_state);
    if phase == "results" && !t_state["lastHandResults"].is_null() {
        out += r#"<ul class="cs-results" data-k="results">"#;
        for r in list(t_state, "lastHandResults") {
            let gain = int(r, "netGain");
            if gain == 0 && int(r, "payout") == 0 {
                continue;
            }
            let id = text(r, "userId");
            let name = if table.me(id) {
                t.s("you", "You")
            } else {
                players.iter().find(|p| text(p, "userId") == id).map_or("", |p| text(p, "userName"))
            };
            out += &format!("<li><bdi>{}</bdi> ", esc(name));
            out += &if gain == 0 { esc(t.s("broke-even", "broke even")) } else { net(gain) };
            let rank = rank_label(text(r, "handRank"));
            if !rank.is_empty() {
                out += &format!(" · {rank}");
            }
            out += "</li>";
        }
        out += "</ul>";
    }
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

fn mine_rank(mine: Option<&Value>, t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let community = list(t_state, "communityCards");
    let hole = mine.map_or(&[][..], |p| list(p, "holeCards"));
    if community.len() < 3 || hole.iter().filter(|c| !c.is_null()).count() < 2 {
        return String::new();
    }
    let cards: Vec<Value> = hole.iter().chain(community).cloned().collect();
    match hand_name(&cards) {
        Some(name) => format!(r#"<p class="cs-said">{} <b>{name}</b></p>"#, esc(t.s("your-hand", "Your hand:"))),
        None => String::new(),
    }
}

fn controls(table: &Table, t_state: &Value, room: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let players = list(t_state, "players");
    let mine = players.iter().find(|p| table.me(text(p, "userId")));
    let turn = text(t_state, "currentTurnUserId");
    let phase = text(t_state, "phase");
    let number = |name: &str| mine.map_or(0, |p| int(p, name));
    let out_of_it = mine.is_none_or(|p| p["sittingOut"] == true);
    let folded = mine.is_some_and(|p| p["folded"] == true);
    let chips = number("totalChips");
    let buy = int(room, "buyIn");
    let busted = mine.is_some() && chips == 0 && out_of_it;
    let rebuy = || {
        let words = t.count(
            "rebuy-coins",
            "Rebuy ({{count}} coin)",
            "Rebuy ({{count}} coins)",
            usize::try_from(buy).unwrap_or_default(),
        );
        act("rebuy", &words, Variant::Primary, false)
    };
    let broke = |tail: &str| {
        format!(
            r#"<p class="cs-said cs-bad">{}</p><p class="cs-said">{} <b>{buy}</b> {}.</p>"#,
            esc(t.s("out-of-chips", "You're out of chips!")),
            esc(t.s("buy-back-in-for", "Buy back in for")),
            esc(tail),
        )
    };
    let sit = if mine.is_some() && out_of_it && !busted {
        act("sit_in", t.s("sit-in", "Sit In"), Variant::Primary, false)
    } else if mine.is_some() && !out_of_it && matches!(phase, "waiting" | "results") {
        act("sit_out", t.s("sit-out", "Sit Out"), Variant::Default, false)
    } else {
        String::new()
    };
    match phase {
        "waiting" | "" => {
            let mut out = if busted {
                broke(t.s("coins", "coins")) + &rebuy()
            } else if out_of_it {
                said(t.s("sit-in-to-play", "Sit in to start playing!")) + &sit
            } else {
                said(t.s("waiting-for-players-holdem-controls", "Waiting for more players to sit in...")) + &sit
            };
            out += &format!(
                r#"<p class="cs-said">{} <b>{buy}</b> {}"#,
                esc(t.s("buy-in-label", "Buy-in:")),
                esc(t.s("coins", "coins"))
            );
            let code = text(room, "joinCode");
            if !code.is_empty() {
                out += &format!(r#" · {} <b dir="ltr">{}</b>"#, esc(t.s("code-label", "Code:")), esc(code));
            }
            out + "</p>"
        }
        "results" => {
            let left = table.clock(
                "results",
                t_state["resultsCountdown"]
                    .as_i64()
                    .filter(|&n| n > 0)
                    .map(|n| format!("{}:{n}", t_state["handNumber"])),
                int(t_state, "resultsCountdown"),
            );
            let mut out = String::new();
            if let Some(left) = left.filter(|&n| n > 0) {
                out += &format!(
                    r#"<p class="cs-said">{} <b dir="ltr">{left}s</b></p>"#,
                    esc(t.s("next-hand-in", "Next hand in"))
                );
            }
            if busted {
                return out + &broke(t.s("coins-to-keep-playing", "coins to keep playing")) + &rebuy();
            }
            if mine.is_some_and(|p| list(p, "holeCards").len() == 2) && !out_of_it && !folded {
                let shows = |n: usize| t_state["show"][n] == true;
                out += &format!(r#"{}<div class="cs-three">"#, said(t.s("show-your-cards", "Show your cards?")));
                for (which, words, on) in [
                    ("0", t.s("card-1", "Card 1"), shows(0)),
                    ("1", t.s("card-2", "Card 2"), shows(1)),
                    ("both", t.s("both", "Both"), shows(0) && shows(1)),
                ] {
                    out += &button(
                        Variant::Default,
                        "",
                        &format!(r#"data-cs="show" data-card="{which}" aria-pressed="{on}""#),
                        &esc(words),
                    );
                }
                out += "</div>";
            }
            out + &sit
        }
        _ if out_of_it => {
            if busted {
                broke(t.s("coins-to-keep-playing", "coins to keep playing")) + &rebuy()
            } else {
                said(t.s("you-are-sitting-out", "You are sitting out.")) + &sit
            }
        }
        _ if mine.is_none() || !table.me(turn) || folded => {
            let other = players.iter().find(|p| text(p, "userId") == turn);
            let mut out = if folded {
                said(t.s("you-folded", "You folded this hand."))
            } else if let Some(other) = other {
                format!(
                    r#"<p class="cs-said">{} <b><bdi>{}</bdi></b>...</p>"#,
                    esc(t.s("waiting-for-player", "Waiting for")),
                    esc(text(other, "userName"))
                )
            } else {
                said(t.s("dealing", "Dealing..."))
            };
            out += &mine_rank(mine, t_state);
            out
        }
        _ => {
            let (current, raise_by, pot) = (int(t_state, "currentBet"), int(t_state, "minRaise"), int(t_state, "pot"));
            let own = number("currentBet");
            let to_call = current - own;
            let least = current + raise_by;
            let mut out = format!(
                r#"<p class="cs-said cs-lit" role="status">▶ {}</p><p class="cs-said">{} <b>{chips}</b>"#,
                esc(t.s("your-turn", "Your turn!")),
                esc(t.s("your-chips", "Your chips:"))
            );
            if to_call > 0 {
                out += &format!(" | {} <b>{}</b>", esc(t.s("to-call", "To call:")), to_call.min(chips));
            }
            out += r#"</p><div class="cs-three">"#;
            out += &act("fold", t.s("fold", "Fold"), Variant::Default, false);
            out += &if to_call <= 0 {
                act("check", t.s("check", "Check"), Variant::Primary, false)
            } else {
                let words = format!("{} {}", t.s("call", "Call"), to_call.min(chips));
                act("call", &words, Variant::Primary, false)
            };
            out += &act("all_in", t.s("all-in", "All In"), Variant::Danger, false);
            out += "</div>";
            if chips > to_call {
                out += r#"<div class="cs-wrap" data-k="sizes">"#;
                let sizes =
                    [("¼ Pot", pot / 4), ("½ Pot", pot / 2), ("¾ Pot", pot * 3 / 4), ("Pot", pot), ("2×", pot * 2)]
                        .into_iter()
                        .filter(|&(_, v)| v >= least && v < chips + own)
                        .chain([("Min", least)]);
                for (label, value) in sizes {
                    out += &button(Variant::Default, "", &format!(r#"data-cs="size" data-amount="{value}""#), label);
                }
                let hint = t.with("min-raise-placeholder", "Min {{min}}", &[("min", &least)]);
                out += &format!(
                    r#"</div><div class="cs-line" data-k="raise"><input name="raise" class="dep-input" type="number" inputmode="numeric" min="{least}" max="{}" aria-label="{}" placeholder="{}">{}</div>"#,
                    chips + own,
                    esc(t.s("field-raise-amount", "Raise amount")),
                    esc(&hint),
                    act("raise", t.s("raise", "Raise"), Variant::Default, false),
                );
            }
            out + &mine_rank(mine, t_state)
        }
    }
}

fn stats(table: &Table, t_state: &Value, open: bool) -> String {
    let t = use_t("c-rmhcoins");
    let number = |p: &Value, name: &str| int(&p["sessionStats"], name);
    let gain = |p: &Value| int(p, "totalChips") - number(p, "totalBuyIn");
    let mut players: Vec<&Value> = list(t_state, "players").iter().collect();
    if !players.iter().any(|p| number(p, "handsPlayed") > 0) {
        return String::new();
    }
    players.sort_by_key(|p| -gain(p));
    let rows: Vec<(bool, [String; 5])> = players
        .iter()
        .map(|p| {
            let me = table.me(text(p, "userId"));
            let name = if me { t.s("you", "You") } else { text(p, "userName") };
            let mut who = format!("<bdi>{}</bdi>", esc(name));
            if p["sittingOut"] == true {
                who += &format!(" <span>{}</span>", esc(t.s("sitting-out-holdem-session-stats", "(out)")));
            }
            let cells = [
                who,
                number(p, "totalBuyIn").to_string(),
                int(p, "totalChips").to_string(),
                net(gain(p)),
                format!("{}/{}", number(p, "handsWon"), number(p, "handsPlayed")),
            ];
            (me, cells)
        })
        .collect();
    let heads = [
        t.s("col-player", "Player"),
        t.s("col-buy-in", "Buy-in"),
        t.s("col-stack", "Stack"),
        t.s("col-net", "Net"),
        t.s("col-wl", "W/L"),
    ];
    ledger(t.s("session-ledger", "Session Ledger"), open, heads, &rows)
}

fn room(table: &Table) -> (String, String) {
    let state = table.state();
    let t_state = &state["t"];
    let turn = (!matches!(text(t_state, "phase"), "results" | "showdown" | "waiting" | ""))
        .then(|| text(t_state, "currentTurnUserId"))
        .filter(|id| !id.is_empty())
        .zip(t_state["turnTimeout"].as_i64());
    let what = turn.map(|(id, seconds)| {
        format!("{}:{}:{id}:{seconds}:{}", t_state["handNumber"], text(t_state, "phase"), t_state["currentBet"])
    });
    let left = table.clock("turn", what, turn.map_or(0, |t| t.1));
    let side = controls(table, t_state, &state["room"]) + &stats(table, t_state, state["ui"]["ledger"] == true);
    (felt(table, t_state, left), side)
}

fn pressed(table: &Table, what: &str, element: &Element) {
    let field = || find::<HtmlInputElement>(table.root(), "[name=raise]");
    match what {
        "size" => {
            if let (Some(field), Some(amount)) = (field(), element.get_attribute("data-amount")) {
                field.set_value(&amount);
            }
        }
        "raise" => {
            let typed = field().and_then(|f| f.value().trim().parse::<i64>().ok()).filter(|&n| n != 0);
            let least = {
                let state = table.state();
                int(&state["t"], "currentBet") + int(&state["t"], "minRaise")
            };
            table.emit("raise", json!({ "amount": typed.unwrap_or(least) }));
            table.clear("raise");
        }
        "show" => {
            let which = element.get_attribute("data-card").unwrap_or_default();
            let mut show = {
                let state = table.state();
                [state["t"]["show"][0] == true, state["t"]["show"][1] == true]
            };
            match which.as_str() {
                "0" => show[0] = !show[0],
                "1" => show[1] = !show[1],
                _ => show = [!(show[0] && show[1]); 2],
            }
            table.change(|s| s["t"]["show"] = json!(show));
            let indices: Vec<u8> = (0..2u8).filter(|&i| show[usize::from(i)]).collect();
            table.emit("show_cards", json!({ "indices": indices }));
        }
        "ledger" => table.change(|s| s["ui"]["ledger"] = (s["ui"]["ledger"] != true).into()),
        "fold" | "check" | "call" | "all_in" | "sit_in" | "sit_out" | "rebuy" => table.emit(what, Value::Null),
        _ => {}
    }
}
