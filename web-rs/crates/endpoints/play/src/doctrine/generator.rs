//! `engine/puzzle-engine.ts`: the puzzles a seed makes, what of one is shown, and whether an answer is right. The words
//! and the arithmetic are a copy, held to the TypeScript's by `doctrine-puzzles.json`, which a test on each side reads.

use crate::fail::Fail;
use crate::js::{At, DAY, Json};

pub const MODES: [&str; 5] = ["alibi", "spectrum", "outcast", "chainlink", "impostor"];

/// `mulberry32`.
struct Rng(u32);

impl Rng {
    fn random(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    /// A whole number below `most`.
    fn below(&mut self, most: usize) -> usize {
        (self.random() * most as f64).floor() as usize
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }

    fn shuffle<T: Clone>(&mut self, of: &[T]) -> Vec<T> {
        let mut out = of.to_vec();
        for i in (1..out.len()).rev() {
            let j = self.below(i + 1);
            out.swap(i, j);
        }
        out
    }
}

/// `getSeedForDate`. `Math.abs` of the lowest int is one past the column, which the insert then refuses.
pub fn seed_for(date: &str, mode: &str) -> i64 {
    let input = format!("{date}:{mode}:doctrine");
    let hash =
        input.encode_utf16().fold(0i32, |hash, unit| (hash << 5).wrapping_sub(hash).wrapping_add(i32::from(unit)));
    i64::from(hash).abs()
}

/// `getDifficulty`: by the day of the week.
pub fn difficulty(date: At) -> usize {
    // 1970 began on a Thursday; Sunday is 0.
    match (date.0.div_euclid(DAY) + 4).rem_euclid(7) {
        1 => 1,
        2 => 2,
        3 | 4 => 3,
        5 | 6 => 4,
        _ => 5,
    }
}

const SUSPECTS: [&str; 16] = [
    "Alice", "Bob", "Charlie", "Diana", "Eve", "Frank", "Grace", "Hank", "Iris", "Jack", "Kate", "Leo", "Maya", "Nick",
    "Olivia", "Pete",
];
const LOCATIONS: [&str; 14] = [
    "Library", "Kitchen", "Garden", "Office", "Garage", "Attic", "Basement", "Balcony", "Pool", "Theater", "Workshop",
    "Rooftop", "Cellar", "Study",
];
const ACTIVITIES: [&str; 12] = [
    "reading",
    "cooking",
    "painting",
    "sleeping",
    "exercising",
    "calling someone",
    "watching TV",
    "writing",
    "cleaning",
    "playing music",
    "meditating",
    "working",
];
const WORDS: [&str; 32] = [
    "shadow", "light", "storm", "flame", "frost", "dream", "steel", "cloud", "stone", "river", "blade", "crown",
    "ghost", "pulse", "forge", "drift", "ember", "bloom", "void", "surge", "nexus", "prism", "omega", "alpha", "raven",
    "crypt", "tower", "field", "ocean", "chaos", "order", "night",
];
const SPECTRUMS: [(&str, &str); 7] = [
    ("Cold", "Hot"),
    ("Slow", "Fast"),
    ("Soft", "Hard"),
    ("Old", "New"),
    ("Small", "Large"),
    ("Simple", "Complex"),
    ("Quiet", "Loud"),
];
const CATEGORIES: [(&str, [&str; 5]); 5] = [
    ("elements", ["fire", "water", "earth", "wind", "lightning"]),
    ("colors", ["crimson", "azure", "emerald", "golden", "violet"]),
    ("weather", ["storm", "thunder", "rain", "snow", "fog"]),
    ("metals", ["steel", "iron", "copper", "silver", "gold"]),
    ("nature", ["river", "ocean", "forest", "mountain", "desert"]),
];
const DEFINITIONS: [(&str, &str); 12] = [
    ("nebula", "A cloud of gas and dust in space"),
    ("cascade", "A series of events each caused by the previous"),
    ("paradox", "A statement that contradicts itself"),
    ("entropy", "A measure of disorder in a system"),
    ("zenith", "The highest point reached"),
    ("epoch", "A period of time in history"),
    ("axiom", "A statement accepted as true without proof"),
    ("cipher", "A method of transforming text to conceal meaning"),
    ("dogma", "A principle laid down as true by an authority"),
    ("gambit", "An opening move that involves sacrifice"),
    ("helix", "A spiral shape like a corkscrew"),
    ("nexus", "A connection or link between things"),
];

fn text(text: impl Into<String>) -> Json {
    Json::String(text.into())
}

fn texts<'a>(of: impl IntoIterator<Item = &'a str>) -> Json {
    Json::Array(of.into_iter().map(text).collect())
}

