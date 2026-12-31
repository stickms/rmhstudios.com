//! What one line of a prompt pack means for each game (`lib/party/pack-games.ts`), so the packs page shows a line that
//! cannot be used before the server refuses it.

use std::collections::HashSet;

/// A raw line is never longer than this, whatever the game.
const RAW_MAX: usize = 400;
const ALIASES: usize = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Game {
    WitWar,
    IdentityCrisis,
    HumanKeyboard,
}

pub const GAMES: [Game; 3] = [Game::WitWar, Game::IdentityCrisis, Game::HumanKeyboard];

impl Game {
    pub fn id(self) -> &'static str {
        match self {
            Self::WitWar => "wit-war",
            Self::IdentityCrisis => "identity-crisis",
            Self::HumanKeyboard => "human-keyboard",
        }
    }

    pub fn of(id: &str) -> Option<Self> {
        GAMES.into_iter().find(|game| game.id() == id)
    }

    /// The fewest usable lines a pack needs, and the most it holds.
    pub fn limits(self) -> (usize, usize) {
        match self {
            Self::IdentityCrisis => (20, 60),
            Self::WitWar | Self::HumanKeyboard => (12, 60),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    TooShort,
    TooLong,
    Empty,
    AliasTooShort,
    AliasTooLong,
    TooManyAliases,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LineError {
    /// Counting blank lines, so it is the line number in the text box.
    pub line: usize,
    pub why: Why,
    pub limit: usize,
}

#[derive(Default, Debug)]
pub struct Parsed {
    pub lines: Vec<String>,
    pub errors: Vec<LineError>,
    pub duplicates: usize,
    pub too_many: bool,
    pub ok: bool,
}

fn hidden(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Control characters become a space, the invisible direction marks go, and runs of space become one.
fn collapse(text: &str) -> String {
    let clean: String = text
        .chars()
        .filter(|c| !hidden(*c))
        .map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c })
        .collect();
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Lowercase letters and single spaces. `text` is already decomposed (NFKD): an accent is a mark of its own, dropped.
fn sentence(text: &str) -> String {
    let clean: String = text
        .chars()
        .filter(|c| !matches!(c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}'))
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_ascii_lowercase() { c } else { ' ' })
        .collect();
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line as it would be stored and what makes two the same.
fn read(game: Game, raw: &str, decomposed: &str) -> Result<(String, String), (Why, usize)> {
    let length = |s: &str| s.chars().count();
    match game {
        Game::WitWar => {
            let text = collapse(raw);
            match length(&text) {
                n if n < 8 => Err((Why::TooShort, 8)),
                n if n > 120 => Err((Why::TooLong, 120)),
                _ => Ok((text.clone(), text.to_lowercase())),
            }
        }
        Game::IdentityCrisis => {
            let mut parts = raw.split('|').map(collapse);
            let name = parts.next().unwrap_or_default();
            let aliases: Vec<String> = parts.filter(|a| !a.is_empty()).collect();
            match length(&name) {
                n if n < 2 => return Err((Why::TooShort, 2)),
                n if n > 60 => return Err((Why::TooLong, 60)),
                _ => {}
            }
            if aliases.len() > ALIASES {
                return Err((Why::TooManyAliases, ALIASES));
            }
            for alias in &aliases {
                match length(alias) {
                    n if n < 2 => return Err((Why::AliasTooShort, 2)),
                    n if n > 60 => return Err((Why::AliasTooLong, 60)),
                    _ => {}
                }
            }
            let key = name.to_lowercase();
            let mut whole = vec![name];
            whole.extend(aliases);
            Ok((whole.join(" | "), key))
        }
        Game::HumanKeyboard => {
            let text = sentence(decomposed);
            match text.len() {
                0 => Err((Why::Empty, 0)),
                n if n < 20 => Err((Why::TooShort, 20)),
                n if n > 60 => Err((Why::TooLong, 60)),
                _ => Ok((text.clone(), text)),
            }
        }
    }
}

/// A member's text box: lines split on newlines, blank lines skipped, numbers counting them. `decompose` is NFKD.
pub fn parse(game: Game, text: &str, decompose: impl Fn(&str) -> String) -> Parsed {
    let (min, max) = game.limits();
    let mut out = Parsed::default();
    let mut seen = HashSet::new();
    let mut entries = 0;
    for (i, raw) in text.lines().enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        entries += 1;
        let found = if raw.len() > RAW_MAX {
            let limit = match game {
                Game::WitWar => 120,
                Game::IdentityCrisis | Game::HumanKeyboard => 60,
            };
            Err((Why::TooLong, limit))
        } else {
            read(game, raw, &decompose(raw))
        };
        match found {
            Err((why, limit)) => out.errors.push(LineError { line: i + 1, why, limit }),
            Ok((line, key)) if seen.insert(key.clone()) => out.lines.push(line),
            Ok(_) => out.duplicates += 1,
        }
    }
    out.too_many = entries > max;
    out.ok = out.errors.is_empty() && !out.too_many && out.lines.len() >= min;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(game: Game, text: &str) -> Parsed {
        parse(game, text, str::to_owned)
    }

    #[test]
    fn a_line_is_numbered_where_it_was_typed_and_counted_once() {
        let read = run(Game::WitWar, "The worst thing to say\n\nshort\nthe WORST thing   to say");
        assert_eq!(read.lines, ["The worst thing to say"]);
        assert_eq!(read.errors, [LineError { line: 3, why: Why::TooShort, limit: 8 }]);
        assert_eq!(read.duplicates, 1);
        assert!(!read.ok);
    }

    #[test]
    fn aliases_and_sentences_are_made_as_the_server_stores_them() {
        assert_eq!(run(Game::IdentityCrisis, "Ada  Lovelace||Ada |").lines, ["Ada Lovelace | Ada"]);
        assert_eq!(run(Game::IdentityCrisis, "Ada | L").errors[0].why, Why::AliasTooShort);
        // An accent decomposed is dropped, not turned into a space.
        let read = run(Game::HumanKeyboard, "The cafe\u{301} on the corner, 24 hours!");
        assert_eq!(read.lines, ["the cafe on the corner hours"]);
        assert_eq!(run(Game::HumanKeyboard, "42 !!").errors[0].why, Why::Empty);
    }

    #[test]
    fn enough_good_lines_are_a_pack_and_too_many_are_not() {
        let lines = |n: usize| (0..n).map(|i| format!("Prompt number {i} here")).collect::<Vec<_>>().join("\n");
        assert!(run(Game::WitWar, &lines(12)).ok);
        assert!(!run(Game::WitWar, &lines(11)).ok);
        assert!(run(Game::WitWar, &lines(61)).too_many);
    }
}
