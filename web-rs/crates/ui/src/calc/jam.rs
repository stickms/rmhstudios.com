//! What a site admin may still change of a game jam (`lib/competitive/jam-edit.ts`; the server holds the same rule) and
//! what a theme shortlist must be (`validateCandidates`).

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rule {
    Free,
    /// A deadline once the jam has started: it may only move later.
    Later,
    /// And why.
    Locked(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub title: Rule,
    pub description: Rule,
    pub theme: Rule,
    pub starts_at: Rule,
    pub submit_ends_at: Rule,
    pub rating_ends_at: Rule,
    pub vote_opens_at: Rule,
}

impl Rules {
    pub fn nothing(&self) -> bool {
        [
            self.title,
            self.description,
            self.theme,
            self.starts_at,
            self.submit_ends_at,
            self.rating_ends_at,
            self.vote_opens_at,
        ]
        .iter()
        .all(|r| matches!(r, Rule::Locked(_)))
    }
}

/// `vote_open`: a theme vote whose opening time has passed, or that has none.
pub fn rules(phase: &str, theme_voting: bool, vote_open: bool) -> Rules {
    use Rule::{Free, Later, Locked};
    let all = |rule| Rules {
        title: rule,
        description: rule,
        theme: rule,
        starts_at: rule,
        submit_ends_at: rule,
        rating_ends_at: rule,
        vote_opens_at: rule,
    };
    match phase {
        "done" => all(Locked("ended")),
        "upcoming" => Rules {
            theme: if theme_voting { Locked("voting-theme") } else { Free },
            vote_opens_at: match (theme_voting, vote_open) {
                (false, _) => Locked("no-vote"),
                (true, true) => Locked("vote-opened"),
                (true, false) => Free,
            },
            ..all(Free)
        },
        _ => Rules {
            description: Free,
            submit_ends_at: if phase == "open" { Later } else { Locked("started") },
            rating_ends_at: Later,
            ..all(Locked("started"))
        },
    }
}

/// What is wrong with a shortlist: `count`, `empty`, `length` or `duplicate`.
pub fn shortlist(texts: &[String]) -> Result<Vec<String>, &'static str> {
    let texts: Vec<String> = texts.iter().map(|t| t.trim().to_owned()).collect();
    if !(3..=12).contains(&texts.len()) {
        return Err("count");
    }
    if texts.iter().any(String::is_empty) {
        return Err("empty");
    }
    if texts.iter().any(|t| t.encode_utf16().count() > 120) {
        return Err("length");
    }
    let mut keys: Vec<String> = texts.iter().map(|t| theme_key(t)).collect();
    keys.sort();
    keys.dedup();
    if keys.len() != texts.len() {
        return Err("duplicate");
    }
    Ok(texts)
}

/// Two themes are one when this is the same.
pub fn theme_key(text: &str) -> String {
    text.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_each_phase_leaves() {
        assert!(rules("done", false, false).nothing());
        let open = rules("open", false, false);
        assert_eq!(open.submit_ends_at, Rule::Later);
        assert_eq!(open.title, Rule::Locked("started"));
        assert_eq!(rules("rating", false, false).submit_ends_at, Rule::Locked("started"));
        assert_eq!(rules("upcoming", true, false).vote_opens_at, Rule::Free);
        assert_eq!(rules("upcoming", true, true).theme, Rule::Locked("voting-theme"));
    }

    #[test]
    fn a_shortlist() {
        let of = |v: &[&str]| shortlist(&v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert_eq!(of(&["a", "b"]), Err("count"));
        assert_eq!(of(&["a", "b", " "]), Err("empty"));
        assert_eq!(of(&["a", "b", "A "]), Err("duplicate"));
        assert!(of(&["a", "b", "c"]).is_ok());
    }
}
