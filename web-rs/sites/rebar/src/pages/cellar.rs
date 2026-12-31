//! `/rebar-rutabaga/cellar` (`CellarPage.tsx`, `cellar-copy.ts`, `cellar-decor.tsx`, `cellar-spots.ts`): a descent from
//! the hall's slab to the foundry's oil store 3.2 m below. The server draws it all; `browser/cellar.rs` adds the depth
//! gauge when motion is allowed.

use std::borrow::Cow;
use std::f64::consts::PI;
use std::fmt::Write;

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use super::menu::words::{course_text, juice_pairing};
use crate::data::cellar_strata::{
    BOTTLE_REGIONS, FIELD_H, FIELD_W, STORE_DEPTH_M, STRATA, Speck, WATER_DEPTH_M, bottle_specks, rack_depth,
    speck_path, temp_at_depth,
};
use crate::data::menu::COURSES;
use crate::data::prices::{JUICE_PAIRING_SEK, WINE_PAIRING_SEK};
use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Pt, Ribbon, Scribble, Splat, Star, Wobble, arrow_path, blob_path, bolt_path,
    jitter_polygon_css, js_round, polygon_css, ribbon_path, rng, scribble_path, splat_path, starburst_path, tape_css,
    wobble_line,
};
use crate::shell::{kronor, one_decimal};

const DIR: &str = "/rebar-rutabaga/collage/cellar";

// ── words ────────────────────────────────────────────────────────────────

/// The ground at a layer: its name and one true thing about it.
fn stratum_text(t: T, id: &str) -> (&'static str, &'static str) {
    match id {
        "fill" => (t.s("cellar.max.fillName", "Concrete and fill"), t.s("cellar.max.fillFact", "Göteborg was laid out on soft river clay. In 1622, while the city was still being founded, a landslide silted up the Stora Hamnkanalen so badly that large ships could no longer use it.")),
        "crust" => (t.s("cellar.max.crustName", "The weathered top of the clay"), t.s("cellar.max.crustFact", "Near the surface the lime has weathered out of Göteborg’s clay. Lower down, the same clay still holds its calcium carbonate.")),
        "clay" => (t.s("cellar.max.clayName", "Grey glacial clay"), t.s("cellar.max.clayFact", "The ice left Göteborg between 16,000 and 14,500 years ago, and this clay settled out of an arctic sea over the next 3,000 years. In the Göta älv valley it is 50 to 100 metres thick.")),
        "water" => (t.s("cellar.max.waterName", "The water table"), t.s("cellar.max.waterFact", "Many of Göteborg’s older buildings stand on wooden piles. While the clay round them stays waterlogged they last; if the groundwater drops and the clay dries, soft-rot fungi start on the wood.")),
        "store" => (t.s("cellar.max.storeName", "Quick clay"), t.s("cellar.max.storeFact", "Salt washed out of a clay laid down in the sea leaves it quick. Stirred, it turns to liquid. Göteborg’s clays pass 100 on that scale in places. In 1977 a landslide south of Tuve church killed eight people and destroyed 65 homes.")),
        _ => (t.s("cellar.max.rockName", "Gneiss and granite"), t.s("cellar.max.rockFact", "Under the clay lies bedrock between 900 and 1,600 million years old, folded by two collisions of continents about 1,550 and 1,050 million years ago. The Göta älv runs along a great fault in it, the Göta älv zone.")),
    }
}

/// A rack's grape, soil, juice fruit and note.
fn rack_text(t: T, id: &str) -> [&'static str; 4] {
    match id {
        "birch-caviar" => [
            t.s("cellar.max.rack.birch-caviar.grape", "No wine, so no grape"),
            t.s("cellar.max.rack.birch-caviar.soil", "Stony till under the birches north of Alingsås"),
            t.s("cellar.max.rack.birch-caviar.fruit", "Silver birch sap (Betula pendula)"),
            t.s(
                "cellar.max.rack.birch-caviar.note",
                "The sap is drawn the same eleven days as the caviar’s, and poured cold.",
            ),
        ],
        "rye-espuma" => [
            t.s("cellar.max.rack.rye-espuma.grape", "No grape: barley and hops"),
            t.s("cellar.max.rack.rye-espuma.soil", "Clay plain of Västergötland"),
            t.s("cellar.max.rack.rye-espuma.fruit", "Rye (Secale cereale)"),
            t.s("cellar.max.rack.rye-espuma.note", "The one brewed glass of the night, because the course is bread."),
        ],
        "oyster-reverse" => [
            t.s("cellar.max.rack.oyster-reverse.grape", "Riesling"),
            t.s("cellar.max.rack.oyster-reverse.soil", "Blue Devonian slate"),
            t.s("cellar.max.rack.oyster-reverse.fruit", "Green apple and sorrel"),
            t.s("cellar.max.rack.oyster-reverse.note", "All acid and stone, which is what an oyster asks of a glass."),
        ],
        "rutabaga-400" => [
            t.s("cellar.max.rack.rutabaga-400.grape", "Savagnin"),
            t.s("cellar.max.rack.rutabaga-400.soil", "Grey Jura marl"),
            t.s("cellar.max.rack.rutabaga-400.fruit", "Rutabaga, roasted (Brassica napus)"),
            t.s("cellar.max.rack.rutabaga-400.note", "Nutty and a little oxidised; it meets the 400 days halfway."),
        ],
        "cod-nitro" => [
            t.s("cellar.max.rack.cod-nitro.grape", "Chardonnay"),
            t.s("cellar.max.rack.cod-nitro.soil", "Kimmeridgian limestone and clay, full of fossil oyster shells"),
            t.s("cellar.max.rack.cod-nitro.fruit", "Pear and celeriac"),
            t.s("cellar.max.rack.cod-nitro.note", "Cold and chalky; the frozen butter needs its acid."),
        ],
        "marrow-pearls" => [
            t.s("cellar.max.rack.marrow-pearls.grape", "Blaufränkisch"),
            t.s("cellar.max.rack.marrow-pearls.soil", "Heavy loam and clay of Mittelburgenland"),
            t.s("cellar.max.rack.marrow-pearls.fruit", "Lingonberry (Vaccinium vitis-idaea)"),
            t.s("cellar.max.rack.marrow-pearls.note", "Dark fruit and pepper, to stand beside the sour berries."),
        ],
        "reindeer-smoke" => [
            t.s("cellar.max.rack.reindeer-smoke.grape", "Syrah"),
            t.s("cellar.max.rack.reindeer-smoke.soil", "Granite"),
            t.s("cellar.max.rack.reindeer-smoke.fruit", "Juniper and blackcurrant leaf"),
            t.s(
                "cellar.max.rack.reindeer-smoke.note",
                "Granite under those vines, granite and gneiss under this hall.",
            ),
        ],
        "cloudberry-frozen" => [
            t.s("cellar.max.rack.cloudberry-frozen.grape", "No grape: sea buckthorn"),
            t.s("cellar.max.rack.cloudberry-frozen.soil", "Sand and gravel by the sea"),
            t.s("cellar.max.rack.cloudberry-frozen.fruit", "Sea buckthorn (Hippophae rhamnoides)"),
            t.s(
                "cellar.max.rack.cloudberry-frozen.note",
                "The same glass both ways. No wine is cold enough for the cloudberry.",
            ),
        ],
        _ => [
            t.s("cellar.max.rack.gravel.grape", "No grape: coffee (Coffea arabica)"),
            t.s("cellar.max.rack.gravel.soil", "Volcanic loam, this season’s beans"),
            t.s("cellar.max.rack.gravel.fruit", "Coffee cherry, roasted"),
            t.s("cellar.max.rack.gravel.note", "Roasted the week it is poured, by Kaffeverket."),
        ],
    }
}

fn region_name(t: T, id: &str) -> &'static str {
    match id {
        "mosel" => t.s("cellar.max.region.mosel", "Mosel"),
        "loire" => t.s("cellar.max.region.loire", "The Loire"),
        "jura" => t.s("cellar.max.region.jura", "Jura"),
        "chablis" => t.s("cellar.max.region.chablis", "Chablis"),
        "rhone" => t.s("cellar.max.region.rhone", "Northern Rhône"),
        "burgenland" => t.s("cellar.max.region.burgenland", "Burgenland"),
        "champagne" => t.s("cellar.max.region.champagne", "Champagne"),
        "sweden" => t.s("cellar.max.region.sweden", "Skåne and Gotland"),
        _ => t.s("cellar.max.region.elsewhere", "Everywhere else"),
    }
}

fn caption(t: T, name: &str) -> &'static str {
    match name {
        "hamngatan" => t.s("cellar.max.cap.hamngatan", "Göteborg’s canal between Norra and Södra Hamngatan, a photochrom of 1890 to 1906. The city stands on clay."),
        "headframe" => t.s("cellar.max.cap.headframe", "Section of a mine shaft house, Stanley Mines, Idaho Springs, Colorado."),
        "grapes" => t.s("cellar.max.cap.grapes", "Grapes and vine leaves, an ornament drawing in ink and wash by Alfred Crowquill, 1845 to 1870."),
        "nautilus" => t.s("cellar.max.cap.nautilus", "A nautilus shell set as a cup in 1602. Ammonites, its distant cousins, died out 66 million years ago."),
        "whitescave" => t.s("cellar.max.cap.whitescave", "White’s Cave, Kentucky: a stalactite curtain, on a stereograph."),
        "mammoth" => t.s("cellar.max.cap.mammoth", "Mammoth Cave, Kentucky, at the end of the long route."),
        "ammonite" => t.s("cellar.max.cap.ammonite", "Ammonites, from Ernst Haeckel’s Kunstformen der Natur (1899–1904)."),
        "trilobite" => t.s("cellar.max.cap.trilobite", "A trilobite, engraved for a natural history of fossil crustaceans. The last trilobites died about 252 million years ago."),
        "trilobite2" => t.s("cellar.max.cap.trilobite2", "Rolled trilobites, from the same plates."),
        "crystal" => t.s("cellar.max.cap.crystal", "A rock crystal scent bottle, Cypriot or Phoenician, 5th to 2nd century BCE. Rock crystal is quartz, as in granite and gneiss."),
        "bothnia" => t.s("cellar.max.cap.bothnia", "A plankton bloom in the south of the Gulf of Bothnia, seen from orbit by NASA."),
        "aurora" => t.s("cellar.max.cap.aurora", "The aurora over the Earth, from the International Space Station."),
        "medusa" => t.s("cellar.max.cap.medusa", "A jellyfish from Haeckel’s Discomedusae plate."),
        "siphon" => t.s("cellar.max.cap.siphon", "Siphonophores: colonies of many bodies that live as one animal. Haeckel’s Siphonophorae."),
        "tracho" => t.s("cellar.max.cap.tracho", "Trachymedusae, Haeckel."),
        "ophio" => t.s("cellar.max.cap.ophio", "Brittle stars, Haeckel’s Ophiodea."),
        "ascidia" => t.s("cellar.max.cap.ascidia", "Sea squirts, Haeckel’s Ascidiae."),
        "radiolaria" => t.s("cellar.max.cap.radiolaria", "Radiolarians: single cells with glass skeletons. Haeckel’s Stephoidea."),
        "boxfish" => t.s("cellar.max.cap.boxfish", "Bony fishes, Haeckel’s Teleostei."),
        "ceratias" => t.s("cellar.max.cap.ceratias", "Ceratias holboelli, a deep-sea anglerfish that fishes with a lure of light."),
        "caulophryne" => t.s("cellar.max.cap.caulophryne", "Caulophryne, a fanfin anglerfish."),
        _ => "",
    }
}

