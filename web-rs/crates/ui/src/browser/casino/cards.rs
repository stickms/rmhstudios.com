//! What a table is laid with: cards that turn over, a seat's face and name, the countdowns and a session's ledger.

use serde_json::Value;

use super::{button, text};
use crate::calc::casino::card;
use crate::calc::flaps::flaps;
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::Variant;

fn suit(suit: &str) -> &'static str {
    match suit {
        "H" => "♥",
        "D" => "♦",
        "C" => "♣",
        _ => "♠",
    }
}

/// A card that turns over `delay` ms after it first appears. A new card in the same place is a new element.
pub fn face(value: &Value, delay: usize, small: bool) -> String {
    let Some((rank, of)) = card(value) else { return back(small) };
    let (rank, size) = (esc(rank), if small { " cs-card--sm" } else { "" });
    let pip = suit(of);
    let red = if of == "H" || of == "D" { " data-red" } else { "" };
    format!(
        r#"<span class="cs-card{size}" data-k="{rank}{}" role="img" aria-label="{rank}{pip}" style="--d:{delay}ms"><span class="cs-card__in" aria-hidden="true"><span class="cs-card__back"></span><span class="cs-card__face"{red}><b>{rank}</b><i>{pip}</i></span></span></span>"#,
        esc(of),
    )
}

pub fn back(small: bool) -> String {
    let size = if small { " cs-card--sm" } else { "" };
    format!(r#"<span class="cs-card cs-card--down{size}" data-k="down"><span class="cs-card__back"></span></span>"#)
}

/// A seat's picture and name, the reader's own as "You".
pub fn who(player: &Value, me: bool) -> String {
    let image = match player["avatarUrl"].as_str().filter(|u| !u.is_empty()) {
        Some(url) => format!(r#"<img class="cs-face" src="{}" alt="">"#, esc(url)),
        None => String::new(),
    };
    let name = if me { use_t("c-rmhcoins").s("you", "You") } else { text(player, "userName") };
    format!(r#"{image}<bdi class="cs-name">{}</bdi>"#, esc(name))
}

/// The seconds of a turn, urgent at five.
pub fn seconds(left: i64) -> String {
    let low = if left <= 5 { " cs-low" } else { "" };
    format!(r#"<span class="cs-clock{low}">{left}s</span>"#)
}

/// "Betting closes in 12s", its number on the board's flaps.
pub fn countdown(left: Option<i64>) -> String {
    let Some(left) = left else { return String::new() };
    let words = use_t("c-rmhcoins").s("betting-closes-in", "Betting closes in ");
    let low = if left <= 5 { " cs-low" } else { "" };
    format!(
        r#"<p class="cs-closes{low}" data-k="closes"><span>{}</span><span class="sr-only">{left}s</span><span class="cs-big" data-k="s{left}" aria-hidden="true">{}</span></p>"#,
        esc(words),
        flaps(&left.to_string()),
    )
}

/// A session's ledger, folded until it is asked for: one row a player, `(class, cells)`.
pub fn ledger(title: &str, open: bool, heads: [&str; 5], rows: &[(bool, [String; 5])]) -> String {
    let head = button(
        Variant::Ghost,
        "cs-ledger__head",
        &format!(r#"data-cs="ledger" aria-expanded="{open}""#),
        &format!(r#"{} <span aria-hidden="true">{}</span>"#, esc(title), if open { "▴" } else { "▾" }),
    );
    let mut out = format!(r#"<div class="cs-ledger" data-k="ledger">{head}"#);
    if open {
        out += "<div><table><thead><tr>";
        for head in heads {
            out += &format!(r#"<th scope="col">{}</th>"#, esc(head));
        }
        out += "</tr></thead><tbody>";
        for (me, cells) in rows {
            out += if *me { r#"<tr class="cs-me">"# } else { "<tr>" };
            for cell in cells {
                out += &format!("<td>{cell}</td>");
            }
            out += "</tr>";
        }
        out += "</tbody></table></div>";
    }
    out + "</div>"
}

/// A sum with its sign, told apart by more than its colour.
pub fn net(n: i64) -> String {
    match n {
        1.. => format!(r#"<b class="cs-good">+{n}</b>"#),
        0 => "<b>0</b>".into(),
        _ => format!(r#"<b class="cs-bad">{n}</b>"#),
    }
}
