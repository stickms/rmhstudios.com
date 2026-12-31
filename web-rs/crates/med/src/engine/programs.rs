//! The program set (`engine/programs.ts`): MD, MD-PhD, DO and DO-PhD. All four on is "no filter", and the only set that
//! includes events with no program reported.

pub const PROGRAM_KEYS: [&str; 4] = ["md", "md-phd", "do", "do-phd"];

/// A set of the four, one bit each, so it is `Copy` and always in canonical order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Programs(u8);

impl Default for Programs {
    fn default() -> Self {
        Self::ALL
    }
}

/// Degree and program of one key.
pub fn pair(key: usize) -> (&'static str, &'static str) {
    [("MD", "REG"), ("MD", "PHD"), ("DO", "REG"), ("DO", "PHD")][key]
}

fn index(degree: &str, program: &str) -> usize {
    usize::from(degree != "MD") * 2 + usize::from(program != "REG")
}

impl Programs {
    pub const ALL: Self = Self(0b1111);
    pub const NONE: Self = Self(0);

    pub fn has(self, key: usize) -> bool {
        self.0 & (1 << key) != 0
    }

    pub fn is_all(self) -> bool {
        self == Self::ALL
    }

    pub fn keys(self) -> impl Iterator<Item = usize> {
        (0..4).filter(move |k| self.has(*k))
    }

    pub fn of(keys: impl IntoIterator<Item = usize>) -> Self {
        Self(keys.into_iter().filter(|k| *k < 4).fold(0, |set, k| set | 1 << k))
    }

    /// The set a comma list names, any case and order, or `all`. None when it names nothing known.
    pub fn parse(raw: &str) -> Option<Self> {
        let words: Vec<String> = raw.split(',').map(|w| w.trim().to_ascii_lowercase()).collect();
        if words.iter().any(|w| w == "all") {
            return Some(Self::ALL);
        }
        let set = Self::of(words.iter().filter_map(|w| PROGRAM_KEYS.iter().position(|k| k == w)));
        (set != Self::NONE).then_some(set)
    }

    /// The URL value, in canonical order.
    pub fn value(self) -> String {
        self.keys().map(|k| PROGRAM_KEYS[k]).collect::<Vec<_>>().join(",")
    }

    /// The public API's `programs`: left out when every program is on.
    pub fn query_value(self) -> Option<String> {
        (!self.is_all() && self != Self::NONE).then(|| self.value())
    }

    /// The set the old `degree` and `program` parameters meant.
    pub fn from_legacy(degree: Option<&str>, program: Option<&str>) -> Self {
        Self::of((0..4).filter(|k| {
            let (d, p) = pair(*k);
            degree.is_none_or(|degree| degree == d) && program.is_none_or(|program| program == "ALL" || program == p)
        }))
    }

    /// Press one: the last one that is on cannot be turned off.
    pub fn toggle(self, key: usize) -> Self {
        let next = Self(self.0 ^ (1 << key));
        if next == Self::NONE { self } else { next }
    }

    /// Whether a school of `degree` with `program` (None: not reported) belongs.
    pub fn matches(self, degree: &str, program: Option<&str>) -> bool {
        program.map_or(self.is_all(), |program| self.has(index(degree, program)))
    }

    /// The school page's `ALL | REG | PHD` for a school of `degree`.
    pub fn school_program(self, degree: &str) -> &'static str {
        match (self.has(index(degree, "REG")), self.has(index(degree, "PHD"))) {
            (true, false) => "REG",
            (false, true) => "PHD",
            _ => "ALL",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_url() {
        assert_eq!(Programs::parse("DO-phd, md ,x").map(Programs::value), Some("md,do-phd".into()));
        assert_eq!(Programs::parse("all"), Some(Programs::ALL));
        assert_eq!(Programs::parse("x"), None);
        assert_eq!(Programs::ALL.query_value(), None);
        assert_eq!(Programs::from_legacy(Some("DO"), Some("PHD")).value(), "do-phd");
        assert_eq!(Programs::of([0]).toggle(0), Programs::of([0]));
        assert_eq!(Programs::of([0, 3]).school_program("DO"), "PHD");
    }
}
