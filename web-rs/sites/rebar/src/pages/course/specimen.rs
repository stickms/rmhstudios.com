//! `Specimen.tsx`: one sphere at its own scale on its stage, with a mercury thermometer and a scale bar, in the still
//! pose. `browser/course.rs` breathes its outline and bites it.

use std::f64::consts::PI;

use leptos::prelude::*;
use site_ui::i18n::T;

use crate::data::menu::{Course, Technique};
use crate::data::specimen::{
    hash_id, lobed_path, lump_path, lumps_path, mercury_level, scale_bar_mm, specimen_shape, tube_path,
};
use crate::organic::{Blob, Wobble, blob_path, rng, wobble_line};

const VB_W: f64 = 400.0;
const VB_H: f64 = 520.0;
const CX: f64 = 226.0;
const CY: f64 = 244.0;
/// The sphere fills 62 % of the stage's width.
const R: f64 = VB_W * 0.62 / 2.0;
const TUBE_X: f64 = 46.0;
const TUBE_TOP: f64 = 74.0;
const TUBE_BOTTOM: f64 = 430.0;

fn line(seed: u32, x1: f64, y1: f64, x2: f64, y2: f64, amp: f64) -> String {
    wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: None, t: 0.0 })
}

fn blob(seed: u32, cx: f64, cy: f64, r: f64, points: usize, roughness: f64, spikes: f64, aspect: f64) -> String {
    blob_path(Blob { seed, cx, cy, r, points, roughness, spikes, aspect, t: 0.0 })
}

/// A thin crescent of highlight, upper left, as a closed polygon of straight steps.
fn highlight(r: f64, seed: u32) -> String {
    let n = 22;
    let mut rnd = rng(seed ^ 0x3c1);
    let mut wob = |i: i32| 0.018 * (f64::from(i) * 0.9 + f64::from(seed)).sin() + (rnd.next() - 0.5) * 0.006;
    let at = |a: f64, w: f64| format!("{:.2} {:.2}", a.cos() * r * w, a.sin() * r * w);
    let mut points = Vec::new();
    for i in 0..=n {
        let a = (-150.0 + f64::from(i) / f64::from(n) * 52.0) * (PI / 180.0);
        points.push(at(a, 0.84 + wob(i)));
    }
    for i in (0..=n).rev() {
        let a = (-146.0 + f64::from(i) / f64::from(n) * 44.0) * (PI / 180.0);
        points.push(at(a, 0.76 + 0.05 * (f64::from(i) / f64::from(n) * PI).sin() + wob(i + 40)));
    }
    format!("M{}Z", points.join("L"))
}

