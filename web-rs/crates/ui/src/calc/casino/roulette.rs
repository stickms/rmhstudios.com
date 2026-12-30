//! `RouletteTable.tsx` and `RouletteControls.tsx`, with the board of `engine/roulette/logic.ts`. A press lays one chip,
//! as there: what it pays is the hub's to say.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::view::*;
use super::{Sent, Table, Time};
use crate::calc::html::esc;
use crate::i18n::use_t;

/// 00 is -1.
const ZEROES: i64 = -1;
const RED: [i64; 18] = [1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36];
const BLACK: [i64; 18] = [2, 4, 6, 8, 10, 11, 13, 15, 17, 20, 22, 24, 26, 28, 29, 31, 33, 35];
/// The American wheel.
pub const WHEEL: [i64; 38] = [
    0, 28, 9, 26, 30, 11, 7, 20, 32, 17, 5, 22, 34, 15, 3, 24, 36, 13, 1, ZEROES, 27, 10, 25, 29, 12, 8, 19, 31, 18, 6,
    21, 33, 16, 4, 23, 35, 14, 2,
];
pub const REPEATS: usize = 10;
pub const CELL: usize = 64;
const CHIPS: [i64; 5] = [1, 5, 25, 100, 500];

pub fn label_of(n: i64) -> String {
    if n == ZEROES { "00".into() } else { n.to_string() }
}

fn colour(n: i64) -> &'static str {
    match n {
        0 | ZEROES => "green",
        n if RED.contains(&n) => "red",
        _ => "black",
    }
}

/// `getOutsideBetNumbers`.
pub fn covered(kind: &str) -> Vec<i64> {
    let board = |keep: fn(i64) -> bool| (1..=36).filter(|&n| keep(n)).collect();
    match kind {
        "red" => RED.to_vec(),
        "black" => BLACK.to_vec(),
        "odd" => board(|n| n % 2 == 1),
        "even" => board(|n| n % 2 == 0),
        "low" => board(|n| n <= 18),
        "high" => board(|n| n >= 19),
        "dozen1" => board(|n| n <= 12),
        "dozen2" => board(|n| (13..=24).contains(&n)),
        "dozen3" => board(|n| n >= 25),
        "column1" => board(|n| n % 3 == 1),
        "column2" => board(|n| n % 3 == 2),
        "column3" => board(|n| n % 3 == 0),
        "topline" => vec![0, ZEROES, 1, 2, 3],
        _ => Vec::new(),
    }
}

fn place(table: &mut Table, kind: &str, numbers: Vec<i64>, coins: i64) -> Vec<Sent> {
    if table.phase() != "betting" || table.ui.chip > coins {
        return Vec::new();
    }
    let bet = json!({ "type": kind, "numbers": numbers, "amount": table.ui.chip });
    table.store.stage(bet.clone());
    vec![("place_bet", bet)]
}

pub fn press(table: &mut Table, act: &str, arg: &str, coins: i64) -> Vec<Sent> {
    match act {
        // `bet:<type>` for a bet the type names its numbers, `bet:<type>:<numbers>` for one on the board.
        "bet" => {
            let (kind, numbers) = arg.split_once(':').unwrap_or((arg, ""));
            let numbers = match numbers {
                "" => covered(kind),
                listed => listed.split(',').filter_map(|n| n.parse().ok()).collect(),
            };
            if numbers.is_empty() { Vec::new() } else { place(table, kind, numbers, coins) }
        }
        "chip" => {
            table.ui.chip = super::js_int(arg).unwrap_or(table.ui.chip);
            Vec::new()
        }
        "clear" => {
            table.store.set("stagedBets", Vec::<Value>::new());
            vec![("clear_bets", Value::Null)]
        }
        _ => Vec::new(),
    }
}

fn staged_total(table: &Table) -> i64 {
    table.store.list("stagedBets").iter().map(|b| num(b, "amount")).fold(0, i64::saturating_add)
}

