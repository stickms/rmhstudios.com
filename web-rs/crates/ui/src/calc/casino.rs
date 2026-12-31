//! The coin tables' arithmetic (`features/casino/engine/*/logic.ts`, `lib/plinko-physics.ts`), for what a browser says
//! about cards, numbers and a ball the server has already decided, and the open tables a visitor watches, which the
//! server draws first and the browser reads again.

use serde_json::Value;

use super::html::esc;
use crate::i18n::use_t;

/// The games of `?game=`, in the order of the strip, with the names React shows in every language.
pub const GAMES: [(&str, &str); 5] = [
    ("plinko", "Plinko"),
    ("blackjack", "Blackjack"),
    ("holdem", "Hold'em"),
    ("baccarat", "Baccarat"),
    ("roulette", "Roulette"),
];

/// A card as the hubs send it, `{rank, suit}`.
pub fn card(value: &Value) -> Option<(&str, &str)> {
    Some((value["rank"].as_str()?, value["suit"].as_str()?))
}

/// A rank as a number, the ace high.
fn rank(rank: &str) -> u8 {
    match rank {
        "A" => 14,
        "K" => 13,
        "Q" => 12,
        "J" => 11,
        _ => rank.parse().unwrap_or(0),
    }
}

/// A blackjack hand's total, and whether an ace still counts eleven.
pub fn blackjack_value(cards: &[Value]) -> (u32, bool) {
    let (mut total, mut aces) = (0u32, 0u32);
    for (r, _) in cards.iter().filter_map(card) {
        total += u32::from(match rank(r) {
            14 => {
                aces += 1;
                11
            }
            n => n.min(10),
        });
    }
    while total > 21 && aces > 0 {
        total -= 10;
        aces -= 1;
    }
    (total, aces > 0)
}

/// `formatHandValue`.
pub fn blackjack_said(cards: &[Value]) -> String {
    let (value, soft) = blackjack_value(cards);
    match value {
        _ if cards.is_empty() => String::new(),
        22.. => "BUST".into(),
        21 if cards.len() == 2 => "BJ".into(),
        _ if soft => format!("soft {value}"),
        _ => value.to_string(),
    }
}

/// A baccarat hand's point.
pub fn baccarat_value(cards: &[Value]) -> u32 {
    cards
        .iter()
        .filter_map(card)
        .map(|(r, _)| match rank(r) {
            14 => 1,
            n @ 2..=9 => u32::from(n),
            _ => 0,
        })
        .sum::<u32>()
        % 10
}

fn run(ranks: &[u8]) -> Option<u8> {
    let mut held = [false; 15];
    for &r in ranks {
        held[usize::from(r.min(14))] = true;
    }
    held[1] = held[14];
    (5..=14).rev().find(|&high| (high - 4..=high).all(|r| held[r])).map(|high| high as u8)
}

/// The name of the best five of these cards (`evaluateBestHand`, `HAND_RANK_LABELS`).
pub fn hand_name(cards: &[Value]) -> Option<&'static str> {
    let cards: Vec<(u8, &str)> = cards.iter().filter_map(card).map(|(r, s)| (rank(r), s)).collect();
    if cards.len() < 5 {
        return None;
    }
    let ranks: Vec<u8> = cards.iter().map(|c| c.0).collect();
    let flush: Option<Vec<u8>> = ["H", "D", "C", "S"].into_iter().find_map(|suit| {
        let of: Vec<u8> = cards.iter().filter(|c| c.1 == suit).map(|c| c.0).collect();
        (of.len() >= 5).then_some(of)
    });
    let mut counts = [0u8; 15];
    for &r in &ranks {
        counts[usize::from(r.min(14))] += 1;
    }
    let of = |n: u8| counts.iter().filter(|&&c| c >= n).count();
    Some(match flush.as_deref().and_then(run) {
        Some(14) => "Royal Flush",
        Some(_) => "Straight Flush",
        None if of(4) > 0 => "Four of a Kind",
        None if of(3) > 0 && of(2) > 1 => "Full House",
        None if flush.is_some() => "Flush",
        None if run(&ranks).is_some() => "Straight",
        None if of(3) > 0 => "Three of a Kind",
        None if of(2) > 1 => "Two Pair",
        None if of(2) > 0 => "Pair",
        None => "High Card",
    })
}

/// A hand's rank as a result names it.
pub fn rank_label(key: &str) -> &'static str {
    match key {
        "high_card" => "High Card",
        "pair" => "Pair",
        "two_pair" => "Two Pair",
        "three_of_a_kind" => "Three of a Kind",
        "straight" => "Straight",
        "flush" => "Flush",
        "full_house" => "Full House",
        "four_of_a_kind" => "Four of a Kind",
        "straight_flush" => "Straight Flush",
        "royal_flush" => "Royal Flush",
        _ => "",
    }
}

