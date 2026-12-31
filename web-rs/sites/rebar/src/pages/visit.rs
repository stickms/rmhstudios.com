//! `/rebar-rutabaga/visit` (`VisitPage.tsx`, `visit-copy.ts`): a travel-poster wall. The server draws the sign, the
//! sunset and the season for the instant of the request; `browser/visit.rs` keeps them current from the words in the
//! `data-` attributes.

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{Locale, T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use crate::data::hours::{Ymd, clock_text, day_of_week, status_at, stockholm_now};
use crate::data::visit_sun::{SIGN_WORDS, Season, coming_sunset, season_at, sign_for, sunset_tonight};
use crate::data::visit_way::{
    LANDMARKS, Mode, PARKING_ROSENLUND, PARKING_SKEPPSBRON, STOPS, metres_from, walk_minutes,
};
use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Pt, Ribbon, Scribble, Splat, Star, Torn, Wobble, arrow_path, blob_path, bolt_path,
    jitter_polygon_css, js_round, polygon_css, ribbon_path, rng, scribble_path, splat_css, starburst_css,
    starburst_path, tape_css, torn_rect_path, wobble_line,
};

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    let now = crate::shell::now_ms();
    drawn(crate::shell::framed(address, page(now)))
}

/// `toFixed`: an exact half goes away from zero, which Rust's formatter does not do.
fn fixed(n: f64, digits: i32) -> String {
    let scale = 10_f64.powi(digits);
    let halves = n * 2.0_f64.powi(digits + 1);
    let tie = halves.fract() == 0.0 && (n * scale).fract().abs() == 0.5;
    let n = if tie { (n * scale + 0.5_f64.copysign(n)) / scale } else { n };
    format!("{n:.*}", digits as usize)
}

// ── words ────────────────────────────────────────────────────────────────

fn sign_word(t: T, name: &str) -> &'static str {
    match name {
        "before" => t.s("visit.signBefore", "Doors {{time}} tonight"),
        "before-sub" => t.s("visit.signBeforeSub", "Open today"),
        "doors" => t.s("visit.signDoors", "Doors open now"),
        "doors-sub" => t.s("visit.signDoorsSub", "Seating at {{time}}"),
        "open-last" => t.s("visit.signOpenLast", "Open now"),
        "open-last-sub" => t.s("visit.signOpenLastSub", "Second seating under way"),
        "open" => t.s("visit.signOpen", "Open now"),
        "open-sub" => t.s("visit.signOpenSub", "Second seating {{time}}"),
        "done" => t.s("visit.signDone", "Closed for tonight"),
        "next" => t.s("visit.signNext", "Next doors {{day}} {{time}}"),
        "private" => t.s("visit.signPrivate", "Closed today: Tuesdays are private dining"),
        "july" => t.s("visit.signJuly", "Closed for July"),
        "midsummer" => t.s("visit.signMidsummer", "Closed for midsummer"),
        "winter" => t.s("visit.signWinter", "Closed until 8 January"),
        _ => t.s("visit.signShut", "Closed today"),
    }
}

/// The seven weekdays as `Intl` names them, Sunday first.
fn weekdays(code: &str) -> [&'static str; 7] {
    match code {
        "zh" => ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"],
        "ar" => ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
        "hi" => ["रविवार", "सोमवार", "मंगलवार", "बुधवार", "गुरुवार", "शुक्रवार", "शनिवार"],
        "es" => ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
        "fr" => ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
        "pt" => ["domingo", "segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado"],
        "ru" => ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"],
        "ja" => ["日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日"],
        _ => ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    }
}

fn mode_name(t: T, mode: Mode) -> &'static str {
    match mode {
        Mode::Tram => t.s("visit.max.modeTram", "Tram"),
        Mode::Bus => t.s("visit.max.modeBus", "Bus"),
        Mode::Boat => t.s("visit.max.modeBoat", "Ferry"),
    }
}

/// A landmark's name and its one line.
fn landmark_text(t: T, id: &str) -> (&'static str, &'static str) {
    match id {
        "stenpiren" => (
            t.s("visit.max.lmStenpirenName", "Stenpiren"),
            t.s(
                "visit.max.lmStenpiren",
                "The stone pier, built in 1844 and 1845. Every archipelago boat once left from here; the river ferries still do.",
            ),
        ),
        "feskekorka" => (
            t.s("visit.max.lmFeskeName", "Feskekôrka"),
            t.s("visit.max.lmFeske", "The fish market hall, shaped like a church. Opened on 1 November 1874."),
        ),
        "stadsmuseum" => (
            t.s("visit.max.lmMuseumName", "Göteborgs stadsmuseum"),
            t.s(
                "visit.max.lmMuseum",
                "The city museum, in the East India House, built from 1747 to 1762 for the Swedish East India Company.",
            ),
        ),
        "domkyrkan" => (
            t.s("visit.max.lmDomName", "Gustavi domkyrka"),
            t.s("visit.max.lmDom", "The cathedral, by Carl Wilhelm Carlberg, consecrated on 21 May 1815."),
        ),
        "viking" => (
            t.s("visit.max.lmVikingName", "Barken Viking"),
            t.s(
                "visit.max.lmViking",
                "A four-masted steel barque, built in Copenhagen in 1906, moored in Göteborg since 1950 and now a hotel.",
            ),
        ),
        _ => (
            t.s("visit.max.lmLipName", "Lilla Bommen, “the Lipstick”"),
            t.s("visit.max.lmLip", "Ralph Erskine’s red and white tower, 86 metres to the spire, finished in 1989."),
        ),
    }
}

fn season_name(t: T, s: Season) -> &'static str {
    match s {
        Season::Spring => t.s("visit.max.spring", "Spring"),
        Season::Summer => t.s("visit.max.summer", "Summer"),
        Season::Autumn => t.s("visit.max.autumn", "Autumn"),
        Season::Winter => t.s("visit.max.winter", "Winter"),
    }
}

fn season_note(t: T, s: Season) -> &'static str {
    match s {
        Season::Spring => t.s(
            "visit.max.springNote",
            "The birch sap runs in April, eleven days of it. Come early and walk the quay in the light.",
        ),
        Season::Summer => t.s(
            "visit.max.summerNote",
            "We are shut all of July and the week of midsummer. In June the second seating leaves in daylight.",
        ),
        Season::Autumn => t.s(
            "visit.max.autumnNote",
            "Oysters come back in October. The wind comes up the river from the sea; bring a coat for the quay.",
        ),
        Season::Winter => t.s(
            "visit.max.winterNote",
            "Closed from 22 December to 7 January. The doors open in the dark, and the river ferries run all winter.",
        ),
    }
}

fn season_sun_line(t: T, s: Season) -> &'static str {
    match s {
        Season::Spring => t.s("visit.max.springSun", "Sunset on the March equinox: {{time}}."),
        Season::Summer => t.s("visit.max.summerSun", "Sunset on the June solstice: {{time}}."),
        Season::Autumn => t.s("visit.max.autumnSun", "Sunset on the September equinox: {{time}}."),
        Season::Winter => t.s("visit.max.winterSun", "Sunset on the December solstice: {{time}}."),
    }
}

