//! The share texts (`lib/daily-puzzles/share.ts`, `lib/lights-out/share.ts`). English in every language, as there.

/// `m:ss`.
pub fn clock(seconds: i64) -> String {
    let s = (100 + seconds % 60).to_string();
    [&(seconds / 60).to_string(), ":", &s[1..]].concat()
}

const ALIBI_SOLVED: [&str; 10] = [
    "The alibi crumbled under pressure.",
    "Elementary, my dear Watson.",
    "No one escapes the truth.",
    "Justice has been served.",
    "Case closed before the coffee got cold.",
    "The liar never had a chance.",
    "Sharp eye. Sharper mind.",
    "Another case for the wall.",
    "The contradiction was hiding in plain sight.",
    "Detective instincts on point.",
];

const ALIBI_FAILED: [&str; 5] = [
    "The suspect walked free today.",
    "The case goes cold.",
    "They got away this time.",
    "Better luck on tomorrow's case.",
    "The liar lives another day.",
];

/// The lines that are not empty (`filter(Boolean)`).
fn lines(all: &[&str]) -> String {
    all.iter().filter(|line| !line.is_empty()).copied().collect::<Vec<_>>().join("\n")
}

pub fn alibi(number: i64, solved: bool, guesses: usize, seconds: i64, score: i64, difficulty: &str) -> String {
    let used = if solved { guesses.min(2) } else { 0 };
    let bar = ["█".repeat(used), "░".repeat(2 - used)].concat();
    let pool: &[&str] = if solved { &ALIBI_SOLVED } else { &ALIBI_FAILED };
    let at = (number.unsigned_abs() as i64 * 7 + score * 13).rem_euclid(pool.len() as i64);
    let time = clock(seconds);
    let score_line = if solved {
        format!("⏱️ {time} | 🏆 {score} pts")
    } else {
        format!("⏱️ {time} | 💀 0 pts")
    };
    let mut first = difficulty.chars();
    let level = first.next().map(|c| c.to_uppercase().to_string() + first.as_str()).unwrap_or_default();
    lines(&[
        &format!("🔍 RMH Alibi #{number} — {}", if solved { "CASE CLOSED" } else { "COLD CASE" }),
        "",
        &format!("🕵️ {bar} {}", if solved { format!("Guess {guesses}/2") } else { "0/2".into() }),
        &score_line,
        &if solved { format!("🧠 {level}") } else { String::new() },
        "",
        &format!("\"{}\"", pool[at as usize]),
        "",
        "https://rmhstudios.com/daily/alibi",
    ])
}

/// An item's square: 2 exact, 1 off by one, 0 further.
pub fn square(score: i64) -> &'static str {
    match score {
        2 => "🟩",
        1 => "🟧",
        _ => "🟥",
    }
}

pub fn spectrum(number: i64, accuracy: i64, item_scores: &[i64], score: i64, label: &str) -> String {
    let blocks: String = item_scores.iter().map(|&s| square(s)).collect();
    let full = accuracy.clamp(0, 10) as usize;
    let bar = ["▰".repeat(full), "▱".repeat(10 - full)].concat();
    [
        &format!("🌈 RMH Spectrum #{number} — {accuracy}/10"),
        "",
        &blocks,
        &bar,
        "",
        &format!("Category: {}", label.split(':').next().unwrap_or_default()),
        &format!("🏆 {score} pts"),
        "",
        "https://rmhstudios.com/daily/spectrum",
    ]
    .join("\n")
}

pub fn outcast(number: i64, correct: &[bool], score: i64, max: i64) -> String {
    let rounds: Vec<String> = correct
        .iter()
        .enumerate()
        .map(|(i, &c)| format!("R{} {}", i + 1, if c { "✅" } else { "❌" }))
        .collect();
    let quip = match correct.iter().position(|c| !c) {
        None => "Perfect instincts!".to_owned(),
        Some(i) => format!("Fell for Round {}'s trap 😤", i + 1),
    };
    [
        &format!("🎭 RMH Outcast #{number}"),
        "",
        &rounds.join(" "),
        &format!("🏆 {score}/{max} pts"),
        "",
        &quip,
        "",
        "https://rmhstudios.com/daily/outcast",
    ]
    .join("\n")
}

pub fn chainlink(number: i64, start: &str, end: &str, length: usize, score: i64, par: i64) -> String {
    let under = length as i64 <= par;
    [
        format!("🔗 RMH Chainlink #{number}").as_str(),
        "",
        &format!("{start} → ... → {end}"),
        &format!("{} ({length} links)", "🔗".repeat(length)),
        &format!("🏆 {score} pts | Par: {par}"),
        "",
        if under { "\"Made a connection most wouldn't see.\"" } else { "\"The chain holds, link by link.\"" },
        "",
        "https://rmhstudios.com/daily/chainlink",
    ]
    .join("\n")
}

/// One statement as it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Real,
    FakeFound,
    FakeMissed,
    WrongGuess,
}

pub fn impostor(number: i64, topic: &str, emoji: &str, results: &[Verdict], score: i64, guesses: u8) -> String {
    let blocks: String = results
        .iter()
        .map(|r| match r {
            Verdict::Real => "🟩",
            Verdict::FakeFound => "🟥",
            Verdict::FakeMissed => "⬛",
            Verdict::WrongGuess => "🟧",
        })
        .collect();
    let both = results.iter().filter(|&&r| r == Verdict::FakeFound).count() == 2;
    let quip = match (both, guesses) {
        (true, 1) => "Found both fakes on guess 1!",
        (true, _) => "Found both fakes across 2 guesses!",
        _ => "Some lies slipped through...",
    };
    [
        &format!("🤥 RMH Impostor #{number}"),
        "",
        &format!("Topic: {topic} {emoji}"),
        &blocks,
        quip,
        &format!("🏆 {score} pts"),
        "",
        "\"Trust nothing. Question everything.\"",
        "",
        "https://rmhstudios.com/daily/impostor",
    ]
    .join("\n")
}

/// How close to the fewest moves (`getPerformanceRating`): the label, its sign and its tier.
pub fn rating(moves: i64, optimal: i64, dnf: bool) -> (&'static str, &'static str, u8) {
    if dnf {
        return ("Did Not Finish", "🏳️", 5);
    }
    let diff = moves - optimal;
    let ratio = if optimal > 0 { moves as f64 / optimal as f64 } else { f64::INFINITY };
    if diff == 0 {
        ("Perfect!", "🌟", 0)
    } else if diff <= 1 {
        ("Excellent!", "✨", 1)
    } else if diff <= 3 || ratio <= 1.5 {
        ("Great!", "🔥", 2)
    } else if diff <= 6 || ratio <= 2.0 {
        ("Good!", "👍", 3)
    } else {
        ("Solved!", "💡", 4)
    }
}

pub fn lights_out(date: &str, shape: &str, moves: i64, optimal: i64, dnf: bool, hint: bool) -> String {
    let (label, emoji, _) = rating(moves, optimal, dnf);
    [
        &format!("🔦 Lights Out · {date}"),
        &format!("{shape} · {emoji} {label}{}", if hint { " 💡" } else { "" }),
        "",
        "https://rmhstudios.com/daily/lights-out",
    ]
    .join("\n")
}
