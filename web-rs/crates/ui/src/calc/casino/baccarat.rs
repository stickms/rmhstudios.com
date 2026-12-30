//! `BaccaratTable.tsx` and `BaccaratControls.tsx`.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::view::*;
use super::{Sent, Table, Time};
use crate::calc::html::esc;
use crate::i18n::use_t;

/// `PlayerBets`, in the order the screen lists them; `Ui::local` is in this order too.
const TYPES: [&str; 7] = ["player", "banker", "tie", "playerPair", "bankerPair", "playerDragon", "bankerDragon"];
/// The flip of a card, then a beat: the total is not said before its card.
const SETTLE: usize = 720;

fn total(table: &Table) -> i64 {
    table.ui.local.iter().fold(0, |sum, v| sum.saturating_add(*v))
}

pub fn press(table: &mut Table, act: &str, arg: &str, coins: i64) -> Vec<Sent> {
    match act {
        "lay" => {
            let Some(at) = TYPES.iter().position(|t| *t == arg) else { return Vec::new() };
            let amount = table.ui.chip.min(coins - total(table));
            if amount <= 0 {
                return Vec::new();
            }
            table.ui.local[at] += amount;
            vec![("place_bet", json!({ "type": arg, "amount": amount }))]
        }
        "chip" => {
            table.ui.chip = super::js_int(arg).unwrap_or(table.ui.chip);
            Vec::new()
        }
        "clear" => {
            if total(table) <= 0 {
                return Vec::new();
            }
            table.ui.local = [0; 7];
            vec![("clear_bets", Value::Null)]
        }
        _ => Vec::new(),
    }
}

/// `handValue`: the last digit of the sum.
pub fn hand_value(hand: &[Value]) -> u32 {
    let worth = |card: &Value| match str(card, "rank") {
        "A" => 1,
        "J" | "Q" | "K" => 0,
        other => other.parse::<u32>().unwrap_or_default() % 10,
    };
    hand.iter().map(worth).sum::<u32>() % 10
}

