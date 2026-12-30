//! `/rebar-rutabaga/reservations` (`ReservationsPage.tsx`, `reservations-copy.ts`, the house rules of `copy.ts` and the
//! server's half of `BookingLedger.tsx`): a carnival ledger. The book is drawn closed, as React's server draws it;
//! `browser/reservations.rs` opens it, from the words this leaves on `[data-rs-ledger]`.

mod days;

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{Locale, T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use crate::collage::{CollageBox, collage, torn_clip};
use crate::data::booking::{self, Month};
use crate::data::hours::{self, Ymd};
use crate::data::prices::{JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK};
use crate::data::reservations_almanac::{
    PHASES, moon_shape, night_moon, produce_in, produce_sv, week_produce, weeks_of,
};
use crate::data::reservations_namnsdag::name_day;
use crate::organic::{
    Arrow, Bolt, Jitter, Poly, Ribbon, Scribble, Splat, Star, arrow_path, bolt_path, jitter_polygon_css, polygon_css,
    ribbon_path, scribble_path, splat_css, starburst_css, tape_css,
};
use crate::shell::kronor;

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    drawn(crate::shell::framed(address, page(crate::shell::now_ms())))
}

const DIR: &str = "/rebar-rutabaga/collage/reservations";
const NS: &str = "c-rebar-rutabaga";

// ── dates, as the reader's language writes them ────────────────────

fn words() -> &'static days::Words {
    let code = Locale::current().code;
    days::WORDS.iter().find(|w| w.code == code).unwrap_or(&days::WORDS[0])
}

fn of_month(table: &'static [&'static str; 12], month: u32) -> &'static str {
    table[(month.clamp(1, 12) - 1) as usize]
}

fn day_of(date: Ymd) -> &'static str {
    words().day[(date.d.clamp(1, 31) - 1) as usize]
}

fn weekday_of(date: Ymd) -> &'static str {
    words().short[hours::day_of_week(date) as usize]
}

fn long_date(date: Ymd) -> String {
    let w = words();
    of_month(&w.long, date.m).replace("{w}", w.weekday[hours::day_of_week(date) as usize]).replace("{d}", day_of(date))
}

// ── pictures ───────────────────────────────────────────────────────

/// A picture: its two widths, the larger one's height, and whether it is a cut-out.
fn picture(name: &str) -> (u32, u32, u32, bool) {
    let (small, large, h, cut) = match name {
        "kinghorns" | "queenhorns" | "knavehorns" => (260, 520, 1063, false),
        "kinghelmet" => (260, 520, 790, true),
        "tarocchi" => (260, 520, 774, false),
        "houseofcards" => (300, 600, 582, false),
        "sealions" => (250, 500, 721, false),
        "flights" => (450, 900, 511, false),
        "hix" => (340, 680, 878, false),
        "elephants" => (350, 700, 640, false),
        "penmanship" => (450, 900, 645, true),
        "nastaliq" => (260, 520, 855, false),
        "siyahmashq" => (300, 600, 816, true),
        "bellini" => (200, 400, 696, false),
        "palmistry" => (340, 680, 521, false),
        "carnivalsnow" => (360, 720, 735, false),
        "antnebula" => (340, 680, 531, false),
        "aurorae" => (260, 520, 737, false),
        "fireworks" => (440, 880, 282, true),
        "juggler" => (320, 640, 564, false),
        "harlequin" => (220, 440, 915, true),
        "zodiacdragon" => (220, 440, 674, true),
        "cabbagepot" => (320, 640, 476, true),
        "kronan" => (300, 600, 517, false),
        "market" => (300, 600, 493, false),
        "fishfleet" => (300, 600, 502, false),
        "harbor" => (300, 600, 498, false),
        "torg" => (450, 900, 609, false),
        "warbler" => (260, 520, 756, true),
        "hoodedwarbler" => (240, 480, 643, true),
        "whippoorwill" => (320, 640, 695, false),
        "harlequinduck" => (320, 640, 334, true),
        "octopus" => (210, 420, 280, true),
        "nautilus" => (210, 420, 613, true),
        "shell" => (300, 600, 429, false),
        "bonneaventure" => (320, 640, 491, false),
        "fortune1608" => (260, 520, 698, true),
        "aceofspades" => (220, 440, 617, true),
        "tarotbeaker" => (220, 440, 588, true),
        "equestrienne" => (320, 640, 436, false),
        "ponybaboon" => (240, 480, 621, false),
        "circusgame" => (450, 900, 664, false),
        "arcticseals" => (450, 900, 294, false),
        "greatdanes" => (350, 700, 417, false),
        "harlequin1885" => (320, 640, 768, false),
        "bagpiper" => (200, 400, 591, true),
        "lunardi" => (260, 520, 784, false),
        "montgolfiere" => (400, 800, 360, false),
        "trifid" => (300, 600, 738, false),
        "starstorm" => (600, 1200, 1200, false),
        "comet1811" => (300, 600, 448, false),
        "ikenohata" => (550, 1100, 689, false),
        "insects" => (400, 800, 370, true),
        "stagbeetle" => (180, 360, 498, true),
        "greenbeetle" => (300, 600, 421, true),
        "vegsheet" => (450, 900, 631, false),
        "vegstill" => (400, 800, 541, false),
        "taliq" => (260, 520, 765, false),
        "crazyquilt" => (600, 1200, 1182, false),
        "marbled" => (450, 900, 1199, false),
        // "ledger"
        _ => (450, 900, 1500, false),
    };
    (small, large, h, cut)
}

/// A placed picture: its start corner and width in per cent of its section, and the same on a phone.
#[derive(Clone, Copy)]
struct Spot {
    n: &'static str,
    x: i32,
    y: i32,
    w: i32,
    r: i32,
    m: Option<(i32, i32, i32)>,
    front: bool,
    mv: &'static str,
    d: u8,
    cap: bool,
    tape: bool,
    wide: bool,
}

const fn at(n: &'static str, x: i32, y: i32, w: i32, r: i32, mv: &'static str, d: u8) -> Spot {
    Spot { n, x, y, w, r, m: None, front: false, mv, d, cap: false, tape: false, wide: false }
}

impl Spot {
    const fn m(self, x: i32, y: i32, w: i32) -> Self {
        Self { m: Some((x, y, w)), ..self }
    }
    const fn front(self) -> Self {
        Self { front: true, ..self }
    }
    const fn cap(self) -> Self {
        Self { cap: true, ..self }
    }
    const fn tape(self) -> Self {
        Self { tape: true, ..self }
    }
    const fn wide(self) -> Self {
        Self { wide: true, ..self }
    }
}

