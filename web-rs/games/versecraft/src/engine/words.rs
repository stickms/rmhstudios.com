//! `words.ts`: the words are a table.

use super::data::WORDS;
use super::json::Ordered;
use super::rng::Dice;
use super::scoring::TAGS;
use super::tables::WordRow;
use super::types::Word;

/// A row as a save holds it.
pub fn word(row: &WordRow) -> Word {
    let mut tags = Ordered::default();
    for (name, value) in TAGS.iter().zip(row.tags) {
        tags.insert(name, value);
    }
    Word {
        id: row.id.0.to_owned(),
        text: row.text.0.to_owned(),
        syllables: row.syllables,
        part_of_speech: row.part_of_speech.0.to_owned(),
        tags,
        categories: row.categories.iter().map(|c| c.0.to_owned()).collect(),
        rhyme_group: row.rhyme_group.0.to_owned(),
        stress_pattern: row.stress_pattern.0.to_owned(),
        is_rare: row.is_rare,
        is_profound: row.is_profound,
        is_sensory: row.is_sensory,
        is_musical: row.is_musical,
        is_weird: row.is_weird,
        rest: Ordered::default(),
    }
}

/// `count` words, about six in ten of them from the categories asked for.
pub fn pool(count: usize, preferred: &[&str], dice: &mut Dice) -> Vec<Word> {
    let (mut matches, mut others): (Vec<&WordRow>, Vec<&WordRow>) =
        WORDS.0.iter().partition(|w| preferred.iter().any(|cat| w.categories.iter().any(|c| c.0 == *cat)));
    dice.shuffle(&mut matches);
    dice.shuffle(&mut others);

    let from_matches = (count as f64 * 0.6).ceil() as usize;
    let from_matches = from_matches.min(matches.len());
    let from_others = (count - from_matches).min(others.len());
    let mut result: Vec<&WordRow> =
        matches.iter().take(from_matches).chain(others.iter().take(from_others)).copied().collect();
    while result.len() < count {
        let next = if result.len() < matches.len() {
            matches.get(result.len())
        } else if others.len() > from_others {
            (from_others + result.len()).checked_sub(count).and_then(|at| others.get(at))
        } else {
            None
        };
        let Some(next) = next else { break };
        result.push(next);
    }
    dice.shuffle(&mut result);
    result.into_iter().take(count).map(word).collect()
}

pub fn by_id(id: &str) -> Option<&'static WordRow> {
    WORDS.0.iter().find(|w| w.id.0 == id)
}

/// The words of these ids, those there are.
pub fn by_ids(ids: &[String]) -> Vec<Word> {
    ids.iter().filter_map(|id| by_id(id)).map(word).collect()
}