fn fields<const N: usize>(of: [(&str, Json); N]) -> Json {
    Json::Object(of.map(|(name, value)| (name.to_owned(), value)).into())
}

/// `generatePuzzle(mode, seed).content`, with its keys in the order they are written there.
pub fn content(mode: &str, seed: i32, difficulty: usize) -> Json {
    let mut rng = Rng(seed as u32);
    let count = 3 + difficulty;
    match mode {
        "alibi" => {
            let count = count.min(SUSPECTS.len()).min(LOCATIONS.len());
            let names = rng.shuffle(&SUSPECTS)[..count].to_vec();
            let locations = rng.shuffle(&LOCATIONS)[..count].to_vec();
            let activities: Vec<&str> = names.iter().map(|_| *rng.pick(&ACTIVITIES)).collect();
            let liar = rng.below(count);
            let witness = loop {
                let witness = rng.below(count);
                if witness != liar {
                    break witness;
                }
            };
            let suspects: Vec<Json> = (0..count)
                .map(|i| {
                    let mut claim = format!("I was in the {}, {}.", locations[i], activities[i]);
                    if i == witness {
                        claim.push_str(&format!(" I saw {} there too.", names[liar]));
                    }
                    fields([("name", text(names[i])), ("claim", text(claim))])
                })
                .collect();
            let evidence = format!(
                "{} claims they saw {} in the {} \u{2014} but {} says otherwise.",
                names[witness], names[liar], locations[witness], names[liar]
            );
            fields([
                ("evidence", text(evidence)),
                ("suspects", Json::Array(rng.shuffle(&suspects))),
                ("solution", text(names[liar])),
            ])
        }
        "spectrum" => {
            let (low, high) = *rng.pick(&SPECTRUMS);
            let words = rng.shuffle(&WORDS)[..count.min(WORDS.len())].to_vec();
            let items = rng.shuffle(&words);
            fields([("low", text(low)), ("high", text(high)), ("items", texts(items)), ("solution", texts(words))])
        }
        "outcast" => {
            let names: Vec<usize> = (0..CATEGORIES.len()).collect();
            let main = *rng.pick(&names);
            let mut words = rng.shuffle(&CATEGORIES[main].1);
            words.truncate(count);
            let other = loop {
                let other = *rng.pick(&names);
                if other != main {
                    break other;
                }
            };
            let outcast = *rng.pick(&CATEGORIES[other].1);
            words.push(outcast);
            let category = CATEGORIES[main].0;
            fields([
                ("words", texts(rng.shuffle(&words))),
                ("outcast", text(outcast)),
                ("category", text(category)),
                ("hint", text(format!("Think about {category}."))),
            ])
        }
        "chainlink" => {
            let words = rng.shuffle(&WORDS)[..count.min(WORDS.len())].to_vec();
            let mut bridges = Vec::new();
            for pair in words.windows(2) {
                let others: Vec<&str> =
                    WORDS.iter().copied().filter(|word| *word != pair[0] && *word != pair[1]).collect();
                bridges.push(*rng.pick(&others));
            }
            let inner = &words[1..words.len() - 1];
            fields([
                ("start", text(words[0])),
                ("end", text(words[words.len() - 1])),
                ("chain", texts(words.iter().copied())),
                ("bridges", texts(bridges)),
                ("scrambled", texts(rng.shuffle(inner))),
            ])
        }
        "impostor" => {
            let places: Vec<usize> = (0..DEFINITIONS.len()).collect();
            let mut selected = rng.shuffle(&places);
            selected.truncate(count);
            let impostor = rng.below(selected.len());
            let others: Vec<usize> = places.into_iter().filter(|place| !selected.contains(place)).collect();
            let fake = DEFINITIONS[*rng.pick(&others)].1;
            let (word, real) = DEFINITIONS[selected[impostor]];
            let pairs = selected
                .iter()
                .enumerate()
                .map(|(i, &place)| {
                    let (word, definition) = DEFINITIONS[place];
                    let definition = if i == impostor { fake } else { definition };
                    fields([("word", text(word)), ("definition", text(definition))])
                })
                .collect();
            fields([("pairs", Json::Array(pairs)), ("impostor", text(word)), ("realDefinition", text(real))])
        }
        _ => Json::Null,
    }
}

