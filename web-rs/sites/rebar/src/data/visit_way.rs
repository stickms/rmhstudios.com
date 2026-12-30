//! `lib/rebar-rutabaga/visit-way.ts`: the tram, bus and boat stops nearest the door, the landmarks a short walk away
//! and where to leave a car. Sources: `components/rebar-rutabaga/sources/visit.md`.
//!
//! Nothing here reaches outside this file, so the script (`browser/visit.rs`) compiles it too.

/// A point, in degrees.
#[derive(Clone, Copy, Debug)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

const fn at(lat: f64, lon: f64) -> LatLon {
    LatLon { lat, lon }
}

/// Verkstadsgatan at Skeppsbron, Göteborg (OpenStreetMap way 376896898).
pub const VISIT_POINT: LatLon = at(57.70435, 11.95631);

/// Streets are longer than the crow's line; 1.3 is a common detour factor for a city grid.
pub const DETOUR: f64 = 1.3;
/// Metres a minute on foot.
pub const WALK_M_PER_MIN: f64 = 80.0;

/// `greatCircleKm` of `course-field.ts`: the haversine formula on a sphere of the mean Earth radius.
fn great_circle_km(a: LatLon, b: LatLon) -> f64 {
    let rad = |d: f64| d * std::f64::consts::PI / 180.0;
    let (d_lat, d_lon) = (rad(b.lat - a.lat), rad(b.lon - a.lon));
    let h = (d_lat / 2.0).sin().powi(2) + rad(a.lat).cos() * rad(b.lat).cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * 6371.0088 * h.sqrt().min(1.0).asin()
}

/// Straight-line metres from the door, rounded to ten.
pub fn metres_from(p: LatLon) -> i64 {
    (great_circle_km(VISIT_POINT, p) * 1000.0 / 10.0).round() as i64 * 10
}

/// Minutes on foot from the door: the straight line times the detour, at a walking pace, rounded up, at least one.
pub fn walk_minutes(p: LatLon) -> i64 {
    ((great_circle_km(VISIT_POINT, p) * 1000.0 * DETOUR / WALK_M_PER_MIN).ceil() as i64).max(1)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Tram,
    Bus,
    Boat,
}

impl Mode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tram => "tram",
            Self::Bus => "bus",
            Self::Boat => "boat",
        }
    }
}

pub struct Stop {
    pub id: &'static str,
    pub name: &'static str,
    pub at: LatLon,
    pub lines: &'static [(Mode, &'static str)],
}

use Mode::{Boat, Bus, Tram};

/// The three Västtrafik stops nearest the door, and the lines that call there.
pub const STOPS: [Stop; 3] = [
    Stop {
        id: "stenpiren",
        name: "Stenpiren",
        at: at(57.70566, 11.95744),
        lines: &[
            (Tram, "1"),
            (Tram, "11"),
            (Bus, "X2"),
            (Bus, "X5"),
            (Bus, "61"),
            (Boat, "285"),
            (Boat, "286"),
            (Boat, "287"),
        ],
    },
    Stop {
        id: "domkyrkan",
        name: "Domkyrkan",
        at: at(57.70424, 11.96369),
        lines: &[(Tram, "2"), (Tram, "6"), (Tram, "9"), (Bus, "25")],
    },
    Stop {
        id: "jarntorget",
        name: "Järntorget",
        at: at(57.70013, 11.9531),
        lines: &[(Tram, "1"), (Tram, "3"), (Tram, "6"), (Tram, "9"), (Tram, "11")],
    },
];

/// Real landmarks near the door, nearest first (points from OpenStreetMap).
pub const LANDMARKS: [(&str, LatLon); 6] = [
    ("stenpiren", at(57.70594, 11.95656)),
    ("feskekorka", at(57.701, 11.9578)),
    ("stadsmuseum", at(57.70654, 11.96381)),
    ("domkyrkan", at(57.70454, 11.96531)),
    ("viking", at(57.71272, 11.96534)),
    ("lappstiftet", at(57.71327, 11.96745)),
];

/// Public car parks near the door.
pub const PARKING_SKEPPSBRON: LatLon = at(57.70418, 11.95591);
pub const PARKING_ROSENLUND: LatLon = at(57.70142, 11.95745);
