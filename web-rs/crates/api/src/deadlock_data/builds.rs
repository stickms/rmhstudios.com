//! A member's build: the cleanup every write goes through, the share code, an in-game build and what was pasted to
//! import (`build.ts`).

use base64::Engine as _;
use serde::Serialize;

use super::object;
use crate::js::{self, Json};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub item_id: i64,
    pub note: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Phase {
    pub name: String,
    pub note: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub hero_id: i64,
    pub name: String,
    pub description: String,
    pub phases: Vec<Phase>,
    pub ability_order: Vec<i64>,
}

impl Draft {
    /// Every item, once, in the order they first appear.
    pub fn item_ids(&self) -> Vec<i64> {
        let mut out = Vec::new();
        for item in self.phases.iter().flat_map(|p| &p.items) {
            if !out.contains(&item.item_id) {
                out.push(item.item_id);
            }
        }
        out
    }

    /// Everything a member wrote in it, for the automatic screen.
    pub fn member_text(&self) -> String {
        let phases: Vec<(&str, &str, Vec<&str>)> = self
            .phases
            .iter()
            .map(|p| {
                let notes = p.items.iter().map(|i| i.note.as_deref().unwrap_or_default()).collect();
                (p.name.as_str(), p.note.as_deref().unwrap_or_default(), notes)
            })
            .collect();
        member_text(&self.name, &self.description, &phases)
    }
}

fn member_text(name: &str, description: &str, phases: &[(&str, &str, Vec<&str>)]) -> String {
    let mut parts = vec![name, description];
    for (name, note, items) in phases {
        parts.push(name);
        parts.push(note);
        parts.extend(items);
    }
    parts.retain(|p| !p.is_empty());
    parts.join("\n")
}

/// The same of phases as they are stored.
pub fn stored_text(name: &str, description: &str, phases: &Json) -> String {
    let text = |v: &Json, k: &str| v.get(k).and_then(Json::as_str).unwrap_or_default().to_owned();
    let owned: Vec<(String, String, Vec<String>)> = phases
        .as_array()
        .unwrap_or_default()
        .iter()
        .map(|p| {
            let items = p.get("items").and_then(Json::as_array).unwrap_or_default();
            (text(p, "name"), text(p, "note"), items.iter().map(|i| text(i, "note")).collect())
        })
        .collect();
    let phases: Vec<(&str, &str, Vec<&str>)> =
        owned.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), c.iter().map(String::as_str).collect())).collect();
    member_text(name, description, &phases)
}

fn pos_int(value: Option<&Json>) -> Option<i64> {
    let n = value?.as_f64()?;
    (n.fract() == 0.0 && n > 0.0 && n <= f64::from(u32::MAX)).then_some(n as i64)
}

fn control(c: char) -> bool {
    c <= '\u{1f}' || c == '\u{7f}'
}

/// The first `most` characters, trimmed.
fn cut(text: &str, most: usize) -> String {
    let head: String = js::trim(text).chars().take(most).collect();
    js::trim(&head).to_owned()
}

/// One line of text: control characters out, runs of space folded.
pub fn clean_line(value: Option<&Json>, most: usize) -> String {
    let Some(text) = value.and_then(Json::as_str) else { return String::new() };
    let words: Vec<&str> = text.split(|c| control(c) || js::is_space(c)).filter(|w| !w.is_empty()).collect();
    cut(&words.join(" "), most)
}

/// Text over lines: control characters but newlines out, at most one blank line together.
fn clean_text(value: Option<&Json>, most: usize) -> String {
    let Some(text) = value.and_then(Json::as_str) else { return String::new() };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if control(c) && c != '\n' {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
            continue;
        }
        in_run = false;
        if c == '\n' {
            out.truncate(out.trim_end_matches([' ', '\t']).len());
            if out.ends_with("\n\n") {
                continue;
            }
        }
        out.push(c);
    }
    cut(&out, most)
}

fn list(value: Option<&Json>) -> &[Json] {
    value.and_then(Json::as_array).unwrap_or_default()
}

fn is_row(value: &Json) -> bool {
    matches!(value, Json::Object(_))
}

