//! `/rebar-rutabaga/house` (`HousePage.tsx`, `house-notes.ts`): a crane rail ridden sideways and a scrapbook of the
//! decades. The server draws the whole list; `browser/house.rs` rides the rail, swings the loads and moves the wipe.

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Ribbon, Scribble, Splat, Star, Torn, Wobble, arrow_path, blob_path, bolt_path,
    jitter_polygon_css, js_round, polygon_css, ribbon_path, rng, scribble_path, splat_path, starburst_css,
    starburst_path, tape_css, torn_rect_path, wobble_line,
};

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    drawn(crate::shell::framed(address, page()))
}

// ── pictures and notes (`house-notes.ts`) ─────────────────────────────────

/// A picture of the page's collage: its file stem, its two widths and its height at the small width.
#[derive(Clone, Copy, PartialEq)]
struct Pic {
    id: &'static str,
    w: u32,
    h: u32,
    big: u32,
    /// Cut out by the recipe (alpha): it floats free without a mask.
    cut: bool,
}

const fn p(id: &'static str, w: u32, h: u32, big: u32, cut: bool) -> Pic {
    Pic { id, w, h, big, cut }
}

const DIR: &str = "/rebar-rutabaga/collage/house";

const SATURN: Pic = p("saturn", 180, 300, 360, false);
const POSEIDON: Pic = p("poseidon", 200, 250, 400, false);
const WPA: Pic = p("wpa", 180, 240, 360, false);
const BESSEMER: Pic = p("bessemer", 210, 263, 420, false);
const CIRCUS: Pic = p("circus", 240, 180, 480, false);
const FISH_MARKET: Pic = p("fish-market", 210, 158, 420, false);
const MARINER: Pic = p("mariner", 180, 180, 360, true);
const TIMETABLE: Pic = p("timetable", 210, 262, 420, false);
const FOUNDRY_CRANE: Pic = p("foundry-crane", 210, 210, 420, false);
const ZARYA: Pic = p("zarya", 220, 165, 440, false);
const NEWSSTAND: Pic = p("newsstand", 200, 200, 400, false);
const CASTING_FLOOR: Pic = p("casting-floor", 190, 253, 380, false);
const M87: Pic = p("m87", 180, 180, 360, false);
const INGOT_MOLD: Pic = p("ingot-mold", 180, 180, 360, false);
const MEMENTO: Pic = p("memento", 170, 227, 340, false);
const INGENUITY: Pic = p("ingenuity", 220, 165, 440, false);
const TRADE_CARD: Pic = p("trade-card", 150, 200, 300, false);
const PARROT: Pic = p("parrot", 150, 225, 300, true);
const KREMLIN_CLOCK: Pic = p("kremlin-clock", 150, 225, 300, true);
const SEASHELL: Pic = p("seashell", 180, 135, 360, false);
const MOON: Pic = p("moon", 200, 200, 400, true);
const BG_SQUARE: Pic = p("bg-square", 640, 400, 1280, false);
const BG_SHIPYARD: Pic = p("bg-shipyard", 640, 400, 1280, false);
const BG_SKATING: Pic = p("bg-skating", 640, 400, 1280, false);
const BG_ISS: Pic = p("bg-iss", 640, 400, 1280, false);
const BG_CRAB: Pic = p("bg-crab", 640, 400, 1280, false);
const BG_JEZERO: Pic = p("bg-jezero", 640, 400, 1280, false);
const BG_FIREWORKS: Pic = p("bg-fireworks", 640, 400, 1280, false);
const BG_LUNAR: Pic = p("bg-lunar", 640, 400, 1280, false);
const BG_CIRCUITS: Pic = p("bg-circuits", 640, 400, 1280, false);
const BG_LYON: Pic = p("bg-lyon", 640, 400, 1280, false);
const BG_MARKET: Pic = p("bg-market", 640, 400, 1280, false);
const BG_RAILYARD: Pic = p("bg-railyard", 640, 400, 1280, false);
const BG_CHARING: Pic = p("bg-charing", 640, 400, 1280, false);
const BG_SAMPLEBOOK: Pic = p("bg-samplebook", 640, 400, 1280, false);
const BG_MOONNIGHT: Pic = p("bg-moonnight", 640, 400, 1280, false);
const SCARAB: Pic = p("scarab", 180, 180, 360, true);
const DOOR_KEY: Pic = p("door-key", 100, 300, 200, true);
const ROCKER: Pic = p("rocker", 180, 180, 360, true);
const DRAGONFLY_LAMP: Pic = p("dragonfly-lamp", 180, 240, 360, true);
const ANCHOR_PLATE: Pic = p("anchor-plate", 180, 225, 360, true);
const WALL_CLOCK: Pic = p("wall-clock", 150, 200, 300, true);
const CHAIR_1902: Pic = p("chair-1902", 150, 200, 300, true);
const STAMP: Pic = p("stamp", 150, 200, 300, true);
const STAG_BEETLE: Pic = p("stag-beetle", 150, 150, 300, true);
const GREEN_BEETLE: Pic = p("green-beetle", 180, 135, 360, true);
const BLACK_BASS: Pic = p("black-bass", 210, 140, 420, false);
const ACE: Pic = p("ace", 150, 200, 300, false);
const WASP_TURNIP: Pic = p("wasp-turnip", 210, 158, 420, false);
const SAILOR: Pic = p("sailor", 150, 225, 300, false);
const TRADE_CARD2: Pic = p("trade-card-2", 150, 200, 300, false);
const PLAYING_CARDS: Pic = p("playing-cards", 240, 135, 480, false);
const SATURN5: Pic = p("saturn5", 150, 225, 300, false);
const SPACEWALK: Pic = p("spacewalk", 180, 180, 360, false);
const BEAN: Pic = p("bean", 180, 180, 360, false);
const SKYLAB: Pic = p("skylab", 150, 225, 300, false);
const CIRCUS_POSTER: Pic = p("circus-poster", 210, 158, 420, false);
const GOTA_CANAL: Pic = p("gota-canal", 180, 180, 360, false);
const CUP_MATCH: Pic = p("cup-match", 180, 240, 360, false);
const YEAR_FAIR: Pic = p("year-fair", 210, 157, 420, false);
const BRIDE_COVER: Pic = p("bride-cover", 150, 200, 300, false);
const SKATING_SEASON: Pic = p("skating-season", 210, 157, 420, false);

/// One dated load's scrapbook: the year's two neighbours, its stub, its decade and its pictures (the first is the one
/// the caption names).
struct YearNotes {
    decade: &'static str,
    decade_name: &'static str,
    gbg: &'static str,
    world: &'static str,
    stub: &'static str,
    pics: &'static [(Pic, Cap)],
}

/// The captioned pictures.
#[derive(Clone, Copy)]
enum Cap {
    Saturn,
    Bessemer,
    Circus,
    FishMarket,
    Mariner,
    Timetable,
    FoundryCrane,
    Zarya,
    Newsstand,
    CastingFloor,
    M87,
    IngotMold,
    Memento,
    Ingenuity,
    TradeCard,
    Parrot,
    KremlinClock,
    Seashell,
    Moon,
}