static HEAD: [Spot; 11] = [
    at("queenhorns", 9, 9, 12, 3, "shuffle", 2).m(14, 3, 24),
    at("knavehorns", 17, 3, 11, 14, "shuffle", 1).m(30, 0, 22).wide(),
    at("kinghorns", 1, 4, 12, -11, "shuffle", 1).m(-4, 1, 26).cap(),
    at("sealions", 80, 2, 16, 6, "sway", 2).m(74, 1, 28).cap(),
    at("hix", 85, 44, 14, -7, "bob", 1).m(78, 70, 24),
    at("carnivalsnow", 66, 54, 15, 4, "sway", 3).m(56, 78, 30).cap(),
    at("lunardi", 1, 52, 11, 8, "bob", 2).m(0, 82, 22).cap().tape(),
    at("fireworks", 32, -3, 36, -3, "drift", 3).m(20, -1, 70),
    at("harlequin", 14, 50, 9, -4, "sway", 2).m(0, 58, 14).front(),
    at("aceofspades", 72, 18, 7, -16, "tumble", 1).m(86, 12, 12).front(),
    at("zodiacdragon", 52, 80, 11, 6, "drift", 2).m(82, 92, 18).front(),
];

static BOOK_LEFT: [Spot; 6] = [
    at("palmistry", 0, 0, 90, -5, "bob", 1).cap(),
    at("tarocchi", 0, 0, 80, 4, "shuffle", 2).cap(),
    at("juggler", 0, 0, 86, -3, "sway", 1).tape(),
    at("circusgame", 0, 0, 88, 3, "bob", 2),
    at("harlequin1885", 0, 0, 74, -4, "sway", 1),
    at("sealions", 0, 0, 76, 5, "bob", 2).tape(),
];

static BOOK_RIGHT: [Spot; 6] = [
    at("bonneaventure", 0, 0, 90, 5, "bob", 2).tape(),
    at("fortune1608", 0, 0, 82, -4, "sway", 1).cap(),
    at("equestrienne", 0, 0, 90, 3, "bob", 2).cap(),
    at("greatdanes", 0, 0, 86, -5, "sway", 1),
    at("ponybaboon", 0, 0, 72, 4, "bob", 2).tape(),
    at("elephants", 0, 0, 84, -3, "sway", 1),
];

static BOOK_FRONT: [Spot; 3] = [
    at("warbler", 74, -2, 8, 8, "sway", 2).m(76, -1, 22).front(),
    at("stagbeetle", 22, 92, 5, -20, "tumble", 1).m(2, 97, 14).front(),
    at("tarotbeaker", 20, 1, 6, -6, "bob", 3).m(4, -1, 15).front(),
];

static MARGIN: [Spot; 9] = [
    at("torg", 62, 2, 22, 4, "sway", 2).m(44, 1, 54).tape(),
    at("kronan", 84, 30, 15, -6, "bob", 1).m(70, 34, 30),
    at("market", 1, 3, 17, -4, "bob", 2).m(0, 1, 40).cap(),
    at("fishfleet", 2, 58, 15, 6, "drift", 1).m(0, 62, 32),
    at("harbor", 82, 68, 16, 3, "sway", 3).m(66, 88, 34),
    at("montgolfiere", 40, 82, 18, -5, "bob", 2).m(30, 92, 40).tape(),
    at("greatdanes", 20, 80, 15, 7, "sway", 1).m(0, 90, 30).wide(),
    at("ikenohata", 3, 30, 19, -3, "drift", 2).m(0, 44, 44),
    at("whippoorwill", 60, 40, 10, -3, "drift", 2).m(74, 52, 26).front(),
];

static RULES: [Spot; 13] = [
    at("kinghelmet", 84, 0, 13, 8, "shuffle", 2).m(72, 0, 26).front(),
    at("bagpiper", 1, 14, 9, -5, "sway", 1).m(0, 18, 18),
    at("harlequin1885", 88, 20, 11, 5, "bob", 2).m(80, 22, 20),
    at("ponybaboon", 1, 36, 10, 4, "bob", 3).m(0, 38, 20),
    at("circusgame", 86, 42, 13, -4, "sway", 1).m(78, 44, 22),
    at("arcticseals", 2, 58, 16, -3, "drift", 2).m(0, 58, 24),
    at("elephants", 85, 62, 14, 6, "bob", 1).m(78, 64, 22),
    at("flights", 2, 78, 17, 5, "sway", 2).m(0, 80, 26).cap(),
    at("houseofcards", 82, 82, 15, -5, "shuffle", 1).m(74, 84, 26).cap(),
    at("insects", 30, 1, 15, -8, "drift", 2).m(24, 1, 30).front(),
    at("greenbeetle", 46, 95, 7, 18, "tumble", 1).m(44, 98, 16).front(),
    at("octopus", 18, 46, 7, -12, "drift", 3).m(84, 34, 16).front(),
    at("nautilus", 74, 30, 6, 10, "bob", 2).m(86, 74, 13).front(),
];

static ALM: [Spot; 14] = [
    at("vegsheet", 2, 1, 20, -4, "bob", 1).m(0, 0, 46),
    at("antnebula", 78, 1, 18, 5, "sway", 2).m(56, 0, 42).cap(),
    at("penmanship", 26, 12, 24, -2, "drift", 3).m(10, 16, 58).cap(),
    at("nastaliq", 88, 26, 10, -6, "sway", 1).m(80, 28, 18).cap(),
    at("siyahmashq", 1, 30, 12, 5, "bob", 2).m(0, 30, 18),
    at("bellini", 89, 50, 8, 4, "sway", 3).m(82, 50, 16),
    at("taliq", 1, 52, 10, -5, "bob", 1).m(0, 52, 17),
    at("trifid", 86, 70, 12, -3, "drift", 2).m(80, 70, 19),
    at("comet1811", 1, 72, 14, 6, "sway", 3).m(0, 72, 20).cap(),
    at("vegstill", 60, 88, 18, 3, "bob", 1).m(44, 92, 44),
    at("shell", 22, 88, 14, -6, "sway", 2).m(0, 92, 36),
    at("aurorae", 40, 92, 10, 7, "drift", 3).m(36, 95, 20).wide(),
    at("hoodedwarbler", 14, 22, 7, -10, "sway", 2).m(86, 12, 14).front(),
    at("harlequinduck", 76, 44, 10, 6, "drift", 1).m(72, 46, 22).front().wide(),
];