/// Any build-shaped value into a draft the store takes, or the first problem: `hero`, `name`, `items`.
pub fn normalize(raw: &Json, known_items: Option<&dyn Fn(i64) -> bool>) -> Result<Draft, &'static str> {
    let hero_id = pos_int(raw.get("heroId")).filter(|_| is_row(raw)).ok_or("hero")?;
    let name = clean_line(raw.get("name"), 80);
    if name.is_empty() {
        return Err("name");
    }
    let mut phases: Vec<Phase> = Vec::new();
    for p in list(raw.get("phases")) {
        if !is_row(p) || phases.len() >= 8 {
            continue;
        }
        let mut items: Vec<Item> = Vec::new();
        for it in list(p.get("items")) {
            if !is_row(it) || items.len() >= 24 {
                continue;
            }
            let Some(item_id) = pos_int(it.get("itemId")) else { continue };
            if items.iter().any(|i| i.item_id == item_id) || known_items.is_some_and(|known| !known(item_id)) {
                continue;
            }
            items.push(Item { item_id, note: Some(clean_line(it.get("note"), 160)).filter(|n| !n.is_empty()) });
        }
        if items.is_empty() {
            continue;
        }
        phases.push(Phase {
            name: clean_line(p.get("name"), 40),
            note: Some(clean_text(p.get("note"), 400)).filter(|n| !n.is_empty()),
            items,
        });
    }
    if phases.is_empty() {
        return Err("items");
    }
    let ability_order = list(raw.get("abilityOrder")).iter().filter_map(|a| pos_int(Some(a))).take(32).collect();
    let description = clean_text(raw.get("description"), 2000);
    Ok(Draft { hero_id, name, description, phases, ability_order })
}

pub const SHARE_PREFIX: &str = "DLB1.";

/// A share code back into a build-shaped value for `normalize`, or None when it is not one.
pub fn decode_share_code(code: &str) -> Option<Json> {
    let trimmed = js::trim(code);
    let body = trimmed.strip_prefix(SHARE_PREFIX).filter(|_| js::len(trimmed) <= 24_000)?;
    // `atob` takes no length that leaves one character over, and minds no bits past the last byte.
    let lax = base64::engine::GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent);
    let engine = base64::engine::GeneralPurpose::new(&base64::alphabet::URL_SAFE, lax);
    let bytes = engine.decode(body).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    let c = Json::parse(text.strip_prefix('\u{feff}').unwrap_or(text).as_bytes()).filter(is_row)?;
    let at = |list: &[Json], i: usize| list.get(i).cloned().unwrap_or_default();
    let field = |k: &str| c.get(k).cloned().unwrap_or_default();
    let phases = list(c.get("p")).iter().filter_map(Json::as_array).map(|p| {
        let items = list(p.get(1)).iter().map(|i| match i.as_array() {
            Some(pair) => object([("itemId", at(pair, 0)), ("note", at(pair, 1))]),
            None => object([("itemId", i.clone())]),
        });
        object([("name", at(p, 0)), ("note", at(p, 2)), ("items", Json::Array(items.collect()))])
    });
    Some(object([
        ("heroId", field("h")),
        ("name", field("n")),
        ("description", field("d")),
        ("phases", Json::Array(phases.collect())),
        ("abilityOrder", field("a")),
    ]))
}

pub struct GameBuild {
    pub draft: Draft,
    pub build_id: i64,
    pub version: i64,
}

