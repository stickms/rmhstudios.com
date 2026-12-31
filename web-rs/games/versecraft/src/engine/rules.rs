//! Rules that the React screens have in them (`components/versecraft`).

use super::data::{CAST, SCENERY, character, under};
use super::generate::world::{Character, GenScene, Node, World};
use super::json::Ordered;
use super::scoring::round;
use super::tables;
use super::types::{Affinity, GenPoem, State, Word};

/// The character who would like a word most, whose colour tints its tile. None where every sum is zero.
pub fn best_character(word: &Word) -> Option<&'static tables::Character> {
    let mut best = ("", 0.0);
    for who in CAST.characters.iter() {
        let mut score = 0.0;
        for cat in &word.categories {
            if who.loved_word_categories.iter().any(|c| c.0 == cat) {
                score += 1.0;
            }
        }
        for tag in ["darkness", "sincerity"] {
            let likes = under(who.preferences.0, tag).copied().unwrap_or(0.0);
            score += likes * word.tags.get(tag).copied().unwrap_or(0.0);
        }
        if score > best.1 {
            best = (who.id.0, score);
        }
    }
    character(best.0)
}

/// Milliseconds a letter for a text speed, in the generated story and in the written one.
pub fn text_speed(speed: &str, generated: bool) -> f64 {
    match (speed, generated) {
        ("instant", _) => 0.0,
        ("fast", true) => 12.0,
        ("fast", false) => 15.0,
        ("slow", true) => 48.0,
        ("slow", false) => 50.0,
        (_, true) => 26.0,
        (_, false) => 30.0,
    }
}

/// The picture behind a scene of the generated story.
pub fn generated_background(environment: &str, time: &str) -> String {
    let variant = if time == "evening" || time == "night" { time } else { "day" };
    ["/sprites/versecraft/backgrounds/", environment, "_", variant, ".webp"].concat()
}

/// The picture behind a scene of the written story, and the colour under it.
pub fn story_background(background: &str, time: &str) -> (&'static str, &'static str) {
    let base = under(SCENERY.backgrounds.0, background).or_else(|| under(SCENERY.backgrounds.0, "club_room"));
    let variant = under(SCENERY.variants.0, background).and_then(|v| under(v.0, time));
    (variant.map_or_else(|| base.map_or("", |b| b.image.0), |v| v.0), base.map_or("", |b| b.fallback.0))
}

/// The CSS filter of a time of day.
pub fn time_filter(time: &str, generated: bool) -> &'static str {
    let table = if generated { SCENERY.generated_filters } else { SCENERY.filters };
    under(table.0, time).map_or("", |f| f.0)
}

/// Where the `i`th of `count` stands.
pub fn position(i: usize, count: usize, generated: bool) -> &'static str {
    match (count, i, generated) {
        (1, ..) => "center",
        (_, 0, _) => "left",
        (_, 1, true) | (_, 2.., false) => "right",
        _ => "center",
    }
}

/// The face a character has at a line.
pub fn emotion<'a>(who: &'a Character, node: &'a Node) -> &'a str {
    match &node.emotion {
        Some(emotion) if node.speaker.as_deref() == Some(&who.id) => emotion,
        _ => &who.emotional_default,
    }
}

/// Whether no choice is left in this chapter from here on, so that the next one's key is settled.
pub fn choices_committed(scenes: &[GenScene], scene: i64, node: i64) -> bool {
    let from = scene.max(0) as usize;
    !scenes.iter().enumerate().skip(from).any(|(s, sc)| {
        let start = if s as i64 == scene { node.max(0) as usize } else { 0 };
        sc.nodes.iter().skip(start).any(|n| n.choices.as_ref().is_some_and(|c| !c.is_empty()))
    })
}

/// A hex colour part of the way to white (0.45 in the name chips).
pub fn lighten(hex: &str, amount: f64) -> String {
    let h: String = hex.replacen('#', "", 1);
    let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h };
    let digits = b"0123456789abcdef";
    let mut out = String::from("#");
    for at in [0, 2, 4] {
        let c = h.get(at..at + 2).and_then(|p| u8::from_str_radix(p, 16).ok()).unwrap_or(0);
        let mixed = round(f64::from(c) + f64::from(255 - c) * amount).clamp(0.0, 255.0) as usize;
        out.push(digits[mixed >> 4] as char);
        out.push(digits[mixed & 15] as char);
    }
    out
}