/// What a captioned picture is: maker, title, date.
fn caption(name: &str, t: T) -> &'static str {
    match name {
        "carnivalsnow" => t.s("reservations.max.cap.carnivalsnow", "Paul Klee, Carnival in the Snow, 1923"),
        "kinghorns" => t.s("reservations.max.cap.kinghorns", "King of Horns, the Cloisters playing cards, about 1475"),
        "sealions" => t.s("reservations.max.cap.sealions", "Forepaugh & Sells Brothers, performing sea lions, 1900"),
        "penmanship" => t.s("reservations.max.cap.penmanship", "Conrad Baumann, specimens of penmanship, about 1620"),
        "palmistry" => t.s("reservations.max.cap.palmistry", "Book of Palmistry, a tobacco card, 1896"),
        "tarocchi" => t.s("reservations.max.cap.tarocchi", "Music, from the Tarocchi, 1460s"),
        "houseofcards" => t.s("reservations.max.cap.houseofcards", "After Chardin, The House of Cards, about 1737"),
        "nastaliq" => t.s("reservations.max.cap.nastaliq", "Nasta’liq calligraphy, Sayyid Amir ’Ali, mid-1600s"),
        "antnebula" => t.s("reservations.max.cap.antnebula", "The Ant Nebula, Hubble Space Telescope"),
        "flights" => t.s("reservations.max.cap.flights", "Flights over elephants, a circus poster, 1899"),
        "cabbagepot" => t.s("reservations.max.cap.cabbagepot", "Teapot in the form of a cabbage, about 1760"),
        "lunardi" => t.s("reservations.max.cap.lunardi", "A ticket to Lunardi’s balloon ascension, 1784"),
        "market" => t.s("reservations.max.cap.market", "Göteborg’s central market, a stereograph, 1906"),
        "equestrienne" => t.s("reservations.max.cap.equestrienne", "Toulouse-Lautrec, At the Circus, 1899"),
        "comet1811" => t.s("reservations.max.cap.comet1811", "The Comet of 1811, published by T. Moon"),
        "fortune1608" => t.s("reservations.max.cap.fortune1608", "Andries Stock, The Fortune-Teller, about 1608"),
        _ => "",
    }
}

fn pic(spot: &Spot, seed: u32, eager: bool, t: T) -> AnyView {
    let (small, large, h, cut) = picture(spot.n);
    let mask = (!cut).then(|| {
        format!("clip-path:{}", polygon_css(Poly { seed, roughness: 0.2, spikes: 0.06, ..Default::default() }))
    });
    let (mx, my, mw) = spot.m.unwrap_or((spot.x, spot.y, spot.w));
    let class = format!(
        "rs-pic rs-{} rs-d{}{}",
        if spot.front { "front" } else { "mid" },
        spot.d,
        if spot.wide { " rs-wide" } else { "" },
    );
    let style =
        format!("--x:{}%;--y:{}%;--w:{}%;--r:{}deg;--mx:{mx}%;--my:{my}%;--mw:{mw}%", spot.x, spot.y, spot.w, spot.r,);
    let delay = match seed % 7 {
        0 => "0".to_owned(),
        n => (-f64::from(n) * 0.9).to_string(),
    };
    let src = format!("{DIR}/{}-{small}.webp", spot.n);
    let set = format!("{src} {small}w, {DIR}/{}-{large}.webp {large}w", spot.n);
    let sizes = format!("(max-width: 760px) {}px, {}px", (f64::from(mw) * 3.9 + 0.5).floor(), spot.w * 12,);
    let img = view! {
        <span class=format!("rs-pic-move rs-m-{}", spot.mv) style=format!("--delay:{delay}s")>
            <img
                src=src
                srcset=set
                sizes=sizes
                width=large
                height=h
                alt=""
                loading=if eager { "eager" } else { "lazy" }
                decoding="async"
                style=mask
            />
            {spot.tape.then(|| view! { <span class="rs-tape" style=format!("clip-path:{}", tape_css(seed + 3))></span> })}
        </span>
    };
    if !spot.cap {
        return view! {
            <span class=class style=style aria-hidden="true">
                {img}
            </span>
        }
        .into_any();
    }
    view! {
        <figure class=format!("{class} rs-figure") style=style>
            <span aria-hidden="true">{img}</span>
            <figcaption class="rs-cap">
                <span
                    aria-hidden="true"
                    class="rs-cap-shape"
                    style=format!("clip-path:{}", torn_clip(seed + 900, 200.0, 44.0, 5.0))
                ></span>
                <span class="rs-cap-text">{caption(spot.n, t)}</span>
            </figcaption>
        </figure>
    }
    .into_any()
}

fn pics(spots: &[Spot], first: u32, eager: bool, t: T) -> impl IntoView + use<> {
    spots.iter().zip(first..).map(|(spot, seed)| pic(spot, seed, eager, t)).collect_view()
}

/// The pictures a section lies on: one fills it; several are torn into a collage over the first.
fn back(
    list: &[&'static str],
    sizes: &'static str,
    eager: bool,
    seed: u32,
    wide: f64,
    narrow: f64,
) -> impl IntoView + use<> {
    let img = |name: &str| {
        let (small, large, h, _) = picture(name);
        let src = format!("{DIR}/{name}-{small}.webp");
        let set = format!("{src} {small}w, {DIR}/{name}-{large}.webp {large}w");
        view! {
            <img
                src=src
                srcset=set
                sizes=sizes
                width=large
                height=h
                alt=""
                loading=if eager { "eager" } else { "lazy" }
                decoding="async"
            />
        }
    };
    let pieces = if list.len() > 1 {
        collage(
            seed,
            list.len(),
            CollageBox { w: 1270.0, h: wide, screen: 800.0 },
            CollageBox { w: 380.0, h: narrow, screen: 844.0 },
        )
    } else {
        Vec::new()
    };
    let pieces = pieces
        .into_iter()
        .map(|piece| {
            let class = format!(
                "rs-cl{}{}",
                if piece.wide_only { " rs-cl-w" } else { "" },
                if piece.narrow_only { " rs-cl-n" } else { "" },
            );
            view! {
                <span class=class style=format!("{};clip-path:{}", piece.vars, piece.clip)>
                    {img(list[piece.pic])}
                </span>
            }
        })
        .collect_view();
    view! {
        <span class="rs-back" aria-hidden="true">
            {img(list[0])}
            {pieces}
        </span>
    }
}

const SIDE_SIZES: &str = "(max-width: 760px) 450px, 900px";

// ── slips, shapes ──────────────────────────────────────────────────

/// A slip of paper scan behind words: torn, in one of four tones.
fn paper(seed: u32, tone: &'static str, tear: f64, w: f64, h: f64) -> impl IntoView + use<> {
    view! {
        <span
            aria-hidden="true"
            class=format!("rs-paper rs-paper-{tone}")
            style=format!("clip-path:{}", torn_clip(seed, w, h, tear))
        ></span>
    }
}

fn slip(seed: u32, tone: &'static str) -> impl IntoView + use<> {
    paper(seed, tone, 7.0, 360.0, 140.0)
}

/// A shape laid under words.
fn shape(class: &'static str, clip: String) -> impl IntoView + use<> {
    view! { <span aria-hidden="true" class=class style=format!("clip-path:{clip}")></span> }
}

fn torn(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, t: 0.0 })
}

