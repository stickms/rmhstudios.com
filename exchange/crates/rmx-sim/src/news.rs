//! News headlines. Every jump emits exactly one item; the headline says which way, never how much.
//! "Minor" items (analyst notes, guidance, launches, rumours, exec quotes, crypto drama, macro
//! blurbs) carry no move or a small one. Headlines come from templates with slots, filled from the
//! simulator's news stream, and never repeat within a UTC day.

use std::collections::HashSet;

use rand::{Rng, RngExt};

use crate::instruments::{Sector, INSTRUMENTS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsItem {
    /// Unix milliseconds.
    pub ts: i64,
    /// Affected symbols.
    pub symbols: Vec<&'static str>,
    pub headline: String,
    /// Good or bad news, as the headline says (public: anyone reading it knows; never how much).
    pub up: bool,
    /// A minor headline (analyst note, rumour, quote, macro blurb): no move or a small one, unlike a
    /// jump. As public as the headline's wording.
    pub minor: bool,
}

const DAY_MS: i64 = 86_400_000;

fn pick<'a>(rng: &mut impl Rng, list: &[&'a str]) -> &'a str {
    list[rng.random_range(0..list.len())]
}

const ANALYSTS: &[&str] = &[
    "Barclayz",
    "Jeffreys",
    "Bernstien",
    "UBSquared",
    "Piper Sandwich",
    "Wedbusy",
    "Evercore-ish",
    "Raymond Jamesbond",
    "Credit Swiss Cheese",
    "Deutsche Bonk",
    "Moody Analytics",
    "Oppenheimmer",
    "KeyBanc of Cards",
    "Needham & Haw",
    "Mizuhoho",
    "TD Cowboy",
];

const EXECS: &[&str] = &[
    "CEO",
    "CFO",
    "CTO",
    "COO",
    "chief vibes officer",
    "head of strategy",
    "board chair",
    "founder",
    "investor-relations chief",
];

const PLACES: &[&str] = &[
    "Europe",
    "Japan",
    "Brazil",
    "India",
    "Canada",
    "the Moon (pilot)",
    "Ohio",
    "Antarctica (limited)",
    "Southeast Asia",
    "every airport",
    "Texas",
    "Iceland",
];

const RATINGS_UP: &[&str] = &["buy", "overweight", "outperform", "strong buy", "conviction buy"];
const RATINGS_DOWN: &[&str] = &["sell", "underweight", "underperform", "hold", "neutral"];

/// Products by symbol (parody, in [`INSTRUMENTS`] order).
const PRODUCTS: [&[&str]; 23] = [
    &["iPear 17", "PearBook Air", "Pear Watch", "Pear Vision goggles", "AirPears"],
    &["Doors 12", "Orifice 365", "Xblocks console", "Bung search", "Copylot AI"],
    &["Gaggle Search", "PipeTube", "Gaggle Maps", "Pixelbit phone", "Bard-ish AI"],
    &["Prime Drone delivery", "Ekko speaker", "AMZ Cloud", "Kindling reader", "same-hour shipping"],
    &["G-Force 9090 GPU", "H300 AI chip", "Envy Shield", "DLSS 5", "datacenter racks"],
    &["Metaversal goggles", "Facebork app", "InstaGlam", "WhatsUpp", "Llamba AI model"],
    &["Marquee app", "consumer bank", "Sax Card", "prime brokerage desk"],
    &["Cargo Rewards card", "mortgage arm", "branch app", "wagon-wheel savings account"],
    &["E*Standby app", "wealth unit", "IPO desk", "bond desk"],
    &["Amerigo Rewards", "Erika chatbot", "credit-card unit", "small-business loans"],
    &["Pfizzle-Fizz vaccine", "Fizzlorin pill", "weight-loss shot", "cold remedy"],
    &["mRNA flu shot", "Moderno-X booster", "cancer vaccine", "RSV shot"],
    &["Band-Aide", "Johnston's baby shampoo", "Tylenoll", "knee implant"],
    &["Gulf platform", "MoBillion rewards", "carbon-capture plant", "shale wells"],
    &["deep-water rig", "Shellfish V-Power", "LNG tanker fleet", "EV chargers"],
    &["Koka-Kola Zero Zero", "Sprightly", "Fanta-sea", "vending machines"],
    &["Wallmart+", "drone drop-offs", "Great Value-ish range", "self-checkout lanes"],
    &["McRibbit", "Big McDougal", "McNuggies", "breakfast menu", "ice-cream machines"],
    &["Model Why", "Cybertrolley", "Semi-Truck", "Robotaxo", "Full Self-Snoozing"],
    &["ad tier", "Stranger Thingies", "live sports", "Squid Gamble season 3"],
    &["RMHCoin mainnet", "RMH wallet", "staking pool", "Lightning-ish layer"],
    &["RMEME DAO", "frog mascot", "meme vault", "burn mechanism"],
    &["cold-storage vaults", "RMHODL bridge", "diamond-hands rewards"],
];