/// Broken at its sentences, so no run of words is a wall.
fn sentences(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = s;
    while let Some(end) = rest.char_indices().find_map(|(at, c)| {
        let end = at + c.len_utf8();
        (matches!(c, '.' | '!' | '?' | '。' | '؟') && rest[end..].starts_with(char::is_whitespace)).then_some(end)
    }) {
        parts.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    parts.push(rest);
    parts.retain(|p| !p.is_empty());
    if parts.is_empty() { vec![s] } else { parts }
}

// ── shapes ───────────────────────────────────────────────────────────────

fn jitter(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, t: 0.0 })
}

fn poly(seed: u32, roughness: f64, spikes: f64, points: usize) -> String {
    polygon_css(Poly { seed, roughness, spikes, points, t: 0.0 })
}

fn clip(shape: String) -> String {
    format!("clip-path:{shape}")
}

fn line(seed: u32, x1: f64, y1: f64, x2: f64, y2: f64, amp: f64, step: Option<f64>) -> String {
    wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step, t: 0.0 })
}

/// Points as a path's `d`, each coordinate to `digits` places.
fn path_of(points: &[Pt], digits: usize) -> String {
    let mut d = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        let _ = write!(d, "{}{x:.digits$} {y:.digits$}", if i == 0 { 'M' } else { 'L' });
    }
    d
}

fn percent_polygon(points: &[Pt]) -> String {
    let parts: Vec<String> = points.iter().map(|(x, y)| format!("{x:.1}% {y:.1}%")).collect();
    format!("polygon({})", parts.join(", "))
}

/// A field's torn outline, on a decorative child.
fn field(seed: u32, tear: f64) -> impl IntoView + use<> {
    field_of(seed, tear, "")
}

fn field_of(seed: u32, tear: f64, class: &str) -> impl IntoView + use<> {
    view! { <span aria-hidden="true" class=format!("rc-field {class}") style=clip(jitter(seed, tear, 20))></span> }
}

/// One stratum's upper edge: `(seed, y, amp)`.
#[allow(clippy::approx_constant)] // 6.28 as the TypeScript has it
fn band_path(seed: u32, y: f64, amp: f64) -> String {
    let mut r = rng(seed);
    let waves = [(1.3, 1.0), (2.9, 0.55), (6.1, 0.3), (13.7, 0.14)].map(|(k, a)| {
        let k = k * (0.8 + r.next() * 0.4);
        let phase = r.next() * 6.28;
        r.next(); // the speed of its sway, unused at rest
        (k, a, phase)
    });
    let points: Vec<Pt> = (0..=52)
        .map(|i| {
            let x = -2.0 + (f64::from(i) / 52.0) * 104.0;
            let mut sum = 0.0;
            for (k, a, phase) in waves {
                sum += a * ((x / 100.0) * PI * 2.0 * k + phase).sin();
            }
            (x, y + amp * (sum / 1.6 + (r.next() - 0.5) * 0.35))
        })
        .collect();
    path_of(&points, 2) + "L102 102L-2 102Z"
}