pub fn controls(table: &Table, coins: i64, time: &Time) -> String {
    let t = use_t("c-rmhcoins");
    match table.phase() {
        "idle" => quiet(t.s("waiting-for-next-round", "Waiting for next round..."), false),
        "betting" => {
            let chip = table.ui.chip;
            let mut out = format!(
                r#"<div data-key="betting" class="flex flex-col gap-2.5">{}<div class="flex flex-col gap-1"><span class="text-xs text-site-text-muted text-center">{}</span><div class="flex justify-center gap-2 py-1 overflow-x-auto">"#,
                countdown(time),
                esc(t.s("select-chip-value", "Select chip value")),
            );
            for value in CHIPS {
                let on = chip == value;
                let ring = if on { "ring-2 ring-site-accent ring-offset-1 ring-offset-site-bg" } else { "" };
                let class = cn(
                    "h-9 px-4 has-[>svg]:px-3 text-sm font-medium",
                    &format!("has-[>svg]:px-3 relative size-10 sm:size-11 rounded-full p-0 text-xs font-bold {ring}"),
                );
                let pressed = if on {
                    r#"aria-pressed="true" data-own-words="aria-pressed""#
                } else {
                    r#"aria-pressed="false" data-own-words="aria-pressed""#
                };
                out += &button(
                    &format!("chip:{value}"),
                    &class,
                    &[pressed, off(value > coins)].join(" "),
                    &label(&value.to_string()),
                );
            }
            let _ = write!(
                out,
                r#"</div><p class="text-caption text-site-text-muted text-center">{}</p></div><div class="flex flex-col gap-1"><span class="text-xs text-site-text-muted text-center">{}</span><div class="grid grid-cols-3 sm:grid-cols-6 gap-1.5">"#,
                esc(t.s("place-bets-hint", "Place your bets on the board above")),
                esc(t.s("quick-bets", "Quick bets")),
            );
            let plain = "bg-site-surface hover:bg-site-surface-hover text-site-text border border-site-border";
            let accent = "bg-site-accent hover:bg-site-accent-hover text-site-accent-fg";
            for (kind, name, look) in [
                ("red", "Red", "bg-casino-red hover:bg-casino-red-hover text-casino-ink"),
                ("black", "Black", "bg-casino-felt hover:bg-casino-felt-raised text-casino-ink"),
                ("odd", "Odd", accent),
                ("even", "Even", accent),
                ("low", "1-18", plain),
                ("high", "19-36", plain),
            ] {
                let class = format!(
                    "min-h-10 px-2 py-2 text-xs font-bold rounded-site-sm transition-transform active:scale-95 {look} disabled:opacity-50 disabled:cursor-not-allowed"
                );
                out += &button(&format!("bet:{kind}"), &class, off(chip > coins), name);
            }
            out += "</div></div>";
            let staged = table.store.list("stagedBets");
            if !staged.is_empty() {
                let _ = write!(
                    out,
                    r#"<div data-key="slip" class="rule-section flex flex-col gap-1.5"><div class="flex items-center justify-between"><span class="text-xs text-site-text-muted">{}</span><div class="flex items-center gap-1">{}<span class="text-sm font-bold text-site-warning">{}</span></div></div><div class="flex flex-wrap gap-1 max-h-20 overflow-y-auto">"#,
                    esc(t.s("your-bets", "Your bets")),
                    coin("w-3.5 h-3.5"),
                    staged_total(table),
                );
                for bet in staged {
                    let name = if bet["type"] == "straight" {
                        format!("#{}", label_of(int(&bet["numbers"][0])))
                    } else {
                        str(bet, "type").to_owned()
                    };
                    let _ = write!(
                        out,
                        r#"<span class="inline-flex items-center gap-0.5 text-micro bg-site-bg-subtle text-site-accent rounded-full px-1.5 py-0.5">{}: {}</span>"#,
                        esc(&name),
                        num(bet, "amount")
                    );
                }
                let class = cn("text-sm", "w-full min-h-10 text-xs rounded-site-sm");
                let _ = write!(
                    out,
                    "</div>{}</div>",
                    button("clear", &class, "", &label(t.s("clear-all-bets", "Clear All Bets")))
                );
            }
            out + &error_line(table) + "</div>"
        }
        "spinning" => format!(
            r#"<div data-key="spinning" class="text-center text-site-text-muted py-4"><p role="status" class="text-sm font-bold text-site-accent animate-pulse">{}</p></div>"#,
            esc(t.s("no-more-bets-spinning", "No more bets! Spinning..."))
        ),
        "results" => {
            let mut out =
                String::from(r#"<div data-key="results" role="status" class="flex flex-col items-center gap-3 py-4">"#);
            let spin = table.store.get("spinResult");
            if !spin.is_null() {
                let n = int(spin);
                let ground = match colour(n) {
                    "red" => "bg-casino-red",
                    "green" => "bg-casino-green-hover",
                    _ => "bg-casino-felt",
                };
                let _ = write!(
                    out,
                    r#"<div class="flex flex-col items-center gap-1"><span class="text-xs text-site-text-muted uppercase tracking-wider">{}</span><div class="w-14 h-14 sm:w-16 sm:h-16 rounded-full flex items-center justify-center text-xl sm:text-2xl font-bold text-casino-ink {ground}">{}</div></div>"#,
                    esc(t.s("winning-number", "Winning Number")),
                    label_of(n)
                );
            }
            let user = table.store.get("myUserId");
            let payouts = list(table.store.get("lastRoundResult"), "payouts");
            if let Some(mine) = payouts.iter().find(|p| &p["userId"] == user) {
                let net = num(mine, "netGain");
                out += r#"<div class="text-center">"#;
                if net > 0 {
                    let _ = write!(
                        out,
                        r#"<p class="text-lg font-bold text-site-success">{}</p><div class="flex items-center justify-center gap-1 mt-1">{}<span class="text-sm text-site-text-muted">+{} {}</span></div>"#,
                        esc(t.s("you-win", "You win!")),
                        coin("w-4 h-4"),
                        num(mine, "payout"),
                        esc(t.s("coins", "coins")),
                    );
                } else if net == 0 {
                    let _ = write!(
                        out,
                        r#"<p class="text-lg font-bold text-casino-seat-1">{}</p>"#,
                        esc(t.s("push", "Push"))
                    );
                } else {
                    let _ = write!(
                        out,
                        r#"<p class="text-lg font-bold text-site-danger">{}</p>"#,
                        esc(t.s("better-luck-next-time", "Better luck next time"))
                    );
                }
                out += "</div>";
            } else if staged_total(table) > 0 {
                let _ = write!(
                    out,
                    r#"<p class="text-sm text-site-danger">{}</p>"#,
                    esc(t.s("no-wins-this-round", "No wins this round"))
                );
            }
            let _ = write!(
                out,
                r#"<p class="text-xs text-site-text-muted">{}</p></div>"#,
                esc(t.s("next-round-starting-soon", "Next round starting soon..."))
            );
            out
        }
        _ => quiet(t.s("loading", "Loading..."), true),
    }
}

// ── The board ───────────────────────────────────────────────────

fn hex(n: i64) -> &'static str {
    match colour(n) {
        "red" => "#dc2626",
        "green" => "#059669",
        _ => "#1f2937",
    }
}