pub fn specimen(t: T, course: &Course, grain: String) -> impl IntoView + use<> {
    let (technique, temp_c) = (course.technique, course.temp_c);
    let seed = hash_id(course.id);
    let s = |n: u32| seed.wrapping_add(n);
    let shape = specimen_shape(course.id, technique);
    let caviar = technique == Technique::Direct;
    let espuma = technique == Technique::Espuma;
    let px_per_mm = if caviar { 4.0 } else { R * 2.0 / f64::from(course.diameter_mm) };
    let bar_mm = scale_bar_mm(px_per_mm);
    let bar = f64::from(bar_mm) * px_per_mm;
    let frozen = technique == Technique::FrozenReverse;
    let tube_h = TUBE_BOTTOM - TUBE_TOP;
    let mercury_top = TUBE_BOTTOM - mercury_level(temp_c) * tube_h;
    let gid = format!("sp-{}", course.id);
    let core_fill = format!("url(#{gid}-core)");

    let skin = lobed_path(seed, 0.0, 0.0, R, 0.0, 160, 1.0, 1.0);
    let core = lobed_path(seed ^ 0x5bd1, 0.0, 0.0, R - 4.0, 0.0, 140, 1.1, 1.0);
    let inner = lobed_path(s(14), 0.0, 0.0, R - 14.0, 0.0, 140, 1.4, 1.0);

    let frost = frozen.then(|| {
        let mut r = rng(seed ^ 0x2f1);
        let d: String = (0..16_u32)
            .map(|i| {
                let x = 20.0 + r.next() * (VB_W - 40.0);
                let y = 20.0 + r.next() * (VB_H - 60.0);
                let size = 7.0 + r.next() * 14.0;
                (0..3_u32)
                    .map(|k| {
                        let a = (f64::from(k) * 60.0 + r.next() * 12.0) * PI / 180.0;
                        let (dx, dy) = (a.cos() * size, a.sin() * size);
                        line(s(i * 31 + k), x - dx, y - dy, x + dx, y + dy, 1.2)
                    })
                    .collect::<String>()
            })
            .collect();
        view! { <path class="rp-frost" d=d fill="none" stroke="var(--p-accent)" stroke-width="1"></path> }
    });

    let ticks: Vec<_> = (-2..=7)
        .map(|k| {
            let c: i32 = k * 10;
            let y = TUBE_BOTTOM - mercury_level(c) * tube_h;
            let major = c % 20 == 0;
            let len = if major { 12.0 } else { 7.0 };
            let d = line(seed.wrapping_add((600 + c) as u32), TUBE_X + 12.0, y, TUBE_X + 12.0 + len, y, 0.9);
            let chip = major.then(|| {
                let d = lump_path(TUBE_X + 37.0, y, 13.0, seed.wrapping_add((700 + c) as u32), 9, 0.18);
                view! { <path d=d fill="var(--p-bg)"></path> }
            });
            let label = major.then(|| {
                view! {
                    <text x=TUBE_X + 28.0 y=y + 4.0 font-size="11" fill="var(--p-muted)" font-family="var(--p-mono)">{c}</text>
                }
            });
            view! {
                <g>
                    <path d=d stroke="var(--p-ink)" stroke-width="1" fill="none"></path>
                    {chip}
                    {label}
                </g>
            }
        })
        .collect();

    let thermo = view! {
        <g class="rp-thermo" aria-hidden="true">
            <path d=tube_path(s(15), 14.0, tube_h) transform=format!("translate({TUBE_X} {TUBE_TOP})") fill="none"
                stroke="var(--p-ink)" stroke-width="1.5"></path>
            <path d=lobed_path(s(16), TUBE_X, TUBE_BOTTOM + 15.0, 16.0, 0.0, 72, 3.6, 1.12) fill="var(--c-hot1)"
                stroke="var(--p-ink)" stroke-width="1.5"></path>
            <path class="rp-mercury" d=tube_path(s(17), 6.0, TUBE_BOTTOM - mercury_top + 4.0)
                transform=format!("translate({TUBE_X} {mercury_top})") fill="var(--c-hot1)"></path>
            {ticks}
            <path d=line(s(18), TUBE_X - 20.0, mercury_top, TUBE_X + 20.0, mercury_top, 1.5) stroke="var(--c-hot1)"
                stroke-width="1.5" stroke-dasharray="3 3" fill="none"></path>
            <path d=blob(s(23), TUBE_X, TUBE_TOP - 18.0, 14.0, 96, 0.1, 0.02, 2.1) fill="var(--p-bg)"></path>
            <text x=TUBE_X y=TUBE_TOP - 14.0 text-anchor="middle" font-size="12" fill="var(--p-ink)"
                font-family="var(--p-mono)">
                {format!("{temp_c} °C")}
            </text>
        </g>
    };

    let body = if caviar {
        view! {
            <g>
                <path d=blob(s(11), 0.0, 72.0, 26.0, 110, 0.22, 0.05, 5.0) fill="var(--p-muted)" opacity="0.5"></path>
                <path d=line(s(12), 118.0, 64.0, 206.0, 68.0, 6.0) stroke="var(--p-muted)" stroke-width="6"
                    stroke-linecap="round" fill="none" opacity="0.5"></path>
                <path d=line(s(13), -130.0, 62.0, 130.0, 62.0, 7.0) stroke="var(--p-ink)" stroke-width="1.5"
                    fill="none"></path>
                <g transform="translate(0 60) scale(1.6)">
                    <path class="rp-heap" d=lumps_path(&shape.discs, 1.0, seed, 0.0) fill=core_fill.clone()
                        stroke="var(--p-bg)" stroke-width="0.3"></path>
                    <path d=lump_path(-40.0, 20.0, 6.0, s(22), 9, 0.3) fill="#fff" opacity="0.5"></path>
                </g>
            </g>
        }
        .into_any()
    } else {
        let hollow = matches!(technique, Technique::Espuma | Technique::FluidGel | Technique::Aerogel);
        let core = (!hollow).then(|| {
            view! { <path class="rp-core" d=core fill=core_fill.clone() opacity=if frozen { "0.55" } else { "1" }></path> }
        });
        let grain = (!espuma).then(|| {
            view! {
                <image class="rp-grain" href=grain x=-R y=-R width=R * 2.0 height=R * 2.0
                    preserveAspectRatio="xMidYMid slice" clip-path=format!("url(#{gid}-grain)") opacity="0.5"
                    style="mix-blend-mode:multiply" aria-hidden="true"></image>
            }
        });
        let discs = (!shape.discs.is_empty()).then(|| {
            let d = lumps_path(&shape.discs, R, seed, 0.0);
            if espuma {
                view! { <path d=d fill="var(--p-ink)" fill-opacity="0.1" stroke="var(--p-accent)" stroke-width="1.2"></path> }
                    .into_any()
            } else {
                view! { <path d=d fill=core_fill.clone() stroke="var(--p-bg)" stroke-width="1"></path> }.into_any()
            }
        });
        let dots = (!shape.dots.is_empty()).then(|| {
            let d = lumps_path(&shape.dots, R, s(3), 0.9);
            view! { <path d=d fill="var(--p-ink)" fill-opacity="0.82"></path> }
        });
        let needles = (!shape.needles.is_empty()).then(|| {
            let d: String = shape
                .needles
                .iter()
                .enumerate()
                .map(|(i, &(x1, y1, x2, y2))| line(s(400 + i as u32), x1 * R, y1 * R, x2 * R, y2 * R, 1.5))
                .collect();
            view! {
                <path d=d stroke="var(--p-ink)" stroke-width="1.4" stroke-linecap="round" fill="none" opacity="0.8"></path>
            }
        });
        let outline = if espuma {
            view! { <path d=skin fill="none" stroke="var(--p-muted)" stroke-width="1" stroke-dasharray="2 6"></path> }
                .into_any()
        } else {
            view! {
                <path class="rp-skin" d=skin fill="none" stroke="var(--p-ink)"
                    stroke-width=if technique == Technique::Reverse { "5" } else { "3" } pathLength="100"
                    stroke-dasharray="100 0" transform="rotate(-62)"></path>
            }
            .into_any()
        };
        let ring = (technique == Technique::Reverse).then(|| {
            view! { <path d=inner.clone() fill="none" stroke="var(--p-bg)" stroke-width="1" opacity="0.5"></path> }
        });
        view! {
            <g class="rp-breath">
                {core}
                {grain}
                {discs}
                {dots}
                {needles}
                {outline}
                {ring}
                <path d=highlight(R, seed) fill="#fff" fill-opacity="0.5"></path>
            </g>
        }
        .into_any()
    };

    let puddle = blob(s(9), 0.0, if caviar { 150.0 } else { R + 22.0 }, 17.0, 110, 0.3, 0.06, R * 0.95 / 17.0);
    let ruler = [
        line(s(19), 0.0, 5.0, bar, 5.0, 1.2),
        line(s(20), 0.0, 0.0, 0.0, 10.0, 0.8),
        line(s(21), bar, 0.0, bar, 10.0, 0.8),
    ]
    .concat();

    view! {
        <svg class="rp-specimen" viewBox=format!("0 0 {VB_W} {VB_H}") role="img" data-bitten="false" data-tier="still"
            aria-label=t.s("course.stageLabel", "The sphere drawn to scale, with a thermometer and a scale bar")
            data-seed=seed>
            <defs>
                <radialGradient id=format!("{gid}-core") cx="38%" cy="32%" r="80%">
                    <stop offset="0" style="stop-color:color-mix(in oklab, var(--p-accent) 50%, white)"></stop>
                    <stop offset="0.5" style="stop-color:var(--p-accent)"></stop>
                    <stop offset="1" style="stop-color:color-mix(in oklab, var(--p-accent) 50%, var(--c-hot2))"></stop>
                </radialGradient>
                <clipPath id=format!("{gid}-grain")><path d=inner></path></clipPath>
            </defs>

            {frost}
            {thermo}

            <g class="rp-sp" transform=format!("translate({CX} {CY})")>
                <path class="rp-puddle" d=puddle fill="var(--p-accent)"></path>
                <g class="rp-sp-body">{body}</g>
            </g>

            <g class="rp-scalebar" transform=format!("translate({} {})", CX - bar / 2.0, VB_H - 34.0)>
                <path d=blob(s(24), bar / 2.0, 12.0, 16.0, 96, 0.1, 0.02, f64::max(2.2, bar / 26.0)) fill="var(--p-bg)"></path>
                <path d=ruler stroke="var(--p-ink)" stroke-width="1.5" fill="none"></path>
                <text x=bar / 2.0 y="26" text-anchor="middle" font-size="12" fill="var(--p-ink)" font-family="var(--p-mono)">
                    {format!("{bar_mm} mm")}
                </text>
            </g>
        </svg>
    }
}