/// The ground behind a section: bands of colour with wandering edges, `(seed, y, amp, fill)`.
fn strata(bands: &[(u32, f64, f64, &'static str)]) -> impl IntoView + use<> {
    let paths = bands
        .iter()
        .enumerate()
        .map(|(i, &(seed, y, amp, fill))| {
            view! { <path class=format!("rc-band rc-f-{fill}") style=format!("--i:{i}") d=band_path(seed, y, amp)></path> }
        })
        .collect::<Vec<_>>();
    view! {
        <span class="rc-strata" aria-hidden="true">
            <svg viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">{paths}</svg>
        </span>
    }
}

/// Lumpy bubbles rising through a section.
fn bubbles(seed: u32, n: u32, tone: &str) -> impl IntoView + use<> {
    let mut r = rng(seed);
    let list = (0..n)
        .map(|i| {
            let roughness = 0.2 + r.next() * 0.12;
            let spikes = 0.06 + r.next() * 0.06;
            let size = js_round(10.0 + r.next() * r.next() * 46.0);
            let x = js_round(3.0 + r.next() * 94.0);
            let y = js_round(40.0 + r.next() * 58.0);
            let dur = 9.0 + r.next() * 14.0;
            let delay = -r.next() * 20.0;
            let dx = js_round((r.next() - 0.5) * 80.0);
            let style = format!(
                "clip-path:{};inline-size:{size}px;block-size:{size}px;inset-inline-start:{x}%;inset-block-start:{y}%;--dur:{dur:.1}s;--delay:{delay:.1}s;--dx:{dx}px",
                poly(seed + i * 13, roughness, spikes, 72),
            );
            view! { <span class="rc-bubble" style=style></span> }
        })
        .collect::<Vec<_>>();
    view! { <div class=format!("rc-bubbles rc-bubbles-{tone}") aria-hidden="true">{list}</div> }
}

/// A wine bottle drawn by hand.
fn rack_bottle(seed: u32, tone: &str) -> impl IntoView + use<> {
    const OUTLINE: [Pt; 16] = [
        (44.0, 2.0),
        (56.0, 2.0),
        (56.0, 8.0),
        (55.0, 30.0),
        (58.0, 38.0),
        (66.0, 46.0),
        (70.0, 56.0),
        (70.0, 96.0),
        (64.0, 99.0),
        (36.0, 99.0),
        (30.0, 96.0),
        (30.0, 56.0),
        (34.0, 46.0),
        (42.0, 38.0),
        (45.0, 30.0),
        (44.0, 8.0),
    ];
    let mut r = rng(seed);
    let mut points = Vec::with_capacity(96);
    for (i, &(x1, y1)) in OUTLINE.iter().enumerate() {
        let (x2, y2) = OUTLINE[(i + 1) % OUTLINE.len()];
        for k in 0..6 {
            let f = f64::from(k) / 6.0;
            let x = x1 + (x2 - x1) * f + (r.next() - 0.5) * 2.4;
            let y = y1 + (y2 - y1) * f + (r.next() - 0.5) * 2.4;
            points.push((x, y));
        }
    }
    view! {
        <svg class=format!("rc-rack-bottle rc-bottle-{tone}") viewBox="0 0 100 100" aria-hidden="true" focusable="false">
            <path d=path_of(&points, 1) + "Z"></path>
        </svg>
    }
}

// ── pictures ─────────────────────────────────────────────────────────────

/// Each picture: its two output widths, the height of the larger, and whether it is cut out (alpha).
fn pic_size(name: &str) -> (u32, u32, u32, bool) {
    match name {
        "hamngatan" => (380, 760, 495, false),
        "headframe" => (300, 600, 384, true),
        "grapes" => (260, 520, 1317, false),
        "nautilus" => (260, 520, 776, true),
        "whitescave" => (280, 560, 641, false),
        "mammoth" => (300, 600, 609, false),
        "ammonite" => (310, 620, 727, false),
        "trilobite" => (230, 460, 894, true),
        "trilobite2" => (180, 360, 495, true),
        "crystal" => (210, 420, 713, false),
        "bothnia" => (380, 760, 490, false),
        "aurora" => (450, 900, 343, false),
        "medusa" => (310, 620, 1456, true),
        "siphon" => (280, 560, 746, true),
        "tracho" => (300, 600, 816, false),
        "ophio" => (310, 620, 651, true),
        "ascidia" => (280, 560, 455, false),
        "radiolaria" => (260, 520, 527, false),
        "boxfish" => (280, 560, 626, false),
        "ceratias" => (320, 640, 282, true),
        "caulophryne" => (230, 460, 487, false),
        _ => (0, 0, 0, true),
    }
}

/// The same of the second pass's pictures.
fn deco_size(name: &str) -> (u32, u32, u32, bool) {
    match name {
        "bg-arch" => (640, 1280, 845, false),
        "bg-pier" => (640, 1280, 925, false),
        "bg-well" => (640, 1280, 908, false),
        "bg-racks" => (640, 1280, 917, false),
        "bg-vault" => (640, 1280, 996, false),
        "bg-sea" => (640, 1280, 870, false),
        "bg-harbor" => (500, 1000, 916, false),
        "bg-milky" => (640, 1280, 1138, false),
        "bg-night" => (640, 1280, 832, false),
        "bg-galaxy" => (500, 1000, 1000, false),
        "bg-fire" => (500, 1000, 1363, false),
        "bg-wheel" => (500, 1000, 1251, false),
        "bg-market" => (500, 1000, 840, false),
        "joseon" => (180, 360, 636, false),
        "romanbottle" => (180, 360, 498, false),
        "amphora" => (180, 360, 458, true),
        "amphora2" => (180, 360, 454, true),
        "scarab" => (180, 360, 351, true),
        "achira" => (180, 360, 373, false),
        "fishlamp" => (180, 360, 277, true),
        "romanlamp" => (180, 360, 229, true),
        "hanlamp" => (180, 360, 229, true),
        "octopus" => (280, 560, 532, false),
        "rockvase" => (180, 360, 545, false),
        "shell" => (280, 560, 334, false),
        "grapevines" => (150, 300, 604, true),
        "cooler" => (180, 360, 266, true),
        "kantharos" => (180, 360, 360, true),
        "snuff" => (180, 360, 454, true),
        "treeroot" => (180, 360, 457, true),
        "insects" => (280, 560, 362, true),
        "cabbage" => (180, 360, 408, false),
        "pharmacy" => (180, 360, 442, true),
        "fishplate" => (280, 560, 524, false),
        "ladybird" => (180, 360, 269, true),
        "lingzhi" => (180, 360, 268, true),
        "glassbottle" => (180, 360, 540, true),
        "mercury" => (180, 360, 699, true),
        "corkscrew" => (280, 560, 263, false),
        "bizen" => (280, 560, 626, false),
        "nautiluscup" => (180, 360, 501, true),
        _ => (0, 0, 0, true),
    }
}

/// A cut-out or blob-masked picture, with its caption on a flat torn tag.
fn pic(t: T, name: &'static str, seed: u32, class: &str, sizes: &'static str, eager: bool) -> impl IntoView + use<> {
    let (w0, w1, h, cut) = pic_size(name);
    let mask = (!cut).then(|| clip(poly(seed, 0.2, 0.06, 72)));
    view! {
        <figure class=format!("rc-pic rc-p-{name} {class}")>
            <span class="rc-pic-move" aria-hidden="true">
                <img
                    src=format!("{DIR}/{name}-{w0}.webp")
                    srcset=format!("{DIR}/{name}-{w0}.webp {w0}w, {DIR}/{name}-{w1}.webp {w1}w")
                    sizes=sizes
                    width=w1
                    height=h
                    alt=""
                    loading=if eager { "eager" } else { "lazy" }
                    decoding="async"
                    style=mask
                />
            </span>
            <figcaption class="rc-cap">
                {field(seed + 900, 2.8)}
                <span>{caption(t, name)}</span>
            </figcaption>
        </figure>
    }
}

/// A spot on a section: per cent across and down, width in per cent of the section; `m` values for phones.
struct Spot {
    n: &'static str,
    x: f64,
    y: f64,
    w: f64,
    xm: Option<f64>,
    ym: Option<f64>,
    wm: Option<f64>,
    r: f64,
    mo: &'static str,
    d: u8,
    tape: bool,
    wide: bool,
    /// A ground's height, and on phones.
    h: f64,
    hm: Option<f64>,
}

const SPOT: Spot = Spot {
    n: "",
    x: 0.0,
    y: 0.0,
    w: 0.0,
    xm: None,
    ym: None,
    wm: None,
    r: 0.0,
    mo: "",
    d: 0,
    tape: false,
    wide: false,
    h: 0.0,
    hm: None,
};

struct Mark {
    k: &'static str,
    x: f64,
    y: f64,
    w: f64,
    c: &'static str,
    r: f64,
    wide: bool,
}

const fn mark(k: &'static str, x: f64, y: f64, w: f64, c: &'static str, r: f64, wide: bool) -> Mark {
    Mark { k, x, y, w, c, r, wide }
}

const HERO_GROUNDS: [Spot; 3] = [
    Spot {
        n: "bg-arch",
        x: -6.0,
        y: -2.0,
        w: 96.0,
        xm: Some(-18.0),
        ym: Some(-1.0),
        wm: Some(150.0),
        r: -2.4,
        h: 58.0,
        hm: Some(46.0),
        ..SPOT
    },
    Spot {
        n: "bg-market",
        x: 30.0,
        y: 40.0,
        w: 78.0,
        xm: Some(-8.0),
        ym: Some(40.0),
        wm: Some(128.0),
        r: 3.1,
        h: 62.0,
        hm: Some(34.0),
        ..SPOT
    },
    Spot {
        n: "bg-pier",
        x: -10.0,
        y: 64.0,
        w: 54.0,
        xm: Some(-26.0),
        ym: Some(68.0),
        wm: Some(140.0),
        r: -4.2,
        h: 40.0,
        hm: Some(36.0),
        ..SPOT
    },
];
const HERO_MID: [Spot; 5] = [
    Spot {
        n: "insects",
        x: 60.0,
        y: 6.0,
        w: 22.0,
        xm: Some(50.0),
        ym: Some(3.0),
        wm: Some(46.0),
        mo: "crawl",
        d: 1,
        ..SPOT
    },
    Spot {
        n: "grapevines",
        x: 1.0,
        y: 62.0,
        w: 9.0,
        xm: Some(82.0),
        ym: Some(50.0),
        wm: Some(16.0),
        mo: "sway",
        ..SPOT
    },
    Spot {
        n: "treeroot",
        x: 89.0,
        y: 58.0,
        w: 10.0,
        xm: Some(78.0),
        ym: Some(66.0),
        wm: Some(22.0),
        mo: "drift",
        d: 2,
        ..SPOT
    },
    Spot {
        n: "kantharos",
        x: 70.0,
        y: 84.0,
        w: 11.0,
        xm: Some(60.0),
        ym: Some(88.0),
        wm: Some(26.0),
        mo: "pulse",
        d: 3,
        ..SPOT
    },
    Spot { n: "snuff", x: 46.0, y: 88.0, w: 7.0, xm: Some(6.0), ym: Some(90.0), wm: Some(18.0), mo: "drift", ..SPOT },
];
const HERO_FORE: [Spot; 3] = [
    Spot {
        n: "amphora2",
        x: 52.0,
        y: 33.0,
        w: 8.0,
        xm: Some(80.0),
        ym: Some(18.0),
        wm: Some(18.0),
        r: 6.0,
        mo: "sway",
        ..SPOT
    },
    Spot {
        n: "scarab",
        x: 1.0,
        y: 47.0,
        w: 6.0,
        xm: Some(2.0),
        ym: Some(40.0),
        wm: Some(14.0),
        r: -14.0,
        mo: "crawl",
        ..SPOT
    },
    Spot {
        n: "cabbage",
        x: 91.0,
        y: 28.0,
        w: 8.0,
        xm: Some(84.0),
        ym: Some(58.0),
        wm: Some(16.0),
        mo: "pulse",
        tape: true,
        ..SPOT
    },
];
const HERO_MARKS: [Mark; 7] = [
    mark("star", 30.0, 2.0, 8.0, "yellow", 8.0, false),
    mark("splat", 86.0, 1.0, 10.0, "pink", 0.0, false),
    mark("bolt", 57.0, 52.0, 5.0, "cobalt", -10.0, false),
    mark("ribbon", 4.0, 93.0, 40.0, "tomato", -3.0, false),
    mark("scribble", 74.0, 49.0, 14.0, "umber", 0.0, false),
    mark("confetti", 18.0, 58.0, 22.0, "violet", 0.0, false),
    mark("arrow", 40.0, 76.0, 12.0, "cream", 160.0, true),
];
const RACKS_GROUNDS: [Spot; 3] = [
    Spot {
        n: "bg-racks",
        x: -8.0,
        y: -1.0,
        w: 112.0,
        xm: Some(0.0),
        ym: Some(0.0),
        wm: Some(170.0),
        r: 2.6,
        h: 44.0,
        hm: Some(35.0),
        ..SPOT
    },
    Spot {
        n: "bg-pier",
        x: 16.0,
        y: 31.0,
        w: 94.0,
        xm: Some(0.0),
        ym: Some(34.0),
        wm: Some(170.0),
        r: -3.4,
        h: 72.0,
        hm: Some(34.0),
        ..SPOT
    },
    Spot {
        n: "bg-well",
        x: -12.0,
        y: 52.0,
        w: 82.0,
        xm: Some(-8.0),
        ym: Some(65.0),
        wm: Some(170.0),
        r: 4.1,
        h: 52.0,
        hm: Some(36.0),
        ..SPOT
    },
];
const RACKS_MID: [Spot; 9] = [
    Spot {
        n: "joseon",
        x: 88.0,
        y: 13.0,
        w: 9.0,
        xm: Some(76.0),
        ym: Some(12.0),
        wm: Some(20.0),
        mo: "drift",
        d: 2,
        ..SPOT
    },
    Spot {
        n: "romanbottle",
        x: 1.0,
        y: 22.0,
        w: 10.0,
        xm: Some(2.0),
        ym: Some(24.0),
        wm: Some(20.0),
        mo: "sway",
        ..SPOT
    },
    Spot {
        n: "glassbottle",
        x: 89.0,
        y: 33.0,
        w: 9.0,
        xm: Some(80.0),
        ym: Some(34.0),
        wm: Some(18.0),
        mo: "pulse",
        d: 1,
        ..SPOT
    },
    Spot { n: "mercury", x: 2.0, y: 42.0, w: 6.0, xm: Some(4.0), ym: Some(45.0), wm: Some(12.0), mo: "sway", ..SPOT },
    Spot {
        n: "pharmacy",
        x: 88.0,
        y: 52.0,
        w: 10.0,
        xm: Some(78.0),
        ym: Some(55.0),
        wm: Some(20.0),
        mo: "drift",
        d: 3,
        ..SPOT
    },
    Spot { n: "cooler", x: 0.0, y: 61.0, w: 12.0, xm: Some(2.0), ym: Some(64.0), wm: Some(24.0), mo: "pulse", ..SPOT },
    Spot {
        n: "bizen",
        x: 86.0,
        y: 69.0,
        w: 13.0,
        xm: Some(72.0),
        ym: Some(73.0),
        wm: Some(28.0),
        mo: "drift",
        d: 2,
        ..SPOT
    },
    Spot { n: "achira", x: 1.0, y: 79.0, w: 11.0, xm: Some(4.0), ym: Some(82.0), wm: Some(22.0), mo: "pulse", ..SPOT },
    Spot {
        n: "corkscrew",
        x: 58.0,
        y: 95.5,
        w: 22.0,
        xm: Some(40.0),
        ym: Some(97.0),
        wm: Some(50.0),
        r: -6.0,
        mo: "swim",
        ..SPOT
    },
];
const RACKS_FORE: [Spot; 2] = [
    Spot {
        n: "ladybird",
        x: 84.0,
        y: 96.0,
        w: 7.0,
        xm: Some(84.0),
        ym: Some(92.0),
        wm: Some(14.0),
        r: 20.0,
        mo: "crawl",
        ..SPOT
    },
    Spot {
        n: "amphora",
        x: 2.0,
        y: 92.0,
        w: 8.0,
        xm: Some(4.0),
        ym: Some(94.0),
        wm: Some(14.0),
        r: -8.0,
        mo: "sway",
        ..SPOT
    },
];
const RACKS_MARKS: [Mark; 7] = [
    mark("star", 84.0, 2.0, 10.0, "yellow", -6.0, false),
    mark("splat", 1.0, 30.0, 10.0, "tomato", 0.0, false),
    mark("bolt", 93.0, 44.0, 5.0, "acid", 12.0, false),
    mark("confetti", 38.0, 49.0, 26.0, "pink", 0.0, false),
    mark("scribble", 0.0, 70.0, 13.0, "cream", 0.0, false),
    mark("arrow", 82.0, 81.0, 12.0, "cobalt", 200.0, false),
    mark("ribbon", 14.0, 97.0, 38.0, "orange", 2.0, false),
];
const WATER_GROUNDS: [Spot; 3] = [
    Spot {
        n: "bg-sea",
        x: -4.0,
        y: -1.0,
        w: 110.0,
        xm: Some(-26.0),
        ym: Some(-1.0),
        wm: Some(160.0),
        r: -2.2,
        h: 64.0,
        hm: Some(62.0),
        ..SPOT
    },
    Spot {
        n: "bg-harbor",
        x: 46.0,
        y: 34.0,
        w: 62.0,
        xm: Some(4.0),
        ym: Some(46.0),
        wm: Some(120.0),
        r: 3.6,
        h: 68.0,
        hm: Some(56.0),
        ..SPOT
    },
    Spot {
        n: "bg-wheel",
        x: -9.0,
        y: 54.0,
        w: 60.0,
        xm: Some(-34.0),
        ym: Some(64.0),
        wm: Some(112.0),
        r: -4.4,
        h: 48.0,
        hm: Some(38.0),
        ..SPOT
    },
];
const WATER_MID: [Spot; 4] = [
    Spot {
        n: "octopus",
        x: 38.0,
        y: 68.0,
        w: 18.0,
        xm: Some(46.0),
        ym: Some(74.0),
        wm: Some(46.0),
        mo: "swim",
        d: 2,
        ..SPOT
    },
    Spot {
        n: "fishplate",
        x: 78.0,
        y: 3.0,
        w: 15.0,
        xm: Some(66.0),
        ym: Some(2.0),
        wm: Some(32.0),
        mo: "spin",
        d: 1,
        ..SPOT
    },
    Spot { n: "shell", x: 2.0, y: 87.0, w: 18.0, xm: Some(2.0), ym: Some(90.0), wm: Some(42.0), mo: "drift", ..SPOT },
    Spot { n: "lingzhi", x: 50.0, y: 1.0, w: 10.0, xm: Some(4.0), ym: Some(1.0), wm: Some(24.0), mo: "pulse", ..SPOT },
];
const WATER_FORE: [Spot; 2] = [
    Spot {
        n: "rockvase",
        x: 92.0,
        y: 64.0,
        w: 7.0,
        xm: Some(86.0),
        ym: Some(40.0),
        wm: Some(13.0),
        r: 8.0,
        mo: "sway",
        ..SPOT
    },
    Spot {
        n: "nautiluscup",
        x: 26.0,
        y: 93.0,
        w: 8.0,
        xm: Some(82.0),
        ym: Some(84.0),
        wm: Some(15.0),
        r: -6.0,
        mo: "pulse",
        ..SPOT
    },
];
const WATER_MARKS: [Mark; 6] = [
    mark("splat", 30.0, 4.0, 10.0, "cyan", 0.0, false),
    mark("bolt", 47.0, 40.0, 4.0, "magenta", -8.0, false),
    mark("ribbon", 0.0, 51.0, 36.0, "mint", -4.0, false),
    mark("confetti", 68.0, 60.0, 24.0, "yellow", 0.0, false),
    mark("star", 88.0, 86.0, 9.0, "pink", 14.0, false),
    mark("scribble", 22.0, 76.0, 12.0, "acid", 0.0, true),
];
const DOWN_GROUNDS: [Spot; 5] = [
    Spot {
        n: "bg-vault",
        x: -5.0,
        y: -1.0,
        w: 108.0,
        xm: Some(-4.0),
        ym: Some(0.0),
        wm: Some(170.0),
        r: 1.9,
        h: 33.0,
        hm: Some(31.0),
        ..SPOT
    },
    Spot {
        n: "bg-milky",
        x: -11.0,
        y: 26.0,
        w: 70.0,
        xm: Some(-10.0),
        ym: Some(27.0),
        wm: Some(124.0),
        r: -3.3,
        h: 46.0,
        hm: Some(24.0),
        ..SPOT
    },
    Spot {
        n: "bg-well",
        x: 52.0,
        y: 21.0,
        w: 56.0,
        xm: Some(-12.0),
        ym: Some(45.0),
        wm: Some(130.0),
        r: 4.4,
        h: 52.0,
        hm: Some(28.0),
        ..SPOT
    },
    Spot {
        n: "bg-night",
        x: 28.0,
        y: 48.0,
        w: 34.0,
        xm: Some(22.0),
        ym: Some(53.0),
        wm: Some(76.0),
        r: -5.2,
        h: 18.0,
        hm: Some(13.0),
        ..SPOT
    },
    Spot {
        n: "bg-fire",
        x: -14.0,
        y: 66.0,
        w: 122.0,
        xm: Some(-6.0),
        ym: Some(69.0),
        wm: Some(172.0),
        r: -1.8,
        h: 36.0,
        hm: Some(32.0),
        ..SPOT
    },
];
const DOWN_MID: [Spot; 4] = [
    Spot { n: "romanlamp", x: 2.0, y: 3.0, w: 10.0, xm: Some(60.0), ym: Some(1.0), wm: Some(26.0), mo: "swim", ..SPOT },
    Spot {
        n: "hanlamp",
        x: 46.0,
        y: 40.0,
        w: 9.0,
        xm: Some(70.0),
        ym: Some(40.0),
        wm: Some(22.0),
        mo: "pulse",
        d: 2,
        ..SPOT
    },
    Spot { n: "snuff", x: 3.0, y: 70.0, w: 7.0, xm: Some(4.0), ym: Some(72.0), wm: Some(16.0), mo: "drift", ..SPOT },
    Spot {
        n: "nautiluscup",
        x: 70.0,
        y: 92.0,
        w: 7.0,
        xm: Some(70.0),
        ym: Some(93.0),
        wm: Some(16.0),
        mo: "pulse",
        d: 1,
        ..SPOT
    },
];
const DOWN_FORE: [Spot; 3] = [
    Spot {
        n: "glassbottle",
        x: 95.0,
        y: 52.0,
        w: 6.0,
        xm: Some(88.0),
        ym: Some(49.0),
        wm: Some(12.0),
        r: 10.0,
        mo: "sway",
        ..SPOT
    },
    Spot {
        n: "mercury",
        x: 94.0,
        y: 80.0,
        w: 5.0,
        xm: Some(88.0),
        ym: Some(82.0),
        wm: Some(10.0),
        r: -12.0,
        mo: "sway",
        ..SPOT
    },
    Spot {
        n: "ladybird",
        x: 30.0,
        y: 96.0,
        w: 6.0,
        xm: Some(4.0),
        ym: Some(88.0),
        wm: Some(12.0),
        r: -24.0,
        mo: "crawl",
        ..SPOT
    },
];
const DOWN_MARKS: [Mark; 7] = [
    mark("star", 40.0, 1.0, 9.0, "acid", 4.0, false),
    mark("scribble", 84.0, 4.0, 12.0, "cyan", 0.0, false),
    mark("splat", 90.0, 34.0, 10.0, "magenta", 0.0, false),
    mark("confetti", 18.0, 49.0, 22.0, "pink", 0.0, false),
    mark("bolt", 55.0, 62.0, 5.0, "cyan", 6.0, false),
    mark("arrow", 44.0, 75.0, 10.0, "yellow", 30.0, true),
    mark("ribbon", 4.0, 83.0, 44.0, "violet", -2.0, false),
];
const END_GROUNDS: [Spot; 2] = [
    Spot {
        n: "bg-galaxy",
        x: -6.0,
        y: -7.0,
        w: 64.0,
        xm: Some(-24.0),
        ym: Some(-1.0),
        wm: Some(150.0),
        r: -2.1,
        h: 114.0,
        hm: Some(54.0),
        ..SPOT
    },
    Spot {
        n: "bg-wheel",
        x: 50.0,
        y: -8.0,
        w: 56.0,
        xm: Some(-12.0),
        ym: Some(46.0),
        wm: Some(136.0),
        r: 2.8,
        h: 116.0,
        hm: Some(56.0),
        ..SPOT
    },
];
const END_MID: [Spot; 7] = [
    Spot { n: "hanlamp", x: 38.0, y: 6.0, w: 10.0, xm: Some(62.0), ym: Some(2.0), wm: Some(28.0), mo: "pulse", ..SPOT },
    Spot {
        n: "kantharos",
        x: 60.0,
        y: 46.0,
        w: 9.0,
        xm: Some(4.0),
        ym: Some(70.0),
        wm: Some(24.0),
        mo: "drift",
        ..SPOT
    },
    Spot {
        n: "fishlamp",
        x: 86.0,
        y: 6.0,
        w: 10.0,
        xm: Some(70.0),
        ym: Some(72.0),
        wm: Some(26.0),
        mo: "swim",
        ..SPOT
    },
    Spot { n: "joseon", x: 4.0, y: 58.0, w: 6.0, xm: Some(40.0), ym: Some(76.0), wm: Some(14.0), mo: "sway", ..SPOT },
    Spot {
        n: "scarab",
        x: 47.0,
        y: 62.0,
        w: 6.0,
        xm: Some(86.0),
        ym: Some(40.0),
        wm: Some(12.0),
        r: 30.0,
        mo: "crawl",
        ..SPOT
    },
    Spot { n: "cooler", x: 74.0, y: 70.0, w: 9.0, xm: Some(22.0), ym: Some(86.0), wm: Some(22.0), mo: "pulse", ..SPOT },
    Spot {
        n: "romanlamp",
        x: 24.0,
        y: 74.0,
        w: 10.0,
        xm: Some(60.0),
        ym: Some(88.0),
        wm: Some(24.0),
        mo: "swim",
        ..SPOT
    },
];
const END_MARKS: [Mark; 6] = [
    mark("star", 50.0, 30.0, 10.0, "magenta", -10.0, false),
    mark("confetti", 4.0, 2.0, 24.0, "acid", 0.0, false),
    mark("bolt", 75.0, 20.0, 4.0, "yellow", 16.0, false),
    mark("ribbon", 30.0, 70.0, 40.0, "cyan", -3.0, false),
    mark("splat", 88.0, 60.0, 10.0, "orange", 0.0, false),
    mark("scribble", 8.0, 80.0, 14.0, "pink", 0.0, false),
];

fn pos(s: &Spot) -> String {
    format!(
        "--x:{}%;--y:{}%;--w:{}%;--xm:{}%;--ym:{}%;--wm:{}%;--r:{}deg",
        s.x,
        s.y,
        s.w,
        s.xm.unwrap_or(s.x),
        s.ym.unwrap_or(s.y),
        s.wm.unwrap_or(s.w * 1.7),
        s.r,
    )
}

/// Pictures between the ground and the text fields (`fore` = above the fields' edges, still under every word).
fn decos(spots: &'static [Spot], seed: u32, fore: bool) -> impl IntoView + use<> {
    let list = spots
        .iter()
        .zip(0_u32..)
        .map(|(s, i)| {
            let seed = seed + i * 7;
            let (w0, w1, h, cut) = deco_size(s.n);
            let name = s.n;
            let mask = (!cut).then(|| clip(poly(seed, 0.18, 0.07, 72)));
            let class = format!(
                "rc-deco rc-pic {} {} {}",
                if s.mo.is_empty() { String::new() } else { format!("rc-{}", s.mo) },
                if s.d == 0 { String::new() } else { format!("rc-d{}", s.d) },
                if s.wide { "rc-wide" } else { "" },
            );
            let sizes = format!(
                "(max-width: 900px) {}vw, {}vw",
                js_round(s.wm.unwrap_or(s.w * 1.7) * 0.9),
                js_round(s.w * 0.95),
            );
            let tape = s.tape.then(|| view! { <span class="rc-tape" style=clip(tape_css(seed + 3))></span> });
            view! {
                <span class=class style=pos(s)>
                    <span class="rc-pic-move">
                        <img
                            src=format!("{DIR}/{name}-{w0}.webp")
                            srcset=format!("{DIR}/{name}-{w0}.webp {w0}w, {DIR}/{name}-{w1}.webp {w1}w")
                            sizes=sizes
                            width=w1
                            height=h
                            alt=""
                            loading="lazy"
                            decoding="async"
                            style=mask
                        />
                        {tape}
                    </span>
                </span>
            }
        })
        .collect::<Vec<_>>();
    view! { <div class=if fore { "rc-fore" } else { "rc-mid" } aria-hidden="true">{list}</div> }
}

/// The big toned grounds under a section's strata: torn sheets, stacked down the section.
fn grounds(spots: &'static [Spot], seed: u32, eager: bool) -> impl IntoView + use<> {
    spots
        .iter()
        .zip(0_u32..)
        .map(|(s, i)| {
            let (w0, w1, h, _) = deco_size(s.n);
            let name = s.n;
            let style = format!(
                "{};--h:{}%;--hm:{}%;clip-path:{}",
                pos(s),
                s.h,
                s.hm.unwrap_or(s.h),
                jitter(seed + i * 11, 3.4, 22),
            );
            view! {
                <img
                    class="rc-ground"
                    src=format!("{DIR}/{name}-{w0}.webp")
                    srcset=format!("{DIR}/{name}-{w0}.webp {w0}w, {DIR}/{name}-{w1}.webp {w1}w")
                    sizes=format!("(max-width: 900px) 100vw, {}vw", js_round(s.w))
                    width=w1
                    height=h
                    alt=""
                    loading=if eager && i == 0 { "eager" } else { "lazy" }
                    decoding="async"
                    style=style
                />
            }
        })
        .collect::<Vec<_>>()
}

/// A mark's outline, and whether it is stroked rather than filled.
fn mark_path(kind: &str, seed: u32) -> (String, bool) {
    let d = match kind {
        "star" => starburst_path(Star {
            seed,
            cx: 50.0,
            cy: 50.0,
            r: 46.0,
            rays: 9 + (seed % 7) as usize,
            inner: 0.48,
            jitter: 0.3,
            t: 0.0,
        }),
        "splat" => splat_path(Splat { seed, cx: 50.0, cy: 50.0, r: 24.0, fingers: 6 + (seed % 4) as usize, t: 0.0 }),
        "bolt" => bolt_path(Bolt { seed, x1: 18.0, y1: 4.0, x2: 80.0, y2: 96.0, w: 7.0, teeth: 5 }),
        "ribbon" => {
            ribbon_path(Ribbon { seed, x1: 2.0, y1: 50.0, x2: 98.0, y2: 50.0, w: 18.0, amp: Some(12.0), t: 0.0 })
        }
        "scribble" => return (scribble_path(Scribble { seed, x: 4.0, y: 20.0, w: 92.0, h: 60.0, loops: 8 }), true),
        "arrow" => arrow_path(Arrow { seed, x1: 6.0, y1: 70.0, x2: 92.0, y2: 30.0, w: 5.0, head: 3.0 }),
        // Cut-paper confetti: a dozen small torn scraps in one path.
        _ => (0..12_u32)
            .map(|i| {
                let cx = f64::from(8 + (i * 37 + seed * 13) % 84);
                let cy = f64::from(8 + (i * 53 + seed * 7) % 84);
                let s = f64::from(3 + (i * 7 + seed) % 5);
                let a = f64::from((i * 41 + seed) % 360) * (PI / 180.0);
                let points: Vec<Pt> = (0..7_u32)
                    .map(|k| {
                        let t = a + (f64::from(k) / 7.0) * PI * 2.0;
                        let rr = s * (0.6 + f64::from(((i + k) * 29 + seed) % 10) / 14.0);
                        (cx + t.cos() * rr * 1.5, cy + t.sin() * rr * 0.7)
                    })
                    .collect();
                path_of(&points, 1) + "Z"
            })
            .collect(),
    };
    (d, false)
}

/// The shapes between the pictures, each its own small drawing.
fn marks(list: &'static [Mark], seed: u32) -> impl IntoView + use<> {
    let spans = list
        .iter()
        .zip(0_u32..)
        .map(|(m, i)| {
            let (d, stroke) = mark_path(m.k, seed + i * 17);
            let style = format!("--x:{}%;--y:{}%;--w:{}%;--r:{}deg;--mc:var(--c-{})", m.x, m.y, m.w, m.r, m.c);
            view! {
                <span class=format!("rc-mark rc-mark-{} {}", m.k, if m.wide { "rc-wide" } else { "" }) style=style>
                    <svg viewBox="0 0 100 100" focusable="false">
                        <path d=d class=stroke.then_some("rc-mark-stroke")></path>
                    </svg>
                </span>
            }
        })
        .collect::<Vec<_>>();
    view! { <div class="rc-marks" aria-hidden="true">{spans}</div> }
}

/// A heading set along a wobbling path.
fn path_heading(text: &'static str, seed: u32, class: &str) -> impl IntoView + use<> {
    let id = format!("rc-path-{seed}");
    view! {
        <h3 class=format!("rc-pathtext {class}")>
            <svg viewBox="0 0 1000 130" focusable="false">
                <path id=id.clone() d=line(seed, 10.0, 78.0, 990.0, 78.0, 26.0, Some(60.0)) fill="none"></path>
                <text>
                    <textPath href=format!("#{id}") textLength="960" lengthAdjust="spacingAndGlyphs">{text}</textPath>
                </text>
            </svg>
        </h3>
    }
}

/// A ticker of the ground's layers: words the layer cards carry, so it is hidden from readers.
fn ticker(t: T) -> impl IntoView {
    let items: Vec<String> = STRATA
        .iter()
        .map(|&(id, from, to)| {
            let range: Cow<'static, str> = match to {
                None => t.s("cellar.max.rockDepth", "50 to 100 m, in the valley").into(),
                Some(to) if to == from => format!("{from:.1} m").into(),
                Some(to) => format!("{from:.1}–{to:.1} m").into(),
            };
            format!("{range} · {}", stratum_text(t, id).0)
        })
        .collect();
    let run = items.join("  ✶  ");
    view! {
        <div class="rc-ticker" aria-hidden="true">
            <span class="rc-ticker-field" style=clip(jitter(905, 1.2, 40))></span>
            <span class="rc-ticker-run">
                <span>{format!("{run}  ✶  ")}</span>
                <span>{format!("{run}  ✶  ")}</span>
            </span>
        </div>
    }
}

/// A depth line: "2.4 m · 13 °C · The water table".
fn depth(m: f64, label: &'static str) -> impl IntoView {
    view! {
        <p class="rp-depth rc-depth ">
            {field(js_round(m * 100.0) as u32 + 7, 6.0)}
            <span>
                <bdi>{format!("{m:.1} m")}</bdi>
                " · "
                <bdi>{format!("{} °C", temp_at_depth(m))}</bdi>
                " · "
                {label}
            </span>
        </p>
    }
}

/// A layer of ground: its depth range, its name and a true fact about the ground there.
fn layer(t: T, id: &'static str, range: Cow<'static, str>, seed: u32, class: &str) -> impl IntoView + use<> {
    let (name, fact) = stratum_text(t, id);
    view! {
        <aside class=format!("rc-layer {class}") data-stratum=id>
            {field(seed, 3.2)}
            <p class="rc-layer-kicker">{t.s("cellar.max.ground", "The ground here")}" · "<bdi>{range}</bdi></p>
            <h3 class="rc-layer-name">{name}</h3>
            <p class="rc-layer-fact">{fact}</p>
        </aside>
    }
}

// ── the racks ────────────────────────────────────────────────────────────

/// A luggage tag: a torn sheet with one clipped corner, for the pairing prices.
fn tag_clip() -> String {
    let mut r = rng(229);
    let mut j = move || (r.next() - 0.5) * 1.6;
    let mut points: Vec<Pt> = Vec::new();
    for i in 0..=12 {
        let x = 8.0 + f64::from(i) * 7.6 + j();
        points.push((x, j() + 1.0));
    }
    for i in 1..=6 {
        let x = 100.0 + j();
        points.push((x, f64::from(i) * 16.0 + j()));
    }
    for i in (0..=12).rev() {
        let x = 8.0 + f64::from(i) * 7.6 + j();
        points.push((x, 99.0 + j()));
    }
    for (x, y) in [(4.0, 80.0), (0.0, 64.0), (1.0, 40.0), (0.0, 22.0), (4.0, 10.0)] {
        let x = x + j();
        points.push((x, y + j()));
    }
    percent_polygon(&points)
}

fn racks(t: T) -> impl IntoView {
    const BOTTLE: [&str; 9] = ["ochre", "rust", "cobalt", "umber", "plum", "rust", "plum", "petrol", "umber"];
    let grape = t.s("cellar.max.grape", "Grape");
    let soil_word = t.s("cellar.max.soil", "Soil");
    let fruit_word = t.s("cellar.max.fruit", "Made from");
    // The margin notes' hand-drawn arrows, pointing back at the pour.
    let arrows = [0_u32, 1, 2].map(|k| {
        let y1 = 14.0 + f64::from(k) * 8.0;
        let y2 = 40.0 - f64::from(k) * 6.0;
        arrow_path(Arrow { seed: 340 + k, x1: 96.0, y1, x2: 8.0, y2, w: 4.0, head: 2.6 })
    });
    let rows = COURSES
        .iter()
        .zip(0_u32..)
        .map(|(c, i)| {
            let at = i as usize;
            let [grapes, soil, fruit, note] = rack_text(t, c.id);
            let none = c.id == "birch-caviar";
            let pairing = course_text(t, c.id).pairing;
            // "Riesling, Mosel 2021": the name big, the place small.
            let (wine, place) = pairing.split_once(", ").unwrap_or((pairing, ""));
            let d = rack_depth(at);
            view! {
                <tr role="row" class=format!("rc-rack rc-rack-{}", i % 3) data-rack=c.id style=format!("--i:{i}")>
                    <th scope="row" role="rowheader" class="rp-rack-course">
                        <span class="rc-rack-field" aria-hidden="true" style=clip(jitter(300 + i, 1.6, 24))></span>
                        {rack_bottle(330 + i, BOTTLE[at])}
                        <span class="rp-rack-no" aria-hidden="true">{format!("{:02}", c.no)}</span>
                        <span class="rc-rack-depth">
                            <bdi>{format!("{d:.1} m")}</bdi>
                            " · "
                            <bdi>{format!("{} °C", temp_at_depth(d))}</bdi>
                        </span>
                        <a href=format!("/rebar-rutabaga/menu/{}", c.id)>{course_text(t, c.id).name}</a>
                    </th>
                    <td role="cell" class="rp-rack-wine" data-none=if none { "true" } else { "false" }>
                        <span class="rp-pour">{wine}</span>
                        {(!place.is_empty()).then(|| view! { <span class="rp-place">{place}</span> })}
                        <span class="rc-facet"><b>{grape}</b>" "{grapes}</span>
                        <span class="rc-facet"><b>{soil_word}</b>" "{soil}</span>
                    </td>
                    <td role="cell" class="rp-rack-juice">
                        <span class="rp-pour rp-pour-juice">{juice_pairing(t, c.id)}</span>
                        <span class="rc-facet"><b>{fruit_word}</b>" "{fruit}</span>
                    </td>
                    <td role="cell" class="rc-rack-note">
                        <svg class="rc-note-arrow" viewBox="0 0 100 60" aria-hidden="true" focusable="false">
                            <path d=arrows[at % 3].clone()></path>
                        </svg>
                        <span>{note}</span>
                    </td>
                </tr>
            }
        })
        .collect::<Vec<_>>();
    let balloon = |seed, roughness, spikes, points| clip(poly(seed, roughness, spikes, points));
    view! {
        <section class="rp-cel-sec rc-sec rc-racks-sec" aria-labelledby="rp-pour">
            <div class="rc-back" aria-hidden="true">
                {strata(&[
                    (201, -4.0, 2.0, "rust"),
                    (202, 9.0, 3.0, "ochre"),
                    (203, 24.0, 2.5, "umber"),
                    (204, 27.0, 3.0, "rust"),
                    (205, 43.0, 3.5, "clay"),
                    (206, 56.0, 2.0, "cobalt"),
                    (207, 59.0, 3.0, "clay"),
                    (208, 74.0, 3.5, "plum"),
                    (209, 88.0, 2.5, "petrol"),
                ])}
                {grounds(&RACKS_GROUNDS, 240, false)}
                {marks(&RACKS_MARKS, 250)}
                {bubbles(210, 9, "warm")}
            </div>
            {decos(&RACKS_MID, 260, false)}
            <div class="rc-collage">
                {pic(t, "whitescave", 211, "rc-d2 rc-drift", "(max-width: 800px) 34vw, 18vw", false)}
                {pic(t, "ammonite", 212, "rc-d3 rc-spin", "(max-width: 800px) 38vw, 20vw", false)}
                {pic(t, "trilobite", 213, "rc-d1 rc-crawl", "(max-width: 800px) 24vw, 12vw", false)}
                {pic(t, "crystal", 214, "rc-d2 rc-pulse", "(max-width: 800px) 22vw, 11vw", false)}
                {pic(t, "mammoth", 215, "rc-d3 rc-drift", "(max-width: 800px) 36vw, 18vw", false)}
                {pic(t, "trilobite2", 216, "rc-d1 rc-crawl", "(max-width: 800px) 18vw, 9vw", false)}
            </div>
            {decos(&RACKS_FORE, 270, true)}
            <div class="rc-front">
                {depth(0.4, t.s("cellar.depthRacks", "The first racks"))}
                <div class="rc-racks-head">
                    {field(221, 2.0)}
                    <h2 id="rp-pour" class="rp-h2 rc-h2">{t.s("cellar.pourTitle", "Eight pours for nine courses.")}</h2>
                    <p class="rp-lede">
                        {t.s("cellar.pourLede", "The birch caviar is served with nothing, because anything would be in the way. Every other course has one glass, poured at the table, about 70 ml.")}
                    </p>
                </div>
                {layer(t, "crust", "0.4–1.2 m".into(), 222, "rc-layer-crust")}
                <table class="rp-racks rc-racks" role="table">
                    <caption class="rc-tag">
                        <span aria-hidden="true" class="rc-field rc-tag-field" style=clip(tag_clip())></span>
                        <span aria-hidden="true" class="rc-tag-hole" style=balloon(226, 0.3, 0.1, 24)></span>
                        <svg class="rc-tag-string" viewBox="0 0 120 40" aria-hidden="true" focusable="false">
                            <path d=line(230, 0.0, 30.0, 118.0, 8.0, 4.0, Some(8.0))></path>
                        </svg>
                        <span>
                            {t.with(
                                "cellar.cardCaption",
                                "Wine pairing {{wine}} a guest; juice pairing {{juice}}, pressed and fermented in the kitchen.",
                                &[("wine", &kronor(WINE_PAIRING_SEK)), ("juice", &kronor(JUICE_PAIRING_SEK))],
                            )}
                        </span>
                    </caption>
                    <thead role="rowgroup">
                        <tr role="row">
                            <th scope="col" role="columnheader">{t.s("cellar.colCourse", "Course")}</th>
                            <th scope="col" role="columnheader">{t.s("cellar.colWine", "Wine")}</th>
                            <th scope="col" role="columnheader">{t.s("cellar.colJuice", "Juice")}</th>
                            <th scope="col" role="columnheader">{t.s("cellar.max.colNote", "Note")}</th>
                        </tr>
                    </thead>
                    <tbody role="rowgroup">{rows}</tbody>
                </table>
                {layer(t, "clay", format!("1.2–{WATER_DEPTH_M:.1} m").into(), 224, "rc-layer-clay")}
                <p class="rc-aside rc-aside-shells rc-balloon">
                    <span aria-hidden="true" class="rc-field" style=balloon(225, 0.16, 0.05, 90)></span>
                    <span aria-hidden="true" class="rc-balloon-lump rc-lump-1" style=balloon(227, 0.3, 0.08, 30)></span>
                    <span aria-hidden="true" class="rc-balloon-lump rc-lump-2" style=balloon(228, 0.3, 0.08, 30)></span>
                    <span>{t.s("cellar.max.shells", "The younger clay above the glacial clay holds shells of warmer-water animals. Oyster shells have been found in it.")}</span>
                </p>
            </div>
        </section>
    }
}

// ── the water table ──────────────────────────────────────────────────────

fn water(t: T) -> impl IntoView {
    let title = t.s("cellar.max.waterTitle", "Below the last rack, the clay is wet.");
    view! {
        <section class="rp-cel-sec rc-sec rc-water" aria-labelledby="rc-water">
            <div class="rc-back" aria-hidden="true">
                {strata(&[
                    (401, -4.0, 2.0, "petrol"),
                    (402, 18.0, 4.0, "cobalt"),
                    (403, 35.0, 3.0, "cyan"),
                    (404, 38.0, 3.5, "petrol"),
                    (405, 62.0, 4.0, "plum"),
                    (406, 84.0, 3.0, "night"),
                ])}
                {grounds(&WATER_GROUNDS, 440, false)}
                {marks(&WATER_MARKS, 450)}
                {bubbles(410, 11, "cold")}
            </div>
            {decos(&WATER_MID, 460, false)}
            <div class="rc-collage">
                {pic(t, "bothnia", 411, "rc-d2 rc-drift", "(max-width: 800px) 56vw, 30vw", false)}
                {pic(t, "medusa", 412, "rc-d3 rc-pulse", "(max-width: 800px) 34vw, 17vw", false)}
                {pic(t, "siphon", 413, "rc-d1 rc-spin", "(max-width: 800px) 30vw, 15vw", false)}
                {pic(t, "ophio", 414, "rc-d2 rc-spin", "(max-width: 800px) 30vw, 14vw", false)}
            </div>
            {decos(&WATER_FORE, 470, true)}
            <div class="rc-front">
                {depth(WATER_DEPTH_M, t.s("cellar.max.waterKicker", "The water table"))}
                <div class="rc-water-text">
                    {field(421, 2.4)}
                    <h2 id="rc-water" class="rp-h2 rc-h2">{title}</h2>
                    <p class="rp-body">
                        {t.s("cellar.max.waterBody", "The groundwater under the hall stands about 2.4 metres down, and the store sits in it. The foundry’s engineers set the pit in watertight concrete, which is why it holds eleven degrees and never floods.")}
                    </p>
                </div>
                {layer(t, "water", format!("{WATER_DEPTH_M:.1}–{STORE_DEPTH_M:.1} m").into(), 422, "rc-layer-water")}
                <p class="rc-aside rc-aside-rule">
                    {field(423, 3.0)}
                    <span>{t.s("cellar.max.waterRule", "A building site in Göteborg is often allowed to lower the groundwater round it by no more than 30 centimetres.")}</span>
                </p>
                <p class="rc-aside rc-aside-shore">
                    {field(424, 3.0)}
                    <span>{t.s("cellar.max.shoreline", "After the ice the sea stood 90 to 100 metres above today’s level here. The land is still rising, about 2 mm a year.")}</span>
                </p>
            </div>
        </section>
    }
}

// ── the oil store ────────────────────────────────────────────────────────

/// One speck of a region by itself, for the key: its path and the box round it.
fn sample(specks: &[Speck], region: &str) -> (String, String) {
    let Some(speck) = specks.iter().find(|s| s.region == region) else { return Default::default() };
    let (mut x, mut y, mut min_x, mut min_y, mut max_x, mut max_y) = (0, 0, 0, 0, 0, 0);
    let mut d = "M0 0".to_owned();
    for &(dx, dy) in &speck.steps {
        x += dx;
        y += dy;
        (min_x, min_y) = (min_x.min(x), min_y.min(y));
        (max_x, max_y) = (max_x.max(x), max_y.max(y));
        let _ = write!(d, "l{dx} {dy}");
    }
    d.push('z');
    let pad = 2;
    let view = format!("{} {} {} {}", min_x - pad, min_y - pad, max_x - min_x + pad * 2, max_y - min_y + pad * 2);
    (d, view)
}

fn bottle_field(t: T) -> impl IntoView {
    let specks = bottle_specks();
    let paths = BOTTLE_REGIONS
        .iter()
        .flat_map(|r| [(r, 0), (r, 1)])
        .map(|(r, tone)| view! { <path fill=r.fill[tone] d=speck_path(&specks, r.id, tone)></path> })
        .collect::<Vec<_>>();
    let regions = BOTTLE_REGIONS
        .iter()
        .map(|r| {
            let (d, view_box) = sample(&specks, r.id);
            view! {
                <li data-region=r.id>
                    <svg class="rc-region-speck" viewBox=view_box aria-hidden="true" focusable="false">
                        <path d=d fill=r.fill[0]></path>
                    </svg>
                    <span class="rc-region-name">{region_name(t, r.id)}</span>
                    <span class="rc-region-n">{one_decimal(r.n as f64)}</span>
                </li>
            }
        })
        .collect::<Vec<_>>();
    let said = format!(
        "{} {}",
        t.s("cellar.max.bottlesCaption", "One speck for each bottle, lying in bands by region."),
        t.s("cellar.bottlesCaption", "One dot for each bottle. 35 × 40."),
    );
    view! {
        <figure class="rp-bottles-fig rc-bottles-fig">
            <div class="rc-bottles-ground" aria-hidden="true" style=clip(jitter(611, 2.4, 24))></div>
            <div
                class="rc-bottles"
                role="img"
                aria-label=t.s("cellar.max.bottlesLabel", "A field of 1,400 irregular specks in bands of colour, one for each bottle in the store, grouped by region.")
            >
                <svg
                    class="rc-bottles-svg"
                    viewBox=format!("-12 -12 {} {}", FIELD_W + 24.0, FIELD_H + 24.0)
                    aria-hidden="true"
                    focusable="false"
                >
                    {paths}
                </svg>
            </div>
            <figcaption>
                {field(612, 3.0)}
                <span>{said}</span>
            </figcaption>
            <div class="rc-regions-box">
                {field(613, 2.2)}
                {path_heading(t.s("cellar.max.regionsTitle", "The 1,400, by region"), 614, "rc-regions-title")}
                <ul class="rc-regions">{regions}</ul>
                <p class="rc-regions-note">{t.s("cellar.max.regionsNote", "Each region has its own colour and its own shape of speck.")}</p>
            </div>
        </figure>
    }
}

/// The deep card's speech balloon: a lumpy body with a tail down towards the anglerfish.
fn deep_balloon() -> String {
    let mut r = rng(532);
    let mut points: Vec<Pt> = Vec::new();
    let n = 64;
    for i in 0..n {
        let a = (f64::from(i) / f64::from(n)) * PI * 2.0;
        let k = 0.9 + 0.07 * (a * 3.0 + 1.3).sin() + 0.04 * (a * 7.0).sin() + (r.next() - 0.5) * 0.08;
        points.push((50.0 + a.cos() * 48.0 * k, 45.0 + a.sin() * 45.0 * k));
        if i == 19 {
            points.push((30.0 + r.next() * 3.0, 100.0));
            points.push((24.0 + r.next() * 3.0, 88.0));
        }
    }
    percent_polygon(&points)
}

fn downstairs(t: T) -> impl IntoView {
    let title = t.s("cellar.downTitle", "The foundry’s oil store.");
    let facts = [
        (t.s("cellar.factBottles", "Bottles"), one_decimal(1400.0)),
        (t.s("cellar.factTemp", "Temperature"), "11 °C".to_owned()),
        (t.s("cellar.factDepth", "Below the slab"), "3.2 m".to_owned()),
        (t.s("cellar.factGlass", "By the glass"), t.s("cellar.factGlassValue", "Twelve, changed weekly").to_owned()),
        (
            t.s("cellar.factCorkage", "Your own bottle"),
            t.with("cellar.factCorkageValue", "{{price}}, one bottle per table", &[("price", &kronor(450))])
                .into_owned(),
        ),
    ];
    let facts = facts.into_iter().map(|(k, v)| view! { <div><dt>{k}</dt><dd>{v}</dd></div> }).collect::<Vec<_>>();
    let body = t.s("cellar.downBody", "The foundry kept its cutting oil in a concrete pit under the weighbridge, which holds eleven degrees all year without a compressor. It took four months to get the smell out. Now it holds 1,400 bottles, mostly the cool, high-acid wines that stand up to a sphere: Mosel, Jura, Chablis, the Loire, the northern Rhône.");
    let fragments = sentences(body)
        .into_iter()
        .enumerate()
        .map(|(i, frag)| view! { <p class=format!("rp-body rc-frag rc-frag-{}", i % 4)>{frag.to_owned()}</p> })
        .collect::<Vec<_>>();
    let rules_margin = line(524, 12.0, 0.0, 12.0, 100.0, 0.6, Some(6.0));
    let rules_lines: String = (0..6_u32)
        .map(|i| {
            let y = 16.0 + f64::from(i) * 16.0;
            line(525 + i, 0.0, y, 100.0, y, 0.5, Some(7.0))
        })
        .collect();
    view! {
        <section class="rp-cel-sec rc-sec rp-cel-down rc-down" aria-labelledby="rp-down">
            <div class="rc-back" aria-hidden="true">
                {strata(&[
                    (501, -4.0, 2.0, "night"),
                    (502, 22.0, 3.0, "deep"),
                    (503, 41.0, 2.0, "magenta"),
                    (504, 43.0, 3.0, "night"),
                    (505, 70.0, 3.0, "acid"),
                    (506, 72.0, 3.5, "deep"),
                    (507, 90.0, 2.5, "night"),
                ])}
                {grounds(&DOWN_GROUNDS, 540, false)}
                {marks(&DOWN_MARKS, 550)}
                {bubbles(510, 12, "cold")}
                <span class="rc-deep-n" aria-hidden="true">"3.2"</span>
            </div>
            <div class="rc-collage">
                {pic(t, "aurora", 511, "rc-d1 rc-drift", "(max-width: 800px) 80vw, 44vw", false)}
                {pic(t, "tracho", 512, "rc-d3 rc-pulse rc-glow", "(max-width: 800px) 34vw, 17vw", false)}
                {pic(t, "radiolaria", 513, "rc-d2 rc-spin rc-glow", "(max-width: 800px) 30vw, 15vw", false)}
                {pic(t, "ascidia", 514, "rc-d1 rc-pulse", "(max-width: 800px) 34vw, 17vw", false)}
                {pic(t, "boxfish", 515, "rc-d3 rc-drift", "(max-width: 800px) 30vw, 15vw", false)}
                {pic(t, "ceratias", 516, "rc-d2 rc-swim rc-glow", "(max-width: 800px) 46vw, 24vw", false)}
                {pic(t, "caulophryne", 517, "rc-d1 rc-pulse rc-glow", "(max-width: 800px) 28vw, 13vw", false)}
            </div>
            {decos(&DOWN_MID, 560, false)}
            {decos(&DOWN_FORE, 570, true)}
            <div class="rc-front">
                {depth(STORE_DEPTH_M, t.s("cellar.depthStore", "The oil store"))}
                <div class="rp-down-grid rc-down-grid">
                    <div class="rc-down-text">
                        <div class="rc-down-copy">
                            {field(521, 2.0)}
                            <h2 id="rp-down" class="rp-h2 rc-h2">{title}</h2>
                            <div class="rc-frags">
                                <span class="rc-flow" aria-hidden="true">
                                    <img
                                        src="/rebar-rutabaga/collage/cellar/fishlamp-180.webp"
                                        srcset="/rebar-rutabaga/collage/cellar/fishlamp-180.webp 180w, /rebar-rutabaga/collage/cellar/fishlamp-360.webp 360w"
                                        sizes="160px"
                                        width="360"
                                        height="277"
                                        alt=""
                                        loading="lazy"
                                        decoding="async"
                                    />
                                </span>
                                {fragments}
                            </div>
                            <p class="rp-body">
                                {t.s("cellar.downBody2", "Non-drinkers are not an afterthought: the juice pairing is made in the kitchen that afternoon, from the same producers as the food.")}
                            </p>
                        </div>
                        <div class="rc-facts-box rc-card">
                            {field(522, 1.2)}
                            <svg class="rc-card-rules" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                                <path class="rc-card-margin" d=rules_margin></path>
                                <path class="rc-card-lines" d=rules_lines></path>
                            </svg>
                            <dl class="rp-facts rc-facts">{facts}</dl>
                        </div>
                        {layer(t, "store", format!("{STORE_DEPTH_M:.1} m").into(), 523, "rc-layer-store")}
                    </div>
                    {bottle_field(t).into_any()}
                </div>
                <div class="rc-under">
                    {layer(t, "rock", t.s("cellar.max.rockDepth", "50 to 100 m, in the valley").into(), 531, "rc-layer-rock")}
                    <div class="rc-deep rc-balloon">
                        <span aria-hidden="true" class="rc-field" style=clip(deep_balloon())></span>
                        {path_heading(t.s("cellar.max.deepTitle", "Every layer of this clay was once a sea floor."), 533, "rc-deep-title")}
                        <p>{t.s("cellar.max.deepBody", "Down in the dark, most animals make their own light. In a survey of the water off California from the surface to 4,000 metres, three in four animals seen could.")}</p>
                    </div>
                </div>
            </div>
        </section>
    }
}

// ── the gauge ────────────────────────────────────────────────────────────

fn gauge(t: T) -> impl IntoView {
    let spine = line(701, 10.0, 0.0, 10.0, 1000.0, 3.0, Some(12.0));
    let ticks: String = (0..33_u32)
        .map(|i| {
            let y = (f64::from(i) / 32.0) * 1000.0;
            line(720 + i, 10.0, y, if i % 5 == 0 { 34.0 } else { 22.0 }, y + 1.5, 1.2, None)
        })
        .collect();
    let bob =
        blob_path(Blob { seed: 760, cx: 20.0, cy: 20.0, r: 12.0, roughness: 0.3, spikes: 0.14, ..Default::default() });
    let numbers = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, STORE_DEPTH_M]
        .into_iter()
        .map(|m| {
            let style = format!("inset-block-start:{}%", (m / STORE_DEPTH_M) * 100.0);
            view! { <span class="rp-gauge-n" style=style>{format!("{m:.1}")}</span> }
        })
        .collect::<Vec<_>>();
    view! {
        <aside class="rp-gauge rc-gauge" aria-hidden="true">
            <div class="rp-gauge-ruler rc-gauge-ruler">
                <svg class="rc-gauge-svg" viewBox="0 0 40 1000" preserveAspectRatio="none" focusable="false">
                    <path class="rc-gauge-spine" d=spine></path>
                    <path class="rc-gauge-ticks" d=ticks></path>
                </svg>
                <span class="rp-gauge-mark rc-gauge-bob">
                    <svg viewBox="0 0 40 40" focusable="false">
                        <path d=bob></path>
                    </svg>
                </span>
                {numbers}
            </div>
            <p class="rp-gauge-read rc-gauge-read">
                <span class="rc-gauge-k">{t.s("cellar.max.gaugeDepth", "Depth")}</span>
                <bdi><b data-depth="true">"0.0"</b>" m"</bdi>
                <span class="rc-gauge-k">{t.s("cellar.max.gaugeTemp", "Air")}</span>
                <bdi><b data-temp="true">"19"</b>" °C"</bdi>
            </p>
        </aside>
    }
}