fn splat(seed: u32, fingers: usize) -> String {
    splat_css(Splat { seed, fingers, ..Default::default() })
}

fn blot(seed: u32, roughness: f64, spikes: f64) -> String {
    polygon_css(Poly { seed, roughness, spikes, points: 48, ..Default::default() })
}

fn bolt(seed: u32, tone: &'static str) -> impl IntoView {
    let d = bolt_path(Bolt { seed, x1: 0.0, y1: 30.0, x2: 1000.0, y2: 30.0, w: 9.0, teeth: 14 });
    view! {
        <svg class=format!("rs-bolt rs-bolt-{tone}") viewBox="0 0 1000 60" preserveAspectRatio="none" aria-hidden="true">
            <path d=d></path>
        </svg>
    }
}

/// Words cut from different papers. The sentence stays one string for a screen reader.
fn ransom(text: &'static str) -> impl IntoView {
    let split: Vec<&'static str> = text.split_whitespace().collect();
    let count = split.len();
    let spans = split
        .into_iter()
        .enumerate()
        .map(|(i, word)| {
            view! {
                <span class=format!("rs-rw rs-rw-{}", i % 6) style=format!("--rr:{}deg", ((i * 47) % 11) as i64 - 5)>
                    {shape("rs-rw-shape", torn(60 + i as u32, 4.0, 6))}
                    <bdi class="rs-rw-text">{word}</bdi>
                    {(i + 1 < count).then_some(" ")}
                </span>
            }
        })
        .collect_view();
    view! { <h1 class="rs-ransom rs-title">{spans}</h1> }
}

fn moon(date: Ymd, seed: u32) -> impl IntoView {
    let m = night_moon(date);
    let (disc, light) = moon_shape(m.lit, m.waxing, seed, 12.0);
    view! {
        <svg class="rs-moon " viewBox="0 0 24 24" aria-hidden="true">
            <path d=disc fill="var(--rs-ink)"></path>
            {(!light.is_empty()).then(|| view! { <path d=light fill="var(--rs-gold)"></path> })}
        </svg>
    }
}

fn moon_name(phase: usize, t: T) -> &'static str {
    match PHASES[phase % 8] {
        "new" => t.s("reservations.max.moonNew", "New moon"),
        "waxing-crescent" => t.s("reservations.max.moonWaxCres", "Waxing crescent"),
        "first-quarter" => t.s("reservations.max.moonFirst", "First quarter"),
        "waxing-gibbous" => t.s("reservations.max.moonWaxGib", "Waxing gibbous"),
        "full" => t.s("reservations.max.moonFull", "Full moon"),
        "waning-gibbous" => t.s("reservations.max.moonWanGib", "Waning gibbous"),
        "last-quarter" => t.s("reservations.max.moonLast", "Last quarter"),
        _ => t.s("reservations.max.moonWanCres", "Waning crescent"),
    }
}

/// The English name of a crop in the Swedish calendar.
fn gloss(id: &str, t: T) -> &'static str {
    macro_rules! crops {
        ($($id:literal => $english:literal),+ $(,)?) => {
            match id {
                $($id => t.s(concat!("reservations.max.p.", $id), $english),)+
                _ => "",
            }
        };
    }
    crops! {
        "brysselkal" => "Brussels sprouts", "champinjon" => "button mushrooms", "gronkal" => "kale",
        "jordartskocka" => "Jerusalem artichoke", "kalrot" => "rutabaga", "lok" => "onions", "morot" => "carrots",
        "vitkal" => "white cabbage", "palsternacka" => "parsnip", "potatis" => "potatoes", "rotselleri" => "celeriac",
        "rattika" => "black radish", "rodbeta" => "beetroot", "pepparrot" => "horseradish",
        "polkabeta" => "Chioggia beet", "rodkal" => "red cabbage", "gulbeta" => "golden beet",
        "persiljerot" => "parsley root", "gurka" => "cucumber", "aubergine" => "aubergine", "nasslor" => "nettles",
        "persilja" => "parsley", "purjolok" => "leeks", "rabarber" => "rhubarb", "ramslok" => "wild garlic",
        "sparris" => "asparagus", "tomat" => "tomatoes", "apple" => "apples", "farskpotatis" => "new potatoes",
        "graslok" => "chives", "ruccola" => "rocket", "radisor" => "radishes", "spenat" => "spinach",
        "spetskal" => "pointed cabbage", "blomkal" => "cauliflower", "broccoli" => "broccoli", "chili" => "chillies",
        "dill" => "dill", "flader" => "elderflower", "fankal" => "fennel", "jordgubbar" => "strawberries",
        "selleri" => "celery", "arter" => "peas", "bigarraer" => "sweet cherries", "blabar" => "bilberries",
        "bondbona" => "broad beans", "brytbona" => "green beans", "fikon" => "figs", "hallon" => "raspberries",
        "kantareller" => "chanterelles", "kronartskocka" => "globe artichoke", "korsbar" => "cherries",
        "savoykal" => "savoy cabbage", "sockerarta" => "sugar snap peas", "zucchini" => "courgettes",
        "havtorn" => "sea buckthorn", "karljohan" => "porcini", "krondill" => "crown dill",
        "lingon" => "lingonberries", "majrova" => "May turnips", "majs" => "sweetcorn", "plommon" => "plums",
        "squash" => "squash", "kalrabbi" => "kohlrabi", "pumpa" => "pumpkin", "kastanjer" => "chestnuts",
        "nypon" => "rose hips", "paron" => "pears", "sallat" => "lettuce", "stjalkselleri" => "celery stalks",
        "gullok" => "yellow onions", "rodlok" => "red onions", "svartrot" => "black salsify", "endive" => "endive",
    }
}