/// Captions: what each captioned picture is, from its record.
fn caption(t: T, name: &str) -> &'static str {
    match name {
        "packhus" => {
            t.s("visit.max.capPackhus", "Packhusplatsen, three hundred metres from the door, on an old postcard.")
        }
        "hamngatorne" => t.s(
            "visit.max.capHamngator",
            "Norra and Södra Hamngatan along the Great Harbour Canal, a photochrom by Photoglob.",
        ),
        "calypso" => t.s(
            "visit.max.capCalypso",
            "Emigrants boarding the Wilson Line steamer Calypso at Göteborg, for England and America.",
        ),
        "geese" => t.s("visit.max.capGeese", "Wild Geese, from a screen by Kano Sanraku (1559 to 1635)."),
        "farewell" => t.s(
            "visit.max.capFarewell",
            "Farewell to home: emigrants on a steamer at Göteborg, bound for England and America.",
        ),
        "mitsuke" => {
            t.s("visit.max.capMitsuke", "Hiroshige, the ferry over the Tenryu at Mitsuke, from the Tokaido stations.")
        }
        "aurora" => t.s(
            "visit.max.capAurora",
            "The northern lights over the Earth, photographed from the International Space Station.",
        ),
        "timetable" => {
            t.s("visit.max.capTimetable", "Consolidated railroad timetables, a broadsheet in the Library of Congress.")
        }
        "brewer" => t.s("visit.max.capBrewer", "The ship John W. Brewer under full sail, about 1845."),
        _ => t.s("visit.max.capGull", "Audubon’s Black-backed Gull, from The Birds of America."),
    }
}

// ── shapes ───────────────────────────────────────────────────────────────

/// A closed outline in percentages whose every edge is broken into `k` wandering steps: no edge runs true.
fn jagged(corners: &[Pt], seed: u32, amp: f64, k: usize) -> String {
    let mut r = rng(seed);
    let mut out = Vec::with_capacity(corners.len() * k);
    for (i, &(ax, ay)) in corners.iter().enumerate() {
        let (bx, by) = corners[(i + 1) % corners.len()];
        for j in 0..k {
            let f = j as f64 / k as f64;
            let edge = if j == 0 { 0.0 } else { 1.0 };
            let x = ax + (bx - ax) * f + (r.next() - 0.5) * amp * edge;
            let y = ay + (by - ay) * f + (r.next() - 0.5) * amp * edge;
            out.push(format!("{}% {}%", fixed(x, 1), fixed(y, 1)));
        }
    }
    format!("polygon({})", out.join(", "))
}

#[derive(Clone, Copy)]
enum Shape {
    Torn,
    Rag,
    Blob,
    Burst,
    Splat,
    Tape,
    Tag,
    Ticket,
    Shield,
}

fn shape_css(shape: Shape, seed: u32) -> String {
    match shape {
        Shape::Torn => jitter_polygon_css(Jitter { seed, tear: 2.4, per_side: 20, t: 0.0 }),
        Shape::Rag => jitter_polygon_css(Jitter { seed, tear: 9.0, per_side: 20, t: 0.0 }),
        Shape::Blob => polygon_css(Poly { seed, roughness: 0.18, spikes: 0.03, ..Default::default() }),
        Shape::Burst => starburst_css(Star { seed, rays: 18, inner: 0.78, jitter: 0.18, ..Default::default() }),
        Shape::Splat => splat_css(Splat { seed, fingers: 6, ..Default::default() }),
        Shape::Tape => tape_css(seed),
        Shape::Tag => jagged(&[(0.0, 50.0), (9.0, 2.0), (100.0, 0.0), (99.0, 100.0), (9.0, 98.0)], seed, 1.6, 8),
        Shape::Ticket => jagged(
            &[
                (4.0, 0.0),
                (96.0, 1.0),
                (100.0, 8.0),
                (99.0, 44.0),
                (95.0, 50.0),
                (100.0, 56.0),
                (100.0, 92.0),
                (96.0, 100.0),
                (3.0, 99.0),
                (0.0, 92.0),
                (1.0, 56.0),
                (5.0, 50.0),
                (0.0, 44.0),
                (0.0, 8.0),
            ],
            seed,
            1.1,
            5,
        ),
        Shape::Shield => {
            jagged(&[(2.0, 3.0), (50.0, 0.0), (98.0, 4.0), (100.0, 70.0), (52.0, 100.0), (0.0, 72.0)], seed, 1.4, 10)
        }
    }
}

/// A slip of paper behind words. Decorative: the words are its sibling, so links and focus rings are never clipped.
fn paper(kind: &str, shape: Shape, seed: u32) -> impl IntoView + use<> {
    view! {
        <span aria-hidden="true" class=format!("rv-paper rv-paper-{kind} ") style=format!("clip-path:{}", shape_css(shape, seed))></span>
    }
}

// ── pictures ─────────────────────────────────────────────────────────────

const DIR: &str = "/rebar-rutabaga/collage/visit";

/// Each picture: its two output widths, the height of the larger, and whether it is cut out (alpha).
struct Pic {
    w: [u32; 2],
    h: u32,
    cut: bool,
}

fn pic(name: &str) -> Pic {
    let (small, big, h) = match name {
        "packhus" => (380, 760, 400),
        "hamngatorne" => (600, 1200, 900),
        "gustavadolf" => (320, 640, 424),
        "lindholmen" => (300, 600, 541),
        "calypso" => (280, 560, 525),
        "boattrain" => (260, 520, 723),
        "jamaica" => (260, 520, 654),
        "balloon" => (210, 420, 720),
        "ticket" => (180, 360, 948),
        "map1755" => (600, 1200, 1271),
        "situation" => (600, 1200, 993),
        "geese" => (360, 720, 328),
        "pipit" => (180, 360, 309),
        "swallow" => (180, 360, 273),
        "aurora" => (600, 1200, 480),
        "stockholm" => (450, 900, 912),
        "seashell" => (180, 360, 425),
        "greateastern" => (320, 640, 450),
        "poppy" => (180, 360, 503),
        "eddystone" => (210, 420, 505),
        "timetable" => (450, 900, 663),
        "caleuro" => (280, 560, 588),
        "farewell" => (280, 560, 519),
        "hinriksberg" => (280, 560, 508),
        "fishfleet" => (280, 560, 503),
        "storacanal" => (280, 560, 513),
        "poseidon" => (280, 560, 400),
        "corbiere" => (320, 640, 449),
        "kungstradgarden" => (320, 640, 433),
        "floatingdock" => (280, 560, 521),
        "atlascard" => (230, 460, 316),
        "murielcard" => (230, 460, 329),
        "reckoning" => (320, 640, 470),
        "prussia" => (180, 360, 536),
        "janetudor" => (320, 640, 498),
        "mitsuke" => (320, 640, 478),
        "maisaka" => (320, 640, 468),
        "mishima" => (320, 640, 410),
        "amsteamship" => (380, 760, 375),
        "gull" => (180, 360, 433),
        "herringnet" => (380, 760, 421),
        "clouds" => (450, 900, 739),
        "scarab" => (180, 360, 470),
        "zodiaque" => (260, 520, 698),
        "vulture" => (180, 360, 513),
        "collioure" => (320, 640, 400),
        "chicagoplan" => (450, 900, 1145),
        "handkerchief" => (380, 760, 648),
        "baltic" => (450, 900, 479),
        "earthobs" => (450, 900, 479),
        "inkwash" => (380, 760, 637),
        "york" => (450, 900, 449),
        "feldspar" => (180, 360, 405),
        "amethyst" => (180, 360, 291),
        "kiteboy" => (380, 760, 293),
        "swallowa" => (180, 360, 292),
        "swallowb" => (180, 360, 241),
        "swallowc" => (180, 360, 264),
        "swallowd" => (180, 360, 220),
        "hydrangea" => (320, 640, 437),
        "fleuve" => (180, 360, 204),
        "duck" => (180, 360, 430),
        "shrike" => (180, 360, 468),
        "dividers" => (180, 360, 305),
        "brewer" => (380, 760, 547),
        "station" => (320, 640, 354),
        "racer" => (380, 760, 463),
        _ => (450, 900, 552),
    };
    let cut = matches!(
        name,
        "ticket"
            | "pipit"
            | "swallow"
            | "seashell"
            | "poppy"
            | "gull"
            | "scarab"
            | "vulture"
            | "feldspar"
            | "amethyst"
            | "swallowa"
            | "swallowb"
            | "swallowc"
            | "swallowd"
            | "fleuve"
            | "duck"
            | "shrike"
            | "dividers"
    );
    Pic { w: [small, big], h, cut }
}