/// Big company news by sector (a jump). `{n}` name, `{p}` product, `{x}` exec, `{a}` analyst,
/// `{w}` place, `{k}` a percentage.
fn company_list(sector: Sector, up: bool) -> &'static [&'static str] {
    match (sector, up) {
        (Sector::Tech, true) => &[
            "{n} unveils a product nobody asked for; preorders sell out",
            "{n} beats earnings on cloud growth",
            "{n} announces record buyback",
            "{n} {p} sales smash records",
            "{n} lands giant government cloud contract",
            "{n} raises full-year outlook as {p} demand surges",
            "{n} wins landmark patent case against rivals",
            "{n} margins jump {k}% on AI everything",
            "{n} to join a very exclusive index",
            "{n} blowout quarter: {p} sold out in {w}",
        ],
        (Sector::Tech, false) => &[
            "{n} recalls {p} after it starts humming",
            "{n} misses on revenue, blames the moon",
            "Regulators open antitrust probe into {n}",
            "{n} outage takes down half the internet",
            "{n} {p} delayed indefinitely",
            "{n} discloses data breach affecting 'most people'",
            "{n} guides below estimates as {p} demand cools",
            "{n} loses landmark patent case",
            "{n} {x} departs abruptly",
            "{n} hit by {k}% revenue drop in {w}",
        ],
        (Sector::Banks, true) => &[
            "{n} posts blowout trading quarter",
            "{n} passes stress test with room to spare",
            "{n} raises dividend",
            "{n} wins mandate for the year's biggest IPO",
            "{n} net interest income tops forecasts by {k}%",
            "{n} unveils {k} billion buyback",
            "{n} {p} adds millions of customers",
            "{n} settles legacy lawsuit for less than feared",
        ],
        (Sector::Banks, false) => &[
            "{n} discloses surprise loan losses",
            "{n} fined over fee practices",
            "{n} trading desk loses big on a bad bet",
            "{n} fails part of the stress test",
            "{n} cuts dividend to rebuild capital",
            "{n} hit by deposit outflows in {w}",
            "Regulators cap {n} balance-sheet growth",
            "{n} {x} under investigation",
        ],
        (Sector::Pharma, true) => &[
            "{n} drug trial meets primary endpoint",
            "Regulator approves {n} blockbuster pill",
            "{n} vaccine shows strong efficacy",
            "{n} {p} wins approval in {w}",
            "{n} late-stage data beat the bar by {k}%",
            "{n} agrees bolt-on buyout at a big premium",
            "{n} {p} sales double",
            "Court upholds {n} patent on {p}",
        ],
        (Sector::Pharma, false) => &[
            "{n} drug trial fails",
            "Regulator rejects {n} application",
            "{n} pulls product over side effects",
            "{n} {p} trial halted for safety review",
            "{n} loses patent protection on {p} early",
            "{n} faces lawsuit wave over {p}",
            "{n} cuts {p} forecast by {k}%",
            "{n} plant shut after inspection",
        ],
        (Sector::Energy, true) => &[
            "{n} strikes a giant new field",
            "{n} refinery margins surge",
            "{n} beats on production",
            "{n} {p} comes online early",
            "{n} wins drilling rights off {w}",
            "{n} lifts payout as cash flow jumps {k}%",
            "{n} merger talks with a rival confirmed",
        ],
        (Sector::Energy, false) => &[
            "{n} rig shut after spill",
            "{n} writes down reserves",
            "{n} hit by refinery fire",
            "{n} {p} shut by storm",
            "{n} production falls {k}% short",
            "{n} fined over emissions in {w}",
            "{n} scraps flagship project",
        ],
        (Sector::Consumer, true) => &[
            "{n} raises guidance on strong same-store sales",
            "{n} new flavour goes viral",
            "{n} expands into {w}",
            "{n} {p} is the summer's hit",
            "{n} margins widen as costs ease",
            "{n} same-store sales up {k}%",
            "{n} wins price war, keeps customers",
        ],
        (Sector::Consumer, false) => &[
            "{n} warns of slowing demand",
            "{n} faces boycott over new recipe",
            "{n} recalls products after supplier mix-up",
            "{n} {p} flops",
            "{n} same-store sales slide {k}%",
            "{n} pulls out of {w}",
            "{n} hit by price-gouging probe",
        ],
        (Sector::Auto, true) => &[
            "{n} deliveries smash estimates",
            "{n} CEO teases self-driving everything",
            "{n} wins huge fleet order",
            "{n} {p} production ramps faster than planned",
            "{n} opens new gigafactory in {w}",
            "{n} margins beat on {p} price rise",
        ],
        (Sector::Auto, false) => &[
            "{n} recalls cars over door handles",
            "{n} deliveries disappoint",
            "{n} CEO posts something at 3 a.m.",
            "{n} {p} recall widens",
            "{n} cuts prices again; margins squeezed",
            "{n} factory in {w} idled",
        ],
        (Sector::Media, true) => &[
            "{n} subscriber growth crushes forecasts",
            "{n} hit series breaks viewing records",
            "{n} raises prices and nobody leaves",
            "{n} {p} lands record audience",
            "{n} wins rights to a giant sports league",
            "{n} ad revenue jumps {k}%",
        ],
        (Sector::Media, false) => &[
            "{n} loses subscribers for the first time",
            "{n} cancels its biggest show",
            "{n} password crackdown backfires",
            "{n} {p} panned by critics and viewers",
            "{n} loses sports rights to a rival",
            "{n} churn spikes in {w}",
        ],
        (Sector::Crypto, true) => &[
            "{n} listed on a major wallet",
            "Whale accumulates {n}",
            "{n} upgrade ships without a hitch",
            "{n} trends on RMH social",
            "{n} {p} goes live",
            "Big fund adds {n} to its treasury",
            "{n} hash rate hits all-time high",
            "{n} ETF-ish product approved in {w}",
        ],
        (Sector::Crypto, false) => &[
            "{n} bridge exploit rumoured",
            "Whale dumps {n}",
            "{n} devs argue in public",
            "{n} network halts for an hour",
            "{n} {p} exploited; funds frozen",
            "Exchange delists {n} in {w}",
            "{n} founder wallet moves coins to an exchange",
            "{n} hit by regulator warning",
        ],
    }
}