/// What the collections call each picture: the scrapbook captions.
fn caption(t: T, cap: Cap) -> &'static str {
    match cap {
        Cap::Saturn => t.s(
            "house.max.capSaturn",
            "A Saturn rocket on the pad, Saturn Apollo Program. NASA, Marshall Space Flight Center",
        ),
        Cap::Bessemer => t.s(
            "house.max.capBessemer",
            "A Bessemer converter blowing, Republic Steel, Youngstown, Ohio. Alfred T. Palmer, Library of Congress",
        ),
        Cap::Circus => t.s("house.max.capCircus", "Circus poster, Omaha, Nebraska. John Vachon, Library of Congress"),
        Cap::FishMarket => t.s(
            "house.max.capFish",
            "The fishing fleet and fish market, Gothenburg, Sweden. Stereograph, Library of Congress",
        ),
        Cap::Mariner => {
            t.s("house.max.capMariner", "Mars on approach, Nix Olympica showing through the dust. Mariner 9, NASA/JPL")
        }
        Cap::Timetable => t.s("house.max.capTimetable", "Consolidated railroad time-tables. Library of Congress"),
        Cap::FoundryCrane => t.s(
            "house.max.capCrane",
            "Looking into a foundry building, the foundry crane inside the large door. Jet Lowe, HAER",
        ),
        Cap::Zarya => {
            t.s("house.max.capZarya", "Zarya, the space station’s first module, seen on a spacewalk of STS-88. NASA")
        }
        Cap::Newsstand => {
            t.s("house.max.capNewsstand", "Newsstand, Chicago, Illinois. John Vachon, Library of Congress")
        }
        Cap::CastingFloor => {
            t.s("house.max.capCasting", "Interior, foundry casting floor, Ricks Foundry, Pennsylvania. Jet Lowe, HAER")
        }
        Cap::M87 => t.s(
            "house.max.capM87",
            "The jet of the galaxy Messier 87, whose black hole was the first one pictured. NASA/JPL-Caltech",
        ),
        Cap::IngotMold => {
            t.s("house.max.capIngot", "An ingot mould at the Youngstown Steel Heritage Museum. Carol M. Highsmith")
        }
        Cap::Memento => t.s(
            "house.max.capMemento",
            "Advertisement for Memento, Inventions Exhibition, South Kensington, 1885. The Met",
        ),
        Cap::Ingenuity => {
            t.s("house.max.capIngenuity", "NASA’s Ingenuity Mars Helicopter before launch. NASA/JPL-Caltech")
        }
        Cap::TradeCard => t.s("house.max.capTrade", "Trade card, British, 19th century. The Met"),
        Cap::Parrot => t.s("house.max.capParrot", "Parrot, carved by Wilhelm Schimmel, 1865–90. The Met"),
        Cap::KremlinClock => {
            t.s("house.max.capClock", "Kremlin Tower Clock, House of Fabergé. Cleveland Museum of Art")
        }
        Cap::Seashell => {
            t.s("house.max.capShell", "Seashell Salt, Gorham Manufacturing Company. Cleveland Museum of Art")
        }
        Cap::Moon => t.s("house.max.capMoon", "A nearly full Moon, photographed from Apollo 8. NASA"),
    }
}

/// The scrapbook of each dated load, in the order of the rail (1963, 1971, 1998, 2019, 2021, 2023, 2025).
fn year_notes(t: T) -> [YearNotes; 7] {
    let now = t.s("house.max.decNow", "Now. Electric");
    [
        YearNotes {
            decade: "d60",
            decade_name: t.s("house.max.dec60", "Sixties. Orange and avocado"),
            gbg: t.s("house.max.gbg1963", "Götaverken opens its Arendal yard on Hisingen, where ships are built in sections under a roof. Prime Minister Tage Erlander opens it."),
            world: t.s("house.max.world1963", "On 16 June Valentina Tereshkova rides Vostok 6 into orbit, the first woman in space. She stays up almost three days."),
            stub: t.s("house.max.stub1963", "Slab poured. Crane hung at 6.2 m. Safe load 10 t."),
            pics: &[(BESSEMER, Cap::Bessemer), (CIRCUS, Cap::Circus), (FISH_MARKET, Cap::FishMarket)],
        },
        YearNotes {
            decade: "d70",
            decade_name: t.s("house.max.dec70", "Seventies. Brown and mustard"),
            gbg: t.s("house.max.gbg1971", "Scandinavium opens for the city’s 350th birthday, an arena that was orange when it was new."),
            world: t.s("house.max.world1971", "On 14 November Mariner 9 goes into orbit round Mars, the first spacecraft to orbit another planet. A dust storm hides the ground for weeks."),
            stub: t.s("house.max.stub1971", "Two shifts. Sixty men. Up to forty tonnes a day."),
            pics: &[(MARINER, Cap::Mariner), (TIMETABLE, Cap::Timetable), (FOUNDRY_CRANE, Cap::FoundryCrane)],
        },
        YearNotes {
            decade: "d90",
            decade_name: t.s("house.max.dec90", "Nineties. Teal and purple"),
            gbg: t.s("house.max.gbg1998", "At the turn of 1998 into 1999 the city counts just over 459,500 people."),
            world: t.s("house.max.world1998", "On 20 November a Proton rocket lifts Zarya from Baikonur, the first module of the International Space Station."),
            stub: t.s("house.max.stub1998", "Last cage out on a Friday. Templates left on the wall, 212."),
            pics: &[(ZARYA, Cap::Zarya), (NEWSSTAND, Cap::Newsstand), (CASTING_FLOOR, Cap::CastingFloor)],
        },
        YearNotes {
            decade: "dnow",
            decade_name: now,
            gbg: t.s("house.max.gbg2019", "Göteborg tops the Global Destination Sustainability Index for the fourth year running."),
            world: t.s("house.max.world2019", "On 10 April the Event Horizon Telescope shows the first picture of a black hole, at the heart of the galaxy M87."),
            stub: t.s("house.max.stub2019", "Fourteen months of taking out. One carpet, laid in 2004."),
            pics: &[(M87, Cap::M87), (INGOT_MOLD, Cap::IngotMold), (MEMENTO, Cap::Memento)],
        },
        YearNotes {
            decade: "dnow",
            decade_name: now,
            gbg: t.s("house.max.gbg2021", "On 4 June the city turns 400, with the party put off to 2023. On 5 September the King opens the new Hisingsbron."),
            world: t.s("house.max.world2021", "On 19 April Ingenuity rises three metres above Jezero crater, the first powered flight on another planet."),
            stub: t.s("house.max.stub2021", "Nine courses. Twenty-two covers. One rutabaga in salt."),
            pics: &[(INGENUITY, Cap::Ingenuity), (TRADE_CARD, Cap::TradeCard), (PARROT, Cap::Parrot)],
        },
        YearNotes {
            decade: "dnow",
            decade_name: now,
            gbg: t.s("house.max.gbg2023", "The 400th birthday is held at last, a festival from 2 to 5 June. The 300th was put off by two years too."),
            world: t.s("house.max.world2023", "On 23 August India’s Chandrayaan-3 sets down near the Moon’s south pole, the first landing in that region."),
            stub: t.s("house.max.stub2023", "One star. Twenty-two chairs of steam-bent ash."),
            pics: &[(KREMLIN_CLOCK, Cap::KremlinClock), (SEASHELL, Cap::Seashell)],
        },
        YearNotes {
            decade: "dnow",
            decade_name: now,
            gbg: t.s("house.max.gbg2025", "Gothia Cup, the youth football tournament first played in 1975, marks fifty years with a record 1,920 teams."),
            world: t.s("house.max.world2025", "On 2 March Firefly’s Blue Ghost lands in Mare Crisium, the first fully successful Moon landing by a private company."),
            stub: t.s("house.max.stub2025", "Two stars. Chairs unchanged."),
            pics: &[(MOON, Cap::Moon), (SATURN, Cap::Saturn)],
        },
    ]
}

/// The scrapbook pile in the stage's corner: one cut-out lands for each stop of the ride after the first.
const PILE: [Pic; 14] = [
    WPA,
    BESSEMER,
    MARINER,
    ZARYA,
    M87,
    INGENUITY,
    KREMLIN_CLOCK,
    MOON,
    POSEIDON,
    CIRCUS,
    PARROT,
    NEWSSTAND,
    MEMENTO,
    FISH_MARKET,
];

