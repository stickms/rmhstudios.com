//! `theory/staff-intervals.ts`: reading intervals off the staff.

use super::clef::{Clef, clef_step};
use crate::engine::learn::staff::staff_step;

kit::names!(IntervalDirection { Up = "up", Down = "down" });
kit::names!(SizeName {
    Second = "second",
    Third = "third",
    Fourth = "fourth",
    Fifth = "fifth",
    Sixth = "sixth",
    Seventh = "seventh",
    Octave = "octave",
});
kit::names!(QualityName {
    MinorSecond = "minor-second",
    MajorSecond = "major-second",
    MinorThird = "minor-third",
    MajorThird = "major-third",
    PerfectFourth = "perfect-fourth",
    Tritone = "tritone",
    PerfectFifth = "perfect-fifth",
    MinorSixth = "minor-sixth",
    MajorSixth = "major-sixth",
    MinorSeventh = "minor-seventh",
    MajorSeventh = "major-seventh",
    PerfectOctave = "perfect-octave",
});

pub const SIZE_NAMES: [SizeName; 7] = [
    SizeName::Second,
    SizeName::Third,
    SizeName::Fourth,
    SizeName::Fifth,
    SizeName::Sixth,
    SizeName::Seventh,
    SizeName::Octave,
];

/// By semitones, 1 to 12.
pub const QUALITY_NAMES: [QualityName; 12] = [
    QualityName::MinorSecond,
    QualityName::MajorSecond,
    QualityName::MinorThird,
    QualityName::MajorThird,
    QualityName::PerfectFourth,
    QualityName::Tritone,
    QualityName::PerfectFifth,
    QualityName::MinorSixth,
    QualityName::MajorSixth,
    QualityName::MinorSeventh,
    QualityName::MajorSeventh,
    QualityName::PerfectOctave,
];

/// What a question's answer buttons are named: a size or a quality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaffIntervalName {
    Size(SizeName),
    Quality(QualityName),
}

impl StaffIntervalName {
    pub fn word(self) -> &'static str {
        match self {
            Self::Size(s) => s.word(),
            Self::Quality(q) => q.word(),
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        SIZE_NAMES
            .into_iter()
            .find(|s| s.word() == word)
            .map(Self::Size)
            .or_else(|| QUALITY_NAMES.into_iter().find(|q| q.word() == word).map(Self::Quality))
    }
}

pub fn is_size_name(v: &str) -> bool {
    matches!(StaffIntervalName::parse(v), Some(StaffIntervalName::Size(_)))
}
pub fn is_quality_name(v: &str) -> bool {
    matches!(StaffIntervalName::parse(v), Some(StaffIntervalName::Quality(_)))
}
pub fn is_staff_interval_name(v: &str) -> bool {
    StaffIntervalName::parse(v).is_some()
}

/// Staff steps from the first note to the second, by size.
pub fn size_steps(size: SizeName) -> i32 {
    size as i32 + 1
}

pub fn semitones_of(name: QualityName) -> i32 {
    name as i32 + 1
}

pub fn sizes_of_quality(name: QualityName) -> &'static [SizeName] {
    use QualityName as Q;
    match name {
        Q::MinorSecond | Q::MajorSecond => &[SizeName::Second],
        Q::MinorThird | Q::MajorThird => &[SizeName::Third],
        Q::PerfectFourth => &[SizeName::Fourth],
        Q::Tritone => &[SizeName::Fourth, SizeName::Fifth],
        Q::PerfectFifth => &[SizeName::Fifth],
        Q::MinorSixth | Q::MajorSixth => &[SizeName::Sixth],
        Q::MinorSeventh | Q::MajorSeventh => &[SizeName::Seventh],
        Q::PerfectOctave => &[SizeName::Octave],
    }
}

/// A written note: the natural it sits on (MIDI) and the accidental printed beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntervalNote {
    pub written: i32,
    pub accidental: i32,
}