/// A house rule: its title, its words and the house's reason.
fn rule(id: &str, t: T) -> (&'static str, &'static str, &'static str) {
    match id {
        "allergies" => (
            t.s("policy.allergies.title", "Allergies"),
            t.s(
                "policy.allergies.body",
                "Tell us when you book, not when you sit down. We will cook around very nearly anything, with one exception: a dislike of rutabaga is a personality matter and we cannot plate around it.",
            ),
            t.s(
                "reservations.max.why.allergies",
                "The bath is made at three. A note on the booking reaches it in time; a word at the table arrives two hours late.",
            ),
        ),
        "lateness" => (
            t.s("policy.lateness.title", "Lateness"),
            t.s(
                "policy.lateness.body",
                "We hold the table for fifteen minutes. The kitchen is a queue, not a suggestion — course three has been in the bath since you parked.",
            ),
            t.s(
                "reservations.max.why.lateness",
                "Nine courses run to the minute for two hours and fifty minutes, and the second seating sits down at 20:45.",
            ),
        ),
        "children" => (
            t.s("policy.children.title", "Children"),
            t.s(
                "policy.children.body",
                "Over twelve, welcome. Under twelve will be bored, and then so will you, and the room carries sound beautifully.",
            ),
            t.s(
                "reservations.max.why.children",
                "The hall was built to roll steel, under a roof that sends a voice to all twenty-two chairs.",
            ),
        ),
        "photographs" => (
            t.s("policy.photographs.title", "Photographs"),
            t.s(
                "policy.photographs.body",
                "Take as many as you like. At nine per cent they will all come out brown, and we have made our peace with that.",
            ),
            t.s(
                "reservations.max.why.photographs",
                "A sphere holds for about four minutes. Warm light shortens that, so the room stays dim.",
            ),
        ),
        _ => (
            t.s("policy.floor.title", "The floor"),
            t.s(
                "policy.floor.body",
                "Six guests have attempted to eat the floor after course nine. It is not edible. The dessert is. We have stopped correcting people mid-bite.",
            ),
            t.s(
                "reservations.max.why.floor",
                "Course nine is rolled to match the aggregate underfoot. That was the idea. Eating the floor was not.",
            ),
        ),
    }
}

// ── sections ───────────────────────────────────────────────────────

fn head(t: T, today: Ymd) -> AnyView {
    let names = name_day(today.y, today.m, today.d);
    let named =
        if names.names.is_empty() { names.feast.unwrap_or_default().to_owned() } else { names.names.join(", ") };
    let tonight = night_moon(today);
    let season = produce_in(today.m);
    let ribbon =
        ribbon_path(Ribbon { seed: 12, x1: 0.0, y1: 30.0, x2: 1000.0, y2: 30.0, w: 46.0, amp: Some(10.0), t: 0.0 });
    let run = || {
        season
            .iter()
            .enumerate()
            .map(|(i, id)| view! { <span class=format!("rs-tick rs-tick-{}", i % 5)>{produce_sv(id)}</span> })
            .collect_view()
    };
    view! {
        <header class="rs-sec rs-head">
            {back(&["starstorm"], "600px", true, 0, 0.0, 0.0)}
            {pics(&HEAD, 10, true, t)}
            <div class="rs-head-in">
                <p class="rs-stamp rs-stamp-head">
                    {shape("rs-splat", splat(5, 8))}
                    <span class="rs-stamp-text">{t.s("book.eyebrow", "Reservations")}</span>
                </p>
                {ransom(t.s("book.pageTitle", "Take a table."))}
                <p class="rs-lede">
                    {slip(21, "gold")}
                    <span class="rs-lede-text">
                        {t.s("book.opens", "Bookings open on the first of each month at 09:00 CET, for the month after next.")}
                    </span>
                </p>
                <p class="rs-price">
                    {shape("rs-burst", starburst_css(Star { seed: 9, rays: 18, inner: 0.62, ..Default::default() }))}
                    <span class="rs-price-n">
                        <bdi>{kronor(MENU_PRICE_SEK)}</bdi>
                    </span>
                    <span class="rs-luggage">
                        <span aria-hidden="true" class="rs-luggage-shape"></span>
                        <span class="rs-luggage-text">{t.s("book.perGuest", "Per guest · nine courses")}</span>
                    </span>
                </p>
                <dl class="rs-index">
                    {paper(33, "mint", 6.0, 340.0, 110.0)}
                    <div>
                        <dt>{t.s("reservations.max.cardToday", "Today")}</dt>
                        <dd>{long_date(today)}</dd>
                    </div>
                    <div>
                        <dt>{t.s("reservations.max.cardNames", "Name day")}</dt>
                        <dd lang="sv">{named}</dd>
                    </div>
                    <div>
                        <dt>{t.s("reservations.max.cardMoon", "Moon tonight")}</dt>
                        <dd>{moon_name(tonight.phase, t)} ", " <bdi>{format!("{}%", tonight.lit)}</bdi></dd>
                    </div>
                </dl>
            </div>
            <div class="rs-ticker" aria-hidden="true">
                <svg class="rs-ticker-band" viewBox="0 0 1000 60" preserveAspectRatio="none">
                    <path d=ribbon></path>
                </svg>
                <span class="rs-ticker-run" lang="sv">
                    <span class="rs-ticker-half">{run()}</span>
                    <span class="rs-ticker-half">{run()}</span>
                </span>
            </div>
        </header>
    }
    .into_any()
}

/// The torn ink frame under a control.
fn frame(seed: u32) -> impl IntoView {
    shape("rs-frame", torn(seed, 2.2, 14))
}

fn tally(taken: i64, seed: u32) -> impl IntoView {
    let (line, marks) = booking::tally_paths(taken, seed);
    view! {
        <svg class="rs-tally" viewBox="0 0 168 22" aria-hidden="true" preserveAspectRatio="xMinYMid meet">
            <path d=line stroke="currentColor" stroke-opacity="0.45" stroke-width="1" fill="none"></path>
            <path d=marks fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"></path>
        </svg>
    }
}

