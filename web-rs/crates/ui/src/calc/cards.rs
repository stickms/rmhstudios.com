//! Trading cards as the browser and the server draw them: a card's name (`cardName` in `lib/cards/cards.ts`), its art
//! (`CardArt.tsx`), the price chart (`PriceChart.tsx`) and the market's fee and price bounds (`market-rules.ts`).

use std::fmt::Write as _;

use super::html::esc;

pub const SET_SIZE: i64 = 6;
pub const PRICE_MIN: i64 = 10;
pub const PRICE_MAX: i64 = 5000;

const NAMES: [&str; 8] = [
    "The Opening",
    "The Rival",
    "The Relic",
    "The Pursuit",
    "The Breakthrough",
    "The Hazard",
    "The Ally",
    "The Finale",
];

/// FNV-1a over UTF-16 units, as `charCodeAt` reads a string.
fn hash(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |h, unit| (h ^ u32::from(unit)).wrapping_mul(0x0100_0193))
}

/// A card's name: a per-title selection from the pool, unique within the set.
pub fn card_name(game: &str, index: i64) -> &'static str {
    let mut order: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
    let seed = ["names|", game, ":"].concat();
    for i in (1..order.len()).rev() {
        let j = hash(&[seed.as_str(), &i.to_string()].concat()) as usize % (i + 1);
        order.swap(i, j);
    }
    let at = index.rem_euclid(SET_SIZE) as usize;
    order.get(at).and_then(|&n| NAMES.get(n)).copied().unwrap_or(NAMES[0])
}

/// What the seller keeps after the burned tenth.
pub fn proceeds(price: i64) -> i64 {
    price - price / 10
}

/// The price typed, when the market would take it (`Number.isInteger` and the bounds).
pub fn price(typed: &str) -> Option<i64> {
    let n: f64 = typed.trim().parse().ok()?;
    (n.fract() == 0.0 && n >= PRICE_MIN as f64 && n <= PRICE_MAX as f64).then_some(n as i64)
}

const SHAPES: [&str; 5] = [
    r#"<circle cx="100" cy="120" r="46""#,
    r#"<polygon points="100,70 148,160 52,160""#,
    r#"<polygon points="100,66 152,120 100,174 48,120""#,
    r#"<polygon points="100,68 144,94 144,146 100,172 56,146 56,94""#,
    r#"<polygon points="100,66 112,104 152,104 120,128 132,166 100,142 68,166 80,128 48,104 88,104""#,
];

