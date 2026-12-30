//! `/rebar-rutabaga/menu` (`MenuPage.tsx`, `menu-palette.ts`; the plate is `menu/plate.rs`). Drawn whole and still;
//! `browser/menu.rs` sorts the plate, reads the vernier, lights a course in all three places and boils the strokes.

mod plate;
pub(super) mod words;

use std::f64::consts::PI;
use std::fmt::Write;

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use self::words::{caption, course_text, glossary, juice_pairing, specimen_text, technique_text};
use crate::data::kitchen_shapes::{ground_quad, ground_tilt};
use crate::data::menu::{COURSES, JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK};
use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Pt, Ribbon, Scribble, Splat, Star, Torn, Wobble, arrow_path, blob_path,
    blob_points, bolt_path, jitter_polygon_css, js_round, num, polygon_css, ribbon_path, rng, scribble_path, splat_css,
    starburst_css, torn_rect_path, wobble_line,
};
use crate::shell::kronor;

const DIR: &str = "/rebar-rutabaga/collage/menu";

/// `menu-palette.ts`, the colours this page draws with.
const MUSTARD: &str = "#f0b41c";
const MAGENTA: &str = "#c8106a";
const MOSS: &str = "#4a6612";
const TANG: &str = "#ff6a13";
const INK: &str = "#1d0a22";
const CREAM: &str = "#fff4d4";
const PLUM: &str = "#3d0a33";
const TEAL: &str = "#073f45";
const LIME: &str = "#c6e04a";
const COBALT: &str = "#2236ff";
const LILAC: &str = "#c4a3ff";
const SCARLET: &str = "#c41420";
const BUBBLEGUM: &str = "#ff8ad0";
const SKY: &str = "#79d2ff";

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    drawn(crate::shell::framed(address, page()))
}

/// A picture: its file stem, its two output widths, the intrinsic height of the largest and whether it is cut out.
fn pic_of(name: &str) -> (u32, u32, u32, bool) {
    const PICS: &[(&str, u32, u32, u32, bool)] = &[
        ("maule", 320, 600, 703, false),
        ("burpee", 320, 600, 923, false),
        ("melon", 450, 900, 697, false),
        ("wpa", 360, 720, 483, false),
        ("jar-deer", 300, 600, 620, true),
        ("jar-green", 300, 600, 750, true),
        ("jar-orciuolo", 300, 600, 541, true),
        ("jar-blue", 250, 500, 990, true),
        ("lavoisier-gas", 450, 900, 579, true),
        ("lavoisier-bench", 480, 800, 535, true),
        ("kuttrolf", 250, 500, 638, true),
        ("coal", 300, 600, 1045, true),
        ("geode", 320, 640, 724, false),
        ("quartz", 250, 500, 662, true),
        ("crystal-ball", 250, 500, 625, true),
        ("spumellaria", 320, 640, 908, true),
        ("challenger", 320, 640, 747, true),
        ("iss-sphere", 300, 600, 461, false),
        ("iss-fizz", 300, 600, 620, false),
        ("insects", 450, 900, 530, true),
        ("cabbage", 250, 500, 763, true),
        ("cloudberry", 300, 600, 939, true),
        ("flask", 250, 500, 566, true),
        ("burpee-ad", 260, 520, 103, true),
        ("seedcat", 300, 600, 592, true),
        ("seedcorn", 300, 600, 867, false),
        ("bass", 300, 600, 461, false),
        ("bubbles", 300, 600, 685, true),
        ("cod-card", 300, 600, 309, false),
        ("comet", 300, 600, 386, false),
        ("copperpot", 300, 600, 473, false),
        ("cranes", 210, 420, 934, false),
        ("eggs", 300, 600, 594, false),
        ("herring-card", 300, 600, 307, false),
        ("jupiter", 300, 600, 731, false),
        ("ledger-strip", 150, 300, 2186, false),
        ("market", 300, 600, 643, false),
        ("ptarmigan", 300, 600, 441, false),
        ("reindeer-card", 300, 600, 484, false),
        ("rembrandt-shell", 300, 600, 430, true),
        ("revueblanche", 300, 600, 855, false),
        ("strawberries", 300, 600, 483, false),
        ("the-egg", 300, 600, 651, true),
        ("timesherald", 300, 600, 880, false),
        ("treasures", 300, 600, 555, false),
        ("watch", 300, 600, 672, false),
        ("wave", 300, 600, 582, false),
        ("zodiaque", 300, 600, 842, false),
        ("berry-bowl", 180, 360, 240, true),
        ("dragon-ladle", 180, 360, 164, true),
        ("globe-table", 180, 360, 664, true),
        ("lacquer-round", 180, 360, 160, true),
        ("moonjar", 180, 360, 426, true),
        ("nautilus", 180, 360, 490, true),
        ("notebook", 180, 360, 525, true),
        ("ostrich-cup", 180, 360, 690, true),
        ("pw-a", 180, 360, 360, true),
        ("pw-b", 180, 360, 360, true),
    ];
    PICS.iter().find(|p| p.0 == name).map_or((180, 360, 360, true), |&(_, a, b, h, cut)| (a, b, h, cut))
}

fn jitter(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, t: 0.0 })
}

struct Pic {
    name: &'static str,
    seed: u32,
    /// `menuCaptions`' name for it, or none.
    caption: &'static str,
    class: &'static str,
    sizes: &'static str,
    eager: bool,
    /// A torn paper sheet behind a cut-out whose ink is too dark for the ground under it.
    ground: bool,
}

/// A cut-out or blob-masked picture with its caption on a flat torn tag. The picture itself is decorative.
fn pic(name: &'static str, seed: u32, caption: &'static str, class: &'static str, sizes: &'static str) -> Pic {
    let sizes = if sizes.is_empty() { "(max-width: 800px) 46vw, 26vw" } else { sizes };
    Pic { name, seed, caption, class, sizes, eager: false, ground: false }
}

impl Pic {
    fn eager(self) -> Self {
        Self { eager: true, ..self }
    }

    fn view(self, t: T) -> impl IntoView + use<> {
        let Pic { name, seed, caption: key, class, sizes, eager, ground } = self;
        let (small, big, h, cut) = pic_of(name);
        let srcset = format!("{DIR}/{name}-{small}.webp {small}w, {DIR}/{name}-{big}.webp {big}w");
        let mask = (!cut).then(|| {
            format!("clip-path:{}", polygon_css(Poly { seed, roughness: 0.16, spikes: 0.03, ..Default::default() }))
        });
        let classes = format!(
            "rm-pic {}{}{class}",
            if cut { "rm-pic-cut " } else { "" },
            if ground { "rm-pic-ground " } else { "" }
        );
        let sheet = ground.then(|| format!("--ground:{}", jitter(seed + 9, 4.0, 18)));
        let caption = (!key.is_empty()).then(|| {
            view! {
                <figcaption class="rm-cap" style=format!("--rm-tear:{}", jitter(seed + 5, 5.0, 11))>
                    {caption(t, key)}
                </figcaption>
            }
        });
        view! {
            <figure class=classes style=sheet>
                <span class="rm-pic-drift" aria-hidden="true">
                    <img src=format!("{DIR}/{name}-{small}.webp") srcset=srcset sizes=sizes width=big height=h alt=""
                        loading=if eager { "eager" } else { "lazy" } decoding="async" style=mask/>
                </span>
                {caption}
            </figure>
        }
    }
}

