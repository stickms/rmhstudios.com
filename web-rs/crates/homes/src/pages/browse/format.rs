//! `lib/homes/format.ts`, `lot.ts`, `plat.ts` (the ruler) and `stair.ts`, and the listing the API answers with.

use serde::Deserialize;
use site_ui::dates::{Day, Moment};

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Listing {
    pub id: String,
    pub status: String,
    pub listing_type: String,
    pub property_type: String,
    pub title: String,
    pub description: String,
    pub price: f64,
    pub beds: f64,
    pub baths: f64,
    pub sqft: Option<f64>,
    pub address: Option<String>,
    pub city: String,
    pub state: String,
    pub postal_code: Option<String>,
    pub lat: f64,
    pub lng: f64,
    pub amenities: Vec<String>,
    pub pets_allowed: bool,
    pub available_from: Option<String>,
    pub images: Vec<String>,
    pub ai_images: Vec<String>,
    pub image_alts: Vec<String>,
    pub views_count: u64,
    pub created_at: String,
    pub author: Option<Author>,
    pub favorited: bool,
    pub is_owner: bool,
    pub removed_by_moderator: bool,
    pub reduced_by_cents: Option<f64>,
    pub price_alerts: Option<bool>,
    pub note: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Author {
    pub id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub image: Option<String>,
}

impl Listing {
    pub fn alt(&self, index: usize) -> Option<&str> {
        self.image_alts.get(index).map(|alt| alt.trim()).filter(|alt| !alt.is_empty())
    }

    pub fn location(&self) -> String {
        [self.city.as_str(), self.state.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    }

    /// The beds, baths and size that are there.
    pub fn facts(&self) -> Vec<String> {
        [beds(self.beds), baths(self.baths), sqft(self.sqft)].into_iter().filter(|s| !s.is_empty()).collect()
    }
}

pub const PROPERTY_TYPES: [&str; 6] = ["APARTMENT", "HOUSE", "CONDO", "TOWNHOUSE", "ROOM", "OTHER"];

pub fn type_label(kind: &str) -> &'static str {
    match kind {
        "APARTMENT" => "Apartment",
        "HOUSE" => "House",
        "CONDO" => "Condo",
        "TOWNHOUSE" => "Townhouse",
        "ROOM" => "Room",
        _ => "Property",
    }
}

/// The Sanborn code: a letter and a fill.
pub fn lot(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "APARTMENT" => ("A", "brick"),
        "HOUSE" => ("H", "frame"),
        "CONDO" => ("C", "stone"),
        "TOWNHOUSE" => ("T", "stone"),
        _ => ("R", "fire"),
    }
}

pub fn fill_hex(fill: &str) -> &'static str {
    match fill {
        "brick" => "#e9a79a",
        "frame" => "#ecd472",
        "stone" => "#a9c4d6",
        _ => "#c9c5bd",
    }
}

pub fn status_label(status: &str) -> &'static str {
    match status {
        "ACTIVE" => "Active",
        "RENTED" => "Rented",
        "SOLD" => "Sold",
        _ => "Removed",
    }
}