/// 00 is -1.
pub const DOUBLE_ZERO: i64 = -1;

/// The American wheel, in order.
pub const WHEEL: [i64; 38] = [
    0,
    28,
    9,
    26,
    30,
    11,
    7,
    20,
    32,
    17,
    5,
    22,
    34,
    15,
    3,
    24,
    36,
    13,
    1,
    DOUBLE_ZERO,
    27,
    10,
    25,
    29,
    12,
    8,
    19,
    31,
    18,
    6,
    21,
    33,
    16,
    4,
    23,
    35,
    14,
    2,
];

pub fn number_label(n: i64) -> String {
    if n == DOUBLE_ZERO { "00".into() } else { n.to_string() }
}

pub fn number_colour(n: i64) -> &'static str {
    match n {
        ..=0 => "green",
        1 | 3 | 5 | 7 | 9 | 12 | 14 | 16 | 18 | 19 | 21 | 23 | 25 | 27 | 30 | 32 | 34 | 36 => "red",
        _ => "black",
    }
}

/// The numbers an outside bet covers (`getOutsideBetNumbers`).
pub fn outside(kind: &str) -> Vec<i64> {
    let all = 1..=36;
    match kind {
        "red" => all.filter(|&n| number_colour(n) == "red").collect(),
        "black" => all.filter(|&n| number_colour(n) == "black").collect(),
        "odd" => all.filter(|n| n % 2 == 1).collect(),
        "even" => all.filter(|n| n % 2 == 0).collect(),
        "low" => (1..=18).collect(),
        "high" => (19..=36).collect(),
        "dozen1" => (1..=12).collect(),
        "dozen2" => (13..=24).collect(),
        "dozen3" => (25..=36).collect(),
        "column1" => all.filter(|n| n % 3 == 1).collect(),
        "column2" => all.filter(|n| n % 3 == 2).collect(),
        "column3" => all.filter(|n| n % 3 == 0).collect(),
        _ => Vec::new(),
    }
}

/// The plinko board (`lib/plinko-physics.ts`): its sizes, pegs and fall.
pub mod plinko {
    pub const WIDTH: f64 = 390.0;
    pub const HEIGHT: f64 = 420.0;
    pub const BINS: usize = 5;
    pub const BALL: f64 = 8.0;
    pub const PEG: f64 = 4.0;
    pub const GROUND: f64 = HEIGHT - 40.0;
    pub const START: f64 = 20.0;
    pub const STEP_MS: f64 = 1000.0 / 60.0;

    pub fn pegs() -> Vec<(f64, f64)> {
        let mut pegs = Vec::new();
        for row in 0..6u8 {
            let y = f64::from(row + 1) / 7.0 * (HEIGHT - 60.0) + 20.0;
            pegs.push((PEG, y));
            pegs.push((WIDTH - PEG, y));
            let even = row % 2 == 0;
            for i in 0..if even { 7u8 } else { 8 } {
                pegs.push(((f64::from(i) + if even { 1.0 } else { 0.5 }) / 8.0 * WIDTH, y));
            }
        }
        pegs
    }

    /// Points of a fall, and the pegs it touched, each with its step.
    pub type Fall = (Vec<(f64, f64)>, Vec<(usize, usize)>);

    /// The ball's place after each step from `x` to the bins, and the pegs it touched, each with its step. The same
    /// sums as the server's, so it falls where the server said it would.
    pub fn fall(x: f64) -> Fall {
        let pegs = pegs();
        let (mut x, mut y, mut vx, mut vy) = (x, START, 0.0_f64, 30.0_f64);
        let (mut path, mut hits) = (vec![(x, y)], Vec::new());
        let dt = 1.0 / 60.0 / 3.0;
        let reach = BALL + PEG;
        // Eight seconds, as React's safety.
        while y < GROUND && path.len() <= 480 {
            for _ in 0..3 {
                vy = (vy + 900.0 * dt).min(500.0);
                x += vx * dt;
                y += vy * dt;
                if x < BALL {
                    (x, vx) = (BALL, vx.abs() * 0.5);
                }
                if x > WIDTH - BALL {
                    (x, vx) = (WIDTH - BALL, -vx.abs() * 0.5);
                }
                for (n, &(px, py)) in pegs.iter().enumerate() {
                    let (dx, dy) = (x - px, y - py);
                    let square = dx * dx + dy * dy;
                    if square < reach * reach && square > 0.01 {
                        let far = square.sqrt();
                        let (nx, ny) = (dx / far, dy / far);
                        let towards = vx * nx + vy * ny;
                        if towards >= 0.0 {
                            continue;
                        }
                        (x, y) = (px + nx * (reach + 0.5), py + ny * (reach + 0.5));
                        vx = (vx - 2.0 * towards * nx) * 0.55;
                        vy = (vy - 2.0 * towards * ny) * 0.55;
                        hits.push((n, path.len()));
                        break;
                    }
                }
            }
            path.push((x, y));
        }
        (path, hits)
    }
}