/// The strip that runs past and stops on the number the hub named. The browser moves it (`data-wheel`).
fn wheel(result: &Value) -> String {
    let mut cells = String::new();
    for i in 0..WHEEL.len() * REPEATS {
        let n = WHEEL[i % WHEEL.len()];
        let _ = write!(
            cells,
            r#"<div class="shrink-0 flex items-center justify-center font-bold text-casino-ink text-lg border-r border-casino-card/10" style="width:{CELL}px;height:100%;background-color:{}">{}</div>"#,
            hex(n),
            label_of(n)
        );
    }
    let (target, key) = if result.is_null() {
        (String::new(), "none".to_owned())
    } else {
        let n = int(result);
        let middle = REPEATS / 2 * WHEEL.len();
        let at = WHEEL.iter().position(|&w| w == n).map_or(middle, |i| middle + i);
        (at.to_string(), label_of(n))
    };
    let side = "border-left:10px solid transparent;border-right:10px solid transparent";
    format!(
        r#"<div data-key="wheel-{key}" data-own class="flex flex-col items-center gap-1 w-full" dir="ltr" aria-hidden="true"><div class="w-0 h-0" style="{side};border-top:14px solid var(--site-accent)"></div><div class="relative overflow-hidden rounded-site border-2 border-site-accent/60" style="width:100%;max-width:420px;height:72px"><div data-wheel="{target}" data-cell="{CELL}" class="flex absolute top-0 left-0 h-full">{cells}</div></div><div class="w-0 h-0" style="{side};border-bottom:14px solid var(--site-accent)"></div></div>"#
    )
}

fn key_of(kind: &str, numbers: &[i64]) -> (String, Vec<i64>) {
    let mut sorted = numbers.to_vec();
    sorted.sort_unstable();
    (kind.to_owned(), sorted)
}

