//! What the mod tools work out before they ask: a read-along's parts, a recurring post's length, a saved response.

/// A part's label (`LABEL_MAX` of `lib/communities/read-along.ts`: a content warning less its prefix).
pub const LABEL_MAX: usize = 80 - "Spoilers: ".len();

/// Why a list of parts is refused.
#[derive(Debug, PartialEq)]
pub enum Problem {
    Count,
    Label,
    Range,
    Order,
}

/// A part as typed: its label and first and last page.
pub type Part = (String, Option<u32>, Option<u32>);

/// `partsProblem` of `lib/communities/read-along.ts`.
pub fn parts_problem(parts: &[Part], pages: u32) -> Option<Problem> {
    if !(2..=20).contains(&parts.len()) {
        return Some(Problem::Count);
    }
    let mut previous = 0;
    for (label, start, end) in parts {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > LABEL_MAX {
            return Some(Problem::Label);
        }
        let (Some(start), Some(end)) = (*start, *end) else { return Some(Problem::Range) };
        if start < 1 || end < start || end > pages {
            return Some(Problem::Range);
        }
        if start <= previous {
            return Some(Problem::Order);
        }
        previous = end;
    }
    None
}

/// Whether a recurring thread's title and body fit one post (`fitsPost`).
pub fn fits_post(title: &str, body: &str) -> bool {
    let (title, body) = (title.trim(), body.trim());
    let joined = if body.is_empty() { 0 } else { 2 + body.chars().count() };
    title.chars().count() + joined <= 280
}

/// What was typed as a list, one a line or between commas.
pub fn list(raw: &str) -> Vec<&str> {
    raw.split(['\n', ',']).map(str::trim).filter(|part| !part.is_empty()).collect()
}

/// A saved response with the member and the rule put in (`renderMacro`).
pub fn filled(body: &str, user: &str, reason: &str) -> String {
    let user = if user.is_empty() { "there" } else { user };
    let reason = if reason.is_empty() { "our community guidelines" } else { reason };
    let mut out = String::new();
    let mut rest = body;
    while let Some(at) = rest.find("{{") {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let named = from[2..].split_once("}}").and_then(|(name, after)| {
            let name = name.trim();
            if name.eq_ignore_ascii_case("user") {
                Some((user, after))
            } else if name.eq_ignore_ascii_case("reason") {
                Some((reason, after))
            } else {
                None
            }
        });
        match named {
            Some((value, after)) => {
                out.push_str(value);
                rest = after;
            }
            None => {
                out.push_str("{{");
                rest = &from[2..];
            }
        }
    }
    out.push_str(rest);
    out.chars().take(1000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(label: &str, start: u32, end: u32) -> Part {
        (label.to_owned(), Some(start), Some(end))
    }

    #[test]
    fn parts_follow_each_other_inside_the_book() {
        assert_eq!(parts_problem(&[part("a", 1, 2), part("b", 3, 4)], 4), None);
        assert_eq!(parts_problem(&[part("a", 1, 2)], 4), Some(Problem::Count));
        assert_eq!(parts_problem(&[part(" ", 1, 2), part("b", 3, 4)], 4), Some(Problem::Label));
        assert_eq!(parts_problem(&[part("a", 1, 2), part("b", 3, 5)], 4), Some(Problem::Range));
        assert_eq!(parts_problem(&[part("a", 1, 3), part("b", 3, 4)], 4), Some(Problem::Order));
    }

    #[test]
    fn a_post_holds_280_characters_title_and_body() {
        assert!(fits_post(&"a".repeat(280), ""));
        assert!(!fits_post(&"a".repeat(278), "b"));
    }

    #[test]
    fn a_saved_response_names_who_and_why() {
        assert_eq!(filled("Hi {{ User }}: {{reason}} {{x}}", "Ada", ""), "Hi Ada: our community guidelines {{x}}");
    }

    #[test]
    fn lists_are_split_at_lines_and_commas() {
        assert_eq!(list("a, b\n\n c ,"), ["a", "b", "c"]);
    }
}
