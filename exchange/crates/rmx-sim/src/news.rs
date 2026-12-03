//! News headlines. Every jump emits exactly one item; the headline says which way, never how much.

use rand::Rng;

use crate::instruments::Sector;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsItem {
    /// Unix milliseconds.
    pub ts: i64,
    /// Affected symbols.
    pub symbols: Vec<&'static str>,
    pub headline: String,
    /// Good or bad news, as the headline says (public: anyone reading it knows; never how much).
    pub up: bool,
}

fn pick<'a>(rng: &mut impl Rng, list: &[&'a str]) -> &'a str {
    list[rng.random_range(0..list.len())]
}

/// Headline for a single name. `{n}` is replaced by the parody company name.
pub(crate) fn company_headline(rng: &mut impl Rng, sector: Sector, name: &str, up: bool) -> String {
    let list: &[&str] = match (sector, up) {
        (Sector::Tech, true) => &[
            "{n} unveils a product nobody asked for; preorders sell out",
            "{n} beats earnings on cloud growth",
            "{n} announces record buyback",
            "Analysts upgrade {n} citing AI everything",
        ],
        (Sector::Tech, false) => &[
            "{n} recalls flagship device after it starts humming",
            "{n} misses on revenue, blames the moon",
            "Regulators open antitrust probe into {n}",
            "{n} outage takes down half the internet",
        ],
        (Sector::Banks, true) => &[
            "{n} posts blowout trading quarter",
            "{n} passes stress test with room to spare",
            "{n} raises dividend",
        ],
        (Sector::Banks, false) => &[
            "{n} discloses surprise loan losses",
            "{n} fined over fee practices",
            "{n} trading desk loses big on a bad bet",
        ],
        (Sector::Pharma, true) => &[
            "{n} drug trial meets primary endpoint",
            "Regulator approves {n} blockbuster pill",
            "{n} vaccine shows strong efficacy",
        ],
        (Sector::Pharma, false) => &[
            "{n} drug trial fails",
            "Regulator rejects {n} application",
            "{n} pulls product over side effects",
        ],
        (Sector::Energy, true) => &[
            "{n} strikes a giant new field",
            "{n} refinery margins surge",
            "{n} beats on production",
        ],
        (Sector::Energy, false) => &[
            "{n} rig shut after spill",
            "{n} writes down reserves",
            "{n} hit by refinery fire",
        ],
        (Sector::Consumer, true) => &[
            "{n} raises guidance on strong same-store sales",
            "{n} new flavour goes viral",
            "{n} expands into a new continent",
        ],
        (Sector::Consumer, false) => &[
            "{n} warns of slowing demand",
            "{n} faces boycott over new recipe",
            "{n} recalls products after supplier mix-up",
        ],
        (Sector::Auto, true) => &[
            "{n} deliveries smash estimates",
            "{n} CEO teases self-driving everything",
            "{n} wins huge fleet order",
        ],
        (Sector::Auto, false) => &[
            "{n} recalls cars over door handles",
            "{n} deliveries disappoint",
            "{n} CEO posts something at 3 a.m.",
        ],
        (Sector::Media, true) => &[
            "{n} subscriber growth crushes forecasts",
            "{n} hit series breaks viewing records",
            "{n} raises prices and nobody leaves",
        ],
        (Sector::Media, false) => &[
            "{n} loses subscribers for the first time",
            "{n} cancels its biggest show",
            "{n} password crackdown backfires",
        ],
        (Sector::Crypto, true) => &[
            "{n} listed on a major wallet",
            "Whale accumulates {n}",
            "{n} upgrade ships without a hitch",
            "{n} trends on RMH social",
        ],
        (Sector::Crypto, false) => &[
            "{n} bridge exploit rumoured",
            "Whale dumps {n}",
            "{n} devs argue in public",
            "{n} network halts for an hour",
        ],
    };
    pick(rng, list).replace("{n}", name)
}

/// Headline for a sector-wide jump. For `Sector::Crypto` this is the crypto factor.
pub(crate) fn sector_headline(rng: &mut impl Rng, sector: Sector, up: bool) -> String {
    let label = match sector {
        Sector::Tech => "Tech",
        Sector::Banks => "Bank",
        Sector::Pharma => "Pharma",
        Sector::Energy => "Energy",
        Sector::Consumer => "Consumer",
        Sector::Auto => "Auto",
        Sector::Media => "Media",
        Sector::Crypto => "Crypto",
    };
    let list: &[&str] = if up {
        &[
            "{s} stocks rally on sector tailwinds",
            "{s} names jump after upbeat industry data",
            "Investors pile into {s}",
        ]
    } else {
        &[
            "{s} stocks slide on new regulation fears",
            "{s} names drop after weak industry data",
            "Investors flee {s}",
        ]
    };
    let h = pick(rng, list).replace("{s}", label);
    if sector == Sector::Crypto {
        h.replace("Crypto stocks", "Crypto coins")
            .replace("Crypto names", "Crypto coins")
    } else {
        h
    }
}

/// Headline for a market-wide jump.
pub(crate) fn market_headline(rng: &mut impl Rng, up: bool) -> String {
    let list: &[&str] = if up {
        &[
            "Central bank surprises with a rate cut",
            "Jobs report beats; stocks rally broadly",
            "Inflation cools more than expected",
        ]
    } else {
        &[
            "Central bank surprises with a rate hike",
            "Recession fears hit stocks across the board",
            "Inflation runs hot; markets sell off",
        ]
    };
    pick(rng, list).to_string()
}
