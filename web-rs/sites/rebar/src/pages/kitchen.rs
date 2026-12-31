//! `/rebar-rutabaga/kitchen` (`KitchenPage.tsx`, `kitchen-copy.ts`). The rails, the live pass, the lit ticket and the
//! map's hover are the script's (`browser/kitchen.rs`).

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{Locale, T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use crate::data::kitchen_pass::{
    Board, Docket, LEAVES_PASS_MIN, SEATING_MIN, Ymd, clock_text, crow_km, day_of_week, next_docket, pass_board,
};
use crate::data::kitchen_shapes::{GroundBox, balloon_css, ground_quad, ground_stack_place, ground_tilt, tag_css};
use crate::data::menu::{COURSES, Technique};
use crate::data::producers::{PRODUCERS, fan_angles, producer_point};
use crate::data::sweden_outline::{MAP_KM, MAP_UNITS, NEIGHBOUR_PATHS, SWEDEN_PATH};
use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Pt, Ribbon, Scribble, Splat, Star, Wobble, arrow_path, blob_path, bolt_path,
    jitter_polygon_css, js_round, polygon_css, ribbon_path, rng, scribble_path, splat_css, splat_path, starburst_css,
    starburst_path, tape_css, wobble_line,
};

const NS: &str = "c-rebar-rutabaga";
const DIR: &str = "/rebar-rutabaga/collage/kitchen";

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    drawn(crate::shell::framed(address, page()))
}

/// `clock`: minutes as "2:50".
fn clock(min: i64) -> String {
    format!("{}:{:02}", min / 60, min % 60)
}

// ── shapes ───────────────────────────────────────────────────────────────

fn jitter(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, t: 0.0 })
}

fn poly(seed: u32, roughness: f64, spikes: f64) -> String {
    polygon_css(Poly { seed, roughness, spikes, ..Default::default() })
}

fn blob(seed: u32, cx: f64, cy: f64, r: f64, roughness: f64, spikes: f64) -> String {
    blob_path(Blob { seed, cx, cy, r, roughness, spikes, ..Default::default() })
}

fn wobble(seed: u32, x1: f64, y1: f64, x2: f64, y2: f64, amp: f64, step: f64) -> String {
    wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: Some(step), t: 0.0 })
}

/// A field's torn outline, for a decorative child.
fn field(seed: u32, tear: f64, class: &str) -> impl IntoView + use<> {
    let style = format!("clip-path:{}", jitter(seed, tear, 20));
    view! { <span aria-hidden="true" class=format!("rk-field {class}") style=style></span> }
}

fn oval(cx: f64, cy: f64, rx: f64, ry: f64, n: u32, a0: f64, a1: f64) -> Vec<Pt> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * f64::from(i) / f64::from(n);
            (cx + a.cos() * rx, cy + a.sin() * ry)
        })
        .collect()
}

/// The strokes of each station's tool, drawn in a 100 × 100 box.
fn tool_strokes(id: &str) -> Vec<Vec<Pt>> {
    use std::f64::consts::PI;
    let round = |cx, cy, rx, ry, n| oval(cx, cy, rx, ry, n, 0.0, PI * 2.0);
    match id {
        "bell" => vec![
            oval(50.0, 60.0, 27.0, 26.0, 18, PI, PI * 2.0),
            vec![(16.0, 60.0), (84.0, 60.0), (88.0, 72.0), (12.0, 72.0), (16.0, 60.0)],
            vec![(50.0, 34.0), (50.0, 24.0)],
            round(50.0, 20.0, 6.0, 4.0, 10),
            vec![(24.0, 80.0), (30.0, 77.0)],
            vec![(76.0, 80.0), (70.0, 77.0)],
        ],
        "knife" => vec![
            vec![
                (6.0, 52.0),
                (22.0, 46.0),
                (62.0, 44.0),
                (64.0, 44.0),
                (64.0, 58.0),
                (34.0, 60.0),
                (14.0, 58.0),
                (6.0, 52.0),
            ],
            vec![(64.0, 46.0), (94.0, 47.0), (97.0, 52.0), (94.0, 57.0), (64.0, 57.0)],
            vec![(71.0, 50.0), (75.0, 54.0)],
            vec![(75.0, 50.0), (71.0, 54.0)],
            vec![(82.0, 50.0), (86.0, 54.0)],
            vec![(86.0, 50.0), (82.0, 54.0)],
        ],
        "spoon" => vec![
            round(28.0, 50.0, 22.0, 14.0, 20),
            vec![(17.0, 45.0), (26.0, 45.0)],
            vec![(17.0, 55.0), (26.0, 55.0)],
            vec![(30.0, 50.0), (40.0, 50.0)],
            vec![(50.0, 47.0), (96.0, 42.0), (97.0, 46.0), (50.0, 53.0)],
        ],
        "oyster" => vec![
            vec![(4.0, 50.0), (26.0, 42.0), (40.0, 45.0), (40.0, 55.0), (26.0, 58.0), (4.0, 50.0)],
            vec![(40.0, 36.0), (45.0, 36.0), (45.0, 64.0), (40.0, 64.0), (40.0, 36.0)],
            round(68.0, 50.0, 23.0, 11.0, 18),
            vec![(56.0, 45.0), (80.0, 45.0)],
            vec![(56.0, 55.0), (80.0, 55.0)],
        ],
        "whisk" => vec![
            vec![(70.0, 45.0), (97.0, 46.0), (97.0, 54.0), (70.0, 55.0), (70.0, 45.0)],
            round(39.0, 50.0, 32.0, 6.0, 16),
            round(39.0, 50.0, 31.0, 12.0, 16),
            round(39.0, 50.0, 30.0, 18.0, 16),
            round(39.0, 50.0, 29.0, 24.0, 16),
        ],
        _ => vec![
            round(50.0, 86.0, 30.0, 7.0, 16),
            vec![(50.0, 86.0), (50.0, 8.0)],
            vec![(28.0, 30.0), (70.0, 25.0), (73.0, 58.0), (31.0, 62.0), (28.0, 30.0)],
            vec![(35.0, 38.0), (62.0, 35.0)],
            vec![(35.0, 46.0), (65.0, 43.0)],
            vec![(35.0, 53.0), (55.0, 51.0)],
        ],
    }
}

fn tool_drawing(id: &str, seed: u32) -> impl IntoView + use<> {
    let strokes: Vec<String> = tool_strokes(id)
        .into_iter()
        .zip(0..)
        .map(|(points, k)| {
            points
                .windows(2)
                .zip(1..)
                .map(|(w, i)| wobble(seed + k * 31 + i * 7, w[0].0, w[0].1, w[1].0, w[1].1, 1.1, 2.5))
                .collect()
        })
        .collect();
    let blot = blob(seed + 3, 50.0, 50.0, 38.0, 0.28, 0.1);
    view! {
        <svg class="rk-tool-svg" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
            <path class="rk-tool-blot" d=blot></path>
            {strokes.into_iter().map(|d| view! { <path class="rk-tool-ink" d=d></path> }).collect_view()}
        </svg>
    }
}

// ── pictures ─────────────────────────────────────────────────────────────

/// Each picture: its two output widths, the height of the larger, and whether it is cut out.
fn dims(name: &str) -> (u32, u32, u32, bool) {
    let (w, h, cut) = match name {
        "heda" => (380, 755, false),
        "lobster" => (410, 516, false),
        "kalf" => (350, 578, false),
        "asparagus" => (360, 456, true),
        "turkeypie" => (380, 466, false),
        "bluebell" => (280, 855, true),
        "yesbay" => (450, 369, false),
        "nordkyn" => (260, 360, false),
        "labeler" => (260, 636, true),
        "locomotive" => (320, 405, true),
        "semaphore" => (280, 595, true),
        "munkedal" => (450, 329, false),
        "modelboard" => (400, 633, false),
        "radish" => (260, 1011, true),
        "eggplant" => (320, 610, true),
        "tomato" => (320, 442, false),
        "chou" => (280, 419, true),
        "citron" => (340, 450, true),
        "vendor" => (210, 566, true),
        "cuneiform" => (240, 458, true),
        "bg-market" => (720, 942, false),
        "bg-centralmarket" => (600, 1118, false),
        "bg-cotan" => (720, 1103, false),
        "bg-fishfleet" => (600, 1141, false),
        "bg-balaklava" => (720, 1117, false),
        "bg-tokyotrain" => (600, 1225, false),
        "bg-customhouse" => (720, 1360, false),
        "bg-hucksters" => (720, 1112, false),
        "bg-kitchenscene" => (720, 745, false),
        "bg-breakfast" => (720, 928, false),
        "bg-kitchensl" => (600, 988, false),
        "bg-gotacanal" => (600, 1139, false),
        "bg-sampler" => (600, 1398, false),
        "bg-fishsl" => (720, 1141, false),
        "bg-jupiter" => (600, 1380, false),
        "bg-eggs" => (720, 1222, false),
        "basket" => (300, 446, false),
        "mice" => (300, 634, false),
        "turnip" => (300, 622, false),
        "bigradish" => (300, 690, false),
        "surimono" => (300, 484, false),
        "watch" => (300, 613, false),
        "walrus" => (300, 678, false),
        "chieftain" => (300, 675, false),
        "anchor" => (300, 676, false),
        "national" => (300, 688, false),
        "shell" => (300, 439, false),
        "bass" => (300, 352, false),
        "mayer" => (300, 861, false),
        "earthrise" => (300, 486, false),
        "saturn" => (300, 601, false),
        "wineglass" => (300, 1419, false),
        "trumpet" => (300, 1332, false),
        "cut-saucepan" => (180, 473, true),
        "cut-kettle" => (180, 472, true),
        "cut-spoon" => (180, 516, true),
        "cut-salt" => (180, 240, true),
        "cut-oysterplate" => (180, 270, true),
        "cut-oysterplate2" => (180, 281, true),
        "cut-nautilus" => (180, 470, true),
        "cut-wallclock" => (180, 458, true),
        "cut-tableclock" => (180, 466, true),
        _ => (180, 259, true),
    };
    (w, w * 2, h, cut)
}