fn img(name: &str, sizes: &'static str, eager: bool, mask: Option<String>) -> impl IntoView + use<> {
    let p = pic(name);
    let [a, b] = p.w;
    view! {
        <img
            src=format!("{DIR}/{name}-{a}.webp")
            srcset=format!("{DIR}/{name}-{a}.webp {a}w, {DIR}/{name}-{b}.webp {b}w")
            sizes=sizes
            width=b
            height=p.h
            alt=""
            loading=if eager { "eager" } else { "lazy" }
            decoding="async"
            style=mask.map(|m| format!("clip-path:{m}"))
        />
    }
}

/// Where a loose picture sits in its section: inline-start and block-start offsets and width as percentages of the
/// section (desktop, then phone), and a turn in degrees.
type Place = [i32; 7];

/// A loose picture in a section's collage. `motion` is empty for one that holds still.
fn loose(
    name: &str,
    at: Place,
    layer: &str,
    seed: u32,
    shape: Shape,
    eager: bool,
    motion: &str,
) -> impl IntoView + use<> {
    let p = pic(name);
    let mask = (!p.cut).then(|| shape_css(shape, seed));
    let [x, y, w, mx, my, mw, rot] = at;
    let motion = if motion.is_empty() { String::new() } else { format!(" rv-m-{motion}") };
    view! {
        <span
            class=format!("rv-loose rv-{layer}{motion}")
            style=format!("--x:{x}%;--y:{y}%;--w:{w}%;--mx:{mx}%;--my:{my}%;--mw:{mw}%;--r:{rot}deg")
            aria-hidden="true"
        >
            <span class="rv-move">{img(name, "(max-width: 640px) 40vw, 18vw", eager, mask)}</span>
        </span>
    }
}

fn mid(name: &str, seed: u32, at: Place, shape: Shape, motion: &str) -> AnyView {
    loose(name, at, "mid", seed, shape, false, motion).into_any()
}

fn cut(name: &str, seed: u32, at: Place, motion: &str) -> AnyView {
    loose(name, at, "cut", seed, Shape::Torn, false, motion).into_any()
}

/// A captioned picture in the flow of a section: the picture is decorative, the caption sits on a paper slip.
fn poster(
    t: T,
    name: &'static str,
    seed: u32,
    class: &str,
    shape: Shape,
    kind: &str,
    cap_shape: Shape,
) -> impl IntoView + use<> {
    let p = pic(name);
    let mask = (!p.cut).then(|| shape_css(shape, seed));
    view! {
        <figure class=format!("rv-poster {class}")>
            <span class="rv-poster-pic" aria-hidden="true">{img(name, "(max-width: 640px) 80vw, 30vw", false, mask)}</span>
            <figcaption class="rv-cap">
                // the slip casts the poster's shadow from a box of its own: see .rv-cast
                <span class="rv-cast" aria-hidden="true">{paper(kind, cap_shape, seed + 900)}</span>
                <span dir="auto">{caption(t, name)}</span>
            </figcaption>
        </figure>
    }
}

/// The pictures the background walls are pasted from.
const WALL_POOL: [&str; 41] = [
    "hamngatorne",
    "situation",
    "map1755",
    "stockholm",
    "timetable",
    "chicagoplan",
    "handkerchief",
    "herringnet",
    "inkwash",
    "zodiaque",
    "amsteamship",
    "greateastern",
    "calypso",
    "farewell",
    "storacanal",
    "lindholmen",
    "hinriksberg",
    "fishfleet",
    "racer",
    "brewer",
    "mishima",
    "maisaka",
    "mitsuke",
    "collioure",
    "janetudor",
    "reckoning",
    "kungstradgarden",
    "gustavadolf",
    "packhus",
    "station",
    "floatingdock",
    "caleuro",
    "kiteboy",
    "corbiere",
    "poseidon",
    "boattrain",
    "jamaica",
    "eddystone",
    "prussia",
    "atlascard",
    "murielcard",
];

/// The back layer of a section: a fly-posted wall.
fn wall(seed: u32, eager: usize, n: usize) -> impl IntoView + use<> {
    let mut r = rng(seed * 977 + 3);
    let cells: Vec<_> = (0..n)
        .map(|i| {
            let big = r.next() < 0.2;
            let w = if big { 32.0 + r.next() * 18.0 } else { 11.0 + r.next() * 15.0 };
            let cx = ((i as f64 * 0.6180339887 + f64::from(seed) * 0.137) % 1.0) * 112.0 - 6.0;
            let y = ((i as f64 + r.next() * 1.6 - 0.6) / n as f64) * 100.0 - 3.0;
            let narrow = (w * 2.3).min(96.0);
            let style = format!(
                "--x:{}%;--y:{}%;--w:{}%;--mx:{}%;--mw:{}%;--r:{}deg;z-index:{}",
                fixed(cx - w / 2.0, 1),
                fixed(y, 1),
                fixed(w, 1),
                fixed(cx - narrow / 2.0, 1),
                fixed(narrow, 1),
                fixed((r.next() - 0.5) * 14.0, 1),
                if big { 0 } else { 1 },
            );
            let name = WALL_POOL[(seed as usize * 7 + i * 5) % WALL_POOL.len()];
            let p = pic(name);
            view! {
                <span class="rv-wall-c" style=style>
                    <img
                        class=format!("rv-wc-{}", (i * 3 + seed as usize) % 8)
                        src=format!("{DIR}/{name}-{}.webp", p.w[0])
                        width=p.w[0]
                        height=js_round(f64::from(p.h * p.w[0]) / f64::from(p.w[1])) as u32
                        alt=""
                        loading=if i < eager { "eager" } else { "lazy" }
                        decoding="async"
                    />
                    {(i % 5 == 2).then(|| view! { <span class="rv-wall-peel"></span> })}
                </span>
            }
        })
        .collect();
    view! { <div class="rv-wall">{cells}</div> }
}

/// A set of loose pictures for a section, behind (and at the edges of) its words.
fn collage(children: Vec<AnyView>) -> impl IntoView + use<> {
    view! { <div class="rv-collage " aria-hidden="true">{children}</div> }
}

// ── hand-drawn strokes ───────────────────────────────────────────────────

/// A stroke through a list of points: each step a short wobbling run of straight steps.
fn scribble(points: &[Pt], seed: u32, amp: f64, step: f64) -> String {
    points
        .windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
            let seed = seed + (i as u32 + 1) * 7;
            wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: Some(step), t: 0.0 })
        })
        .collect()
}

/// Points round an oval, as a polyline.
fn oval(cx: f64, cy: f64, rx: f64, ry: f64, n: u32, a0: f64, a1: f64) -> Vec<Pt> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * f64::from(i) / f64::from(n);
            (cx + a.cos() * rx, cy + a.sin() * ry)
        })
        .collect()
}

