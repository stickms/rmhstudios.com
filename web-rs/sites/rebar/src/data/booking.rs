//! `lib/rebar-rutabaga/booking.ts`: the booking rules the page shows (Wednesday to Saturday, two seatings, the month
//! after next, turning over in Europe/Stockholm), and the tally marks of `BookingLedger.tsx`. Node keeps the book and
//! decides what is taken; nothing here is trusted by it. An instant is milliseconds since the Unix epoch.
//!
//! The script (`browser/reservations.rs`) compiles this too, beside its own `hours`.

use crate::organic::{num, rng};

use super::hours::{self, DAY_MS, SERVICE_DOW, Ymd};

/// The two seatings, as the page prints them.
pub const SEATINGS: [&str; 2] = ["17:30", "20:45"];
/// Covers per seating.
pub const COVERS_PER_SEATING: i64 = 22;
/// Largest party the form takes. Above this the email address is the path.
pub const MAX_PARTY_SIZE: i64 = 6;

/// A month, `(year, 1 to 12)`.
pub type Month = (i32, u32);

pub fn add_months((y, m): Month, n: i32) -> Month {
    let zero = y * 12 + (m as i32 - 1) + n;
    (zero.div_euclid(12), zero.rem_euclid(12) as u32 + 1)
}

/// The single month open for booking: the month after next, as Göteborg's calendar has `now`.
pub fn bookable_month(now: i64) -> Month {
    let local = hours::stockholm_now(now);
    add_months((local.y, local.m), 2)
}

/// Every servable date of a month, in order.
pub fn service_dates_in((y, m): Month) -> Vec<Ymd> {
    let (next_y, next_m) = add_months((y, m), 1);
    let first = hours::day_number(Ymd { y, m, d: 1 });
    let end = hours::day_number(Ymd { y: next_y, m: next_m, d: 1 });
    (first..end).map(hours::from_day_number).filter(|d| SERVICE_DOW.contains(&hours::day_of_week(*d))).collect()
}

pub struct Window {
    /// 09:00 in Stockholm on the first of next month.
    pub opens_at: i64,
    /// The month it will offer.
    pub month: Month,
}

/// The next booking window.
pub fn next_window(now: i64) -> Window {
    let local = hours::stockholm_now(now);
    let (y, m) = add_months((local.y, local.m), 1);
    // 09:00 is 08:00 UTC in winter and 07:00 UTC in summer.
    let day = hours::day_number(Ymd { y, m, d: 1 }) * DAY_MS;
    let winter = day + 8 * 3_600_000;
    let opens_at = if hours::offset_min(winter) == 60 { winter } else { day + 7 * 3_600_000 };
    Window { opens_at, month: add_months(bookable_month(now), 1) }
}

/// Whole days and hours from `now` until `then`, floored at zero.
pub fn until_parts(now: i64, then: i64) -> (i64, i64) {
    let ms = (then - now).max(0);
    (ms / DAY_MS, (ms % DAY_MS) / 3_600_000)
}

/// Taken seats as tally marks: full gates of five and loose strokes.
pub fn tally_groups(taken: i64) -> (i64, i64) {
    let n = taken.clamp(0, COVERS_PER_SEATING);
    (n / 5, n % 5)
}

fn r1(n: f64) -> String {
    num(n, 10.0)
}

/// One hand stroke from (x1, y1) to (x2, y2): a few straight steps, each nudged off the line.
fn stroke(seed: u32, (x1, y1): (f64, f64), (x2, y2): (f64, f64), steps: u32, amp: f64) -> String {
    let mut r = rng(seed);
    let mut d = format!("M{} {}", r1(x1 + (r.next() - 0.5) * amp), r1(y1));
    for i in 1..=steps {
        let f = f64::from(i) / f64::from(steps);
        let off = if i == steps { (r.next() - 0.5) * amp } else { (r.next() - 0.5) * amp * 2.0 };
        let x = r1(x1 + (x2 - x1) * f + off);
        let y = r1(y1 + (y2 - y1) * f + (r.next() - 0.5) * amp * 0.6);
        d.push_str(&format!("L{x} {y}"));
    }
    d
}