/// A bare decorative picture at two widths.
fn img(name: &str, sizes: String, eager: bool, style: Option<String>) -> impl IntoView + use<> {
    let (small, large, height, _) = dims(name);
    view! {
        <img
            src=format!("{DIR}/{name}-{small}.webp")
            srcset=format!("{DIR}/{name}-{small}.webp {small}w, {DIR}/{name}-{large}.webp {large}w")
            sizes=sizes
            width=large
            height=height
            alt=""
            loading=if eager { "eager" } else { "lazy" }
            decoding="async"
            style=style
        />
    }
}

/// A cut-out or blob-masked picture with its caption on a flat torn tag.
fn pic(name: &str, seed: u32, caption: &'static str, class: &str, sizes: &str, eager: bool) -> impl IntoView + use<> {
    let mask = (!dims(name).3).then(|| format!("clip-path:{}", poly(seed, 0.24, 0.07)));
    view! {
        <figure class=format!("rk-pic {class}")>
            <span class="rk-pic-move" aria-hidden="true">{img(name, sizes.to_owned(), eager, mask)}</span>
            <figcaption class="rk-cap">
                {field(seed + 900, 2.6, "")}
                <span>{caption}</span>
            </figcaption>
        </figure>
    }
}

/// `kitchenCaptions`.
fn caption(t: T, name: &str) -> &'static str {
    match name {
        "heda" => t.s("kitchen.max.capHeda", "Willem Claesz Heda, Still Life with Oysters, a Silver Tazza, and Glassware, 1635. The Met."),
        "lobster" => t.s("kitchen.max.capLobster", "Abraham van Beyeren, Still Life with Lobster and Fruit, probably early 1650s. The Met."),
        "kalf" => t.s("kitchen.max.capKalf", "Willem Kalf, Still Life with Fruit, Glassware, and a Wanli Bowl, 1659. The Met."),
        "asparagus" => t.s("kitchen.max.capAsparagus", "Adriaen Coorte, Still Life with Asparagus, 1697. Rijksmuseum."),
        "turkeypie" => t.s("kitchen.max.capTurkeypie", "Pieter Claesz, Still Life with a Turkey Pie, 1627. Rijksmuseum."),
        "bluebell" => t.s("kitchen.max.capBluebell", "A lithographed salmon can, printed on the tin instead of a paper label. American Can Company advertisement, 1918."),
        "yesbay" => t.s("kitchen.max.capYesbay", "Sea Lion brand red salmon, label of the Yes Bay Canning Co., Alaska."),
        "nordkyn" => t.s("kitchen.max.capNordkyn", "Nordkyn Sardines, canned smoked sardines of the Bergen Canning Co., trademark registered 20 August 1907."),
        "labeler" => t.s("kitchen.max.capLabeler", "A labelling machine that pastes the top labels on sardine and herring cans."),
        "locomotive" => t.s("kitchen.max.capLocomotive", "A trademark for canned corn, sauerkraut and tomatoes, Klindt-Geiger Canning Co., registered 27 July 1909."),
        "semaphore" => t.s("kitchen.max.capSemaphore", "A semaphore arm for a block signal, from a 1905 manual of railway engineering."),
        "munkedal" => t.s("kitchen.max.capMunkedal", "The track panel at Munkedal station on the Bohus Line, which runs from Göteborg to Strömstad and opened in stages from 1903 to 1907."),
        "modelboard" => t.s("kitchen.max.capModelboard", "The interlocking machine and its model board, South Station Tower No. 1, Boston. Every lever is a route, like every docket is a plate."),
        "radish" => t.s("kitchen.max.capRadish", "A radish plant, seed and flower, late 18th century. The Met."),
        "eggplant" => t.s("kitchen.max.capEggplant", "Botanical plate with a flowering eggplant, Chelsea porcelain, about 1755. The Met."),
        "tomato" => t.s("kitchen.max.capTomato", "Brandywine tomato, from Johnson and Stokes’s garden and farm manual, Philadelphia, 1890."),
        "chou" => t.s("kitchen.max.capChou", "Chou Milan de Norvège, a Norwegian savoy cabbage, Vilmorin-Andrieux, 1883."),
        "citron" => t.s("kitchen.max.capCitron", "Katsushika Hokusai, Buddha’s Hand Citron, mid-19th century. The Met."),
        "vendor" => t.s("kitchen.max.capVendor", "A street seller from The Cries of Madrid, Miguel Gamborino, 1809 to 1817."),
        _ => t.s("kitchen.max.capCuneiform", "A clay tablet recording rations of beer, bread, oil and onions for messengers, about 2028 BCE. The oldest docket here."),
    }
}

// ── grounds, cut-outs, decorations ───────────────────────────────────────

/// A ground piece: picture, box, shape, seed, and whether it is a large one.
type Ground = (&'static str, GroundBox, &'static str, u32, bool);