/// Each stop's large background picture, in ride order.
const BGS: [Pic; 15] = [
    BG_SQUARE,
    BG_SHIPYARD,
    BG_SKATING,
    BG_ISS,
    BG_CRAB,
    BG_JEZERO,
    BG_FIREWORKS,
    BG_LUNAR,
    BG_CIRCUITS,
    BG_LYON,
    BG_MARKET,
    BG_RAILYARD,
    BG_CHARING,
    BG_SAMPLEBOOK,
    BG_MOONNIGHT,
];
/// For each date: a middle picture beside the clippings, and a foreground cut-out over the seam.
const DATE_MID: [Pic; 7] = [WASP_TURNIP, SKATING_SEASON, SKYLAB, BLACK_BASS, YEAR_FAIR, CIRCUS_POSTER, CUP_MATCH];
const DATE_FG: [Pic; 7] = [ANCHOR_PLATE, ROCKER, STAG_BEETLE, GREEN_BEETLE, CHAIR_1902, DRAGONFLY_LAMP, STAMP];
const KEPT_MID: [Pic; 4] = [SAILOR, PLAYING_CARDS, BEAN, BRIDE_COVER];
/// A loose cut-out in each kept bay.
const KEPT_CUTS: [Pic; 4] = [FOUNDRY_CRANE, MEMENTO, FISH_MARKET, INGOT_MOLD];
/// A sticker pressed on each balloon's corner.
const STICKERS: [Pic; 7] = [BEAN, ACE, TRADE_CARD2, PLAYING_CARDS, BRIDE_COVER, SAILOR, SPACEWALK];
/// The ground of each stop of the ride: the stage floods from one to the next as you ride.
const GROUNDS: [&str; 15] = [
    "#ff6a13", "#7d8f1c", "#e3a81a", "#008b82", "#0b0014", "#3d00ff", "#ff1fd6", "#0b0014", "#5b2a91", "#39ff14",
    "#0b0014", "#00c8d6", "#3d00ff", "#ff1fd6", "#f5ff00",
];

// ── shapes ───────────────────────────────────────────────────────────────

const LUMPS: usize = 12;
const TORNS: usize = 10;
const SEAMS: u32 = 6;
/// How far, in px, a bay's torn top bites down into it.
const SEAM_DEPTH: f64 = 26.0;
/// Outlines for the pieces of each bay's ground.
const GROUND_SHAPES: u32 = 8;
const PAPERS: [&str; 6] = ["ledger", "textile", "sampler", "music", "muster", "weave"];

/// `toFixed`: an exact half goes away from zero, which Rust's formatter does not do.
fn fixed(n: f64, digits: i32) -> String {
    let scale = 10_f64.powi(digits);
    let halves = n * 2.0_f64.powi(digits + 1);
    let tie = halves.fract() == 0.0 && (n * scale).fract().abs() == 0.5;
    let n = if tie { (n * scale + 0.5_f64.copysign(n)) / scale } else { n };
    format!("{n:.*}", digits as usize)
}

/// One piece of a bay's ground: where it lies in the bay (per cent), how it leans, which outline cuts it and which
/// part of the picture shows.
struct GroundPiece {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rot: f64,
    shape: u32,
    pos: String,
    flip: bool,
}

/// The ground of a bay as a collage of three pieces, never a full-bleed rectangle (`groundPieces`).
fn ground_pieces(seed: u32) -> [GroundPiece; 3] {
    let mut r = rng(seed * 7 + 3);
    let side = r.next() < 0.5;
    let w0 = 92.0 + r.next() * 30.0;
    let w1 = 74.0 + r.next() * 30.0;
    let w2 = 66.0 + r.next() * 26.0;
    let h0 = 70.0 + r.next() * 14.0;
    let h1 = 58.0 + r.next() * 14.0;
    let h2 = 50.0 + r.next() * 14.0;
    let lean = |r: &mut crate::organic::Rng, most: f64| {
        let a = 1.8 + r.next() * (most - 1.8);
        js_round(if r.next() < 0.5 { -a } else { a } * 10.0) / 10.0
    };
    let tenth = |n: f64| js_round(n * 10.0) / 10.0;
    // pieces 0 and 2 take torn sheets (even outlines), piece 1 a lump (odd); each bay starts at a different pair
    let k = seed % (GROUND_SHAPES / 2);
    let piece = |x, y, w, h, rot, shape, pos, flip| GroundPiece {
        x: tenth(x),
        y: tenth(y),
        w: tenth(w),
        h: tenth(h),
        rot,
        shape,
        pos,
        flip,
    };
    // the top sheet shows its picture's lower part: most of these pictures keep a plain sky at the top
    let first = {
        let x = if side { -4.0 - r.next() * 16.0 } else { 100.0 - w0 + 4.0 + r.next() * 16.0 };
        let y = -12.0 + r.next() * 4.0;
        let rot = lean(&mut r, 3.4);
        let across = js_round(r.next() * 100.0);
        let down = js_round(85.0 + r.next() * 15.0);
        piece(x, y, w0, h0, rot, 2 * k, format!("{across}% {down}%"), false)
    };
    // the lump lies low on the side the foot sheet leaves open
    let second = {
        let x = if side { -12.0 + r.next() * 14.0 } else { 100.0 - w2 - 2.0 + r.next() * 14.0 };
        let y = 40.0 + r.next() * 12.0;
        let rot = lean(&mut r, 5.8);
        let across = js_round(r.next() * 100.0);
        let down = js_round(r.next() * 100.0);
        piece(x, y, w2, h2, rot, 2 * k + 1, format!("{across}% {down}%"), true)
    };
    let third = {
        let x = if side { 100.0 - w1 + 4.0 + r.next() * 16.0 } else { -4.0 - r.next() * 16.0 };
        let y = 100.0 - h1 + 1.0 + r.next() * 7.0;
        let rot = lean(&mut r, 5.8);
        let across = js_round(r.next() * 100.0);
        let down = js_round(r.next() * 100.0);
        let flip = r.next() < 0.4;
        piece(x, y, w1, h1, rot, (2 * k + 4) % GROUND_SHAPES, format!("{across}% {down}%"), flip)
    };
    [first, second, third]
}

/// The clip of a bay in the stacked list: a torn top edge, straight sides.
fn seam_css(seed: u32) -> String {
    let mut r = rng(seed);
    let mut points = Vec::new();
    let mut x = 0.0;
    while x < 100.0 {
        let y = if r.next() < 0.18 { SEAM_DEPTH * (0.75 + r.next() * 0.25) } else { SEAM_DEPTH * r.next() * 0.6 };
        points.push(format!("{}% {}px", fixed(x, 1), fixed(y, 1)));
        x += 0.8 + r.next() * 2.6;
    }
    points.push(format!("100% {}px", fixed(SEAM_DEPTH * r.next() * 0.5, 1)));
    points.push("100% 100%".to_owned());
    points.push("0% 100%".to_owned());
    format!("polygon({})", points.join(", "))
}

/// Pushes every `x% y%` of a polygon away from its middle.
fn swollen(polygon: &str) -> String {
    let inner = polygon.strip_prefix("polygon(").and_then(|p| p.strip_suffix(')')).unwrap_or(polygon);
    let out =
        |n: &str| n.strip_suffix('%')?.parse::<f64>().ok().map(|v| format!("{}%", fixed(50.0 + (v - 50.0) * 1.18, 1)));
    let points: Vec<String> = inner
        .split(',')
        .map(|point| {
            point
                .split_once(' ')
                .and_then(|(x, y)| Some(format!("{} {}", out(x)?, out(y)?)))
                .unwrap_or_else(|| point.to_owned())
        })
        .collect();
    format!("polygon({})", points.join(","))
}

/// Every outline, as custom properties on the page root; each element names one.
fn shapes() -> String {
    let mut out = Vec::new();
    for i in 0..LUMPS as u32 {
        let lump = Poly { seed: 7300 + i * 13, points: 96, roughness: 0.22, spikes: 0.09, t: 0.0 };
        out.push(format!("--l{i}:{}", polygon_css(lump)));
        out.push(format!("--m{i}:{}", polygon_css(Poly { t: 0.9, ..lump })));
    }
    for i in 0..TORNS as u32 {
        out.push(format!(
            "--t{i}:{}",
            jitter_polygon_css(Jitter { seed: 7500 + i * 7, tear: 1.6, per_side: 18, t: 0.0 })
        ));
    }
    for i in 0..SEAMS {
        out.push(format!("--s{i}:{}", seam_css(7550 + i * 11)));
    }
    for i in 0..3 {
        let burst =
            Star { seed: 7600 + i * 9, rays: 13 + i as usize * 3, inner: 0.8, jitter: 0.12, ..Default::default() };
        out.push(format!("--sb{i}:{}", starburst_css(burst)));
    }
    for i in 0..4 {
        out.push(format!("--tp{i}:{}", tape_css(7650 + i * 5)));
    }
    // the ground pieces: torn sheets with deep bites (even) and broad lumps (odd), and the ride's lapped edge
    for i in 0..GROUND_SHAPES {
        let clip = if i % 2 == 0 {
            let tear = 3.5 + f64::from(i % 3) * 1.4;
            jitter_polygon_css(Jitter { seed: 7700 + i * 17, tear, per_side: 15, t: 0.0 })
        } else {
            swollen(&polygon_css(Poly { seed: 7700 + i * 17, points: 96, roughness: 0.16, spikes: 0.05, t: 0.0 }))
        };
        out.push(format!("--gs{i}:{clip}"));
    }
    out.push(format!("--glap:{}", jitter_polygon_css(Jitter { seed: 7790, tear: 2.4, per_side: 15, t: 0.0 })));
    out.join(";")
}