/// The reader's chips by place: their own staged ones while betting, then what the hub has of theirs.
struct Laid(Vec<((String, Vec<i64>), i64)>);

impl Laid {
    fn of(table: &Table) -> Self {
        let bets = if table.phase() == "betting" { table.store.list("stagedBets") } else { list(table.mine(), "bets") };
        let mut laid: Vec<((String, Vec<i64>), i64)> = Vec::new();
        for bet in bets {
            let numbers: Vec<i64> = list(bet, "numbers").iter().map(int).collect();
            let key = key_of(str(bet, "type"), &numbers);
            match laid.iter_mut().find(|(k, _)| *k == key) {
                Some((_, amount)) => *amount = amount.saturating_add(num(bet, "amount")),
                None => laid.push((key, num(bet, "amount"))),
            }
        }
        Self(laid)
    }

    fn at(&self, kind: &str, numbers: &[i64]) -> i64 {
        let key = key_of(kind, numbers);
        self.0.iter().find(|(k, _)| *k == key).map_or(0, |(_, amount)| *amount)
    }

    fn chip(&self, kind: &str, numbers: &[i64]) -> String {
        let amount = self.at(kind, numbers);
        if amount <= 0 {
            return String::new();
        }
        format!(
            r#"<div data-key="chip" class="absolute -top-1 -right-1 z-30 flex items-center gap-0.5 bg-site-accent text-site-accent-fg text-nano font-bold rounded-full px-1 py-0.5 border border-site-accent/60">{}{amount}</div>"#,
            coin("w-2 h-2")
        )
    }
}

