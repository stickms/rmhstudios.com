//! What the React app works out for display: `lib/rideshare/{classes,geo,report-window}.ts`. The fare a rider pays and
//! what a driver is paid are the server's (`/api/rideshare/**`); these are the estimates the page shows.

pub struct Class {
    pub id: &'static str,
    pub name: &'static str,
    pub tagline: &'static str,
    pub description: &'static str,
    pub seats: usize,
    pub multiplier: f64,
    /// The model page's slug (`modelSlugFor`).
    pub slug: &'static str,
}

const fn class(
    id: &'static str,
    name: &'static str,
    tagline: &'static str,
    description: &'static str,
    seats: usize,
    multiplier: f64,
    slug: &'static str,
) -> Class {
    Class { id, name, tagline, description, seats, multiplier, slug }
}

pub const CLASSES: [Class; 7] = [
    class("RMH_X", "RMH-X", "Everyday rides", "Affordable, reliable rides for up to 4 people.", 4, 1.0, "x"),
    class(
        "RMH_BIKE",
        "RMH-Bike",
        "Beat the traffic",
        "A nippy bike or e-scooter for quick solo trips.",
        1,
        0.55,
        "bike",
    ),
    class("RMH_XL", "RMH-XL", "Room for the crew", "Spacious SUVs and vans seating up to 6 passengers.", 6, 1.6, "xl"),
    class(
        "RMH_COMFORT",
        "RMH-Comfort",
        "Extra legroom",
        "Newer cars, top-rated drivers, and a little more space.",
        4,
        1.3,
        "comfort",
    ),
    class(
        "RMH_GREEN",
        "RMH-Green",
        "Ride electric",
        "Hybrid and fully-electric vehicles for a lighter footprint.",
        4,
        1.15,
        "green",
    ),
    class(
        "RMH_BLACK",
        "RMH-Black",
        "Premium luxury",
        "High-end vehicles with professional, vetted drivers.",
        4,
        2.4,
        "black",
    ),
    class(
        "RMH_HELI",
        "RMH-Heli",
        "Skip the ground",
        "A premium helicopter transfer for the ultimate trip.",
        4,
        12.0,
        "heli",
    ),
];

/// `rideClassName`.
pub fn class_name(id: &str) -> &str {
    CLASSES.iter().find(|c| c.id == id).map_or(id, |c| c.name)
}

pub const BASE_CENTS: f64 = 250.0;
pub const PER_KM_CENTS: f64 = 120.0;
pub const PER_MIN_CENTS: f64 = 22.0;
pub const MINIMUM_CENTS: f64 = 400.0;
pub const TIP_PERCENTS: [f64; 4] = [0.0, 0.1, 0.15, 0.2];
pub const MAX_TIP_CENTS: f64 = 50_000.0;

/// `Math.round`.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fare {
    pub base: f64,
    pub distance: f64,
    pub time: f64,
    pub multiplier: f64,
    pub total: f64,
}

/// `fareBreakdown`.
pub fn fare(meters: Option<f64>, seconds: Option<f64>, class: &str) -> Fare {
    let multiplier = CLASSES.iter().find(|c| c.id == class).map_or(1.0, |c| c.multiplier);
    let distance = PER_KM_CENTS * (meters.unwrap_or(0.0) / 1000.0);
    let time = PER_MIN_CENTS * (seconds.unwrap_or(0.0) / 60.0);
    let total = round((BASE_CENTS + distance + time) * multiplier).max(MINIMUM_CENTS);
    Fare {
        base: round(BASE_CENTS * multiplier),
        distance: round(distance * multiplier),
        time: round(time * multiplier),
        multiplier,
        total,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Payout {
    pub fare: f64,
    pub service: f64,
    pub insurance: f64,
    pub tip: f64,
    pub driver: f64,
}

/// `payoutBreakdown`.
pub fn payout(fare: f64, tip: f64) -> Payout {
    let fare = round(fare).max(0.0);
    let tip = round(tip).max(0.0);
    let service = round(fare * 0.2);
    let insurance = (fare - service).max(0.0).min(round(fare * 0.06).max(100.0));
    Payout { fare, service, insurance, tip, driver: (fare - service - insurance).max(0.0) + tip }
}

/// `suggestedTipCents`.
pub fn tip_of(fare: f64, percent: f64) -> f64 {
    round(fare * percent)
}

/// `formatDuration`.
pub fn duration(seconds: Option<f64>) -> String {
    let Some(seconds) = seconds else { return "—".into() };
    let mins = round(seconds / 60.0) as i64;
    if mins < 60 {
        return format!("{mins} min");
    }
    let (h, m) = (mins / 60, mins % 60);
    if m != 0 { format!("{h} h {m} min") } else { format!("{h} h") }
}

/// `withinRideReportWindow`: 30 days from the end, and always while the trip has none.
pub fn reportable_at(ended_ms: Option<i64>, now_ms: f64) -> bool {
    ended_ms.is_none_or(|ended| now_ms - ended as f64 <= 30.0 * 86_400_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected numbers are what `lib/rideshare/geo.ts` answers.
    #[test]
    fn fares_as_the_react_page_shows_them() {
        let f = fare(Some(8000.0), Some(1080.0), "RMH_X");
        assert_eq!((f.base, f.distance, f.time, f.total), (250.0, 960.0, 396.0, 1606.0));
        let f = fare(Some(3000.0), Some(480.0), "RMH_BLACK");
        assert_eq!((f.base, f.distance, f.time, f.total), (600.0, 864.0, 422.0, 1886.0));
        assert_eq!(fare(Some(100.0), Some(30.0), "RMH_BIKE").total, 400.0);
    }

    #[test]
    fn payouts_as_the_react_page_shows_them() {
        let p = payout(1606.0, 200.0);
        assert_eq!((p.service, p.insurance, p.driver), (321.0, 100.0, 1385.0));
        let p = payout(5000.0, 0.0);
        assert_eq!((p.service, p.insurance, p.driver), (1000.0, 300.0, 3700.0));
        assert_eq!(duration(Some(5400.0)), "1 h 30 min");
    }
}