pub fn sounds_as(n: IntervalNote) -> i32 {
    n.written + n.accidental
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntervalQuestion {
    pub clef: Clef,
    pub first: IntervalNote,
    pub second: IntervalNote,
    pub direction: IntervalDirection,
    pub answer: StaffIntervalName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntervalAnswer {
    pub name: StaffIntervalName,
}

const MIN_STEP: i32 = -4;
const MAX_STEP: i32 = 12;
const NATURAL_PCS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// The natural at a diatonic step (the inverse of `staff_step` for naturals).
pub fn natural_at_step(step: i32) -> i32 {
    let k = step - staff_step(60);
    let octave = 4 + k.div_euclid(7);
    (octave + 1) * 12 + NATURAL_PCS[k.rem_euclid(7) as usize]
}

pub fn on_the_staff(clef: Clef, written: i32) -> bool {
    (MIN_STEP..=MAX_STEP).contains(&clef_step(clef, written))
}

pub fn starting_notes(clef: Clef) -> Vec<i32> {
    (24..=96).filter(|&m| NATURAL_PCS.contains(&(m % 12)) && on_the_staff(clef, m)).collect()
}

/// The second note of an interval written `size` above or below `first`.
#[allow(clippy::too_many_arguments)]
pub fn spell_second(
    clef: Clef,
    first: i32,
    direction: IntervalDirection,
    size: SizeName,
    semitones: Option<i32>,
    accidentals: bool,
    in_window: bool,
) -> Option<IntervalNote> {
    let sign = if direction == IntervalDirection::Up { 1 } else { -1 };
    let written = natural_at_step(staff_step(first) + sign * size_steps(size));
    if in_window && !on_the_staff(clef, written) {
        return None;
    }
    let Some(semitones) = semitones else { return Some(IntervalNote { written, accidental: 0 }) };
    let acc = first + sign * semitones - written;
    if acc == 0 {
        return Some(IntervalNote { written, accidental: 0 });
    }
    if !accidentals || (acc != 1 && acc != -1) {
        return None;
    }
    Some(IntervalNote { written, accidental: acc })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spelling {
    pub first: IntervalNote,
    pub second: IntervalNote,
}

/// Every way to write `name` going `direction` on `clef`, from any natural start.
pub fn spellings(
    clef: Clef,
    name: StaffIntervalName,
    direction: IntervalDirection,
    accidentals: bool,
) -> Vec<Spelling> {
    let mut out = Vec::new();
    for first in starting_notes(clef) {
        let at = IntervalNote { written: first, accidental: 0 };
        match name {
            StaffIntervalName::Size(size) => {
                if let Some(second) = spell_second(clef, first, direction, size, None, false, true) {
                    out.push(Spelling { first: at, second });
                }
            }
            StaffIntervalName::Quality(q) => {
                for &size in sizes_of_quality(q) {
                    if let Some(second) =
                        spell_second(clef, first, direction, size, Some(semitones_of(q)), accidentals, true)
                    {
                        out.push(Spelling { first: at, second });
                    }
                }
            }
        }
    }
    out
}

/// The note an answer would have put second.
pub fn implied_second(q: &IntervalQuestion, said: StaffIntervalName) -> IntervalNote {
    let first = q.first.written;
    match said {
        StaffIntervalName::Size(size) => {
            spell_second(q.clef, first, q.direction, size, None, false, false).unwrap_or(q.second)
        }
        StaffIntervalName::Quality(name) => {
            let semis = Some(semitones_of(name));
            let sizes = sizes_of_quality(name);
            for window in [true, false] {
                for &size in sizes {
                    if let Some(exact) = spell_second(q.clef, first, q.direction, size, semis, true, window) {
                        return exact;
                    }
                }
            }
            spell_second(q.clef, first, q.direction, sizes[0], None, false, false).unwrap_or(q.second)
        }
    }
}

pub fn semitones_between(q: &IntervalQuestion) -> i32 {
    (sounds_as(q.second) - sounds_as(q.first)).abs()
}

pub fn steps_between(q: &IntervalQuestion) -> i32 {
    (staff_step(q.second.written) - staff_step(q.first.written)).abs()
}

kit::names!(MissUnit { Steps = "steps", Semitones = "semitones" });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntervalMiss {
    pub unit: MissUnit,
    pub n: i32,
    pub wider: bool,
}

/// Compare a wrong answer with the right one; None when they are the same name.
pub fn describe_interval_miss(right: StaffIntervalName, said: StaffIntervalName) -> Option<IntervalMiss> {
    use StaffIntervalName::{Quality, Size};
    if right == said {
        return None;
    }
    let (unit, d) = match (right, said) {
        (Size(r), Size(s)) => (MissUnit::Steps, size_steps(s) - size_steps(r)),
        (Quality(r), Quality(s)) => (MissUnit::Semitones, semitones_of(s) - semitones_of(r)),
        _ => return Some(IntervalMiss { unit: MissUnit::Steps, n: 1, wider: false }),
    };
    Some(IntervalMiss { unit, n: d.abs(), wider: d > 0 })
}

kit::names!(Tier { Size = "size", Quality = "quality" });

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffIntervalLesson {
    pub tier: Tier,
    pub pool: Vec<StaffIntervalName>,
    pub directions: &'static [IntervalDirection],
    pub clefs: &'static [Clef],
    pub accidentals: bool,
}

pub const STAFF_INTERVAL_LESSON_IDS: [&str; 5] = [
    "intervals-read-second-third",
    "intervals-read-fourth-fifth-octave",
    "intervals-read-all-sizes",
    "intervals-read-seconds-thirds-quality",
    "intervals-read-quality-wider",
];

/// The lesson's setting, or None for an id that is not an interval-reading lesson.
pub fn staff_interval_lesson(lesson_id: &str) -> Option<StaffIntervalLesson> {
    use IntervalDirection::{Down, Up};
    let at = STAFF_INTERVAL_LESSON_IDS.iter().position(|&id| id == lesson_id)?;
    let sizes = |names: &[SizeName]| names.iter().map(|&s| StaffIntervalName::Size(s)).collect();
    let qualities = |names: &[QualityName]| names.iter().map(|&q| StaffIntervalName::Quality(q)).collect();
    let lesson =
        |tier, pool, directions, clefs, accidentals| StaffIntervalLesson { tier, pool, directions, clefs, accidentals };
    Some(match at {
        0 => lesson(Tier::Size, sizes(&SIZE_NAMES[..2]), &[Up][..], &[Clef::Treble][..], false),
        1 => lesson(
            Tier::Size,
            sizes(&[SizeName::Third, SizeName::Fourth, SizeName::Fifth, SizeName::Octave]),
            &[Up],
            &[Clef::Treble],
            false,
        ),
        2 => lesson(Tier::Size, sizes(&SIZE_NAMES), &[Up, Down], &[Clef::Treble, Clef::Bass], false),
        3 => lesson(Tier::Quality, qualities(&QUALITY_NAMES[..4]), &[Up, Down], &[Clef::Treble, Clef::Bass], false),
        _ => lesson(Tier::Quality, qualities(&QUALITY_NAMES[4..]), &[Up, Down], &[Clef::Treble, Clef::Bass], true),
    })
}