fn pics(t: T, list: Vec<Pic>) -> Vec<impl IntoView + use<>> {
    list.into_iter().map(|p| p.view(t)).collect()
}

fn ground_height(name: &str) -> u32 {
    match name {
        "quilt" => 1146,
        "cranes" => 2611,
        "market" => 785,
        "sea" => 834,
        "zodiaque" => 1074,
        "weave" => 822,
        _ => 444,
    }
}

/// The top edge of a ground: a ragged line inside the lap it reaches up over the section before, in pixels.
fn ground_top(seed: u32) -> String {
    let mut r = rng(seed);
    let points: Vec<String> = (0..=28)
        .map(|i| {
            let x = num(f64::from(i) / 28.0 * 100.0, 10.0);
            let first = 6.0 + r.next() * 58.0;
            let extra = if i % 3 == 1 { r.next() * 30.0 } else { 0.0 };
            format!("{x}% {}px", js_round(first + extra))
        })
        .collect();
    format!("polygon({}, 100% 100%, 0% 100%)", points.join(", "))
}

/// A section's ground: four overlapping torn pieces, two of its own scan and two of a second.
fn ground(name: &'static str, also: &'static str, seed: u32) -> impl IntoView {
    let pieces: Vec<_> = ground_quad(seed)
        .into_iter()
        .zip(0_u32..)
        .map(|(b, i)| {
            let pic = if i % 2 == 0 { name } else { also };
            let mut r = rng(seed + 20 + i);
            let [x, y, w, h] = b.map(|v| num(v, 10.0));
            let tilt = num(ground_tilt(seed + 40 + i, 1.8, 3.6), 10.0);
            let (ox, oy) = (js_round(r.next() * 100.0), js_round(r.next() * 100.0));
            let style = format!(
                "--x:{x}%;--y:{y}%;--w:{w}%;--h:{h}%;--r:{tilt}deg;--op:{ox}% {oy}%;clip-path:{}",
                jitter(seed + 60 + i, 1.6, 22)
            );
            view! {
                <span class="rm-gp" style=style>
                    <img src=format!("{DIR}/bg-{pic}-1200.webp")
                        srcset=format!("{DIR}/bg-{pic}-600.webp 600w, {DIR}/bg-{pic}-1200.webp 1200w")
                        sizes="(max-width: 800px) 200px, 100vw" width="1200" height=ground_height(pic) loading="lazy"
                        decoding="async" alt=""/>
                </span>
            }
        })
        .collect();
    view! {
        <span class="rm-ground" aria-hidden="true" style=format!("clip-path:{}", ground_top(seed + 9))>{pieces}</span>
    }
}

/// A colour field under content: a blob or a torn sheet, never a box, with a fabric scan in it.
fn slab(seed: u32, class: &str, torn: bool) -> impl IntoView + use<> {
    let clip = if torn {
        jitter(seed, 4.0, 22)
    } else {
        polygon_css(Poly { seed, roughness: 0.2, spikes: 0.035, ..Default::default() })
    };
    view! {
        <div aria-hidden="true" class=format!("rm-slab {class}") data-tex=seed % 3 style=format!("clip-path:{clip}")></div>
    }
}

fn field_clip(seed: u32, clip: String) -> impl IntoView {
    view! { <span aria-hidden="true" class="rm-field" data-p=seed % 3 style=format!("clip-path:{clip}")></span> }
}

/// The torn field behind a block of text, on a child so links and focus rings inside are never clipped.
fn field(seed: u32, tear: f64) -> impl IntoView {
    field_clip(seed, jitter(seed, tear, 20))
}

fn percents(points: &[Pt]) -> String {
    let parts: Vec<String> = points.iter().map(|(x, y)| format!("{x:.1}% {y:.1}%")).collect();
    format!("polygon({})", parts.join(", "))
}

/// A speech balloon: a lumpy blob with a tail pulled out of it toward (tx, ty).
fn balloon_css(seed: u32, tx: f64, ty: f64) -> String {
    let points = blob_points(Blob {
        seed,
        cx: 50.0,
        cy: 45.0,
        r: 44.0,
        points: 96,
        roughness: 0.1,
        spikes: 0.02,
        aspect: 1.0,
        t: 0.0,
    });
    let mut k = 0;
    let mut best = f64::INFINITY;
    for (i, (x, y)) in points.iter().enumerate() {
        let d = (x - tx).hypot(y - ty);
        if d < best {
            (best, k) = (d, i);
        }
    }
    let n = points.len() as isize;
    let mut out = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        let d = (i as isize - k as isize).rem_euclid(n);
        let dd = if d * 2 > n { d - n } else { d };
        if dd.abs() <= 1 {
            continue;
        }
        out.push(p);
        if dd == -2 {
            out.push((tx, ty));
        }
    }
    percents(&out)
}

/// A luggage tag: a torn card whose end is cut to a point.
fn tag_css(seed: u32) -> String {
    let mut r = rng(seed);
    let mut j = move || (r.next() - 0.5) * 1.6;
    let mut points = Vec::new();
    for i in 0..=14 {
        let x = 9.0 + f64::from(i) / 14.0 * 91.0 + j();
        points.push((x, j().abs() * 2.0));
    }
    for i in 1..=6 {
        points.push((100.0 - j().abs() * 1.5, f64::from(i) / 6.0 * 100.0));
    }
    for i in (0..=14).rev() {
        let x = 9.0 + f64::from(i) / 14.0 * 91.0 + j();
        points.push((x, 100.0 - j().abs() * 2.0));
    }
    for i in 1..6 {
        let x = if i < 3 { 9.0 - f64::from(i) * 3.0 } else { f64::from(i - 3) * 3.0 };
        points.push((x + j(), 100.0 - f64::from(i) / 6.0 * 100.0));
    }
    percents(&points)
}

/// Small torn four-sided scraps in every colour of the page.
fn confetti(seed: u32, n: usize, class: &str) -> impl IntoView + use<> {
    const INKS: [&str; 11] = [MUSTARD, MAGENTA, "#14b8b0", TANG, LIME, COBALT, LILAC, BUBBLEGUM, SKY, SCARLET, CREAM];
    let mut r = rng(seed);
    let bits: Vec<_> = (0..n)
        .map(|i| {
            let (cx, cy) = (r.next() * 1000.0, r.next() * 600.0);
            let s = 7.0 + r.next() * 16.0;
            let a = r.next() * PI;
            let corners: Vec<String> = (0..4)
                .map(|q| {
                    let angle = a + f64::from(q) * PI / 2.0 + (r.next() - 0.5) * 0.5;
                    let rr = s * if q % 2 == 1 { 0.45 } else { 1.0 } * (0.8 + r.next() * 0.4);
                    format!("{:.1} {:.1}", cx + angle.cos() * rr, cy + angle.sin() * rr)
                })
                .collect();
            view! { <path d=format!("M{}Z", corners.join("L")) fill=INKS[i % INKS.len()]></path> }
        })
        .collect();
    view! {
        <svg class=format!("rm-confetti {class}") viewBox="0 0 1000 600" preserveAspectRatio="xMidYMid slice"
            aria-hidden="true">
            {bits}
        </svg>
    }
}

