//! `/rebar-rutabaga/private-dining` (`PrivateDiningPage.tsx`, `private-copy.ts`): a banquet painting round the table
//! drawn from above. The server draws it for eight in the pattern shop; `browser/private_dining.rs` lays it again for
//! the room, number and occasion chosen, from the `<template data-rpd-state>` of each choice at the foot of the page.

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use super::menu::words::course_text;
use crate::data::dining::{
    DEPOSIT_SEK, DiningMode, SHOP_TABLE, SVG_H, SVG_W, candles_for, deposit_sek, hall_tables, places_for, total_sek,
};
use crate::data::menu::COURSES;
use crate::data::private_table::{OCCASIONS, SeatingPlan, deposit_share, menu_card, seating_plan};
use crate::organic::{
    Arrow as ArrowLine, Blob, Jitter, Poly, Ribbon, Scribble, Splat, Star, Torn, Wobble, arrow_path, blob_path,
    jitter_polygon_css, js_round, polygon_css, ribbon_path, rng, scribble_path, splat_css, starburst_css,
    starburst_path, tape_css, torn_rect_path, wobble_line,
};
use crate::shell::kronor;

const MAIL: &str = "bord@rebarochrutabaga.se";
/// The shop table fills its plate: the viewBox is cut to the table, its places and the ruler.
const SHOP_VIEW: &str = "30 100 660 236";
const DIR: &str = "/rebar-rutabaga/collage/private";

// ── words ────────────────────────────────────────────────────────────────

fn caption(t: T, name: &str) -> Option<&'static str> {
    Some(match name {
        "hals" => t.s("private.max.capHals", "Dirck Hals, A Banquet, 1628."),
        "deheem" => t.s("private.max.capDeheem", "Jan Davidsz de Heem, Still Life, a Banqueting Scene, about 1640."),
        "flegel" => t.s("private.max.capFlegel", "Georg Flegel, Still Life, about 1625 to 1630."),
        "meissonnier" => {
            t.s("private.max.capMeissonnier", "Juste-Aurèle Meissonnier, a centrepiece and tureen, engraved 1746.")
        }
        "auguste" => t.s("private.max.capAuguste", "Henri Auguste, design for a covered tureen, about 1770 to 1800."),
        "boyvin" => t.s("private.max.capBoyvin", "René Boyvin, a salt cellar with Neptune, engraving."),
        "strada" => t.s("private.max.capStrada", "Ottavio Strada, design for a salt cellar and a tazza."),
        "gumley" => t.s("private.max.capGumley", "John Gumley, gilt chandelier, about 1710 to 1715."),
        "brass" => t.s("private.max.capBrass", "A Netherlandish brass chandelier, second half of the 1600s."),
        "festoon" => t.s("private.max.capFestoon", "René Boyvin, a festoon of flowers."),
        "eagle" => t.s("private.max.capEagle", "An eagle on a festoon of flowers, printed sheet, about 1800."),
        "peacock" => t.s("private.max.capPeacock", "Meissen porcelain peacock, 1741."),
        "pineapple" => t.s("private.max.capPineapple", "Caspar Beutmüller the Younger, pineapple cup, 1600s."),
        "horn" => t.s("private.max.capHorn", "A Danish drinking horn, 1800s, after one of the 1400s."),
        "flame" => t.s(
            "private.max.capFlame",
            "A candle flame in normal gravity, and one in microgravity burning as a dim blue dome. NASA Glenn.",
        ),
        "harbour" => t.s("private.max.capHarbour", "Harbour of Göteborg from Hinriksberg, stereograph, 1905."),
        "toast" => t.s(
            "private.max.capToast",
            "“A health to the traveller”, Hinriksberg over Göteborg harbour, stereograph, 1905.",
        ),
        "lobster" => t.s("private.max.capLobster", "Bronze lobster, Padua, about 1500 to 1550."),
        "tulips" => t.s("private.max.capTulips", "Jacob Marrel, four tulips, about 1635 to 1645."),
        "fireworks" => t.s("private.max.capFireworks", "Fireworks over Nuremberg, 1659, engraving."),
        "rose" => {
            t.s("private.max.capRose", "Pierre-Joseph Redouté, the Frankfurt rose, from Les Roses, 1817 to 1824.")
        }
        "candlesticks" => {
            t.s("private.max.capCandlesticks", "Juste-Aurèle Meissonnier, a pair of candlesticks, about 1740.")
        }
        "snyders" => t.s(
            "private.max.capSnyders",
            "Frans Snyders, still life with game, fruit and vegetables in a market, 1614.",
        ),
        "diningroom" => t.s(
            "private.max.capDiningroom",
            "A Thorne miniature room, an English dining room of 1770 to 1790, built about 1937.",
        ),
        "oudry" => {
            t.s("private.max.capOudry", "Jean-Baptiste Oudry, still life with a monkey, fruit and flowers, 1724.")
        }
        "moillon" => t.s("private.max.capMoillon", "Louise Moillon, a basket of fruit and a bunch of asparagus, 1630."),
        "partridge" => t.s("private.max.capPartridge", "Meissen partridge tureen, about 1748."),
        "centerpiece" => t.s("private.max.capCenterpiece", "John Bridge, a silver centrepiece, 1824 to 1825."),
        "export" => {
            t.s("private.max.capExport", "A covered tureen made in China for the American market, about 1787 to 1790.")
        }
        "siren" => {
            t.s("private.max.capSiren", "Workshop of Severo da Ravenna, a candelabrum shaped as a siren, about 1520.")
        }
        "boulton" => t.s("private.max.capBoulton", "Matthew Boulton, candelabrum, about 1770."),
        "schongauer" => {
            t.s("private.max.capSchongauer", "Martin Schongauer, a vine ornament with parrots, before 1474.")
        }
        "parrot" => t.s("private.max.capParrot", "Wilhelm Schimmel, a carved parrot, 1870 to 1890."),
        "hurdygurdy" => t.s("private.max.capHurdygurdy", "Cornelis Visscher, The Hurdy-Gurdy Player, 1648 to 1658."),
        "dusart" => t.s("private.max.capDusart", "Cornelis Dusart, a violin player seated in the inn, 1685."),
        "goblet" => t.s("private.max.capGoblet", "A glass goblet, probably Venice, 1550 to 1600."),
        "dice" => t.s("private.max.capDice", "A gaming goblet with glass dice, Bohemia, late 1600s."),
        "shell" => t.s("private.max.capShell", "Rembrandt, The Shell, 1650."),
        "pheasant" => t.s("private.max.capPheasant", "Hiroshige, a golden pheasant in snow, about 1840."),
        "fishmarket" => t.s("private.max.capFishmarket", "The fish market, Göteborg, stereograph, 1901."),
        "square" => t.s("private.max.capSquare", "Gustav Adolfs torg, Göteborg, stereograph, 1901."),
        "market" => t.s("private.max.capMarket", "The central market at Göteborg, stereograph, 1906."),
        "crayfish" => t.s("private.max.capCrayfish", "A Moche crayfish ornament, 500s to 600s."),
        "punch" => t.s("private.max.capPunch", "Adrian Bancker, punch bowl, about 1750."),
        "dietzsch" => {
            t.s("private.max.capDietzsch", "Barbara Regina Dietzsch, a tulip, a tiger moth and a beetle, about 1750.")
        }
        "bosschaert" => {
            t.s("private.max.capBosschaert", "Ambrosius Bosschaert the Elder, flowers in a roemer, about 1620.")
        }
        "peeters" => t.s("private.max.capPeeters", "Clara Peeters, a bouquet of flowers, about 1612."),
        "luster" => t.s("private.max.capLuster", "A Lüsterweibchen, the figure from a horn chandelier, 1500s."),
        "orion" => t.s("private.max.capOrion", "Hubble, a bow shock round a young star in the Orion Nebula, 1999."),
        "orionflame" => t.s("private.max.capOrionflame", "WISE, the Flame Nebula in Orion’s belt, 2010."),
        "moreau" => t.s("private.max.capMoreau", "Jean-Michel Moreau, fireworks of 21 January 1782."),
        "hiroshige" => t.s("private.max.capHiroshige", "Hiroshige, fireworks at Ryōgoku, 1858."),
        "verdure" => t.s("private.max.capVerdure", "Jean Démosthène Dugourc, The Pheasants, about 1799."),
        _ => return None,
    })
}

/// The house's toast for an occasion: its name, the words and what follows them.
fn house_toast(t: T, occasion: &str) -> [&'static str; 3] {
    match occasion {
        "birthday" => [
            t.s("private.max.occBirthday", "A birthday"),
            t.s(
                "private.max.toastBirthday",
                "To one more year at the table, and to a cook who will never ask your age. Skål.",
            ),
            t.s("private.max.whoBirthday", "The pastry cook writes the name on the gravel course in burnt sugar."),
        ],
        "wedding" => [
            t.s("private.max.occWedding", "A wedding"),
            t.s("private.max.toastWedding", "To the two of you, and to every dinner after this one. Skål."),
            t.s("private.max.whoWedding", "The pair sit at the middle of the long side, under the brightest candle."),
        ],
        "company" => [
            t.s("private.max.occCompany", "A company dinner"),
            t.s(
                "private.max.toastCompany",
                "To the work that brought us here, and to leaving it at the door tonight. Skål.",
            ),
            t.s("private.max.whoCompany", "No slides and no screen. The room has no socket on the table side."),
        ],
        _ => [
            t.s("private.max.occFarewell", "A farewell"),
            t.s(
                "private.max.toastFarewell",
                "To the one who is leaving, and to the chair we keep for the return. Skål.",
            ),
            t.s("private.max.whoFarewell", "The guest of honour leaves with the menu card, signed by the brigade."),
        ],
    }
}

