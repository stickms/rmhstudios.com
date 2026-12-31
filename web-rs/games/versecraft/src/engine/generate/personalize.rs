//! `gen/personalize.ts`: `{mc}`, `{they}` and the rest become the player's name and pronouns as a line is shown.

use crate::engine::data::{BANKS, under};
use crate::engine::rng::is_space;
use crate::engine::types::Settings;

#[derive(Clone, Debug, PartialEq)]
pub struct PronounSet {
    pub subject: String,
    pub object: String,
    pub possessive: String,
    pub possessive_pronoun: String,
    pub reflexive: String,
    pub contraction_be: String,
    pub contraction_have: String,
    pub plural: bool,
}

/// A preset, or one of the reader's own such as `ze/zir/zirs`.
pub fn pronoun_set(pronouns: &str, custom: &str) -> PronounSet {
    let parts: Vec<&str> = custom.trim().split(['/', ',']).map(str::trim).filter(|p| !p.is_empty()).collect();
    if let [subject, object, ..] = parts[..] {
        let possessive = parts.get(2).copied();
        return PronounSet {
            subject: subject.to_owned(),
            object: object.to_owned(),
            possessive: possessive.unwrap_or(object).to_owned(),
            possessive_pronoun: match (parts.get(3), possessive) {
                (Some(fourth), _) => (*fourth).to_owned(),
                (None, Some(third)) => third.to_owned(),
                (None, None) => [object, "s"].concat(),
            },
            reflexive: [object, "self"].concat(),
            contraction_be: [subject, "'re"].concat(),
            contraction_have: [subject, "'ve"].concat(),
            plural: true,
        };
    }
    let preset = under(BANKS.pronouns.0, pronouns).or_else(|| under(BANKS.pronouns.0, "they/them"));
    let of = |f: fn(&crate::engine::tables::Pronouns) -> &str| preset.map_or("", f).to_owned();
    PronounSet {
        subject: of(|p| &p.subject),
        object: of(|p| &p.object),
        possessive: of(|p| &p.possessive),
        possessive_pronoun: of(|p| &p.possessive_pronoun),
        reflexive: of(|p| &p.reflexive),
        contraction_be: of(|p| &p.contraction_be),
        contraction_have: of(|p| &p.contraction_have),
        plural: preset.is_some_and(|p| p.plural),
    }
}

fn sentence_start(before: &str) -> bool {
    match before.trim_end_matches(is_space).chars().next_back() {
        None => true,
        Some(c) => matches!(c, '.' | '!' | '?' | ':' | '"' | '\'' | '—' | '–' | '-' | '('),
    }
}

/// The text with its tokens filled in.
pub fn personalize(text: &str, name: &str, pronouns: &PronounSet) -> String {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    while let Some(open) = text[done..].find('{').map(|at| done + at) {
        let after = &text[open + 1..];
        let Some(close) = after.find('}') else { break };
        let key = after[..close].to_ascii_lowercase();
        let p = pronouns;
        let value = match key.as_str() {
            "mc" | "name" => Some((name, false)),
            "they" => Some((p.subject.as_str(), true)),
            "them" => Some((p.object.as_str(), true)),
            "their" => Some((p.possessive.as_str(), true)),
            "theirs" => Some((p.possessive_pronoun.as_str(), true)),
            "themself" | "themselves" => Some((p.reflexive.as_str(), true)),
            "they're" | "theyre" => Some((p.contraction_be.as_str(), true)),
            "they've" | "theyve" => Some((p.contraction_have.as_str(), true)),
            _ => None,
        };
        let Some((value, pronoun)) = value else {
            out.push_str(&text[done..=open]);
            done = open + 1;
            continue;
        };
        out.push_str(&text[done..open]);
        if pronoun && sentence_start(&text[..open]) {
            out.push_str(&super::fallback::cap(value));
        } else {
            out.push_str(value);
        }
        done = open + close + 2;
    }
    out.push_str(&text[done..]);
    out
}

/// A line as these settings show it (`makePersonalizer`).
pub fn for_settings(text: &str, settings: &Settings) -> String {
    let name = if settings.player_name.is_empty() { "You" } else { &settings.player_name };
    let set = pronoun_set(&settings.player_pronouns, settings.custom_pronouns.as_deref().unwrap_or(""));
    personalize(text, name, &set)
}