fn quad(names: [&'static str; 4], seed: u32) -> Vec<Ground> {
    ground_quad(seed)
        .into_iter()
        .zip(names)
        .zip(seed..)
        .map(|((at, name), seed)| (name, at, "torn", seed, true))
        .collect()
}

fn ground_clip(shape: &str, seed: u32, big: bool) -> String {
    match shape {
        "torn" => jitter(seed, if big { 1.4 } else { 3.5 }, 24),
        "blob" => poly(seed, 0.2, 0.05),
        "star" => starburst_css(Star { seed, rays: 15, inner: 0.74, jitter: 0.12, ..Default::default() }),
        _ => splat_css(Splat { seed, fingers: 6, ..Default::default() }),
    }
}

fn grounds(items: Vec<Ground>, eager: bool) -> impl IntoView {
    let pieces = items
        .into_iter()
        .enumerate()
        .map(|(i, (name, at, shape, seed, big))| {
            let (pw, px, grow, pr) = ground_stack_place(seed);
            let tilt = ground_tilt(seed + 400, if big { 1.8 } else { 2.5 }, if big { 3.4 } else { 6.0 });
            let style = format!(
                "--x:{}%;--y:{}%;--w:{}%;--h:{}%;--r:{tilt}deg;--cw:{};--pw:{pw}%;--px:{px}%;--pg:{grow};--pr:{pr}deg;--ct:{}",
                at[0],
                at[1],
                at[2],
                at[3],
                ground_clip(shape, seed, big),
                jitter(seed + 50, 2.4, 16),
            );
            let sizes = if big || i == 0 {
                (if eager { "100vw" } else { "(max-width: 800px) 100vw, 55vw" }).to_owned()
            } else {
                format!("(max-width: 800px) 100vw, {}vw", js_round(at[2] * 0.75).min(45.0))
            };
            view! {
                <span class=format!("rk-ground rk-ground-{shape}") style=style>
                    {img(name, sizes, eager && i < 2, None)}
                </span>
            }
        })
        .collect_view();
    view! { <div class="rk-grounds" aria-hidden="true">{pieces}</div> }
}

/// A foreground cut-out laid over a slip's edge or a seam.
fn cut(name: &str, class: &str) -> impl IntoView + use<> {
    view! {
        <span class=format!("rk-cut {class}") aria-hidden="true">
            {img(name, "(max-width: 800px) 30vw, 180px".to_owned(), false, None)}
        </span>
    }
}

fn deco_d(kind: &str, seed: u32) -> String {
    match kind {
        "star" => {
            starburst_path(Star { seed, cx: 50.0, cy: 50.0, r: 46.0, rays: 16, inner: 0.6, ..Default::default() })
        }
        "splat" => splat_path(Splat { seed, cx: 50.0, cy: 50.0, r: 24.0, fingers: 7, t: 0.0 }),
        "bolt" => bolt_path(Bolt { seed, x1: 10.0, y1: 14.0, x2: 90.0, y2: 86.0, w: 6.0, teeth: 5 }),
        "ribbon" => {
            ribbon_path(Ribbon { seed, x1: 2.0, y1: 50.0, x2: 98.0, y2: 50.0, w: 20.0, amp: Some(9.0), t: 0.0 })
        }
        "scribble" => scribble_path(Scribble { seed, x: 6.0, y: 20.0, w: 88.0, h: 60.0, loops: 8 }),
        _ => arrow_path(Arrow { seed, x1: 8.0, y1: 76.0, x2: 92.0, y2: 24.0, w: 5.0, ..Default::default() }),
    }
}

/// A loose shape of colour.
fn deco(kind: &str, seed: u32, class: &str) -> impl IntoView + use<> {
    view! {
        <svg class=format!("rk-deco rk-deco-{kind} {class}") viewBox="0 0 100 100" aria-hidden="true" focusable="false">
            <path d=deco_d(kind, seed)></path>
        </svg>
    }
}

/// The outlines the strips and the middle pictures are cut to.
fn mid_clip(shape: &str, seed: u32, rays: usize, inner: f64) -> String {
    match shape {
        "blob" => poly(seed, 0.22, 0.06),
        "star" => starburst_css(Star { seed, rays, inner, jitter: 0.1, ..Default::default() }),
        "torn" => jitter(seed, 6.0, 16),
        _ => splat_css(Splat { seed, fingers: 5, ..Default::default() }),
    }
}

/// A run of pictures between blocks of text, each in a different outline.
fn strip(items: &[&'static str], seed: u32, class: &str) -> impl IntoView + use<> {
    const SHAPES: [&str; 4] = ["blob", "star", "torn", "splat"];
    const KINDS: [&str; 5] = ["star", "bolt", "splat", "ribbon", "scribble"];
    let pictures = items
        .iter()
        .zip(0..)
        .map(|(&name, i)| {
            let n = seed + i;
            let clip = (!dims(name).3).then(|| format!("clip-path:{}", mid_clip(SHAPES[n as usize % 4], n, 13, 0.8)));
            view! {
                <span class=format!("rk-strip-pic rk-strip-{i}")>
                    {(i > 0).then(|| deco(KINDS[n as usize % 5], seed * 7 + i, "rk-strip-deco"))}
                    {img(name, "(max-width: 800px) 42vw, 16vw".to_owned(), false, clip)}
                </span>
            }
        })
        .collect_view();
    view! { <div class=format!("rk-strip {class}") aria-hidden="true">{pictures}</div> }
}

/// A torn strip of tape.
fn tape(seed: u32, class: &str) -> impl IntoView + use<> {
    let style = format!("clip-path:{}", tape_css(seed));
    view! { <span class=format!("rk-tape {class}") aria-hidden="true" style=style></span> }
}

/// A middle-layer picture placed beside the words.
fn mid(name: &str, shape: &str, seed: u32, class: &str, sizes: &str) -> impl IntoView + use<> {
    let clip = (!dims(name).3).then(|| mid_clip(shape, seed, 12, 0.82));
    let tilt = ground_tilt(seed + 77, 2.0, 7.0);
    let size = js_round((0.86 + rng(seed + 78).next() * 0.3) * 100.0) / 100.0;
    let style = format!("--wrap:{};--mr:{tilt}deg;--mk:{size}", clip.as_deref().unwrap_or("none"));
    view! {
        <span class=format!("rk-mid {class}") aria-hidden="true" style=style>
            {img(name, sizes.to_owned(), false, clip.map(|c| format!("clip-path:{c}")))}
        </span>
    }
}

const MID_SIZES: &str = "(max-width: 800px) 40vw, 18vw";

/// Words set along a wobbling line.
fn path_text(id: &'static str, seed: u32, text: &'static str) -> impl IntoView {
    let d = wobble(seed, 6.0, 46.0, 594.0, 46.0, 13.0, 22.0);
    view! {
        <svg class="rk-pathtext " viewBox="0 0 600 80" focusable="false">
            <path id=id d=d class="rk-pathtext-line"></path>
            <text class="rk-pathtext-words">
                <textPath href=format!("#{id}") startOffset="2%">{text}</textPath>
            </text>
        </svg>
    }
}

/// `sentences`: broken after a full stop, a mark of exclamation or a question, at the space.
fn sentences(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut ended = false;
    for c in s.chars() {
        if c.is_whitespace() && ended {
            if !out.last().is_some_and(String::is_empty) {
                out.push(String::new());
            }
            continue;
        }
        ended = matches!(c, '.' | '!' | '?' | '。' | '؟');
        if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// The rail's bar, at rest; the script bends it.
fn rail_bar(seed: u32) -> impl IntoView {
    let d = wobble(seed, 0.0, 20.0, 1000.0, 20.0, 5.0, 20.0);
    view! {
        <svg class="rk-bar" viewBox="0 0 1000 40" preserveAspectRatio="none" aria-hidden="true" focusable="false" data-seed=seed>
            <path d=d></path>
        </svg>
    }
}

/// A piece of produce tumbling along a rail.
fn tumble(name: &str, i: usize) -> impl IntoView + use<> {
    let (small, large, height, _) = dims(name);
    let height = js_round(f64::from(height * small) / f64::from(large));
    view! {
        <span class=format!("rk-tumble rk-tumble-{i}") aria-hidden="true">
            <img src=format!("{DIR}/{name}-{small}.webp") width=small height=height alt="" loading="lazy" decoding="async" />
        </span>
    }
}

// ── the live pass ────────────────────────────────────────────────────────

/// Weekday, day and month, as `Intl` writes them (month first in English).
fn day_name(date: Ymd) -> String {
    let code = Locale::current().code;
    let said = crate::data::intl::day_name(code, day_of_week(date) as u32, date.d as u32, date.m as u32);
    if code != "en" {
        return said;
    }
    let mut words = said.split(' ');
    match (words.next(), words.next(), words.next()) {
        (Some(weekday), Some(day), Some(month)) => format!("{weekday}, {month} {day}"),
        _ => said,
    }
}

/// The sentences of the pass, with their gaps: the script is handed the same ones.
struct PassWords {
    now: &'static str,
    gone: &'static str,
    due: &'static str,
    tonight1: &'static str,
    tonight2: &'static str,
    next: &'static str,
    cold: &'static str,
    closed: &'static str,
    pass: &'static str,
    board_due: &'static str,
    done: &'static str,
}

fn pass_words(t: T) -> PassWords {
    PassWords {
        now: t.s("kitchen.max.passNow", "On the pass now. Leaves at {{time}}."),
        gone: t.s("kitchen.max.passGone", "Left the pass at {{time}}, {{n}} min ago."),
        due: t.s("kitchen.max.passDue", "Leaves the pass in {{n}} min, at {{time}}."),
        tonight1: t.s("kitchen.max.passTonight1", "Tonight at {{time}}, first seating."),
        tonight2: t.s("kitchen.max.passTonight2", "Tonight at {{time}}, second seating."),
        next: t.s("kitchen.max.passNext", "Next on the pass {{day}} at {{time}}."),
        cold: t.s(
            "kitchen.max.boardCold",
            "Stockholm time {{time}}. The pass is cold. The next docket leaves at {{at}} tonight.",
        ),
        closed: t.s(
            "kitchen.max.boardClosed",
            "Stockholm time {{time}}. The pass is cold until {{day}}. The first docket leaves at {{at}}.",
        ),
        pass: t.s(
            "kitchen.max.boardPass",
            "Stockholm time {{time}}. A seating is at the table, and No. {{no}} is on the pass now.",
        ),
        board_due: t.s(
            "kitchen.max.boardDue",
            "Stockholm time {{time}}. A seating is at the table. No. {{no}} leaves the pass in {{n}} min.",
        ),
        done: t.s(
            "kitchen.max.boardDone",
            "Stockholm time {{time}}. Every docket of this seating has left the pass; the table is on its last course.",
        ),
    }
}

fn say(template: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(template.to_owned(), |out, (name, value)| out.replace(&format!("{{{{{name}}}}}"), value))
}

fn docket_line(d: Docket, w: &PassWords) -> String {
    match d {
        Docket::Pass { leaves } => say(w.now, &[("time", &clock_text(leaves))]),
        Docket::Gone { left, ago } => say(w.gone, &[("time", &clock_text(left)), ("n", &ago.to_string())]),
        Docket::Due { leaves, in_min } => say(w.due, &[("time", &clock_text(leaves)), ("n", &in_min.to_string())]),
        Docket::Later { leaves, day, today, seating } => {
            let time = clock_text(leaves);
            if today {
                say(if seating == 0 { w.tonight1 } else { w.tonight2 }, &[("time", &time)])
            } else {
                say(w.next, &[("day", &day_name(day)), ("time", &time)])
            }
        }
    }
}

fn board_line(b: &Board, w: &PassWords) -> String {
    let time = clock_text(b.now);
    let at = match b.dockets[0] {
        Docket::Later { leaves, .. } => clock_text(leaves),
        _ => String::new(),
    };
    if !b.live && b.today {
        return say(w.cold, &[("time", &time), ("at", &at)]);
    }
    if !b.live {
        return say(w.closed, &[("time", &time), ("at", &at), ("day", &day_name(b.day))]);
    }
    if let Some(i) = b.on_pass {
        return say(w.pass, &[("time", &time), ("no", &(i + 1).to_string())]);
    }
    let Some(n) = next_docket(b) else { return say(w.done, &[("time", &time)]) };
    let in_min = match b.dockets[n] {
        Docket::Due { in_min, .. } => in_min,
        _ => 0,
    };
    say(w.board_due, &[("time", &time), ("no", &(n + 1).to_string()), ("n", &in_min.to_string())])
}

// ── the menu's words this page says ──────────────────────────────────────

/// A course's name and pairing (`courseText`).
fn course_words(t: T, id: &str) -> (&'static str, &'static str) {
    match id {
        "birch-caviar" => (
            t.s("course.birch-caviar.name", "Birch Sap Caviar"),
            t.s("course.birch-caviar.pairing", "None. It would be in the way."),
        ),
        "rye-espuma" => (
            t.s("course.rye-espuma.name", "Rye Air, Cultured Butter Gel"),
            t.s("course.rye-espuma.pairing", "Pilsner, Bruket Bryggeri"),
        ),
        "oyster-reverse" => (
            t.s("course.oyster-reverse.name", "Oyster, Reverse-Spherified"),
            t.s("course.oyster-reverse.pairing", "Riesling, Mosel 2021"),
        ),
        "rutabaga-400" => (
            t.s("course.rutabaga-400.name", "Rutabaga Sphere, 400 Days"),
            t.s("course.rutabaga-400.pairing", "Savagnin, Jura 2018"),
        ),
        "cod-nitro" => (
            t.s("course.cod-nitro.name", "Cod Collar, Koji, Nitro"),
            t.s("course.cod-nitro.pairing", "Chablis 1er Cru, 2020"),
        ),
        "marrow-pearls" => (
            t.s("course.marrow-pearls.name", "Bone Marrow Pearls, Lingonberry"),
            t.s("course.marrow-pearls.pairing", "Blaufränkisch, Burgenland 2019"),
        ),
        "reindeer-smoke" => (
            t.s("course.reindeer-smoke.name", "Reindeer, Juniper Smoke Sphere"),
            t.s("course.reindeer-smoke.pairing", "Syrah, Northern Rhône 2018"),
        ),
        "cloudberry-frozen" => (
            t.s("course.cloudberry-frozen.name", "Cloudberry, Frozen Reverse"),
            t.s("course.cloudberry-frozen.pairing", "Sea buckthorn kombucha"),
        ),
        _ => (t.s("course.gravel.name", "Gravel"), t.s("course.gravel.pairing", "Coffee, Kaffeverket")),
    }
}

/// `techniqueText`.
fn technique_words(t: T, id: Technique) -> (&'static str, &'static str) {
    match id {
        Technique::Direct => (
            t.s("technique.direct.name", "Direct spherification"),
            t.s("technique.direct.body", "Sodium alginate goes into the food; the food is dropped into calcium chloride. The calcium crosslinks the alginate from the outside in, so the skin keeps thickening after it leaves the bath. Good for small pearls eaten at once; a large one would set solid."),
        ),
        Technique::Reverse => (
            t.s("technique.reverse.name", "Reverse spherification"),
            t.s("technique.reverse.body", "Calcium goes into the food, as lactate, which tastes of nothing; the food is lowered into an alginate bath. The skin forms only where the two meet and stops growing once rinsed, so a 38 mm sphere can sit on the pass for minutes and still be liquid inside."),
        ),
        Technique::FrozenReverse => (
            t.s("technique.frozen-reverse.name", "Frozen reverse spherification"),
            t.s("technique.frozen-reverse.body", "The calcium-loaded liquid is frozen in hemisphere moulds first, then dropped into warm alginate. The skin sets round a solid, perfectly round core, and the middle thaws back to liquid by the time it reaches the table."),
        ),
        Technique::FluidGel => (
            t.s("technique.fluid-gel.name", "Fluid gel"),
            t.s("technique.fluid-gel.body", "Low-acyl gellan is set while it is being sheared, so instead of one firm gel it becomes millions of tiny ones: a purée that holds a pearl suspended where you put it and still pours."),
        ),
        Technique::Espuma => (
            t.s("technique.espuma.name", "Air"),
            t.s("technique.espuma.body", "Soy lecithin at six grams a litre, sheared at the surface until the bubbles hold. An air is a sphere made of many spheres, and it lasts about ninety seconds on the plate, which is why it is the one course carried from the pass at a walk that is nearly a run."),
        ),
        Technique::Aerogel => (
            t.s("technique.aerogel.name", "Powder and aerogel"),
            t.s("technique.aerogel.body", "Tapioca maltodextrin absorbs fat until it is a dry powder that turns back to fat on the tongue. Folded cold round tempered spheres, it gives the last course the look of the aggregate in the floor."),
        ),
    }
}

// ── the head ─────────────────────────────────────────────────────────────

fn course_link(id: &str) -> String {
    format!("/rebar-rutabaga/menu/{id}")
}

fn head(t: T, board: &Board, w: &PassWords) -> impl IntoView {
    let words: Vec<&str> = t.s("kitchen.title", "Chemistry, timed to the minute.").split(' ').collect();
    let count = words.len();
    let title = words
        .into_iter()
        .enumerate()
        .map(|(i, word)| {
            let style = format!("--i:{i};--rot:{}deg;--dx:{}", ((i * 47) % 23) as i64 - 11, ((i * 37) % 13) as i64 - 6);
            view! {
                <span class=format!("rk-word rk-w-{}", i % 6) style=style>{word}</span>
                {(i + 1 < count).then_some(" ")}
            }
        })
        .collect_view();
    let crawl = || {
        let items = COURSES
            .iter()
            .zip(LEAVES_PASS_MIN)
            .map(|(c, at)| {
                view! {
                    <span class="rk-crawl-item">
                        <b>{t.with("kitchen.dktNo", "No. {{no}}", &[("no", &c.no)]).into_owned()}</b>
                        " "
                        {course_words(t, c.id).0}
                        " "
                        <i>{clock(at)}</i>
                        " "
                        <span class="rk-crawl-mark">"✂"</span>
                        " "
                    </span>
                }
            })
            .collect_view();
        view! { <span class="rk-crawl-run">{items}</span> }
    };
    let sway = "(max-width: 800px) 26vw, 11vw";
    view! {
        <header class="rk-head">
            {grounds(
                vec![
                    ("bg-market", [-16.0, 0.5, 84.0, 96.0], "torn", 101, true),
                    ("bg-cotan", [40.0, -3.0, 72.0, 64.0], "torn", 102, false),
                    ("bg-centralmarket", [30.0, 50.0, 80.0, 47.5], "torn", 104, false),
                    ("bg-fishfleet", [-10.0, 46.0, 52.0, 60.0], "star", 103, false),
                ],
                true,
            )}
            <div class="rk-collage rk-collage-head">
                {pic("heda", 11, caption(t, "heda"), "rk-p-heda rk-depth-2 rk-sway", "(max-width: 800px) 40vw, 22vw", true)}
                {pic("lobster", 12, caption(t, "lobster"), "rk-p-lobster rk-depth-3 rk-bob", "(max-width: 800px) 54vw, 26vw", true)}
                {pic("bluebell", 13, caption(t, "bluebell"), "rk-p-bluebell rk-depth-1 rk-roll", "(max-width: 800px) 30vw, 13vw", true)}
                {pic("asparagus", 14, caption(t, "asparagus"), "rk-p-asparagus rk-depth-4 rk-bob", "(max-width: 800px) 46vw, 22vw", false)}
                {pic("vendor", 15, caption(t, "vendor"), "rk-p-vendor rk-depth-2 rk-sway", sway, false)}
                {pic("cuneiform", 45, caption(t, "cuneiform"), "rk-p-cuneiform rk-depth-1 rk-bob", "(max-width: 800px) 30vw, 13vw", false)}
                {mid("walrus", "star", 16, "rk-m-walrus rk-depth-3", MID_SIZES)}
                {mid("surimono", "torn", 17, "rk-m-surimono rk-depth-2", MID_SIZES)}
                {deco("star", 18, "rk-d-head1")}
                {deco("bolt", 19, "rk-d-head2")}
                {deco("scribble", 20, "rk-d-head3")}
            </div>

            <div class="rk-title-block">
                <p class="rk-kicker rk-kick-head">
                    {field(21, 7.0, "")}
                    <span>{t.s("kitchen.kicker", "The kitchen")}</span>
                </p>
                <h1 class="rk-title">
                    {field(22, 3.0, "")}
                    <span class="rk-title-words" dir="auto">{title}</span>
                </h1>
                {cut("cut-kettle", "rk-c-kettle")}
                <p class="rp-lede rk-lede">
                    {field(23, 2.4, "")}
                    {tape(231, "rk-tape-a")}
                    <span>
                        {t.s("kitchen.lede", "Alginate, calcium, gellan, lecithin and liquid nitrogen, used on ingredients from people we can name. The technique is the same every night; the timing is what makes it dinner.")}
                    </span>
                </p>
                <div class="rk-board" role="status">
                    {field(24, 4.0, "")}
                    <svg class="rk-lamp" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
                        <path d=blob(25, 10.0, 10.0, 6.4, 0.3, 0.12)></path>
                    </svg>
                    <p class="rk-board-kicker">{t.s("kitchen.max.boardKicker", "The pass, live")}</p>
                    <p class="rk-board-line">{board_line(board, w)}</p>
                </div>
                {cut("cut-saucepan", "rk-c-saucepan")}
                <p class="rk-market">
                    <span class="rk-field rk-tag" style=format!("clip-path:{}", tag_css(26)) aria-hidden="true"></span>
                    <span>
                        {t.s("kitchen.max.market", "Göteborg’s fish market hall, Feskekôrka, opened on 1 November 1874. Our cod still comes through the city’s fish auction.")}
                    </span>
                </p>
            </div>
            <div class="rk-crawl" aria-hidden="true">
                {field(27, 9.0, "")}
                <div class="rk-crawl-track">{crawl()}{crawl()}</div>
            </div>
        </header>
    }
}

// ── the service: the clock, the ruler, three rails of dockets ────────────

const DOCKET_FIELDS: [&str; 9] =
    ["cream", "pink", "lemon", "mint", "tomato", "sky", "chartreuse", "tangerine", "shrimp"];
const STRIPS: [[&str; 4]; 3] = [
    ["anchor", "cut-oysterplate", "chieftain", "earthrise"],
    ["saturn", "national", "cut-nautilus", "shell"],
    ["trumpet", "cut-tableclock", "bass", "basket"],
];
const DOCKET_PICS: [&str; 9] =
    ["shell", "mice", "turnip", "bass", "watch", "bigradish", "surimono", "saturn", "national"];
const DOCKET_CUTS: [Option<&str>; 9] = [
    Some("cut-salt"),
    None,
    Some("cut-spoon"),
    None,
    Some("cut-oysterplate2"),
    None,
    Some("cut-scale"),
    None,
    Some("cut-kettle"),
];
const TUMBLERS: [[&str; 2]; 3] = [["citron", "chou"], ["radish", "asparagus"], ["chou", "citron"]];

fn clip_shape(seed: u32) -> String {
    blob_path(Blob {
        seed,
        cx: 30.0,
        cy: 13.0,
        r: 11.0,
        aspect: 2.4,
        roughness: 0.24,
        spikes: 0.12,
        ..Default::default()
    })
}

/// The clip that holds a slip to its rail.
fn clip(seed: u32) -> impl IntoView {
    view! {
        <span class="rk-clip" aria-hidden="true">
            <svg viewBox="0 0 60 26" focusable="false">
                <path d=clip_shape(seed)></path>
            </svg>
        </span>
    }
}

fn docket(t: T, w: &PassWords, d: Docket, i: usize, k: usize) -> impl IntoView + use<> {
    let c = &COURSES[i];
    let (name, pairing) = course_words(t, c.id);
    let n = i as u32;
    let style = format!("--i:{k};--flap:{}s;--tilt:{}deg", 3.1 + ((i * 7) % 5) as f64 * 0.37, ((i * 7) % 5) as i64 - 2);
    let bath = if c.bath_sec > 0 {
        view! { <bdi>{format!("{} s", c.bath_sec)}</bdi> }.into_any()
    } else {
        t.s("kitchen.dktNoBath", "none").into_any()
    };
    view! {
        <li class="rk-slot" style=style>
            {clip(500 + n)}
            <article class=format!("rk-dkt rk-dkt-course rk-on-{}", DOCKET_FIELDS[i]) data-docket=c.id data-on="false">
                {field(600 + n, 3.2, "rk-paper")}
                <header class="rk-dkt-head">
                    <span class="rk-dkt-no">{t.with("kitchen.dktNo", "No. {{no}}", &[("no", &c.no)]).into_owned()}</span>
                    <span class="rk-dkt-time">
                        <span class="rk-dkt-small rk-vert">{t.s("kitchen.dktLeaves", "Leaves the pass")}</span>
                        <b>
                            <bdi>{clock(LEAVES_PASS_MIN[i])}</bdi>
                        </b>
                    </span>
                </header>
                <h3 class="rk-dkt-name">
                    <a href=course_link(c.id) data-lights=i>{name}</a>
                </h3>
                <p class="rk-dkt-spec rk-stamp">{technique_words(t, c.technique).0}</p>
                <dl class="rk-dkt-rows">
                    <div>
                        <dt>{t.s("kitchen.dktSize", "Size")}</dt>
                        <dd>
                            <bdi>{format!("{} mm", c.diameter_mm)}</bdi>
                        </dd>
                    </div>
                    <div>
                        <dt>{t.s("kitchen.dktTemp", "Served at")}</dt>
                        <dd>
                            <bdi>{format!("{} °C", c.temp_c)}</bdi>
                        </dd>
                    </div>
                    <div>
                        <dt>{t.s("kitchen.dktBath", "In the bath")}</dt>
                        <dd>{bath}</dd>
                    </div>
                </dl>
                {mid(
                    DOCKET_PICS[i],
                    ["blob", "star", "splat", "torn"][i % 4],
                    640 + n,
                    &format!("rk-dkt-pic rk-dkt-pic-{}", i % 2),
                    "(max-width: 800px) 26vw, 96px",
                )}
                <p class="rk-dkt-pair">{pairing}</p>
                <p class="rk-pass" data-pass=d.kind()>{docket_line(d, w)}</p>
            </article>
            {DOCKET_CUTS[i].map(|name| cut(name, &format!("rk-c-dkt rk-c-dkt-{}", i % 3)))}
        </li>
    }
}

fn service(t: T, board: &Board, w: &PassWords) -> impl IntoView {
    let lede = sentences(t.s("kitchen.serviceLede", "Each sphere holds for about four minutes, so the kitchen does not plate a course until the table before it is cleared. This is when each one leaves the pass, counted from the moment you sit down."))
        .into_iter()
        .enumerate()
        .map(|(k, line)| view! { <p class=format!("rk-lede-s rk-frag rk-frag-{}", k % 3)>{line}</p> })
        .collect_view();
    let ticks = COURSES
        .iter()
        .zip(LEAVES_PASS_MIN)
        .zip(0u32..)
        .map(|((c, at), i)| {
            let style = format!("inset-inline-start:{}%", at as f64 / SEATING_MIN as f64 * 100.0);
            view! {
                <span class="rk-tick" data-on="false" style=style>
                    <svg viewBox="0 0 10 60" preserveAspectRatio="none" focusable="false">
                        <path d=wobble(320 + i, 5.0, 0.0, 5.0, 60.0, 1.6, 4.0)></path>
                    </svg>
                    <i>{c.no}</i>
                </span>
            }
        })
        .collect_view();
    let rails = [0usize, 3, 6]
        .into_iter()
        .enumerate()
        .map(|(r, from)| {
            let label = t
                .with("kitchen.railLabel2", "Courses {{from}} to {{to}}", &[("from", &(from + 1)), ("to", &(from + 3))])
                .into_owned();
            let dockets = (0..3).map(|k| docket(t, w, board.dockets[from + k], from + k, k)).collect_view();
            view! {
                <div class="rk-rail-wrap">
                    <div class="rk-rail" data-rail="">
                        {rail_bar(400 + r as u32)}
                        {tumble(TUMBLERS[r][0], r * 2)}
                        {tumble(TUMBLERS[r][1], r * 2 + 1)}
                        <div class="rk-rail-scroll" role="group" aria-label=label>
                            <div class="rk-rail-track">
                                <ol class="rk-dockets">{dockets}</ol>
                            </div>
                        </div>
                    </div>
                    {strip(&STRIPS[r], 60 + r as u32 * 3, &format!("rk-strip-{r}"))}
                </div>
            }
        })
        .collect_view();
    let mut items = quad(["bg-balaklava", "bg-gotacanal", "bg-kitchenscene", "bg-fishsl"], 201);
    items.extend([
        ("bg-tokyotrain", [58.0, -2.0, 46.0, 34.0], "splat", 202, false),
        ("bg-customhouse", [-8.0, 30.0, 50.0, 40.0], "blob", 203, false),
        ("bg-hucksters", [46.0, 62.0, 60.0, 40.0], "star", 204, false),
        ("bg-sampler", [-6.0, 74.0, 44.0, 30.0], "splat", 205, false),
        ("bg-eggs", [60.0, 30.0, 44.0, 30.0], "blob", 206, false),
    ]);
    view! {
        <section class="rk-service" aria-labelledby="rp-service">
            {grounds(items, false)}
            <div class="rk-collage rk-collage-service">
                {pic("semaphore", 31, caption(t, "semaphore"), "rk-p-semaphore rk-depth-3 rk-signal", "(max-width: 800px) 34vw, 16vw", false)}
                {pic("modelboard", 32, caption(t, "modelboard"), "rk-p-modelboard rk-depth-1", "(max-width: 800px) 60vw, 26vw", false)}
                {pic("munkedal", 33, caption(t, "munkedal"), "rk-p-munkedal rk-depth-2 rk-sway", "(max-width: 800px) 80vw, 34vw", false)}
                {mid("mayer", "blob", 36, "rk-m-mayer rk-depth-1", MID_SIZES)}
                {mid("watch", "splat", 37, "rk-m-watch rk-depth-3", MID_SIZES)}
                {deco("ribbon", 38, "rk-d-svc1")}
                {deco("splat", 39, "rk-d-svc2")}
            </div>
            <div class="rk-service-head">
                <div class="rk-service-words">
                    {field(34, 2.0, "")}
                    <p class="rk-kicker rk-kick-path">
                        {path_text("rk-path-seating", 341, t.s("kitchen.serviceKicker", "One seating"))}
                    </p>
                    <h2 id="rp-service" class="rk-h2">
                        {t.s("kitchen.serviceTitle", "Nine courses in two hours and fifty minutes.")}
                    </h2>
                    <div class="rk-frags">{lede}</div>
                    {cut("cut-wallclock", "rk-c-wallclock")}
                </div>
                <p class="rk-led" aria-hidden="true">
                    {field(35, 5.0, "")}
                    {tape(351, "rk-tape-b")}
                    <span class="rk-led-digits">
                        <bdi>{clock(SEATING_MIN)}</bdi>
                    </span>
                    <span class="rk-led-label">{t.s("kitchen.ledSeating", "At the table")}</span>
                </p>
            </div>

            <div class="rk-ruler" aria-hidden="true">
                <svg class="rk-ruler-line" viewBox="0 0 1000 100" preserveAspectRatio="none" focusable="false">
                    <path d=wobble(301, 0.0, 50.0, 1000.0, 50.0, 6.0, 12.0)></path>
                </svg>
                <span class="rk-fuse"></span>
                <span class="rk-ruler-end" style="inset-inline-start:0">"0:00"</span>
                <span class="rk-ruler-end" style="inset-inline-end:0">{clock(SEATING_MIN)}</span>
                {ticks}
            </div>
            {rails}
        </section>
    }
}

// ── the prep sheet and the stations ──────────────────────────────────────

const PREP_PICS: [&str; 6] = ["mice", "turnip", "bigradish", "wineglass", "cut-spoon", "surimono"];
const PREP_CUTS: [&str; 6] =
    ["cut-salt", "cut-kettle", "cut-scale", "cut-nautilus", "cut-oysterplate2", "cut-wallclock"];

fn prep_sheet(t: T) -> impl IntoView {
    let techniques = [
        Technique::Direct,
        Technique::Reverse,
        Technique::FrozenReverse,
        Technique::FluidGel,
        Technique::Espuma,
        Technique::Aerogel,
    ];
    let items = techniques
        .into_iter()
        .enumerate()
        .map(|(n, id)| {
            let (name, body) = technique_words(t, id);
            let seed = n as u32;
            let no = format!("{:02}", n + 1);
            let used = COURSES
                .iter()
                .filter(|c| c.technique == id)
                .enumerate()
                .map(|(k, c)| {
                    view! {
                        <span>
                            {(k > 0).then_some(", ")}
                            <a href=course_link(c.id)>{course_words(t, c.id).0}</a>
                        </span>
                    }
                })
                .collect_view();
            let lines = sentences(body)
                .into_iter()
                .enumerate()
                .map(|(k, line)| {
                    let class = if k % 2 == 1 { "rk-prep-line rk-prep-alt" } else { "rk-prep-line" };
                    view! { <p class=class>{line}</p> }
                })
                .collect_view();
            view! {
                <div class=format!("rk-prep-item rk-prep-{}", n % 3)>
                    <span class="rk-card-bg" aria-hidden="true"></span>
                    <span class="rk-numeral" aria-hidden="true">{no.clone()}</span>
                    <h3>
                        <span aria-hidden="true">{no}</span>
                        " "
                        {name}
                    </h3>
                    {mid(
                        PREP_PICS[n],
                        ["star", "blob", "splat", "torn", "blob", "star"][n],
                        760 + seed,
                        &format!("rk-prep-pic rk-prep-pic-{}", n % 2),
                        "(max-width: 800px) 42vw, 150px",
                    )}
                    {lines}
                    {mid(
                        PREP_CUTS[n],
                        "blob",
                        780 + seed,
                        &format!("rk-prep-cut rk-prep-cut-{}", n % 2),
                        "(max-width: 800px) 26vw, 90px",
                    )}
                    <p class="rk-prep-used">{t.s("kitchen.techUsed", "On tonight’s menu:")}" "{used}</p>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="rk-slot rk-slot-prep" style="--i:0;--flap:4.6s;--tilt:-1.2deg">
            {clip(701)}
            {tape(703, "rk-tape-c")}
            <article class="rk-dkt rk-dkt-prep rk-on-lemon" aria-labelledby="rp-tech">
                {field(702, 1.6, "rk-paper")}
                <header class="rk-dkt-head">
                    <span class="rk-dkt-no">{t.s("kitchen.techKicker", "Hydrocolloids")}</span>
                    <span class="rk-dkt-small">{t.s("kitchen.prepStamp", "Prep sheet")}</span>
                </header>
                <h2 id="rp-tech" class="rk-dkt-title">{t.s("kitchen.techTitle", "Six ways to give a liquid a skin.")}</h2>
                {strip(&["basket", "cut-saucepan", "turnip"], 77, "rk-strip-in")}
                <div class="rk-prep">{items}</div>
            </article>
            {cut("cut-salt", "rk-c-prep")}
        </div>
    }
}

const STATION_PICS: [&str; 6] = ["cut-tableclock", "watch", "cut-saucepan", "cut-oysterplate", "basket", "cut-scale"];

/// `stationTools`: id, name and note, in the stations' order.
fn station_tools(t: T) -> [(&'static str, &'static str, &'static str); 6] {
    [
        (
            "bell",
            t.s("kitchen.max.toolBell", "Call bell"),
            t.s("kitchen.max.toolBellNote", "Rung once as each docket leaves, nine times a seating, eighteen a night."),
        ),
        (
            "knife",
            t.s("kitchen.max.toolKnife", "Cook’s knife"),
            t.s("kitchen.max.toolKnifeNote", "Each sous chef keeps two. On Fridays they swap stations, never knives."),
        ),
        (
            "spoon",
            t.s("kitchen.max.toolSpoon", "Slotted spoon"),
            t.s("kitchen.max.toolSpoonNote", "The only thing that lifts a sphere out of the bath. A ladle would carry the calcium with it and the skin would keep setting."),
        ),
        (
            "oyster",
            t.s("kitchen.max.toolOyster", "Oyster knife"),
            t.s("kitchen.max.toolOysterNote", "Short and stiff. Twenty-two oysters a seating, one for each chair."),
        ),
        (
            "whisk",
            t.s("kitchen.max.toolWhisk", "Balloon whisk"),
            t.s("kitchen.max.toolWhiskNote", "For the alginate, which lumps if it goes into the cloudberry all at once. The butter is churned by machine."),
        ),
        (
            "spike",
            t.s("kitchen.max.toolSpike", "Docket spike"),
            t.s("kitchen.max.toolSpikeNote", "Every docket ends here once its plate has gone. Eighteen a night, counted at close."),
        ),
    ]
}

fn stations(t: T) -> impl IntoView {
    let rows = [
        (
            t.s("kitchen.roleHead", "Head chef"),
            "1",
            t.s("kitchen.roleHeadDuty", "Calls every course from the pass; tastes every bath at 16:00."),
        ),
        (
            t.s("kitchen.roleSous", "Sous chefs"),
            "2",
            t.s("kitchen.roleSousDuty", "One on the hot line, one on the cold; they swap on Fridays."),
        ),
        (
            t.s("kitchen.roleBath", "Bath cooks"),
            "2",
            t.s("kitchen.roleBathDuty", "Drop, time, rinse and plate every sphere; nobody else touches the bath."),
        ),
        (
            t.s("kitchen.roleGarde", "Garde-manger"),
            "1",
            t.s("kitchen.roleGardeDuty", "Oysters, cures, the 400-day salt, and the koji room."),
        ),
        (
            t.s("kitchen.rolePastry", "Pastry"),
            "1",
            t.s("kitchen.rolePastryDuty", "The cloudberry, the gravel, and Tuesday’s butter."),
        ),
        (
            t.s("kitchen.rolePass", "Pass and plates"),
            "2",
            t.s("kitchen.rolePassDuty", "Warm the steel, wipe the rims, carry. Two hundred plates a seating."),
        ),
    ];
    let tool_col = t.s("kitchen.max.colTool", "The tool");
    let count_col = t.s("kitchen.colCount", "Cooks");
    let duty_col = t.s("kitchen.colDuty", "What they own");
    let body = rows
        .into_iter()
        .zip(station_tools(t))
        .enumerate()
        .map(|(k, ((role, n, duty), (tool, name, note)))| {
            let seed = k as u32;
            view! {
                <tr role="row">
                    <th scope="row">{role}</th>
                    <td class="rk-r" data-label=count_col>{n}</td>
                    <td class="rk-duty" data-label=duty_col>
                        {mid(STATION_PICS[k], ["splat", "blob", "star", "torn", "splat", "blob"][k], 820 + seed, "rk-row-pic", "96px")}
                        {duty}
                    </td>
                    <td class="rk-tool" data-tool=tool data-label=tool_col>
                        {tool_drawing(tool, 800 + seed * 17)}
                        <span class="rk-tool-words rk-card">
                            <span class="rk-card-bg" aria-hidden="true"></span>
                            <b>{name}</b>
                            " "
                            {note}
                        </span>
                    </td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="rk-slot rk-slot-stations" style="--i:1;--flap:5.3s;--tilt:1.1deg">
            {clip(711)}
            {tape(713, "rk-tape-d")}
            <article class="rk-dkt rk-dkt-stations rk-on-mint" aria-labelledby="rp-brigade">
                {field(712, 1.4, "rk-paper")}
                <header class="rk-dkt-head">
                    <span class="rk-dkt-no">{t.s("kitchen.brigadeKicker", "The brigade")}</span>
                    <span class="rk-dkt-small">{t.s("kitchen.stationsStamp", "Stations")}</span>
                </header>
                <h2 id="rp-brigade" class="rk-dkt-title">{t.s("kitchen.brigadeTitle", "Nine cooks for twenty-two guests.")}</h2>
                <p class="rk-dkt-lede">
                    {t.s("kitchen.brigadeLede", "Most of the work happens before the doors open. The bath is made at 15:00, tasted at 16:00 and discarded after the second seating.")}
                </p>
                {strip(&["kalf", "cut-wallclock", "mice"], 71, "rk-strip-in")}
                <table class="rk-dtable rk-dtable-stn" role="table">
                    <caption>{t.s("kitchen.brigadeCaption", "Who cooks, and what they own")}</caption>
                    <thead>
                        <tr>
                            <th scope="col">{t.s("kitchen.colRole", "Station")}</th>
                            <th scope="col" class="rk-r">{count_col}</th>
                            <th scope="col">{duty_col}</th>
                            <th scope="col">{tool_col}</th>
                        </tr>
                    </thead>
                    <tbody>{body}</tbody>
                </table>
            </article>
        </div>
    }
}

// ── suppliers and the map slip ───────────────────────────────────────────

/// What a supplier sends, from where, and the house story.
fn producer_words(t: T, id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "birch" => (
            t.s("kitchen.pBirch", "Birch sap"),
            t.s("kitchen.pBirchFrom", "A stand of 140 trees, north of Alingsås"),
            t.s("kitchen.max.storyBirch", "The owner of the stand is paid in syrup, one litre for every eleven days of tapping, delivered in May."),
        ),
        "oyster" => (
            t.s("kitchen.pOyster", "Flat oysters"),
            t.s("kitchen.pOysterFrom", "Hand-lifted, Bohuslän coast"),
            t.s("kitchen.max.storyOyster", "Lifted by a diver who will not go down once the water is warmer than twelve degrees, so the oyster leaves the menu with him."),
        ),
        "swede" => (
            t.s("kitchen.pSwede", "Rutabaga"),
            t.s("kitchen.pSwedeFrom", "One field outside Varberg"),
            t.s("kitchen.max.storySwede", "One field, one variety. The farmer posts a photograph of the field on the first of every month; they hang on the door of the walk-in."),
        ),
        "cod" => (
            t.s("kitchen.pCod", "Cod"),
            t.s("kitchen.pCodFrom", "Line-caught Skagerrak, via the Göteborg auction"),
            t.s("kitchen.max.storyCod", "The collar is the part the fishmonger keeps for himself. He sold us his only after the kitchen cooked him one."),
        ),
        "marrow" => (
            t.s("kitchen.pMarrow", "Marrow bones"),
            t.s("kitchen.pMarrowFrom", "A butcher in Halland"),
            t.s("kitchen.max.storyMarrow", "The butcher saws every bone to nine centimetres so it fits the roasting tray, and has never asked why."),
        ),
        "lingon" => (
            t.s("kitchen.pLingon", "Lingonberries"),
            t.s("kitchen.pLingonFrom", "Picked in Dalsland, September"),
            t.s("kitchen.max.storyLingon", "The same three pickers every September since 2021, paid by the kilo and in one dinner each."),
        ),
        "reindeer" => (
            t.s("kitchen.pReindeer", "Reindeer"),
            t.s("kitchen.pReindeerFrom", "A Sámi herding family near Sarek"),
            t.s("kitchen.max.storyReindeer", "The family eats here once a year and asks for the smoke sphere to be broken by the youngest at the table."),
        ),
        "cloud" => (
            t.s("kitchen.pCloud", "Cloudberries"),
            t.s("kitchen.pCloudFrom", "One family in Norrbotten (location withheld)"),
            t.s("kitchen.max.storyCloud", "The berries arrive frozen, in a cool box marked only with a drawing of a cloud. We have never seen the bog."),
        ),
        "rye" => (
            t.s("kitchen.pRye", "Rye"),
            t.s("kitchen.pRyeFrom", "Stone-milled in Västergötland"),
            t.s("kitchen.max.storyRye", "The miller sends a sack of the first grind of every harvest, and a note of what the stones sounded like."),
        ),
        "beer" => (
            t.s("kitchen.pBeer", "Pilsner and malt"),
            t.s("kitchen.pBeerFrom", "Bruket Bryggeri"),
            t.s("kitchen.max.storyBeer", "The pilsner for course two and the black malt in the gravel both come from here. The brewers taste the gravel with every new batch."),
        ),
        _ => (
            t.s("kitchen.pCoffee", "Coffee"),
            t.s("kitchen.pCoffeeFrom", "Kaffeverket, roasted Mondays"),
            t.s("kitchen.max.storyCoffee", "Roasted Mondays. The roaster delivers by bicycle: four kilometres, eleven minutes, one hill."),
        ),
    }
}

const NEAR_KM: u32 = 200;
const LABEL_R: f64 = 70.0;

fn map_slip(t: T) -> impl IntoView {
    let near: Vec<_> = PRODUCERS.iter().filter(|p| p.km < NEAR_KM).copied().collect();
    let fan = fan_angles(&near, 29.0);
    let outline = |seed, r, roughness, spikes, points| {
        blob_path(Blob { seed, r, roughness, spikes, points, ..Default::default() })
    };
    let edge = outline(901, MAP_UNITS * 1.12, 0.06, 0.03, 240);
    let frame = outline(902, MAP_UNITS * 1.16, 0.075, 0.04, 240);
    let cross = wobble_line(Wobble { seed: 920, x1: -7.0, x2: 7.0, amp: Some(1.0), ..Default::default() })
        + &wobble_line(Wobble { seed: 921, y1: -7.0, y2: 7.0, amp: Some(1.0), ..Default::default() });
    let rings = [100.0, 500.0, 1000.0]
        .into_iter()
        .zip(910..)
        .map(|(km, seed)| {
            let r = km / MAP_KM * MAP_UNITS;
            let label = t.with("kitchen.km", "{{km}} km", &[("km", &crate::shell::one_decimal(km))]).into_owned();
            view! {
                <g>
                    <path d=outline(seed, r, 0.04, 0.025, 160) class="rk-map-ring"></path>
                    <text x="0" y=-r - 3.0 class="rk-map-ringlabel" text-anchor="middle">{label}</text>
                </g>
            }
        })
        .collect_view();
    let dots = PRODUCERS
        .iter()
        .zip(0u32..)
        .map(|(p, idx)| {
            let (px, py) = producer_point(p, MAP_KM, MAP_UNITS);
            let far = p.km >= NEAR_KM;
            let fanned = fan.iter().find(|(id, _)| *id == p.id).map_or(0.0, |(_, a)| *a);
            let a = if far { p.bearing } else { fanned } * std::f64::consts::PI / 180.0;
            let r2 = |v: f64| js_round(v * 100.0) / 100.0;
            let lx = r2(if far { px + a.sin() * 20.0 } else { a.sin() * LABEL_R });
            let ly = r2(if far { py - a.cos() * 20.0 } else { -a.cos() * LABEL_R });
            view! {
                <g class="rk-map-p" data-hot="false">
                    <path d=wobble(930 + idx, px, py, lx, ly, 1.4, 3.0) class="rk-map-lead"></path>
                    <path d=blob(950 + idx, px, py, 3.2, 0.34, 0.22) class="rk-map-dot"></path>
                    <path d=blob(970 + idx, lx, ly, 10.0, 0.26, 0.1) class="rk-map-tag"></path>
                    <text x=lx y=ly + 4.6 text-anchor="middle" class="rk-map-no">{idx + 1}</text>
                </g>
            }
        })
        .collect_view();
    let legend = sentences(t.s("kitchen.mapLegend", "Radius is distance, drawn linear: rings at 100, 500 and 1,000 km. Each dot sits at its distance in the table (by road) on the bearing to the named place. Cod (2 km) and coffee (4 km) sit under the cross at the centre. The cloudberry family’s location is withheld: its dot is at the middle of Norrbotten."))
        .into_iter()
        .zip(0u32..)
        .map(|(line, k)| {
            view! {
                <p class=format!("rk-note rk-note-{}", k % 4)>
                    <svg class="rk-note-arrow" viewBox="0 0 100 100" aria-hidden="true" focusable="false">
                        <path d=arrow_path(Arrow { seed: 740 + k, x1: 10.0, y1: 88.0, x2: 86.0, y2: 14.0, w: 6.0, ..Default::default() })></path>
                    </svg>
                    <span class="rk-note-words">{line}</span>
                </p>
            }
        })
        .collect_view();
    let half = MAP_UNITS * 1.3;
    view! {
        <div class="rk-slot rk-slot-map" style="--i:0;--flap:6.1s;--tilt:-0.8deg">
            {clip(721)}
            {cut("cut-nautilus", "rk-c-map")}
            <figure class="rk-dkt rk-dkt-map rk-on-sky">
                {field(722, 2.0, "rk-paper")}
                <header class="rk-dkt-head">
                    <span class="rk-dkt-no">{t.s("kitchen.mapStamp", "Map slip")}</span>
                    <span class="rk-dkt-small">{t.s("kitchen.mapCentre", "Centred on Verkstadsgatan")}</span>
                </header>
                <svg
                    class="rk-map"
                    viewBox=format!("{} {} {} {}", -half, -half, MAP_UNITS * 2.6, MAP_UNITS * 2.6)
                    role="img"
                    aria-label=t.s("kitchen.mapLabel", "Map of Sweden centred on the kitchen in Göteborg, with the eleven producers plotted at their distance from it. The table lists them.")
                >
                    <defs>
                        <clipPath id="rk-map-clip">
                            <path d=edge.clone()></path>
                        </clipPath>
                    </defs>
                    <path d=frame class="rk-map-frame"></path>
                    <g clip-path="url(#rk-map-clip)">
                        <image
                            href=format!("{DIR}/bg-hucksters-720.webp")
                            x=-MAP_UNITS * 1.2
                            y=-MAP_UNITS * 1.2
                            width=MAP_UNITS * 2.4
                            height=MAP_UNITS * 2.4
                            preserveAspectRatio="xMidYMid slice"
                            class="rk-map-picture"
                        ></image>
                        <path d=edge.clone() class="rk-map-sea"></path>
                        {NEIGHBOUR_PATHS.map(|d| view! { <path d=d class="rk-map-land2"></path> }).collect_view()}
                        <path d=SWEDEN_PATH class="rk-map-land"></path>
                    </g>
                    <path d=edge class="rk-map-edge"></path>
                    {rings}
                    <path d=cross class="rk-map-cross"></path>
                    {dots}
                </svg>
                <figcaption class="rk-dkt-legend">{legend}</figcaption>
            </figure>
        </div>
    }
}

const SUPPLIER_PICS: [&str; 11] = [
    "bigradish",
    "cut-oysterplate2",
    "turnip",
    "bass",
    "cut-spoon",
    "mice",
    "walrus",
    "cut-salt",
    "shell",
    "basket",
    "cut-kettle",
];

fn suppliers(t: T) -> impl IntoView {
    let crow_col = t.s("kitchen.max.colCrow", "As the crow flies");
    let story_label = t.s("kitchen.max.storyLabel", "House story");
    let since_col = t.s("kitchen.colSince", "Since");
    let km = |n: &dyn std::fmt::Display| t.with("kitchen.km", "{{km}} km", &[("km", n)]).into_owned();
    let rows = PRODUCERS
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (what, from, story) = producer_words(t, p.id);
            let seed = i as u32;
            view! {
                <tr role="row" style=format!("--row:{i}") data-hot="false">
                    <td class="rk-r rk-no">{i + 1}</td>
                    <th scope="row">{what}</th>
                    <td class="rk-from">
                        {mid(
                            SUPPLIER_PICS[i % SUPPLIER_PICS.len()],
                            ["blob", "star", "splat", "torn"][i % 4],
                            1500 + seed,
                            &format!("rk-row-pic rk-row-pic-{}", i % 2),
                            "96px",
                        )}
                        {from}
                        <p class="rk-story" data-story=p.id>
                            <span class="rk-balloon" style=format!("clip-path:{}", balloon_css(1300 + seed, i % 2 == 1)) aria-hidden="true"></span>
                            <b>{story_label}</b>
                            " "
                            {story}
                        </p>
                    </td>
                    <td class="rk-r rk-km">{km(&p.km)}</td>
                    <td class="rk-r rk-crow" data-label=crow_col>
                        <span class="rk-tagged">
                            <span class="rk-tag-shape" style=format!("clip-path:{}", tag_css(1400 + seed)) aria-hidden="true"></span>
                            <span class="rk-tag-words">{km(&crow_km(p.id))}</span>
                        </span>
                    </td>
                    <td class="rk-r rk-since" data-label=since_col>{p.since}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="rk-slot rk-slot-suppliers" style="--i:1;--flap:5.7s;--tilt:0.7deg">
            {clip(731)}
            {tape(733, "rk-tape-c")}
            <article class="rk-dkt rk-dkt-suppliers rk-on-shrimp" aria-labelledby="rp-producers">
                {field(732, 1.2, "rk-paper")}
                <header class="rk-dkt-head">
                    <span class="rk-dkt-no">{t.s("kitchen.producersKicker", "Producers")}</span>
                    <span class="rk-dkt-small">{t.s("kitchen.suppliersStamp", "Suppliers")}</span>
                </header>
                <h2 id="rp-producers" class="rk-dkt-title">{t.s("kitchen.producersTitle", "Eleven suppliers, and how far each one travels.")}</h2>
                <p class="rk-dkt-lede">
                    {t.s("kitchen.max.crowLede", "The crow-flies figure is the great-circle distance from the kitchen to the place each supplier is named for. The house stories are the kitchen’s own.")}
                </p>
                {strip(&["yesbay", "cut-oysterplate", "earthrise"], 74, "rk-strip-in")}
                <table class="rk-dtable rk-dtable-sup" role="table">
                    <caption>
                        {t.s("kitchen.producersCaption", "Distances are by road from Verkstadsgatan, rounded to five kilometres where they are more than ten.")}
                    </caption>
                    <thead>
                        <tr>
                            <th scope="col" class="rk-r">{t.s("kitchen.colNo", "No.")}</th>
                            <th scope="col">{t.s("kitchen.colProduct", "What")}</th>
                            <th scope="col">{t.s("kitchen.colFrom", "From")}</th>
                            <th scope="col" class="rk-r">{t.s("kitchen.colKm", "Distance")}</th>
                            <th scope="col" class="rk-r">{crow_col}</th>
                            <th scope="col" class="rk-r">{since_col}</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </article>
        </div>
    }
}

// ── the page ─────────────────────────────────────────────────────────────

fn page() -> impl IntoView {
    let t = use_t(NS);
    let words = pass_words(t);
    let board = pass_board(crate::shell::now_ms());
    let mut sheets = quad(["bg-kitchenscene", "bg-hucksters", "bg-balaklava", "bg-sampler"], 1001);
    sheets.extend([
        ("bg-breakfast", [50.0, 8.0, 56.0, 34.0], "star", 1002, false),
        ("bg-kitchensl", [-8.0, 40.0, 54.0, 30.0], "splat", 1003, false),
        ("bg-jupiter", [40.0, 70.0, 66.0, 32.0], "blob", 1004, false),
        ("bg-cotan", [-6.0, 74.0, 42.0, 28.0], "star", 1005, false),
        ("bg-customhouse", [64.0, 38.0, 40.0, 30.0], "splat", 1006, false),
    ]);
    let mut third = quad(["bg-gotacanal", "bg-kitchensl", "bg-eggs", "bg-jupiter"], 1101);
    third.extend([
        ("bg-sampler", [56.0, 6.0, 50.0, 36.0], "blob", 1102, false),
        ("bg-fishsl", [-8.0, 46.0, 56.0, 34.0], "star", 1103, false),
        ("bg-centralmarket", [44.0, 74.0, 62.0, 28.0], "splat", 1104, false),
        ("bg-breakfast", [-6.0, 4.0, 40.0, 30.0], "splat", 1105, false),
        ("bg-market", [60.0, 44.0, 44.0, 30.0], "star", 1106, false),
    ]);
    view! {
        <div
            class="rp-page rp-p-kitchen"
            data-w-now=words.now
            data-w-gone=words.gone
            data-w-due=words.due
            data-w-tonight1=words.tonight1
            data-w-tonight2=words.tonight2
            data-w-next=words.next
            data-w-cold=words.cold
            data-w-closed=words.closed
            data-w-pass=words.pass
            data-w-boarddue=words.board_due
            data-w-done=words.done
            data-w-seating=t.s("kitchen.ledSeating", "At the table")
            data-w-leaves=t.s("kitchen.ledPass", "Leaves the pass")
        >
            {head(t, &board, &words).into_any()}

            {service(t, &board, &words).into_any()}

            <section class="rk-rails2" aria-label=t.s("kitchen.sheetsLabel", "Prep sheet and stations")>
                {grounds(sheets, false)}
                <div class="rk-collage rk-collage-sheets">
                    {pic("kalf", 41, caption(t, "kalf"), "rk-p-kalf rk-depth-2 rk-sway", "(max-width: 800px) 50vw, 22vw", false)}
                    {pic("turkeypie", 42, caption(t, "turkeypie"), "rk-p-turkeypie rk-depth-1", "(max-width: 800px) 60vw, 26vw", false)}
                    {pic("eggplant", 43, caption(t, "eggplant"), "rk-p-eggplant rk-depth-3 rk-spin", "(max-width: 800px) 40vw, 18vw", false)}
                    {pic("radish", 44, caption(t, "radish"), "rk-p-radish rk-depth-4 rk-sway", "(max-width: 800px) 26vw, 12vw", false)}
                    {mid("chieftain", "splat", 46, "rk-m-chieftain rk-depth-2", MID_SIZES)}
                    {mid("saturn", "blob", 47, "rk-m-saturn rk-depth-3", MID_SIZES)}
                    {deco("arrow", 48, "rk-d-sh1")}
                    {deco("star", 49, "rk-d-sh2")}
                </div>
                <div class="rk-rail" data-rail="">
                    {rail_bar(410)}
                    {tumble("chou", 6)}
                    <div class="rk-pair2">{prep_sheet(t).into_any()}{stations(t).into_any()}</div>
                </div>
            </section>

            <section class="rk-rails3">
                {grounds(third, false)}
                <div class="rk-collage rk-collage-sup">
                    {pic("yesbay", 51, caption(t, "yesbay"), "rk-p-yesbay rk-depth-2 rk-sway", "(max-width: 800px) 70vw, 30vw", false)}
                    {pic("nordkyn", 52, caption(t, "nordkyn"), "rk-p-nordkyn rk-depth-3 rk-bob", "(max-width: 800px) 44vw, 18vw", false)}
                    {pic("labeler", 53, caption(t, "labeler"), "rk-p-labeler rk-depth-1 rk-shake", "(max-width: 800px) 34vw, 15vw", false)}
                    {pic("tomato", 55, caption(t, "tomato"), "rk-p-tomato rk-depth-2 rk-bob", "(max-width: 800px) 44vw, 20vw", false)}
                    {pic("citron", 56, caption(t, "citron"), "rk-p-citron rk-depth-3 rk-sway", "(max-width: 800px) 36vw, 16vw", false)}
                    {mid("anchor", "star", 57, "rk-m-anchor rk-depth-2", MID_SIZES)}
                    {mid("national", "torn", 58, "rk-m-national rk-depth-1", MID_SIZES)}
                    {deco("bolt", 59, "rk-d-sup1")}
                    {deco("scribble", 60, "rk-d-sup2")}
                </div>
                <div class="rk-rail" data-rail="">
                    {rail_bar(420)}
                    {tumble("radish", 7)}
                    <div class="rk-pair3">{map_slip(t).into_any()}{suppliers(t).into_any()}</div>
                </div>
            </section>

            <footer class="rk-foot">
                {grounds(
                    vec![
                        ("bg-eggs", [-14.0, 0.5, 74.0, 100.0], "torn", 1201, true),
                        ("bg-kitchenscene", [36.0, 1.0, 78.0, 99.0], "torn", 1204, true),
                        ("bg-hucksters", [60.0, 0.0, 44.0, 70.0], "star", 1202, false),
                        ("bg-tokyotrain", [-6.0, 30.0, 40.0, 74.0], "blob", 1203, false),
                    ],
                    false,
                )}
                <div class="rk-collage rk-collage-foot">
                    {pic("locomotive", 54, caption(t, "locomotive"), "rk-p-locomotive rk-chug", "(max-width: 800px) 46vw, 20vw", false)}
                    {mid("earthrise", "splat", 61, "rk-m-earthrise", MID_SIZES)}
                    {mid("trumpet", "blob", 62, "rk-m-trumpet", MID_SIZES)}
                    {deco("splat", 63, "rk-d-foot1")}
                </div>
                {cut("cut-tableclock", "rk-c-foot")}
                <p class="rk-closing">
                    {field(1210, 3.0, "")}
                    <span>{t.s("kitchen.closingLine", "The bath is made at three. The doors open at quarter past five.")}</span>
                </p>
                <a href="/rebar-rutabaga/reservations" class="rp-btn rp-btn-solid rk-btn">
                    {field(1211, 8.0, "rk-btn-field")}
                    <span>{t.s("site.closing.reserve", "Take a table")}</span>
                </a>
            </footer>
        </div>
    }
}