/// `encodeURIComponent`.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

// ── shapes ───────────────────────────────────────────────────────────────

fn jitter(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, t: 0.0 })
}

fn poly(seed: u32, roughness: f64, spikes: f64) -> String {
    polygon_css(Poly { seed, roughness, spikes, ..Default::default() })
}

fn burst(seed: u32, rays: usize, inner: f64, jitter: f64) -> String {
    starburst_css(Star { seed, rays, inner, jitter, ..Default::default() })
}

fn blob(seed: u32, cx: f64, cy: f64, r: f64, roughness: f64, spikes: f64, points: usize, aspect: f64) -> String {
    blob_path(Blob { seed, cx, cy, r, roughness, spikes, points, aspect, t: 0.0 })
}

fn line(seed: u32, x1: f64, y1: f64, x2: f64, y2: f64, amp: f64, step: f64) -> String {
    wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: Some(step), t: 0.0 })
}

/// A field's torn outline on paper, for a decorative child.
fn field(seed: u32, tear: f64, paper: &str) -> impl IntoView + use<> {
    view! {
        <span aria-hidden="true" class=format!("rpd-field rpd-paper-{paper} ") style=format!("clip-path:{}", jitter(seed, tear, 20))></span>
    }
}

fn tape(seed: u32, class: &str) -> impl IntoView + use<> {
    view! { <span aria-hidden="true" class=format!("rpd-tape {class}") style=format!("clip-path:{}", tape_css(seed))></span> }
}

fn splash(seed: u32, splat: bool, class: &str) -> impl IntoView + use<> {
    let clip = if splat {
        splat_css(Splat { seed, fingers: 7 + (seed % 4) as usize, ..Default::default() })
    } else {
        burst(seed, 13 + (seed % 7) as usize, 0.6, 0.3)
    };
    view! { <span aria-hidden="true" class=format!("rpd-splash {class}") style=format!("clip-path:{clip}")></span> }
}

// ── pictures ─────────────────────────────────────────────────────────────

/// Each picture: its two output widths, the height of the larger, and whether it already floats free (alpha).
fn pic(name: &str) -> (u32, u32, u32, bool) {
    match name {
        "auguste" => (350, 700, 487, true),
        "bnapkin" => (400, 800, 948, false),
        "bosschaert" => (250, 500, 726, false),
        "coin" => (180, 360, 152, true),
        "boulton" => (180, 360, 284, true),
        "boyvin" => (230, 460, 682, true),
        "brass" => (300, 600, 680, true),
        "candlesticks" => (260, 520, 414, true),
        "centerpiece" => (180, 360, 344, true),
        "crayfish" => (180, 360, 240, true),
        "deheem" => (410, 820, 536, false),
        "dice" => (180, 360, 497, true),
        "dietzsch" => (250, 500, 683, false),
        "diningroom" => (600, 1200, 738, false),
        "dusart" => (250, 500, 538, true),
        "eagle" => (400, 800, 431, false),
        "export" => (180, 360, 235, true),
        "festoon" => (150, 300, 761, true),
        "fireworks" => (400, 800, 287, true),
        "fishmarket" => (240, 480, 429, false),
        "flame" => (280, 560, 354, false),
        "flegel" => (300, 600, 442, false),
        "garthwaite" => (215, 430, 727, false),
        "goblet" => (180, 360, 490, false),
        "grapes" => (120, 240, 512, false),
        "gumley" => (300, 600, 685, true),
        "hals" => (450, 900, 566, false),
        "harbour" => (240, 480, 442, false),
        "hiroshige" => (300, 600, 599, false),
        "horn" => (280, 560, 244, true),
        "key" => (120, 240, 366, true),
        "ladle" => (150, 300, 303, true),
        "hurdygurdy" => (250, 500, 578, false),
        "linen" => (400, 800, 1083, false),
        "lobster" => (300, 600, 390, true),
        "luster" => (180, 360, 544, true),
        "lute" => (190, 380, 506, true),
        "market" => (240, 480, 420, false),
        "meissonnier" => (350, 700, 684, true),
        "moillon" => (300, 600, 448, false),
        "moreau" => (350, 700, 417, false),
        "napkin" => (450, 900, 997, false),
        "nautilus" => (180, 360, 470, true),
        "orion" => (500, 1000, 833, false),
        "orionflame" => (300, 600, 588, false),
        "oudry" => (300, 600, 582, false),
        "parrot" => (180, 360, 518, true),
        "partridge" => (180, 360, 317, true),
        "peacock" => (260, 520, 581, true),
        "peeters" => (250, 500, 608, false),
        "pheasant" => (250, 500, 719, false),
        "pineapple" => (150, 300, 688, true),
        "punch" => (180, 360, 200, false),
        "purse" => (150, 300, 398, true),
        "rose" => (230, 460, 637, true),
        "salt" => (180, 360, 268, true),
        "schongauer" => (300, 600, 402, true),
        "senses" => (450, 900, 812, false),
        "shell" => (250, 500, 342, true),
        "siren" => (180, 360, 469, true),
        "snyders" => (600, 1200, 785, false),
        "square" => (240, 480, 429, false),
        "strada" => (210, 420, 682, true),
        "toast" => (240, 480, 430, false),
        "tulips" => (260, 520, 708, true),
        "tulipvase" => (180, 360, 452, true),
        "verdure" => (150, 300, 856, false),
        _ => (0, 0, 0, true),
    }
}

/// A picture's place in its section: `[x, y, w]` in per cent and vw, then the same on a phone.
struct Spot {
    n: &'static str,
    at: [f64; 3],
    phone: [f64; 3],
    r: f64,
    d: u8,
    m: &'static str,
    cap: bool,
    eager: bool,
}

#[allow(clippy::too_many_arguments)]
const fn spot(
    n: &'static str,
    at: [f64; 3],
    phone: [f64; 3],
    r: f64,
    d: u8,
    m: &'static str,
    cap: bool,
    eager: bool,
) -> Spot {
    Spot { n, at, phone, r, d, m, cap, eager }
}

