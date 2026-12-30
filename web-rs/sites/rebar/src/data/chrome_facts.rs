//! `lib/rebar-rutabaga/chrome-facts.ts`: the computed facts the footer stamps.

use super::menu::COURSES;

/// Water at serving temperature, in grams per cubic centimetre.
pub const WATER_G_PER_CM3: f64 = 1.0;

/// Grams of one sphere of `diameter_mm`, if it were water.
pub fn sphere_grams(diameter_mm: f64) -> f64 {
    let cm = diameter_mm / 10.0;
    (std::f64::consts::PI / 6.0) * cm.powi(3) * WATER_G_PER_CM3
}

/// One sphere of each of the nine courses, summed, to one decimal.
pub fn menu_sphere_grams() -> f64 {
    let sum: f64 = COURSES.iter().map(|course| sphere_grams(f64::from(course.diameter_mm))).sum();
    (sum * 10.0).round() / 10.0
}

/// The lightest and heaviest single sphere on the menu, in grams to three and one places.
pub fn sphere_gram_range() -> (f64, f64) {
    let grams = COURSES.iter().map(|course| sphere_grams(f64::from(course.diameter_mm)));
    let min = grams.clone().fold(f64::INFINITY, f64::min);
    let max = grams.fold(f64::NEG_INFINITY, f64::max);
    ((min * 1000.0).round() / 1000.0, (max * 10.0).round() / 10.0)
}
