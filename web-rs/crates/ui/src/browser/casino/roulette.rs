//! Roulette (`RouletteTable.tsx`, `RouletteControls.tsx`): the American board, its inside bets on the lines between
//! numbers, and a wheel laid flat that runs to the server's number.

use serde_json::{Value, json};
use web_sys::Element;

use super::cards::{countdown, who};
use super::{Spec, Table, button, coins, int, list, said, seated, text};
use crate::calc::casino::{DOUBLE_ZERO, WHEEL, number_colour, number_label, outside};
use crate::calc::flaps::flaps;
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::Variant;

pub fn attach() {
    super::table(Spec { id: "roulette", prefix: "rl", rejoin: true, max_seats: 10, apply, room, act: pressed });
}

const CHIPS: [i64; 5] = [1, 5, 25, 100, 500];

fn apply(t: &mut Value, event: &str, data: &Value) {
    match event {
        "table_state" => t["spin"] = data["lastResult"].clone(),
        "betting_phase" => {
            t["phase"] = "betting".into();
            t["roundNumber"] = data["roundNumber"].clone();
            t["bettingCountdown"] = data["countdown"].clone();
            t["lastRoundResult"] = Value::Null;
            t["staged"] = Value::Null;
        }
        "spin_result" => {
            t["phase"] = "spinning".into();
            t["spin"] = data["result"].clone();
        }
        "round_result" => {
            t["phase"] = "results".into();
            t["lastRoundResult"] = data.clone();
            let mut history = list(t, "history").to_vec();
            history.push(data["result"].clone());
            t["history"] = history.into();
        }
        _ => {}
    }
}

/// A bet's name among the chips: its kind and its numbers in order.
fn key(kind: &str, numbers: &[i64]) -> String {
    let mut numbers = numbers.to_vec();
    numbers.sort_unstable();
    let numbers: Vec<String> = numbers.iter().map(i64::to_string).collect();
    [kind, ":", &numbers.join(",")].concat()
}

fn numbers(bet: &Value) -> Vec<i64> {
    list(bet, "numbers").iter().filter_map(Value::as_i64).collect()
}

struct Board<'a> {
    bets: &'a [Value],
    open: bool,
    winner: Option<i64>,
}