const HEAD: [Spot; 9] = [
    spot("eagle", [-2.0, -1.0, 46.0], [-3.0, 0.0, 90.0], -2.0, 1, "sway", true, true),
    spot("gumley", [54.0, -2.0, 15.0], [66.0, 0.0, 34.0], 0.0, 2, "swing", true, true),
    spot("hals", [59.0, 30.0, 34.0], [16.0, 72.0, 80.0], 4.0, 3, "drift", true, true),
    spot("brass", [84.0, -3.0, 14.0], [2.0, 56.0, 30.0], 0.0, 1, "swing", true, false),
    spot("luster", [41.0, 2.0, 7.0], [80.0, 46.0, 16.0], 0.0, 2, "swing", true, false),
    spot("festoon", [-1.0, 16.0, 7.0], [-2.0, 50.0, 13.0], 0.0, 2, "hang", true, false),
    spot("fireworks", [46.0, 74.0, 30.0], [-2.0, 55.0, 70.0], -3.0, 4, "drift", true, false),
    spot("moreau", [78.0, 72.0, 22.0], [36.0, 60.0, 50.0], 6.0, 2, "bob", true, false),
    spot("hiroshige", [2.0, 70.0, 15.0], [60.0, 88.0, 40.0], -8.0, 3, "drift", true, false),
];
const SPLIT: [Spot; 5] = [
    spot("peacock", [44.0, -4.0, 15.0], [58.0, -1.0, 40.0], 0.0, 2, "bob", true, false),
    spot("flegel", [-3.0, 74.0, 20.0], [-6.0, 47.0, 52.0], -5.0, 1, "drift", true, false),
    spot("oudry", [86.0, 2.0, 15.0], [66.0, 40.0, 36.0], 7.0, 3, "drift", true, false),
    spot("moillon", [34.0, 82.0, 19.0], [50.0, 86.0, 50.0], 3.0, 2, "bob", true, false),
    spot("rose", [92.0, 52.0, 10.0], [76.0, 64.0, 26.0], 0.0, 2, "sway", true, false),
];
const SPLIT_FORE: [Spot; 4] = [
    spot("pineapple", [40.0, 28.0, 5.0], [88.0, 22.0, 12.0], 0.0, 3, "sway", true, false),
    spot("partridge", [2.0, 2.0, 10.0], [2.0, 21.0, 28.0], 0.0, 2, "bob", false, false),
    spot("salt", [50.0, 60.0, 7.0], [70.0, 54.0, 24.0], -6.0, 3, "drift", false, false),
    spot("boulton", [80.0, 88.0, 11.0], [4.0, 80.0, 30.0], 0.0, 2, "swing", true, false),
];
const FEAST: [Spot; 9] = [
    spot("deheem", [58.0, -3.0, 30.0], [30.0, 0.0, 72.0], 3.0, 1, "drift", true, false),
    spot("tulips", [-2.0, 4.0, 12.0], [-4.0, 2.0, 30.0], 0.0, 2, "sway", true, false),
    spot("meissonnier", [40.0, 40.0, 16.0], [58.0, 30.0, 44.0], 0.0, 2, "bob", true, false),
    spot("auguste", [76.0, 50.0, 20.0], [-6.0, 46.0, 52.0], 0.0, 4, "drift", true, false),
    spot("strada", [90.0, 22.0, 9.0], [80.0, 16.0, 22.0], 0.0, 1, "sway", true, false),
    spot("boyvin", [2.0, 56.0, 10.0], [72.0, 58.0, 26.0], 0.0, 3, "bob", true, false),
    spot("bosschaert", [20.0, 82.0, 12.0], [-3.0, 70.0, 34.0], -4.0, 2, "sway", true, false),
    spot("peeters", [84.0, 78.0, 13.0], [64.0, 82.0, 36.0], 5.0, 1, "drift", true, false),
    spot("dietzsch", [48.0, 86.0, 11.0], [30.0, 92.0, 30.0], -3.0, 3, "bob", true, false),
];
const FEAST_FORE: [Spot; 5] = [
    spot("crayfish", [33.0, 2.0, 9.0], [4.0, 24.0, 24.0], 20.0, 3, "crawl", true, false),
    spot("export", [52.5, 74.0, 7.5], [66.0, 44.0, 28.0], 0.0, 2, "bob", true, false),
    spot("centerpiece", [1.0, 38.0, 8.0], [2.0, 62.0, 26.0], 0.0, 3, "drift", true, false),
    spot("nautilus", [92.0, 62.0, 7.0], [82.0, 74.0, 18.0], 0.0, 2, "sway", false, false),
    spot("tulipvase", [64.0, 92.0, 7.0], [8.0, 96.0, 18.0], 0.0, 3, "bob", false, false),
];
const TOAST: [Spot; 10] = [
    spot("toast", [60.0, 2.0, 20.0], [38.0, 0.0, 58.0], 4.0, 2, "drift", true, false),
    spot("harbour", [82.0, 14.0, 17.0], [-4.0, 4.0, 44.0], -5.0, 1, "bob", true, false),
    spot("fishmarket", [-2.0, 2.0, 16.0], [60.0, 24.0, 42.0], 6.0, 3, "drift", true, false),
    spot("square", [26.0, 56.0, 14.0], [-4.0, 42.0, 40.0], -4.0, 2, "bob", true, false),
    spot("market", [82.0, 56.0, 16.0], [62.0, 56.0, 42.0], 3.0, 1, "drift", true, false),
    spot("hurdygurdy", [2.0, 40.0, 12.0], [2.0, 70.0, 34.0], -3.0, 2, "sway", true, false),
    spot("dusart", [46.0, 80.0, 15.0], [60.0, 78.0, 40.0], 5.0, 3, "drift", true, false),
    spot("flame", [64.0, 40.0, 15.0], [30.0, 34.0, 42.0], -6.0, 4, "bob", true, false),
    spot("orionflame", [6.0, 80.0, 14.0], [30.0, 90.0, 40.0], 4.0, 2, "drift", true, false),
    spot("pheasant", [90.0, 74.0, 10.0], [74.0, 92.0, 26.0], 0.0, 1, "sway", true, false),
];
const TOAST_FORE: [Spot; 4] = [
    spot("horn", [40.0, 38.0, 14.0], [2.0, 30.0, 40.0], -12.0, 1, "sway", true, false),
    spot("lute", [92.0, 40.0, 7.0], [84.0, 44.0, 16.0], 10.0, 2, "swing", false, false),
    spot("goblet", [1.0, 56.0, 6.0], [84.0, 12.0, 16.0], 0.0, 3, "bob", true, false),
    spot("punch", [30.0, 80.0, 9.0], [6.0, 58.0, 26.0], 0.0, 2, "drift", true, false),
];
const ASK: [Spot; 5] = [
    spot("shell", [70.0, 2.0, 20.0], [40.0, 0.0, 56.0], -6.0, 2, "drift", true, false),
    spot("siren", [-1.0, 4.0, 9.0], [-2.0, 4.0, 24.0], 0.0, 1, "swing", true, false),
    spot("candlesticks", [82.0, 56.0, 15.0], [56.0, 66.0, 42.0], 0.0, 2, "bob", true, false),
    spot("verdure", [92.0, 10.0, 6.0], [86.0, 26.0, 13.0], 0.0, 1, "hang", true, false),
    spot("schongauer", [28.0, 76.0, 22.0], [-6.0, 82.0, 60.0], 4.0, 3, "drift", true, false),
];
const ASK_FORE: [Spot; 3] = [
    spot("parrot", [50.0, -3.0, 7.0], [80.0, 44.0, 18.0], 0.0, 3, "sway", true, false),
    spot("dice", [4.0, 64.0, 6.0], [4.0, 52.0, 16.0], -8.0, 2, "bob", true, false),
    spot("lobster", [60.0, 88.0, 14.0], [50.0, 94.0, 40.0], 8.0, 3, "crawl", true, false),
];

fn img(name: &'static str, seed: u32, eager: bool, sizes: String) -> impl IntoView + use<> {
    let (w0, w1, h, cut) = pic(name);
    let mask = (!cut).then(|| format!("clip-path:{}", poly(seed, 0.26, 0.07)));
    // Their small files come out with a dark box round the object, so these are served at their large width only.
    let large = matches!(name, "dice" | "partridge" | "purse");
    view! {
        <img
            src=format!("{DIR}/{name}-{}.webp", if large { w1 } else { w0 })
            srcset=(!large).then(|| format!("{DIR}/{name}-{w0}.webp {w0}w, {DIR}/{name}-{w1}.webp {w1}w"))
            sizes=sizes
            width=w1
            height=h
            alt=""
            loading=if eager { "eager" } else { "lazy" }
            decoding="async"
            style=mask
        />
    }
}

fn layer(t: T, spots: &'static [Spot], seed: u32, class: &str) -> impl IntoView + use<> {
    let pictures = spots
        .iter()
        .zip(0_u32..)
        .map(|(s, i)| {
            let style = format!(
                "--x:{}%;--y:{}%;--w:{};--mx:{}%;--my:{}%;--mw:{};--r:{}deg;--k:{i};--cs:{};--mcs:{}",
                s.at[0],
                s.at[1],
                s.at[2],
                s.phone[0],
                s.phone[1],
                s.phone[2],
                s.r,
                u8::from(s.at[0] > 60.0),
                u8::from(s.phone[0] > 55.0),
            );
            let class = format!("rpd-pic rpd-depth-{} rpd-m-{}", s.d, s.m);
            let sizes = format!("(max-width: 800px) {}vw, {}vw", s.phone[2], s.at[2]);
            let seed = seed + i * 7;
            match caption(t, s.n).filter(|_| s.cap) {
                Some(words) => view! {
                    <figure class=class style=style data-pic=s.n>
                        <span class="rpd-pic-move" aria-hidden="true">{img(s.n, seed, s.eager, sizes)}</span>
                        <figcaption class="rpd-cap">
                            {field(seed + 900, 2.6, if i % 2 == 1 { "senses" } else { "napkin" })}
                            <span>{words}</span>
                        </figcaption>
                    </figure>
                }
                .into_any(),
                None => view! {
                    <span class=class style=style data-pic=s.n aria-hidden="true">
                        <span class="rpd-pic-move">{img(s.n, seed, s.eager, sizes)}</span>
                    </span>
                }
                .into_any(),
            }
        })
        .collect::<Vec<_>>();
    view! { <div class=format!("rpd-layer {class}")>{pictures}</div> }
}

/// Outlines for the ground pieces, written once on the page root.
fn ground_vars() -> String {
    (0..6_u32)
        .map(|i| {
            let shape = if i % 2 == 0 {
                jitter(6100 + i * 13, 3.6 + f64::from(i) * 0.7, 15)
            } else {
                poly(6100 + i * 13, 0.15, 0.05)
            };
            format!("--pg{i}:{shape}")
        })
        .collect::<Vec<_>>()
        .join(";")
}

struct Piece {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rot: f64,
    shape: u32,
    pos: String,
    flip: bool,
}