fn picto_strokes(kind: &str) -> Vec<Vec<Pt>> {
    use std::f64::consts::PI;
    match kind {
        "access" => vec![
            vec![(3.0, 20.0), (21.0, 20.0)],
            vec![(5.0, 20.0), (5.0, 11.0), (12.0, 5.0), (19.0, 11.0), (19.0, 20.0)],
            vec![(9.0, 20.0), (9.0, 14.0), (15.0, 14.0), (15.0, 20.0)],
        ],
        "coat" => vec![
            vec![(9.0, 3.0), (4.0, 6.0), (5.0, 20.0), (10.0, 20.0), (10.0, 9.0)],
            vec![(15.0, 3.0), (20.0, 6.0), (19.0, 20.0), (14.0, 20.0), (14.0, 9.0)],
            oval(12.0, 3.0, 3.0, 2.0, 8, 0.0, PI),
        ],
        "lamp" => {
            let mut bulb = oval(12.0, 10.0, 6.0, 6.0, 12, PI * 0.75, PI * 2.25);
            bulb.extend([(15.0, 14.0), (15.0, 18.0), (9.0, 18.0), (9.0, 14.0)]);
            vec![vec![(9.0, 18.0), (15.0, 18.0)], vec![(10.0, 21.0), (14.0, 21.0)], bulb]
        }
        _ => vec![
            vec![(4.0, 6.0), (20.0, 6.0), (20.0, 20.0), (4.0, 20.0), (4.0, 6.0)],
            vec![(4.0, 11.0), (20.0, 11.0)],
            vec![(8.0, 3.0), (8.0, 8.0)],
            vec![(16.0, 3.0), (16.0, 8.0)],
            vec![(8.0, 15.0), (11.0, 18.0)],
            vec![(11.0, 15.0), (8.0, 18.0)],
        ],
    }
}

/// A 24-unit pictogram, drawn by hand; aria-hidden, the panel carries the words.
fn pictogram(kind: &str, seed: u32) -> impl IntoView + use<> {
    let strokes: Vec<_> = picto_strokes(kind)
        .iter()
        .enumerate()
        .map(|(i, s)| view! { <path class="rv-pic-ink" d=scribble(s, seed + i as u32 * 13, 0.35, 0.9)></path> })
        .collect();
    let blot = blob_path(Blob {
        seed: seed + 5,
        cx: 12.0,
        cy: 12.0,
        r: 11.0,
        roughness: 0.24,
        spikes: 0.08,
        ..Default::default()
    });
    view! {
        <svg class="rv-pic" viewBox="0 0 24 24" fill="none" aria-hidden="true" focusable="false">
            <path class="rv-pic-blot" d=blot></path>
            {strokes}
        </svg>
    }
}

// ── the oversized address ────────────────────────────────────────────────

/// The address, large, its letters filled with the 1755 map; below 520px it breaks as Verkstads-gatan.
fn big_address(text: &'static str) -> impl IntoView + use<> {
    // `^(.*?)(gatan)(.*)$`, any case.
    let split = text.to_ascii_lowercase().find("gatan");
    let filled = match split {
        Some(at) => {
            let (head, rest) = text.split_at(at);
            view! {
                <span class="rv-a1">{head}<span class="rv-hy">"-"</span></span>
                <span class="rv-a2">{rest}</span>
            }
            .into_any()
        }
        None => text.into_any(),
    };
    view! {
        <h1 class="rv-address" dir="ltr">
            <span class="rv-sr">{text}</span>
            <span aria-hidden="true" class="rv-address-fill">{filled}</span>
        </h1>
    }
}

// ── the street plan ──────────────────────────────────────────────────────

/// The route from the side street to the door, as a polyline in plan units. `browser/visit.rs` has the same.
const ROUTE: [Pt; 11] = [
    (671.0, 46.0),
    (667.0, 140.0),
    (673.0, 240.0),
    (668.0, 340.0),
    (664.0, 438.0),
    (612.0, 452.0),
    (540.0, 446.0),
    (470.0, 454.0),
    (416.0, 448.0),
    (409.0, 400.0),
    (414.0, 342.0),
];
const CHEV_GAP: f64 = 34.0;

fn route_length() -> f64 {
    ROUTE.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum()
}

/// A chevron at distance `s` along the route: position and heading.
fn along(s: f64) -> String {
    let mut left = s;
    for (i, pair) in ROUTE.windows(2).enumerate() {
        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
        let len = (bx - ax).hypot(by - ay);
        if left <= len || i == ROUTE.len() - 2 {
            let f = (left / len).min(1.0);
            let deg = (by - ay).atan2(bx - ax) * 180.0 / std::f64::consts::PI;
            return format!(
                "translate({} {}) rotate({})",
                fixed(ax + (bx - ax) * f, 1),
                fixed(ay + (by - ay) * f, 1),
                fixed(deg, 1)
            );
        }
        left -= len;
    }
    String::new()
}

fn street(t: T) -> impl IntoView + use<> {
    let ribbon = |seed, x1, y1, x2, y2, w, amp| ribbon_path(Ribbon { seed, x1, y1, x2, y2, w, amp: Some(amp), t: 0.0 });
    let torn = |seed, w, h, tear, per_side| {
        torn_rect_path(Torn { seed, w, h, tear: Some(tear), per_side, ..Default::default() })
    };
    let line = |seed, x1, y1, x2, y2, amp, step| {
        wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: Some(step), t: 0.0 })
    };
    let bays: Vec<_> = [470.0, 500.0, 530.0, 560.0, 590.0]
        .into_iter()
        .enumerate()
        .map(|(i, x)| view! { <path class="rv-bays" d=line(50 + i as u32, x, 342.0, x, 388.0, 1.6, 3.0)></path> })
        .collect();
    let chevrons: Vec<_> = (0..(route_length() / CHEV_GAP).floor() as u32)
        .map(|i| view! { <path class="rv-chev" d="M-8 -9L4 0L-8 9" transform=along(f64::from(i) * CHEV_GAP)></path> })
        .collect();
    let hatch = scribble_path(Scribble { seed: 47, x: 206.0, y: 336.0, w: 228.0, h: 78.0, loops: 14 });
    let here =
        starburst_path(Star { seed: 49, cx: 412.0, cy: 330.0, r: 24.0, rays: 12, inner: 0.5, jitter: 0.3, t: 0.0 });
    let arrow = arrow_path(Arrow { seed: 61, x1: 500.0, y1: 176.0, x2: 426.0, y2: 314.0, w: 7.0, head: 3.0 });
    let alt = t.s(
        "visit.planAlt",
        "Plan of the block: the foundry hall on Verkstadsgatan, the weighbridge apron and entrance on the street side, four parking spaces on the apron, the pattern shop at the north end.",
    );
    view! {
        <svg class="rv-street" viewBox="40 0 760 500" role="img" aria-label=alt>
            <path class="rv-river" d=ribbon(62, 20.0, 26.0, 620.0, 22.0, 34.0, 9.0)></path>
            <path class="rv-road" d=ribbon(41, 20.0, 450.0, 790.0, 450.0, 66.0, 7.0)></path>
            <path class="rv-road" d=ribbon(42, 670.0, 10.0, 670.0, 440.0, 62.0, 6.0)></path>
            <path id="rv-road-label" class="rv-none" d=line(43, 100.0, 476.0, 640.0, 476.0, 5.0, 20.0)></path>
            <g transform="translate(120 120)"><path class="rv-block" d=torn(44, 440.0, 210.0, 5.0, 30)></path></g>
            <g transform="translate(120 52)"><path class="rv-block rv-block-b" d=torn(45, 270.0, 68.0, 4.0, 24)></path></g>
            <g transform="translate(200 330)"><path class="rv-hazard" d=torn(46, 240.0, 90.0, 4.0, 26)></path></g>
            <path class="rv-hatch" d=hatch></path>
            <path class="rv-door" d=line(48, 392.0, 331.0, 432.0, 331.0, 1.2, 3.0)></path>
            {bays}
            <path class="rv-trail" d=scribble(&ROUTE, 60, 2.2, 8.0)></path>
            <g class="rv-lab">
                <text x="300" y="214" text-anchor="middle" class="rv-lab-l">{t.s("visit.planHall", "Foundry hall")}</text>
                <text x="255" y="94" text-anchor="middle">{t.s("visit.planPatterns", "Pattern shop")}</text>
                <text x="210" y="372" class="rv-lab-b">{t.s("visit.planBridge", "Weighbridge")}</text>
                <text x="530" y="410" text-anchor="middle">"P"</text>
                <text class="rv-lab-road">
                    <textPath href="#rv-road-label">{t.s("visit.planStreet", "Verkstadsgatan")}</textPath>
                </text>
                <text x="712" y="210" text-anchor="middle" transform="rotate(-90 712 210)" class="rv-lab-road" dominant-baseline="middle">
                    {t.s("visit.planCross", "side street")}
                </text>
                <text x="556" y="160" text-anchor="end" class="rv-lab-here">{t.s("visit.max.here", "You are here")}</text>
            </g>
            <path class="rv-arrow" d=arrow></path>
            <g class="rv-march">{chevrons}</g>
            <path class="rv-here" d=here></path>
        </svg>
    }
}

