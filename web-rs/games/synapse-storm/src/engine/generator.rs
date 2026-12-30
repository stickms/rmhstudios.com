//! The puzzles (`generator.ts` for a player alone, `deterministic.ts` for a match). The two differ in the order of a few
//! draws and in a few rules; `alone` says which is asked, and everything else is one.

use kit::data::Text;
use kit::js;
use serde::{Deserialize, Serialize};

use super::data::{ALL_WORDS, TEXTS, TYPING_WORDS, WORDS, shape_color};
use super::dice::Dice;
use super::types::{COLORS, Category, Data, FORMS, Form, Kind, Puzzle, Shape, State, TURNING, Val};

/// `CATEGORY_UNLOCK_ORDER`: a run alone draws from these.
pub const ALL: [Category; 10] = [
    Category::Math,
    Category::Pattern,
    Category::Language,
    Category::Spatial,
    Category::Reaction,
    Category::Memory,
    Category::Minigame,
    Category::Fling,
    Category::Meta,
    Category::Powerup,
];

fn puzzle(
    category: Category,
    instruction: impl Into<String>,
    difficulty: i32,
    time_limit: f64,
    base_points: i32,
    data: Data,
) -> Puzzle {
    Puzzle {
        id: String::new(),
        category,
        instruction: instruction.into(),
        difficulty,
        time_limit,
        base_points,
        is_priority: None,
        data,
    }
}

/// `Math.max(least, from - difficulty * per)`: how long a puzzle may take.
fn limit(least: f64, from: f64, difficulty: i32, per: f64) -> f64 {
    least.max(from - f64::from(difficulty) * per)
}

/// The answer and these, each once, at least `least` of them, in a drawn order.
fn unique(
    dice: &mut Dice,
    raw: &[Val],
    answer: &Val,
    least: usize,
    mut extra: impl FnMut(&mut Dice) -> Val,
) -> Vec<Val> {
    let mut all = vec![answer.clone()];
    for value in raw {
        if !all.contains(value) {
            all.push(value.clone());
        }
    }
    for _ in 0..20 {
        if all.len() >= least {
            break;
        }
        let value = extra(dice);
        if !all.contains(&value) {
            all.push(value);
        }
    }
    dice.shuffle(&mut all);
    all
}

fn nums(values: &[i32]) -> Vec<Val> {
    values.iter().map(|&n| n.into()).collect()
}

/// `a - b || other`
fn or(value: i32, other: i32) -> i32 {
    if value == 0 { other } else { value }
}

#[derive(Clone, Copy, PartialEq)]
enum Sum {
    Arithmetic,
    Compare,
    Nearest,
    Operator,
    Percent,
    Sequence,
    Digits,
    Algebra,
    Geometry,
}

impl Sum {
    fn word(self) -> &'static str {
        match self {
            Self::Arithmetic => "arithmetic",
            Self::Compare => "compare",
            Self::Nearest => "nearest",
            Self::Operator => "operator",
            Self::Percent => "percent",
            Self::Sequence => "sequence",
            Self::Digits => "digit_sum",
            Self::Algebra => "algebra",
            Self::Geometry => "geometry",
        }
    }
}

/// One of the two further wrong answers: above or below.
fn either(dice: &mut Dice, alone: bool, answer: i32, up: i32, down: i32) -> Val {
    let above = if alone { dice.int(0, 1) != 0 } else { dice.coin() };
    (answer + if above { dice.int(2, up) } else { -dice.int(2, down) }).into()
}

