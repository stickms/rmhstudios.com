//! `theory/intervals.ts`: the intervals the ear lessons name.

kit::names!(IntervalName {
    Unison = "unison",
    Second = "second",
    Third = "third",
    Fourth = "fourth",
    Fifth = "fifth",
    Sixth = "sixth",
    Seventh = "seventh",
    Octave = "octave",
});

/// The names, narrowest first.
pub const INTERVAL_NAMES: [IntervalName; 8] = [
    IntervalName::Unison,
    IntervalName::Second,
    IntervalName::Third,
    IntervalName::Fourth,
    IntervalName::Fifth,
    IntervalName::Sixth,
    IntervalName::Seventh,
    IntervalName::Octave,
];

impl IntervalName {
    /// `INTERVALS[name].semitones`: every size the name covers.
    pub fn semitones(self) -> &'static [i32] {
        match self {
            Self::Unison => &[0],
            Self::Second => &[2],
            Self::Third => &[3, 4],
            Self::Fourth => &[5],
            Self::Fifth => &[7],
            Self::Sixth => &[8, 9],
            Self::Seventh => &[10, 11],
            Self::Octave => &[12],
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        INTERVAL_NAMES.into_iter().find(|name| name.word() == word)
    }
}

/// The interval between two pitches, whichever is higher; None when it is not one of the names.
pub fn interval_of(a: f64, b: f64) -> Option<IntervalName> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let size = (kit::js::round(b) - kit::js::round(a)).abs();
    INTERVAL_NAMES.into_iter().find(|name| name.semitones().contains(&size))
}
