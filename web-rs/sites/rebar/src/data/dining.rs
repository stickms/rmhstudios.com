//! `lib/rebar-rutabaga/dining.ts`: private dining as numbers and positions. Coordinates are SVG units in a 720 x 380
//! drawing; the pattern shop is drawn at 118 units to the metre.

use super::prices::MENU_PRICE_SEK;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiningMode {
    Patterns,
    Hall,
}

impl DiningMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Patterns => "patterns",
            Self::Hall => "hall",
        }
    }

    /// The fewest and most guests (`DINING`).
    pub const fn limits(self) -> (i64, i64) {
        match self {
            Self::Patterns => (6, 10),
            Self::Hall => (14, 22),
        }
    }
}

/// Deposit per guest, kronor, as the four steps say.
pub const DEPOSIT_SEK: i64 = 500;
/// The hall's six tables.
pub const HALL_SEATS: [i64; 6] = [4, 4, 3, 4, 4, 3];
pub const SVG_W: f64 = 720.0;
pub const SVG_H: f64 = 380.0;
pub const UNITS_PER_M: f64 = 118.0;

/// A table's box in the drawing.
#[derive(Clone, Copy)]
pub struct Table {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The pattern-shop table: 5.4 m by 1.0 m, centred.
pub const SHOP_TABLE: Table = Table {
    x: (SVG_W - 5.4 * UNITS_PER_M) / 2.0,
    y: (SVG_H - UNITS_PER_M) / 2.0,
    w: 5.4 * UNITS_PER_M,
    h: UNITS_PER_M,
};

/// The hall's tables, drawn at 50 units to the metre.
pub fn hall_tables() -> [Table; 6] {
    std::array::from_fn(|i| Table {
        x: 62.0 + (i % 3) as f64 * 225.0,
        y: 104.0 + (i / 3) as f64 * 140.0,
        w: 150.0,
        h: 48.0,
    })
}

pub fn clamp_guests(mode: DiningMode, n: i64) -> i64 {
    let (min, max) = mode.limits();
    n.clamp(min, max)
}

pub const fn total_sek(n: i64) -> i64 {
    n * MENU_PRICE_SEK
}

pub const fn deposit_sek(n: i64) -> i64 {
    n * DEPOSIT_SEK
}

/// Candles on the pattern-shop table: one between every two guests.
pub const fn shop_candles(n: i64) -> i64 {
    (n + 1) / 2
}

#[derive(Clone, Copy)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    /// Which way the knife and fork point: -1 for the north side, 1 for the south.
    pub side: i8,
}

/// `Math.round(v * 10) / 10` for the drawing's positive numbers.
fn r1(v: f64) -> f64 {
    (v * 10.0 + 0.5).floor() / 10.0
}

/// The hall's table for each of `n` guests, handed round one at a time up to each table's seats.
pub fn hall_order(n: i64) -> Vec<usize> {
    let mut seated = [0_i64; 6];
    (0..n.max(0) as usize)
        .map(|i| {
            let mut t = i % 6;
            for _ in 0..6 {
                if seated[t] < HALL_SEATS[t] {
                    break;
                }
                t = (t + 1) % 6;
            }
            seated[t] += 1;
            t
        })
        .collect()
}

/// Where each of `n` places goes. Every index keeps its own place across modes, so the page can move them.
pub fn places_for(mode: DiningMode, n: i64) -> Vec<Place> {
    if mode == DiningMode::Patterns {
        let top = (n + 1) / 2;
        let bottom = n - top;
        let t = SHOP_TABLE;
        return (0..n)
            .map(|i| {
                let row = i % 2;
                let k = (i / 2) as f64;
                let count = if row == 0 { top } else { bottom } as f64;
                Place {
                    x: r1(t.x + (t.w * (k + 0.5)) / count),
                    y: r1(if row == 0 { t.y + 26.0 } else { t.y + t.h - 26.0 }),
                    side: if row == 0 { -1 } else { 1 },
                }
            })
            .collect();
    }
    let tables = hall_tables();
    let mut used = [0_u32; 6];
    hall_order(n)
        .into_iter()
        .map(|ti| {
            let tb = tables[ti];
            let k = used[ti];
            used[ti] += 1;
            let north = k < 2;
            let x = tb.x + tb.w * if k % 2 == 0 { 0.28 } else { 0.72 };
            Place {
                x: r1(x),
                y: r1(if north { tb.y - 20.0 } else { tb.y + tb.h + 20.0 }),
                side: if north { -1 } else { 1 },
            }
        })
        .collect()
}

/// The candles: along the centre of the pattern-shop table, or one on each of the hall's six tables.
pub fn candles_for(mode: DiningMode, n: i64) -> Vec<(f64, f64)> {
    if mode == DiningMode::Patterns {
        let c = shop_candles(n);
        let t = SHOP_TABLE;
        return (0..c).map(|j| (r1(t.x + (t.w * (j as f64 + 0.5)) / c as f64), r1(t.y + t.h / 2.0))).collect();
    }
    hall_tables().iter().map(|t| (t.x + t.w / 2.0, t.y + t.h / 2.0)).collect()
}
