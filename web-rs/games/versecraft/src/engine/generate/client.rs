//! `gen/client.ts`: what the generation server is asked, and what of its answers is taken.

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

use super::world::*;
use crate::engine::json::{Ordered, read};

pub const WORLD: &str = "/api/versecraft/world";
pub const CHAPTER: &str = "/api/versecraft/chapter";
pub const OUTLINE: &str = "/api/versecraft/outline";
/// How long a request is waited for before the story is written here, in milliseconds.
pub const TIMEOUT: f64 = 45_000.0;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldRequest {
    pub seed: String,
    pub prompt: String,
    pub pronouns: String,
    pub attraction: String,
    pub with_opening: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterRequest {
    pub seed: String,
    pub index: f64,
    pub choice_path_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beat: Option<ChapterBeat>,
    pub ledger: Vec<LedgerEntry>,
    pub context: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening: Option<GenScene>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineRequest {
    pub seed: String,
    pub ledger: Vec<LedgerEntry>,
    pub from_act: f64,
}

/// An answer's text as an object. None for a failed request or what is no object.
pub fn object(text: Option<&str>) -> Option<Ordered<Raw>> {
    json::read(text?)
}

fn chapter_of(value: Option<&Raw>) -> Option<GenChapter> {
    let chapter: GenChapter = read(value?)?;
    chapter.scenes.iter().any(|s| !s.nodes.is_empty()).then_some(chapter)
}

/// The world, and its opening scene if it came along.
pub fn world(text: Option<&str>) -> Option<(World, Option<GenChapter>)> {
    let answer = object(text)?;
    let raw = answer.get("world")?;
    let parts: Ordered<Raw> = read(raw)?;
    let world: World = read(raw)?;
    if world.characters.is_empty() || parts.get("routePlan").is_none_or(|plan| plan.0 == "null") {
        return None;
    }
    let opening: Option<Ordered<Raw>> = answer.get("opening").and_then(read);
    let opening = opening.and_then(|o| {
        let mut chapter = chapter_of(o.get("chapter"))?;
        // `partial: !!data.opening.partial` is kept beside the chapter; the chapter has its own.
        let partial = o.get("partial").and_then(read::<bool>) == Some(true);
        chapter.rest.insert(OPENING_PARTIAL, Raw(partial.to_string()));
        Some(chapter)
    });
    Some((world, opening))
}

/// Where [`world`] leaves whether more of the opening is to come. Taken off before the chapter is kept.
pub const OPENING_PARTIAL: &str = "openingPartial";

/// A chapter and its entry of the ledger.
pub fn chapter(text: Option<&str>) -> Option<(GenChapter, Option<LedgerEntry>)> {
    let answer = object(text)?;
    let chapter = chapter_of(answer.get("chapter"))?;
    Some((chapter, answer.get("ledgerEntry").and_then(read::<Option<LedgerEntry>>).flatten()))
}

pub fn outline(text: Option<&str>) -> Option<ArcOutline> {
    let answer = object(text)?;
    let raw = answer.get("outline")?;
    let parts: Ordered<Raw> = read(raw)?;
    if !parts.get("chapters").is_some_and(|c| c.0.trim_start().starts_with('[')) {
        return None;
    }
    read(raw)
}