fn math(dice: &mut Dice, d: i32, alone: bool) -> Puzzle {
    use Sum::*;
    let mut kinds = vec![Arithmetic, Compare, Nearest, Operator, Percent, Sequence, Digits];
    if d > 2 {
        kinds.push(Algebra);
    }
    if d > 3 {
        kinds.push(Geometry);
    }
    let kind = dice.pick(&kinds);
    let mut data = Data::new(Kind::Math, kind.word());
    let instruction: String;
    match kind {
        Algebra => {
            let x = dice.int(1, 12);
            let a = dice.int(2, 5);
            let b = dice.int(1, 10);
            let add = dice.coin();
            let c = if add { a * x + b } else { a * x - b };
            let sign = if add { "+" } else { "-" };
            data.expression = Some([&a.to_string(), "x ", sign, " ", &b.to_string(), " = ", &c.to_string()].concat());
            instruction = "Solve for x".into();
            let raw = [x + dice.int(1, 4), or(x - dice.int(1, 4), x + 5), x + dice.int(5, 8)];
            data.options = Some(unique(dice, &nums(&raw), &x.into(), 4, |dice| either(dice, alone, x, 15, 10)));
            data.answer = Some(x.into());
        }
        Geometry => {
            let w = dice.int(3, 12);
            let h = dice.int(3, 12);
            let area = dice.coin();
            let answer = if area { w * h } else { 2 * (w + h) };
            let size = [&w.to_string(), "×", &h.to_string()].concat();
            data.expression = Some(if area {
                ["Area of ", &size, " rectangle"].concat()
            } else {
                ["Perimeter of ", &size, " rect"].concat()
            });
            instruction = "Calculate".into();
            let raw = [answer + dice.int(1, 4), or(answer - dice.int(1, 4), answer + 5), answer + dice.int(5, 8)];
            data.options =
                Some(unique(dice, &nums(&raw), &answer.into(), 4, |dice| either(dice, alone, answer, 12, 8)));
            data.answer = Some(answer.into());
        }
        Compare => {
            let (a1, b1) = (dice.int(10, 50), dice.int(1, 20));
            let (a2, b2) = (dice.int(10, 50), dice.int(1, 20));
            let sum = |a: i32, b: i32| [&a.to_string(), "+", &b.to_string()].concat();
            let (one, two) = (sum(a1, b1), sum(a2, b2));
            let (v1, v2) = (a1 + b1, a2 + b2);
            let other = if v1 != v2 { two.clone() } else { sum(a2 + 1, b2) };
            data.expression = Some([&one, " vs ", &other].concat());
            instruction = "Which is larger?".into();
            data.answer = Some(Val::str(if v1 > v2 { one.clone() } else { two.clone() }));
            let mut options = vec![Val::Str(one), Val::Str(two)];
            if !alone && dice.coin() {
                options.reverse();
            }
            data.options = Some(options);
        }
        Nearest => {
            let target = dice.int(30, 99);
            data.expression = Some(target.to_string());
            instruction = ["Closest to ", &target.to_string(), "?"].concat();
            let gaps = [dice.int(1, 3), dice.int(4, 7), dice.int(8, 12), dice.int(13, 18)];
            let mut options = nums(&[target + gaps[0], target - gaps[1], target + gaps[2], target - gaps[3]]);
            data.answer = Some((target + gaps[0]).into());
            dice.shuffle(&mut options);
            data.options = Some(options);
        }
        Operator => {
            let (a, b) = (dice.int(2, 12), dice.int(2, 12));
            let chosen = dice.pick(&["+", "-", "×"]);
            let value = match chosen {
                "+" => a + b,
                "-" => a - b,
                _ => a * b,
            };
            data.expression = Some([&a.to_string(), " _ ", &b.to_string(), " = ", &value.to_string()].concat());
            instruction = "Missing operator?".into();
            data.answer = Some(Val::str(chosen));
            data.options = Some(["+", "-", "×", "÷"].map(Val::str).to_vec());
        }
        Percent => {
            let percent = dice.pick(&[10, 25, 50, 75]);
            let of = dice.pick(&[20, 40, 60, 80, 100, 120]);
            let answer = js::round(f64::from(percent) / 100.0 * f64::from(of));
            data.expression = Some([&percent.to_string(), "% of ", &of.to_string()].concat());
            instruction = "Calculate".into();
            let raw = [answer + 5, or(answer - 5, answer + 3), answer + 10];
            data.options = Some(unique(dice, &nums(&raw), &answer.into(), 4, |dice| (answer + dice.int(2, 15)).into()));
            data.answer = Some(answer.into());
        }
        Sequence => {
            let start = dice.int(1, 5);
            let step = dice.pick(&[2, 3, 5]);
            let answer = start + 4 * step;
            let shown: Vec<String> = (0..4).map(|i| (start + i * step).to_string()).collect();
            data.expression = Some([&shown.join(", "), ", _"].concat());
            instruction = "Next number?".into();
            let raw = [answer + step, answer - step, start];
            data.options = Some(unique(dice, &nums(&raw), &answer.into(), 4, |dice| (answer + dice.int(2, 8)).into()));
            data.answer = Some(answer.into());
        }
        Digits => {
            let number = dice.int(100, 499);
            let answer = number / 100 + number / 10 % 10 + number % 10;
            data.expression = Some(["Sum of digits in ", &number.to_string()].concat());
            instruction = "Calculate".into();
            let raw = [answer + 1, or(answer - 1, answer + 3), answer + 2];
            data.options = Some(unique(dice, &nums(&raw), &answer.into(), 4, |dice| (answer + dice.int(3, 10)).into()));
            data.answer = Some(answer.into());
        }
        Arithmetic => {
            let mut ops = vec!["+", "-", "×"];
            if d > 4 {
                ops.push("÷");
            }
            let op = dice.pick(&ops);
            let most = (5 + d * 3).min(50);
            let (a, b, answer) = match op {
                "+" => {
                    let (a, b) = (dice.int(1, most), dice.int(1, most));
                    (a, b, a + b)
                }
                "-" => {
                    let a = dice.int(1, most);
                    let b = dice.int(1, a);
                    (a, b, a - b)
                }
                "×" => {
                    let (a, b) = (dice.int(2, most.min(12)), dice.int(2, most.min(12)));
                    (a, b, a * b)
                }
                _ => {
                    let b = dice.int(2, 12);
                    let answer = dice.int(1, 12);
                    (b * answer, b, answer)
                }
            };
            let expression = [&a.to_string(), " ", op, " ", &b.to_string()].concat();
            instruction = ["What is ", &expression, "?"].concat();
            data.expression = Some(expression);
            let raw = [answer + dice.int(1, 5), or(answer - dice.int(1, 5), answer + 6), answer + dice.int(6, 12)];
            data.options =
                Some(unique(dice, &nums(&raw), &answer.into(), 4, |dice| either(dice, alone, answer, 15, 10)));
            data.answer = Some(answer.into());
        }
    }
    puzzle(Category::Math, instruction, d, limit(5.0, 12.0, d, 0.4), 100 + d * 20, data)
}