// ── the page ─────────────────────────────────────────────────────────────

/// What the sign, the clock, the sunset and the season say at an instant.
struct Live {
    main: String,
    sub: String,
    lit: bool,
    clock: String,
    sunset: String,
    sun_line: Option<String>,
    season: Season,
    /// Each season's line about its coming sunset.
    season_lines: [String; 4],
}

fn live(t: T, now: i64) -> Live {
    let status = status_at(now);
    let sign = sign_for(status);
    let code = Locale::current().code;
    let day = |d: Ymd| weekdays(code)[day_of_week(d) as usize];
    let fill = |name, time: Option<u32>| {
        let mut out = sign_word(t, name).to_owned();
        if let Some(d) = sign.day {
            out = out.replace("{{day}}", day(d));
        }
        if let Some(min) = time {
            out = out.replace("{{time}}", &clock_text(min));
        }
        out
    };
    let sunset = sunset_tonight(now);
    let sun_line = sunset.map(|s| {
        let line = if s.before_doors >= 0 {
            t.s("visit.max.sunBefore", "The sun is down {{n}} minutes before the first doors.")
        } else {
            t.s("visit.max.sunAfter", "The sun is still up {{n}} minutes after the first doors.")
        };
        line.replace("{{n}}", &s.before_doors.abs().to_string())
    });
    Live {
        main: fill(sign.main, sign.main_time),
        sub: fill(sign.sub, sign.sub_time),
        lit: matches!(status, crate::data::hours::Status::Doors { .. } | crate::data::hours::Status::Seating { .. }),
        clock: t.s("visit.max.clock", "Stockholm {{time}}").replace("{{time}}", &clock_text(stockholm_now(now).min)),
        sunset: sunset.map_or_else(|| "—".to_owned(), |s| clock_text(s.min)),
        sun_line,
        season: season_at(now),
        season_lines: Season::ALL.map(|s| {
            let time = coming_sunset(now, s).map_or_else(String::new, |x| clock_text(x.min));
            season_sun_line(t, s).replace("{{time}}", &time)
        }),
    }
}

fn head(t: T, l: &Live) -> impl IntoView + use<> {
    let address_line = t.s("site.footer.street", "Verkstadsgatan 4, 417 07 Göteborg, Sverige");
    // `replace(/^[^,]+,\s*/, '')`
    let town = address_line
        .split_once(',')
        .filter(|(first, _)| !first.is_empty())
        .map_or(address_line, |(_, rest)| rest.trim_start());
    let layers = vec![
        wall(1, 10, 64).into_any(),
        loose("boattrain", [1, 3, 14, 70, 1, 30, -5], "mid", 4, Shape::Torn, true, "flap").into_any(),
        loose("jamaica", [84, 2, 15, 1, 30, 26, 6], "mid", 5, Shape::Tape, true, "peel").into_any(),
        loose("poseidon", [64, 60, 17, 68, 62, 32, -4], "mid", 6, Shape::Blob, true, "flap").into_any(),
        loose("kungstradgarden", [2, 70, 18, 0, 90, 40, 4], "mid", 7, Shape::Ticket, true, "peel").into_any(),
        loose("packhus", [82, 70, 17, 60, 92, 40, -7], "mid", 8, Shape::Torn, true, "flap").into_any(),
        loose("ticket", [90, 38, 8, 84, 40, 15, 14], "cut", 9, Shape::Torn, true, "bob").into_any(),
        loose("gull", [15, 46, 8, 2, 52, 18, -8], "cut", 10, Shape::Torn, true, "drift").into_any(),
    ];
    let birds: Vec<_> = ["swallowa", "swallowb", "swallowc", "swallowd"]
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            let height = js_round(f64::from(pic(n).h) * 180.0 / 360.0) as u32;
            view! {
                <span class=format!("rv-bird rv-bird-{i}")>
                    <img src=format!("{DIR}/{n}-180.webp") width="180" height=height alt="" decoding="async"/>
                </span>
            }
        })
        .collect();
    let ticks = || {
        STOPS
            .iter()
            .flat_map(|s| s.lines.iter().map(move |l| (s, l)))
            .enumerate()
            .map(|(i, (s, &(mode, line)))| {
                let words = format!("{} {line} · {} · {}′", mode_name(t, mode), s.name, walk_minutes(s.at));
                view! { <span class=format!("rv-tick rv-tick-{}", i % 4)>{words}</span> }
            })
            .collect::<Vec<_>>()
    };
    let ticker = (0..2).map(|_| view! { <span>{ticks()}</span> }).collect_view();
    let lede_clip = polygon_css(Poly { seed: 16, roughness: 0.18, ..Default::default() });
    let ribbon =
        ribbon_path(Ribbon { seed: 14, x1: 4.0, y1: 30.0, x2: 396.0, y2: 30.0, w: 52.0, amp: Some(4.0), t: 0.0 });
    let lamp = starburst_css(Star { seed: 18, rays: 10, inner: 0.6, jitter: 0.25, ..Default::default() });
    view! {
        <header class="rv-sec rv-head">
            {collage(layers)}
            <div class="rv-birds" aria-hidden="true">{birds}</div>
            <div class="rv-head-grid">
                <p class="rv-vert">{paper("navy", Shape::Tape, 11)}<span>{t.s("visit.kicker", "Visit")}</span></p>
                <div class="rv-addr">
                    {paper("sun", Shape::Torn, 12)}
                    {big_address(t.s("visit.addressBig", "Verkstadsgatan 4"))}
                    <p class="rv-town" dir="auto">{paper("pink", Shape::Tag, 13)}<span>{town}</span></p>
                </div>
                <p class="rv-title" dir="auto">
                    <span class="rv-ribbon" aria-hidden="true">
                        <svg viewBox="0 0 400 60" preserveAspectRatio="none" focusable="false"><path d=ribbon></path></svg>
                    </span>
                    <span class="rv-title-t">{t.s("visit.title", "Verkstadsgatan 4. The door by the weighbridge.")}</span>
                </p>
                <div class="rv-lede">
                    {paper("news", Shape::Torn, 15)}
                    <span class="rv-lede-pic" aria-hidden="true" style=format!("shape-outside:{lede_clip};clip-path:{lede_clip}")>
                        {img("balloon", "140px", true, None)}
                    </span>
                    <p dir="auto">
                        {t.s(
                            "visit.lede",
                            "A low brick hall with a corrugated roof and no sign larger than a dinner plate. If you can see a lorry scale set into the pavement, you are here.",
                        )}
                    </p>
                </div>

                <section class="rv-sign" aria-label=t.s("visit.signLabel", "Are we open")>
                    {paper("navy", Shape::Shield, 17)}
                    <p class="rv-sign-k">
                        <span class="rv-lamp" data-lit=l.lit.to_string() aria-hidden="true" style=format!("clip-path:{lamp}")></span>
                        {t.s("visit.signKicker", "The sign")}
                    </p>
                    <p class="rv-sign-main" role="status" dir="auto">{l.main.clone()}</p>
                    <p class="rv-sign-sub" dir="auto">{l.sub.clone()}</p>
                    <p class="rv-stamp">{l.clock.clone()}</p>
                </section>

                <section class="rv-hours" aria-labelledby="rv-hours-h">
                    {paper("mint", Shape::Tag, 19)}
                    <h2 id="rv-hours-h" class="rv-k">{t.s("visit.doors", "Doors open")}</h2>
                    <p class="rv-hours-t" dir="ltr"><bdi>"17:15"</bdi><span class="rv-sr">" / "</span><bdi>"20:30"</bdi></p>
                    <p class="rv-hours-s">{t.s("visit.doorsDays", "Wednesday to Saturday")}</p>
                </section>
            </div>

            <div class="rv-ticker" aria-hidden="true">
                {paper("navy", Shape::Tape, 20)}
                <div class="rv-ticker-run">{ticker}</div>
            </div>
        </header>
    }
}

