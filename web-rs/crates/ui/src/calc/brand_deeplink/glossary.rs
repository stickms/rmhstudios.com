//! The pure functions of `data/glossary.ts`: dictionary order, the letter of the thumb index, and "see also".

/// A letter without its accent, for the Latin languages the site speaks.
fn unaccented(c: char) -> char {
    match c {
        'à'..='å' | 'ā' => 'a',
        'ç' | 'č' => 'c',
        'è'..='ë' | 'ē' => 'e',
        'ì'..='ï' | 'ī' => 'i',
        'ñ' => 'n',
        'ò'..='ö' | 'ō' => 'o',
        'ù'..='ü' | 'ū' => 'u',
        'ý' | 'ÿ' => 'y',
        'ё' => 'е',
        // A raised two sorts as the digit, before any letter.
        '²' => '2',
        other => other,
    }
}

/// Ignoring case and accents: near the order `localeCompare` gives at base strength.
pub fn sort_key(term: &str) -> String {
    term.chars().flat_map(char::to_lowercase).map(unaccented).collect()
}

/// The letter a headword is filed under.
pub fn letter_of(term: &str) -> String {
    sort_key(term).chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
}

/// `term` without its bracket.
pub fn plain(term: &str) -> &str {
    let trimmed = term.trim_end();
    match trimmed.strip_suffix(')').and_then(|t| t.rsplit_once('(')) {
        Some((base, _)) => base.trim_end(),
        None => term,
    }
}

/// What a definition can be found under: the headword, and a bracketed abbreviation.
fn keys_of(term: &str) -> Vec<&str> {
    let base = plain(term);
    let mut keys = vec![base];
    if base != term
        && let Some(inner) = term.trim_end().strip_suffix(')').and_then(|t| t.rsplit_once('(')).map(|(_, i)| i)
        && (2..=6).contains(&inner.len())
        && inner.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        keys.push(inner);
    }
    keys.retain(|key| key.chars().count() > 1);
    keys
}

/// Whether `text` has `key` as whole words, with an optional plural ending. Both are lower case.
fn mentions(text: &str, key: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    text.match_indices(key).any(|(at, _)| {
        let after = &text[at + key.len()..];
        !word(text[..at].chars().next_back())
            && ["es", "s", ""].iter().any(|end| after.strip_prefix(end).is_some_and(|rest| !word(rest.chars().next())))
    })
}

/// For each `(term, definition)`, the places of the other headwords its definition mentions, at most four.
pub fn see_also(terms: &[(&str, &str)]) -> Vec<Vec<usize>> {
    let lower = |s: &str| s.chars().flat_map(char::to_lowercase).collect::<String>();
    let keys: Vec<Vec<String>> = terms.iter().map(|(term, _)| keys_of(term).into_iter().map(lower).collect()).collect();
    terms
        .iter()
        .enumerate()
        .map(|(own, (_, definition))| {
            let definition = lower(definition);
            (0..terms.len())
                .filter(|&at| at != own && keys[at].iter().any(|key| mentions(&definition, key)))
                .take(4)
                .collect()
        })
        .collect()
}