fn other_form(dice: &mut Dice, not: &[Form]) -> Form {
    let rest: Vec<Form> = FORMS.iter().copied().filter(|form| !not.contains(form)).collect();
    dice.pick(&rest)
}

fn other_color(dice: &mut Dice, not: &[&str]) -> &'static str {
    let rest: Vec<&'static str> = COLORS.iter().copied().filter(|color| !not.contains(color)).collect();
    dice.pick(&rest)
}

fn pattern(dice: &mut Dice, d: i32, alone: bool) -> Puzzle {
    let variant = dice.pick(&["alternating", "growing", "rotating", "color_cycle"]);
    let form = dice.pick(&FORMS);
    let color = dice.pick(&COLORS);
    let missing = if alone { dice.int(1, 3) } else { dice.int(0, 4) } as usize;
    let sequence: Vec<Shape> = match variant {
        "alternating" => {
            let one = Shape::new(form, color, 30);
            let other = other_form(dice, &[form]);
            let two = Shape::new(other, other_color(dice, &[color]), 30);
            (0..5).map(|i| if i % 2 == 0 { one } else { two }).collect()
        }
        "growing" => (0..5).map(|i| Shape::new(form, color, 15 + i * 12)).collect(),
        "rotating" => {
            let form = dice.pick(&TURNING);
            let step = dice.pick(&[45, 90]);
            (0..5).map(|i| Shape { rotation: Some(i * step), ..Shape::new(form, color, 30) }).collect()
        }
        _ => {
            let mut colors = COLORS;
            dice.shuffle(&mut colors);
            let form = dice.pick(&FORMS);
            (0..5).map(|i| Shape::new(form, colors[i % 3], 30)).collect()
        }
    };
    let answer = sequence[missing];
    let mut options = vec![answer];
    let (first, second) = (sequence[0], sequence[1]);
    let mut attempts = 0;
    // A match gives up after twenty; alone there are always four to be had.
    while options.len() < 4 && (alone || attempts < 20) {
        attempts += 1;
        let option = match variant {
            "alternating" => {
                let is_first = answer.shape == first.shape && answer.color == first.color;
                let in_pattern = if is_first { second } else { first };
                let wrong_form = other_form(dice, &[first.shape, second.shape]);
                let wrong_color = other_color(dice, &[first.color.0, second.color.0]);
                let take = if alone { options.len() == 1 } else { dice.draw() > 0.33 };
                if take { in_pattern } else { Shape::new(wrong_form, wrong_color, 30) }
            }
            "growing" => {
                let sizes: Vec<i32> =
                    [15, 27, 39, 51, 63, 75, 87].into_iter().filter(|&size| size != answer.size).collect();
                Shape::new(form, color, dice.pick(&sizes))
            }
            "color_cycle" => Shape::new(answer.shape, other_color(dice, &[answer.color.0]), 30),
            _ => {
                let turns: Vec<i32> = (0..8).map(|i| i * 45).filter(|&r| r != answer.rotation.unwrap_or(0)).collect();
                Shape { rotation: Some(dice.pick(&turns)), ..Shape::new(answer.shape, color, 30) }
            }
        };
        if !options.iter().any(|had| had.looks_like(&option)) {
            options.push(option);
        }
    }
    dice.shuffle(&mut options);
    let mut data = Data::new(Kind::Pattern, variant);
    data.sequence = Some(sequence.into_iter().map(Val::Shape).collect());
    data.answer = Some(Val::Shape(answer));
    data.options = Some(options.into_iter().map(Val::Shape).collect());
    data.missing_index = Some(missing);
    puzzle(Category::Pattern, "What belongs in the GAP?", d, limit(5.0, 12.0, d, 0.5), 120 + d * 25, data)
}