fn map(t: T) -> impl IntoView + use<> {
    let layers = vec![
        wall(2, 0, 84).into_any(),
        mid("storacanal", 23, [1, 4, 17, 64, 1, 34, -6], Shape::Blob, "flap"),
        mid("lindholmen", 24, [83, 3, 16, 0, 22, 30, 5], Shape::Ticket, "peel"),
        mid("atlascard", 25, [2, 62, 15, 70, 60, 28, 7], Shape::Tape, "flap"),
        mid("murielcard", 26, [85, 60, 14, 0, 72, 28, -5], Shape::Torn, "peel"),
        mid("station", 27, [3, 34, 14, 66, 88, 34, 3], Shape::Splat, ""),
        cut("dividers", 28, [88, 36, 9, 82, 44, 16, -18], "bob"),
        cut("feldspar", 29, [12, 88, 7, 2, 96, 14, 9], "drift"),
        cut("fleuve", 30, [46, -3, 9, 40, -1, 20, -4], "drift"),
    ];
    let facts = [
        (
            t.s("visit.taxi", "From Centralstationen"),
            t.s("visit.taxiValue", "About 14 minutes by taxi"),
            "sun",
            Shape::Tag,
        ),
        (
            t.s("visit.parking", "Parking"),
            t.s("visit.parkingValue", "Four spaces on the apron, first come"),
            "mint",
            Shape::Ticket,
        ),
        (t.s("visit.phone", "Telephone"), "+46 31 18 14 63", "pink", Shape::Tape),
    ];
    let facts: Vec<_> = facts
        .into_iter()
        .enumerate()
        .map(|(i, (k, v, kind, shape))| {
            view! {
                <div class=format!("rv-fact rv-fact-{i}")>
                    {paper(kind, shape, 35 + i as u32)}
                    <dt>{k}</dt>
                    <dd dir="auto">{v}</dd>
                </div>
            }
        })
        .collect();
    let arrow = arrow_path(Arrow { seed: 34, x1: 112.0, y1: 50.0, x2: 10.0, y2: 12.0, w: 6.0, head: 3.0 });
    view! {
        <section class="rv-sec rv-map" aria-labelledby="rv-map-h">
            {collage(layers)}
            <div class="rv-map-grid">
                <h2 id="rv-map-h" class="rv-h rv-h-map">
                    {paper("sun", Shape::Burst, 31)}
                    <span>{t.s("visit.findTitle", "Getting here")}</span>
                </h2>
                <div class="rv-map-fig">{paper("cream", Shape::Torn, 32)}{street(t)}</div>
                <p class="rv-note rv-note-route" dir="auto">
                    {paper("pink", Shape::Torn, 33)}
                    <span class="rv-note-arrow" aria-hidden="true">
                        <svg viewBox="0 0 120 60" focusable="false"><path d=arrow></path></svg>
                    </span>
                    <span>
                        {t.s(
                            "visit.routeCaption",
                            "Turn in from the side street, keep to the apron side of Verkstadsgatan, and the door is at the weighbridge. The block, not to scale; north is up.",
                        )}
                    </span>
                </p>
                <dl class="rv-facts">{facts}</dl>
                {poster(t, "timetable", 38, "rv-pos-timetable", Shape::Ticket, "cream", Shape::Tape)}
            </div>
        </section>
    }
}

fn ways(t: T) -> impl IntoView + use<> {
    let layers = vec![
        wall(3, 0, 110).into_any(),
        mid("greateastern", 43, [0, 2, 18, 62, 0, 36, -4], Shape::Torn, "flap"),
        mid("amsteamship", 44, [80, 1, 20, 0, 18, 40, 5], Shape::Blob, "peel"),
        mid("caleuro", 45, [84, 52, 15, 66, 46, 32, -6], Shape::Tape, "flap"),
        mid("racer", 46, [0, 74, 17, 0, 66, 36, 6], Shape::Ticket, ""),
        mid("floatingdock", 47, [82, 80, 16, 64, 86, 34, -3], Shape::Splat, "peel"),
        cut("seashell", 48, [17, -4, 7, 46, -2, 14, 12], "bob"),
        cut("duck", 49, [2, 44, 8, 84, 30, 15, -6], "drift"),
    ];
    let stops: Vec<_> = STOPS
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let lines: Vec<_> = s
                .lines
                .iter()
                .enumerate()
                .map(|(j, &(mode, line))| {
                    let shape = match mode {
                        Mode::Tram => Shape::Burst,
                        Mode::Bus => Shape::Blob,
                        Mode::Boat => Shape::Tape,
                    };
                    let clip = shape_css(shape, 60 + i as u32 * 10 + j as u32);
                    view! {
                        <li class=format!("rv-line rv-line-{}", mode.as_str())>
                            <span class="rv-line-bg" aria-hidden="true" style=format!("clip-path:{clip}")></span>
                            <span class="rv-line-m">{mode_name(t, mode)}</span>
                            " "
                            <span class="rv-line-n">{line}</span>
                        </li>
                    }
                })
                .collect();
            let id = format!("rv-stop-{}", s.id);
            view! {
                <article class=format!("rv-stop rv-stop-{i}") aria-labelledby=id.clone()>
                    {paper(["cream", "sun", "news"][i], Shape::Ticket, 52 + i as u32)}
                    <h3 id=id.clone() class="rv-stop-name">{s.name}</h3>
                    <p class="rv-walk">
                        <span class="rv-num" dir="ltr">{walk_minutes(s.at)}</span>
                        <span class="rv-walk-l">{t.s("visit.max.minOnFoot", "min on foot")}</span>
                    </p>
                    <p class="rv-metres">{t.with("visit.max.metres", "{{m}} m from the door", &[("m", &metres_from(s.at))]).into_owned()}</p>
                    <ul class="rv-lines">{lines}</ul>
                </article>
            }
        })
        .collect();
    let parked = |key, english, p| t.with(key, english, &[("m", &metres_from(p))]).into_owned();
    view! {
        <section class="rv-sec rv-ways" aria-labelledby="rv-ways-h">
            {collage(layers)}
            <div class="rv-ways-grid">
                <h2 id="rv-ways-h" class="rv-h rv-h-ways">
                    {paper("mint", Shape::Splat, 51)}
                    <span>{t.s("visit.max.waysTitle", "Tram, bus and ferry")}</span>
                </h2>
                {stops}
                {poster(t, "calypso", 56, "rv-pos-calypso", Shape::Blob, "mint", Shape::Torn)}
                <p class="rv-note rv-note-check" dir="auto">
                    {paper("pink", Shape::Tape, 57)}
                    <span>
                        {t.s(
                            "visit.max.check",
                            "Lines as of December 2026. They change at the timetable change, so check Västtrafik before you travel.",
                        )}
                    </span>
                </p>
                <section class="rv-park" aria-labelledby="rv-park-h">
                    {paper("cream", Shape::Torn, 58)}
                    <h3 id="rv-park-h" class="rv-park-h">{t.s("visit.max.parkTitle", "Coming by car")}</h3>
                    <ul class="rv-park-l">
                        <li>
                            <span class="rv-num rv-num-s" dir="ltr">"P"</span>
                            {t.s("visit.parkingValue", "Four spaces on the apron, first come")}
                        </li>
                        <li>
                            <span class="rv-num rv-num-s" dir="ltr">{format!("{}′", walk_minutes(PARKING_SKEPPSBRON))}</span>
                            {parked("visit.max.parkSkeppsbron", "Skeppsbron, a pay car park on the quay, {{m}} m away.", PARKING_SKEPPSBRON)}
                        </li>
                        <li>
                            <span class="rv-num rv-num-s" dir="ltr">{format!("{}′", walk_minutes(PARKING_ROSENLUND))}</span>
                            {parked("visit.max.parkRosenlund", "The multi-storey on Rosenlundsgatan, {{m}} m away.", PARKING_ROSENLUND)}
                        </li>
                    </ul>
                </section>
                <aside class="rv-toll" aria-labelledby="rv-toll-h">
                    {paper("sun", Shape::Burst, 59)}
                    <h3 id="rv-toll-h" class="rv-toll-h">{t.s("visit.max.tollTitle", "Congestion tax")}</h3>
                    <p dir="auto">
                        {t.s(
                            "visit.max.tollBody",
                            "Weekdays until 18:29: 16 kr from 17:00, 9 kr from 18:00. None at weekends, on the day before a holiday, or in July.",
                        )}
                    </p>
                </aside>
                {poster(t, "farewell", 70, "rv-pos-farewell", Shape::Tape, "news", Shape::Torn)}
            </div>
        </section>
    }
}

