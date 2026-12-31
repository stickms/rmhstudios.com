//! `lib/rmhark-ai/persona.ts`, and how what a model wrote is cleaned. The lists are in `tables.json`, which the
//! comparison test keeps equal to the TypeScript's.

use std::sync::LazyLock;

use serde::Deserialize;
use site_api::js;

use super::rng::Rng;

pub const MAX_POST_CHARS: usize = 280;
pub const MAX_REPLY_CHARS: usize = 500;

#[derive(Deserialize)]
pub struct Named {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub rules: String,
    #[serde(default)]
    pub weight: f64,
}

#[derive(Deserialize)]
pub struct Business {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tables {
    pub avatar_styles: Vec<String>,
    pub themes: Vec<String>,
    pub voices: Vec<Named>,
    pub temperaments: Vec<String>,
    pub quirks: Vec<String>,
    pub habits: Vec<Named>,
    pub shapes: Vec<String>,
    pub leans: Vec<Named>,
    pub name_styles: Vec<Named>,
    pub archetypes: Vec<Named>,
    pub typing: Vec<Named>,
    pub avatar_queries: Vec<String>,
    pub banner_queries: Vec<String>,
    pub reserved: Vec<String>,
    pub businesses: Vec<Business>,
    pub news_limits: String,
    pub human_rules: String,
}

pub static TABLES: LazyLock<Tables> =
    LazyLock::new(|| serde_json::from_str(include_str!("tables.json")).expect("tables.json is what the test wrote"));

/// The first of `list` at which the sum of `share` passes `target`, else the last.
fn weighted(list: &[Named], target: f64, share: impl Fn(&Named) -> f64) -> &Named {
    let mut acc = 0.0;
    for one in list {
        acc += share(one);
        if target < acc {
            return one;
        }
    }
    &list[list.len() - 1]
}

fn lean(u: f64) -> &'static Named {
    let total: f64 = TABLES.leans.iter().map(|l| l.weight).sum();
    let u = if u.is_finite() { u } else { 0.0 };
    weighted(&TABLES.leans, u.clamp(0.0, 1.0) * total, |l| l.weight)
}

pub fn name_style(r: f64) -> &'static Named {
    weighted(&TABLES.name_styles, r, |s| s.weight)
}

fn typing(r: f64) -> &'static Named {
    let total: f64 = TABLES.typing.iter().map(|h| h.weight).sum();
    weighted(&TABLES.typing, r, |h| h.weight / total)
}

fn politics_line(lean: &Named) -> String {
    format!("POLITICS ({}): {}", lean.label, lean.rules)
}

pub fn name_style_line(style: &Named) -> String {
    format!("NAME STYLE ({}): {}. Never a real public figure's name as your own.", style.label, style.rules)
}

fn typing_line(habit: &Named) -> String {
    format!("TYPING ({}): {}.", habit.id, habit.rules)
}

/// The lines of `text` as a `^` with the `m` flag sees them.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
}

fn has_politics(persona: &str) -> bool {
    lines(persona).any(|line| {
        line.strip_prefix("POLITICS (")
            .and_then(|rest| rest.split_once(')'))
            .is_some_and(|(_, after)| after.starts_with(':'))
    })
}

pub fn has_name_style(persona: &str) -> bool {
    lines(persona).any(|line| line.starts_with("NAME STYLE ("))
}

fn read_typing(persona: &str) -> Option<&'static Named> {
    let id = lines(persona).find_map(|line| {
        let (id, after) = line.strip_prefix("TYPING (")?.split_once(')')?;
        let plain = !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
        (plain && after.starts_with(':')).then_some(id)
    })?;
    TABLES.typing.iter().find(|h| h.id == id)
}

fn end_trimmed(text: &str) -> &str {
    text.trim_end_matches(js::is_space)
}

pub fn with_name_style(persona: &str, style: &Named) -> String {
    if has_name_style(persona) {
        return persona.to_owned();
    }
    let (base, line) = (end_trimmed(persona), name_style_line(style));
    if base.is_empty() { line } else { format!("{base}\n{line}") }
}

/// FNV-1a over UTF-16, with an avalanche, as a draw in [0, 1).
fn seed_to_unit(seed: &str) -> f64 {
    let mut h: u32 = 0x811c_9dc5;
    for unit in seed.encode_utf16() {
        h = (h ^ u32::from(unit)).wrapping_mul(0x0100_0193);
    }
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    f64::from(h) / 4_294_967_296.0
}

/// `botPromptPersona`: the stored persona, plus any axis an old bot lacks.
pub fn prompt_persona(persona: &str, bot: &str) -> String {
    if persona.is_empty() {
        return String::new();
    }
    let mut out = persona.to_owned();
    if !has_politics(&out) {
        let line = politics_line(lean(seed_to_unit(bot)));
        let base = end_trimmed(&out);
        out = if base.is_empty() { line } else { format!("{base}\n{line}") };
    }
    if read_typing(&out).is_none() {
        let line = typing_line(typing(seed_to_unit(&format!("typing:{bot}"))));
        out = format!("{}\n{line}", end_trimmed(&out));
    }
    out
}

/// A freshly rolled bot (`BotPersonaSpec`).
pub struct Spec {
    pub theme: &'static str,
    voice: &'static Named,
    temperament: &'static str,
    archetype: &'static Named,
    quirk: &'static str,
    habit: &'static Named,
    politics: &'static Named,
    name_style: &'static Named,
    typing: &'static Named,
}