/// Whether another word fits the same blank.
fn ambiguous(word: &str, at: usize) -> bool {
    TYPING_WORDS.iter().any(|other| {
        *other != word
            && other.len() == word.len()
            && other.starts_with(&word[..at])
            && other.ends_with(&word[at + 1..])
    })
}

/// Its letters in order: two words with the same ones are anagrams.
fn letters(word: &str) -> Vec<u8> {
    let mut letters = word.as_bytes().to_vec();
    kit::js::sort_few(&mut letters, |&b| b);
    letters
}

fn has_anagram(word: &str) -> bool {
    let own = letters(word);
    TYPING_WORDS.iter().filter(|other| other.len() == word.len() && letters(other) == own).count() > 1
}

/// The first and last letter stay, so that it can be read.
fn scramble(dice: &mut Dice, word: &str) -> String {
    if word.len() <= 3 {
        return word.to_owned();
    }
    loop {
        let mut inner = word.as_bytes()[1..word.len() - 1].to_vec();
        dice.shuffle(&mut inner);
        let mut out = word[..1].to_owned();
        out.extend(inner.iter().map(|&b| b as char));
        out.push_str(&word[word.len() - 1..]);
        if out != word {
            return out;
        }
    }
}

fn texts(list: &[Text]) -> Vec<&'static str> {
    list.iter().map(|text| text.0).collect()
}

fn strs(list: &[&str]) -> Vec<Val> {
    list.iter().map(|&text| Val::str(text)).collect()
}

fn language(dice: &mut Dice, d: i32, alone: bool) -> Puzzle {
    let variant = dice.pick(&[
        "typing",
        "anagram",
        "spelling",
        "vowels",
        "reverse",
        "category",
        "affix",
        "consonants",
        "length",
        "palindrome",
    ]);
    let word: &str = if matches!(variant, "length" | "consonants" | "vowels") {
        dice.pick(&ALL_WORDS)
    } else {
        dice.pick(&TYPING_WORDS)
    };
    let vowels = |word: &str| word.bytes().filter(|b| b"aeiou".contains(&b.to_ascii_lowercase())).count() as i32;
    let prompt: String;
    let answer: String;
    let instruction: &str;
    let mut options: Option<Vec<Val>> = None;
    match variant {
        "typing" => {
            prompt = word.to_uppercase();
            answer = word.to_owned();
            instruction = "Type this word:";
        }
        "anagram" => {
            let mut word = word;
            if alone && has_anagram(word) {
                let safe: Vec<&str> = TYPING_WORDS.iter().copied().filter(|word| !has_anagram(word)).collect();
                if !safe.is_empty() {
                    word = dice.pick(&safe);
                }
            }
            prompt = scramble(dice, word).to_uppercase();
            answer = word.to_owned();
            instruction = "Unscramble:";
        }
        "spelling" => {
            let mut at = dice.int(1, word.len() as i32 - 2) as usize;
            if alone {
                for _ in 0..10 {
                    if !ambiguous(word, at) {
                        break;
                    }
                    at = dice.int(1, word.len() as i32 - 2) as usize;
                }
            }
            let blank = [&word[..at], "_", &word[at + 1..]].concat();
            prompt = if alone { blank.to_uppercase() } else { blank };
            answer = word[at..at + 1].to_owned();
            instruction = "Missing letter:";
        }
        "vowels" => {
            prompt = word.to_uppercase();
            answer = vowels(word).to_string();
            instruction = "How many vowels?";
        }
        "reverse" => {
            prompt = word.to_uppercase();
            answer = word.chars().rev().collect();
            instruction = "Type backwards:";
        }
        "category" => {
            let set = &WORDS.category_sets[(dice.draw() * WORDS.category_sets.len() as f64).floor() as usize];
            let use_odd = dice.coin();
            let (odd, within) = (texts(&set.odd), texts(&set.within));
            let target = if use_odd { dice.pick(&within) } else { dice.pick(&odd) };
            let mut others = if use_odd { odd } else { within };
            dice.shuffle(&mut others);
            others.truncate(3);
            prompt = String::new();
            answer = target.to_owned();
            let mut all = vec![target];
            all.extend(others);
            dice.shuffle(&mut all);
            options = Some(strs(&all));
            instruction = "Find the odd word out:";
        }
        "affix" => {
            let affix = &WORDS.affixes[(dice.draw() * WORDS.affixes.len() as f64).floor() as usize];
            prompt = [affix.p.0, "__"].concat();
            answer = affix.s.0.to_owned();
            instruction = "Complete the word:";
            let mut all = vec![affix.s.0];
            all.extend(WORDS.affix_distractors.iter().map(|t| t.0).filter(|&d| d != affix.s.0).take(3));
            dice.shuffle(&mut all);
            options = Some(strs(&all));
        }
        "consonants" | "length" => {
            prompt = word.to_uppercase();
            let consonants = variant == "consonants";
            let n = word.len() as i32 - if consonants { vowels(word) } else { 0 };
            answer = n.to_string();
            instruction = if consonants { "How many consonants?" } else { "How many letters?" };
            let least = i32::from(!consonants);
            let raw: Vec<Val> = [n + 1, n - 1, n + 2, n + 3]
                .into_iter()
                .filter(|&x| x >= least)
                .map(|x| Val::str(x.to_string()))
                .collect();
            let (low, high) = if consonants { (-2, 5) } else { (-1, 4) };
            options = Some(unique(dice, &raw, &Val::str(answer.clone()), 4, |dice| {
                Val::str(least.max(n + dice.int(low, high)).to_string())
            }));
        }
        _ => {
            let is = dice.coin();
            let from = texts(if is { &WORDS.palindromes } else { &WORDS.not_palindromes });
            let said = dice.pick(&from);
            prompt = ["Is \"", said, "\" a palindrome?"].concat();
            answer = if is { "Yes" } else { "No" }.to_owned();
            instruction = "Pick Yes or No";
            let mut all = ["Yes", "No"];
            dice.shuffle(&mut all);
            options = Some(strs(&all));
        }
    }
    let mut data = Data::new(Kind::Language, variant);
    data.prompt = Some(prompt);
    data.answer = Some(Val::Str(answer));
    data.options = options;
    puzzle(Category::Language, instruction, d, limit(4.0, 10.0, d, 0.4), 110 + d * 15, data)
}