/// Where a ground's three pieces lie, drawn from the section's seed.
fn ground_pieces(seed: u32) -> [Piece; 3] {
    let mut r = rng(seed);
    fn lean(r: &mut crate::organic::Rng) -> f64 {
        let a = 3.0 + r.next() * 3.0;
        js_round(if r.next() < 0.5 { -a } else { a } * 10.0) / 10.0
    }
    let f = |n: f64| js_round(n * 10.0) / 10.0;
    let side = r.next() < 0.5;
    let w0 = 92.0 + r.next() * 30.0;
    let w1 = 66.0 + r.next() * 26.0;
    let w2 = 74.0 + r.next() * 30.0;
    let h0 = 66.0 + r.next() * 14.0;
    let h1 = 50.0 + r.next() * 14.0;
    let h2 = 58.0 + r.next() * 14.0;
    let k = seed % 3;
    let first = {
        let x = f(if side { -4.0 - r.next() * 16.0 } else { 100.0 - w0 + 4.0 + r.next() * 16.0 });
        let y = f(-12.0 + r.next() * 4.0);
        let rot = lean(&mut r);
        let px = js_round(r.next() * 100.0);
        let py = js_round(70.0 + r.next() * 30.0);
        Piece { x, y, w: f(w0), h: f(h0), rot, shape: 2 * k, pos: format!("{px}% {py}%"), flip: false }
    };
    let second = {
        let x = f(if side { -12.0 + r.next() * 14.0 } else { 100.0 - w1 - 2.0 + r.next() * 14.0 });
        let y = f(38.0 + r.next() * 12.0);
        let rot = lean(&mut r);
        let px = js_round(r.next() * 100.0);
        let py = js_round(r.next() * 100.0);
        Piece { x, y, w: f(w1), h: f(h1), rot, shape: 2 * k + 1, pos: format!("{px}% {py}%"), flip: true }
    };
    let third = {
        let x = f(if side { 100.0 - w2 + 4.0 + r.next() * 16.0 } else { -4.0 - r.next() * 16.0 });
        let y = f(100.0 - h2 + 1.0 + r.next() * 7.0);
        let rot = lean(&mut r);
        let px = js_round(r.next() * 100.0);
        let py = js_round(r.next() * 100.0);
        let flip = r.next() < 0.4;
        Piece { x, y, w: f(w2), h: f(h2), rot, shape: (2 * k + 2) % 6, pos: format!("{px}% {py}%"), flip }
    };
    [first, second, third]
}

/// A section's ground: three overlapping torn pieces of one large toned picture.
fn ground(name: &'static str, seed: u32, eager: bool) -> impl IntoView + use<> {
    let (w0, w1, h, _) = pic(name);
    let pieces = ground_pieces(seed)
        .into_iter()
        .map(|g| {
            view! {
                <img
                    class=if g.flip { "rpd-gpiece rpd-gpiece-flip" } else { "rpd-gpiece" }
                    style=format!(
                        "inset-inline-start:{}%;inset-block-start:{}%;inline-size:{}%;block-size:{}%;object-position:{};rotate:{}deg;clip-path:var(--pg{})",
                        g.x, g.y, g.w, g.h, g.pos, g.rot, g.shape,
                    )
                    src=format!("{DIR}/{name}-{w0}.webp")
                    srcset=format!("{DIR}/{name}-{w0}.webp {w0}w, {DIR}/{name}-{w1}.webp {w1}w")
                    sizes="100vw"
                    width=w1
                    height=h
                    alt=""
                    loading=if eager { "eager" } else { "lazy" }
                    decoding="async"
                />
            }
        })
        .collect::<Vec<_>>();
    view! {
        <span class=format!("rpd-ground rpd-ground-{name}") aria-hidden="true">
            <span class="rpd-gframe">{pieces}</span>
        </span>
    }
}

