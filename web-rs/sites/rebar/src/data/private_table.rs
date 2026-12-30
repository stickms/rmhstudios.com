//! `lib/rebar-rutabaga/private-table.ts`: the menu card for a party, how it is seated and what the deposit is of a
//! guest's price. Its palette is the stylesheet's.

use super::dining::{DEPOSIT_SEK, DiningMode, HALL_SEATS, hall_order, places_for, shop_candles};
use super::menu::COURSES;
use super::prices::{JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK};

/// Plates a carrier takes from the pass at once, and how many carry.
pub const PLATES_A_HAND: i64 = 2;
pub const CARRIERS: i64 = 2;
/// The cellar's pairing: eight pours for nine courses.
pub const POURS: i64 = 8;

pub struct MenuCard {
    pub plates: i64,
    pub pours: i64,
    pub rounds: i64,
    pub total: i64,
    pub with_wine: i64,
    pub with_juice: i64,
}

pub fn menu_card(n: i64) -> MenuCard {
    MenuCard {
        plates: n * COURSES.len() as i64,
        pours: n * POURS,
        rounds: (n + PLATES_A_HAND * CARRIERS - 1) / (PLATES_A_HAND * CARRIERS),
        total: n * MENU_PRICE_SEK,
        with_wine: n * (MENU_PRICE_SEK + WINE_PAIRING_SEK),
        with_juice: n * (MENU_PRICE_SEK + JUICE_PAIRING_SEK),
    }
}

pub enum SeatingPlan {
    Patterns { north: usize, south: usize, candles: i64 },
    Hall { tables: usize, per_table: [i64; 6], spare: i64 },
}

/// The seating as `places_for` lays it.
pub fn seating_plan(mode: DiningMode, n: i64) -> SeatingPlan {
    if mode == DiningMode::Patterns {
        let places = places_for(mode, n);
        let north = places.iter().filter(|p| p.side == -1).count();
        return SeatingPlan::Patterns { north, south: places.len() - north, candles: shop_candles(n) };
    }
    let mut per_table = [0_i64; 6];
    for t in hall_order(n) {
        per_table[t] += 1;
    }
    let seats: i64 = HALL_SEATS.iter().sum();
    SeatingPlan::Hall { tables: per_table.iter().filter(|k| **k > 0).count(), per_table, spare: seats - n }
}

/// The deposit as a whole per cent of one guest's price.
pub fn deposit_share() -> i64 {
    (DEPOSIT_SEK * 100 + MENU_PRICE_SEK / 2) / MENU_PRICE_SEK
}

pub const OCCASIONS: [&str; 4] = ["birthday", "wedding", "company", "farewell"];