fn joined(numbers: &[i64]) -> String {
    numbers.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

/// The dot on an edge or a corner, and the chips on it.
fn dot(laid: &Laid, kind: &str, numbers: &[i64], title: &str, at: &str) -> String {
    let mut out = button(
        &format!("bet:{kind}:{}", joined(numbers)),
        "absolute z-20 rounded-full transition-opacity opacity-0 hover:opacity-100 bg-site-accent/70 border border-site-accent shadow-sm w-5 h-5 sm:w-4 sm:h-4",
        &format!(r#"data-dot style="{at}" title="{title}""#),
        "",
    );
    let amount = laid.at(kind, numbers);
    if amount > 0 {
        let _ = write!(
            out,
            r#"<div class="absolute z-30 flex items-center justify-center bg-site-accent text-site-accent-fg text-pico font-bold rounded-full border border-site-accent/60" style="width:18px;height:18px;pointer-events:none;{at}">{amount}</div>"#
        );
    }
    out
}

pub fn felt(table: &Table) -> String {
    let t = use_t("c-rmhcoins");
    let phase = table.phase();
    let betting = phase == "betting";
    let spin = table.store.get("spinResult");
    // The winner is marked once the strip has stopped.
    let winner = (phase == "results" && !spin.is_null()).then(|| int(spin));
    let laid = Laid::of(table);
    let cursor = if betting { "cursor-pointer" } else { "cursor-default" };
    let mut out = String::from(r#"<div class="flex flex-col items-center gap-2">"#);
    if phase == "spinning" {
        out += &wheel(spin);
    }
    if let Some(n) = winner {
        let glow = match colour(n) {
            "red" => "rgba(220,38,38,0.5)",
            "green" => "rgba(5,150,105,0.5)",
            _ => "rgba(31,41,55,0.5)",
        };
        let _ = write!(
            out,
            r#"<div data-key="winner" class="flex flex-col items-center gap-2"><span class="text-xs text-site-text-muted uppercase tracking-wider font-bold">{}</span><div class="flex items-center justify-center rounded-full text-casino-ink font-black text-2xl sm:text-3xl" style="width:70px;height:70px;background-color:{};box-shadow:0 0 30px {glow}, 0 0 0 4px rgba(155,122,216,0.5)">{}</div></div>"#,
            esc(t.s("winning-number", "Winning Number")),
            hex(n),
            label_of(n)
        );
    }
    // The board is a board in every language: it is not mirrored.
    out += r#"<div data-key="board" class="w-full overflow-x-auto -mx-1 px-1"><div class="inline-flex flex-col gap-0.5 min-w-70 w-full max-w-md mx-auto" dir="ltr"><div class="grid grid-cols-2 gap-0.5">"#;
    for n in [0, ZEROES] {
        let ground = if winner == Some(n) {
            "bg-casino-green-hover ring-2 ring-site-accent"
        } else {
            "bg-casino-green hover:bg-casino-green-hover"
        };
        out += &button(
            &format!("bet:straight:{n}"),
            &format!(
                "relative min-h-10 sm:h-10 rounded-t-lg text-casino-ink font-bold text-sm transition-transform active:scale-95 {ground} {cursor}"
            ),
            off(!betting),
            &[label_of(n), laid.chip("straight", &[n])].concat(),
        );
    }
    out += "</div>";
    if betting {
        let numbers = [0, ZEROES, 1, 2, 3];
        let class = cn(
            "h-9 px-4 has-[>svg]:px-3 text-sm font-medium whitespace-nowrap",
            "has-[>svg]:px-3 h-auto w-full min-h-7 whitespace-normal px-2 text-micro font-bold rounded",
        );
        let words = esc(t.s("top-line-bet", "Top Line (0, 00, 1-3) 6:1"));
        out += &button(
            &format!("bet:topline:{}", joined(&numbers)),
            &class,
            r#"data-key="topline""#,
            &[words, laid.chip("topline", &numbers)].concat(),
        );
    }
    out += r#"<div data-key="grid" class="grid grid-cols-3" style="gap:2px">"#;
    for row in 0..12 {
        for column in 0..3 {
            let n = row * 3 + column + 1;
            let (right, below) = (column < 2, row < 11);
            let ground = match (colour(n), winner == Some(n)) {
                ("red", false) => "bg-casino-red hover:bg-casino-red-hover",
                ("red", true) => "bg-casino-red-hover ring-2 ring-site-accent",
                (_, false) => "bg-casino-felt hover:bg-casino-felt-raised",
                (_, true) => "bg-casino-felt-raised ring-2 ring-site-accent",
            };
            let _ = write!(out, r#"<div data-key="n{n}" class="relative" style="overflow:visible">"#);
            out += &button(
                &format!("bet:straight:{n}"),
                &format!(
                    "relative w-full min-h-9 sm:h-9 text-casino-ink font-bold text-xs rounded transition-transform active:scale-95 {ground} {cursor}"
                ),
                off(!betting),
                &[n.to_string(), laid.chip("straight", &[n])].concat(),
            );
            if betting {
                if right {
                    let at = "top:50%;right:-3px;transform:translate(50%, -50%)";
                    out += &dot(&laid, "split", &[n, n + 1], &format!("Split {n}/{}", n + 1), at);
                }
                if below {
                    let at = "bottom:-3px;left:50%;transform:translate(-50%, 50%)";
                    out += &dot(&laid, "split", &[n, n + 3], &format!("Split {n}/{}", n + 3), at);
                }
                if right && below {
                    let at = "bottom:-3px;right:-3px;transform:translate(50%, 50%)";
                    let title = format!("Corner {n}/{}/{}/{}", n + 1, n + 3, n + 4);
                    out += &dot(&laid, "corner", &[n, n + 1, n + 3, n + 4], &title, at);
                }
                if column == 0 {
                    let at = "top:50%;left:-3px;transform:translate(-50%, -50%)";
                    out += &dot(&laid, "street", &[n, n + 1, n + 2], &format!("Street {n}-{}", n + 2), at);
                }
                if column == 0 && below {
                    let at = "bottom:-3px;left:-3px;transform:translate(-50%, 50%)";
                    let numbers = [n, n + 1, n + 2, n + 3, n + 4, n + 5];
                    out += &dot(&laid, "line", &numbers, &format!("Line {n}-{}", n + 5), at);
                }
            }
            out += "</div>";
        }
    }
    out += "</div>";

    let outside = cn(
        "h-9 px-4 has-[>svg]:px-3 text-sm font-medium whitespace-nowrap",
        &format!(
            "has-[>svg]:px-3 h-auto min-h-9 whitespace-normal px-2 text-micro sm:text-caption font-bold rounded {cursor}"
        ),
    );
    for (group, kinds) in [("column", ["column1", "column2", "column3"]), ("dozen", ["dozen1", "dozen2", "dozen3"])] {
        let _ = write!(out, r#"<div data-key="{group}" class="grid grid-cols-3 gap-0.5">"#);
        for (i, kind) in kinds.into_iter().enumerate() {
            let words = match (group, i) {
                ("column", _) => t.with("col-n", "Col {{col}}", &[("col", &(i + 1))]).into_owned(),
                (_, 0) => t.s("dozen-1st", "1st 12").to_owned(),
                (_, 1) => t.s("dozen-2nd", "2nd 12").to_owned(),
                _ => t.s("dozen-3rd", "3rd 12").to_owned(),
            };
            let numbers = covered(kind);
            out += &button(
                &format!("bet:{kind}"),
                &outside,
                off(!betting),
                &[esc(&words), laid.chip(kind, &numbers)].concat(),
            );
        }
        out += "</div>";
    }
    out += r#"<div data-key="outside" class="grid grid-cols-3 sm:grid-cols-6 gap-0.5">"#;
    for (kind, words) in [
        ("low", t.s("outside-low", "1-18")),
        ("even", t.s("outside-even", "Even")),
        ("red", t.s("outside-red", "Red")),
        ("black", t.s("outside-black", "Black")),
        ("odd", t.s("outside-odd", "Odd")),
        ("high", t.s("outside-high", "19-36")),
    ] {
        let look = match kind {
            "red" => "bg-casino-red hover:bg-casino-red-hover text-casino-ink",
            "black" => "bg-casino-felt hover:bg-casino-felt-raised text-casino-ink",
            _ => "bg-site-surface border border-site-border text-site-text hover:bg-site-surface-hover",
        };
        out += &button(
            &format!("bet:{kind}"),
            &format!(
                "relative min-h-9 text-caption font-bold rounded transition-transform active:scale-95 {cursor} {look}"
            ),
            off(!betting),
            &[esc(words), laid.chip(kind, &covered(kind))].concat(),
        );
    }
    out += "</div></div></div>";

    let history = table.store.list("history");
    if !history.is_empty() {
        let _ = write!(
            out,
            r#"<div data-key="history" class="flex flex-col items-center gap-1 w-full"><span class="text-micro text-site-text-muted uppercase tracking-wider font-bold">{}</span><div class="flex gap-1 flex-wrap justify-center" dir="ltr">"#,
            esc(t.s("history", "History"))
        );
        for n in history[history.len().saturating_sub(15)..].iter().map(int) {
            let ground = match colour(n) {
                "red" => "bg-casino-red",
                "green" => "bg-casino-green-hover",
                _ => "bg-casino-felt",
            };
            let _ = write!(
                out,
                r#"<span class="inline-flex items-center justify-center w-6 h-6 sm:w-7 sm:h-7 rounded-full text-tiny sm:text-micro font-bold text-casino-ink {ground}">{}</span>"#,
                label_of(n)
            );
        }
        out += "</div></div>";
    }

    let players = by_seat(table);
    if !players.is_empty() {
        out += r#"<div data-key="players" class="flex flex-wrap justify-center gap-2 w-full">"#;
        let payouts = list(table.store.get("lastRoundResult"), "payouts");
        for player in players {
            let me = table.store.get("myUserId") == &player["userId"];
            let payout = payouts.iter().find(|p| p["userId"] == player["userId"]);
            let ink = if me { "text-site-accent" } else { "text-site-text" };
            let name = if me { t.s("you", "You") } else { str(player, "userName") };
            let _ = write!(
                out,
                r#"<div data-key="{}" class="flex flex-col items-center gap-0.5 p-2 rounded-site-sm{}"><div class="flex items-center gap-1">{}<span class="text-xs font-bold truncate max-w-15 {ink}">{}</span></div>"#,
                esc(str(player, "userId")),
                if me { " bg-site-surface/50" } else { "" },
                avatar(player, "w-4 h-4 rounded-full"),
                esc(name),
            );
            let total = num(player, "totalBetThisRound");
            if total > 0 {
                let _ = write!(
                    out,
                    r#"<div class="flex items-center gap-0.5">{}<span class="text-micro text-site-warning font-bold">{total}</span></div>"#,
                    coin("w-3 h-3")
                );
            }
            if let Some(payout) = payout.filter(|_| phase == "results") {
                let net = num(payout, "netGain");
                if net > 0 {
                    let _ = write!(
                        out,
                        r#"<span class="text-micro text-site-success font-bold animate-bounce">+{}</span>"#,
                        num(payout, "payout")
                    );
                } else if net < 0 {
                    let _ =
                        write!(out, r#"<span class="text-micro text-site-danger font-bold" dir="ltr">{net}</span>"#);
                }
            }
            out += "</div>";
        }
        out += "</div>";
    }
    out + "</div>"
}
