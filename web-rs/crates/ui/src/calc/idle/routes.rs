//! Which pages take part in the idle takeover (`features/mjify/idle/routes.ts`).

use crate::i18n::URL_LOCALES;

const STILL_SECTIONS: [&str; 18] = [
    "/games",
    "/rmh-capital",
    "/rmh-cars",
    "/homes",
    "/rmh-datacenter",
    "/rmh-research",
    "/rmh-pmc",
    "/adaptive-intelligence",
    "/deeplink",
    "/elections",
    "/rmh-fashion",
    "/rebar-rutabaga",
    "/rmhladder",
    "/med",
    "/design",
    "/black-lives-matter",
    "/rmhcode",
    "/rmexchange",
];

const SUPPRESSED: [&str; 12] = [
    "/mjify",
    "/canvas",
    "/lights-out/b",
    "/lights-out/new",
    "/rmh-cars/drive",
    "/rmh-cars/ride",
    "/rmh-fashion/studio",
    "/med/ask",
    "/med/live",
    "/med/practice",
    "/rmhcode/auth",
    "/rmexchange/trade",
];

/// The path without its language (`/es/games` is `/games`).
pub fn without_locale(path: &str) -> &str {
    for code in URL_LOCALES {
        if let Some(rest) = path.strip_prefix('/').and_then(|path| path.strip_prefix(code)) {
            if rest.is_empty() {
                return "/";
            }
            if rest.starts_with('/') {
                return rest;
            }
        }
    }
    path
}

/// Whole segments, in any letter case.
fn under(path: &str, entries: &[&str]) -> bool {
    let path = path.to_lowercase();
    entries.iter().any(|entry| path.strip_prefix(entry).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')))
}

/// A suppressed path never takes part. Otherwise every page in the site shell does, and a page outside it does only when
/// it is in a still section.
pub fn allowed(path: &str, in_site_shell: bool) -> bool {
    !under(path, &SUPPRESSED) && (in_site_shell || under(path, &STILL_SECTIONS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::idle::CONSTANTS_TS;

    fn listed(name: &str) -> Vec<&str> {
        let from = CONSTANTS_TS.split(&format!("export const {name} = [")).nth(1).unwrap();
        from.split("] as const")
            .next()
            .unwrap()
            .lines()
            .filter_map(|line| line.trim().strip_prefix('\'')?.split('\'').next())
            .collect()
    }

    #[test]
    fn the_lists_are_the_typescript_ones() {
        assert_eq!(listed("IDLE_STILL_SECTIONS"), STILL_SECTIONS);
        assert_eq!(listed("IDLE_SUPPRESSED_PATHS"), SUPPRESSED);
    }

    #[test]
    fn suppressed_paths_and_their_children_never_take_part() {
        for path in SUPPRESSED {
            for in_shell in [true, false] {
                assert!(!allowed(path, in_shell), "{path}");
                assert!(!allowed(&format!("{path}/x"), in_shell), "{path}/x");
            }
        }
    }

    #[test]
    fn whole_segments_in_any_case() {
        assert!(allowed("/med/asking", false));
        assert!(!allowed("/med/ask", false));
        assert!(!allowed("/gamesx", false));
        assert!(!allowed("/CANVAS", true));
        assert!(!allowed("/Lights-Out/new", true));
        assert!(!allowed("/Mjify", false));
        assert!(allowed("/Games/store", false));
    }

    #[test]
    fn the_shell_and_the_still_sections() {
        assert!(allowed("/help", true));
        assert!(allowed("/", true));
        assert!(!allowed("/help", false));
        for path in STILL_SECTIONS {
            assert!(allowed(path, false) && allowed(&format!("{path}/child"), false), "{path}");
        }
        for path in ["/balatro", "/hearthworks", "/tf2/play", "/daily/alibi", "/rmhbox"] {
            assert!(!allowed(path, false), "{path}");
        }
    }

    #[test]
    fn a_language_is_not_part_of_the_path() {
        assert_eq!(without_locale("/es/mjify"), "/mjify");
        assert_eq!(without_locale("/es"), "/");
        assert_eq!(without_locale("/espresso"), "/espresso");
    }
}