/// The open tables of a game, or what stands where they would (`SignedOutLobby.tsx`). Rows, not buttons: nothing here
/// is joinable without a session.
pub fn open_tables(rooms: &[Value]) -> String {
    let t = use_t("c-rmhcoins");
    if rooms.is_empty() {
        return format!(
            r#"<div class="cs-empty" data-slot="empty-state"><p>{}</p><p class="cs-dim">{}</p></div>"#,
            esc(t.s("no-open-tables", "No open tables right now")),
            esc(t.s("no-open-tables-body", "Sign in to open one — everyone else browsing will see it here.")),
        );
    }
    let mut out = String::from(r#"<ul class="cs-rows">"#);
    for room in rooms {
        let text = |name: &str| esc(room[name].as_str().unwrap_or_default());
        let number = |name: &str| room[name].as_u64().unwrap_or_default();
        let blinds = if number("bigBlind") > 0 {
            let said = t.with(
                "table-blinds",
                "{{small}}/{{big}} blinds",
                &[("small", &number("smallBlind")), ("big", &number("bigBlind"))],
            );
            format!(" · {}", esc(&said))
        } else {
            String::new()
        };
        let playing = if room["inProgress"] == true {
            format!(r#"<em>{}</em>"#, esc(t.s("in-progress", "In progress")))
        } else {
            String::new()
        };
        out += &format!(
            r#"<li class="cs-row"><p><bdi class="cs-name">{}</bdi><span class="cs-dim"><bdi>{}</bdi>{blinds}</span></p><p class="cs-dim">{playing}<b dir="ltr">{}/{}</b></p></li>"#,
            text("name"),
            text("ownerName"),
            number("playerCount"),
            number("maxPlayers"),
        );
    }
    out + "</ul>"
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn cards(said: &str) -> Vec<Value> {
        said.split(' ').map(|c| json!({"rank": &c[..c.len() - 1], "suit": &c[c.len() - 1..]})).collect()
    }

    #[test]
    fn hands_are_named() {
        assert_eq!(blackjack_said(&cards("AH 6D")), "soft 17");
        assert_eq!(blackjack_said(&cards("AH KD")), "BJ");
        assert_eq!(blackjack_said(&cards("KH QD 5S")), "BUST");
        assert_eq!(baccarat_value(&cards("AH 9D KS 7C")), 7);
        assert_eq!(hand_name(&cards("AH 2D 3S 4C 5H 9D KS")), Some("Straight"));
        assert_eq!(hand_name(&cards("AH KH QH JH 10H 2D 2S")), Some("Royal Flush"));
        assert_eq!(hand_name(&cards("2H 2D 2S 3C 3H")), Some("Full House"));
        assert_eq!(hand_name(&cards("2H 5H 7H 9H JH JD JS")), Some("Flush"));
        assert_eq!(hand_name(&cards("2H 2D")), None);
    }

    /// What `lib/plinko-physics.ts` gives for these starts: where, after how many steps, in which bin.
    const FALLS: [(f64, usize, usize); 6] =
        [(8.0, 163, 2), (100.0, 150, 0), (196.3, 161, 0), (250.25, 162, 3), (300.5, 80, 2), (382.0, 163, 2)];

    #[test]
    fn a_ball_falls_as_the_server_says() {
        assert_eq!(plinko::pegs().len(), 57);
        for (x, steps, bin) in FALLS {
            let (path, _) = plinko::fall(x);
            let &(end, y) = path.last().unwrap_or(&(0.0, 0.0));
            assert!(y >= plinko::GROUND, "{x}");
            assert_eq!((path.len() - 1, (end / 78.0) as usize), (steps, bin), "{x}");
        }
    }

    #[test]
    fn outside_bets_cover_what_they_say() {
        assert_eq!(outside("red").len(), 18);
        assert_eq!(outside("column3").last(), Some(&36));
        assert_eq!(WHEEL.len(), 38);
    }
}
