//! What bounds the error reports (`lib/client-errors.ts`) and makes their address safe to log (`lib/feedback-scrub.ts`).

use std::collections::HashMap;

const MAX_PER_SESSION: u32 = 25;
const DEDUPE_MS: f64 = 10_000.0;

/// Keeps a render loop from spamming the sink: a cap per page, and one report per signature per ten seconds.
#[derive(Default)]
pub struct Limit {
    sent: u32,
    recent: HashMap<String, f64>,
}

impl Limit {
    pub fn allows(&mut self, message: &str, source: &str, now: f64) -> bool {
        let signature: String = message.chars().chain("::".chars()).chain(source.chars()).take(300).collect();
        if self.recent.get(&signature).is_some_and(|last| now - last < DEDUPE_MS) {
            return false;
        }
        self.recent.insert(signature, now);
        if self.recent.len() > 100 {
            self.recent.clear();
        }
        if self.sent >= MAX_PER_SESSION {
            return false;
        }
        self.sent += 1;
        true
    }
}

/// Paths whose segment after these is itself a credential (`*` is any one segment).
const CAPABILITY_PATHS: [(&[&str], &str); 7] = [
    (&["tf2", "hud-editor", "s"], ":token"),
    (&["rmhmusic", "r"], ":token"),
    (&["c", "*", "invite"], ":code"),
    (&["groups", "join"], ":code"),
    (&["controller"], ":code"),
    (&["marathon"], ":shareId"),
    (&["api", "auth", "reset-password"], ":token"),
];

/// A path without its credential segment, and with repeated slashes folded.
pub fn scrub_path(path: &str) -> String {
    let mut parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (before, placeholder) in CAPABILITY_PATHS {
        let matches = parts.len() > before.len()
            && before.iter().zip(&parts).all(|(want, part)| *want == "*" || want.eq_ignore_ascii_case(part));
        if matches {
            parts[before.len()] = placeholder;
        }
    }
    let end = if path.len() > 1 && path.ends_with('/') && !parts.is_empty() { "/" } else { "" };
    ["/", &parts.join("/"), end].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_credential_in_a_path_is_not_reported() {
        for (from, to) in [
            ("/", "/"),
            ("/c/rust/invite/abc", "/c/rust/invite/:code"),
            ("//C//x//INVITE//abc/more", "/C/x/INVITE/:code/more"),
            ("/marathon/123", "/marathon/:shareId"),
            ("/api/auth/reset-password/t0k", "/api/auth/reset-password/:token"),
            ("/controller/", "/controller/"),
            ("/privacy", "/privacy"),
        ] {
            assert_eq!(scrub_path(from), to, "{from}");
        }
    }

    #[test]
    fn the_same_error_is_reported_once_in_ten_seconds_and_a_page_reports_25() {
        let mut limit = Limit::default();
        assert!(limit.allows("a", "x", 0.0) && limit.allows("a", "y", 1.0));
        assert!(!limit.allows("a", "x", 9_999.0));
        assert!(limit.allows("a", "x", 10_001.0));
        let more = (0..40).filter(|n| limit.allows(&n.to_string(), "x", 20_000.0)).count();
        assert_eq!(more, 22);
    }
}