fn walks(t: T) -> impl IntoView + use<> {
    let layers = vec![
        wall(4, 0, 100).into_any(),
        mid("eddystone", 73, [0, 1, 11, 74, 0, 24, -5], Shape::Tape, "flap"),
        mid("collioure", 74, [86, 0, 14, 0, 30, 34, 6], Shape::Blob, "peel"),
        mid("prussia", 75, [90, 46, 10, 78, 58, 22, -4], Shape::Torn, ""),
        mid("herringnet", 76, [0, 78, 18, 0, 84, 40, 4], Shape::Splat, "flap"),
        mid("reckoning", 77, [80, 80, 18, 60, 92, 38, -6], Shape::Ticket, "peel"),
        cut("vulture", 78, [1, 40, 8, 2, 50, 16, 8], "drift"),
        cut("scarab", 79, [48, 94, 6, 44, 97, 12, -10], "bob"),
    ];
    use Shape::{Blob, Splat, Tag, Tape, Ticket, Torn};
    let cards: Vec<_> = LANDMARKS
        .iter()
        .enumerate()
        .map(|(i, &(id, at))| {
            let (name, line) = landmark_text(t, id);
            let picture = ["brewer", "fishfleet", "janetudor", "hinriksberg", "corbiere", "gustavadolf"][i];
            let mask = shape_css([Torn, Blob, Ticket, Tape, Splat, Torn][i], 90 + i as u32);
            let kind = ["news", "mint", "cream", "sun", "pink", "news"][i];
            let slip = [Tape, Torn, Tag, Torn, Ticket, Tape][i];
            let anchor = format!("rv-lm-{id}");
            let minutes = walk_minutes(at);
            let far = t
                .with("visit.max.metresMin", "{{m}} m, {{n}} min on foot", &[("m", &metres_from(at)), ("n", &minutes)])
                .into_owned();
            view! {
                <article class=format!("rv-card rv-card-{i}") aria-labelledby=anchor.clone()>
                    <span class="rv-card-pic" aria-hidden="true">
                        {img(picture, "(max-width: 640px) 70vw, 22vw", false, Some(mask))}
                    </span>
                    <div class="rv-card-t">
                        {paper(kind, slip, 82 + i as u32)}
                        <h3 id=anchor.clone()>{name}</h3>
                        <p class="rv-card-d"><span class="rv-num rv-num-s" dir="ltr">{format!("{minutes}′")}</span>{far}</p>
                        <p dir="auto">{line}</p>
                    </div>
                </article>
            }
        })
        .collect();
    let arrow = arrow_path(Arrow { seed: 88, x1: 8.0, y1: 48.0, x2: 110.0, y2: 10.0, w: 6.0, head: 3.0 });
    view! {
        <section class="rv-sec rv-walks" aria-labelledby="rv-walks-h">
            {collage(layers)}
            <div class="rv-walks-grid">
                <h2 id="rv-walks-h" class="rv-h rv-h-walks">
                    {paper("pink", Shape::Torn, 81)}
                    <span>{t.s("visit.max.walkTitle", "A short walk away")}</span>
                </h2>
                {cards}
                <p class="rv-note rv-note-walk" dir="auto">
                    {paper("sun", Shape::Tape, 89)}
                    <span class="rv-note-arrow" aria-hidden="true">
                        <svg viewBox="0 0 120 60" focusable="false"><path d=arrow></path></svg>
                    </span>
                    <span>{t.s("visit.max.walkNote", "Minutes are the straight line plus a third for corners, at 80 metres a minute.")}</span>
                </p>
                {poster(t, "packhus", 87, "rv-pos-packhus", Shape::Splat, "cream", Shape::Tag)}
            </div>
        </section>
    }
}