/// A card's art, drawn from the title's hue. `uid` keeps its gradients apart from another card's in the same document.
pub fn art(game: &str, title: &str, hue: i64, index: i64, foil: bool, uid: &str) -> String {
    let name = card_name(game, index);
    let fill = format!("hsl({hue} 70% 62%)");
    let stroke = format!("hsl({} 80% 82%)", (hue + 40).rem_euclid(360));
    let short =
        if title.chars().count() > 24 { title.chars().take(23).chain(['…']).collect() } else { title.to_owned() };
    let label = format!("{name}, {title}{}", if foil { " (foil)" } else { "" });
    let id = esc(uid);
    let mut out = format!(
        r##"<svg viewBox="0 0 200 280" role="img" aria-label="{}" class="cx-art"{}><defs><linearGradient id="{id}b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="hsl({hue} 45% 26%)"/><stop offset="1" stop-color="hsl({hue} 38% 16%)"/></linearGradient>"##,
        esc(&label),
        if foil { r#" data-foil="true""# } else { "" },
    );
    if foil {
        let _ = write!(
            out,
            r##"<linearGradient id="{id}f" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff5f6d"/><stop offset="0.25" stop-color="#ffc371"/><stop offset="0.5" stop-color="#7be495"/><stop offset="0.75" stop-color="#5fc8ff"/><stop offset="1" stop-color="#b388ff"/></linearGradient>"##
        );
    }
    let edge = if foil { format!("url(#{id}f)") } else { stroke.clone() };
    let _ = write!(
        out,
        r#"</defs><rect x="2" y="2" width="196" height="276" rx="6" fill="url(#{id}b)"/><rect x="2" y="2" width="196" height="276" rx="6" fill="none" stroke="{edge}" stroke-width="{}"/>"#,
        if foil { 5 } else { 2 },
    );
    match SHAPES.get(index.rem_euclid(6) as usize) {
        Some(shape) => {
            let _ = write!(out, r#"{shape} fill="{fill}" stroke="{stroke}" stroke-width="3"/>"#);
        }
        None => {
            let _ = write!(
                out,
                r#"<circle cx="100" cy="120" r="48" fill="none" stroke="{fill}" stroke-width="12"/><circle cx="100" cy="120" r="22" fill="{stroke}"/>"#
            );
        }
    }
    let _ = write!(
        out,
        r##"<text x="100" y="222" text-anchor="middle" font-size="17" font-weight="600" fill="#fff">{name}</text><text x="100" y="246" text-anchor="middle" font-size="12" fill="{stroke}">{}</text></svg>"##,
        esc(&short),
    );
    out
}

/// One day of sales.
#[derive(serde::Deserialize)]
pub struct Day {
    pub day: String,
    pub avg: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub volume: f64,
}

/// The lowest and highest sale of the period, when anything sold.
pub fn range(history: &[Day]) -> Option<(f64, f64)> {
    let lo = history.iter().filter(|d| d.avg.is_some()).filter_map(|d| d.min).reduce(f64::min)?;
    let hi = history.iter().filter(|d| d.avg.is_some()).filter_map(|d| d.max).reduce(f64::max)?;
    Some((lo, hi))
}

/// The average price per day as a line over the day's volume as bars. A day with no sales leaves a gap.
pub fn chart(history: &[Day], label: &str, lo: f64, hi: f64) -> String {
    const W: f64 = 960.0;
    const H: f64 = 240.0;
    const L: f64 = 52.0;
    const R: f64 = 12.0;
    const T: f64 = 14.0;
    const B: f64 = 28.0;
    let span = if hi > lo { hi - lo } else { 1.0 };
    let most = history.iter().map(|d| d.volume).fold(1.0, f64::max);
    let x = |i: usize| L + (i as f64 / history.len().saturating_sub(1).max(1) as f64) * (W - L - R);
    let y = |v: f64| T + (1.0 - (v - lo) / span) * (H - T - B);
    let mut bars = String::new();
    let mut dots = String::new();
    let mut path = String::new();
    let mut pen = false;
    for (i, d) in history.iter().enumerate() {
        if d.volume > 0.0 {
            let tall = d.volume / most * 48.0;
            let _ = write!(
                bars,
                r#"<rect class="cx-vol" x="{:.1}" width="10" y="{:.1}" height="{tall:.1}"/>"#,
                x(i) - 5.0,
                H - B - tall
            );
        }
        match d.avg {
            Some(avg) => {
                let _ = write!(path, "{}{:.1} {:.1} ", if pen { 'L' } else { 'M' }, x(i), y(avg));
                let _ = write!(dots, r#"<circle class="cx-dot" cx="{:.1}" cy="{:.1}" r="4"/>"#, x(i), y(avg));
                pen = true;
            }
            None => pen = false,
        }
    }
    let day = |d: Option<&Day>| esc(d.and_then(|d| d.day.get(5..)).unwrap_or_default());
    format!(
        r#"<svg viewBox="0 0 {W} {H}" class="cx-chart" role="img" aria-label="{}">{bars}<path class="cx-line" d="{path}"/>{dots}<text x="{a}" y="{:.1}" text-anchor="end">{hi}</text><text x="{a}" y="{:.1}" text-anchor="end">{lo}</text><text x="{L}" y="{b}">{}</text><text x="{c}" y="{b}" text-anchor="end">{}</text></svg>"#,
        esc(label),
        y(hi) + 4.0,
        y(lo) + 4.0,
        day(history.first()),
        day(history.last()),
        a = L - 8.0,
        b = H - 6.0,
        c = W - R,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names `cardName` of `lib/cards/cards.ts` gives.
    #[test]
    fn a_card_has_the_name_react_gives_it() {
        let set = |game| (0..6).map(|i| card_name(game, i)).collect::<Vec<_>>().join(",");
        assert_eq!(set("snake"), "The Ally,The Pursuit,The Rival,The Hazard,The Finale,The Breakthrough");
        assert_eq!(set("slice-it"), "The Rival,The Hazard,The Finale,The Relic,The Breakthrough,The Opening");
        assert_eq!(set("2048"), "The Breakthrough,The Pursuit,The Hazard,The Finale,The Rival,The Ally");
        assert_eq!(set("void-breaker"), "The Ally,The Relic,The Pursuit,The Finale,The Breakthrough,The Rival");
    }

    #[test]
    fn a_price_is_a_whole_number_in_bounds_and_a_tenth_is_burned() {
        assert_eq!(price("10"), Some(10));
        assert_eq!(price("1e2"), Some(100));
        assert_eq!(price("9"), None);
        assert_eq!(price("5001"), None);
        assert_eq!(price("10.5"), None);
        assert_eq!(price(""), None);
        assert_eq!(proceeds(19), 18);
        assert_eq!(proceeds(5000), 4500);
    }
}
