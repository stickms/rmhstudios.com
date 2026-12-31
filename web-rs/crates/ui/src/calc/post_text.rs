//! A discussion post's text in pieces: `:title-motif:` emoticons for titles its author owns (`splitEmotes` in
//! `lib/games/customize.ts`) and `@handle` mentions of members (`tokenizeMentions` in `lib/games/thread-text.ts`).

/// `EMOTE_MOTIFS`.
pub const MOTIFS: [&str; 6] = ["circle", "triangle", "diamond", "hex", "star", "ring"];

#[derive(Debug, PartialEq)]
pub enum Piece<'a> {
    Text(&'a str),
    Emote { game: &'a str, motif: &'a str },
    Mention { handle: &'a str },
}

/// `hueFromString`: a title's own hue.
pub fn hue(text: &str) -> u32 {
    text.encode_utf16().fold(0, |hue, unit| (hue * 31 + u32::from(unit)) % 360)
}

/// Where the next token stands: its bytes, the title and the motif.
fn token(text: &str, from: usize) -> Option<(usize, usize, &str, &str)> {
    let bytes = text.as_bytes();
    let mut at = from;
    while let Some(colon) = text.get(at..)?.find(':').map(|i| at + i) {
        let mut end = colon + 1;
        while bytes.get(end).is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-') {
            end += 1;
        }
        if bytes.get(end) == Some(&b':')
            && let Some((game, motif)) = text.get(colon + 1..end).and_then(|run| run.rsplit_once('-'))
            && MOTIFS.contains(&motif)
            && game.starts_with(|c: char| c != '-')
        {
            return Some((colon, end + 1, game, motif));
        }
        at = colon + 1;
    }
    None
}

fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The text before, between and after the mentions `known` answers for.
fn mentions<'a>(text: &'a str, known: &dyn Fn(&str) -> bool, out: &mut Vec<Piece<'a>>) {
    let bytes = text.as_bytes();
    let mut last = 0;
    for (at, _) in text.match_indices('@') {
        let before = at.checked_sub(1).and_then(|i| bytes.get(i));
        if before.is_some_and(|b| word(*b) || *b == b'@') {
            continue;
        }
        let rest = bytes.get(at + 1..).unwrap_or_default();
        let long = rest.iter().take(30).take_while(|b| word(**b)).count();
        let Some(handle) = text.get(at + 1..at + 1 + long).filter(|h| !h.is_empty() && known(h)) else { continue };
        if let Some(plain) = text.get(last..at).filter(|t| !t.is_empty()) {
            out.push(Piece::Text(plain));
        }
        out.push(Piece::Mention { handle });
        last = at + 1 + long;
    }
    if let Some(plain) = text.get(last..).filter(|t| !t.is_empty()) {
        out.push(Piece::Text(plain));
    }
}

/// A token is an emoticon only for a title the author owns; anyone else's stays as typed.
pub fn pieces<'a>(text: &'a str, owned: &[String], known: &dyn Fn(&str) -> bool) -> Vec<Piece<'a>> {
    let mut out = Vec::new();
    let (mut last, mut from) = (0, 0);
    while let Some((start, end, game, motif)) = token(text, from) {
        from = end;
        if !owned.iter().any(|title| title == game) {
            continue;
        }
        mentions(text.get(last..start).unwrap_or_default(), known, &mut out);
        out.push(Piece::Emote { game, motif });
        last = end;
    }
    mentions(text.get(last..).unwrap_or_default(), known, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::Piece::{Emote, Mention, Text};
    use super::*;

    #[test]
    fn emotes_are_the_authors_own() {
        let owned = ["a-b".to_owned()];
        let none = |_: &str| false;
        assert_eq!(
            pieces("x :a-b-star: :c-star: y", &owned, &none),
            [Text("x "), Emote { game: "a-b", motif: "star" }, Text(" :c-star: y")]
        );
        assert_eq!(
            pieces(":A-star: ::a-b-hex:", &owned, &none),
            [Text(":A-star: :"), Emote { game: "a-b", motif: "hex" }]
        );
        // As the pattern's global match does: a token that was not theirs has used up its closing colon.
        assert_eq!(pieces(":c-star:a-b-star:", &owned, &none), [Text(":c-star:a-b-star:")]);
    }

    #[test]
    fn mentions_are_members_only() {
        let known = |h: &str| h.eq_ignore_ascii_case("sam");
        assert_eq!(pieces("@Sam, hi @bo", &[], &known), [Mention { handle: "Sam" }, Text(", hi @bo")]);
        assert_eq!(
            pieces("a@sam.com @@sam é@sam", &[], &known),
            [Text("a@sam.com @@sam é"), Mention { handle: "sam" }]
        );
    }

    #[test]
    fn a_title_keeps_its_hue() {
        assert_eq!(hue("a"), 97);
        assert_eq!(hue("ab"), (97 * 31 + 98) % 360);
    }
}