pub fn controls(table: &Table, coins: i64, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let spent = total(table);
    match table.phase() {
        "idle" => quiet(t.s("waiting-next-round-baccarat-controls", "Waiting for the next round..."), false),
        "betting" => {
            let chip = table.ui.chip;
            let cannot = off(coins - spent < chip);
            let mut out = format!(
                r#"<div data-key="betting" class="flex flex-col gap-3">{}<div class="grid grid-cols-3 gap-2">"#,
                countdown(time)
            );
            for (kind, name, pays, colour, hover) in [
                ("player", "Player", "1:1", "bg-casino-red", "hover:bg-casino-red"),
                ("banker", "Banker", "1:1*", "bg-casino-seat-1", "hover:bg-casino-seat-1"),
                ("tie", "Tie", "8:1", "bg-casino-green-hover", "hover:bg-casino-green"),
            ] {
                let class = format!(
                    "flex flex-col items-center justify-center gap-1 min-h-13 p-3 rounded-site-sm {colour} {hover} text-casino-ink font-bold transition-colors active:scale-95 disabled:opacity-50 disabled:cursor-not-allowed"
                );
                let inside = format!(
                    r#"<span class="text-sm leading-tight">{name}</span><span class="text-micro opacity-75 leading-tight" dir="ltr">{pays}</span>"#
                );
                out += &button(&format!("lay:{kind}"), &class, cannot, &inside);
            }
            let _ = write!(
                out,
                r#"</div><p class="text-micro text-center text-site-text-muted -mt-1">{}</p><div class="grid grid-cols-2 sm:grid-cols-4 gap-2">"#,
                esc(t.s("no-commission-note", "No commission · Banker win on 6 pays ½"))
            );
            let side = cn(
                "gap-2 h-9 px-4 has-[>svg]:px-3 pointer-coarse:h-11",
                "pointer-coarse:h-11 h-auto min-h-11 flex-col gap-0.5 p-2.5 has-[>svg]:px-2.5",
            );
            for (kind, name, pays) in [
                ("playerPair", "P Pair", "11:1"),
                ("bankerPair", "B Pair", "11:1"),
                ("playerDragon", "P Dragon", "Var"),
                ("bankerDragon", "B Dragon", "Var"),
            ] {
                let inside = format!(
                    r#"<span class="text-xs font-bold leading-tight">{name}</span><span class="text-micro text-site-text-muted leading-tight" dir="ltr">{pays}</span>"#
                );
                out += &button(&format!("lay:{kind}"), &side, cannot, &inside);
            }
            let _ = write!(
                out,
                r#"</div><div class="flex items-center gap-2"><span class="text-xs text-site-text-muted shrink-0">{}</span><div class="flex gap-1.5 flex-1">"#,
                esc(t.s("chip-label", "Chip:"))
            );
            for amount in [5, 25, 100, 500] {
                let on = chip == amount;
                let extra = if on { "" } else { "text-site-text-muted hover:text-site-text" };
                let drop = if on {
                    "shrink-0 h-9 px-4 text-sm font-medium"
                } else {
                    "shrink-0 h-9 px-4 text-sm font-medium text-site-text"
                };
                let class = cn(drop, &format!("h-auto min-h-10 flex-1 px-0 text-xs font-bold {extra}"));
                let pressed = if on { r#"aria-pressed="true""# } else { r#"aria-pressed="false""# };
                out += &button(&format!("chip:{amount}"), &class, pressed, &label(&amount.to_string()));
            }
            out += "</div></div>";
            if spent > 0 {
                let _ = write!(
                    out,
                    r#"<div data-key="slip" class="rule-section flex flex-col gap-2"><div class="flex items-center justify-between"><span class="text-xs text-site-text-muted">{}</span><div class="flex items-center gap-1">{}<span class="text-sm font-bold text-site-warning">{spent}</span></div></div><div class="flex flex-wrap gap-1.5">"#,
                    esc(t.s("your-bets-this-round", "Your bets this round:")),
                    coin("w-3.5 h-3.5"),
                );
                for (kind, amount) in TYPES.iter().zip(table.ui.local) {
                    if amount > 0 {
                        let _ = write!(
                            out,
                            r#"<span class="text-caption font-bold px-2 py-1 rounded-full bg-site-bg-subtle text-site-accent">{kind}: {amount}</span>"#
                        );
                    }
                }
                let clear = "w-full min-h-10 text-xs font-bold rounded-site-sm border border-site-danger/30 text-site-danger hover:bg-casino-red-hover/10 active:scale-[0.98] transition-colors";
                let _ = write!(
                    out,
                    "</div>{}</div>",
                    button("clear", clear, "", &esc(t.s("clear-all-bets", "Clear All Bets")))
                );
            }
            out + &error_line(table) + "</div>"
        }
        "dealing" | "drawing" => quiet(t.s("dealing-cards", "Dealing cards..."), true),
        "results" => {
            let payout = num(table.mine(), "lastPayout");
            let result = table.store.get("lastResult");
            let mut out = String::from(r#"<div data-key="results" role="status" class="text-center py-4">"#);
            if result.is_object() {
                let (text, colour) = verdict(str(result, "result"));
                let _ = write!(out, r#"<p class="text-lg font-bold {colour}">{}</p>"#, esc(text));
            }
            if result["isNatural"] == true {
                let _ = write!(
                    out,
                    r#"<p class="text-xs text-site-accent mt-0.5">{}</p>"#,
                    esc(t.s("natural-baccarat-controls", "Natural!"))
                );
            }
            if payout > 0 {
                let words = t.with("payout-positive", "+{{payout}} coins", &[("payout", &payout)]);
                let _ =
                    write!(out, r#"<p class="text-sm text-site-text-muted mt-1 animate-bounce">{}</p>"#, esc(&words));
            }
            if spent > 0 && payout == 0 {
                let words = t.with("payout-negative", "-{{totalBet}} coins", &[("totalBet", &spent)]);
                let _ = write!(out, r#"<p class="text-sm text-site-text-muted mt-1">{}</p>"#, esc(&words));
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

fn verdict(result: &str) -> (&'static str, &'static str) {
    let t = use_t("c-rmhcoins");
    match result {
        "player" => (t.s("player-wins", "Player Wins!"), "text-site-danger"),
        "banker" => (t.s("banker-wins", "Banker Wins!"), "text-casino-seat-1"),
        "tie" => (t.s("tie", "Tie!"), "text-site-success"),
        _ => ("", ""),
    }
}

fn hand(table: &Table, key: &str, name: &str, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let cards = table.store.list(key);
    let mut out = format!(
        r#"<div data-key="{key}" class="flex flex-col items-center gap-1.5 sm:gap-2 min-w-0"><span class="text-micro sm:text-xs text-site-text-muted font-bold uppercase tracking-wider">{}</span><div class="flex gap-1 sm:gap-1.5">"#,
        esc(name)
    );
    let back = r#"<div class="shrink-0 w-11 h-15 sm:w-13 sm:h-18 rounded-site-sm border border-site-accent/40" style="background:linear-gradient(135deg, var(--site-accent), var(--site-accent-hover))"></div>"#;
    if cards.is_empty() {
        out += back;
        out += back;
    }
    for (i, card) in cards.iter().enumerate() {
        let (sign, colour) = suit(card);
        let rank = esc(str(card, "rank"));
        let style = if time.live { "--d:60ms;--t:600ms;" } else { "" };
        let at = if time.live { "rotateY(180deg)" } else { "rotateY(0deg)" };
        let _ = write!(
            out,
            r#"<div data-key="{rank}{}{i}" class="shrink-0 w-11 h-15 sm:w-13 sm:h-18" style="perspective:600px"><div {} style="{style}position:relative;width:100%;height:100%;transform-style:preserve-3d;transform:{at}"><div class="rounded-site-sm border border-site-accent/40" style="position:absolute;inset:0;backface-visibility:hidden;background:linear-gradient(135deg, var(--site-accent), var(--site-accent-hover))"></div><div class="rounded-site-sm border border-casino-card-edge flex flex-col items-center justify-center bg-casino-card" style="position:absolute;inset:0;backface-visibility:hidden;transform:rotateY(180deg)"><span class="text-sm sm:text-base font-bold text-casino-card-ink">{rank}</span><span class="text-sm sm:text-base {colour}">{sign}</span></div></div></div>"#,
            esc(str(card, "suit")),
            if time.live { r#"class="cas-flip""# } else { "" },
        );
    }
    out += "</div>";
    let shown = matches!(table.phase(), "dealing" | "drawing" | "results");
    if time.live && shown && !cards.is_empty() {
        let value = hand_value(cards);
        let natural = if cards.len() == 2 && value >= 8 {
            format!(
                r#"<span class="text-tiny sm:text-micro font-bold px-2 py-0.5 rounded-full bg-site-bg-subtle text-site-accent uppercase tracking-wider">{}</span>"#,
                esc(t.s("natural", "Natural"))
            )
        } else {
            String::new()
        };
        let _ = write!(
            out,
            r#"<div data-key="value-{}" class="flex flex-col items-center gap-0.5"{}><span class="text-xl sm:text-2xl font-bold text-site-text font-mono">{value}</span>{natural}</div>"#,
            cards.len(),
            settles(time, SETTLE)
        );
    }
    out + "</div>"
}

fn road(table: &Table) -> String {
    let t = use_t("c-rmhcoins");
    let history = table.store.list("history");
    if history.is_empty() {
        return String::new();
    }
    let last = &history[history.len() - 1];
    let streak = history.iter().rev().take_while(|r| *r == last).count();
    let shown = &history[history.len().saturating_sub(30)..];
    let mut out = String::from(
        r#"<div data-key="road" class="flex flex-col gap-2"><div class="flex flex-wrap gap-1 justify-center" dir="ltr">"#,
    );
    for (i, result) in shown.iter().enumerate() {
        let result = result.as_str().unwrap_or_default();
        let colour = match result {
            "player" => "bg-casino-red-hover",
            "banker" => "bg-casino-seat-1",
            _ => "bg-casino-green-hover",
        };
        let ring = if i + 1 == shown.len() { " ring-2 ring-casino-card/50 scale-110" } else { "" };
        let mut title = result.to_owned();
        if let Some(first) = title.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        // A bead carries its letter for those who do not see its colour, and for a screen reader.
        let letter = title.get(0..1).unwrap_or_default();
        let _ = write!(
            out,
            r#"<div class="w-3 h-3 sm:w-3.5 sm:h-3.5 rounded-full {colour}{ring}" title="{}"><span data-said class="sr-only">{}</span></div>"#,
            esc(&title),
            esc(letter)
        );
    }
    out += r#"</div><div class="flex items-center justify-center gap-3 text-micro">"#;
    for (letter, kind, colour) in
        [("P", "player", "text-site-danger"), ("B", "banker", "text-casino-seat-1"), ("T", "tie", "text-site-success")]
    {
        let count = history.iter().filter(|r| *r == kind).count();
        let _ = write!(out, r#"<span class="{colour} font-bold">{letter}: {count}</span>"#);
    }
    if streak > 1 {
        let words = t.count("streak", "Streak: {{count}}", "Streak: {{count}}", streak);
        let _ = write!(out, r#"<span class="text-site-text-muted">{}</span>"#, esc(&words));
    }
    out + "</div></div>"
}

fn chips(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "player" => ("P", "bg-casino-red-hover/20 text-site-danger"),
        "banker" => ("B", "bg-casino-seat-1/20 text-casino-seat-1"),
        "tie" => ("T", "bg-casino-green-hover/20 text-site-success"),
        "playerPair" => ("PP", "bg-casino-red-hover/10 text-site-danger"),
        "bankerPair" => ("BP", "bg-casino-seat-1/10 text-casino-seat-1"),
        "playerDragon" => ("PD", "bg-casino-red-hover/10 text-site-danger"),
        _ => ("BD", "bg-casino-seat-1/10 text-casino-seat-1"),
    }
}

pub fn felt(table: &Table, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    let phase = table.phase();
    let dealing = matches!(phase, "dealing" | "drawing");
    let mut out = String::from(r#"<div class="flex flex-col items-center gap-3">"#);
    let result = table.store.get("lastResult");
    if phase == "results" && result.is_object() {
        let kind = str(result, "result");
        let (text, colour) = verdict(kind);
        let ground = match kind {
            "player" => "bg-casino-red-hover/20 border-site-danger/30",
            "banker" => "bg-casino-seat-1/20 border-casino-seat-1/30",
            _ => "bg-casino-green-hover/20 border-site-success/30",
        };
        let _ = write!(
            out,
            r#"<div data-key="verdict" class="text-center py-2.5 sm:py-3 px-4 sm:px-6 border-y {ground}"><span class="text-lg sm:text-xl font-bold {colour}">{}</span></div>"#,
            esc(text)
        );
    }
    if dealing {
        let words = if phase == "dealing" {
            t.s("dealing", "Dealing...")
        } else {
            t.s("drawing-third-card", "Drawing third card...")
        };
        let _ = write!(
            out,
            r#"<div data-key="dealing" class="text-center"><span class="text-sm text-site-accent font-bold animate-pulse">{}</span></div>"#,
            esc(words)
        );
    }
    let ring = if dealing { " ring-1 ring-site-accent/40" } else { "" };
    let _ = write!(
        out,
        r#"<div data-key="hands" class="flex items-start justify-center gap-4 sm:gap-10 p-3 sm:p-5 rounded-site bg-site-bg-subtle border border-site-border min-h-28 sm:min-h-32 w-full transition{ring}">{}<div class="flex flex-col items-center justify-center py-3 sm:py-4"><div class="w-px h-8 sm:h-12 bg-site-border"></div><span class="text-micro text-site-text-muted font-bold my-1">{}</span><div class="w-px h-8 sm:h-12 bg-site-border"></div></div>{}</div>"#,
        hand(table, "playerHand", t.s("player", "Player"), time),
        esc(t.s("vs", "VS")),
        hand(table, "bankerHand", t.s("banker", "Banker"), time),
    );

    let players: Vec<&Value> = by_seat(table).into_iter().filter(|p| num(p, "totalBetThisRound") > 0).collect();
    if !players.is_empty() {
        let _ = write!(
            out,
            r#"<div data-key="bets" class="w-full flex flex-col gap-1.5"><span class="text-micro text-site-text-muted uppercase tracking-wider font-bold text-center">{}</span><div class="flex flex-wrap justify-center gap-2">"#,
            esc(t.s("bets-at-table", "Bets at Table"))
        );
        for player in players {
            let me = table.store.get("myUserId") == &player["userId"];
            let ink = if me { "text-site-accent" } else { "text-site-text" };
            let name = if me { t.s("you", "You") } else { str(player, "userName") };
            let _ = write!(
                out,
                r#"<div data-key="{}" class="flex flex-col gap-1 p-2{}"><div class="flex items-center gap-1.5">{}<span class="text-xs font-bold truncate max-w-20 {ink}">{}</span><div class="flex items-center gap-0.5 ml-auto">{}<span class="text-micro font-bold text-site-warning">{}</span></div></div><div class="flex flex-wrap gap-1">"#,
                esc(str(player, "userId")),
                if me { " bg-site-bg-subtle" } else { "" },
                avatar(player, "w-4 h-4 rounded-full"),
                esc(name),
                coin("w-3 h-3"),
                num(player, "totalBetThisRound"),
            );
            for kind in TYPES {
                let amount = num(&player["bets"], kind);
                if amount > 0 {
                    let (short, colour) = chips(kind);
                    let _ = write!(
                        out,
                        r#"<span class="text-tiny font-bold px-1.5 py-0.5 rounded-full {colour}">{short} {amount}</span>"#
                    );
                }
            }
            out += "</div></div>";
        }
        out += "</div></div>";
    }
    out + &road(table) + "</div>"
}
