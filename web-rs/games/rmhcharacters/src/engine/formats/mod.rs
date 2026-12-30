//! The one entry point for files: what can be exported, and how an uploaded file is recognised and converted
//! (`formats/index.ts`).

pub mod dndbeyond;
pub mod foundry;
pub mod markdown;
pub mod pathbuilder;
pub mod util;

pub use util::{match_by_name, slug};

use super::factory::{clone_character, normalize_character};
use super::types::*;
use super::value::{Value, obj};
use super::{dnd5e as d5, pf2e as p2};

pub const NATIVE_FORMAT: &str = "rmhcharacters";
pub const NATIVE_VERSION: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Native,
    Foundry,
    Pathbuilder,
    Markdown,
}

/// `EXPORTS`: the format, its label and the systems it can write.
pub const EXPORTS: [(ExportFormat, &str, &[GameSystem]); 4] = [
    (ExportFormat::Native, "RMH Dungeons & Finders JSON", &[GameSystem::Dnd5e, GameSystem::Pf2e]),
    (ExportFormat::Foundry, "Foundry VTT actor", &[GameSystem::Dnd5e, GameSystem::Pf2e]),
    (ExportFormat::Pathbuilder, "Pathbuilder 2e JSON", &[GameSystem::Pf2e]),
    (ExportFormat::Markdown, "Markdown sheet", &[GameSystem::Dnd5e, GameSystem::Pf2e]),
];

#[derive(Clone, Debug, PartialEq)]
pub struct ExportFile {
    pub filename: String,
    pub mime: &'static str,
    pub body: String,
}

fn base_name(c: &Character) -> String {
    let name = if c.name.is_empty() { "character" } else { &c.name };
    let s = slug(name);
    if s.is_empty() { "character".to_owned() } else { s }
}

/// Err with the TypeScript's words for a format the system has not.
pub fn export_character(c: &Character, format: ExportFormat, env: &mut dyn Env) -> Result<ExportFile, &'static str> {
    let base = base_name(c);
    let json = |v: Value, suffix: &str| ExportFile {
        filename: format!("{base}{suffix}.json"),
        mime: "application/json",
        body: v.pretty(),
    };
    let md = |body: String| ExportFile { filename: format!("{base}.md"), mime: "text/markdown", body };
    Ok(match (format, c) {
        (ExportFormat::Native, _) => json(
            obj! { "format": NATIVE_FORMAT, "version": NATIVE_VERSION, "character": c.to_value() },
            ".rmhc",
        ),
        (ExportFormat::Foundry, Character::Dnd5e(c)) => {
            json(foundry::export_foundry_dnd5e(c, env), ".foundry-dnd5e")
        }
        (ExportFormat::Foundry, Character::Pf2e(c)) => json(foundry::export_foundry_pf2e(c, env), ".foundry-pf2e"),
        (ExportFormat::Markdown, Character::Dnd5e(c)) => md(markdown::dnd5e_markdown(c)),
        (ExportFormat::Markdown, Character::Pf2e(c)) => md(markdown::pf2e_markdown(c)),
        (ExportFormat::Pathbuilder, Character::Pf2e(c)) => {
            json(pathbuilder::export_pathbuilder(c), ".pathbuilder")
        }
        (ExportFormat::Pathbuilder, Character::Dnd5e(_)) => {
            return Err("Pathbuilder only reads Pathfinder characters.");
        }
    })
}

pub fn roster_bundle(characters: &[Character]) -> ExportFile {
    let all: Vec<Value> = characters.iter().map(Character::to_value).collect();
    ExportFile {
        filename: "rmhcharacters-roster.json".to_owned(),
        mime: "application/json",
        body: obj! { "format": NATIVE_FORMAT, "version": NATIVE_VERSION, "characters": Value::Arr(all) }.pretty(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportResult {
    pub characters: Vec<Character>,
    /// Which format the file was read as.
    pub source: &'static str,
}

/// Start at full HP when the file did not say.
fn finish(mut c: Character) -> Character {
    if c.hp.current > 0.0 {
        return c;
    }
    let max = match &c {
        Character::Dnd5e(c) => d5::max_hp(c),
        Character::Pf2e(c) => p2::max_hp(c),
    };
    c.base_mut().hp.current = max.into();
    c
}

/// Err is the `ImportError`'s message.
pub fn import_text(text: &str, env: &mut dyn Env) -> Result<ImportResult, &'static str> {
    let json = Value::parse(text).ok_or(
        "That file is not JSON. Import reads RMH Dungeons & Finders, Foundry VTT, Pathbuilder 2e and D&D Beyond JSON.",
    )?;
    let done = |list: Vec<Option<Character>>, source| {
        let characters: Vec<Character> = list.into_iter().flatten().map(finish).collect();
        if characters.is_empty() {
            Err("No character could be read from that file.")
        } else {
            Ok(ImportResult { characters, source })
        }
    };
    if json.get("format").str() == Some(NATIVE_FORMAT) {
        if let Value::Arr(all) = json.get("characters") {
            let list = all.iter().take(200).map(|c| normalize_character(c, env)).collect();
            return done(list, "RMH Dungeons & Finders roster");
        }
        return done(vec![normalize_character(json.get("character"), env)], "RMH Dungeons & Finders");
    }
    if matches!(json.get("system").str(), Some("dnd5e" | "pf2e")) && json.has("schemaVersion") {
        return done(vec![normalize_character(&json, env)], "RMH Dungeons & Finders");
    }
    if pathbuilder::is_pathbuilder(&json) {
        return done(vec![Some(pathbuilder::import_pathbuilder(&json, env).into())], "Pathbuilder 2e");
    }
    if foundry::is_foundry_actor(&json) {
        return if foundry::foundry_system_of(&json) == GameSystem::Pf2e {
            done(vec![Some(foundry::import_foundry_pf2e(&json, env).into())], "Foundry VTT (pf2e)")
        } else {
            done(vec![Some(foundry::import_foundry_dnd5e(&json, env).into())], "Foundry VTT (dnd5e)")
        };
    }
    if dndbeyond::is_dnd_beyond(&json) {
        return done(vec![dndbeyond::import_dnd_beyond(&json, env).map(Into::into)], "D&D Beyond");
    }
    Err("That JSON is not a character file this app recognises.")
}

/// Imported characters that collide with an existing id get a fresh one.
pub fn dedupe_ids(incoming: Vec<Character>, existing: &[Character], env: &mut dyn Env) -> Vec<Character> {
    incoming
        .into_iter()
        .map(|c| {
            if existing.iter().any(|e| e.id == c.id) { clone_character(&c, None, env) } else { c }
        })
        .collect()
}
