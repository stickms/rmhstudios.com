//! The day, its puzzle number and the seeded draws (`lib/daily-puzzles/seed.ts`). The day is New York's.

/// A calendar day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

/// Days from 1970-01-01 to a civil date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl Day {
    pub fn new(y: i32, m: u32, d: u32) -> Self {
        Self { y, m, d }
    }

    /// Days since 1970-01-01.
    pub fn number(self) -> i64 {
        days_from_civil(self.y.into(), self.m.into(), self.d.into())
    }

    pub fn from_number(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        Self { y: (yoe + era * 400 + i64::from(m <= 2)) as i32, m, d }
    }

    /// `days` on, or back.
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, days: i64) -> Self {
        Self::from_number(self.number() + days)
    }

    /// 0 is Sunday.
    pub fn weekday(self) -> u32 {
        (self.number() + 4).rem_euclid(7) as u32
    }

    /// `YYYY-MM-DD` of a day that exists (`parseDay`).
    pub fn parse(text: &str) -> Option<Self> {
        let b = text.as_bytes();
        let digit = |i: usize| b[i].is_ascii_digit();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || ![0, 1, 2, 3, 5, 6, 8, 9].into_iter().all(digit) {
            return None;
        }
        let day = Self::new(text[..4].parse().ok()?, text[5..7].parse().ok()?, text[8..].parse().ok()?);
        (Self::from_number(day.number()) == day).then_some(day)
    }

    /// `formatDateKey`.
    pub fn key(self) -> String {
        let y = (10_000 + self.y).to_string();
        let m = (100 + self.m).to_string();
        let d = (100 + self.d).to_string();
        [&y[1..], "-", &m[1..], "-", &d[1..]].concat()
    }

    /// `getDateSeed`.
    pub fn seed(self) -> i32 {
        self.y * 10_000 + (self.m * 100 + self.d) as i32
    }

    /// `getPuzzleNumber`: days since the first of April 2026, which is number 1.
    pub fn puzzle_number(self) -> i64 {
        self.number() - days_from_civil(2026, 4, 1) + 1
    }
}

const HOUR: f64 = 3_600_000.0;

/// The `n`th Sunday of a month.
fn sunday(y: i32, m: u32, n: u32) -> i64 {
    let first = Day::new(y, m, 1);
    first.number() + i64::from((7 - first.weekday()) % 7 + 7 * (n - 1))
}

/// How far New York's clocks are behind UTC at an instant: summer time from the second Sunday of March, 2 o'clock, to
/// the first Sunday of November, 2 o'clock (the rule since 2007).
fn behind_ms(clock: f64) -> f64 {
    let y = Day::from_number((clock / (24.0 * HOUR)).floor() as i64).y;
    let from = sunday(y, 3, 2) as f64 * 24.0 * HOUR + 7.0 * HOUR;
    let to = sunday(y, 11, 1) as f64 * 24.0 * HOUR + 6.0 * HOUR;
    if clock >= from && clock < to { 4.0 * HOUR } else { 5.0 * HOUR }
}

/// Today in New York (`getTodayEST`), for `Date.now()`.
pub fn today(clock: f64) -> Day {
    Day::from_number(((clock - behind_ms(clock)) / (24.0 * HOUR)).floor() as i64)
}

/// The hub's countdown (`msToNextEstMidnight`): a day of 24 hours less the time New York's clocks show.
pub fn ms_to_next_midnight(clock: f64) -> f64 {
    let wall = ((clock - behind_ms(clock)) / 1000.0).floor() as i64;
    ((86_400 - wall.rem_euclid(86_400)) * 1000) as f64
}

/// `new Date(clock).toISOString()`, for `completedAt`.
pub fn iso(clock: f64) -> String {
    let ms = clock.floor() as i64;
    let day = Day::from_number(ms.div_euclid(86_400_000));
    let of_day = ms.rem_euclid(86_400_000);
    let two = |n: i64| (100 + n).to_string().split_off(1);
    let milli = (1000 + of_day % 1000).to_string().split_off(1);
    [
        &day.key(),
        "T",
        &two(of_day / 3_600_000),
        ":",
        &two(of_day / 60_000 % 60),
        ":",
        &two(of_day / 1000 % 60),
        ".",
        &milli,
        "Z",
    ]
    .concat()
}

/// `createSeededRng`: mulberry32.
pub fn rng(seed: i64) -> impl FnMut() -> f64 {
    let mut state = seed as i32;
    move || kit::js::mulberry32(&mut state)
}

/// `seededShuffle`.
pub fn shuffle<T: Clone>(items: &[T], rng: &mut impl FnMut() -> f64) -> Vec<T> {
    let mut out = items.to_vec();
    for i in (1..out.len()).rev() {
        let j = (rng() * (i + 1) as f64).floor() as usize;
        out.swap(i, j);
    }
    out
}

/// `seededPick`.
pub fn pick<T: Clone>(items: &[T], n: usize, rng: &mut impl FnMut() -> f64) -> Vec<T> {
    let mut out = shuffle(items, rng);
    out.truncate(n);
    out
}
