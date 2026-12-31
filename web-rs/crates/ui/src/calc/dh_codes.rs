//! What a join code of a hosted world looks like (`lib/worlds/rules.ts`).

/// No 0, O, 1 or I: people read these out to each other.
const LETTERS: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// What somebody typed, or a whole invite link, as it is stored. None when it cannot be a code.
pub fn read(typed: &str) -> Option<String> {
    let path = typed.trim().split(['?', '#']).next().unwrap_or_default();
    let last = path.split('/').rfind(|part| !part.is_empty()).unwrap_or_default();
    let code: String =
        last.to_uppercase().chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '\u{feff}').collect();
    (code.chars().count() == 8 && code.chars().all(|c| LETTERS.contains(c))).then_some(code)
}

/// `ABCD-EFGH`.
pub fn show(code: &str) -> String {
    let first: String = code.chars().take(4).collect();
    let rest: String = code.chars().skip(4).collect();
    format!("{first}-{rest}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_codes_and_links() {
        assert_eq!(read(" abcd-efgh ").as_deref(), Some("ABCDEFGH"));
        assert_eq!(read("https://rmhstudios.com/im/join/ABCD-2345?x=1").as_deref(), Some("ABCD2345"));
        assert_eq!(read("ABCD-EFG0"), None);
        assert_eq!(read("ABC"), None);
        assert_eq!(show("ABCDEFGH"), "ABCD-EFGH");
    }
}
