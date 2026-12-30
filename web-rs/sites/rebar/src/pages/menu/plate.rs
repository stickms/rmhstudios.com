//! `Plate.tsx`, as the server draws it: the nine spheres at true size on a millimetre ruler, in running order, the
//! vernier at 26 mm. `browser/menu.rs` sorts them, moves the calliper and boils the strokes; each disc carries where
//! it stands in each sort.

use std::f64::consts::PI;

use leptos::prelude::*;
use site_ui::i18n::T;

use super::words::{course_text, technique_text};
use crate::data::menu::{COURSES, Course, Technique};
use crate::organic::{Blob, Jitter, Rng, Wobble, blob_path, jitter_polygon_css, js_round, num, rng, wobble_line};

pub const PX: f64 = 3.78;
const GAP: f64 = 14.0;
const PAD: f64 = 28.0;
const BASE: f64 = 340.0;
const W: f64 = 928.0;
const H: f64 = 448.0;
const TEMP_PX: f64 = 3.9;
const VERNIER: i32 = 26;

/// A sphere's outline: a blob round its true radius, wandering a few per cent.
pub fn disc_path(r: f64, seed: u32, t: f64) -> String {
    let aspect = 0.94 + f64::from(seed % 7) * 0.02;
    blob_path(Blob { seed, cx: 0.0, cy: 0.0, r, points: 96, roughness: 0.085, spikes: 0.018, aspect, t })
}

fn radius(c: &Course) -> f64 {
    f64::from(c.diameter_mm) * PX / 2.0
}

/// Where each disc's centre sits for the three sorts (running order, diameter, temperature), in plate pixels.
fn layout() -> [[(f64, f64); 9]; 3] {
    let pack = |order: &[usize]| {
        let mut out = [(0.0, 0.0); 9];
        let mut x = PAD;
        for &i in order {
            let r = radius(&COURSES[i]);
            out[i] = (x + r, BASE - r);
            x += 2.0 * r + GAP;
        }
        out
    };
    let mut order: Vec<usize> = (0..9).collect();
    let running = pack(&order);
    order.sort_by_key(|&i| COURSES[i].diameter_mm);
    let diameter = pack(&order);
    let slot = (W - 2.0 * PAD) / 9.0;
    let temp =
        std::array::from_fn(|i| (PAD + slot * (i as f64 + 0.5), BASE - 8.0 - f64::from(COURSES[i].temp_c) * TEMP_PX));
    [running, diameter, temp]
}

fn r2(n: f64) -> String {
    num(n, 100.0)
}

/// A speck: an irregular polygon of nine points.
fn speck(next: &mut Rng, x: f64, y: f64, s: f64) -> String {
    let mut parts = Vec::with_capacity(9);
    for i in 0..9 {
        let a = f64::from(i) / 9.0 * PI * 2.0 + next.next() * 0.4;
        let rr = s * (0.55 + next.next() * 0.7);
        parts.push(format!("{} {}", r2(x + a.cos() * rr), r2(y + a.sin() * rr)));
    }
    format!("M{}Z", parts.join("L"))
}

/// Points scattered inside a disc of radius r, no closer than `gap` to each other.
fn scatter(next: &mut Rng, r: f64, count: usize, gap: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut k = 0;
    while k < count * 6 && out.len() < count {
        k += 1;
        let a = next.next() * PI * 2.0;
        let d = next.next().sqrt() * r;
        let p = (a.cos() * d, a.sin() * d);
        if out.iter().all(|&(x, y)| (x - p.0).hypot(y - p.1) >= gap) {
            out.push(p);
        }
    }
    out
}