/// The two paths of a tally: the line it stands on, and the marks.
pub fn tally_paths(taken: i64, seed: u32) -> (String, String) {
    let (gates, strokes) = tally_groups(taken);
    let mut marks = String::new();
    let mut x = 4.0;
    let mut k = seed * 97;
    let mut mark = |from: (f64, f64), to: (f64, f64), steps: u32, amp: f64| {
        marks.push_str(&stroke(k, from, to, steps, amp));
        k += 1;
    };
    for _ in 0..gates {
        for s in 0..4 {
            let at = x + f64::from(s) * 5.0;
            mark((at, 3.0), (at, 19.0), 3, 0.9);
        }
        mark((x - 3.0, 16.0), (x + 19.0, 6.0), 4, 1.2);
        x += 32.0;
    }
    for s in 0..strokes as u32 {
        let at = x + f64::from(s) * 5.0;
        mark((at, 3.0), (at, 19.0), 3, 0.9);
    }
    (stroke(seed * 13 + 5, (0.0, 20.5), (168.0, 20.5), 9, 1.1), marks)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `booking.ts`'s answers (`pnpm exec tsx`) at instants around the turns of months and of summer time.
    #[test]
    fn the_window_as_the_typescript_has_it() {
        #[allow(clippy::type_complexity)]
        let cases: [(i64, Month, i64, Month, (i64, i64)); 8] = [
            (1_798_632_000_000, (2027, 2), 1_798_790_400_000, (2027, 3), (1, 20)),
            (1_801_436_399_000, (2027, 3), 1_801_468_800_000, (2027, 4), (0, 9)),
            (1_801_436_400_000, (2027, 4), 1_803_888_000_000, (2027, 5), (28, 9)),
            (1_803_857_400_000, (2027, 5), 1_806_562_800_000, (2027, 6), (31, 7)),
            (1_805_104_800_000, (2027, 5), 1_806_562_800_000, (2027, 6), (16, 21)),
            (1_822_343_400_000, (2027, 12), 1_825_056_000_000, (2028, 1), (31, 9)),
            (1_823_990_400_000, (2027, 12), 1_825_056_000_000, (2028, 1), (12, 8)),
            (1_830_294_000_000, (2028, 3), 1_833_004_800_000, (2028, 4), (31, 9)),
        ];
        for (now, open, opens_at, month, until) in cases {
            let window = next_window(now);
            assert_eq!((bookable_month(now), window.opens_at, window.month), (open, opens_at, month), "{now}");
            assert_eq!(until_parts(now, window.opens_at), until, "{now}");
        }
    }

    #[test]
    fn the_nights_of_a_month() {
        let days: Vec<u32> = service_dates_in((2027, 2)).iter().map(|date| date.d).collect();
        assert_eq!(days, [3, 4, 5, 6, 10, 11, 12, 13, 17, 18, 19, 20, 24, 25, 26, 27]);
    }

    #[test]
    fn a_tally_as_react_draws_it() {
        let (line, marks) = tally_paths(13, 5);
        assert_eq!(
            line,
            "M0.3 20.5L18.2 20.4L37.3 20.8L56.8 20.2L75.1 20.6L94.4 20.8L112.9 20.4L129.6 20.4L150 20.2L168.1 20.3"
        );
        assert_eq!(
            marks,
            "M3.9 3L4.1 8.3L4.3 13.8L3.6 19.3M9 3L9.7 8.2L8.4 13.9L9 18.8M13.9 3L13.2 8.1L14.8 13.7L14.2 18.8M19 3L19.2 8.5L19.8 13.8L18.6 19.1M1 16L7.5 13.7L12.5 11L17.4 8.7L23 6M35.7 3L36.5 8.3L35.1 13.7L36.2 19.1M41.2 3L40.9 8.6L41.3 13.9L41.1 19.2M45.9 3L45.2 8.5L46.7 13.9L46.2 19M51.2 3L51.1 8.1L50.7 13.8L50.9 18.8M33.3 16L38.7 13.4L44.6 11.3L50.5 8.8L55.2 6.3M68.3 3L68.3 8.1L68.2 13.5L67.7 19M72.7 3L73.1 8.3L72.9 13.8L72.8 18.8M77.7 3L77.2 8.4L78.2 13.8L77.7 19"
        );
    }
}