fn torn(i: usize) -> String {
    format!("clip-path:var(--t{})", i % TORNS)
}

fn paper(i: usize) -> String {
    format!("rph-pp-{}", PAPERS[i % PAPERS.len()])
}

/// One stretch of rail: two wobbling flanges and a web of bent ribs. `upright` draws it down the side.
fn rail_path(seed: u32, len: f64, upright: bool) -> String {
    let mut r = rng(seed);
    let at = |a: f64, b: f64| {
        let (x, y) = if upright { (b, a) } else { (a, b) };
        format!("{} {}", fixed(x, 1), fixed(y, 1))
    };
    let flange = |s: u32, height: f64| {
        let mut q = rng(s);
        // 6.28 as the TypeScript has it, not a full turn: the same rail, number for number.
        #[allow(clippy::approx_constant)]
        let phase = q.next() * 6.28;
        let mut d = String::new();
        let mut a = 0.0;
        while a <= len {
            let b = height + 2.2 * (a * 0.011 + phase).sin() + (q.next() - 0.5) * 2.6;
            d += &format!("{}{}", if d.is_empty() { 'M' } else { 'L' }, at(a.min(len), b));
            a += 5.0 + q.next() * 9.0;
        }
        d
    };
    let mut ribs = String::new();
    let mut a = 4.0 + r.next() * 8.0;
    while a < len - 12.0 {
        let lean = (r.next() - 0.5) * 22.0;
        let top = 3.0 + r.next() * 3.0;
        let foot = 18.0 + r.next() * 3.0;
        let bend = (r.next() - 0.5) * 7.0;
        let start = at(a, top);
        let middle = at(a + lean / 2.0 + bend, 12.0 + (r.next() - 0.5) * 4.0);
        ribs += &format!("M{start}L{middle}L{}", at(a + lean, foot));
        a += 8.0 + r.next() * 14.0;
    }
    flange(seed, 4.0) + &flange(seed + 1, 20.0) + &ribs
}

/// An arrow drawn by hand: a wobbling shaft and a bent head.
fn arrow_stroke() -> String {
    let shaft =
        wobble_line(Wobble { seed: 7700, x1: 2.0, y1: 12.0, x2: 44.0, y2: 12.0, amp: Some(2.2), ..Default::default() });
    shaft + "M34 4L40 8L45 12L39 16L33 21"
}

/// The torn edge of the hall wipe: one set of bites, used for the clip and for the seam drawn along it.
fn wipe_styles() -> String {
    let mut r = rng(7801);
    let jitter: Vec<f64> = (0..41)
        .map(|_| {
            let base = (r.next() - 0.5) * 3.2;
            base + if r.next() < 0.15 { (r.next() - 0.5) * 3.0 } else { 0.0 }
        })
        .collect();
    let edge = |rtl: bool, px: i32| -> Vec<String> {
        jitter
            .iter()
            .enumerate()
            .map(|(i, &j)| {
                let from = if rtl { "100% - " } else { "" };
                let y = fixed(i as f64 / 40.0 * 100.0, 1);
                format!("calc({from}var(--wipe, 50%) + {}% + {px}px) {y}%", fixed(j, 2))
            })
            .collect()
    };
    let polygon = |points: Vec<String>| format!("polygon({})", points.join(", "));
    let clip = |rtl: bool, ends: [&str; 2]| {
        let mut points = edge(rtl, 0);
        points.extend(ends.map(str::to_owned));
        polygon(points)
    };
    let seam = |rtl: bool| {
        let mut points = edge(rtl, -3);
        points.extend(edge(rtl, 3).into_iter().rev());
        polygon(points)
    };
    format!(
        "--wipe:50%;--wclip:{};--wclip-rtl:{};--wseam:{};--wseam-rtl:{}",
        clip(false, ["101% 100%", "101% 0%"]),
        clip(true, ["-1% 100%", "-1% 0%"]),
        seam(false),
        seam(true)
    )
}

// ── pieces ───────────────────────────────────────────────────────────────

fn rail(seed: u32) -> impl IntoView + use<> {
    view! {
        <svg class="rph-rail rph-rail-h" viewBox="0 0 1000 24" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d=rail_path(seed, 1000.0, false)></path>
        </svg>
        <svg class="rph-rail rph-rail-v" viewBox="0 0 24 1000" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d=rail_path(seed + 50, 1000.0, true)></path>
        </svg>
    }
}

/// A trolley on the rail: a torn steel box and two lumpy wheels. Three of them, so neighbours differ.
fn trolley(k: u32) -> impl IntoView + use<> {
    let k = k % 3;
    let torn_box =
        torn_rect_path(Torn { seed: 7600 + k, w: 44.0, h: 36.0, tear: Some(2.4), per_side: 40, ..Default::default() });
    let wheel =
        |seed, cx| blob_path(Blob { seed, cx, cy: 38.0, r: 6.0, roughness: 0.42, spikes: 0.22, ..Default::default() });
    let wheels = wheel(7610 + k, 10.0) + &wheel(7620 + k, 34.0);
    view! {
        // the jiggle on the HTML span, the rest walk on the svg: Chrome cannot run both on one svg off the main thread
        <span class="rp-trolley" aria-hidden="true">
            <svg viewBox="-2 -2 48 50" focusable="false">
                <path class="rph-trolley-box" d=torn_box></path>
                <path class="rph-trolley-wheels" d=wheels></path>
            </svg>
        </span>
    }
}

/// A colour field behind a bay: one of the shared lumps, stretched, turned and drifting.
fn blob(n: u32, ink: u8, at: [f64; 5]) -> impl IntoView + use<> {
    let [x, y, w, h, rot] = at;
    let lump = n as usize % LUMPS;
    let dur = 9.0 + f64::from(n % 5) * 2.3;
    view! {
        <span
            class=format!("rph-blob rr-boil-host rph-ink{ink}")
            aria-hidden="true"
            style=format!(
                "--la:var(--l{lump});--lb:var(--m{lump});inset-inline-start:{x}%;inset-block-start:{y}%;inline-size:{w}%;block-size:{h}%;--rot:{rot}deg;--dur:{dur}s",
            )
        ></span>
    }
}

/// Three blobs for a bay, placed from the bay's seed.
fn blobs(seed: u32) -> impl IntoView + use<> {
    let mut r = rng(seed);
    let mut at = |x0: f64, y0: f64, sw: f64, sh: f64| {
        [
            js_round(x0 + r.next() * 14.0),
            js_round(y0 + r.next() * 14.0),
            js_round(sw + r.next() * 20.0),
            js_round(sh + r.next() * 20.0),
            js_round(r.next() * 80.0 - 40.0),
        ]
    };
    let first = at(-14.0, -10.0, 70.0, 70.0);
    let second = at(40.0, 30.0, 60.0, 70.0);
    let third = at(10.0, 52.0, 44.0, 50.0);
    view! {
        {blob(seed, 1, first)}
        {blob(seed + 5, 2, second)}
        {blob(seed + 9, 3, third)}
    }
}

fn src(pic: Pic) -> String {
    format!("{DIR}/{}-{}.webp", pic.id, pic.w)
}

fn src_set(pic: Pic) -> String {
    format!("{DIR}/{}-{}.webp {}w, {DIR}/{}-{}.webp {}w", pic.id, pic.w, pic.w, pic.id, pic.big, pic.big)
}