/// The marks inside a disc for its technique, drawn by hand for this disc.
fn marks(technique: Technique, r: f64, seed: u32) -> String {
    let mut next = rng(seed);
    let count = |per: f64, least: f64| js_round(r * r / per).max(least) as usize;
    match technique {
        Technique::FrozenReverse => {
            let mut d = String::new();
            let mut o = -r * 1.4;
            while o < r * 1.4 {
                let seed = seed.wrapping_add_signed(js_round(o * 10.0) as i32);
                d.push_str(&wobble_line(Wobble {
                    seed,
                    x1: o - r,
                    y1: r,
                    x2: o + r,
                    y2: -r,
                    amp: Some(1.2),
                    step: None,
                    t: 0.0,
                }));
                o += 6.0 + next.next() * 3.0;
            }
            d
        }
        Technique::FluidGel => scatter(&mut next, r - 1.5, count(18.0, 3.0), 4.5)
            .into_iter()
            .map(|(x, y)| {
                let s = 1.6 + next.next() * 0.6;
                speck(&mut next, x, y, s)
            })
            .collect(),
        Technique::Aerogel => scatter(&mut next, r - 1.0, count(6.0, 4.0), 2.2)
            .into_iter()
            .map(|(x, y)| {
                let s = 0.55 + next.next() * 0.4;
                speck(&mut next, x, y, s)
            })
            .collect(),
        _ => String::new(),
    }
}

/// Small lumpy rings for the air.
fn bubbles(r: f64, seed: u32) -> Vec<String> {
    let mut next = rng(seed);
    let count = js_round(r * r / 40.0).max(3.0) as usize;
    let points = scatter(&mut next, r * 0.82, count, 7.0);
    points
        .into_iter()
        .zip(0_u32..)
        .map(|((x, y), i)| {
            let size = 1.6 + next.next() * f64::min(5.0, r * 0.18);
            blob_path(Blob {
                seed: seed + i * 31,
                cx: x,
                cy: y,
                r: size,
                points: 96,
                roughness: 0.24,
                spikes: 0.04,
                aspect: 0.8 + next.next() * 0.4,
                t: 0.0,
            })
        })
        .collect()
}

/// What a disc of a technique is filled with, and the skin on it.
fn body(technique: Technique, r: f64, seed: u32, uid: &str, signature: bool) -> impl IntoView + use<> {
    let outline = disc_path(r, seed, 0.0);
    let ink = match technique {
        _ if signature => "var(--m-ink)",
        Technique::Reverse | Technique::Espuma => "var(--m-plum)",
        Technique::FrozenReverse => "var(--m-teal)",
        _ => "var(--m-ink)",
    };
    let field = if signature { "var(--m-tang)" } else { "var(--m-plate-in)" };
    let inner = match technique {
        Technique::Direct => {
            view! { <path d=outline.clone() fill=if signature { "var(--m-tang)" } else { ink }></path> }.into_any()
        }
        Technique::Reverse => view! {
            <path d=outline.clone() fill=field></path>
            <path d=disc_path(f64::max(0.5, r - 5.0), seed + 7, 0.0) fill="none" stroke=ink stroke-width="1.1"></path>
        }
        .into_any(),
        Technique::Espuma => {
            let rings: Vec<_> = bubbles(r, seed)
                .into_iter()
                .map(|d| view! { <path d=d fill="none" stroke=ink stroke-width="1"></path> })
                .collect();
            view! {
                <path d=outline.clone() fill=field></path>
                {rings}
            }
            .into_any()
        }
        _ => {
            let clip = format!("{uid}-c{seed}");
            let frozen = technique == Technique::FrozenReverse;
            view! {
                <clipPath id=clip.clone()><path d=outline.clone()></path></clipPath>
                <path d=outline.clone() fill=field></path>
                <path d=marks(technique, r, seed) clip-path=format!("url(#{clip})") fill=if frozen { "none" } else { ink }
                    stroke=if frozen { ink } else { "none" } stroke-width="1.3"></path>
            }
            .into_any()
        }
    };
    view! {
        {inner}
        <path class="rp-disc-skin" d=outline fill="none" stroke=ink stroke-width="1.8" stroke-linejoin="round"></path>
    }
}

/// Every millimetre tick as one path, each leaning and kinking by its own seed.
fn ruler_ticks(mm: u32) -> String {
    let mut next = rng(4711);
    let mut d = String::new();
    for i in 0..=mm {
        let x = PAD + f64::from(i) * PX;
        let len = if i % 10 == 0 {
            14.0
        } else if i % 5 == 0 {
            10.0
        } else {
            6.0
        };
        let y0 = BASE + 6.0 + (next.next() - 0.5) * 1.2;
        let lean = (next.next() - 0.5) * 1.6;
        let kink = (next.next() - 0.5) * 1.1;
        let start = x + (next.next() - 0.5) * 0.5;
        d.push_str(&format!(
            "M{} {}L{} {}L{} {}",
            r2(start),
            r2(y0),
            r2(x + kink),
            r2(y0 + len * 0.45),
            r2(x + lean),
            r2(y0 + len)
        ));
    }
    d
}