/// A strip of small cut-outs down a slip's edge.
fn margin(names: &[&'static str], seed: u32, class: &str) -> impl IntoView + use<> {
    let pictures = names
        .iter()
        .zip(0_u32..)
        .map(|(n, i)| {
            view! {
                <span class=format!("rpd-margin-pic rpd-margin-{i}")>
                    {img(n, seed + i * 5, false, "(max-width: 800px) 72px, 96px".to_owned())}
                </span>
            }
        })
        .collect::<Vec<_>>();
    view! { <span class=format!("rpd-margin {class}") aria-hidden="true">{pictures}</span> }
}

/// Translucent blobs of clashing colour over a section's ground: `(seed, cx, cy, r, aspect, fill)`.
fn slabs(list: &[(u32, f64, f64, f64, f64, &'static str)]) -> impl IntoView + use<> {
    let paths = list
        .iter()
        .map(|&(seed, cx, cy, r, aspect, fill)| {
            view! { <path class=format!("rpd-slab rpd-f-{fill}") d=blob(seed, cx, cy, r, 0.3, 0.04, 110, aspect)></path> }
        })
        .collect::<Vec<_>>();
    view! {
        <span class="rpd-slabs-wrap" aria-hidden="true">
            <svg class="rpd-slabs" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                {paths}
            </svg>
        </span>
    }
}

const GARLAND_FILLS: [&str; 11] =
    ["forest", "rose", "saffron", "cherry", "lime", "peacock", "magenta", "forest", "tangerine", "turquoise", "violet"];

/// A festoon hung across a seam.
fn garland(seed: u32, class: &str) -> impl IntoView + use<> {
    let points: Vec<(f64, f64)> = (0..=24)
        .map(|i| {
            let f = f64::from(i) / 24.0;
            (f * 1000.0, 18.0 + (f * std::f64::consts::PI * 2.0).sin().abs() * 62.0)
        })
        .collect();
    let cord: String =
        points.windows(2).zip(1_u32..).map(|(w, i)| line(seed + i, w[0].0, w[0].1, w[1].0, w[1].1, 2.5, 6.0)).collect();
    let buds = points[1..24]
        .iter()
        .zip(0_u32..)
        .map(|(&(x, y), i)| {
            let r = f64::from(9 + ((seed * 7 + i * 13) % 11));
            let d = if (i + seed).is_multiple_of(5) {
                starburst_path(Star {
                    seed: seed * 31 + i,
                    cx: x,
                    cy: y + 4.0,
                    r: r * 1.3,
                    rays: 9 + (i % 5) as usize,
                    inner: 0.5,
                    ..Default::default()
                })
            } else {
                blob(
                    seed * 31 + i,
                    x + f64::from((i * 17) % 9) - 4.0,
                    y + 4.0 + f64::from((i * 11) % 7),
                    r,
                    0.34,
                    0.12,
                    120,
                    1.0 + f64::from((i * 5) % 4) * 0.18,
                )
            };
            let fill = GARLAND_FILLS[(i + seed) as usize % GARLAND_FILLS.len()];
            view! { <path class=format!("rpd-bud rpd-f-{fill}") d=d></path> }
        })
        .collect::<Vec<_>>();
    view! {
        <span class=format!("rpd-garland rpd-garland-sway {class}") aria-hidden="true">
            <svg class="rpd-garland-svg" viewBox="0 0 1000 110" preserveAspectRatio="none" focusable="false">
                <path class="rpd-cord" d=cord></path>
                {buds}
            </svg>
        </span>
    }
}

/// Words set along a wobbling path: selectable, read in order.
fn path_words(seed: u32, id: &'static str, class: &'static str, words: &'static str) -> impl IntoView {
    let points: Vec<(f64, f64)> = (0..9)
        .map(|i| (10.0 + f64::from(i) * 72.5, 52.0 + (f64::from(i) * 1.3 + f64::from(seed)).sin() * 16.0))
        .collect();
    let mut d = String::new();
    for (w, i) in points.windows(2).zip(1_u32..) {
        let part = line(seed + i, w[0].0, w[0].1, w[1].0, w[1].1, 2.0, 6.0);
        // Each stretch after the first carries on from where the last one ended.
        match part.find('L').filter(|_| i > 1) {
            Some(at) => d.push_str(&part[at..]),
            None => d.push_str(&part),
        }
    }
    view! {
        <svg class=class viewBox="0 0 600 90" focusable="false">
            <path id=id d=d class="rpd-pathline"></path>
            <text>
                <textPath href=format!("#{id}") startOffset="2%">{words}</textPath>
            </text>
        </svg>
    }
}

/// A hand-drawn arrow from a margin note to what it is about.
fn arrow(seed: u32, flip: bool, class: String) -> impl IntoView {
    let d = arrow_path(ArrowLine {
        seed,
        x1: if flip { 110.0 } else { 10.0 },
        y1: 12.0,
        x2: if flip { 14.0 } else { 106.0 },
        y2: 52.0,
        w: 4.5,
        head: 3.0,
    });
    view! {
        <svg class=format!("rpd-arrow {class}") viewBox="0 0 120 64" aria-hidden="true" focusable="false">
            <path d=d></path>
        </svg>
    }
}

// ── the table seen from above ────────────────────────────────────────────

fn shop_top() -> String {
    torn_rect_path(Torn { seed: 6001, w: SHOP_TABLE.w, h: SHOP_TABLE.h, tear: Some(7.0), per_side: 70, t: 0.0 })
}

fn tablescape(t: T, state: &State) -> impl IntoView + use<> {
    let shop = state.mode == DiningMode::Patterns;
    let scale = if shop { 1.15 } else { 0.62 };
    let floor = blob(6400, SVG_W / 2.0, SVG_H / 2.0, 178.0, 0.12, 0.04, 220, 2.15);
    let middle = SHOP_TABLE.y + SHOP_TABLE.h / 2.0;
    let runner = ribbon_path(Ribbon {
        seed: 6200,
        x1: SHOP_TABLE.x + 18.0,
        y1: middle,
        x2: SHOP_TABLE.x + SHOP_TABLE.w - 18.0,
        y2: middle,
        w: 26.0,
        amp: Some(5.0),
        t: 0.0,
    });
    let (left, right, foot) = (SHOP_TABLE.x, SHOP_TABLE.x + SHOP_TABLE.w, SHOP_TABLE.y + SHOP_TABLE.h);
    let ruler = line(6300, left, foot + 34.0, right, foot + 34.0, 2.4, 8.0)
        + &line(6301, left, foot + 26.0, left, foot + 42.0, 1.0, 2.0)
        + &line(6302, right, foot + 26.0, right, foot + 42.0, 1.0, 2.0);
    let hall = hall_tables()
        .into_iter()
        .zip(0_u32..)
        .map(|(tb, i)| {
            let d =
                torn_rect_path(Torn { seed: 6100 + i * 13, w: tb.w, h: tb.h, tear: Some(4.5), per_side: 42, t: 0.0 });
            view! { <path class="rpd-top" transform=format!("translate({} {})", tb.x, tb.y) d=d></path> }
        })
        .collect::<Vec<_>>();
    let places = places_for(state.mode, state.guests)
        .into_iter()
        .zip(0_u32..)
        .map(|(p, i)| {
            // One setting per index: a lumpy charger and dish, a wobbling glass and two bent pieces of cutlery
            // (`browser/private_dining.rs` draws the same ones for the places it adds).
            let glass_y = if p.side < 0 { -3.0 } else { 3.0 };
            let cutlery = line(4500 + i, -28.0, -15.0, -28.0, 15.0, 1.6, 2.0)
                + &line(4600 + i, 28.0, -17.0, 28.0, 17.0, 1.6, 2.0);
            view! {
                <g class="rp-place" style=format!("transform:translate({}px, {}px) scale({scale});--i:{i}", p.x, p.y)>
                    <g class="rpd-land">
                        <g class="rp-place-in">
                            <path d=blob(3000 + i * 7, 0.0, 0.0, 17.7, 0.24, 0.08, 96, 1.0) class="rp-charger"></path>
                            <path d=blob(3500 + i * 11, 0.0, 0.0, 11.5, 0.3, 0.06, 96, 1.08) class="rp-dish"></path>
                            <path d=blob(4000 + i * 5, 38.0, glass_y, 5.5, 0.32, 0.12, 96, 1.0) class="rp-glass"></path>
                            <path d=cutlery class="rp-cutlery"></path>
                        </g>
                    </g>
                </g>
            }
        })
        .collect::<Vec<_>>();
    let candles = candles_for(state.mode, state.guests)
        .into_iter()
        .zip(0_u32..)
        .map(|((x, y), j)| {
            view! {
                <g class="rp-candle" style=format!("transform:translate({x}px, {y}px);--i:{j}")>
                    <path d=blob(5000 + j * 3, 0.0, -2.0, 13.0, 0.34, 0.1, 96, 1.0) class="rp-halo"></path>
                    <path d=blob(5100 + j * 3, 0.0, -2.0, 6.0, 0.3, 0.08, 96, 0.6) class="rp-flame"></path>
                    <path d=line(5200 + j, 0.0, 4.0, 0.0, -1.0, 0.6, 1.0) class="rpd-wick"></path>
                </g>
            }
        })
        .collect::<Vec<_>>();
    let on = |mine: bool| if mine { "true" } else { "false" };
    view! {
        <div class="rpd-scape-stack">
            <svg
                class="rp-scape rr-boil-host"
                viewBox=if shop { SHOP_VIEW.to_owned() } else { format!("0 0 {SVG_W} {SVG_H}") }
                data-mode=state.mode.as_str()
                role="img"
                aria-label=state.label.clone()
            >
                <path class="rpd-floor" d=floor></path>
                <g class="rp-tables" data-on=on(shop)>
                    <path class="rpd-top" transform=format!("translate({} {})", SHOP_TABLE.x, SHOP_TABLE.y) d=shop_top()></path>
                    <path class="rpd-runner" d=runner></path>
                </g>
                <g class="rp-tables" data-on=on(!shop)>{hall}</g>
                <g class="rp-ruler" data-on=on(shop) aria-hidden="true">
                    <path d=ruler></path>
                    <text x=SVG_W / 2.0 y=foot + 58.0 text-anchor="middle">{t.s("private.scapeLength", "5.4 m")}</text>
                </g>
                {places}
                {candles}
            </svg>
        </div>
    }
}

// ── what a choice says ───────────────────────────────────────────────────

/// Everything that follows from the room and the number of guests.
struct State {
    mode: DiningMode,
    guests: i64,
    label: String,
    total_label: String,
    total: String,
    deposit: String,
    rule: &'static str,
    seat: String,
    card_title: String,
    facts: [String; 6],
    foot: String,
    share: String,
    mailto: String,
}

fn state(t: T, mode: DiningMode, guests: i64) -> State {
    let shop = mode == DiningMode::Patterns;
    let mode_name =
        if shop { t.s("private.optPatterns", "The pattern shop") } else { t.s("private.optHall", "The whole hall") };
    let candles = candles_for(mode, guests).len();
    let label = if shop {
        t.with(
            "private.scapeLabelShop",
            "The pattern shop seen from above: one steel table, {{n}} places and {{c}} candles.",
            &[("n", &guests), ("c", &candles)],
        )
    } else {
        t.with(
            "private.scapeLabelHall",
            "The hall seen from above: six steel tables, {{n}} places and six candles.",
            &[("n", &guests)],
        )
    };
    let seat = match seating_plan(mode, guests) {
        SeatingPlan::Patterns { north, south, candles } => t.with(
            "private.max.seatShop",
            "{{north}} along the bath side, {{south}} along the template wall, {{c}} candles down the runner. The host takes the end nearest the bath door, so the cooks pass behind nobody.",
            &[("north", &north), ("south", &south), ("c", &candles)],
        ),
        SeatingPlan::Hall { tables, per_table, spare } => {
            let list = per_table.iter().filter(|k| **k > 0).map(i64::to_string).collect::<Vec<_>>().join(", ");
            t.with(
                "private.max.seatHall",
                "{{tables}} of the six tables laid, seating {{list}}. A candle on every table, laid or not, and {{spare}} chairs left by the wall.",
                &[("tables", &tables), ("list", &list), ("spare", &spare)],
            )
        }
    };
    let card = menu_card(guests);
    let share = t.with(
        "private.max.depShare",
        "{{dep}} a guest, about {{pct}} per cent of the menu. For {{n}} guests, {{total}}.",
        &[
            ("dep", &kronor(DEPOSIT_SEK)),
            ("pct", &deposit_share()),
            ("n", &guests),
            ("total", &kronor(deposit_sek(guests))),
        ],
    );
    let vars: [(&str, &dyn std::fmt::Display); 2] = [("mode", &mode_name), ("n", &guests)];
    let mailto = format!(
        "mailto:{MAIL}?subject={}&body={}",
        encode(&t.with("private.mailSubject", "Private dining: {{mode}}, {{n}} guests", &vars)),
        encode(&t.with("private.mailBody", "Room: {{mode}}\nGuests: {{n}}\nDate: \nAllergies: \n", &vars)),
    );
    State {
        mode,
        guests,
        label: label.into_owned(),
        total_label: t.with("private.totalLabel", "Nine courses for {{n}}", &[("n", &guests)]).into_owned(),
        total: kronor(total_sek(guests)),
        deposit: kronor(deposit_sek(guests)),
        rule: if shop {
            t.s("private.ruleShop", "No room fee. Any service night, Wednesday to Saturday.")
        } else {
            t.s("private.ruleHall", "Minimum fourteen. Tuesdays only, from 19:00.")
        },
        seat: seat.into_owned(),
        card_title: t
            .with("private.max.cardTitle", "Printed for {{n}} at {{room}}", &[("n", &guests), ("room", &mode_name)])
            .into_owned(),
        facts: [
            card.plates.to_string(),
            card.pours.to_string(),
            card.rounds.to_string(),
            kronor(card.total),
            kronor(card.with_wine),
            kronor(card.with_juice),
        ],
        foot: t
            .with(
                "private.max.cardFoot",
                "Two carry from the pass, two plates a hand, so each course reaches all {{n}} places in {{r}} trips. The pairings are poured eight times for nine courses.",
                &[("n", &guests), ("r", &card.rounds)],
            )
            .into_owned(),
        share: share.into_owned(),
        mailto,
    }
}

/// Every choice there is, for the script to lay.
fn states(t: T) -> impl IntoView {
    [DiningMode::Patterns, DiningMode::Hall]
        .into_iter()
        .flat_map(|mode| {
            let (min, max) = mode.limits();
            (min..=max).map(move |guests| state(t, mode, guests))
        })
        .map(|s| {
            let places = places_for(s.mode, s.guests)
                .iter()
                .map(|p| format!("{},{},{}", p.x, p.y, p.side))
                .collect::<Vec<_>>()
                .join(";");
            let candles =
                candles_for(s.mode, s.guests).iter().map(|(x, y)| format!("{x},{y}")).collect::<Vec<_>>().join(";");
            let [plates, pours, rounds, menu, wine, juice] = s.facts;
            view! {
                <template
                    data-rpd-state=format!("{}-{}", s.mode.as_str(), s.guests)
                    data-places=places
                    data-candles=candles
                    data-label=s.label
                    data-total-label=s.total_label
                    data-total=s.total
                    data-deposit=s.deposit
                    data-rule=s.rule
                    data-seat=s.seat
                    data-card-title=s.card_title
                    data-plates=plates
                    data-pours=pours
                    data-rounds=rounds
                    data-menu=menu
                    data-wine=wine
                    data-juice=juice
                    data-foot=s.foot
                    data-share=s.share
                    data-mailto=s.mailto
                ></template>
            }
        })
        .collect::<Vec<_>>()
}

// ── the page ─────────────────────────────────────────────────────────────

/// The toast's speech balloon, drawn tail first so the body's fill covers the tail's root.
fn balloon() -> (String, String) {
    let tail = line(132, 140.0, 140.0, 70.0, 216.0, 4.0, 4.0)
        + &line(133, 70.0, 216.0, 190.0, 150.0, 4.0, 4.0).replacen('M', "L", 1)
        + "Z";
    (tail, blob(131, 200.0, 98.0, 92.0, 0.27, 0.1, 180, 2.05))
}

/// A section's top edge, torn.
fn torn_top(seed: u32) -> String {
    let mut r = rng(seed);
    let top = (0..=64_u32)
        .map(|i| {
            let a = r.next() * 26.0;
            let b = f64::from(i % 2) * r.next() * 10.0;
            // `toFixed(1)` takes the larger of two equally near tenths, which `{:.1}` alone does not.
            format!("{:.1}% {:.1}px", js_round(f64::from(i) / 64.0 * 1000.0) / 10.0, 4.0 + a + b)
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("clip-path:polygon({top}, 100% 100%, 0% 100%)")
}

struct Room {
    mode: DiningMode,
    title: &'static str,
    body: &'static str,
    facts: [(&'static str, String); 3],
}

fn rooms(t: T) -> [Room; 2] {
    let guests = t.s("private.guests", "Guests");
    let price = t.s("private.price", "Price");
    let when = t.s("private.when", "When");
    let each = kronor(total_sek(1));
    [
        Room {
            mode: DiningMode::Patterns,
            title: t.s("private.optPatterns", "The pattern shop"),
            body: t.s("private.optPatternsBody", "A room of your own off the hall, among the foundry’s 212 bending templates, with its own door to the bath. Either seating, Wednesday to Saturday."),
            facts: [
                (guests, t.s("private.patternsGuests", "6 to 10").to_owned()),
                (price, t.with("private.patternsPrice", "{{price}} a guest, no room fee", &[("price", &each)]).into_owned()),
                (when, t.s("private.patternsWhen", "Wed–Sat, 17:30 or 20:45").to_owned()),
            ],
        },
        Room {
            mode: DiningMode::Hall,
            title: t.s("private.optHall", "The whole hall"),
            body: t.s("private.optHallBody", "On Tuesdays the room is otherwise dark. Take all twenty-two chairs, one seating from 19:00, with the menu and the pairing the same as on every other night."),
            facts: [
                (guests, t.s("private.hallGuests", "14 to 22").to_owned()),
                (price, t.with("private.hallPrice", "{{price}} a guest, minimum fourteen", &[("price", &each)]).into_owned()),
                (when, t.s("private.hallWhen", "Tuesdays, from 19:00").to_owned()),
            ],
        },
    ]
}

fn head(t: T) -> impl IntoView {
    let title = t.s("private.title", "A room to yourselves.");
    let words: Vec<&str> = title.split(' ').collect();
    let last = words.len().saturating_sub(1);
    let title_words = words
        .into_iter()
        .zip(0_usize..)
        .map(|(w, i)| {
            let style = format!("--i:{i};--rot:{}deg;--dx:{}", (i as i64 * 47) % 23 - 11, (i as i64 * 37) % 13 - 6);
            view! { <span class="rpd-word" style=style>{w.to_owned()}</span>{(i < last).then_some(" ")} }
        })
        .collect::<Vec<_>>();
    let lede = t.s("private.lede", "The same nine courses, the same bath, the same candle, with the door closed. Ten in the pattern shop on any service night, or twenty-two in the hall on a Tuesday.");
    // The lede, broken at its commas and full stops: each fragment is set in its own way.
    let lede_bits = lede
        .split_inclusive([',', '.', ';'])
        .filter(|b| !matches!(*b, "," | "." | ";"))
        .zip(0_u32..)
        .map(|(b, i)| {
            view! {
                <span class=format!("rpd-frag rpd-frag-{}", i % 5)>
                    {field(30 + i, 4.0, if i % 2 == 1 { "senses" } else { "napkin" })}
                    <span>{b.trim()}</span>
                    " "
                </span>
            }
        })
        .collect::<Vec<_>>();
    let ribbon = |_| {
        let items = COURSES
            .iter()
            .map(|c| {
                view! { <span class="rpd-ribbon-item">{course_text(t, c.id).name}" "<span class="rpd-ribbon-mark">"❦"</span>" "</span> }
            })
            .collect::<Vec<_>>();
        view! { <span class="rpd-ribbon-run">{items}</span> }
    };
    let band =
        ribbon_path(Ribbon { seed: 26, x1: -10.0, y1: 30.0, x2: 1010.0, y2: 30.0, w: 46.0, amp: Some(6.0), t: 0.0 });
    view! {
        <header class="rpd-sec rpd-head">
            {ground("diningroom", 11, true)}
            {slabs(&[
                (101, 16.0, 30.0, 22.0, 1.5, "cherry"),
                (102, 88.0, 26.0, 20.0, 1.2, "violet"),
                (103, 62.0, 88.0, 18.0, 1.8, "saffron"),
                (104, 6.0, 90.0, 16.0, 1.3, "lime"),
            ])}
            {layer(t, &HEAD, 10, "rpd-mid")}
            <p class="rpd-letterhead">
                {field(21, 6.0, "senses")}
                <span>{t.s("private.letterhead", "Rebar & Rutabaga · Verkstadsgatan 4 · Göteborg")}</span>
            </p>
            <div class="rpd-title-block">
                <p class="rpd-kicker">{path_words(22, "rpd-kick-path", "rpd-kick-svg", t.s("private.kicker", "Private dining"))}</p>
                <h1 class="rpd-title">
                    {field(23, 3.0, "napkin")}
                    {splash(24, true, "rpd-title-splat")}
                    <span class="rpd-title-words" dir="auto">{title_words}</span>
                </h1>
                <p class="rpd-lede">{lede_bits}</p>
            </div>
            <div class="rpd-ribbon" aria-hidden="true">
                <svg class="rpd-ribbon-shape" viewBox="0 0 1000 60" preserveAspectRatio="none" focusable="false">
                    <path d=band></path>
                </svg>
                <div class="rpd-ribbon-track">{ribbon(0)}{ribbon(1)}</div>
            </div>
        </header>
    }
}

fn split(t: T, now: &State) -> impl IntoView + use<> {
    let (min, max) = now.mode.limits();
    let tag_string = line(49, 0.0, 20.0, 34.0, 52.0, 3.0, 3.0);
    let tag_card = torn_rect_path(Torn { seed: 50, w: 250.0, h: 96.0, tear: Some(4.0), per_side: 40, t: 0.0 });
    let tag_hole = blob(51, 60.0, 54.0, 7.0, 0.3, 0.1, 120, 1.0);
    let laid = t.s("private.laid", "Laid on the table");
    let options = rooms(t)
        .into_iter()
        .zip(0_u32..)
        .map(|(o, k)| {
            let on = o.mode == now.mode;
            let dot = on.then(|| {
                let d = starburst_path(Star { seed: 70 + k, cx: 20.0, cy: 20.0, r: 9.0, rays: 9, inner: 0.5, ..Default::default() });
                view! { <path class="rpd-mark-dot" d=d></path> }
            });
            let stamp = on.then(|| {
                view! {
                    <span class="rp-opt-on rpd-stamp" aria-hidden="true">
                        <span class="rpd-stamp-ring" style=format!("clip-path:{}", burst(80 + k, 22, 0.86, 0.12))></span>
                        <span class="rpd-stamp-words">{laid}</span>
                    </span>
                }
            });
            let facts = o
                .facts
                .into_iter()
                .map(|(key, value)| view! { <span class="rpd-fact"><span class="rp-fk">{key}</span>" "{value}</span> })
                .collect::<Vec<_>>();
            view! {
                <label class=format!("rp-opt rpd-opt-{k}") data-on=if on { "true" } else { "false" }>
                    {field(54 + k * 3, 2.2, "napkin")}
                    <input type="radio" name="rp-room" value=o.mode.as_str() checked=on />
                    <span class="rp-opt-head">
                        <svg class="rp-opt-mark" viewBox="0 0 40 40" aria-hidden="true" focusable="false">
                            <path class="rpd-mark-ring" d=blob(60 + k, 20.0, 20.0, 14.0, 0.26, 0.12, 120, 1.0)></path>
                            {dot}
                        </svg>
                        <span class="rp-opt-title">{o.title}</span>
                    </span>
                    {stamp}
                    <span class="rp-opt-body">{o.body}</span>
                    <span class="rp-opt-facts">{facts}</span>
                </label>
            }
        })
        .collect::<Vec<_>>();
    view! {
        <div class="rpd-sec rp-split" style=torn_top(211)>
            {ground("bnapkin", 24, false)}
            {slabs(&[
                (201, 88.0, 12.0, 18.0, 1.5, "forest"),
                (202, 8.0, 44.0, 16.0, 1.1, "turquoise"),
                (203, 94.0, 72.0, 16.0, 1.3, "cherry"),
                (204, 36.0, 96.0, 18.0, 1.8, "magenta"),
            ])}
            {layer(t, &SPLIT, 200, "rpd-mid")}
            <section class="rp-table-side" aria-label=t.s("private.tableLabel", "The table, laid for your number")>
                <div class="rpd-scape-wrap">
                    {field(41, 2.0, "napkin")}
                    {tape(47, "rpd-tape-a")}
                    {tape(48, "rpd-tape-b")}
                    {tablescape(t, now)}
                </div>
                <div class="rp-stepper" role="group" aria-label=t.s("private.stepperLabel", "Number of guests")>
                    <button type="button" class="rp-step-btn" data-step="-1" disabled={now.guests <= min} aria-label=t.s("private.fewer", "One guest fewer")>
                        <span class="rpd-btn-blob" aria-hidden="true" style=format!("clip-path:{}", burst(42, 15, 0.78, 0.2))></span>
                        <span class="rpd-btn-glyph">"−"</span>
                    </button>
                    <p class="rp-count">
                        {splash(43, true, "rpd-count-splat")}
                        <b><bdi>{now.guests}</bdi></b>
                        <span>{t.s("private.guestsWord", "guests")}</span>
                    </p>
                    <button type="button" class="rp-step-btn" data-step="1" disabled={now.guests >= max} aria-label=t.s("private.more", "One guest more")>
                        <span class="rpd-btn-blob" aria-hidden="true" style=format!("clip-path:{}", burst(44, 17, 0.78, 0.2))></span>
                        <span class="rpd-btn-glyph">"+"</span>
                    </button>
                </div>
                <div class="rp-outputs" aria-live="polite" aria-atomic="true">
                    {field(45, 1.8, "napkin")}
                    <p class="rp-total">
                        <span class="rp-out-k">{now.total_label.clone()}</span>
                        <bdi>{now.total.clone()}</bdi>
                    </p>
                    <p class="rp-out-row">
                        <span>{t.s("private.depositLabel", "Deposit to confirm")}</span>
                        <bdi>{now.deposit.clone()}</bdi>
                    </p>
                    <p class="rp-out-row">
                        <span>{t.s("private.ruleLabel", "The rule")}</span>
                        <span>{now.rule}</span>
                    </p>
                </div>
                <p class="rp-out-small rpd-tag">
                    <svg class="rpd-tag-shape" viewBox="0 0 300 110" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path class="rpd-tag-string" d=tag_string></path>
                        <path class="rpd-tag-card" transform="translate(44 6)" d=tag_card></path>
                        <path class="rpd-tag-hole" d=tag_hole></path>
                    </svg>
                    <span class="rpd-tag-words">
                        {t.with("private.perGuest", "{{price}} a guest, {{dep}} of it as deposit.", &[("price", &kronor(total_sek(1))), ("dep", &kronor(DEPOSIT_SEK))])}
                    </span>
                </p>
                <div class="rpd-seat" data-seating=now.mode.as_str()>
                    {field(46, 1.4, "napkin")}
                    {tape(52, "rpd-tape-c")}
                    <p class="rpd-seat-k">{t.s("private.max.seatKicker", "How it is seated")}</p>
                    <p class="rpd-seat-body">{now.seat.clone()}</p>
                </div>
            </section>
            <div class="rpd-rooms">
                <fieldset class="rp-opts" data-laid=laid>
                    <legend class="rpd-legend">
                        {field(53, 6.0, "senses")}
                        <span>{t.s("private.optTitle", "Choose the room.")}</span>
                    </legend>
                    {options}
                </fieldset>
            </div>
            {layer(t, &SPLIT_FORE, 260, "rpd-fore")}
        </div>
    }
}

fn feast(t: T, now: &State) -> impl IntoView + use<> {
    let courses = COURSES
        .iter()
        .map(|c| {
            view! {
                <li>
                    <span class="rpd-card-no" aria-hidden="true">{c.no}</span>
                    <span class="rpd-card-name">{course_text(t, c.id).name}</span>
                    <span class="rpd-card-times"><bdi>{format!("× {}", now.guests)}</bdi></span>
                </li>
            }
        })
        .collect::<Vec<_>>();
    let keys = [
        t.s("private.max.cardPlates", "Plates from the pass"),
        t.s("private.max.cardPours", "Glasses with a pairing"),
        t.s("private.max.cardRounds", "Trips a course"),
        t.s("private.max.cardTotal", "Menu alone"),
        t.s("private.max.cardWine", "With the wine"),
        t.s("private.max.cardJuice", "With the juices"),
    ];
    let facts = keys
        .into_iter()
        .zip(now.facts.clone())
        .enumerate()
        .map(|(i, (k, v))| view! { <div class=format!("rpd-cf rpd-cf-{i}")><dt>{k}</dt><dd><bdi>{v}</bdi></dd></div> })
        .collect::<Vec<_>>();
    let deposit = kronor(DEPOSIT_SEK);
    let price = kronor(total_sek(1));
    let lines = [
        (
            "room",
            t.s("private.max.depRoomHead", "The room"),
            t.s("private.max.depRoom", "Held for you alone that night. Nobody else is booked into it, and the door stays closed.").to_owned(),
        ),
        (
            "produce",
            t.s("private.max.depProduceHead", "The shopping"),
            t.s("private.max.depProduce", "Ten days before, the kitchen orders for your final number, and plans the bath from your list of allergies.").to_owned(),
        ),
        (
            "bill",
            t.s("private.max.depBillHead", "The bill"),
            t.with("private.max.depBill", "On the night it comes off the bill, so {{dep}} of every {{price}} is already paid.", &[("dep", &deposit), ("price", &price)]).into_owned(),
        ),
        (
            "refund",
            t.s("private.max.depRefundHead", "The way back"),
            t.s("private.max.depRefund", "Refundable in full up to fourteen days before. After that it pays for what was bought.").to_owned(),
        ),
    ];
    let lines = lines
        .into_iter()
        .zip(0_u32..)
        .map(|((id, head, body), k)| {
            let d = if k % 2 == 1 {
                starburst_path(Star {
                    seed: 90 + k,
                    cx: 20.0,
                    cy: 20.0,
                    r: 16.0,
                    rays: 11,
                    inner: 0.62,
                    ..Default::default()
                })
            } else {
                blob(90 + k, 20.0, 20.0, 14.0, 0.3, 0.16, 120, 1.0)
            };
            view! {
                <li data-dep=id>
                    <svg class="rpd-dep-seal" viewBox="0 0 40 40" aria-hidden="true" focusable="false">
                        <path d=d></path>
                    </svg>
                    <b>{head}</b>
                    " "
                    <span>{body}</span>
                </li>
            }
        })
        .collect::<Vec<_>>();
    view! {
        <section class="rpd-sec rpd-feast" aria-labelledby="rpd-card-h" style=torn_top(311)>
            {ground("snyders", 37, false)}
            {slabs(&[
                (301, 14.0, 16.0, 18.0, 1.4, "peacock"),
                (302, 90.0, 34.0, 16.0, 1.2, "tangerine"),
                (303, 30.0, 82.0, 16.0, 1.6, "violet"),
                (304, 76.0, 92.0, 14.0, 1.5, "turquoise"),
            ])}
            {layer(t, &FEAST, 300, "rpd-mid")}
            <article class="rpd-card" data-guests=now.guests>
                {field(71, 1.6, "napkin")}
                {tape(72, "rpd-tape-d")}
                {margin(&["grapes", "ladle"], 73, "rpd-margin-card")}
                <p class="rpd-card-kicker">{t.s("private.max.cardKicker", "Bill of fare")}</p>
                <h2 id="rpd-card-h" class="rpd-card-title">{now.card_title.clone()}</h2>
                <ol class="rpd-card-courses">{courses}</ol>
                <dl class="rpd-card-facts">{facts}</dl>
                <p class="rpd-card-foot">{now.foot.clone()}</p>
            </article>
            <section class="rpd-deposit" aria-labelledby="rpd-dep-h">
                {field(81, 2.2, "senses")}
                {margin(&["key", "purse", "coin"], 84, "rpd-margin-dep")}
                <p class="rpd-dep-stamp" aria-hidden="true">
                    <span class="rpd-stamp-ring" style=format!("clip-path:{}", burst(82, 24, 0.84, 0.14))></span>
                    <span class="rpd-stamp-words">{deposit.clone()}</span>
                </p>
                <p class="rpd-note-k">{t.s("private.max.depKicker", "The deposit")}</p>
                <h2 id="rpd-dep-h" class="rpd-h2">{t.s("private.max.depTitle", "What the deposit covers")}</h2>
                <span class="rpd-flow" aria-hidden="true">
                    {img("lobster", 83, false, "(max-width: 800px) 40vw, 14vw".to_owned())}
                </span>
                <p class="rpd-dep-share">{now.share.clone()}</p>
                <ul class="rpd-dep-list">{lines}</ul>
            </section>
            {layer(t, &FEAST_FORE, 360, "rpd-fore")}
        </section>
    }
}

fn toast(t: T) -> impl IntoView {
    let occasion = "birthday";
    let [_, said, who] = house_toast(t, occasion);
    let ransom = ["cherry", "lime", "violet", "saffron", "turquoise", "rose"];
    let toast_title = t
        .s("private.max.toastTitle", "Raise the first glass.")
        .split(' ')
        .zip(0_usize..)
        .map(|(w, i)| {
            let style = format!("--rot:{}deg", (i as i64 * 53) % 15 - 7);
            view! { <span class=format!("rpd-rw rpd-rw-{}", ransom[i % ransom.len()]) style=style>{w}</span> }
        })
        .collect::<Vec<_>>();
    let occasions = OCCASIONS
        .iter()
        .zip(0_u32..)
        .map(|(o, k)| {
            let on = *o == occasion;
            let [name, said, who] = house_toast(t, o);
            view! {
                <label class=format!("rpd-occ-opt rpd-occ-{k}") data-on=if on { "true" } else { "false" }>
                    <span class="rpd-occ-blob" aria-hidden="true" style=format!("clip-path:{}", poly(120 + k, 0.16, 0.05))></span>
                    <input type="radio" name="rpd-occasion" value=*o checked=on data-toast=said data-who=who />
                    <span class="rpd-occ-name">
                        {on.then(|| view! { <span aria-hidden="true">"✓ "</span> })}
                        {name}
                    </span>
                </label>
            }
        })
        .collect::<Vec<_>>();
    let customs = [
        ("skal", t.s("private.max.custSkalHead", "Skål"), t.s("private.max.custSkal", "The Swedish toast means bowl, after the drinking vessels it was once said over.")),
        ("tap", t.s("private.max.custTapHead", "The spoon on the glass"), t.s("private.max.custTap", "A speech starts with the speaker tapping a spoon or a knife on a glass for silence, and ends in a skål.")),
        ("welcome", t.s("private.max.custWelcomeHead", "Välkomsttal"), t.s("private.max.custWelcome", "The host gives the welcome speech once the guests are seated and their glasses filled.")),
        ("thanks", t.s("private.max.custThanksHead", "Tacktal"), t.s("private.max.custThanks", "At a formal dinner the thank-you speech is given by the man seated to the hostess’s left.")),
        ("helan", t.s("private.max.custHelanHead", "Helan går"), t.s("private.max.custHelan", "A snapsvisa, a drinking song, sung for the first glass of spirits at a seated dinner. Helan, the whole, is the first glass and halvan, the half, the second. One early mention is in an operetta of 1843.")),
        ("charter", t.s("private.max.custCharterHead", "Göteborg, 1621"), t.s("private.max.custCharter", "King Gustavus Adolphus founded the city by royal charter in 1621, as a fortified trading town.")),
        ("jubilee", t.s("private.max.custJubileeHead", "The jubilee, 1923"), t.s("private.max.custJubilee", "For its three hundredth year the city held the Jubilee Exhibition, from 8 May to 30 September 1923. Liseberg opened with it and drew over 800,000 visitors in just over a month, so it stayed.")),
    ];
    let customs = customs
        .into_iter()
        .zip(0_u32..)
        .map(|((id, head, body), k)| {
            view! {
                <li class=format!("rpd-custom rpd-custom-{k}") data-custom=id>
                    {field(140 + k * 3, 3.2, if k % 2 == 1 { "senses" } else { "napkin" })}
                    {arrow(160 + k, k % 2 == 1, format!("rpd-arrow-{k}"))}
                    <b class=(id == "skal").then_some("rpd-skal")>{head}</b>
                    <span>{body}</span>
                </li>
            }
        })
        .collect::<Vec<_>>();
    let (tail, body) = balloon();
    view! {
        <section class="rpd-sec rpd-toast" aria-labelledby="rpd-toast-h" style=torn_top(411)>
            {ground("orion", 42, false)}
            <span class="rpd-ground-strip" aria-hidden="true">{img("garthwaite", 400, false, "20vw".to_owned())}</span>
            {slabs(&[
                (401, 86.0, 18.0, 16.0, 1.3, "rose"),
                (402, 10.0, 30.0, 16.0, 1.2, "forest"),
                (403, 18.0, 92.0, 16.0, 1.5, "saffron"),
                (404, 92.0, 86.0, 14.0, 1.2, "magenta"),
            ])}
            {layer(t, &TOAST, 410, "rpd-mid")}
            <div class="rpd-toast-main">
                <p class="rpd-note-k rpd-note-k-toast">
                    {field(111, 5.0, "senses")}
                    <span>{t.s("private.max.toastKicker", "A toast for the occasion")}</span>
                </p>
                <h2 id="rpd-toast-h" class="rpd-ransom">{toast_title}</h2>
                <fieldset class="rpd-occ">
                    <legend class="rpd-occ-legend">
                        {field(112, 5.0, "napkin")}
                        <span>{t.s("private.max.occLegend", "The occasion")}</span>
                    </legend>
                    {occasions}
                </fieldset>
                <blockquote class="rpd-said" aria-live="polite">
                    <svg class="rpd-balloon" viewBox="0 0 400 220" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d=tail></path>
                        <path d=body></path>
                    </svg>
                    <p class="rpd-said-words">{said}</p>
                </blockquote>
                <p class="rpd-said-who">
                    {field(132, 3.0, "senses")}
                    <span>{who}</span>
                </p>
                <p class="rpd-said-note">
                    {field(133, 3.0, "napkin")}
                    <span>{t.s("private.max.toastNote", "The toasts and the table notes are the house’s own. The customs beside them are Sweden’s.")}</span>
                </p>
            </div>
            <ul class="rpd-customs" aria-label=t.s("private.max.customsLabel", "How Sweden raises a glass, and Göteborg at table")>
                {customs}
            </ul>
            {layer(t, &TOAST_FORE, 470, "rpd-fore")}
        </section>
    }
}

fn ask(t: T, now: &State) -> impl IntoView + use<> {
    let steps = [
        t.s("private.step1", "Write to bord@rebarochrutabaga.se with a date, the number of guests and any allergies. Eight weeks’ notice is usual; less sometimes works."),
        t.s("private.step2", "We answer within two working days with the date held for a week."),
        t.s("private.step3", "A deposit of 500 kronor a guest confirms it, refundable up to fourteen days before."),
        t.s("private.step4", "Ten days before, we ask for the final number and the allergies again. The kitchen plans the bath from that list."),
    ];
    let steps = steps
        .into_iter()
        .zip(["I", "II", "III", "IV"])
        .zip(0_u32..)
        .map(|((s, numeral), i)| {
            view! {
                <li class=format!("rpd-step rpd-step-{i}")>
                    {field(170 + i * 5, 2.4, if i % 2 == 1 { "senses" } else { "napkin" })}
                    <span class="rp-step-n" aria-hidden="true">{numeral}</span>
                    <p>{s}</p>
                </li>
            }
        })
        .collect::<Vec<_>>();
    let scribble = scribble_path(Scribble { seed: 162, x: 4.0, y: 4.0, w: 292.0, h: 22.0, loops: 11 });
    view! {
        <section aria-labelledby="rp-ask" class="rpd-sec rp-ask" style=torn_top(511)>
            {ground("linen", 58, false)}
            {slabs(&[
                (501, 82.0, 20.0, 18.0, 1.4, "cherry"),
                (502, 12.0, 60.0, 18.0, 1.3, "saffron"),
                (503, 64.0, 92.0, 16.0, 1.8, "lime"),
            ])}
            {layer(t, &ASK, 500, "rpd-mid")}
            <div class="rpd-ask-sheet">
                <p class="rpd-ask-k"><span class="rpd-vert">{t.s("private.askKicker", "How to ask")}</span></p>
                <h2 id="rp-ask" class="rpd-h2 rpd-ask-title">
                    {field(161, 3.0, "napkin")}
                    <svg class="rpd-scribble" viewBox="0 0 300 30" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d=scribble></path>
                    </svg>
                    <span>{t.s("private.askTitle", "Four steps, by email.")}</span>
                </h2>
                <ol class="rp-steps">{steps}</ol>
            </div>
            <footer class="rp-sign">
                {field(181, 2.4, "napkin")}
                <p class="rp-closing">{t.s("private.closingLine", "Tell us the date. We will lay the table.")}</p>
                <a href=now.mailto.clone() class="rpd-write">
                    <span class="rpd-btn-blob" aria-hidden="true" style=format!("clip-path:{}", poly(182, 0.1, 0.04))></span>
                    <span class="rpd-write-words">{t.s("private.write", "Write to the house")}</span>
                </a>
                <p class="rp-sign-small">{t.s("private.writeNote", "The message opens with your room and number already in it.")}</p>
            </footer>
            {layer(t, &ASK_FORE, 560, "rpd-fore")}
        </section>
    }
}

fn page() -> AnyView {
    let t = use_t("c-rebar-rutabaga");
    let now = state(t, DiningMode::Patterns, 8);
    view! {
        <div class="rp-page rp-p-private" style=ground_vars()>
            {head(t).into_any()}
            {garland(7, "rpd-garland-a")}
            {split(t, &now).into_any()}
            {garland(19, "rpd-garland-b")}
            {feast(t, &now).into_any()}
            {garland(31, "rpd-garland-c")}
            {toast(t).into_any()}
            {garland(43, "rpd-garland-d")}
            {ask(t, &now).into_any()}
            {states(t)}
        </div>
    }
    .into_any()
}

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    drawn(crate::shell::framed(address, page()))
}
