//! The request board's rules that the page and the browser both keep (`lib/requests/status.ts`).

pub const STATUSES: [&str; 5] = ["OPEN", "PLANNED", "IN_PROGRESS", "SHIPPED", "DECLINED"];
pub const SORTS: [&str; 3] = ["top", "new", "status"];

pub const TITLE: (usize, usize) = (6, 120);
pub const BODY: (usize, usize) = (10, 4000);
pub const NOTE: (usize, usize) = (10, 2000);

/// How long JavaScript says a trimmed line is: what the server's schema counts.
pub fn length(text: &str) -> usize {
    text.trim().encode_utf16().count()
}

#[derive(Debug, PartialEq)]
pub enum NoteProblem {
    Required,
    TooShort,
    TooLong,
}

/// Why `note` may not stand beside `status`, if it may not. The server refuses on the same.
pub fn note_problem(status: &str, note: &str) -> Option<NoteProblem> {
    let n = length(note);
    if n > NOTE.1 {
        Some(NoteProblem::TooLong)
    } else if !matches!(status, "SHIPPED" | "DECLINED") {
        None
    } else if n == 0 {
        Some(NoteProblem::Required)
    } else {
        (n < NOTE.0).then_some(NoteProblem::TooShort)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_request_needs_a_reason() {
        assert_eq!(note_problem("SHIPPED", "  "), Some(NoteProblem::Required));
        assert_eq!(note_problem("DECLINED", "no"), Some(NoteProblem::TooShort));
        assert_eq!(note_problem("DECLINED", "Not planned at all."), None);
        assert_eq!(note_problem("OPEN", ""), None);
        assert_eq!(note_problem("OPEN", &"x".repeat(2001)), Some(NoteProblem::TooLong));
    }
}