fn line(seed: u32, x1: f64, y1: f64, x2: f64, y2: f64, amp: f64, step: Option<f64>) -> String {
    wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step, t: 0.0 })
}

fn ruler() -> impl IntoView {
    let mm = ((W - 2.0 * PAD) / PX).floor() as u32;
    let end = PAD + f64::from(mm) * PX;
    let labels: Vec<_> = (0..=mm)
        .step_by(10)
        .map(|i| {
            let x = PAD + f64::from(i) * PX;
            let turn = format!("rotate({} {x} {})", (i * 7) as i32 % 9 - 4, BASE + 32.0);
            view! { <text x=x y=BASE + 36.0 text-anchor="middle" font-size="12" transform=turn>{i}</text> }
        })
        .collect();
    view! {
        <g class="rp-ruler" fill="currentColor">
            <path d=line(91, PAD - 4.0, BASE + 6.0, end + 4.0, BASE + 6.0, 2.2, Some(9.0)) stroke="currentColor"
                stroke-width="2" fill="none" stroke-linecap="round"></path>
            <path d=ruler_ticks(mm) stroke="currentColor" stroke-width="1.15" fill="none" stroke-linecap="round"
                stroke-linejoin="round"></path>
            {labels}
            <text x=end y=BASE + 54.0 text-anchor="end" font-size="12">"mm"</text>
        </g>
    }
}