/// Minor company items (analyst notes, guidance, launches, rumours, quotes) for stocks.
const STOCK_MINOR_UP: &[&str] = &[
    "{a} upgrades {n} to {r}",
    "{a} raises {n} price target {k}%",
    "{a} initiates {n} at {r}",
    "{a} adds {n} to its top-picks list",
    "{n} reaffirms full-year guidance",
    "{n} nudges guidance up",
    "{n} launches {p} in {w}",
    "{n} {p} gets glowing early reviews",
    "{n} {x}: 'demand has never been better'",
    "{n} {x} buys shares in the open market",
    "Rumour: {n} exploring sale of a non-core unit",
    "Rumour: {n} in talks for a partnership on {p}",
    "{n} to present at an investor day next week",
    "{n} hires a star {x} from a rival",
    "{n} {p} tops app-store charts",
    "Survey: {n} customers 'very happy' with {p}",
    "{n} wins a small contract in {w}",
    "{n} trims costs; {x} promises 'discipline'",
    "{n} shows off {p} at a trade show",
    "Short seller covers {n} position, sources say",
];

const STOCK_MINOR_DOWN: &[&str] = &[
    "{a} downgrades {n} to {r}",
    "{a} cuts {n} price target {k}%",
    "{a} initiates {n} at {r}",
    "{a} drops {n} from its top-picks list",
    "{n} guidance 'more cautious' than hoped",
    "{n} nudges guidance down",
    "{n} delays {p} launch in {w}",
    "{n} {p} gets lukewarm early reviews",
    "{n} {x}: 'the quarter has been challenging'",
    "{n} {x} sells shares under a trading plan",
    "Rumour: {n} faces a supplier dispute",
    "Rumour: regulators ask {n} questions about {p}",
    "{n} cancels investor-day appearance",
    "{n} {x} leaves for a rival",
    "{n} {p} slips in app-store charts",
    "Survey: {n} customers 'mildly annoyed' with {p}",
    "{n} loses a small contract in {w}",
    "{n} hit by minor outage of {p}",
    "Short seller publishes a report on {n}",
    "{n} union threatens a short strike in {w}",
];