/// `stripSolution`.
pub fn strip(mode: &str, data: Json) -> Json {
    let secret: &[&str] = match mode {
        "alibi" => &["solution", "hint"],
        "spectrum" => &["solution"],
        "outcast" => &["outcast", "category", "hint"],
        "chainlink" => &["chain", "bridges"],
        "impostor" => &["impostor", "realDefinition"],
        _ => &[],
    };
    match data {
        Json::Object(fields) => {
            Json::Object(fields.into_iter().filter(|(name, _)| !secret.contains(&name.as_str())).collect())
        }
        other => other,
    }
}

/// `===`: a list or an object is never another one.
fn same(a: &Json, b: &Json) -> bool {
    !matches!(a, Json::Array(_) | Json::Object(_)) && a == b
}

/// `validateAnswer`. A puzzle without the list it is checked against is thrown.
pub fn validate(mode: &str, data: &Json, answer: Option<&Json>) -> Result<bool, Fail> {
    let list = |name: &str| {
        data.get(name).and_then(Json::as_array).ok_or_else(|| Fail::broke("a puzzle without its solution"))
    };
    let word = |name: &str| {
        Ok(answer.and_then(Json::as_str).is_some_and(|answer| data.get(name).and_then(Json::as_str) == Some(answer)))
    };
    let given = answer.and_then(Json::as_array);
    match mode {
        "alibi" => word("solution"),
        "outcast" => word("outcast"),
        "impostor" => word("impostor"),
        "spectrum" => {
            let solution = list("solution")?;
            Ok(given.is_some_and(|given| {
                given.len() == solution.len() && given.iter().zip(solution).all(|(a, b)| same(a, b))
            }))
        }
        "chainlink" => {
            let chain = list("chain")?;
            Ok(given.is_some_and(|given| {
                let ends = |i: fn(&[Json]) -> Option<&Json>| match (i(given), i(chain)) {
                    (Some(a), Some(b)) => same(a, b),
                    (None, None) => true,
                    _ => false,
                };
                given.len() == chain.len()
                    && ends(<[Json]>::first)
                    && ends(<[Json]>::last)
                    && given.iter().all(|item| chain.iter().any(|known| same(item, known)))
            }))
        }
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::js::stringify;

    /// Written by `features/doctrine/engine/__tests__/rust-puzzles.test.ts` from the TypeScript.
    #[test]
    fn a_seed_makes_the_puzzle_it_makes_in_typescript() {
        let kept = Json::parse(include_bytes!("doctrine-puzzles.json")).unwrap();
        let cases = kept.get("puzzles").and_then(Json::as_array).unwrap();
        assert!(cases.len() > 100);
        for case in cases {
            let mode = case.get("mode").and_then(Json::as_str).unwrap();
            let date = case.get("date").and_then(Json::as_str).unwrap();
            let at = At::parse(date).unwrap();
            assert_eq!(seed_for(date, mode) as f64, case.get("seed").and_then(Json::as_f64).unwrap());
            let made = content(mode, seed_for(date, mode) as i32, difficulty(at));
            let shown = strip(mode, made.clone());
            let written = |value: &Json| String::from_utf8(stringify(value).unwrap()).unwrap();
            assert_eq!(written(&made), written(case.get("content").unwrap()), "{mode} {date}");
            assert_eq!(written(&shown), written(case.get("shown").unwrap()), "{mode} {date}");
        }
    }
}