/// Words chosen for a poem, as the line they make.
pub fn composed(poem: &GenPoem, selected: &[String]) -> String {
    selected
        .iter()
        .filter_map(|id| poem.words.iter().find(|w| w.id == *id))
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The most words of a poem moment, and the fewest.
pub const POEM_WORDS: (usize, usize) = (2, 6);

/// A pressed word of the poem moment.
pub fn toggle(selected: &mut Vec<String>, id: &str) {
    if let Some(at) = selected.iter().position(|had| had == id) {
        selected.remove(at);
    } else if selected.len() < POEM_WORDS.1 {
        selected.push(id.to_owned());
    }
}

/// The score of a poem moment and what is said to it.
pub fn poem_result(poem: &GenPoem, selected: &[String]) -> (f64, String) {
    let chosen: Vec<&Word> = poem.words.iter().filter(|w| selected.contains(&w.id)).collect();
    let mut syllables: Vec<f64> = Vec::new();
    let mut categories: Vec<&String> = Vec::new();
    for word in &chosen {
        if !syllables.contains(&word.syllables) {
            syllables.push(word.syllables);
        }
        for cat in &word.categories {
            if !categories.contains(&cat) {
                categories.push(cat);
            }
        }
    }
    let mut score = 50.0;
    score += (18.0 - (chosen.len() as f64 - 5.0).abs() * 6.0).max(0.0);
    score += syllables.len() as f64 * 4.0;
    score += (categories.len() as f64 * 3.0).min(16.0);
    let score = round(score).clamp(45.0, 100.0);
    let name = &poem.character_name;
    let said = if score >= 85.0 {
        [name, " goes still, then reads it again. \"You… how did you know to say it like that?\""].concat()
    } else if score >= 68.0 {
        [name, " smiles, something loosening in them. \"That's good. That's really good.\""].concat()
    } else {
        [name, " reads it twice. \"It's honest. That counts for more than you think.\""].concat()
    };
    (score, said)
}

/// The closeness a poem moment's score adds.
pub fn poem_gain(score: f64) -> f64 {
    round(score / 12.0)
}

/// The cast member closest to the player, the first of equals.
pub fn closest<'a>(world: &'a World, affinity: &Ordered<Affinity>) -> Option<&'a Character> {
    let of = |c: &Character| affinity.get(&c.id).map_or(0.0, |a| a.affinity);
    world.characters.iter().fold(None, |best, c| match best {
        Some(best) if of(c) <= of(best) => Some(best),
        _ => Some(c),
    })
}

/// How full a bond's bar is, in percent.
pub fn bond_percent(points: f64) -> f64 {
    round(points / 1800.0 * 100.0).min(100.0)
}

/// Words for the pool of a poem moment, from the world's tone and motifs.
pub fn poem_categories(world: &World) -> Vec<&'static str> {
    let text = [world.tone_tags.join(" "), world.motifs.join(" ")].join(" ").to_lowercase();
    let mut categories: Vec<&'static str> = Vec::new();
    let tables: [(&[&str], &[&str]); 4] = [
        (&["dark", "grief", "sorrow", "loss", "night", "tense", "ache"], &["night", "sorrow", "solitude"]),
        (&["hope", "warm", "bright", "joy", "tender"], &["light", "warmth", "flowers"]),
        (&["restless", "electric", "city", "loud"], &["urban", "fire", "rhythm"]),
        (&["dream", "surreal", "fleet", "wistful"], &["dreams", "moonlight", "ocean"]),
    ];
    for (words, add) in tables {
        if words.iter().any(|w| text.contains(w)) {
            for category in add {
                if !categories.contains(category) {
                    categories.push(category);
                }
            }
        }
    }
    if categories.is_empty() {
        categories = vec!["night", "light", "solitude", "warmth"];
    }
    categories
}

/// The prompt a new story is asked with (`WorldSetup`): the tone is part of it, and so of the seed's story.
pub fn toned_prompt(prompt: &str, intense: bool) -> String {
    let base = prompt.trim();
    if intense {
        return base.to_owned();
    }
    [base, " [Tone: keep it lighter and ultimately hopeful; avoid graphic darkness.]"].concat().trim().to_owned()
}

/// Whether the chapter's poem moment is due: every other chapter, once.
pub fn poem_due(state: &State) -> bool {
    if state.world.is_none() || state.mode != "generated" {
        return false;
    }
    let flag = ["poem_", &super::json::number(state.current_chapter_index as f64)].concat();
    let done = state.story_flags.get(&flag).is_some_and(|f| !matches!(f.0.as_str(), "false" | "0" | "\"\"" | "null"));
    state.current_chapter_index % 2 == 1 && !done
}