fn img(pic: Pic, sizes: &'static str, eager: bool) -> impl IntoView + use<> {
    view! {
        <img
            src=src(pic)
            srcset=src_set(pic)
            sizes=sizes
            width=pic.w
            height=pic.h
            alt=""
            loading=(!eager).then_some("lazy")
            decoding="async"
        />
    }
}

fn free(pic: Pic) -> &'static str {
    if pic.cut { " rph-free" } else { "" }
}

/// A decorative cut-out: drifts at rest, flies in with scroll in the stacked list. `slot` places it.
fn cut(pic: Pic, slot: &str, n: usize, eager: bool) -> AnyView {
    let lean = ((n * 37) % 30) as i64 - 15;
    let bob = 5.0 + (n % 4) as f64 * 1.7;
    let fly = (if n % 2 == 1 { 1 } else { -1 }) * (60 + (n % 3) as i64 * 40);
    view! {
        <span
            class=format!("rph-cut rph-slot-{slot}{}", free(pic))
            aria-hidden="true"
            style=format!("--la:var(--l{});--r:{lean}deg;--bob:{bob}s;--fx:{fly}px", (n * 5) % LUMPS)
        >
            {img(pic, "(max-width: 899px) 40vw, 240px", eager)}
        </span>
    }
    .into_any()
}

/// The picture a load's scrapbook caption names, with the caption on its own torn field.
fn pinned(pic: Pic, n: usize, caption: &'static str, eager: bool) -> impl IntoView + use<> {
    let lean = ((n * 23) % 14) as i64 - 7;
    view! {
        <figure class=format!("rph-pinned{}", free(pic)) style=format!("--la:var(--l{});--r:{lean}deg", (n * 7 + 3) % LUMPS)>
            <span class="rph-pinned-pic">{img(pic, "(max-width: 899px) 55vw, 260px", eager)}</span>
            <figcaption class="rph-cap" style=torn(n + 3)>{caption}</figcaption>
        </figure>
    }
}

/// A year: read whole by a screen reader, drawn as digits that scatter and come back with scroll.
fn year_digits(year: &'static str) -> impl IntoView + use<> {
    let digits: Vec<_> = year
        .chars()
        .enumerate()
        .map(|(i, d)| view! { <span style=format!("--i:{i}")>{d.to_string()}</span> })
        .collect();
    view! {
        <span class="rph-year ">
            <span class="rph-sr"><bdi>{year}</bdi></span>
            <span class="rph-digits" aria-hidden="true">{digits}</span>
        </span>
    }
}

/// A middle picture beside the text: masked into a lump or a burst, taped down.
fn mid(pic: Pic, n: usize, slot: &str, burst: bool) -> AnyView {
    let lean = ((n * 31) % 22) as i64 - 11;
    let mask = if burst { format!("var(--sb{})", n % 3) } else { format!("var(--l{})", (n * 7 + 5) % LUMPS) };
    let burst_class = if burst { " rph-mid-burst" } else { "" };
    view! {
        <span
            class=format!("rph-mid rph-slot-{slot}{burst_class}")
            aria-hidden="true"
            style=format!("--la:{mask};--r:{lean}deg;--tp:var(--tp{})", n % 4)
        >
            {img(pic, "(max-width: 899px) 45vw, 220px", false)}
            <span class="rph-tape"></span>
        </span>
    }
    .into_any()
}

/// A heading set as a ransom note: each word cut from a different paper in a different face.
fn ransom(text: &str) -> impl IntoView + use<> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let count = words.len();
    words
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            let space = if i + 1 < count { " " } else { "" };
            view! { <span class=format!("rph-rn rph-rn-{}", i % 6) style=torn(i + 2)>{format!("{w}{space}")}</span> }
        })
        .collect::<Vec<_>>()
}

fn stamp_ring(k: u32) -> impl IntoView + use<> {
    let d =
        torn_rect_path(Torn { seed: 8700 + k, w: 200.0, h: 60.0, tear: Some(3.2), per_side: 30, ..Default::default() });
    view! {
        <svg class="rph-stamp-ring" viewBox="-4 -4 208 68" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d=d></path>
        </svg>
    }
}

/// The decade's name run along a ribbon (SVG text on a wobbling path).
fn decade_ribbon(n: usize, name: &'static str) -> impl IntoView + use<> {
    let k = (n % 3) as u32;
    let ribbon =
        ribbon_path(Ribbon { seed: 8400 + k, x1: 8.0, y1: 30.0, x2: 352.0, y2: 30.0, w: 30.0, amp: Some(8.0), t: 0.0 });
    let line = wobble_line(Wobble {
        seed: 8400 + k,
        x1: 14.0,
        y1: 37.0,
        x2: 346.0,
        y2: 37.0,
        amp: Some(6.0),
        step: Some(10.0),
        t: 0.0,
    });
    let id = format!("rph-d{n}");
    view! {
        // The path runs left to right; in an rtl page text on it would start at the path's far end and fall off it.
        <svg class="rph-decade" viewBox="0 0 360 60" focusable="false" direction="ltr">
            <path class="rph-ribbon" d=ribbon aria-hidden="true"></path>
            <path id=id.clone() d=line fill="none"></path>
            <text class="rph-decade-t" textLength="318" lengthAdjust="spacingAndGlyphs">
                <textPath href=format!("#{id}")>{name}</textPath>
            </text>
        </svg>
    }
}

/// A luggage tag's outline: notched at the end the string goes through, its long edges torn.
fn tag_clip(k: u32) -> String {
    let mut r = rng(8830 + k);
    let mut top = Vec::new();
    let mut bottom = Vec::new();
    let mut x = 12.0_f64;
    while x <= 100.0 {
        let at = fixed(x.min(100.0), 1);
        top.push(format!("{at}% {}%", fixed(r.next() * 5.0, 1)));
        bottom.push(format!("{at}% {}%", fixed(95.0 + r.next() * 5.0, 1)));
        x += 4.0 + r.next() * 4.0;
    }
    bottom.reverse();
    format!("polygon(0% 26%, {}, 100% 50%, {}, 0% 74%)", top.join(", "), bottom.join(", "))
}

struct Load {
    img: Option<&'static str>,
    n: usize,
    first: bool,
    stub: &'static str,
    stub_no: String,
    tag: Option<String>,
}

fn load(l: Load, children: AnyView) -> impl IntoView + use<> {
    let n = l.n;
    let cable = wobble_line(Wobble {
        seed: 7900 + (n % 4) as u32,
        x1: 5.0,
        y1: 0.0,
        x2: 5.0,
        y2: 84.0,
        amp: Some(2.2),
        step: Some(4.0),
        t: 0.0,
    });
    let string = wobble_line(Wobble {
        seed: 8810,
        x1: 4.0,
        y1: 4.0,
        x2: 60.0,
        y2: 30.0,
        amp: Some(4.0),
        step: Some(4.0),
        t: 0.0,
    });
    let hole =
        blob_path(Blob { seed: 8820, cx: 8.0, cy: 8.0, r: 5.0, roughness: 0.4, spikes: 0.2, ..Default::default() });
    let picture = l.img.map(|src| {
        view! {
            <img class="rp-plate-img" src=src width="800" height="800" alt="" loading=if l.first { "eager" } else { "lazy" } decoding="async"/>
        }
    });
    let tag = l.tag.map(|tag| view! { <p class="rp-tag rph-stamp">{stamp_ring((n % 3) as u32)}{tag}</p> });
    view! {
        <div class="rp-load" style=format!("--n:{n}")>
            <svg class="rp-cable" viewBox="0 0 10 84" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                <path d=cable></path>
            </svg>
            <div class=format!("rp-plate {}", paper(n)) style=torn(n)>
                {picture}
                {tag}
                {children}
            </div>
            <p class="rph-stub" style=format!("clip-path:{}", tag_clip((n % 3) as u32))>
                <svg class="rph-tag-string" viewBox="0 0 64 34" aria-hidden="true" focusable="false"><path d=string></path></svg>
                <svg class="rph-tag-hole" viewBox="0 0 16 16" aria-hidden="true" focusable="false"><path d=hole></path></svg>
                <span class="rph-stub-k">{l.stub_no}</span>
                " "
                <span class="rph-stub-t">{l.stub}</span>
            </p>
        </div>
    }
}