/// Minor items for coins: community drama, influencers, dev calls, governance.
const COIN_MINOR_UP: &[&str] = &[
    "{n} community votes to fund {p} work",
    "Influencer calls {n} 'the next big thing'",
    "{n} devs merge long-awaited fix",
    "{n} wallet count hits a new high",
    "{n} Discord celebrates a milestone",
    "{n} {p} testnet goes smoothly",
    "Rumour: payment app to accept {n}",
    "{n} trending on RMH social again",
    "{n} holders organise a meme campaign",
    "{n} foundation grants {k} million to builders",
    "{n} conference sells out in {w}",
    "Analyst at {a} says {n} 'has legs'",
];

const COIN_MINOR_DOWN: &[&str] = &[
    "{n} devs feud over the roadmap",
    "Influencer says they sold all their {n}",
    "{n} governance vote goes sideways",
    "{n} Discord melts down over the logo",
    "{n} {p} testnet hits a snag",
    "Rumour: payment app drops {n} support",
    "{n} validator goes offline briefly",
    "{n} holders split over a fork proposal",
    "{n} foundation treasury moves {k} million",
    "Scam tokens impersonate {n}",
    "{n} meetup in {w} cancelled",
    "Analyst at {a} calls {n} 'pure vibes'",
];

/// Market-wide macro blurbs (no move).
const MACRO_UP: &[&str] = &[
    "Central bank official says rates are 'about right'",
    "Consumer confidence edges higher",
    "Factory orders tick up",
    "Weekly jobless claims fall",
    "Retail sales data due tomorrow; strategists upbeat",
    "Oil inventories draw down less than feared",
    "Bond yields ease slightly",
    "Housing starts beat a low bar",
    "Strategist at {a} raises year-end index target",
    "Small-business optimism survey improves",
    "Shipping rates cool, easing supply worries",
    "Trade talks described as 'constructive'",
];

const MACRO_DOWN: &[&str] = &[
    "Central bank official warns on sticky inflation",
    "Consumer confidence slips",
    "Factory orders soften",
    "Weekly jobless claims rise",
    "Retail sales data due tomorrow; strategists wary",
    "Oil inventories build more than expected",
    "Bond yields creep higher",
    "Housing starts disappoint",
    "Strategist at {a} trims year-end index target",
    "Small-business optimism survey dips",
    "Shipping rates climb on port delays",
    "Trade talks stall, officials say",
];

const SECTOR_UP: &[&str] = &[
    "{s} stocks rally on sector tailwinds",
    "{s} names jump after upbeat industry data",
    "Investors pile into {s}",
    "{s} shares climb as {a} turns bullish on the group",
    "Policy shift seen helping {s}",
    "{s} sector gets a boost from strong peer results",
];

const SECTOR_DOWN: &[&str] = &[
    "{s} stocks slide on new regulation fears",
    "{s} names drop after weak industry data",
    "Investors flee {s}",
    "{s} shares fall as {a} turns bearish on the group",
    "Policy shift seen hurting {s}",
    "{s} sector dragged by a peer's warning",
];

const MARKET_UP: &[&str] = &[
    "Central bank surprises with a rate cut",
    "Jobs report beats; stocks rally broadly",
    "Inflation cools more than expected",
    "Trade deal signed; markets cheer",
    "GDP growth tops forecasts",
    "Stimulus package passes",
];

const MARKET_DOWN: &[&str] = &[
    "Central bank surprises with a rate hike",
    "Recession fears hit stocks across the board",
    "Inflation runs hot; markets sell off",
    "Trade war escalates",
    "GDP shrinks unexpectedly",
    "Credit scare rattles markets",
];