/// A margin note's hand-drawn arrow.
fn arrow(seed: u32, class: &str, x1: f64, y1: f64, x2: f64, y2: f64) -> impl IntoView + use<> {
    let d = arrow_path(Arrow { seed, x1, y1, x2, y2, w: 8.0, head: 2.6 });
    view! {
        <svg class=format!("rm-arrow {class}") viewBox="0 0 200 160" aria-hidden="true">
            <path d=d fill="currentColor"></path>
        </svg>
    }
}

/// Splits a passage at its sentence ends (`ends` followed by space), keeping every word in order.
pub(super) fn sentences(text: &str, ends: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut after_end = false;
    let mut gap = false;
    for c in text.chars() {
        if c.is_whitespace() && (after_end || gap) {
            gap = true;
            after_end = false;
            continue;
        }
        if gap {
            out.push(std::mem::take(&mut current));
            gap = false;
        }
        current.push(c);
        after_end = ends.contains(&c);
    }
    out.push(current);
    out.retain(|s| !s.is_empty());
    out
}

fn head(t: T) -> impl IntoView {
    let title = t.s("menu.pageTitle", "Nine courses. All of them spheres.");
    let words: Vec<&str> = title.split(' ').collect();
    let lede = sentences(
        t.s(
            "menu.lede",
            "One menu a night, the same for every table, in the same order. It runs from cold to hot to cold again, and from a pearl of two millimetres to a ravioli of thirty-eight. Tell us about allergies when you book.",
        ),
        &['.', '!', '?', '؟', '。'],
    );
    let mut strip: Vec<(&str, &str)> = Vec::new();
    for c in &COURSES {
        for (sci, common) in specimen_text(t, c.id).latin {
            if !strip.iter().any(|b| b.0 == sci) {
                strip.push((sci, common));
            }
        }
    }
    let crawl = |copy: u32| {
        let items: Vec<_> = strip
            .iter()
            .map(|&(sci, common)| {
                view! {
                    <span class="rm-crawl-item">
                        <i>{sci}</i>
                        {format!(" {common} ")}
                        <b aria-hidden="true">"✻"</b>
                        " "
                    </span>
                }
            })
            .collect();
        view! { <span class="rm-crawl-run" aria-hidden=(copy > 0).then_some("true")>{items}</span> }
    };
    let title_words: Vec<_> = words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let n = i as i32;
            let style = format!("--i:{n};--dx:{};--rot:{}deg", (n * 37) % 11 - 5, (n * 53) % 29 - 14);
            let gap = if i < words.len() - 1 { " " } else { "" };
            view! { <span class="rm-word" style=style>{format!("{w}{gap}")}</span> }
        })
        .collect();
    let count = lede.len();
    let frags: Vec<_> = lede
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            view! {
                <span class=format!("rm-frag rm-frag-{}", i % 3)>
                    {field(33 + i as u32 * 7, 3.0)}
                    <span>{f}</span>
                    {(i < count - 1).then_some(" ")}
                </span>
            }
        })
        .collect();
    let art = vec![
        pic("maule", 21, "maule", "rm-p-maule rm-depth-2", "(max-width: 800px) 46vw, 22vw").eager(),
        pic("iss-sphere", 22, "issSphere", "rm-p-iss rm-depth-3", "(max-width: 800px) 40vw, 18vw").eager(),
        pic("jar-deer", 23, "jarDeer", "rm-p-jardeer rm-bob rm-depth-1", "(max-width: 800px) 36vw, 16vw").eager(),
        pic("crystal-ball", 24, "crystal", "rm-p-crystal rm-bob rm-depth-4", "(max-width: 800px) 26vw, 10vw").eager(),
        pic("insects", 25, "insects", "rm-p-insects rm-crawler", "(max-width: 800px) 70vw, 34vw").eager(),
        pic("cloudberry", 26, "cloudberry", "rm-p-cloud rm-depth-3", "(max-width: 800px) 30vw, 14vw"),
        pic("comet", 27, "comet", "rm-p-comet rm-depth-2", "(max-width: 800px) 50vw, 20vw").eager(),
        pic("watch", 28, "", "rm-p-watch rm-depth-1", "(max-width: 800px) 30vw, 11vw").eager(),
        pic("pw-a", 29, "", "rm-p-pwa rm-seam rm-bob", "(max-width: 800px) 26vw, 9vw"),
    ];
    view! {
        <header class="rm-head">
            {slab(11, "rm-slab-head-a", false)}
            {slab(12, "rm-slab-head-b", false)}
            {slab(13, "rm-slab-head-c", false)}
            {confetti(14, 46, "rm-confetti-head")}
            <div class="rm-collage rm-collage-head">{pics(t, art)}</div>

            <p class="rm-nine" aria-hidden="true">"9"</p>
            <div class="rm-title-block">
                <p class="rm-kicker rm-kick-head">
                    {field(31, 6.0)}
                    <span>{t.s("menu.kicker", "The tasting menu")}</span>
                </p>
                <h1 class="rm-title">
                    {field(32, 3.5)}
                    <span class="rm-title-words">{title_words}</span>
                </h1>
                <p class="rm-lede rm-frags">{frags}</p>
                <p class="rm-head-note">
                    {field(34, 5.0)}
                    <span>
                        {t.s("menu.max.headNote", "Below: each sphere at true size, its label with Latin names and a coin or ball of the same width, the bath as chemistry, and a glossary in the margin.")}
                    </span>
                </p>
            </div>
            <div class="rm-crawl" aria-label=t.s("menu.max.crawlLabel", "What the nine are made of") role="note">
                {field(35, 8.0)}
                <div class="rm-crawl-track">{crawl(0)}{crawl(1)}</div>
            </div>
        </header>
    }
}

fn plate_zone(t: T) -> impl IntoView {
    let art = vec![
        pic("spumellaria", 42, "spumellaria", "rm-p-spum rm-spin rm-depth-1", "(max-width: 800px) 46vw, 22vw"),
        pic("lavoisier-gas", 43, "lavoisier", "rm-p-lavgas rm-depth-3", "(max-width: 800px) 80vw, 40vw"),
        pic("geode", 44, "geode", "rm-p-geode rm-depth-2", "(max-width: 800px) 46vw, 18vw"),
        pic("jupiter", 46, "jupiter", "rm-p-jupiter rm-depth-4", "(max-width: 800px) 40vw, 14vw"),
        pic("strawberries", 47, "strawberries", "rm-p-straw rm-depth-2", "(max-width: 800px) 50vw, 18vw"),
        pic("pw-b", 48, "", "rm-p-pwb rm-seam rm-bob", "(max-width: 800px) 26vw, 9vw"),
    ];
    view! {
        <section class="rm-plate-zone" aria-label=t.s("menu.plateLabel", "The nine courses drawn at their true size")>
            {slab(41, "rm-slab-plate-swing", false)}
            <div class="rm-collage rm-collage-plate">{pics(t, art)}</div>
            <div class="rm-sheet">
                {field(45, 1.4)}
                {plate::plate(t)}
            </div>
            <p class="rm-note rm-note-plate">
                {field(49, 3.0)}
                <span>{t.s("menu.max.plateArrow", "Point at a disc, or tab to it, and its label below lights up.")}</span>
                {arrow(50, "rm-arrow-plate", 30.0, 20.0, 150.0, 140.0)}
            </p>
        </section>
    }
}

