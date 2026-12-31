//! `sprites.ts` (the written story's cast) and `sprites/` (the packs of a generated one). Addresses are from the site's
//! root, as they are with no CDN.

use super::data::{SPRITES, under};
use super::rng::Rng;
use super::tables::Pack;

const ROOT: &str = "/sprites/versecraft/";

pub fn pack(id: &str) -> Option<&'static Pack> {
    SPRITES.packs.0.iter().find(|p| p.id.0 == id)
}

fn address(pack: &Pack, file: &str) -> String {
    [ROOT, &pack.url, file, ".", &pack.ext].concat()
}

/// A pack's picture for a feeling, `neutral` for one it does not have.
pub fn sprite_url(pack_id: &str, emotion: &str) -> Option<String> {
    let pack = pack(pack_id)?;
    let file = under(pack.emotions.0, emotion).or_else(|| under(pack.emotions.0, "neutral"))?;
    Some(address(pack, file))
}

/// Every picture of a pack once, to fetch before they are wanted.
pub fn pack_urls(pack_id: &str) -> Vec<String> {
    let Some(pack) = pack(pack_id) else { return Vec::new() };
    let mut files: Vec<&str> = Vec::new();
    for (_, file) in pack.emotions.iter() {
        if !files.contains(&file.0) {
            files.push(file.0);
        }
    }
    files.iter().map(|file| address(pack, file)).collect()
}

/// The picture of a character of the written story (`getSpritePath`). `pack` is `default` or `hoshiko`.
pub fn story_url(character: &str, expression: Option<&str>, pack: &str) -> Option<String> {
    let expression = expression.filter(|e| !e.is_empty());
    if pack == "hoshiko" {
        let mapped = expression.and_then(|e| under(SPRITES.hoshiko.0, e)).map_or("smile", |f| f.0);
        let file = if SPRITES.hoshiko_files.iter().any(|f| f.0 == mapped) { mapped } else { "smile" };
        return Some([ROOT, "hoshiko/", file, ".webp"].concat());
    }
    let files = under(SPRITES.files.0, character)?;
    let map = under(SPRITES.expressions.0, character)?;
    let mapped = expression.and_then(|e| under(map.0, e)).map_or("normal", |f| f.0);
    let file = if files.iter().any(|f| f.0 == mapped) { mapped } else { "normal" };
    Some([ROOT, character, "/", file, ".webp"].concat())
}

/// Hands each of a cast a look of their own (`sprites/assign.ts`).
#[derive(Default)]
pub struct Assigner {
    used: Vec<&'static str>,
    colors: Vec<&'static str>,
    faces: Vec<&'static str>,
}

impl Assigner {
    pub fn assign(&mut self, rng: &mut Rng, pronouns: &str, mature: bool) -> &'static Pack {
        let want = match pronouns {
            "she/her" => "feminine",
            "he/him" => "masculine",
            _ => "neutral",
        };
        let score = |p: &Pack| {
            let mut s = 0.0;
            if self.used.contains(&p.id.0) {
                s -= 1000.0;
            }
            if p.presentation.0 == want {
                s += 40.0;
            } else if p.presentation.0 == "neutral" || want == "neutral" {
                s += 12.0;
            } else {
                s -= 30.0;
            }
            if mature && p.age.0 == "mature" {
                s += 25.0;
            }
            if !mature && p.age.0 == "mature" {
                s -= 15.0;
            }
            if !self.colors.contains(&p.hair_color.0) {
                s += 18.0;
            }
            s - self.faces.iter().filter(|f| **f == p.face.0).count() as f64 * 8.0
        };
        let all: Vec<&'static Pack> = SPRITES.packs.0.iter().collect();
        let mut ranked: Vec<(&'static Pack, f64)> = rng.shuffle(&all).into_iter().map(|p| (p, score(p))).collect();
        // Highest first, equals as they were.
        kit::js::sort_few(&mut ranked, |(_, s)| -(*s as i64));
        let best = ranked[0].1;
        let top: Vec<&'static Pack> = ranked.iter().filter(|(_, s)| *s >= best - 10.0).map(|(p, _)| *p).collect();
        let chosen = rng.pick(&top).copied().unwrap_or(ranked[0].0);
        self.used.push(chosen.id.0);
        self.colors.push(chosen.hair_color.0);
        self.faces.push(chosen.face.0);
        chosen
    }
}