// ── the page ─────────────────────────────────────────────────────────────

fn hero(t: T) -> impl IntoView {
    let title = t.s("cellar.h1", "Three metres down, where it stays eleven degrees.");
    let words: Vec<&str> = title.split(' ').collect();
    let last = words.len().saturating_sub(1);
    let words = words
        .into_iter()
        .zip(0_usize..)
        .map(|(word, i)| {
            let style = format!("--i:{i};--rot:{}deg", (i as i64 * 41) % 15 - 7);
            view! { <span class="rc-word" style=style>{word.to_owned()}</span>{(i < last).then_some(" ")} }
        })
        .collect::<Vec<_>>();
    view! {
        <header class="rp-cel-hero rc-sec rc-hero">
            <div class="rc-back" aria-hidden="true">
                {strata(&[
                    (101, -4.0, 2.0, "ochre"),
                    (102, 20.0, 4.0, "rust"),
                    (103, 34.0, 3.0, "cobalt"),
                    (104, 37.0, 3.5, "ochre"),
                    (105, 63.0, 4.0, "umber"),
                    (106, 66.0, 3.0, "rust"),
                    (107, 86.0, 3.0, "ochre"),
                ])}
                {grounds(&HERO_GROUNDS, 170, true)}
                {marks(&HERO_MARKS, 180)}
                {bubbles(110, 7, "warm")}
                <span class="rc-deep-n rc-deep-n-top" aria-hidden="true">"0.0"</span>
            </div>
            <div class="rp-slab rc-slab">
                <span class="rc-slab-ground" aria-hidden="true" style=clip(jitter(120, 9.0, 30))></span>
                <span class="rc-slab-label">
                    {field(121, 6.0)}
                    <span>{t.s("cellar.slabCaption", "The hall's slab")}", "<bdi>"0.0 m"</bdi></span>
                </span>
            </div>
            <div class="rc-collage rc-collage-hero">
                {pic(t, "hamngatan", 131, "rc-d2 rc-drift", "(max-width: 800px) 60vw, 28vw", true)}
                {pic(t, "headframe", 132, "rc-d1 rc-sway", "(max-width: 800px) 50vw, 24vw", false)}
                {pic(t, "grapes", 133, "rc-d3 rc-sway", "(max-width: 800px) 22vw, 11vw", false)}
                {pic(t, "nautilus", 134, "rc-d2 rc-pulse", "(max-width: 800px) 26vw, 13vw", false)}
            </div>
            {decos(&HERO_MID, 190, false)}
            {decos(&HERO_FORE, 195, true)}
            <div class="rp-cel-hero-grid rc-hero-grid">
                <div class="rp-cel-hero-text rc-hero-text">
                    {depth(0.0, t.s("cellar.depthSlab", "The hall’s slab"))}
                    <h1 class="rp-title rc-title">
                        {field(141, 2.2)}
                        <span class="rc-title-words">{words}</span>
                    </h1>
                    <p class="rp-lede rc-lede">
                        {field(142, 2.6)}
                        <span>
                            {t.s("cellar.lede", "Two pairings, poured course by course: one from the cellar under the weighbridge, one pressed and fermented in the kitchen. Both are optional; neither is an afterthought.")}
                        </span>
                    </p>
                </div>
                <figure class="rp-vault rc-vault">
                    <span class="rc-vault-move">
                        <img
                            src="/images/rebar-rutabaga/cellar-vault-1600.webp"
                            width="1600"
                            height="1000"
                            alt=t.s("cellar.vaultAlt", "A barrel-vaulted stone cellar with one small window letting in daylight.")
                            style=clip(poly(150, 0.16, 0.05, 72))
                        />
                    </span>
                    <figcaption class="rc-cap">
                        {field(151, 3.0)}
                        <span>{t.s("cellar.vaultCaption", "A stone vault, not ours.")}</span>
                    </figcaption>
                </figure>
            </div>
            {layer(t, "fill", "0.0–0.4 m".into(), 160, "rc-layer-fill")}
        </header>
    }
}