/// A shape that is not `form` in `color`. A match gives up after ten.
fn unlike(dice: &mut Dice, form: Form, color: &str, alone: bool) -> Shape {
    let (mut s, mut c) = (dice.pick(&FORMS), dice.pick(&COLORS));
    let mut attempts = 0;
    while s == form && c == color && (alone || attempts < 10) {
        (s, c) = (dice.pick(&FORMS), dice.pick(&COLORS));
        attempts += 1;
    }
    Shape::new(s, c, 30)
}

fn find(color: &str, form: Form) -> String {
    let name = shape_color(color).map_or("unknown", |color| color.name.0);
    ["Find the ", name, " ", form.word()].concat()
}

fn spatial(dice: &mut Dice, d: i32, alone: bool) -> Puzzle {
    let variant = dice.pick(&["count", "odd", "color", "size", "rotation", "match", "pair"]);
    let mut data = Data::new(Kind::Spatial, variant);
    let instruction: String;
    let mut time = limit(4.0, 10.0, d, 0.4);
    let mut points = 120 + d * 20;
    let shapes: Vec<Shape>;
    match variant {
        "pair" => {
            let form = dice.pick(&FORMS);
            let color = dice.pick(&COLORS);
            let slots = dice.int(6, 8);
            let one = dice.int(0, slots - 1);
            let mut two = dice.int(0, slots - 1);
            while two == one {
                two = dice.int(0, slots - 1);
            }
            shapes =
                (0..slots)
                    .map(|i| {
                        if i == one || i == two {
                            Shape::new(form, color, 30)
                        } else {
                            unlike(dice, form, color, alone)
                        }
                    })
                    .collect();
            // Alone they are listed as they stand, in a match as they were drawn.
            let (a, b) = if alone { (one.min(two), one.max(two)) } else { (one, two) };
            data.answer = Some(a.into());
            data.answer_indices = Some(vec![a as usize, b as usize]);
            instruction = "Click one of the matching pair".into();
        }
        "count" => {
            let target = dice.pick(&FORMS);
            let count = dice.int(3, 6 + d / 2);
            let mut all = Vec::new();
            for _ in 0..count {
                let color = dice.pick(&COLORS);
                all.push(Shape::new(target, color, dice.int(20, 40)));
            }
            let others = dice.int(2, 4 + d / 2);
            for _ in 0..others {
                let form = other_form(dice, &[target]);
                let color = dice.pick(&COLORS);
                all.push(Shape::new(form, color, dice.int(20, 40)));
            }
            let mut options = [count, count + 1, count - 1, count + 2];
            if alone {
                dice.shuffle(&mut options);
                dice.shuffle(&mut all);
            } else {
                dice.shuffle(&mut all);
                dice.shuffle(&mut options);
            }
            shapes = all;
            data.answer = Some(count.into());
            data.options = Some(nums(&options));
            let word = target.word();
            instruction = ["Count the ", &word[..1].to_uppercase(), &word[1..], "s"].concat();
            time = limit(5.0, 12.0, d, 0.5);
            points = 130 + d * 20;
        }
        "rotation" => {
            let count = dice.int(5, 8);
            let early = (!alone).then(|| dice.int(0, count - 1));
            let form = dice.pick(&TURNING);
            let color = dice.pick(&COLORS);
            let answer = early.unwrap_or_else(|| dice.int(0, count - 1));
            shapes = (0..count)
                .map(|i| Shape { rotation: Some(if i == answer { 45 } else { 0 }), ..Shape::new(form, color, 30) })
                .collect();
            data.answer = Some(answer.into());
            instruction = "Click the rotated shape".into();
        }
        "match" => {
            let count = dice.int(5, 8);
            let early = (!alone).then(|| dice.int(0, count - 1));
            let form = dice.pick(&FORMS);
            let color = dice.pick(&COLORS);
            let answer = early.unwrap_or_else(|| dice.int(0, count - 1));
            shapes = (0..count)
                .map(|i| if i == answer { Shape::new(form, color, 30) } else { unlike(dice, form, color, alone) })
                .collect();
            data.answer = Some(answer.into());
            instruction = find(color, form);
        }
        "color" => {
            let count = dice.int(4, 7);
            let early = (!alone).then(|| dice.int(0, count - 1));
            let color = dice.pick(&COLORS);
            let form = dice.pick(&FORMS);
            let others: Vec<&'static str> = COLORS.iter().copied().filter(|&c| c != color).collect();
            let answer = early.unwrap_or_else(|| dice.int(0, count - 1));
            shapes = (0..count)
                .map(|i| {
                    if i == answer {
                        Shape::new(form, color, 30)
                    } else {
                        let s = dice.pick(&FORMS);
                        Shape::new(s, dice.pick(&others), 30)
                    }
                })
                .collect();
            data.answer = Some(answer.into());
            instruction = find(color, form);
        }
        "size" => {
            let count = dice.int(4, 7);
            let early = (!alone).then(|| dice.int(0, count - 1));
            let largest = dice.coin();
            let answer = early.unwrap_or_else(|| dice.int(0, count - 1));
            instruction = if largest { "Click the largest shape" } else { "Click the smallest shape" }.into();
            shapes = (0..count)
                .map(|i| {
                    let form = dice.pick(&FORMS);
                    let color = dice.pick(&COLORS);
                    let size = match (i == answer, largest) {
                        (true, true) => 50,
                        (true, false) => 15,
                        (false, _) => 30 + dice.int(-5, 5),
                    };
                    Shape::new(form, color, size)
                })
                .collect();
            data.answer = Some(answer.into());
        }
        _ => {
            let main = dice.pick(&FORMS);
            let color = dice.pick(&COLORS);
            let odd = other_form(dice, &[main]);
            let count = dice.int(4, 7);
            let at = dice.int(0, count - 1);
            shapes = (0..count).map(|i| Shape::new(if i == at { odd } else { main }, color, 30)).collect();
            data.answer = Some(at.into());
            instruction = "Click the odd one out".into();
        }
    }
    data.shapes = Some(shapes);
    puzzle(Category::Spatial, instruction, d, time, points, data)
}