/// The book before it is opened, as React's server draws it.
fn ledger(t: T, now: i64) -> AnyView {
    let window = booking::next_window(now);
    let opens = hours::stockholm_now(window.opens_at).date();
    let opens_text = of_month(&words().day_month, opens.m).replace("{d}", day_of(opens));
    let (year, month) = window.month;
    let month_text = of_month(&words().month_year, month).replace("{y}", &year.to_string());
    let chips = booking::service_dates_in(window.month)
        .into_iter()
        .enumerate()
        .map(|(i, date)| {
            let names = name_day(date.y, date.m, date.d);
            view! {
                <li style=format!("--tilt:{}deg", ((i * 41) % 9) as i64 - 4) data-paper=(i % 4).to_string()>
                    {shape("rs-chip-shape", torn(500 + i as u32, 3.0, 8))}
                    <span class="rs-date-n">{day_of(date)}</span>
                    " "
                    <span class="rs-date-w">{weekday_of(date)}</span>
                    {names.names.first().map(|name| view! { <span class="rs-chip-name" lang="sv">{*name}</span> })}
                </li>
            }
        })
        .collect_view();
    let phases: Vec<&str> = (0..8).map(|phase| moon_name(phase, t)).collect();
    view! {
        <div
            class="rs-book-in"
            data-rs-ledger=""
            data-lang=Locale::current().code
            data-moons=phases.join("|")
            data-form-error=t.s("book.formError", "The book is not answering. Try the email below.")
            data-form-duplicate=t.s("book.formDuplicate", "That email already holds a table for this service.")
            data-form-full=t.s("book.formFull", "That seating filled while you were reading. Try the other one.")
            data-cancel-error=t.s("book.cancelError", "That table could not be released. Call us and we will do it by hand.")
            data-form-month=t.s("book.formMonth", "Now taking {{month}}")
            data-next-window=t.s("book.nextWindow", "Next window opens in {{days}} d {{hours}} h")
            data-mine-title=t.s("book.mineTitle", "Your tables")
            data-stamp=t.s("book.stamp", "Booked")
            data-done-line=t.s("book.formDoneLine", "{{party}} guests, {{date}}, {{seating}}")
            data-cancel=t.s("book.cancel", "Release this table")
            data-cancelling=t.s("book.cancelling", "Releasing…")
            data-done=t.s("book.formDone", "The table is yours")
            data-done-note=t.s("book.formDoneNote", "A confirmation is on its way. Tell us about allergies when you arrive, or reply to it.")
            data-col-night=t.s("book.colNight", "Night")
            data-cell-full=t.s("book.cellFull", "{{date}}, {{seating}}: full")
            data-cell-label=t.s("book.cellLabel", "{{date}}, {{seating}}: {{n}} seats left")
            data-full=t.s("book.full", "Full")
            data-left=t.s("book.left", "{{n}} left")
            data-entry-title=t.s("book.entryTitle", "{{date}}, {{seating}}, {{party}} at table")
            data-name=t.s("book.formName", "Name")
            data-email=t.s("book.formEmail", "Email")
            data-note=t.s("book.formNote", "Allergies, or anything the kitchen should know")
            data-sending=t.s("book.formSending", "Writing you in…")
            data-submit=t.s("book.formSubmit", "Take the table")
            data-entry-cancel=t.s("book.entryCancel", "Rub it out")
            data-night-full=t.s("book.formNightFull", "Fully booked — try another night.")
        >
            <div class="rs-instrument">
                <p class="rs-window" aria-live="polite">
                    {shape("rs-window-shape", torn(31, 2.4, 12))}
                    <span class="rs-window-text">
                        {t.with("book.nextWindowOn", "Next window opens on {{date}} at 09:00 CET", &[("date", &opens_text)]).into_owned()}
                    </span>
                </p>
                <p class="rs-month" aria-live="polite">{t.s("book.formLoading", "Opening the book…")}</p>
                <label class="rs-guests">
                    <span class="rs-label">{t.s("book.formGuests", "Guests")}</span>
                    <span class="rs-control">
                        {frame(41)}
                        <select required>
                            {(1..=booking::MAX_PARTY_SIZE)
                                .map(|n| view! { <option value=n.to_string() selected=n == 2>{n}</option> })
                                .collect_view()}
                        </select>
                    </span>
                </label>
            </div>
            <div class="rs-sheet">
                <ol class="rs-nights"></ol>
                <p class="rs-tally-key">
                    {tally(7, 42)}
                    <span>{t.s("book.tallyKey", "Every stroke is a seat taken. A struck gate is five. Twenty-two seats a seating.")}</span>
                </p>
            </div>
            <section class="rs-next" aria-labelledby="rp-next">
                <h3 id="rp-next" class="rs-next-title">
                    {t.with("book.nextTitle", "The window after: {{month}}", &[("month", &month_text)]).into_owned()}
                </h3>
                <p class="rs-closed-line">{t.with("book.opensOn", "Opens {{date}}, 09:00", &[("date", &opens_text)]).into_owned()}</p>
                <ul class="rs-chips">{chips}</ul>
            </section>
        </div>
    }
    .into_any()
}

fn margin(t: T) -> AnyView {
    let facts: [(&str, String); 6] = [
        (t.s("book.nights", "Nights"), t.s("book.nightsValue", "Wednesday – Saturday").to_owned()),
        (t.s("book.seatings", "Seatings"), "17:30 · 20:45".to_owned()),
        (t.s("book.atTable", "At table"), t.s("book.atTableValue", "2 h 50 min").to_owned()),
        (t.s("book.wine", "Wine pairing"), kronor(WINE_PAIRING_SEK)),
        (t.s("book.juice", "Juice pairing"), kronor(JUICE_PAIRING_SEK)),
        (t.s("book.telephone", "Telephone"), "+46 31 18 14 63".to_owned()),
    ];
    let tones = ["candy", "gold", "mint", "cream", "gold", "candy"];
    let tags = facts
        .into_iter()
        .enumerate()
        .map(|(i, (label, value))| {
            view! {
                <div class="rs-tag" style=format!("--tilt:{}deg", ((i * 29) % 9) as i64 - 4)>
                    <span aria-hidden="true" class=format!("rs-paper rs-paper-{} rs-tag-shape", tones[i])></span>
                    <dt>{label}</dt>
                    <dd>
                        <bdi>{value}</bdi>
                    </dd>
                </div>
            }
        })
        .collect_view();
    view! {
        <aside class="rs-sec rs-margin">
            {back(&["crazyquilt", "vegsheet", "circusgame", "starstorm", "marbled"], SIDE_SIZES, false, 41, 1910.0, 1910.0)}
            {pics(&MARGIN, 140, false, t)}
            <div class="rs-margin-in">
                <dl class="rs-tags">{tags}</dl>
                <p class="rs-balloon">
                    {shape("rs-paper rs-paper-candy", blot(71, 0.28, 0.1))}
                    <span class="rs-balloon-text">
                        {t.s("book.large", "For more than six, or to take the whole room, write to us:")}
                        " "
                        <a href="mailto:bord@rebarochrutabaga.se" class="rs-mail">
                            "bord@rebarochrutabaga.se"
                        </a>
                    </span>
                </p>
                <div class="rs-flow">
                    {paper(81, "cream", 8.0, 520.0, 260.0)}
                    <figure class="rs-float">
                        <img src=format!("{DIR}/cabbagepot-320.webp") width="640" height="476" alt="" loading="lazy" decoding="async" />
                        <figcaption class="rs-cap rs-cap-inline">
                            <span class="rs-cap-text">{caption("cabbagepot", t)}</span>
                        </figcaption>
                    </figure>
                    <p>
                        {t.s(
                            "book.signedIn",
                            "You do not need an account to book. If you are signed in to RMH Studios, the table also appears in your notifications with a calendar file, and you can release it here.",
                        )}
                    </p>
                </div>
            </div>
        </aside>
    }
    .into_any()
}