const LABEL_SKINS: [&str; 9] = ["mustard", "sky", "magenta", "lilac", "lime", "cobalt", "cream", "scarlet", "teal"];

/// A lump of the true size, filled with Jupiter's storm-banded sphere.
fn true_size(mm: i32, seed: u32) -> impl IntoView {
    let r = f64::from(mm) * plate::PX / 2.0;
    let side = (r * 2.0 + 8.0).ceil();
    let d = plate::disc_path(r, seed, 0.0);
    view! {
        <svg class="rm-truesize" width=side height=side
            viewBox=format!("{} {} {side} {side}", -side / 2.0, -side / 2.0) aria-hidden="true">
            <clipPath id=format!("rm-ts-{seed}")><path d=d.clone()></path></clipPath>
            <path d=d.clone() fill="currentColor"></path>
            <image href=format!("{DIR}/jupiter-300.webp") x=-r y=-r * 1.22 width=r * 2.0 height=r * 2.44
                preserveAspectRatio="xMidYMid slice" clip-path=format!("url(#rm-ts-{seed})")></image>
            <path d=d fill="none" stroke="currentColor" stroke-width="1.5"></path>
        </svg>
    }
}

/// A rubber stamp: the technique's name inside a torn double outline, struck at an angle.
fn stamp(seed: u32, name: &'static str) -> impl IntoView {
    let outer = torn_rect_path(Torn { seed, w: 196.0, h: 56.0, tear: Some(2.4), per_side: 20, t: 0.0 });
    let inner = torn_rect_path(Torn { seed: seed + 1, w: 184.0, h: 44.0, tear: Some(2.0), per_side: 18, t: 0.0 });
    view! {
        <p class="rm-stamp" style=format!("--st:{}deg", ((seed * 7) % 13) as i32 - 6)>
            <svg class="rm-stamp-frame" viewBox="0 0 200 60" preserveAspectRatio="none" aria-hidden="true">
                <path d=outer transform="translate(2 2)" fill="none" stroke="currentColor" stroke-width="3"
                    vector-effect="non-scaling-stroke"></path>
                <path d=inner transform="translate(8 8)" fill="none" stroke="currentColor" stroke-width="1.4"
                    vector-effect="non-scaling-stroke"></path>
            </svg>
            <span>{name}</span>
        </p>
    }
}

fn label(t: T, i: usize) -> impl IntoView {
    let c = COURSES[i];
    let text = course_text(t, c.id);
    let spec = specimen_text(t, c.id);
    let n = i as u32;
    let latin: Vec<_> = spec
        .latin
        .iter()
        .map(|&(sci, common)| view! { <li><i lang="la">{sci}</i>" "<span>{common}</span></li> })
        .collect();
    let number = format!("{:02}", c.no);
    view! {
        <article class=format!("rm-label rm-slot-{} rm-skin-{}", i % 3, LABEL_SKINS[i]) data-specimen=c.id
            data-hot="false" style=format!("--k:{i}")>
            {field(600 + n * 13, 3.2)}
            <p class="rm-label-no">
                <span>{t.with("menu.max.labelNo", "Specimen {{no}} of 9", &[("no", &number)]).into_owned()}</span>
            </p>
            {stamp(640 + n * 5, technique_text(t, c.technique.as_str()).name)}
            <h3 class="rm-label-name"><a href=format!("/rebar-rutabaga/menu/{}", c.id)>{text.name}</a></h3>
            <ul class="rm-latin" aria-label=t.s("menu.max.latinLabel", "Made of")>{latin}</ul>
            <dl class="rm-label-facts">
                <div class="rm-size">
                    <dt>{t.s("menu.max.sizeOf", "The size of")}</dt>
                    <dd>
                        {true_size(c.diameter_mm, c.no * 101)}
                        <span>
                            <bdi>{format!("{} mm", c.diameter_mm)}</bdi>
                            {format!(". {}", spec.size_of)}
                        </span>
                    </dd>
                </div>
                <div>
                    <dt>{t.s("menu.max.inTheBath", "In the bath")}</dt>
                    <dd>
                        <bdi class="rm-bathline">{text.bath}</bdi>
                        {format!(" {}", spec.chemistry)}
                    </dd>
                </div>
            </dl>
        </article>
    }
}

fn board(t: T, n: usize) -> impl IntoView {
    const SLABS: [[(u32, bool); 2]; 3] =
        [[(51, true), (52, false)], [(59, false), (60, true)], [(62, false), (69, true)]];
    const ART: [&[(&str, u32, &str, &str)]; 3] = [
        &[
            ("flask", 67, "flask", "rm-p-flask rm-bob"),
            ("jar-orciuolo", 54, "orciuolo", "rm-p-orc rm-bob"),
            ("pw-c", 71, "", "rm-p-pwc rm-seam"),
        ],
        &[
            ("quartz", 56, "quartz", "rm-p-quartz rm-spin-slow"),
            ("seedcat", 63, "seedcat", "rm-p-seedcat"),
            ("nautilus", 72, "nautilus", "rm-p-naut rm-seam rm-bob"),
        ],
        &[("seedcorn", 68, "seedcorn", "rm-p-seedcorn"), ("moonjar", 73, "moonjar", "rm-p-moonjar rm-seam rm-bob")],
    ];
    let slabs: Vec<_> = SLABS[n]
        .iter()
        .enumerate()
        .map(|(k, &(seed, torn))| slab(seed, &format!("rm-slab-board rm-slab-board-{k}"), torn))
        .collect();
    let labels: Vec<_> = (0..3).map(|k| label(t, n * 3 + k)).collect();
    let art = ART[n]
        .iter()
        .map(|&(name, seed, key, class)| pic(name, seed, key, class, "(max-width: 800px) 40vw, 14vw"))
        .collect();
    view! {
        <div class=format!("rm-board rm-board-{n}")>
            {slabs}
            {labels}
            <div class="rm-collage rm-collage-board">{pics(t, art)}</div>
            {ground(["cranes", "sea", "quilt"][n], ["market", "weave", "zodiaque"][n], 3100 + n as u32 * 37)}
        </div>
    }
}

/// A giant outlined numeral that opens the next board.
fn outline(no: u32, class: &str) -> impl IntoView + use<> {
    view! { <p class=format!("rm-outline {class}") aria-hidden="true">{format!("{no:02}")}</p> }
}