fn memory(dice: &mut Dice, d: i32) -> Puzzle {
    let variant = dice.pick(&["numbers", "colors", "shapes"]);
    let length =
        if variant == "shapes" { (1 + d / 2).min(5) } else { (1 + (f64::from(d) / 2.5).floor() as i32).min(7) };
    let sequence: Vec<Val> = (0..length)
        .map(|_| match variant {
            "colors" => Val::str(dice.pick(&COLORS)),
            "shapes" => Val::str(dice.pick(&FORMS).word()),
            _ => dice.int(1, 9).into(),
        })
        .collect();
    let show = limit(3.0, 8.0, d, 0.5);
    let input = limit(5.0, 12.0, d, 0.5);
    let mut data = Data::new(Kind::Memory, variant);
    data.sequence = Some(sequence);
    data.show_duration = Some(show * 1000.0);
    data.input_duration = Some(input * 1000.0);
    puzzle(Category::Memory, "Memorize!", d, show, 150 + d * 30, data)
}

fn reaction(dice: &mut Dice, d: i32) -> Puzzle {
    let variant = dice.pick(&["click", "moving", "sequence", "decoy", "double", "jitter", "burst"]);
    let count = (1 + d / 3).min(5);
    let targets = match variant {
        "sequence" => (count + 1).max(3),
        "double" => 2,
        "burst" => (count + 2).min(5),
        _ => count,
    };
    let mut data = Data::new(Kind::Reaction, variant);
    data.target_count = Some(targets);
    data.decoys = (variant == "decoy").then(|| dice.int(2, 4));
    let n = targets.to_string();
    let instruction = match variant {
        "sequence" => ["Click in order (1 to ", &n, ")!"].concat(),
        "decoy" => "Click targets, avoid RED!".into(),
        "double" => "Double-click targets!".into(),
        "jitter" => "Catch the shaking targets!".into(),
        "burst" => ["Clear all ", &n, " targets fast!"].concat(),
        _ => "Click the targets!".into(),
    };
    puzzle(Category::Reaction, instruction, d, limit(3.0, 8.0, d, 0.4), 80 + d * 15, data)
}