pub fn plate(t: T) -> impl IntoView {
    const UID: &str = "rp-plate";
    let near: Vec<&Course> = COURSES.iter().filter(|c| (c.diameter_mm - VERNIER).abs() <= 1).collect();
    let named = |c: &Course| format!("{} ({} mm)", course_text(t, c.id).name, c.diameter_mm);
    let near_text = t.s("menu.vernierNear", "{{mm}} mm: {{names}}");
    let none_text = t.s("menu.vernierNone", "{{mm}} mm: no course within a millimetre.");
    let readout = if near.is_empty() {
        none_text.replace("{{mm}}", &VERNIER.to_string())
    } else {
        let names: Vec<String> = near.iter().map(|c| named(c)).collect();
        near_text.replace("{{mm}}", &VERNIER.to_string()).replace("{{names}}", &names.join("; "))
    };
    let jaw = f64::from(VERNIER) * PX;

    let sorts: Vec<_> = [
        t.s("menu.sortOrder", "Running order"),
        t.s("menu.sortDiameter", "Diameter"),
        t.s("menu.sortTemp", "Temperature"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, word)| {
        let patch = jitter_polygon_css(Jitter { seed: 300 + i as u32 * 17, tear: 7.0, per_side: 16, t: 0.0 });
        view! {
            <button type="button" class="rp-sort-btn" aria-pressed=if i == 0 { "true" } else { "false" }>
                <span aria-hidden="true" class="rp-sort-patch" style=format!("clip-path:{patch}")></span>
                <span aria-hidden="true" class="rp-sort-mark">{if i == 0 { "■" } else { "□" }}</span>
                <span class="rp-sort-word">{word}</span>
            </button>
        }
    })
    .collect();

    let places = layout();
    let mut by_size: Vec<usize> = (0..9).collect();
    by_size.sort_by_key(|&i| -COURSES[i].diameter_mm);
    let discs: Vec<_> = by_size
        .into_iter()
        .enumerate()
        .map(|(drawn, i)| {
            let c = &COURSES[i];
            let r = radius(c);
            let name = course_text(t, c.id).name;
            let label = t
                .with(
                    "menu.discLabel",
                    "Course {{no}}, {{name}}, {{mm}} mm, {{temp}} °C",
                    &[("no", &c.no), ("name", &name), ("mm", &c.diameter_mm), ("temp", &c.temp_c)],
                )
                .into_owned();
            let at = |mode: usize| format!("{} {}", places[mode][i].0, places[mode][i].1);
            let (x, y) = places[0][i];
            let hot = near.iter().any(|n| n.id == c.id);
            view! {
                <a href=format!("/rebar-rutabaga/menu/{}", c.id) class="rp-disc" aria-label=label
                    data-hot=if hot { "true" } else { "false" } data-no=c.no data-mm=c.diameter_mm data-name=named(c)>
                    <g class="rp-disc-g"
                        style=format!("transform:translate({x}px, {y}px);transition-delay:{}ms", drawn * 30)
                        data-order=at(0) data-diameter=at(1) data-temp=at(2)>
                        <path class="rp-disc-hit" d=disc_path(f64::max(r + 4.0, 22.0), c.no * 13, 0.0) fill="transparent"></path>
                        <path class="rp-disc-ring" d=disc_path(r + 6.0, c.no * 17 + 3, 0.0) fill="none"
                            stroke="var(--m-magenta)" stroke-width="2.4"></path>
                        <g class="rp-disc-body">{body(c.technique, r, c.no * 101, UID, c.signature)}</g>
                        <text class="rp-disc-no" y=-r - 10.0 text-anchor="middle" font-size="13" fill="currentColor">
                            {format!("{:02}", c.no)}
                        </text>
                    </g>
                </a>
            }
        })
        .collect();

    let calliper = [
        line(21, 0.0, 0.0, 0.0, 26.0, 1.2, None),
        line(22, jaw, 0.0, jaw, 26.0, 1.2, None),
        line(23, 0.0, 13.0, f64::max(jaw, 2.0), 13.0, 1.6, None),
    ]
    .concat();

    let techniques = [
        Technique::Direct,
        Technique::Reverse,
        Technique::FrozenReverse,
        Technique::FluidGel,
        Technique::Espuma,
        Technique::Aerogel,
    ];
    let legend_uid = format!("{UID}l");
    let legend: Vec<_> = techniques
        .into_iter()
        .enumerate()
        .map(|(i, tech)| {
            view! {
                <li>
                    <svg width="34" height="34" viewBox="-17 -17 34 34" aria-hidden="true">
                        {body(tech, 13.0, 900 + i as u32 * 7, &legend_uid, false)}
                    </svg>
                    <span>{technique_text(t, tech.as_str()).name}</span>
                </li>
            }
        })
        .collect();

    view! {
        <figure class="rp-plate">
            <figcaption class="rp-plate-head">
                <p class="rp-kicker">{t.s("menu.plateKicker", "Calibration plate · drawn at 1 mm = 3.78 px")}</p>
                <div class="rp-sort" role="group" aria-label=t.s("menu.sortLabel", "Sort the spheres by")>{sorts}</div>
            </figcaption>

            <div class="rp-plate-scroll">
                <div class="rp-plate-clip" style="--clip:306px">
                    <svg class="rp-plate-svg" viewBox=format!("0 0 {W} {H}") width=W height=H role="group"
                        aria-label=t.s("menu.plateLabel", "The nine courses drawn at their true size")>
                        <path d=line(57, PAD - 10.0, BASE, W - PAD + 10.0, BASE, 1.6, Some(8.0)) stroke="currentColor"
                            stroke-width="2" fill="none" stroke-linecap="round"></path>
                        {ruler()}
                        <g class="rp-calliper" aria-hidden="true" transform=format!("translate({PAD} {})", BASE + 70.0)>
                            <path d=calliper stroke="var(--m-plum)" stroke-width="2.2" fill="none" stroke-linecap="round"></path>
                            <text x=jaw + 8.0 y="18" font-size="13" fill="var(--m-plum)">{format!("{VERNIER} mm")}</text>
                        </g>
                        {discs}
                    </svg>
                </div>
            </div>

            <div class="rp-vernier">
                <label for=format!("{UID}-v")>{t.s("menu.vernier", "Vernier, 2 to 38 mm")}</label>
                <input id=format!("{UID}-v") type="range" min="2" max="38" step="1" value=VERNIER/>
                <p class="rp-vernier-out" aria-live="polite" data-near=near_text data-none=none_text>{readout}</p>
            </div>

            <ul class="rp-legend" aria-label=t.s("menu.legend", "How each sphere is set")>
                {legend}
                <li>
                    <svg width="34" height="34" viewBox="-17 -17 34 34" aria-hidden="true">
                        {body(Technique::Direct, 13.0, 977, &legend_uid, true)}
                    </svg>
                    <span>{t.s("menu.signature", "The one on the sign")}</span>
                </li>
            </ul>
        </figure>
    }
}