/// Between the first and second boards: the soap-bubble boy says the running order, over a fan of cigarette cards.
fn interlude(t: T) -> impl IntoView {
    let terms = glossary(t);
    let runs: Vec<_> = (0..2)
        .map(|_| {
            let items: Vec<_> = terms
                .iter()
                .map(|&(term, _)| {
                    view! { <span class="rm-crawl-item">{format!("{term} ")}<b>"✱"</b>" "</span> }
                })
                .collect();
            view! { <span class="rm-crawl-run">{items}</span> }
        })
        .collect();
    let scribble = scribble_path(Scribble { seed: 77, x: 10.0, y: 10.0, w: 580.0, h: 140.0, loops: 11 });
    let mut bubbles = pic("bubbles", 74, "bubbles", "rm-p-bubbles", "(max-width: 800px) 46vw, 20vw");
    bubbles.ground = true;
    let art = vec![
        bubbles,
        pic("cod-card", 75, "cod", "rm-p-cod", "(max-width: 800px) 40vw, 16vw"),
        pic("herring-card", 76, "herring", "rm-p-herring", "(max-width: 800px) 40vw, 16vw"),
        pic("reindeer-card", 78, "reindeer", "rm-p-reindeer", "(max-width: 800px) 40vw, 14vw"),
        pic("ptarmigan", 79, "ptarmigan", "rm-p-ptarm", "(max-width: 800px) 50vw, 20vw"),
    ];
    view! {
        <div class="rm-inter rm-inter-a">
            <div class="rm-band" aria-hidden="true">
                {field(61, 3.0)}
                <div class="rm-crawl-track">{runs}</div>
            </div>
            <svg class="rm-scribble" viewBox="0 0 600 160" preserveAspectRatio="none" aria-hidden="true">
                <path d=scribble fill="none" stroke=COBALT stroke-width="5" stroke-linecap="round" stroke-linejoin="round"></path>
            </svg>
            {outline(4, "rm-outline-a")}
            <div class="rm-collage rm-collage-inter">{pics(t, art)}</div>
            <p class="rm-balloon">
                {field_clip(66, balloon_css(66, 4.0, 98.0))}
                <span>{t.s("menu.max.orderNote", "Pinned in the order they are served, cold to hot to cold.")}</span>
            </p>
            {ground("market", "cranes", 3210)}
        </div>
    }
}

/// The glossary as typed index cards, scattered between six pictures, with a margin note and its arrow.
fn index_cards(t: T) -> impl IntoView {
    let cards: Vec<_> = glossary(t)
        .into_iter()
        .enumerate()
        .map(|(i, (term, body))| {
            view! {
                <div class="rm-card" style=format!("--k:{i}")>
                    {field(700 + i as u32 * 4, 1.6)}
                    <dt>{term}</dt>
                    <dd>{body}</dd>
                </div>
            }
        })
        .collect();
    let art = [
        ("cranes", 80, "cranes", "rm-p-cranes rm-cardpic"),
        ("revueblanche", 81, "revue", "rm-p-revue rm-cardpic"),
        ("the-egg", 84, "egg", "rm-p-egg rm-cardpic"),
        ("zodiaque", 85, "zodiaque", "rm-p-zod rm-cardpic"),
        ("eggs", 86, "eggs", "rm-p-eggs rm-cardpic"),
        ("timesherald", 87, "herald", "rm-p-herald rm-cardpic"),
    ]
    .map(|(name, seed, key, class)| pic(name, seed, key, class, "(max-width: 800px) 44vw, 16vw"));
    view! {
        <aside class="rm-cards" aria-labelledby="rm-gloss-h">
            {outline(7, "rm-outline-b")}
            <h2 id="rm-gloss-h" class="rm-gloss-h">
                {field(70, 4.0)}
                <span>{t.s("menu.max.glossTitle", "Glossary of the bath")}</span>
            </h2>
            <dl class="rm-cards-dl">{cards}</dl>
            <div class="rm-collage rm-collage-cards">{pics(t, art.into())}</div>
            <p class="rm-note rm-note-true">
                {field(65, 3.0)}
                <span>{t.s("menu.max.trueNote", "Every disc on these tags is drawn to the plate’s scale. One millimetre of sphere is 3.78 pixels, a CSS millimetre.")}</span>
                {arrow(88, "rm-arrow-true", 170.0, 20.0, 30.0, 130.0)}
            </p>
            {ground("zodiaque", "sea", 3260)}
        </aside>
    }
}

/// The ransom-note heading: every word cut from a different sheet.
fn ransom(id: &'static str, text: &str) -> impl IntoView + use<> {
    let words: Vec<String> = text.split(' ').map(str::to_owned).collect();
    let count = words.len();
    let parts: Vec<_> = words
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            view! {
                <span>
                    <span class=format!("rm-rw rm-rw-{}", i % 5)
                        style=format!("clip-path:{}", jitter(90 + i as u32 * 11, 4.0, 12))>
                        {w}
                    </span>
                    {(i < count - 1).then_some(" ")}
                </span>
            }
        })
        .collect();
    view! { <h2 id=id class="rm-ransom">{parts}</h2> }
}

fn labels(t: T) -> impl IntoView {
    let art = vec![
        pic("jar-green", 53, "jarGreen", "rm-p-jargreen rm-bob rm-depth-2", "(max-width: 800px) 34vw, 13vw"),
        pic("burpee", 55, "burpee", "rm-p-burpee rm-depth-1", "(max-width: 800px) 44vw, 20vw"),
        pic("burpee-ad", 64, "", "rm-p-burpeead rm-depth-3", "(max-width: 800px) 70vw, 26vw"),
    ];
    view! {
        <section class="rm-labels" aria-labelledby="rm-labels-h">
            <div class="rm-collage rm-collage-labels">{pics(t, art)}</div>
            <div class="rm-labels-head">
                {ransom("rm-labels-h", t.s("menu.max.labelsTitle", "Nine specimens, labelled"))}
                <p class="rm-labels-lede">
                    {field(58, 2.4)}
                    <span>
                        {t.s("menu.max.labelsLede", "What each sphere is made of, by its Latin name; something you own that is the same width; and what the bath does to it.")}
                    </span>
                </p>
                {outline(1, "rm-outline-c")}
            </div>
            <div class="rm-boards">
                {board(t, 0)}
                {interlude(t)}
                {board(t, 1)}
                {index_cards(t)}
                {board(t, 2)}
            </div>
            {ground("quilt", "treasures", 3310)}
        </section>
    }
}

/// `encodeURIComponent`.
fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// A torn strip as a CSS background: the row's field and its hand-drawn underline.
fn strip_bg(seed: u32, fill: &str) -> String {
    let body = torn_rect_path(Torn { seed, w: 1000.0, h: 100.0, tear: Some(7.0), per_side: 60, t: 0.0 });
    let under = wobble_line(Wobble {
        seed: seed + 3,
        x1: 4.0,
        y1: 94.0,
        x2: 996.0,
        y2: 94.0,
        amp: Some(3.0),
        step: Some(14.0),
        t: 0.0,
    });
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1000 100' preserveAspectRatio='none'><path d='{body}' fill='{fill}'/><path d='{under}' fill='none' stroke='{INK}' stroke-width='2.5' vector-effect='non-scaling-stroke'/></svg>"
    );
    format!("url(\"data:image/svg+xml,{}\")", encode_component(&svg))
}