fn fling(dice: &mut Dice, d: i32) -> Puzzle {
    let all = ["left", "right", "top", "bottom", "top-left", "top-right", "bottom-left", "bottom-right"];
    let direction = dice.pick(&all[..if d < 4 { 4 } else { 8 }]);
    let mut data = Data::new(Kind::Minigame, "fling_direction");
    data.target_direction = Some(Text(direction));
    let instruction = TEXTS.fling.get(direction).map_or("", |text| text.0);
    puzzle(Category::Fling, instruction, d, limit(3.0, 5.0, d, 0.2), 90 + d * 12, data)
}

fn minigame(dice: &mut Dice, d: i32) -> Puzzle {
    let variant = dice.pick(&[
        "click_when_go",
        "whack",
        "pick_biggest",
        "pick_odd",
        "double_tap",
        "dont_click",
        "countdown",
        "tap_fast",
    ]);
    let mut data = Data::new(Kind::Minigame, variant);
    let instruction = match variant {
        "click_when_go" => "Wait... then tap GO!",
        "whack" => "Whack it!",
        "pick_biggest" => {
            let answer = dice.int(0, 3);
            let shapes = (0..4)
                .map(|i| {
                    let form = dice.pick(&FORMS);
                    let color = dice.pick(&COLORS);
                    let size = if i == answer { 44 } else { 24 + dice.int(-2, 2) };
                    Shape::new(form, color, size)
                })
                .collect();
            data.shapes = Some(shapes);
            data.answer_index = Some(answer as usize);
            "Tap the biggest!"
        }
        "pick_odd" => {
            let main = dice.pick(&FORMS);
            let odd = other_form(dice, &[main]);
            let answer = dice.int(0, 3);
            let shapes =
                (0..4).map(|i| Shape::new(if i == answer { odd } else { main }, dice.pick(&COLORS), 28)).collect();
            data.shapes = Some(shapes);
            data.answer_index = Some(answer as usize);
            "Tap the odd one!"
        }
        "double_tap" => "Double-tap!",
        "dont_click" => "Don't tap until it says CLICK!",
        "countdown" => "Tap on zero!",
        _ => "Tap 5 times fast!",
    };
    let time = 2.5f64.max(4.0 - f64::from(d) * 0.15);
    puzzle(Category::Minigame, instruction, d, time, 90 + d * 12, data)
}

fn powerup(dice: &mut Dice, d: i32) -> Puzzle {
    let variant = dice.pick(&["timeDilation", "purge", "secondChance"]);
    let action = dice.pick(&["slider", "spam", "hold"]);
    let effect = match variant {
        "timeDilation" => "Timers run 50% slower!",
        "purge" => "Clears up to 3 oldest puzzles!",
        _ => "Removes 2 misses!",
    };
    let instruction = match action {
        "slider" => "Slide to 100% to activate!",
        "spam" => "Spam click 10 times!",
        _ => "Hold for 1.5s!",
    };
    let mut data = Data::new(Kind::Powerup, variant);
    data.action_type = Some(Text(action));
    data.target_value = Some(if action == "spam" { 10 } else { 100 });
    data.effect_description = Some(Text(effect));
    Puzzle { is_priority: Some(true), ..puzzle(Category::Powerup, instruction, d, limit(5.0, 10.0, d, 0.3), 50, data) }
}

/// What a question about the run asks, and four numbers to choose of (`MetaPuzzleData`'s answer).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub answer: i64,
    pub options: Vec<i64>,
}

fn meta_instruction(variant: &str) -> &'static str {
    TEXTS.meta.get(variant).map_or("", |text| text.0)
}

fn meta_data(variant: &'static str, d: i32, data: Data) -> Puzzle {
    puzzle(Category::Meta, meta_instruction(variant), d, limit(5.0, 10.0, d, 0.3), 130 + d * 25, data)
}

/// A match's: the answer is worked out where it is shown.
fn meta_match(dice: &mut Dice, d: i32) -> Puzzle {
    let variant =
        dice.pick(&["gameTime", "lives", "intensity", "combo", "maxCombo", "activeCount", "realTimeHour", "score"]);
    meta_data(variant, d, Data::new(Kind::Meta, variant))
}