/// Cut-outs laid between the week slips and the rule cards.
const WEEK_PICS: [[&str; 3]; 6] = [
    ["cabbagepot", "greenbeetle", "kinghelmet"],
    ["harlequinduck", "stagbeetle", "fortune1608"],
    ["octopus", "warbler", "siyahmashq"],
    ["nautilus", "tarotbeaker", "insects"],
    ["zodiacdragon", "aceofspades", "hoodedwarbler"],
    ["bagpiper", "harlequin", "penmanship"],
];

fn week_pics(i: usize) -> AnyView {
    let spans = WEEK_PICS[i % WEEK_PICS.len()]
        .into_iter()
        .enumerate()
        .map(|(k, name)| {
            let (small, large, h, _) = picture(name);
            let mv = match k {
                1 => "tumble",
                2 => "sway",
                _ => "bob",
            };
            view! {
                <span class=format!("rs-wp rs-wp-{k} rs-pic-move rs-m-{mv}")>
                    <img src=format!("{DIR}/{name}-{small}.webp") width=large height=h alt="" loading="lazy" decoding="async" />
                </span>
            }
        })
        .collect_view();
    view! { <span class="rs-weekpics" aria-hidden="true">{spans}</span> }.into_any()
}

fn rules(t: T) -> AnyView {
    let title = t.s("book.rulesTitle", "Five rules, briefly.");
    let scribble = scribble_path(Scribble { seed: 4, x: 30.0, y: 10.0, w: 940.0, h: 120.0, loops: 11 });
    let tones = ["cream", "candy", "gold", "mint", "cream"];
    let tilts = ["-2.5", "1.8", "-1.2", "2.4", "-1.8"];
    let ids = ["allergies", "lateness", "children", "photographs", "floor"];
    let cards = ids
        .into_iter()
        .enumerate()
        .map(|(i, id)| {
            let (name, body, why) = rule(id, t);
            let low = (i % 2) as f64;
            let arrow = arrow_path(Arrow {
                seed: 40 + i as u32,
                x1: 6.0,
                y1: 8.0 + low * 20.0,
                x2: 92.0,
                y2: 36.0 - low * 18.0,
                w: 5.0,
                head: 3.0,
            });
            view! {
                <article class="rs-card" data-side=if i % 2 == 1 { "b" } else { "a" } style=format!("--tilt:{}deg", tilts[i])>
                    <div class="rs-card-face">
                        {paper(220 + i as u32, tones[i], 8.0, 560.0, 190.0)}
                        <span class="rs-card-n">{i + 1}</span>
                        <h3>{name}</h3>
                        <p>{body}</p>
                    </div>
                    <div class="rs-why">
                        <svg class="rs-arrow" viewBox="0 0 100 44" aria-hidden="true">
                            <path d=arrow></path>
                        </svg>
                        <p class="rs-why-note">
                            {shape("rs-paper rs-paper-candy", blot(240 + i as u32, 0.3, 0.12))}
                            <span class="rs-why-kick">{t.s("reservations.max.why", "Why")}</span>
                            <span class="rs-why-text">{why}</span>
                        </p>
                    </div>
                </article>
                {(i + 1 < ids.len()).then(|| week_pics(i + 3))}
            }
        })
        .collect_view();
    view! {
        <section class="rs-sec rs-rules" aria-labelledby="rp-rules">
            {back(&["marbled", "bonneaventure", "ledger", "crazyquilt", "circusgame"], SIDE_SIZES, false, 67, 1690.0, 1690.0)}
            {pics(&RULES, 180, false, t)}
            <h2 id="rp-rules" class="rs-rules-title">
                <span class="rs-sr">{title}</span>
                <svg viewBox="0 0 1000 150" aria-hidden="true" class="rs-path-title">
                    <path class="rs-scrib" d=scribble></path>
                    <path id="rs-rules-line" d="M20 112L120 96L230 104L340 80L450 92L560 70L670 86L780 64L890 80L990 60" fill="none"></path>
                    <text>
                        <textPath href="#rs-rules-line" startOffset="2%">
                            {title}
                        </textPath>
                    </text>
                </svg>
            </h2>
            <div class="rs-cards">{cards}</div>
        </section>
    }
    .into_any()
}