pub fn roll(rng: &Rng) -> Spec {
    // In the order of the TypeScript's literal: each takes a draw.
    let theme = rng.item(&TABLES.themes);
    let voice = rng.item(&TABLES.voices);
    let temperament = rng.item(&TABLES.temperaments);
    let archetype = rng.item(&TABLES.archetypes);
    let quirk = rng.item(&TABLES.quirks);
    let habit = rng.item(&TABLES.habits);
    let politics = lean(rng.next());
    let _avatar_style = rng.item(&TABLES.avatar_styles);
    let name_style = name_style(rng.next());
    let typing = typing(rng.next());
    Spec { theme, voice, temperament, archetype, quirk, habit, politics, name_style, typing }
}

impl Spec {
    pub fn compose(&self) -> String {
        [
            format!("THEME: {}.", self.theme),
            format!("TEMPERAMENT: {}.", self.temperament),
            format!("ARCHETYPE ({}): {}", self.archetype.label, self.archetype.rules),
            format!("QUIRK: {}.", self.quirk),
            format!("VOICE ({}): {}", self.voice.label, self.voice.rules),
            format!("ACTIVITY: {}.", self.habit.label),
            politics_line(self.politics),
            name_style_line(self.name_style),
            typing_line(self.typing),
        ]
        .join("\n")
    }

    /// `composePersonaForProfile`.
    pub fn for_profile(&self) -> String {
        [
            format!("THEME: {}.", self.theme),
            format!("TEMPERAMENT: {}.", self.temperament),
            format!("ARCHETYPE: {} — {}", self.archetype.label, self.archetype.rules),
            format!("QUIRK: {}.", self.quirk),
            format!("VOICE: {} — {}", self.voice.label, self.voice.rules),
            name_style_line(self.name_style),
        ]
        .join("\n")
    }
}

/// `text.replace(/[class]+/g, with)`: each run of at least `least` characters that `is` takes.
pub fn squeeze(text: &str, is: impl Fn(char) -> bool, least: usize, with: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    let mut count = 0;
    for c in text.chars().map(Some).chain([None]) {
        match c {
            Some(c) if is(c) => {
                run.push(c);
                count += 1;
            }
            c => {
                if count >= least {
                    out.push_str(with);
                } else {
                    out.push_str(&run);
                }
                run.clear();
                count = 0;
                out.extend(c);
            }
        }
    }
    out
}

fn blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Without a leading "Post:", "Reply:" and the like.
fn unlabelled(text: &str) -> &str {
    let rest = text.trim_start_matches(js::is_space);
    for label in ["post", "reply", "comment", "tweet", "response"] {
        if let Some(head) = rest.get(..label.len())
            && head.eq_ignore_ascii_case(label)
            && let Some(after) = rest[label.len()..].trim_start_matches(js::is_space).strip_prefix(':')
        {
            return after.trim_start_matches(js::is_space);
        }
    }
    text
}

/// `cleanGeneratedText`.
pub fn clean(raw: &str, max: usize) -> String {
    let mut text = unlabelled(js::trim(raw));
    for (open, close) in [('"', '"'), ('\'', '\''), ('“', '”'), ('`', '`')] {
        if text.starts_with(open) && text.ends_with(close) && js::len(text) > 1 {
            text = js::trim(&text[open.len_utf8()..text.len() - close.len_utf8()]);
            break;
        }
    }
    let text = squeeze(&squeeze(text, blank, 1, " "), |c| c == '\n', 3, "\n\n");
    let text = js::trim(&text);
    if js::len(text) <= max {
        return text.to_owned();
    }
    let mut slice = js::head(text, max);
    if let Some(space) = slice.rfind(' ')
        && js::len(&slice[..space]) as i64 > max as i64 - 40
    {
        slice = &slice[..space];
    }
    js::trim(slice).to_owned()
}

fn dash(c: char) -> bool {
    c == '—' || c == '–'
}

/// `(\d)\s*[–—]\s*(\d)` to `$1-$2`.
fn ranges(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let space = |mut at: usize| {
        while at < chars.len() && js::is_space(chars[at]) {
            at += 1;
        }
        at
    };
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        if chars[at].is_ascii_digit() {
            let mark = space(at + 1);
            if chars.get(mark).copied().is_some_and(dash) {
                let next = space(mark + 1);
                if chars.get(next).is_some_and(char::is_ascii_digit) {
                    out.extend([chars[at], '-', chars[next]]);
                    at = next + 1;
                    continue;
                }
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// `humanizeBotText`.
pub fn humanize(text: &str, persona: &str) -> String {
    let text = ranges(text);
    let mut parts = text.split(dash);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.truncate(end_trimmed(&out).len());
        out.push_str(" - ");
        out.push_str(part.trim_start_matches(js::is_space));
    }
    // `\s+-\s*$`
    if let Some(before) = end_trimmed(&out).strip_suffix('-')
        && before.ends_with(js::is_space)
    {
        out.truncate(end_trimmed(before).len());
    }
    let out = squeeze(&out, blank, 2, " ");
    let mut out = js::trim(&out).to_owned();
    match read_typing(persona).map(|h| h.id.as_str()) {
        Some("no-caps") => out = out.to_lowercase(),
        Some("no-periods") if out.ends_with('.') && !out.ends_with("..") => {
            out.pop();
        }
        _ => {}
    }
    out
}