fn ledger(t: T) -> impl IntoView {
    // papered rows, so only the colours that hold 4.5:1 under paper
    const ROWS: [&str; 9] = [CREAM, MUSTARD, LIME, SKY, LILAC, CREAM, MUSTARD, LIME, SKY];
    let rows: Vec<_> = COURSES
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let text = course_text(t, c.id);
            view! {
                <tr data-hot="false" style=format!("--strip:{};--k:{i}", strip_bg(800 + i as u32 * 9, ROWS[i]))>
                    <td class="rp-t-no">{format!("{:02}", c.no)}</td>
                    <th scope="row" class="rp-t-name">
                        <a href=format!("/rebar-rutabaga/menu/{}", c.id)>{text.name}</a>
                        {c.signature.then(|| view! { <span class="rp-sig">{t.s("menu.signature", "The one on the sign")}</span> })}
                    </th>
                    <td>{technique_text(t, c.technique.as_str()).name}</td>
                    <td class="rp-num" data-unit=" mm">{c.diameter_mm}</td>
                    <td class="rp-num" data-unit=" °C">{c.temp_c}</td>
                    <td>
                        {text.pairing}
                        <span class="rm-juice">
                            {format!("{} {}", t.s("menu.max.juiceShort", "Juice:"), juice_pairing(t, c.id))}
                        </span>
                    </td>
                </tr>
            }
        })
        .collect();
    let art = vec![
        pic("challenger", 82, "challenger", "rm-p-chall rm-spin-slow rm-depth-2", ""),
        pic("copperpot", 84, "copperpot", "rm-p-copper rm-depth-1", "(max-width: 800px) 46vw, 18vw"),
        pic("bass", 85, "bass", "rm-p-bass rm-depth-3", "(max-width: 800px) 50vw, 20vw"),
        pic("market", 86, "market", "rm-p-market rm-depth-2", "(max-width: 800px) 50vw, 18vw"),
        pic("ledger-strip", 87, "", "rm-p-lstrip", "(max-width: 800px) 18vw, 7vw"),
    ];
    view! {
        <section class="rp-ledger rm-ledger" aria-labelledby="rp-bill">
            {slab(81, "rm-slab-ledger", false)}
            <div class="rm-collage rm-collage-ledger">{pics(t, art)}</div>
            <h2 id="rp-bill" class="rm-ledger-h">
                {field(83, 4.0)}
                <span>
                    {format!("{} · {}", t.s("menu.billTitle", "The bill of fare"), t.s("menu.billKicker", "Winter, as served"))}
                </span>
            </h2>
            <table class="rp-table rm-table" aria-label=t.s("menu.globeList", "The nine courses")>
                <thead>
                    <tr style=format!("--strip:{}", strip_bg(799, PLUM))>
                        <th scope="col">{t.s("menu.colNo", "No.")}</th>
                        <th scope="col">{t.s("menu.colCourse", "Course")}</th>
                        <th scope="col">{t.s("course.technique", "Technique")}</th>
                        <th scope="col" class="rp-num">{t.s("menu.colMm", "mm")}</th>
                        <th scope="col" class="rp-num">{t.s("menu.colTemp", "°C")}</th>
                        <th scope="col">{t.s("course.wine", "In the glass")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
            {ground("market", "quilt", 3360)}
        </section>
    }
}

/// Wobbling strokes of the bath's drawings: (seed, from, to, amp).
fn strokes(lines: &[(u32, f64, f64, f64, f64, f64)]) -> String {
    lines
        .iter()
        .map(|&(seed, x1, y1, x2, y2, amp)| {
            wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: Some(4.0), t: 0.0 })
        })
        .collect()
}

fn stroke(d: String) -> impl IntoView {
    view! { <path d=d></path> }
}

/// Bubbles that rise through a drawing at rest.
fn bubbles(seed: u32, x0: f64, x1: f64, y: f64) -> impl IntoView {
    let mut next = rng(seed);
    let rings: Vec<_> = (0..7_u32)
        .map(|i| {
            let x = x0 + next.next() * (x1 - x0);
            let r = 1.6 + next.next() * 3.2;
            let d = blob_path(Blob {
                seed: seed + i * 7,
                cx: x,
                cy: y - next.next() * 10.0,
                r,
                points: 96,
                roughness: 0.24,
                spikes: 0.04,
                aspect: 0.8 + f64::from((seed + i) % 5) * 0.1,
                t: 0.0,
            });
            let delay = next.next() * 3.0;
            let rise = -(18.0 + next.next() * 26.0);
            view! { <path class="rm-bubble" d=d style=format!("--d:{delay:.2}s;--rise:{rise:.1}px")></path> }
        })
        .collect();
    view! { <g class="rm-bubbles">{rings}</g> }
}

fn blob(seed: u32, cx: f64, cy: f64, r: f64, points: usize, roughness: f64, spikes: f64, aspect: f64) -> String {
    blob_path(Blob { seed, cx, cy, r, points, roughness, spikes, aspect, t: 0.0 })
}

/// The wobbling line the bath's kicker is set on.
fn kick_path() -> String {
    let mut r = rng(96);
    let points: Vec<String> = (0..=520)
        .step_by(6)
        .map(|x| {
            let y = 58.0 + (f64::from(x) / 58.0).sin() * 20.0 + (r.next() - 0.5) * 2.0;
            format!("{x} {y:.1}")
        })
        .collect();
    format!("M{}", points.join("L"))
}

fn step(
    i: usize,
    roman: &'static str,
    skin: &str,
    title: &'static str,
    body: &'static str,
    art: AnyView,
) -> impl IntoView + use<> {
    let wrap = ["pw-d", "pw-e", "pw-f"][i];
    let side = if i == 1 { "start" } else { "end" };
    let bolt = (i < 2).then(|| {
        let d = bolt_path(Bolt { seed: 980 + i as u32, x1: 30.0, y1: 4.0, x2: 30.0, y2: 196.0, w: 22.0, teeth: 4 });
        view! { <svg class="rm-bolt" viewBox="0 0 60 200" aria-hidden="true"><path d=d></path></svg> }
    });
    view! {
        <li class=format!("rm-step rm-skin-{skin}") style=format!("--tilt:{}deg", [-2.5, 1.8, -1.2][i])>
            {field(960 + i as u32 * 11, 3.0)}
            <svg viewBox="0 0 140 120" width="140" height="120" fill="none" stroke="currentColor" stroke-width="1.6"
                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                {art}
            </svg>
            <p class="rm-step-n">{roman}</p>
            <h3 class="rm-h3">{title}</h3>
            <img class=format!("rm-wrap rm-wrap-{side}") src=format!("{DIR}/{wrap}-180.webp") width="180" height="180"
                alt="" aria-hidden="true" loading="lazy" decoding="async"
                style=format!("--wrap:url({DIR}/{wrap}-180.webp)")/>
            <p>{body}</p>
            {bolt}
        </li>
    }
}