impl Board<'_> {
    fn laid(&self, kind: &str, on: &[i64]) -> i64 {
        let asked = key(kind, on);
        self.bets.iter().filter(|b| key(text(b, "type"), &numbers(b)) == asked).map(|b| int(b, "amount")).sum()
    }

    /// A place on the board: a button that lays the chosen chip on `on`.
    fn spot(&self, class: &str, kind: &str, on: &[i64], label: &str, name: &str) -> String {
        let amount = self.laid(kind, on);
        let chip = if amount > 0 { format!(r#"<span class="cs-laid-chip">{amount}</span>"#) } else { String::new() };
        let off = if self.open { "" } else { " disabled" };
        let list: Vec<String> = on.iter().map(i64::to_string).collect();
        let name = if name.is_empty() {
            String::new()
        } else {
            let sum = if amount > 0 { format!(", {amount}") } else { String::new() };
            format!(r#" aria-label="{name}{sum}" title="{name}""#)
        };
        format!(
            r#"<button type="button" class="{class}" data-k="{kind}{}" data-cs="spot" data-bet="{kind}" data-on="{}"{name}{off}>{label}{chip}</button>"#,
            list.join("-"),
            list.join(",")
        )
    }

    fn number(&self, n: i64) -> String {
        let won = if self.winner == Some(n) { " cs-win" } else { "" };
        let class = format!("cs-num cs-{}{won}", number_colour(n));
        let label = if won.is_empty() { number_label(n) } else { ["★ ", &number_label(n)].concat() };
        self.spot(&class, "straight", &[n], &label, "")
    }

    fn draw(&self) -> String {
        let t = use_t("c-rmhcoins");
        let mut out = String::from(r#"<div class="cs-table-board" data-k="board" dir="ltr"><div class="cs-two">"#);
        out += &self.number(0);
        out += &self.number(DOUBLE_ZERO);
        out += "</div>";
        if self.open {
            let words = esc(t.s("top-line-bet", "Top Line (0, 00, 1-3) 6:1"));
            out += &self.spot("cs-outside", "topline", &[0, DOUBLE_ZERO, 1, 2, 3], &words, "");
        }
        out += r#"<div class="cs-grid">"#;
        for row in 0..12i64 {
            for column in 0..3i64 {
                let n = row * 3 + column + 1;
                let (right, below) = (column < 2, row < 11);
                out += &format!(r#"<div class="cs-cell" data-k="c{n}">"#);
                out += &self.number(n);
                if self.open {
                    let mut dot = |at: &str, kind: &str, on: &[i64], name: String| {
                        out += &self.spot(&["cs-dot--", at].concat(), kind, on, "", &name);
                    };
                    if right {
                        dot("r", "split", &[n, n + 1], format!("Split {n}/{}", n + 1));
                    }
                    if below {
                        dot("b", "split", &[n, n + 3], format!("Split {n}/{}", n + 3));
                    }
                    if right && below {
                        dot(
                            "c",
                            "corner",
                            &[n, n + 1, n + 3, n + 4],
                            format!("Corner {n}/{}/{}/{}", n + 1, n + 3, n + 4),
                        );
                    }
                    if column == 0 {
                        dot("s", "street", &[n, n + 1, n + 2], format!("Street {n}-{}", n + 2));
                        if below {
                            dot("l", "line", &[n, n + 1, n + 2, n + 3, n + 4, n + 5], format!("Line {n}-{}", n + 5));
                        }
                    }
                }
                out += "</div>";
            }
        }
        out += r#"</div><div class="cs-three">"#;
        for (i, kind) in ["column1", "column2", "column3"].into_iter().enumerate() {
            let words = t.with("col-n", "Col {{col}}", &[("col", &(i + 1))]);
            out += &self.spot("cs-outside", kind, &outside(kind), &esc(&words), "");
        }
        for (kind, words) in [
            ("dozen1", t.s("dozen-1st", "1st 12")),
            ("dozen2", t.s("dozen-2nd", "2nd 12")),
            ("dozen3", t.s("dozen-3rd", "3rd 12")),
            ("low", t.s("outside-low", "1-18")),
            ("even", t.s("outside-even", "Even")),
            ("red", t.s("outside-red", "Red")),
            ("black", t.s("outside-black", "Black")),
            ("odd", t.s("outside-odd", "Odd")),
            ("high", t.s("outside-high", "19-36")),
        ] {
            let class = match kind {
                "red" => "cs-outside cs-red",
                "black" => "cs-outside cs-black",
                _ => "cs-outside",
            };
            out += &self.spot(class, kind, &outside(kind), &esc(words), "");
        }
        out + "</div></div>"
    }
}

/// The wheel as a strip: six turns of it, stopping on the number in the fifth.
fn wheel(result: i64, round: &Value) -> String {
    let at = WHEEL.iter().position(|&n| n == result).unwrap_or_default() + WHEEL.len() * 4;
    let mut out = format!(
        r#"<div class="cs-wheel" data-k="wheel{round}-{result}" dir="ltr" aria-hidden="true" style="--to:{}px"><div class="cs-strip">"#,
        at * 64 + 32
    );
    for i in 0..WHEEL.len() * 6 {
        let n = WHEEL[i % WHEEL.len()];
        let stop = if i == at { " cs-stop" } else { "" };
        out += &format!(r#"<span class="cs-{}{stop}">{}</span>"#, number_colour(n), number_label(n));
    }
    out + "</div></div>"
}

fn felt(table: &Table, t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let phase = text(t_state, "phase");
    let spin = t_state["spin"].as_i64();
    let mut out = String::new();
    if let Some(result) = spin {
        if phase == "spinning" {
            out += &wheel(result, &t_state["roundNumber"]);
        } else if phase == "results" {
            out += &format!(
                r#"<p class="cs-pot" data-k="win{result}"><span class="cs-dim">{}</span><span class="sr-only">{label}</span><span class="cs-huge cs-ball-{}" aria-hidden="true">{}</span></p>"#,
                esc(t.s("winning-number", "Winning Number")),
                number_colour(result),
                flaps(&number_label(result)),
                label = number_label(result),
            );
        }
    }
    let players = list(t_state, "players");
    let open = phase == "betting";
    let bets = if open {
        list(t_state, "staged")
    } else {
        players.iter().find(|p| table.me(text(p, "userId"))).map_or(&[][..], |p| list(p, "bets"))
    };
    out += &Board { bets, open, winner: spin.filter(|_| phase == "results") }.draw();
    let history = list(t_state, "history");
    if !history.is_empty() {
        out += &format!(
            r#"<div class="cs-history" data-k="history"><h3 class="cs-dim">{}</h3><ol class="cs-wrap" dir="ltr">"#,
            esc(t.s("history", "History"))
        );
        for n in history[history.len().saturating_sub(15)..].iter().filter_map(Value::as_i64) {
            out += &format!(r#"<li class="cs-road cs-{}">{}</li>"#, number_colour(n), number_label(n));
        }
        out += "</ol></div>";
    }
    if !players.is_empty() {
        out += r#"<ul class="cs-seats" data-k="seats">"#;
        for player in seated(t_state) {
            let id = text(player, "userId");
            let me = table.me(id);
            out += &format!(
                r#"<li class="cs-seat" data-k="{}"{}><p class="cs-who">{}</p>"#,
                esc(id),
                if me { " data-me" } else { "" },
                who(player, me)
            );
            let bet = int(player, "totalBetThisRound");
            if bet > 0 {
                out += &format!(r#"<span class="cs-sum">{bet}</span>"#);
            }
            let paid = list(&t_state["lastRoundResult"], "payouts").iter().find(|p| text(p, "userId") == id);
            if let Some(paid) = paid.filter(|_| phase == "results") {
                match int(paid, "netGain") {
                    1.. => out += &format!(r#"<b class="cs-good cs-paid">+{}</b>"#, int(paid, "payout")),
                    0 => {}
                    lost => out += &format!(r#"<b class="cs-bad">{lost}</b>"#),
                }
            }
            out += "</li>";
        }
        out += "</ul>";
    }
    out
}

fn chip(state: &Value) -> i64 {
    state["ui"]["chip"].as_i64().unwrap_or(5)
}

fn controls(table: &Table, state: &Value, t_state: &Value) -> String {
    let t = use_t("c-rmhcoins");
    let staged = list(t_state, "staged");
    let total: i64 = staged.iter().map(|b| int(b, "amount")).sum();
    match text(t_state, "phase") {
        "idle" | "" => said(t.s("waiting-for-next-round", "Waiting for next round...")),
        "betting" => {
            let (chosen, have) = (chip(state), coins());
            let left = table.clock(
                "bet",
                t_state["bettingCountdown"].as_i64().map(|n| format!("{}:{n}", t_state["roundNumber"])),
                int(t_state, "bettingCountdown"),
            );
            let label = esc(t.s("select-chip-value", "Select chip value"));
            let mut out = countdown(left);
            out += &format!(
                r#"<p class="cs-said" data-k="pick">{label}</p><div class="cs-chips" role="group" aria-label="{label}" data-k="chips">"#
            );
            for value in CHIPS {
                let off = if value > have { " disabled" } else { "" };
                out += &format!(
                    r#"<button type="button" class="cs-chip" data-cs="chip" data-amount="{value}" aria-pressed="{}"{off}>{value}</button>"#,
                    chosen == value
                );
            }
            out += &format!(
                r#"</div><p class="cs-said" data-k="hint">{}</p><p class="cs-said" data-k="quick">{}</p><div class="cs-three" data-k="bets">"#,
                esc(t.s("place-bets-hint", "Place your bets on the board above")),
                esc(t.s("quick-bets", "Quick bets"))
            );
            let off = if chosen > have { " disabled" } else { "" };
            for (kind, words) in [
                ("red", t.s("outside-red", "Red")),
                ("black", t.s("outside-black", "Black")),
                ("odd", t.s("outside-odd", "Odd")),
                ("even", t.s("outside-even", "Even")),
                ("low", t.s("outside-low", "1-18")),
                ("high", t.s("outside-high", "19-36")),
            ] {
                let on: Vec<String> = outside(kind).iter().map(i64::to_string).collect();
                let class = match kind {
                    "red" => "cs-outside cs-red",
                    "black" => "cs-outside cs-black",
                    _ => "cs-outside",
                };
                out += &format!(
                    r#"<button type="button" class="{class}" data-cs="spot" data-bet="{kind}" data-on="{}"{off}>{}</button>"#,
                    on.join(","),
                    esc(words)
                );
            }
            out += "</div>";
            if !staged.is_empty() {
                out += &format!(
                    r#"<div class="cs-laid" data-k="mine"><p class="cs-said">{} <b class="cs-sum">{total}</b></p><p class="cs-wrap cs-scroll">"#,
                    esc(t.s("your-bets", "Your bets"))
                );
                for bet in staged {
                    let kind = text(bet, "type");
                    let name = if kind == "straight" {
                        ["#", &number_label(numbers(bet).first().copied().unwrap_or_default())].concat()
                    } else {
                        kind.to_owned()
                    };
                    out += &format!(r#"<span class="cs-badge">{}: {}</span>"#, esc(&name), int(bet, "amount"));
                }
                out += "</p>";
                out +=
                    &button(Variant::Default, "", r#"data-cs="clear""#, &esc(t.s("clear-all-bets", "Clear All Bets")));
                out += "</div>";
            }
            out
        }
        "spinning" => said(t.s("no-more-bets-spinning", "No more bets! Spinning...")),
        "results" => {
            let mut out = String::new();
            let mine = list(&t_state["lastRoundResult"], "payouts").iter().find(|p| table.me(text(p, "userId")));
            if let Some(mine) = mine {
                match int(mine, "netGain") {
                    1.. => {
                        out += &format!(
                            r#"<p class="cs-verdict cs-good" role="status">{}</p><p class="cs-said">+{} {}</p>"#,
                            esc(t.s("you-win", "You win!")),
                            int(mine, "payout"),
                            esc(t.s("coins", "coins"))
                        );
                    }
                    0 => out += &format!(r#"<p class="cs-verdict">{}</p>"#, esc(t.s("push", "Push"))),
                    _ => {
                        out += &format!(
                            r#"<p class="cs-verdict cs-bad">{}</p>"#,
                            esc(t.s("better-luck-next-time", "Better luck next time"))
                        );
                    }
                }
            } else if total > 0 {
                out += &said(t.s("no-wins-this-round", "No wins this round"));
            }
            out + &said(t.s("next-round-starting-soon", "Next round starting soon..."))
        }
        _ => said(t.s("loading", "Loading...")),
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
        "spot" => {
            let (open, amount) = {
                let state = table.state();
                (text(&state["t"], "phase") == "betting", chip(&state))
            };
            let Some(kind) = element.get_attribute("data-bet") else { return };
            if !open || amount > coins() {
                return;
            }
            let on = element.get_attribute("data-on").unwrap_or_default();
            let on: Vec<i64> = on.split(',').filter_map(|n| n.parse().ok()).collect();
            let bet = json!({ "type": kind, "numbers": on, "amount": amount });
            table.change(|s| {
                let mut staged = list(&s["t"], "staged").to_vec();
                staged.push(bet.clone());
                s["t"]["staged"] = staged.into();
            });
            table.emit("place_bet", bet);
        }
        "clear" => {
            table.change(|s| s["t"]["staged"] = Value::Null);
            table.emit("clear_bets", Value::Null);
        }
        _ => {}
    }
}
