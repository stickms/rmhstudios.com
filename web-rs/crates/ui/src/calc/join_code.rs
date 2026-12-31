//! A world's join code (`lib/worlds/rules.ts`).

/// No 0, O, 1 or I: people read these out to each other.
const LETTERS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const LENGTH: usize = 8;

/// JavaScript's `\s` and `trim`.
fn space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// What somebody typed, or a whole invite link, as it is stored. None when it cannot be a code.
pub fn read(typed: &str) -> Option<String> {
    let path = typed.trim_matches(space).split(['?', '#']).next().unwrap_or_default();
    let last = path.split('/').rfind(|part| !part.is_empty()).unwrap_or_default();
    let code: String = last.to_uppercase().chars().filter(|c| !space(*c) && *c != '-').collect();
    (code.chars().count() == LENGTH && code.chars().all(|c| LETTERS.contains(c))).then_some(code)
}

/// `ABCD-EFGH`.
pub fn show(code: &str) -> String {
    let cut = code.char_indices().nth(4).map_or(code.len(), |(at, _)| at);
    [&code[..cut], "-", &code[cut..]].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_and_whole_links() {
        for typed in ["abcd-efgh", " ABCD EFGH ", "https://rmhstudios.com/join/ABCD-EFGH?x=1#y", "/im/join/abcdefgh/"] {
            assert_eq!(read(typed).as_deref(), Some("ABCDEFGH"), "{typed}");
        }
        for typed in ["", "ABCDEFG", "ABCDEFGHJ", "ABCDEFG0", "ABCDEFGI"] {
            assert_eq!(read(typed), None, "{typed}");
        }
        assert_eq!(show("ABCDEFGH"), "ABCD-EFGH");
        assert_eq!(show("ab"), "ab-");
    }
}