fn bath(t: T) -> impl IntoView {
    let bind = view! {
        {stroke(strokes(&[(1, 42.0, 18.0, 98.0, 18.0, 1.4), (2, 48.0, 18.0, 52.0, 100.0, 1.4), (3, 52.0, 100.0, 88.0, 100.0, 1.4), (4, 88.0, 100.0, 92.0, 18.0, 1.4)]))}
        <path d=strokes(&[(5, 50.0, 52.0, 90.0, 52.0, 2.0)]) stroke-dasharray="4 3"></path>
        {stroke(strokes(&[(6, 70.0, 6.0, 70.0, 40.0, 1.4), (7, 62.0, 32.0, 70.0, 40.0, 0.6), (8, 70.0, 40.0, 78.0, 32.0, 0.6)]))}
        {bubbles(11, 56.0, 84.0, 92.0)}
    }
    .into_any();
    let tray = torn_rect_path(Torn { seed: 14, w: 100.0, h: 50.0, tear: Some(3.0), per_side: 40, t: 0.0 });
    let drop = view! {
        {stroke(strokes(&[(9, 66.0, 4.0, 74.0, 4.0, 1.4), (10, 74.0, 4.0, 74.0, 30.0, 1.4), (11, 74.0, 30.0, 70.0, 38.0, 0.5), (12, 70.0, 38.0, 66.0, 30.0, 0.5), (13, 66.0, 30.0, 66.0, 4.0, 1.4)]))}
        <path d=tray transform="translate(20 58)"></path>
        {stroke(strokes(&[(15, 22.0, 70.0, 118.0, 70.0, 2.4)]))}
        <path class="rm-drop" d=blob(16, 70.0, 86.0, 12.0, 96, 0.2, 0.03, 0.82)></path>
        {bubbles(17, 30.0, 110.0, 104.0)}
    }
    .into_any();
    let meniscus = wobble_line(Wobble {
        seed: 25,
        x1: 46.0,
        y1: 112.0,
        x2: 94.0,
        y2: 112.0,
        amp: Some(3.0),
        step: Some(3.0),
        t: 0.0,
    });
    let hold = view! {
        <path d=blob(18, 70.0, 56.0, 40.0, 120, 0.12, 0.02, 1.06)></path>
        <path class="rm-hand" d=strokes(&[(19, 70.0, 56.0, 70.0, 22.0, 0.8), (20, 70.0, 56.0, 92.0, 66.0, 0.8)])></path>
        {stroke(strokes(&[(21, 70.0, 14.0, 70.0, 22.0, 0.4), (22, 70.0, 98.0, 70.0, 90.0, 0.4), (23, 28.0, 56.0, 36.0, 56.0, 0.4), (24, 104.0, 56.0, 112.0, 56.0, 0.4)]))}
        <path d=meniscus></path>
    }
    .into_any();
    let art = vec![
        pic("lavoisier-bench", 91, "bench", "rm-p-bench rm-depth-1", "(max-width: 800px) 90vw, 46vw"),
        pic("kuttrolf", 92, "kuttrolf", "rm-p-kutt rm-bob rm-depth-3", "(max-width: 800px) 30vw, 12vw"),
        pic("iss-fizz", 93, "issFizz", "rm-p-fizz rm-depth-4", "(max-width: 800px) 36vw, 15vw"),
        pic("wave", 98, "wave", "rm-p-wave rm-depth-2", "(max-width: 800px) 50vw, 20vw"),
        pic("treasures", 99, "treasures", "rm-p-treasures rm-depth-3", "(max-width: 800px) 50vw, 18vw"),
        Pic {
            ground: true,
            ..pic("rembrandt-shell", 100, "shell", "rm-p-shell rm-depth-1", "(max-width: 800px) 40vw, 14vw")
        },
    ];
    let splat = splat_css(Splat { seed: 97, fingers: 9, ..Default::default() });
    view! {
        <section class="rp-bath rm-bath" aria-labelledby="rp-bath">
            {slab(90, "rm-slab-bath", false)}
            <div aria-hidden="true" class="rm-splat" style=format!("clip-path:{splat}")></div>
            <div class="rm-collage rm-collage-bath">{pics(t, art)}</div>
            <div class="rm-bath-head">
                <h2 id="rp-bath" class="rm-h2">
                    {field(94, 4.0)}
                    <span>{t.s("menu.bathTitle", "Every course starts in the same bath.")}</span>
                </h2>
                <p class="rm-kicker rm-kick-bath rm-pathed">
                    {field(95, 6.0)}
                    <svg viewBox="0 0 520 96" class="rm-path-svg">
                        <path id="rm-kick-path" d=kick_path() fill="none"></path>
                        <text>
                            <textPath href="#rm-kick-path" startOffset="3%">
                                {t.s("menu.bathKicker", "Behind the glass")}
                            </textPath>
                        </text>
                    </svg>
                </p>
            </div>
            <ol class="rm-steps">
                {step(0, "I", "sky", t.s("menu.bath1Title", "Bind"), t.s("menu.bath1Body", "The liquid takes half a per cent of sodium alginate, blended and rested overnight so the air leaves it. Or, for reverse spheres, two per cent calcium lactate, which tastes of nothing."), bind)}
                {step(1, "II", "lilac", t.s("menu.bath2Title", "Drop"), t.s("menu.bath2Body", "A spoon or a pipette lowers it into the bath behind the glass: calcium chloride at half a per cent, held at 4 °C. The skin begins the instant the two touch."), drop)}
                {step(2, "III", "lime", t.s("menu.bath3Title", "Hold"), t.s("menu.bath3Body", "Forty-five seconds for a caviar pearl, three minutes for the rutabaga. Rinsed in cold water to stop the set, plated, and carried. At the table it holds for about four minutes."), hold)}
            </ol>
            {ground("sea", "market", 3410)}
        </section>
    }
}

/// The seeds a leader is strewn with: drawn once, then placed by `<use>`.
fn seed_defs() -> impl IntoView {
    let shapes: Vec<_> = (0..8_u32)
        .map(|k| {
            let d = blob(
                4100 + k * 13,
                0.0,
                0.0,
                2.2 + f64::from(k % 4) * 0.7,
                96,
                0.25,
                0.06,
                1.3 + f64::from(k % 3) * 0.25,
            );
            view! { <path id=format!("rm-seed-{k}") d=d></path> }
        })
        .collect();
    view! {
        <svg class="rm-seed-defs" width="0" height="0" aria-hidden="true" focusable="false">
            <defs>{shapes}</defs>
        </svg>
    }
}

/// An organic leader: a wandering stroke strewn with seeds, cropped to its width.
fn leader(seed: u32) -> impl IntoView {
    const INKS: [&str; 6] = [MAGENTA, PLUM, TEAL, TANG, MOSS, INK];
    let mut next = rng(seed);
    let mut seeds = Vec::new();
    let mut x = 10.0;
    while x < 590.0 {
        let k = (next.next() * 8.0).floor() as u32;
        let y = 7.0 + (next.next() - 0.5) * 4.0;
        let ink = INKS[(next.next() * 6.0).floor() as usize];
        seeds.push(view! { <use href=format!("#rm-seed-{k}") x=format!("{x:.1}") y=format!("{y:.1}") fill=ink></use> });
        x += 14.0 + next.next() * 12.0;
    }
    let line =
        wobble_line(Wobble { seed, x1: 0.0, y1: 7.0, x2: 600.0, y2: 7.0, amp: Some(2.5), step: Some(8.0), t: 0.0 });
    view! {
        <svg class="rm-leader" viewBox="0 0 600 14" preserveAspectRatio="xMinYMid slice" aria-hidden="true">
            <path d=line fill="none" stroke=INK stroke-width="1" stroke-dasharray="2 5"></path>
            {seeds}
        </svg>
    }
}