fn sun(t: T, l: &Live) -> impl IntoView + use<> {
    let layers = vec![
        wall(5, 0, 100).into_any(),
        mid("maisaka", 103, [0, 2, 17, 66, 0, 34, -5], Shape::Torn, "flap"),
        mid("mishima", 104, [83, 1, 17, 0, 24, 36, 6], Shape::Ticket, "peel"),
        mid("zodiaque", 105, [88, 44, 12, 76, 50, 24, -4], Shape::Tape, ""),
        mid("kiteboy", 106, [0, 84, 20, 0, 90, 44, 5], Shape::Blob, "flap"),
        mid("hydrangea", 107, [78, 82, 18, 58, 94, 40, -6], Shape::Splat, "peel"),
        cut("poppy", 108, [1, 40, 7, 84, 34, 14, 8], "drift"),
        cut("amethyst", 109, [44, -4, 7, 40, -2, 14, -12], "bob"),
        cut("shrike", 110, [92, 22, 7, 2, 60, 14, 6], "drift"),
    ];
    let seasons: Vec<_> = Season::ALL
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let now = s == l.season;
            let anchor = format!("rv-season-{}", s.as_str());
            let tail = jagged(&[(0.0, 0.0), (100.0, 10.0), (40.0, 100.0)], 120 + i as u32, 4.0, 4);
            view! {
                <article
                    class=format!("rv-balloon rv-balloon-{i}")
                    data-now=now.to_string()
                    aria-labelledby=anchor.clone()
                    data-season=s.as_str()
                    data-line=season_sun_line(t, s)
                >
                    {paper(["mint", "sun", "pink", "cream"][i], Shape::Blob, 115 + i as u32)}
                    <span class="rv-balloon-tail" aria-hidden="true" style=format!("clip-path:{tail}")></span>
                    <h3 id=anchor.clone() class="rv-balloon-h">
                        {season_name(t, s)}
                        {now.then(|| view! { <span class="rv-now">{t.s("visit.max.now", "Now")}</span> })}
                    </h3>
                    <p dir="auto">{season_note(t, s)}</p>
                    <p class="rv-balloon-sun">{l.season_lines[i].clone()}</p>
                </article>
            }
        })
        .collect();
    view! {
        <section class="rv-sec rv-sun" aria-labelledby="rv-sun-h">
            {collage(layers)}
            <div class="rv-sun-grid">
                <div
                    class="rv-tonight"
                    data-before=t.s("visit.max.sunBefore", "The sun is down {{n}} minutes before the first doors.")
                    data-after=t.s("visit.max.sunAfter", "The sun is still up {{n}} minutes after the first doors.")
                >
                    {paper("navy", Shape::Burst, 111)}
                    <h2 id="rv-sun-h" class="rv-tonight-h">{t.s("visit.max.sunTitle", "Sunset tonight")}</h2>
                    <p class="rv-sunset" dir="ltr">{l.sunset.clone()}</p>
                    {l.sun_line.clone().map(|line| view! { <p class="rv-sun-l">{line}</p> })}
                </div>
                {poster(t, "mitsuke", 112, "rv-pos-mitsuke", Shape::Torn, "sun", Shape::Tape)}
                {poster(t, "geese", 113, "rv-pos-geese", Shape::Ticket, "pink", Shape::Torn)}
                <h2 class="rv-h rv-h-year">
                    {paper("pink", Shape::Tape, 114)}
                    <span>{t.s("visit.max.yearTitle", "The year at the door")}</span>
                </h2>
                {seasons}
                {poster(t, "aurora", 124, "rv-pos-aurora", Shape::Rag, "mint", Shape::Tag)}
            </div>
        </section>
    }
}

fn panels(t: T) -> impl IntoView + use<> {
    let layers = vec![
        wall(6, 0, 84).into_any(),
        cut("pipit", 133, [46, -4, 8, 44, -2, 16, -6], "bob"),
        cut("swallow", 134, [90, 46, 9, 82, 48, 16, 10], "drift"),
    ];
    view! {
        <section class="rv-sec rv-panels" aria-label=t.s("visit.max.panelsLabel", "Before you come")>
            {collage(layers)}
            <div class="rv-panels-grid">
                <section class="rv-p rv-p-access" aria-labelledby="rv-access">
                    {paper("cream", Shape::Torn, 135)}
                    {pictogram("access", 140)}
                    <h2 id="rv-access" class="rv-ph">{t.s("visit.accessTitle", "Access")}</h2>
                    <p dir="auto">
                        {t.s(
                            "visit.accessBody",
                            "Step-free from the street across the weighbridge, a level concrete floor throughout, and an accessible toilet off the hall. Chairs without arms and a lower table can be set; say so when you book.",
                        )}
                    </p>
                </section>
                {poster(t, "brewer", 141, "rv-pos-brewer", Shape::Splat, "sun", Shape::Tape)}
                <section class="rv-p rv-p-coat" aria-labelledby="rv-coat">
                    {paper("pink", Shape::Tag, 136)}
                    {pictogram("coat", 142)}
                    <h2 id="rv-coat" class="rv-ph">{t.s("visit.dressTitle", "What to wear")}</h2>
                    <p dir="auto">
                        {t.s(
                            "visit.dressBody",
                            "Whatever you like. The hall is kept at nineteen degrees and the tables are steel, so bring a layer; coats are taken at the door.",
                        )}
                    </p>
                </section>
                <section class="rv-p rv-p-lamp" aria-labelledby="rv-lamp">
                    {paper("navy", Shape::Ticket, 137)}
                    {pictogram("lamp", 143)}
                    <h2 id="rv-lamp" class="rv-ph">{t.s("visit.lightTitle", "The light")}</h2>
                    <p dir="auto">
                        {t.s(
                            "visit.lightBody",
                            "It is dark in here on purpose: nine per cent and a candle. If you need more light to read or to eat, ask for a lamp; we keep two, and nobody minds.",
                        )}
                    </p>
                </section>
                {poster(t, "gull", 144, "rv-pos-gull", Shape::Torn, "mint", Shape::Torn)}
                <section class="rv-p rv-p-cal" aria-labelledby="rv-cal">
                    {paper("mint", Shape::Tape, 138)}
                    {pictogram("calendar", 145)}
                    <h2 id="rv-cal" class="rv-ph">{t.s("visit.closedTitle", "When we are closed")}</h2>
                    <p dir="auto">
                        {t.s(
                            "visit.closedBody",
                            "Sundays to Tuesdays (Tuesdays are for private dining), all of July, the week of midsummer, and from 22 December to 7 January.",
                        )}
                    </p>
                    <p class="rv-stamp rv-stamp-cal" aria-hidden="true">{t.s("visit.max.shut", "Shut")}</p>
                </section>
                {poster(t, "hamngatorne", 146, "rv-pos-hamn", Shape::Blob, "news", Shape::Ticket)}
            </div>
        </section>
    }
}

fn close(t: T) -> impl IntoView + use<> {
    let closing = t.s("visit.closingLine", "Doors at quarter past five. The bath is already cold.");
    let layers = vec![
        wall(7, 0, 56).into_any(),
        mid("boattrain", 153, [2, 8, 13, 70, 2, 28, -6], Shape::Blob, "flap"),
        mid("corbiere", 154, [84, 10, 15, 0, 60, 34, 5], Shape::Tape, "peel"),
        cut("ticket", 155, [18, 60, 6, 84, 70, 13, -14], "bob"),
    ];
    let words: Vec<_> = closing
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| {
            view! {
                <span class=format!("rv-rw rv-rw-{}", i % 6) aria-hidden="true">
                    {paper(["sun", "pink", "navy", "mint", "cream", "news"][i % 6], Shape::Rag, 160 + i as u32)}
                    <span>{w}</span>
                </span>
            }
        })
        .collect();
    let bolt = bolt_path(Bolt { seed: 170, x1: 4.0, y1: 30.0, x2: 196.0, y2: 30.0, w: 14.0, teeth: 6 });
    view! {
        <footer class="rv-sec rv-close">
            {collage(layers)}
            <p class="rv-ransom" aria-label=closing>{words}</p>
            <a href="/rebar-rutabaga/reservations" class="rp-btn rp-btn-solid rv-btn">
                <span class="rv-btn-f" aria-hidden="true"></span>
                <span>{t.s("site.closing.reserve", "Take a table")}</span>
            </a>
            <span class="rv-bolt" aria-hidden="true">
                <svg viewBox="0 0 200 60" focusable="false"><path d=bolt></path></svg>
            </span>
        </footer>
    }
}

fn page(now: i64) -> impl IntoView + use<> {
    let t = use_t("c-rebar-rutabaga");
    let l = live(t, now);
    view! {
        <div
            class="rp-page rp-site rp-p-visit rv"
            data-days=weekdays(Locale::current().code).join("|")
            data-clock=t.s("visit.max.clock", "Stockholm {{time}}")
            data-now-word=t.s("visit.max.now", "Now")
            data-words=SIGN_WORDS.map(|name| sign_word(t, name)).join("\u{1f}")
        >
            {head(t, &l).into_any()}
            {map(t).into_any()}
            {ways(t).into_any()}
            {walks(t).into_any()}
            {sun(t, &l).into_any()}
            {panels(t).into_any()}
            {close(t).into_any()}
        </div>
    }
}