struct Bay {
    class: &'static str,
    trolley: bool,
    decade: &'static str,
    seed: u32,
    ground: &'static str,
    /// The stop's place in [`BGS`].
    bg: usize,
    fg: Pic,
}

/// A stop's three layers: a large toned picture under everything, the colour lumps and the rail.
fn bay(b: Bay, children: AnyView) -> AnyView {
    // the third piece is the next stop's picture (the first stop's for the last), fetched by that stop anyway; the
    // stops on the first screen keep to their own, so the first screen gains no bytes
    let eager = b.seed < 12;
    let own = BGS[b.bg];
    let next = if eager { own } else { BGS[(b.bg + 1) % BGS.len()] };
    let pieces: Vec<_> = ground_pieces(b.seed)
        .into_iter()
        .enumerate()
        .map(|(j, g)| {
            let pic = if j == 2 { next } else { own };
            view! {
                <img
                    class=if g.flip { "rph-bg rph-bg-flip" } else { "rph-bg" }
                    style=format!(
                        "inset-inline-start:{}%;inset-block-start:{}%;inline-size:{}%;block-size:{}%;object-position:{};--gr:{}deg;--gc:var(--gs{})",
                        g.x, g.y, g.w, g.h, g.pos, g.rot, g.shape,
                    )
                    src=src(pic)
                    srcset=src_set(pic)
                    sizes="(max-width: 899px) 100vw, 66vw"
                    width=pic.w
                    height=pic.h
                    alt=""
                    loading=(!eager).then_some("lazy")
                    decoding="async"
                />
            }
        })
        .collect();
    let lean = ((b.seed * 29) % 40) as i64 - 20;
    view! {
        <div
            role="listitem"
            class=format!("rp-bay rph-{} {}", b.decade, b.class)
            style=format!("--g:{};--seam:var(--s{})", b.ground, b.seed % SEAMS)
        >
            <span class="rph-ground" aria-hidden="true">{pieces}{blobs(b.seed)}</span>
            {rail(b.seed * 31)}
            {b.trolley.then(|| trolley(b.seed))}
            <span class="rph-fg rph-fg-0" aria-hidden="true" style=format!("--r:{lean}deg")>
                {img(b.fg, "(max-width: 899px) 30vw, 150px", false)}
            </span>
            {children}
        </div>
    }
    .into_any()
}

/// The hall in two states: the foundry's years under, the dining room over, split by a torn edge.
fn hall_wipe(then_alt: &'static str, now_alt: &'static str) -> impl IntoView + use<> {
    view! {
        <div class="rp-wipe-img" style=wipe_styles()>
            <img class="rp-wipe-then" src=HALL_THEN width="1600" height="1000" alt=then_alt loading="lazy" decoding="async"/>
            <img class="rp-wipe-now" src=HALL_NOW width="1600" height="1000" alt=now_alt loading="lazy" decoding="async"/>
            <span class="rp-wipe-seam" aria-hidden="true"></span>
        </div>
    }
}

const HALL_THEN: &str = "/images/rebar-rutabaga/house-hall-then-1200.webp";
const HALL_NOW: &str = "/images/rebar-rutabaga/house-hall-now-1200.webp";

// ── the page ─────────────────────────────────────────────────────────────

fn intro(t: T) -> AnyView {
    let note_arrow = arrow_path(Arrow { seed: 8600, x1: 8.0, y1: 12.0, x2: 150.0, y2: 62.0, w: 5.0, head: 2.6 });
    let children = view! {
        {cut(SATURN, "a", 1, true)}
        {cut(POSEIDON, "b", 2, true)}
        {cut(WPA, "c", 3, true)}
        <header class="rp-intro">
            <p class="rp-kicker rph-kick" style=torn(1)>{t.s("house.kicker", "The house")}</p>
            <h1 class="rp-h1 rph-h1">{ransom(t.s("house.title", "A foundry that kept its floor."))}</h1>
            <p class=format!("rp-lede rph-lede {}", paper(3)) style=torn(3)>
                <span class="rph-flow" aria-hidden="true">
                    <img src=format!("{DIR}/saturn5-150.webp") width="150" height="225" alt="" decoding="async"/>
                </span>
                {t.s(
                    "house.lede",
                    "For thirty-five years the hall on Verkstadsgatan cut and bent reinforcing bar. It closed in 1998, stood empty for twenty-one years, and reopened in 2021 as a dining room for twenty-two, with the crane rail still overhead.",
                )}
            </p>
            <p class="rp-hint" style=torn(4)>
                {t.s("house.hintRide", "The rail runs 1963 to 2025. Scroll down to ride it.")}
                <svg class="rp-hint-arrow" viewBox="0 0 48 24" aria-hidden="true" focusable="false">
                    <path d=arrow_stroke()></path>
                </svg>
            </p>
            {mid(GOTA_CANAL, 1, "e", true)}
            <div class="rph-note">
                <p class=format!("rph-scrap {}", paper(4)) style=torn(5)>
                    {t.s(
                        "house.max.scrapIntro",
                        "Beside every date, what else happened that year in Göteborg and in the world. Every load has a ticket stub.",
                    )}
                </p>
                <svg class="rph-note-arrow" viewBox="0 0 160 76" aria-hidden="true" focusable="false">
                    <path d=note_arrow></path>
                </svg>
            </div>
        </header>
    }
    .into_any();
    bay(
        Bay { class: "rp-bay-intro", trolley: false, decade: "d60", seed: 1, ground: GROUNDS[0], bg: 0, fg: DOOR_KEY },
        children,
    )
}

