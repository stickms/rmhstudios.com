//! What stands for a `%variable%` a HUD names and nothing here knows: something that reads like the real thing, a time
//! where the name says time and a number where it says count. It is made from the name, so it stays from one frame to
//! the next.

use crate::js::{is_space, parse_int, show};
use crate::state::CLASSES;

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A whole number from `from` to `to`, by the name.
fn pick(name: &str, from: i64, to: i64) -> i64 {
    let mix = |h: i64, unit: u16| i64::from((h as i32 ^ i32::from(unit)).wrapping_mul(16_777_619));
    let h = name.encode_utf16().fold(2_166_136_261, mix);
    from + h.abs() % (to - from + 1)
}

fn with_comma(n: i64) -> String {
    if n < 1000 { n.to_string() } else { format!("{},{:03}", n / 1000, n % 1000) }
}

/// The name of the class that a text begins with the number of, from 1.
fn class(number: &str) -> Option<String> {
    let at = (parse_int(number)? - 1.0).rem_euclid(CLASSES.len() as f64);
    // A number without end has no class.
    (!at.is_nan()).then(|| capital(CLASSES[at as usize % CLASSES.len()].word()))
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

pub fn placeholder(raw: &str) -> String {
    let name = raw.to_lowercase();
    let number = |from, to| pick(&name, from, to).to_string();
    let has = |of: &[&str]| of.iter().any(|part| name.contains(part));
    let ends = |of: &[&str]| of.iter().any(|end| name.ends_with(end));
    let mut parts = name.split('_');

    if let Some(rest) = name.strip_prefix("classrecord") {
        match rest.split_at(digits(rest)) {
            ("", _) => {}
            (_, "value") => return with_comma(pick(&name, 1, 9999)),
            (n, "label") => return class(n).unwrap_or_default(),
            _ => {}
        }
    }
    if let Some(rest) = name.strip_prefix("classbarlabel").filter(|rest| digits(rest) > 0) {
        return class(rest).unwrap_or_default();
    }
    if name.strip_prefix("num").is_some_and(|rest| CLASSES.iter().any(|class| class.word() == rest)) {
        return number(0, 3);
    }
    if name.starts_with("stat_") {
        return with_comma(pick(&name, 100, 4800));
    }
    let is_time = |part| matches!(part, "time" | "timer" | "countdown" | "timeleft" | "duration");
    if parts.clone().any(is_time) || ends(&["time"]) {
        return format!("{}:{:02}", pick(&name, 0, 9), pick(&[&name, "s"].concat(), 0, 59));
    }
    if has(&["price", "cost", "credits", "currency", "money", "bonus"]) {
        return with_comma(pick(&name, 50, 1500));
    }
    if has(&["health"]) {
        return number(25, 125);
    }
    if has(&["percent", "pct", "ratio"]) {
        return [&number(5, 95), "%"].concat();
    }
    if matches!(parts.clone().next_back(), Some("level" | "rank" | "tier")) {
        return number(1, 100);
    }
    const COUNTS: [&str; 14] = [
        "page", "curpage", "slot", "index", "num", "count", "total", "points", "score", "kills", "deaths", "wave",
        "quantity", "respec",
    ];
    if parts.any(|part| COUNTS.iter().any(|count| part.starts_with(count)))
        || ends(&["count", "score", "points", "number", "total"])
    {
        return number(1, 30);
    }
    // The name of `of`, whatever stands between the two words.
    let name_of = |of: &str| name.split_once(of).is_some_and(|(_, rest)| rest.contains("name"));
    let who = ["playername", "username", "killername", "victimname", "scorername", "nemesisname", "targetname"];
    let words = if has(&who) || name == "name" {
        "Player"
    } else if has(&["mapname"]) {
        "cp_dustbowl"
    } else if has(&["maptype", "gametype", "gamemode"]) {
        "Control Points"
    } else if name_of("item") || has(&["collectionname"]) {
        "Item Name"
    } else if name_of("team") {
        if has(&["blue"]) { "BLU" } else { "RED" }
    } else if has(&["ellipses"]) {
        "..."
    } else {
        // The name itself, so that it can be read: `rank_possibility` is `Rank Possibility`.
        let words = raw.split(|c| c == '_' || is_space(c)).filter(|word| !word.is_empty());
        return words.map(capital).collect::<Vec<_>>().join(" ");
    };
    words.to_owned()
}

/// Minutes and seconds.
pub(crate) fn clock(seconds: f64) -> String {
    let all = seconds.floor().max(0.0);
    let left = all % 60.0;
    let between = if left < 10.0 { ":0" } else { ":" };
    [show((all / 60.0).floor()).as_str(), between, &show(left)].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_what_stands_for_it() {
        let said = ["ClassRecord3Label", "classbarlabel10x", "rank_possibility", "killerName", "team_name_blue"];
        assert_eq!(said.map(placeholder), ["Pyro", "Scout", "Rank Possibility", "Player", "BLU"]);
        // The TypeScript has "undefined" for a class before the first.
        assert_eq!(placeholder("classbarlabel0"), "Spy");
        assert!(placeholder(&format!("classbarlabel{}", "9".repeat(400))).is_empty());
        assert_eq!([clock(272.0), clock(7.9), clock(-3.0)], ["4:32", "0:07", "0:00"]);
    }
}