/// `1,234,567`
pub fn grouped(value: f64) -> String {
    let digits = (value.round().max(0.0) as u64).to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn price(price: f64, listing_type: &str) -> String {
    if price.is_nan() || price <= 0.0 {
        return "Contact for price".to_owned();
    }
    let rent = if listing_type == "RENT" { "/mo" } else { "" };
    format!("${}{rent}", grouped(price))
}

pub fn beds(beds: f64) -> String {
    match beds as i64 {
        0 => "Studio".to_owned(),
        1 => "1 bed".to_owned(),
        n => format!("{n} beds"),
    }
}

pub fn baths(baths: f64) -> String {
    let n = if baths.fract() == 0.0 { format!("{}", baths as i64) } else { format!("{baths:.1}") };
    let s = if baths == 1.0 { "" } else { "s" };
    format!("{n} bath{s}")
}

pub fn sqft(sqft: Option<f64>) -> String {
    sqft.filter(|v| *v > 0.0).map(|v| format!("{} sqft", grouped(v))).unwrap_or_default()
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// "3 days ago".
pub fn posted_at(iso: &str, now: i64) -> String {
    let Some(then) = Moment::read(iso) else { return String::new() };
    let mins = (now - then.ms()).max(0) / 60_000;
    let s = |n: i64| if n == 1 { "" } else { "s" };
    let (hours, days) = (mins / 60, mins / 1440);
    let months = days / 30;
    match () {
        () if mins < 1 => "just now".to_owned(),
        () if mins < 60 => format!("{mins} min ago"),
        () if hours < 24 => format!("{hours} hr{} ago", s(hours)),
        () if days < 30 => format!("{days} day{} ago", s(days)),
        () => format!("{months} mo{} ago", s(months)),
    }
}

/// "Available Aug 1", in English as React writes it.
pub fn available(iso: Option<&str>, now: i64) -> String {
    let Some(then) = iso.and_then(Moment::read) else { return String::new() };
    if then.ms() <= now {
        return "Available now".to_owned();
    }
    format!("Available {}", then.day(Day::Short))
}

/// "$1.9k", "$389k", "$1.2M".
pub fn compact_price(price: f64) -> String {
    if price.is_nan() || price <= 0.0 {
        return "—".to_owned();
    }
    let short = |v: f64, whole: bool| {
        let text = if whole { format!("{v:.0}") } else { format!("{v:.1}") };
        text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
    };
    if price >= 1_000_000.0 {
        format!("${}M", short(price / 1_000_000.0, price >= 10_000_000.0))
    } else if price >= 1000.0 {
        format!("${}k", short(price / 1000.0, price >= 100_000.0))
    } else {
        format!("${}", price.round())
    }
}

pub struct Ruler {
    pub min: f64,
    pub max: f64,
    pub bars: Vec<u32>,
    pub step: f64,
}

/// `buildRuler`: the distribution over 24 bars, from a round floor to a round ceiling.
pub fn ruler(prices: impl Iterator<Item = f64>) -> Ruler {
    const BARS: usize = 24;
    let real: Vec<f64> = prices.filter(|p| p.is_finite() && *p > 0.0).collect();
    let mut bars = vec![0; BARS];
    if real.is_empty() {
        return Ruler { min: 0.0, max: 0.0, bars, step: 1.0 };
    }
    let lo = real.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = real.iter().copied().fold(0.0, f64::max);
    let raw = (if hi - lo > 0.0 { hi - lo } else { hi }) / BARS as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().find(|c| c * mag >= raw).unwrap_or(10.0) * mag;
    let min = (lo / step).floor() * step;
    let max = (min + step * BARS as f64).max((hi / step).ceil() * step);
    let width = (max - min) / BARS as f64;
    for p in real {
        let i = (((p - min) / width).floor().max(0.0) as usize).min(BARS - 1);
        bars[i] += 1;
    }
    Ruler { min, max, bars, step: width.round().max(1.0) }
}

/// `buildStair` and `stairPath`: the price over time as a staircase. `changes` are (at, old, new).
pub fn stair_path(changes: &[(i64, f64, f64)], started: i64, now: i64, w: f64, h: f64) -> Option<String> {
    let mut sorted = changes.to_vec();
    sorted.sort_by_key(|c| c.0);
    let first = sorted.first()?;
    let mut steps = vec![(started.min(first.0), first.1)];
    steps.extend(sorted.iter().map(|c| (c.0, c.2)));
    let min = steps.iter().map(|s| s.1).fold(f64::INFINITY, f64::min);
    let max = steps.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
    let start = steps[0].0;
    let span = (now.max(steps[steps.len() - 1].0) - start).max(1) as f64;
    let pad = 6.0;
    let x = |at: i64| pad + (at - start) as f64 / span * (w - pad * 2.0);
    let y = |p: f64| if max == min { h / 2.0 } else { pad + (1.0 - (p - min) / (max - min)) * (h - pad * 2.0) };
    let mut d = String::new();
    for (i, (at, price)) in steps.iter().enumerate() {
        let (px, py) = (x(*at), y(*price));
        if i == 0 {
            d += &format!("M{px:.1} {py:.1}");
        } else {
            d += &format!("H{px:.1}V{py:.1}");
        }
    }
    d += &format!("H{:.1}", w - pad);
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_read_as_the_typescript_writes_them() {
        assert_eq!(price(1850.0, "RENT"), "$1,850/mo");
        assert_eq!(price(389_000.0, "SALE"), "$389,000");
        assert_eq!(price(0.0, "SALE"), "Contact for price");
        let compact = [1900.0, 389_000.0, 1_200_000.0, 2000.0, 950.0].map(compact_price);
        assert_eq!(compact, ["$1.9k", "$389k", "$1.2M", "$2k", "$950"]);
        assert_eq!((beds(0.0), baths(1.5), baths(1.0)), ("Studio".into(), "1.5 baths".into(), "1 bath".into()));
    }

    #[test]
    fn the_ruler_spans_round_figures() {
        let r = ruler([900.0, 1500.0, 3100.0].into_iter());
        assert_eq!((r.min, r.max, r.step), (900.0, 3300.0, 100.0));
        assert_eq!(r.bars.iter().sum::<u32>(), 3);
        assert_eq!(ruler(std::iter::empty()).bars.len(), 24);
    }

    #[test]
    fn a_stair_steps_from_the_first_price() {
        assert_eq!(stair_path(&[], 0, 10, 320.0, 80.0), None);
        let d = stair_path(&[(50, 1500.0, 1400.0)], 0, 100, 320.0, 80.0);
        assert_eq!(d.as_deref(), Some("M6.0 6.0H160.0V74.0H314.0"));
    }
}