fn dated(t: T) -> Vec<AnyView> {
    let dates: [(&'static str, &'static str, Option<&'static str>); 7] = [
        (
            "1963",
            t.s("house.tl1963", "Göteborgs Armeringsverkstad pours the slab on Verkstadsgatan and hangs a ten-tonne crane on a rail 6.2 metres up."),
            Some("/images/rebar-rutabaga/house-1963-800.webp"),
        ),
        ("1971", t.s("house.tl1971", "The busiest year: cages for the estates going up north of the river, two shifts, sixty men."), None),
        (
            "1998",
            t.s("house.tl1998", "The last cage leaves on a Friday. The hall stands empty for twenty-one years with the bending templates still on the wall."),
            Some("/images/rebar-rutabaga/house-1998-800.webp"),
        ),
        ("2019", t.s("house.tl2019", "The kitchen takes the lease and spends fourteen months taking things out: paint, a mezzanine, a dropped ceiling, a carpet somebody laid in 2004."), None),
        ("2021", t.s("house.tl2021", "Opening night: nine courses, all of them spheres, for twenty-two people. The first rutabaga had been in salt since the lease was signed."), None),
        ("2023", t.s("house.tl2023", "The first star. The inspector’s only note was about the chairs."), None),
        ("2025", t.s("house.tl2025", "The second star. The chairs were not changed."), None),
    ];
    let total = dates.len();
    dates
        .into_iter()
        .zip(year_notes(t))
        .enumerate()
        .map(|(i, ((year, text, picture), y))| {
            let (main, main_cap) = y.pics[0];
            let more: Vec<_> = y.pics[1..]
                .iter()
                .enumerate()
                .map(|(j, &(pic, _))| cut(pic, if j == 0 { "b" } else { "c" }, i * 3 + j + 4, i == 0))
                .collect();
            let splat = splat_path(Splat { seed: 8100 + (i % 3) as u32 * 7, cx: 100.0, cy: 60.0, r: 34.0, fingers: 6 + i % 3, t: 0.0 });
            let burst = starburst_path(Star { seed: 8200 + (i % 3) as u32 * 5, cx: 60.0, cy: 60.0, r: 58.0, rays: 11 + (i % 3) * 2, inner: 0.62, ..Default::default() });
            let rule = wobble_line(Wobble { seed: 8800, x1: 0.0, y1: 4.0, x2: 400.0, y2: 4.0, amp: Some(1.6), step: Some(10.0), t: 0.0 });
            let bolt = bolt_path(Bolt { seed: 8300 + (i % 2) as u32, x1: 6.0, y1: 10.0, x2: 194.0, y2: 30.0, w: 6.0, teeth: 6 });
            // a lumpy balloon over most of the box, and a bent tail out of its lower edge
            let k = (i % 3) as u32;
            let body = blob_path(Blob { seed: 8900 + k * 3, cx: 200.0, cy: 96.0, r: 108.0, aspect: 1.96, roughness: 0.12, spikes: 0.03, ..Default::default() });
            let tx = 70 + k * 40;
            let balloon = format!("{body}M{tx} 176L{} 236L{} 190Z", tx - 30, tx + 30);
            let stub_no = t
                .s("house.max.stubNo", "Admit one · No. {{n}}")
                .replace("{{n}}", &format!("{:03}", i + 1));
            let tag = t
                .with("house.loadNo", "Load {{n}} of {{total}}", &[("n", &(i + 1)), ("total", &total)])
                .into_owned();
            let children = view! {
                {more}
                {mid(DATE_MID[i], i + 3, "d", i % 2 == 1)}
                {pinned(main, i, caption(t, main_cap), i == 0)}
                <svg class="rph-splat" viewBox="0 0 200 120" aria-hidden="true" focusable="false"><path d=splat></path></svg>
                <h2 class="rp-year">
                    <span class="rph-yearfield" style=torn(i + 6)>{year_digits(year)}{decade_ribbon(i, y.decade_name)}</span>
                </h2>
                <span class="rph-bignum" aria-hidden="true">
                    <svg class="rph-burst" viewBox="0 0 120 120" focusable="false"><path d=burst></path></svg>
                    <span class="rph-bignum-n">{i + 1}</span>
                </span>
                {load(
                    Load { img: picture, n: i, first: i == 0, stub: y.stub, stub_no, tag: Some(tag) },
                    view! { <p class="rp-plate-body">{text}</p> }.into_any(),
                )}
                <div class=format!("rph-clip rph-gbg rph-card {}", paper(i + 2)) style=torn(i + 1)>
                    <svg class="rph-card-rule" viewBox="0 0 400 8" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d=rule></path>
                    </svg>
                    <p class="rph-clip-k">{t.s("house.max.gbgLabel", "Göteborg, {{year}}").replace("{{year}}", year)}</p>
                    <p>{y.gbg}</p>
                </div>
                <svg class="rph-bolt" viewBox="0 0 200 40" aria-hidden="true" focusable="false"><path d=bolt></path></svg>
                <div class="rph-clip rph-world rph-balloon">
                    <svg class="rph-balloon-shape" viewBox="0 0 400 200" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d=balloon></path>
                    </svg>
                    <span class="rph-sticker" aria-hidden="true">{img(STICKERS[i % STICKERS.len()], "64px", false)}</span>
                    <p class="rph-clip-k">{t.s("house.max.worldLabel", "Meanwhile, {{year}}").replace("{{year}}", year)}</p>
                    <p>{y.world}</p>
                </div>
            }
            .into_any();
            bay(
                Bay {
                    class: if i == 0 { "rp-bay-date rp-bay-first" } else { "rp-bay-date" },
                    trolley: true,
                    decade: y.decade,
                    seed: 10 + i as u32 * 3,
                    ground: GROUNDS[i + 1],
                    bg: i + 1,
                    fg: DATE_FG[i],
                },
                children,
            )
        })
        .collect()
}

fn section_aa(t: T, then_alt: &'static str, now_alt: &'static str) -> AnyView {
    let scribble = scribble_path(Scribble { seed: 8500, x: 4.0, y: 4.0, w: 152.0, h: 52.0, loops: 8 });
    let track = wobble_line(Wobble {
        seed: 7950,
        x1: 4.0,
        y1: 10.0,
        x2: 396.0,
        y2: 10.0,
        amp: Some(5.0),
        step: Some(8.0),
        t: 0.0,
    });
    let value = t.s("house.wipeValue", "{{pct}} per cent foundry");
    let children = view! {
        {cut(BESSEMER, "b", 30, false)}
        {cut(NEWSSTAND, "c", 31, false)}
        {mid(SPACEWALK, 9, "f", false)}
        <div class="rp-aa">
            <div class="rp-aa-text">
                <p class="rp-kicker rph-stamp rph-stamp-k">
                    {stamp_ring(2)}
                    {t.s("house.engraveKicker", "Section A–A, foundry hall")}
                </p>
                <h2 class="rp-h2 rph-aa-h">{ransom(t.s("house.engraveTitle", "Same roof. Different trade."))}</h2>
                <p class=format!("rp-aa-p rph-frag rph-frag-a {}", paper(0)) style=torn(7)>
                    {t.s(
                        "house.then",
                        "1963–1998: rebar cut, bent and tied into cages on the slab, lifted by the overhead crane onto lorries at the weighbridge. Up to forty tonnes of steel a day.",
                    )}
                </p>
                <svg class="rph-scribble" viewBox="0 0 160 60" aria-hidden="true" focusable="false"><path d=scribble></path></svg>
                <p class=format!("rp-aa-p rph-frag rph-frag-b {}", paper(1)) style=torn(8)>
                    {t.s(
                        "house.now",
                        "Since 2021: six blackened-steel tables of twelve-millimetre plate, twenty-two chairs of steam-bent ash, twenty-four bulbs and the crane rail, which carries nothing.",
                    )}
                </p>
            </div>
            <div class="rp-aa-figs">
                <figure class="rp-aa-live">
                    {hall_wipe(then_alt, now_alt)}
                    <label class="rp-wipe" for="rph-wipe">
                        <span class="rph-wipe-end"><bdi>"1963–98"</bdi></span>
                        <span class="rph-range">
                            <svg class="rph-range-track" viewBox="0 0 400 20" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                                <path d=track></path>
                            </svg>
                            <input
                                id="rph-wipe"
                                type="range"
                                min="0"
                                max="100"
                                step="1"
                                value="50"
                                aria-label=t.s("house.wipeLabel", "Slide between the foundry years and the dining room")
                                aria-valuetext=value.replace("{{pct}}", "50")
                                data-value=value
                            />
                        </span>
                        <span class="rph-wipe-end"><bdi>"2021"</bdi></span>
                    </label>
                </figure>
                <div class="rp-aa-still">
                    <figure>
                        <img src=HALL_THEN width="1600" height="1000" alt=then_alt loading="lazy" decoding="async"/>
                        <figcaption class="rp-tag" style=torn(8)><bdi>"1963–98"</bdi></figcaption>
                    </figure>
                    <figure>
                        <img src=HALL_NOW width="1600" height="1000" alt=now_alt loading="lazy" decoding="async"/>
                        <figcaption class="rp-tag" style=torn(9)><bdi>"2021"</bdi></figcaption>
                    </figure>
                </div>
                <p class="rp-photo-note" style=torn(2)>
                    {t.s("house.photoNote", "Two halls that are not ours: a foundry floor, and a table laid in a hall like it.")}
                </p>
            </div>
        </div>
    }
    .into_any();
    bay(
        Bay { class: "rp-bay-aa", trolley: true, decade: "d90", seed: 40, ground: GROUNDS[8], bg: 8, fg: WALL_CLOCK },
        children,
    )
}

fn kept(t: T) -> Vec<AnyView> {
    let head = view! {
        {cut(CIRCUS, "a", 33, false)}
        {cut(INGOT_MOLD, "c", 34, false)}
        {mid(ACE, 11, "d", true)}
        {mid(TRADE_CARD2, 12, "f", false)}
        <div class=format!("rp-kept-head {}", paper(2)) style=torn(4)>
            <p class="rp-kicker rph-stamp rph-stamp-k">
                {stamp_ring(1)}
                {t.s("house.keptKicker", "Kept, not restored")}
            </p>
            <h2 class="rp-h2">{ransom(t.s("house.keptTitle", "Nothing distressed, nothing pretending."))}</h2>
        </div>
    }
    .into_any();
    let mut out = vec![bay(
        Bay {
            class: "rp-bay-keptintro",
            trolley: false,
            decade: "dnow",
            seed: 43,
            ground: GROUNDS[9],
            bg: 9,
            fg: SCARAB,
        },
        head,
    )];
    // figure, title, body, plate picture, stub, the picture pinned beside it
    type Kept = (&'static str, &'static str, &'static str, Option<&'static str>, &'static str, (Pic, Cap));
    let things: [Kept; 4] = [
        (
            "1963",
            t.s("house.keptFloor", "The slab"),
            t.s("house.keptFloorBody", "Board-formed, patched where the cages stood, never polished. The last course is made to look like it."),
            Some("/images/rebar-rutabaga/house-slab-800.webp"),
            t.s("house.max.stubSlab", "Kept since 1963. Swept every night, never sealed."),
            (CASTING_FLOOR, Cap::CastingFloor),
        ),
        (
            "10 t",
            t.s("house.keptRail", "The crane rail"),
            t.s("house.keptRailBody", "Load-tested in 2020 and certified for ten tonnes. It carries the light cables and nothing else."),
            None,
            t.s("house.max.stubRail", "Load-tested 2020. Carries twenty-four bulbs."),
            (TIMETABLE, Cap::Timetable),
        ),
        (
            "20 t",
            t.s("house.keptBridge", "The weighbridge"),
            t.s("house.keptBridgeBody", "Still calibrated, still in the entrance. Every guest crosses it. We covered the display."),
            None,
            t.s("house.max.stubBridge", "Capacity 20 t. Display covered."),
            (SEASHELL, Cap::Seashell),
        ),
        (
            "212",
            t.s("house.keptTemplates", "The templates"),
            t.s("house.keptTemplatesBody", "Two hundred and twelve plywood bending patterns, one for every shape of bar the foundry made, hung in the private room."),
            None,
            t.s("house.max.stubTemplates", "212 patterns. One for every shape of bar."),
            (TRADE_CARD, Cap::TradeCard),
        ),
    ];
    for (i, (figure, title, body, picture, stub, (pic, cap))) in things.into_iter().enumerate() {
        let fill = BGS[10 + i];
        let stub_no = t.s("house.max.stubNo", "Admit one · No. {{n}}").replace("{{n}}", &format!("{:03}", i + 8));
        let children = view! {
            {cut(KEPT_CUTS[i], "c", 50 + i, false)}
            {mid(KEPT_MID[i], i + 14, "d", i % 2 == 0)}
            {pinned(pic, i + 7, caption(t, cap), false)}
            <p class="rp-year rp-year-kept" aria-hidden="true">
                <span class="rph-yearfield" style=torn(i + 3)>
                    <bdi class="rph-fill" style=format!("--fill:url({})", src(fill))>{figure}</bdi>
                </span>
            </p>
            {load(
                Load { img: picture, n: i + 7, first: false, stub, stub_no, tag: None },
                view! {
                    <h3 class="rp-plate-title">{title}</h3>
                    <p class="rp-plate-body">{body}</p>
                }
                .into_any(),
            )}
        }
        .into_any();
        out.push(bay(
            Bay {
                class: "rp-bay-kept",
                trolley: true,
                decade: "dnow",
                seed: 46 + i as u32 * 3,
                ground: GROUNDS[10 + i],
                bg: 10 + i,
                fg: KEPT_CUTS[(i + 1) % 4],
            },
            children,
        ));
    }
    out
}

fn end(t: T) -> AnyView {
    // `Intl.NumberFormat` writes 40 and 212 in the same digits in every language of the site.
    let figures = t
        .with(
            "house.figs",
            "{{tonnes}} tonnes a day, 1963 to 1998. Rail at 6.2 metres. {{templates}} templates on the wall.",
            &[("tonnes", &40), ("templates", &212)],
        )
        .into_owned();
    let children = view! {
        {cut(MOON, "a", 40, false)}
        {cut(PARROT, "b", 41, false)}
        {cut(ZARYA, "c", 42, false)}
        {mid(SATURN5, 15, "d", true)}
        <div class="rp-end">
            <p class="rp-closing">
                <span style=torn(6)>{t.s("house.closingLine", "Cross the weighbridge. Nobody will read the number.")}</span>
            </p>
            <div class="rp-end-links">
                <a href="/rebar-rutabaga/reservations" class="rph-btn">
                    <span class="rph-btn-field" aria-hidden="true"></span>
                    <span class="rph-btn-label">{t.s("site.closing.reserve", "Take a table")}</span>
                </a>
                <a href="/rebar-rutabaga/rooms" class="rph-link">
                    <span class="rph-btn-field" aria-hidden="true"></span>
                    <span class="rph-btn-label">{t.s("house.toRooms", "The rooms")}</span>
                </a>
            </div>
            <p class=format!("rp-end-figs rph-card {}", paper(5)) style=torn(7)>{figures}</p>
        </div>
    }
    .into_any();
    bay(
        Bay {
            class: "rp-bay-end",
            trolley: false,
            decade: "dnow",
            seed: 60,
            ground: GROUNDS[14],
            bg: 14,
            fg: GREEN_BEETLE,
        },
        children,
    )
}

fn page() -> impl IntoView {
    let t = use_t("c-rebar-rutabaga");
    let then_alt = t.s(
        "house.thenAlt",
        "The inside of a foundry hall in the working years, an overhead crane above the floor. Not our hall.",
    );
    let now_alt = t.s("house.nowAlt", "A long table laid for dinner under hanging lamps in a high hall. Not our hall.");
    let ticker = t.s(
        "house.max.ticker",
        "1963 · Arendal yard opens · Vostok 6 · 1971 · Scandinavium · Mariner 9 · 1998 · 459,500 people · Zarya · 2019 · black hole · 2021 · Göteborg 400 · Ingenuity · 2023 · the party at last · Chandrayaan-3 · 2025 · Gothia Cup 50 · Blue Ghost ·",
    );
    let pile: Vec<_> = PILE
        .iter()
        .enumerate()
        .map(|(i, &pic)| {
            let lean = ((i * 41) % 50) as i64 - 25;
            view! {
                <span class=format!("rph-pile-{i}{}", free(pic)) style=format!("--la:var(--l{});--r:{lean}deg", (i * 3 + 1) % LUMPS)>
                    <img src=src(pic) width=pic.w height=pic.h alt="" loading="lazy" decoding="async"/>
                </span>
            }
        })
        .collect();
    let line = wobble_line(Wobble {
        seed: 7960,
        x1: 0.0,
        y1: 5.0,
        x2: 1000.0,
        y2: 5.0,
        amp: Some(3.5),
        step: Some(12.0),
        t: 0.0,
    });
    let track_label = t.s(
        "house.trackLabelRail",
        "The house, sixty-three years from left to right. Scroll down to ride the rail, or use the arrow keys.",
    );
    let control = |label: &'static str, class: &'static str| {
        view! {
            <button type="button" class="rp-ctl" aria-label=label>
                <span class="rph-btn-field" aria-hidden="true"></span>
                <svg class=class viewBox="0 0 48 24" aria-hidden="true" focusable="false"><path d=arrow_stroke()></path></svg>
            </button>
        }
    };
    view! {
        <div class="rp-page rph rp-p-house" data-tier="still" style=shapes()>
            <div class="rp-tall">
                <div class="rp-stage">
                    <p class="rph-ticker" aria-hidden="true"><span>{ticker}</span></p>
                    <div class="rph-pile" aria-hidden="true">{pile}</div>
                    <div class="rp-track" tabindex="0" role="region" aria-label=track_label>
                        <div class="rp-bays" role="list">
                            {intro(t)}
                            {dated(t)}
                            {section_aa(t, then_alt, now_alt)}
                            {kept(t)}
                            {end(t)}
                        </div>
                    </div>

                    <div class="rp-controls">
                        {control(t.s("house.prev", "Back along the rail"), "rp-ctl-arrow rp-ctl-back")}
                        {control(t.s("house.next", "Forward along the rail"), "rp-ctl-arrow")}
                    </div>
                    <div class="rp-prog" aria-hidden="true">
                        <span>
                            <svg viewBox="0 0 1000 10" preserveAspectRatio="none" focusable="false"><path d=line></path></svg>
                        </span>
                    </div>
                </div>
            </div>
        </div>
    }
}