fn end(t: T) -> impl IntoView {
    view! {
        <footer class="rp-cel-end rc-end">
            <div class="rc-back" aria-hidden="true">
                {strata(&[(801, -4.0, 2.0, "night"), (802, 46.0, 6.0, "deep")])}
                {grounds(&END_GROUNDS, 840, false)}
                {marks(&END_MARKS, 850)}
            </div>
            {decos(&END_MID, 860, false)}
            <p class="rp-closing rc-closing">
                {field(811, 3.0)}
                <span>{t.s("cellar.closingLine", "The first glass is birch sap, and it is on the house.")}</span>
            </p>
            <a href="/rebar-rutabaga/reservations" class="rp-btn rp-btn-solid rc-btn">
                {field_of(812, 8.0, "rc-btn-field")}
                <span>{t.s("site.closing.reserve", "Take a table")}</span>
            </a>
        </footer>
    }
}

fn page() -> AnyView {
    let t = use_t("c-rebar-rutabaga");
    view! {
        <div class="rp-page rp-p-cellar">
            <div class="rp-cel-wrap">
                {gauge(t).into_any()}
                <div class="rp-cel-body">
                    {hero(t).into_any()}
                    {ticker(t).into_any()}
                    {racks(t).into_any()}
                    {water(t).into_any()}
                    {downstairs(t).into_any()}
                </div>
            </div>
            {end(t).into_any()}
        </div>
    }
    .into_any()
}

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    drawn(crate::shell::framed(address, page()))
}