/// A `/v1/builds` entry, or its `hero_build`, as a draft.
pub fn from_game(entry: &Json) -> Option<GameBuild> {
    if !is_row(entry) {
        return None;
    }
    let b = entry.get("hero_build").filter(|b| is_row(b)).unwrap_or(entry);
    let build_id = pos_int(b.get("hero_build_id"))?;
    let hero_id = pos_int(b.get("hero_id"))?;
    let details = b.get("details");
    let field = |v: &Json, k: &str| v.get(k).cloned().unwrap_or_default();
    let name = Some(clean_line(b.get("name"), 80)).filter(|n| !n.is_empty());
    let phases = list(details.and_then(|d| d.get("mod_categories"))).iter().filter(|c| is_row(c)).map(|c| {
        let items = list(c.get("mods"))
            .iter()
            .filter(|m| is_row(m))
            .map(|m| object([("itemId", field(m, "ability_id")), ("note", field(m, "annotation"))]));
        object([("name", field(c, "name")), ("note", field(c, "description")), ("items", Json::Array(items.collect()))])
    });
    let order = details.and_then(|d| d.get("ability_order")).and_then(|o| o.get("currency_changes"));
    let order = list(order).iter().filter(|c| is_row(c)).map(|c| field(c, "ability_id"));
    let raw = object([
        ("heroId", Json::Number(hero_id as f64)),
        ("name", Json::String(name.unwrap_or_else(|| format!("Build {build_id}")))),
        ("description", field(b, "description")),
        ("phases", Json::Array(phases.collect())),
        ("abilityOrder", Json::Array(order.collect())),
    ]);
    let draft = normalize(&raw, None).ok()?;
    Some(GameBuild { draft, build_id, version: pos_int(b.get("version")).unwrap_or(0) })
}

pub enum Import {
    Code(String),
    Site(String),
    Game(i64),
}

/// The slug of `/deadlock/b/<slug>` in a link.
fn linked(text: &str) -> Option<&str> {
    text.match_indices("/deadlock/b/").find_map(|(at, mark)| {
        let rest = &text[at + mark.len()..];
        let end = rest.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).unwrap_or(rest.len());
        let ends = rest[end..].is_empty() || rest[end..].starts_with(['/', '?', '#']);
        ((6..=16).contains(&end) && ends).then(|| &rest[..end])
    })
}

/// `(?:(?:build\s*)?(?:id)?\s*[:#]?\s*)?(\d{1,10})`, whole, in any case.
fn game_id(text: &str) -> Option<i64> {
    let lower = text.to_ascii_lowercase();
    let digits = lower.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (before, number) = (&lower[..digits], &lower[digits..]);
    let mut rest = before;
    if let Some(after) = rest.strip_prefix("build") {
        rest = after.trim_start_matches(js::is_space);
    }
    rest = rest.strip_prefix("id").unwrap_or(rest).trim_start_matches(js::is_space);
    rest = rest.strip_prefix([':', '#']).unwrap_or(rest).trim_start_matches(js::is_space);
    if !rest.is_empty() || !(1..=10).contains(&number.len()) {
        return None;
    }
    number.parse().ok().filter(|id| *id > 0 && *id <= i64::from(u32::MAX))
}

/// A share code, a link to a build here, or an in-game build id.
pub fn parse_import(text: &str) -> Option<Import> {
    let t = js::trim(text);
    if t.starts_with(SHARE_PREFIX) {
        return Some(Import::Code(t.to_owned()));
    }
    if let Some(slug) = linked(t) {
        return Some(Import::Site(slug.to_owned()));
    }
    game_id(t).map(Import::Game)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(text: &str) -> String {
        format!("{SHARE_PREFIX}{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text))
    }

    #[test]
    fn a_share_code_is_read_and_cleaned() {
        let code = encode(r#"{"h":1,"n":" a\tb ","p":[["Lane",[5,[5,"x"],[6,"y"]]]],"a":[3,-1]}"#);
        let draft = normalize(&decode_share_code(&code).unwrap(), None).ok().unwrap();
        assert_eq!((draft.name.as_str(), draft.item_ids(), draft.ability_order.clone()), ("a b", vec![5, 6], vec![3]));
        assert_eq!(draft.member_text(), "a b\nLane\ny");
        assert!(decode_share_code("DLB1.!!").is_none());
    }

    #[test]
    fn what_was_pasted_is_told_apart() {
        assert!(matches!(parse_import(" Build ID: 42 "), Some(Import::Game(42))));
        assert!(matches!(parse_import("x/deadlock/b/abc123?a"), Some(Import::Site(s)) if s == "abc123"));
        assert!(parse_import("build 42 now").is_none() && parse_import("0").is_none());
    }
}