/// A luggage tag's eyelet: a lumpy punched hole with its string trailing off.
fn eyelet(seed: u32) -> impl IntoView {
    let string = wobble_line(Wobble {
        seed: seed + 1,
        x1: 14.0,
        y1: 20.0,
        x2: -40.0,
        y2: 36.0,
        amp: Some(3.0),
        step: Some(4.0),
        t: 0.0,
    });
    view! {
        <svg class="rm-eyelet" viewBox="0 0 60 40" aria-hidden="true">
            <path d=string fill="none" stroke=INK stroke-width="1.6"></path>
            <path d=blob(seed, 14.0, 20.0, 6.0, 96, 0.18, 0.03, 0.86) fill=INK></path>
        </svg>
    }
}

fn cost(t: T) -> impl IntoView {
    let rows: [(&str, String); 6] = [
        (t.s("menu.priceLabel", "The menu, per guest · nine courses"), kronor(MENU_PRICE_SEK)),
        (t.s("book.wine", "Wine pairing"), kronor(WINE_PAIRING_SEK)),
        (t.s("book.juice", "Juice pairing"), kronor(JUICE_PAIRING_SEK)),
        (t.s("book.atTable", "At table"), t.s("book.atTableValue", "2 h 50 min").to_owned()),
        (t.s("menu.service", "Service"), t.s("menu.serviceValue", "Included").to_owned()),
        (t.s("menu.changes", "Menu changes"), t.s("menu.changesValue", "Four times a year").to_owned()),
    ];
    let rows: Vec<_> = rows
        .into_iter()
        .enumerate()
        .map(|(i, (k, v))| {
            let n = i as u32;
            view! {
                <div class="rm-tag" style=format!("--k:{i}")>
                    {field_clip(1108 + n, tag_css(1120 + n * 3))}
                    {eyelet(1140 + n)}
                    <dt>{k}</dt>
                    {leader(1300 + n * 37)}
                    <dd><bdi>{v}</bdi></dd>
                </div>
            }
        })
        .collect();
    let art = vec![
        pic("melon", 1102, "melon", "rm-p-melon rm-depth-2", "(max-width: 800px) 60vw, 28vw"),
        pic("wpa", 1103, "wpa", "rm-p-wpa rm-depth-1", "(max-width: 800px) 60vw, 26vw"),
        pic("cabbage", 1104, "cabbage", "rm-p-cabbage rm-bob rm-depth-3", "(max-width: 800px) 28vw, 11vw"),
        pic("jar-blue", 1105, "jarBlue", "rm-p-jarblue rm-bob rm-depth-4", "(max-width: 800px) 22vw, 9vw"),
        pic("coal", 1106, "coal", "rm-p-coal rm-depth-2", "(max-width: 800px) 24vw, 10vw"),
        pic("berry-bowl", 1109, "", "rm-p-berry rm-seam", "(max-width: 800px) 30vw, 10vw"),
        pic("ostrich-cup", 1110, "ostrich", "rm-p-ostrich rm-seam rm-bob", "(max-width: 800px) 26vw, 9vw"),
        pic("dragon-ladle", 1111, "", "rm-p-ladle rm-seam", "(max-width: 800px) 34vw, 12vw"),
        pic("lacquer-round", 1112, "", "rm-p-lacquer rm-seam rm-spin-slow", "(max-width: 800px) 26vw, 9vw"),
    ];
    let burst = starburst_css(Star { seed: 1113, rays: 19, inner: 0.62, ..Default::default() });
    let button = |to: &'static str, kind: &'static str, seed: u32, word: &'static str| {
        view! {
            <a href=to class=format!("rm-btn rm-btn-{kind}")>
                <span aria-hidden="true" class="rm-btn-patch" style=format!("clip-path:{}", jitter(seed, 9.0, 18))></span>
                <span class="rm-btn-word">{word}</span>
            </a>
        }
    };
    view! {
        <section class="rp-cost rm-cost" aria-labelledby="rp-price">
            {slab(1100, "rm-slab-cost-a", false)}
            {slab(1101, "rm-slab-cost-b", false)}
            <div class="rm-collage rm-collage-cost">{pics(t, art)}</div>
            <div class="rm-cost-head">
                {field(1107, 3.0)}
                <p class="rm-kicker rm-kick-cost">{t.s("menu.priceKicker", "One menu, one price")}</p>
                <h2 id="rp-price" class="rm-h2 rm-h2-cost">{t.s("menu.priceTitle", "What it costs")}</h2>
                <div class="rm-pricetag" aria-hidden="true">
                    <div class="rm-burst" style=format!("clip-path:{burst}")></div>
                    <p class="rm-bigprice">
                        <span class="rm-field rm-tagfield" data-p="1" style=format!("clip-path:{}", tag_css(1114))></span>
                        {eyelet(1115)}
                        <bdi>{kronor(MENU_PRICE_SEK)}</bdi>
                    </p>
                </div>
                <div class="rm-cost-actions">
                    {button("/rebar-rutabaga/reservations", "solid", 1201, t.s("menu.priceCta", "Take a table"))}
                    {button("/rebar-rutabaga/cellar", "ghost", 1202, t.s("menu.cellarCta", "The pairings"))}
                </div>
            </div>
            {seed_defs()}
            <dl class="rm-leaders">{rows}</dl>
            {ground("weave", "treasures", 3460)}
        </section>
    }
}

/// A ribbon across the closing line: cobalt with a quilt scan multiplied in.
fn ribbon() -> impl IntoView {
    let d =
        ribbon_path(Ribbon { seed: 1402, x1: 10.0, y1: 90.0, x2: 990.0, y2: 60.0, w: 70.0, amp: Some(26.0), t: 0.0 });
    view! {
        <svg class="rm-ribbon" viewBox="0 0 1000 160" preserveAspectRatio="none" aria-hidden="true">
            <defs>
                <clipPath id="rm-ribbon-clip"><path d=d.clone()></path></clipPath>
            </defs>
            <g clip-path="url(#rm-ribbon-clip)">
                <path d=d fill=COBALT></path>
                <image href=format!("{DIR}/tex-quilt-900.webp") x="0" y="0" width="1000" height="160"
                    preserveAspectRatio="xMidYMid slice" class="rm-ribbon-tex"></image>
            </g>
        </svg>
    }
}

fn page() -> AnyView {
    let t = use_t("c-rebar-rutabaga");
    let art = vec![
        pic("globe-table", 1403, "", "rm-p-globe rm-seam rm-bob", "(max-width: 800px) 28vw, 10vw"),
        pic("notebook", 1404, "", "rm-p-notebook rm-seam", "(max-width: 800px) 28vw, 10vw"),
        pic("eggs", 1405, "", "rm-p-closeeggs", "(max-width: 800px) 40vw, 16vw"),
    ];
    view! {
        <div class="rp-page rp-p-menu" data-tier="still">
            {head(t)}
            {plate_zone(t)}
            {labels(t)}
            {ledger(t)}
            {bath(t)}
            {cost(t)}
            <div class="rm-close">
                {slab(1400, "rm-slab-close", false)}
                {ribbon()}
                <div class="rm-collage rm-collage-close">{pics(t, art)}</div>
                <p class="rp-menu-close rm-close-line">
                    {field(1401, 5.0)}
                    <span>{t.s("menu.closingLine", "Course three has been in the bath since you parked.")}</span>
                </p>
                {ground("treasures", "weave", 3510)}
            </div>
        </div>
    }
    .into_any()
}
