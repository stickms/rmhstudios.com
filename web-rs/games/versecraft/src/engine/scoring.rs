//! `scoring.ts`, sum for sum.

use super::data::{CAST, under};
use super::json::Ordered;
use super::rng::Dice;
use super::types::{CharacterScore, PoemLine, PoemScore, Word};

pub const TAGS: [&str; 10] = [
    "darkness",
    "brightness",
    "complexity",
    "nature",
    "urban",
    "abstract",
    "concrete",
    "emotionIntensity",
    "humor",
    "sincerity",
];

/// `Math.round`, as a number.
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

pub fn grade(score: f64) -> &'static str {
    match score {
        s if s >= 90.0 => "S",
        s if s >= 75.0 => "A",
        s if s >= 60.0 => "B",
        s if s >= 45.0 => "C",
        s if s >= 30.0 => "D",
        _ => "F",
    }
}

fn reaction(grade: &str) -> &'static str {
    match grade {
        "S" => "absolutely loves",
        "A" => "really enjoys",
        "B" => "appreciates",
        "C" => "thinks it's okay",
        "D" => "isn't impressed by",
        _ => "dislikes",
    }
}

fn character_score(score: f64, change: f64) -> CharacterScore {
    let grade = grade(score);
    CharacterScore {
        score,
        grade: grade.to_owned(),
        affinity_change: change,
        reaction: reaction(grade).to_owned(),
        ..Default::default()
    }
}

fn alliteration(words: &[Word]) -> bool {
    if words.len() < 3 {
        return false;
    }
    let firsts: Vec<String> =
        words.iter().map(|w| w.text.chars().next().into_iter().flat_map(char::to_lowercase).collect()).collect();
    firsts.iter().any(|f| firsts.iter().filter(|other| *other == f).count() >= 3)
}

fn rhyming_pair(words: &[Word]) -> bool {
    words.iter().enumerate().any(|(i, w)| words[..i].iter().any(|before| before.rhyme_group == w.rhyme_group))
}

pub fn word_select(words: &[Word]) -> PoemScore {
    let profile: Vec<f64> = TAGS
        .iter()
        .map(|tag| words.iter().fold(0.0, |sum, w| sum + w.tags.get(tag).copied().unwrap_or(0.0)) / words.len() as f64)
        .collect();
    let (alliterates, rhymes) = (alliteration(words), rhyming_pair(words));
    let rare = words.iter().filter(|w| w.is_rare == Some(true)).count() as f64;
    let mut bonuses = Vec::new();
    for (yes, name) in [(alliterates, "Alliteration"), (rhymes, "Rhyming Pair"), (rare >= 2.0, "Literary Vocabulary")] {
        if yes {
            bonuses.push(name.to_owned());
        }
    }

    let mut scores = Ordered::default();
    for character in CAST.characters.iter() {
        let mut affinity = 0.0;
        for (tag, value) in TAGS.iter().zip(&profile) {
            affinity += under(character.preferences.0, tag).copied().unwrap_or(0.0) * value;
        }
        affinity /= TAGS.len() as f64;
        let mut category = 0.0;
        for word in words {
            for cat in &word.categories {
                if character.loved_word_categories.iter().any(|c| c.0 == cat) {
                    category += 0.02;
                }
                if character.hated_word_categories.iter().any(|c| c.0 == cat) {
                    category -= 0.03;
                }
            }
        }
        let rare_bonus = rare * 0.01;
        let mut points = 0.0;
        if alliterates {
            points += 0.05;
        }
        if rhymes {
            points += 0.05;
        }
        let raw: f64 = affinity + category + rare_bonus + points;
        let score = round((raw * 100.0).clamp(0.0, 100.0));
        let change = round(raw * 15.0) - 3.0;
        scores.insert(&character.id, character_score(score, change.clamp(-5.0, 15.0)));
    }
    let overall = round(scores.iter().fold(0.0, |sum, (_, s)| sum + s.score) / scores.0.len() as f64);
    PoemScore {
        score: overall,
        grade: grade(overall).to_owned(),
        character_scores: scores,
        bonuses,
        ..Default::default()
    }
}

pub fn line_arrange(lines: &[&PoemLine], optimal: &[Vec<String>], dice: &mut Dice) -> PoemScore {
    let ids: Vec<&String> = lines.iter().map(|l| &l.id).collect();
    let (mut flow, mut most) = (0.0_f64, 0.0);
    for pair in lines.windows(2) {
        let (before, now) = (pair[0], pair[1]);
        most += 1.0;
        if now.flows_well_after.contains(&before.id) {
            flow += 1.0;
        }
        if before.clashes_with.contains(&now.id) {
            flow -= 0.5;
        }
    }
    let flow = if most > 0.0 { flow / most } else { 0.0 };
    let opener = lines.first().is_some_and(|l| l.strong_opener);
    let closer = lines.last().is_some_and(|l| l.strong_closer);
    let mut structure = 0.0_f64;
    if opener {
        structure += 0.1;
    }
    if closer {
        structure += 0.1;
    }
    // The first of the highest, and only if it is in the second half.
    let highest = lines.iter().fold(f64::NEG_INFINITY, |h, l| h.max(l.emotional_intensity));
    let peak = lines.iter().position(|l| l.emotional_intensity == highest);
    let mut arc = 0.0_f64;
    if peak.is_some_and(|at| at as f64 >= lines.len() as f64 * 0.5) {
        arc += 0.15;
    }
    let perfect = optimal.iter().any(|order| order.len() == ids.len() && order.iter().zip(&ids).all(|(a, b)| a == *b));
    let bonus = if perfect { 0.2 } else { 0.0 };
    let raw: f64 = (flow * 0.5 + structure + arc + bonus).clamp(0.0, 1.0);
    let score = round(raw * 100.0);

    let mut scores = Ordered::default();
    for character in CAST.characters.iter() {
        let own = round(score * (0.8 + dice.draw() * 0.4));
        let change = (round(own / 100.0 * 12.0) - 2.0).clamp(-3.0, 12.0);
        let mut said = character_score(own.min(100.0), change);
        said.grade = grade(own.min(100.0)).to_owned();
        scores.insert(&character.id, said);
    }
    let mut bonuses = Vec::new();
    for (yes, name) in [(opener, "Strong Opening"), (closer, "Strong Closing"), (perfect, "Perfect Arrangement")] {
        if yes {
            bonuses.push(name.to_owned());
        }
    }
    PoemScore { score, grade: grade(score).to_owned(), character_scores: scores, bonuses, ..Default::default() }
}