fn unique_numbers(dice: &mut Dice, raw: &[i64], answer: i64, extra: impl Fn(&mut Dice) -> i64) -> Vec<i64> {
    let raw: Vec<Val> = raw.iter().map(|&n| Val::Num(n)).collect();
    unique(dice, &raw, &Val::Num(answer), 4, |dice| Val::Num(extra(dice)))
        .into_iter()
        .filter_map(|value| if let Val::Num(n) = value { Some(n) } else { None })
        .collect()
}

/// Alone, the answer is what the run says as the puzzle is made.
fn meta_alone(dice: &mut Dice, d: i32, state: &State, hour: i64) -> Puzzle {
    let variant = dice.pick(&["lives", "intensity", "combo", "maxCombo", "realTimeHour", "score"]);
    let int = |dice: &mut Dice, min, max| i64::from(dice.int(min, max));
    let answer: i64;
    let options = match variant {
        "lives" => {
            answer = i64::from((state.miss_threshold - state.puzzles_missed).max(0));
            let raw = [answer + 1, (answer - 1).max(0), answer + 2, answer + 3];
            unique_numbers(dice, &raw, answer, |dice| (answer + int(dice, 1, 5)).max(0))
        }
        "intensity" => {
            answer = i64::from(js::round(state.difficulty));
            let raw = [(answer + 1).min(10), (answer - 1).max(1), (answer + 2).min(10), (answer - 2).max(1)];
            unique_numbers(dice, &raw, answer, |dice| (answer + int(dice, -3, 3)).clamp(1, 10))
        }
        "combo" | "maxCombo" => {
            answer = i64::from(if variant == "combo" { state.combo } else { state.max_combo });
            let raw = [answer + 1, (answer - 1).max(0), answer + int(dice, 2, 5), answer + int(dice, 6, 10)];
            unique_numbers(dice, &raw, answer, |dice| (answer + int(dice, 2, 12)).max(0))
        }
        "score" => {
            answer = state.score;
            let delta = ((state.score as f64 * 0.1).floor() as i64).max(100);
            let raw = [answer + delta, (answer - delta).max(0), answer + delta * 2, answer + delta * 3];
            unique_numbers(dice, &raw, answer, |dice| (answer + int(dice, -2, 4) * delta).max(0))
        }
        _ => {
            answer = hour;
            let others: Vec<i64> = (1..=12).filter(|&h| h != hour).collect();
            let raw =
                [others[dice.int(0, 2) as usize], others[dice.int(3, 5) as usize], others[dice.int(6, 8) as usize]];
            unique_numbers(dice, &raw, answer, |dice| others[dice.int(0, others.len() as i32 - 1) as usize])
        }
    };
    let mut data = Data::new(Kind::Meta, variant);
    data.answer = Some(Val::Num(answer));
    data.options = Some(options.into_iter().map(Val::Num).collect());
    meta_data(variant, d, data)
}

/// The run alone as a question about it sees it.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub state: &'a State,
    /// The reader's clock, 1 to 12.
    pub hour: i64,
}

/// One puzzle of a category. `alone` is None in a match.
pub fn make(dice: &mut Dice, category: Category, difficulty: i32, alone: Option<Now>) -> Puzzle {
    let d = difficulty;
    let solo = alone.is_some();
    match category {
        Category::Math => math(dice, d, solo),
        Category::Pattern => pattern(dice, d, solo),
        Category::Language => language(dice, d, solo),
        Category::Spatial => spatial(dice, d, solo),
        Category::Memory => memory(dice, d),
        Category::Reaction => reaction(dice, d),
        Category::Minigame => minigame(dice, d),
        Category::Fling => fling(dice, d),
        Category::Powerup => powerup(dice, d),
        Category::Meta => match alone {
            Some(now) => meta_alone(dice, d, now.state, now.hour),
            None => meta_match(dice, d),
        },
    }
}

pub fn clamped(difficulty: f64) -> i32 {
    js::round(difficulty).clamp(1, 10)
}

/// `generatePuzzle` for a player alone: the category is drawn too, unless `force` names it.
pub fn alone(
    dice: &mut Dice,
    difficulty: f64,
    active: &[Category],
    force: Option<Category>,
    now: Now,
    allowed: Option<&[Category]>,
) -> Puzzle {
    let category = force.unwrap_or_else(|| {
        let available: Vec<Category> =
            ALL.iter().copied().filter(|c| allowed.is_none_or(|allowed| allowed.contains(c))).collect();
        let mut categories = available.clone();
        for once in [Category::Memory, Category::Powerup] {
            if active.contains(&once) {
                categories.retain(|&c| c != once);
            }
        }
        if categories.is_empty() {
            categories = available;
        }
        dice.pick(&categories)
    });
    make(dice, category, clamped(difficulty), Some(now))
}