/// Picks a template from `list` and fills its slots, naming instrument `i` if given.
fn fill(rng: &mut impl Rng, list: &[&str], i: Option<usize>, up: bool) -> String {
    let mut h = pick(rng, list).to_string();
    if let Some(i) = i {
        h = h.replace("{n}", INSTRUMENTS[i].name);
        if h.contains("{p}") {
            h = h.replace("{p}", pick(rng, PRODUCTS[i]));
        }
    }
    for (slot, list) in [
        ("{a}", ANALYSTS),
        ("{x}", EXECS),
        ("{w}", PLACES),
        ("{r}", if up { RATINGS_UP } else { RATINGS_DOWN }),
    ] {
        if h.contains(slot) {
            h = h.replace(slot, pick(rng, list));
        }
    }
    if h.contains("{k}") {
        h = h.replace("{k}", &rng.random_range(3..=40).to_string());
    }
    h
}

fn sector_label(sector: Sector) -> &'static str {
    match sector {
        Sector::Tech => "Tech",
        Sector::Banks => "Bank",
        Sector::Pharma => "Pharma",
        Sector::Energy => "Energy",
        Sector::Consumer => "Consumer",
        Sector::Auto => "Auto",
        Sector::Media => "Media",
        Sector::Crypto => "Crypto",
    }
}

/// Headline writer: remembers the day's headlines so none repeats within a UTC day.
pub(crate) struct Headlines {
    day: i64,
    seen: HashSet<String>,
}

impl Headlines {
    pub(crate) fn new() -> Self {
        Headlines {
            day: i64::MIN,
            seen: HashSet::new(),
        }
    }

    /// A headline from `gen` not used yet today.
    fn unique<R: Rng>(
        &mut self,
        ts: i64,
        rng: &mut R,
        mut gen: impl FnMut(&mut R) -> String,
    ) -> String {
        let day = ts.div_euclid(DAY_MS);
        if day != self.day {
            self.day = day;
            self.seen.clear();
        }
        for _ in 0..40 {
            let h = gen(rng);
            if self.seen.insert(h.clone()) {
                return h;
            }
        }
        // Practically unreachable (templates x slots give hundreds per name and tone); number it.
        let base = gen(rng);
        (2..)
            .map(|k| format!("{base} ({k})"))
            .find(|h| self.seen.insert(h.clone()))
            .expect("unbounded")
    }

    /// Headline for a single name's jump.
    pub(crate) fn company(&mut self, ts: i64, rng: &mut impl Rng, i: usize, up: bool) -> String {
        let list = company_list(INSTRUMENTS[i].sector, up);
        self.unique(ts, rng, |r| fill(r, list, Some(i), up))
    }

    /// Minor headline for a single name.
    pub(crate) fn minor(&mut self, ts: i64, rng: &mut impl Rng, i: usize, up: bool) -> String {
        let list = match (INSTRUMENTS[i].sector == Sector::Crypto, up) {
            (true, true) => COIN_MINOR_UP,
            (true, false) => COIN_MINOR_DOWN,
            (false, true) => STOCK_MINOR_UP,
            (false, false) => STOCK_MINOR_DOWN,
        };
        self.unique(ts, rng, |r| fill(r, list, Some(i), up))
    }

    /// Headline for a sector-wide jump. For `Sector::Crypto` this is the crypto factor.
    pub(crate) fn sector(&mut self, ts: i64, rng: &mut impl Rng, sector: Sector, up: bool) -> String {
        let list = if up { SECTOR_UP } else { SECTOR_DOWN };
        let label = sector_label(sector);
        self.unique(ts, rng, |r| {
            let h = fill(r, list, None, up).replace("{s}", label);
            if sector == Sector::Crypto {
                h.replace("Crypto stocks", "Crypto coins")
                    .replace("Crypto names", "Crypto coins")
                    .replace("Crypto shares", "Crypto coins")
            } else {
                h
            }
        })
    }

    /// Headline for a market-wide jump.
    pub(crate) fn market(&mut self, ts: i64, rng: &mut impl Rng, up: bool) -> String {
        let list = if up { MARKET_UP } else { MARKET_DOWN };
        self.unique(ts, rng, |r| pick(r, list).to_string())
    }

    /// Market-wide macro blurb (no move).
    pub(crate) fn macro_blurb(&mut self, ts: i64, rng: &mut impl Rng, up: bool) -> String {
        let list = if up { MACRO_UP } else { MACRO_DOWN };
        self.unique(ts, rng, |r| fill(r, list, None, up))
    }
}