fn almanac(t: T, month: Month) -> AnyView {
    let weeks = weeks_of(&booking::service_dates_in(month));
    let count = weeks.len();
    let month_name = |m: u32| of_month(&words().month, m);
    let tones = ["cream", "mint", "gold", "candy"];
    let tilts = ["-1.4", "1.1", "-0.8", "1.5", "-1.2", "0.9"];
    let slips = weeks
        .into_iter()
        .enumerate()
        .map(|(wi, week)| {
            let produce = week_produce(&week, wi + 1 == count);
            let season = produce.in_season.len();
            let start = (week.week * 3) as usize % season;
            let crops = (0..season.min(6))
                .map(|k| produce.in_season[(start + k) % season])
                .filter(|id| *id != produce.pick)
                .take(5)
                .enumerate()
                .map(|(i, id)| {
                    view! {
                        <li class=format!("rs-crop rs-crop-{}", i % 5) style=format!("--tilt:{}deg", ((i * 31) % 9) as i64 - 4)>
                            <span class="rs-crop-en">{gloss(id, t)}</span>
                            <span class="rs-crop-sv" lang="sv">{produce_sv(id)}</span>
                        </li>
                    }
                })
                .collect_view();
            let nights = week
                .nights
                .iter()
                .enumerate()
                .map(|(k, &date)| {
                    let names = name_day(date.y, date.m, date.d);
                    let named = if names.names.is_empty() {
                        names.feast.unwrap_or_default().to_owned()
                    } else {
                        names.names.join(" · ")
                    };
                    view! {
                        <li>
                            <span class="rs-wn-day">{day_of(date)}</span>
                            <span class="rs-wn-wd">{weekday_of(date)}</span>
                            {moon(date, 600 + (wi * 7 + k) as u32)}
                            <span class="rs-wn-phase">{moon_name(night_moon(date).phase, t)}</span>
                            <span class="rs-wn-names" lang="sv">{named}</span>
                        </li>
                    }
                })
                .collect_view();
            let turn = |ids: &[&str], key: &str, english: &'static str, m: u32| {
                (!ids.is_empty()).then(|| {
                    let kick = t.with(key, english, &[("month", &month_name(m))]).into_owned();
                    let list = ids.iter().map(|id| gloss(id, t)).collect::<Vec<_>>().join(", ");
                    view! {
                        <p>
                            <span class="rs-turn-kick">{kick}</span>
                            " "
                            {list}
                        </p>
                    }
                })
            };
            let turning = (!produce.arriving.is_empty() || !produce.leaving.is_empty()).then(|| {
                view! {
                    <div class="rs-turn">
                        {turn(&produce.arriving, "reservations.max.arriving", "Arriving in {{month}}", month.1 % 12 + 1)}
                        {turn(&produce.leaving, "reservations.max.leaving", "Leaving with {{month}}", week.month.1)}
                    </div>
                }
            });
            let ribbon = ribbon_path(Ribbon {
                seed: 70 + wi as u32,
                x1: 20.0,
                y1: 4.0,
                x2: 20.0,
                y2: 396.0,
                w: 20.0,
                amp: Some(9.0),
                t: 0.0,
            });
            view! {
                <article class="rs-week" style=format!("--tilt:{}deg", tilts[wi % 6])>
                    {paper(320 + wi as u32, tones[wi % 4], 10.0, 460.0, 760.0)}
                    <h3 class="rs-week-no">
                        <svg viewBox="0 0 40 400" preserveAspectRatio="none" aria-hidden="true" class="rs-week-ribbon">
                            <path d=ribbon></path>
                        </svg>
                        <span class="rs-week-text">
                            {t.with("reservations.max.week", "Week {{n}}", &[("n", &week.week)]).into_owned()}
                        </span>
                    </h3>
                    <ul class="rs-wnights">{nights}</ul>
                    <div class="rs-basket">
                        <p class="rs-pick">
                            {shape("rs-pick-shape", splat(90 + wi as u32, 6))}
                            <span class="rs-pick-kick">{t.s("reservations.max.pick", "Kitchen’s pick")}</span>
                            <span class="rs-pick-name">{gloss(produce.pick, t)}</span>
                            <span class="rs-pick-sv" lang="sv">{produce_sv(produce.pick)}</span>
                        </p>
                        <p class="rs-season-kick">{t.s("reservations.max.inSeason", "In season")}</p>
                        <ul class="rs-crops">{crops}</ul>
                        {turning}
                    </div>
                </article>
                {(wi + 1 < count || count % 2 == 1).then(|| week_pics(wi))}
            }
        })
        .collect_view();
    view! {
        <section class="rs-sec rs-alm" aria-labelledby="rs-alm-title">
            {back(&["starstorm", "vegsheet", "crazyquilt", "circusgame", "trifid"], SIDE_SIZES, false, 83, 1730.0, 1920.0)}
            {pics(&ALM, 260, false, t)}
            <div class="rs-alm-in">
                <p class="rs-alm-kick">
                    {shape("rs-splat", splat(17, 6))}
                    <span class="rs-stamp-text">{t.s("reservations.max.almKick", "The almanac")}</span>
                </p>
                <h2 id="rs-alm-title" class="rs-fill-title">
                    {t.s("reservations.max.almTitle", "Moons, names, turnips.")}
                </h2>
                <div class="rs-frags">
                    <p class="rs-frag rs-frag-a">
                        {slip(301, "gold")}
                        <span>{t.s("reservations.max.almLede1", "Every night of the open month has a moon and a name day.")}</span>
                    </p>
                    <p class="rs-frag rs-frag-b">
                        {slip(302, "mint")}
                        <span>
                            {t.s("reservations.max.almLede2", "In Sweden a name has its own day in the almanac, and the people who carry it are congratulated.")}
                        </span>
                    </p>
                    <p class="rs-frag rs-frag-c">
                        {slip(303, "candy")}
                        <span>
                            {t.s("reservations.max.almLede3", "The vegetables are what the Swedish calendar has in season that week. The kitchen picks one.")}
                        </span>
                    </p>
                </div>
                <div class="rs-weeks">{slips}</div>
                <p class="rs-alm-src">
                    {paper(340, "cream", 6.0, 600.0, 64.0)}
                    <span>
                        {t.s(
                            "reservations.max.almSources",
                            "Name days from the Swedish Academy’s almanac. Produce from Arla’s calendar of the season. Moons reckoned for the first seating.",
                        )}
                    </span>
                </p>
            </div>
        </section>
    }
    .into_any()
}

/// The page at an instant: it names today and the open month, both read in Göteborg.
fn page(now: i64) -> AnyView {
    let t = use_t(NS);
    let today = hours::stockholm_now(now).date();
    view! {
        <div class="rp-page rp-p-res">
            {head(t, today)}
            {bolt(3, "gold")}
            <section class="rs-sec rs-bookwrap" aria-labelledby="rp-book">
                {back(&["ledger", "tarocchi", "marbled", "vegsheet"], SIDE_SIZES, false, 19, 789.0, 1591.0)}
                <h2 id="rp-book" class="rs-sr">
                    {t.s("book.cta", "Request a table")}
                </h2>
                <div class="rs-book-grid">
                    <div class="rs-side rs-side-a">{pics(&BOOK_LEFT, 100, false, t)}</div>
                    <div class="rs-calmfield">
                        {paper(111, "cream", 9.0, 760.0, 1400.0)}
                        {pics(&BOOK_FRONT, 120, false, t)}
                        {ledger(t, now)}
                    </div>
                    <div class="rs-side rs-side-b">{pics(&BOOK_RIGHT, 130, false, t)}</div>
                </div>
            </section>
            {bolt(8, "cyan")}
            {margin(t)}
            {bolt(13, "scarlet")}
            {rules(t)}
            {bolt(21, "lime")}
            {almanac(t, booking::bookable_month(now))}
        </div>
    }
    .into_any()
}
