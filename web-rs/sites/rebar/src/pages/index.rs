//! `/rebar-rutabaga`: `HomePage.tsx` as React's server draws it (the still composition). `browser/index.rs` adds the
//! boil, the stretch, the almanac's clock and the live hall.

mod data;

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{Locale, T, use_t};
use site_ui::pages::{Answers, Drawn, Head, drawn};

use crate::data::home_almanac::{Tonight, body_km, cousin_of, daylight_at, moon_at, season_at, tonight_at};
use crate::data::hours::{Closure, DOORS_MIN, SEATING_START_MIN, Ymd, clock_text, day_of_week, stockholm_now};
use crate::data::intl;
use crate::data::menu::{COURSES, MENU_PRICE_SEK};
use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Ribbon, Scribble, Splat, Star, Wobble, arrow_path, blob_path, bolt_path,
    jitter_polygon_css, js_round, num, polygon_css, ribbon_path, rng, scribble_path, splat_css, starburst_css,
    tape_css, wobble_line,
};
use crate::shell::{framed, kronor, now_ms};
use data::*;

const NS: &str = "c-rebar-rutabaga";
const DIR: &str = "/rebar-rutabaga/collage/index";
/// One millimetre as a CSS pixel count (the 96 dpi reference pixel).
const PX_PER_MM: f64 = 3.78;

const TITLE: &str = "Rebar & Rutabaga | Nine spherified courses in a Göteborg rebar foundry";
const DESCRIPTION: &str = "Molecular gastronomy in a decommissioned 1963 rebar foundry. Nine courses, every one a sphere, under twenty-four bulbs at nine per cent. Two stars.";

/* ── clips ── */

fn poly(seed: u32, roughness: f64, spikes: f64) -> String {
    polygon_css(Poly { seed, roughness, spikes, ..Default::default() })
}

fn jitter(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, ..Default::default() })
}

fn clip(path: String) -> String {
    format!("clip-path:{path}")
}

/* ── pictures ── */

/// Where a placed layer sits: inline start, block start and width, with optional phone values; empty is not set.
#[derive(Clone, Copy)]
struct Place {
    x: &'static str,
    y: &'static str,
    w: &'static str,
    h: &'static str,
    xm: &'static str,
    ym: &'static str,
    wm: &'static str,
    hm: &'static str,
    r: Option<i32>,
    z: Option<i32>,
}

const AT: Place = Place { x: "", y: "", w: "", h: "", xm: "", ym: "", wm: "", hm: "", r: None, z: None };

impl Place {
    /// The custom properties the CSS reads; `lie` replaces the phone's shift and width.
    fn style(self, lie: Option<(String, String)>) -> String {
        let (xm, wm) = match lie {
            Some((xm, wm)) => (xm, wm),
            None => (self.xm.to_string(), self.wm.to_string()),
        };
        let mut out = format!("--x:{};--y:{};--w:{}", self.x, self.y, self.w);
        for (name, value) in [("--h", self.h), ("--xm", &xm), ("--ym", self.ym), ("--wm", &wm), ("--hm", self.hm)] {
            if !value.is_empty() {
                out.push_str(&format!(";{name}:{value}"));
            }
        }
        if let Some(r) = self.r {
            out.push_str(&format!(";--tilt:{r}deg"));
        }
        if let Some(z) = self.z {
            out.push_str(&format!(";--z:{z}"));
        }
        out
    }
}

/// A decorative cut-out: a parallax layer, an orbit inside it, the picture masked by a blob unless it is a cut-out.
struct Cut {
    pic: &'static Pic,
    class_name: String,
    seed: u32,
    depth: u32,
    sizes: &'static str,
    eager: bool,
    rough: f64,
    place: Option<Place>,
}

const fn layer(pic: &'static Pic, seed: u32, depth: u32, sizes: &'static str) -> Cut {
    Cut { pic, class_name: String::new(), seed, depth, sizes, eager: false, rough: 0.16, place: None }
}

impl Cut {
    fn class(mut self, class_name: impl Into<String>) -> Self {
        self.class_name = class_name.into();
        self
    }
    fn eager(mut self) -> Self {
        self.eager = true;
        self
    }
    fn rough(mut self, rough: f64) -> Self {
        self.rough = rough;
        self
    }
    fn place(mut self, place: Place) -> Self {
        self.place = Some(place);
        self
    }

    fn view(self) -> AnyView {
        let Cut { pic, class_name, seed, depth, sizes, eager, rough, place } = self;
        let style = (!pic.cut).then(|| clip(poly(seed, rough, 0.035)));
        let placed = if place.is_some() { "ix-sp " } else { "" };
        view! {
            <span
                class=format!("ix-cut ix-d{depth} {placed}{class_name}")
                aria-hidden="true"
                style=place.map(|p| p.style(None))
            >
                <span class="ix-orbit">
                    <img
                        src=src_of(pic, pic.widths[0])
                        srcset=srcset_of(pic)
                        sizes=(pic.widths.len() > 1).then_some(sizes)
                        width=pic.w
                        height=pic.h
                        alt=""
                        loading=if eager { "eager" } else { "lazy" }
                        decoding="async"
                        style=style
                    />
                </span>
            </span>
        }
        .into_any()
    }
}

const SIZES_GROUND: &str = "(min-width: 900px) 70vw, 120vw";
const SIZES_HALF: &str = "(min-width: 900px) 50vw, 120vw";

/// A ground: a large toned picture under a section, torn at its edges. Its tilt and phone shift come from its seed.
fn ground(pic: &'static Pic, seed: u32, place: Place) -> AnyView {
    ground_as(pic, seed, place, false, SIZES_GROUND)
}

fn ground_as(pic: &'static Pic, seed: u32, place: Place, eager: bool, sizes: &'static str) -> AnyView {
    let mut g = rng(seed.wrapping_mul(7919).wrapping_add(13));
    let sign = if g.next() < 0.5 { -1.0 } else { 1.0 };
    let tilt = sign * (2.0 + g.next() * 1.6);
    let tilt_m = -sign * (1.6 + g.next() * 0.8);
    let wm: f64 = (if place.wm.is_empty() { place.w } else { place.wm }).trim_end_matches('%').parse().unwrap_or(0.0);
    let lie = (wm >= 100.0).then(|| {
        let w = wm.max(128.0 + g.next() * 20.0);
        let over = w - 100.0;
        (format!("{:.1}%", -over * (0.25 + g.next() * 0.5)), format!("{w:.1}%"))
    });
    let style = format!("{};--gt:{tilt:.2}deg;--gtm:{tilt_m:.2}deg;{}", place.style(lie), clip(jitter(seed, 5.0, 24)));
    view! {
        <span class="ix-ground ix-sp" aria-hidden="true" style=style>
            <img
                src=src_of(pic, pic.widths[0])
                srcset=srcset_of(pic)
                sizes=sizes
                width=pic.w
                height=pic.h
                alt=""
                loading=if eager { "eager" } else { "lazy" }
                decoding="async"
            />
        </span>
    }
    .into_any()
}

/// A middle picture in the flow, between two pieces of text.
fn inset(pic: &'static Pic, seed: u32, class_name: &str, sizes: &'static str) -> AnyView {
    let style = (!pic.cut).then(|| clip(poly(seed, 0.17, 0.04)));
    view! {
        <span class=format!("ix-inset {class_name}") aria-hidden="true">
            <img
                src=src_of(pic, pic.widths[0])
                srcset=srcset_of(pic)
                sizes=sizes
                width=pic.w
                height=pic.h
                alt=""
                loading="lazy"
                decoding="async"
                style=style
            />
        </span>
    }
    .into_any()
}

#[derive(Clone, Copy)]
enum Kind {
    Star,
    Splat,
    Bolt,
    Ribbon,
    Scribble,
    Arrow,
}

/// A shape from the organic families.
fn shape(kind: Kind, seed: u32, ink: &str, place: Place) -> AnyView {
    let name = match kind {
        Kind::Star => "star",
        Kind::Splat => "splat",
        Kind::Bolt => "bolt",
        Kind::Ribbon => "ribbon",
        Kind::Scribble => "scribble",
        Kind::Arrow => "arrow",
    };
    let class_name = format!("ix-shape ix-sp ix-k-{ink} ix-sh-{name} ");
    let d = match kind {
        Kind::Star | Kind::Splat => {
            let path = if matches!(kind, Kind::Star) {
                starburst_css(Star {
                    seed,
                    rays: 11 + (seed % 7) as usize,
                    inner: 0.5 + f64::from(seed % 3) * 0.08,
                    ..Default::default()
                })
            } else {
                splat_css(Splat { seed, fingers: 6 + (seed % 4) as usize, ..Default::default() })
            };
            let style = format!("{};{}", place.style(None), clip(path));
            return view! { <span class=class_name aria-hidden="true" style=style></span> }.into_any();
        }
        Kind::Bolt => bolt_path(Bolt { seed, x1: 50.0, y1: 2.0, x2: 50.0, y2: 98.0, w: 22.0, teeth: 4 }),
        Kind::Ribbon => ribbon_path(Ribbon {
            seed,
            x1: 2.0,
            y1: 50.0,
            x2: 98.0,
            y2: 50.0,
            w: 16.0,
            amp: Some(18.0),
            ..Default::default()
        }),
        Kind::Arrow => arrow_path(Arrow { seed, x1: 6.0, y1: 80.0, x2: 94.0, y2: 24.0, w: 7.0, head: 3.0 }),
        Kind::Scribble => scribble_path(Scribble { seed, x: 4.0, y: 8.0, w: 92.0, h: 84.0, loops: 7 }),
    };
    view! {
        <svg
            class=class_name
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            aria-hidden="true"
            focusable="false"
            style=place.style(None)
        >
            <path d=d></path>
        </svg>
    }
    .into_any()
}

/// A strip of torn tape across a slip's edge.
fn tape(seed: u32, ink: &str, at: &str) -> impl IntoView + use<> {
    let turn = f64::from(seed % 13) - 6.0;
    let style = format!("{};rotate:{}deg", clip(tape_css(seed)), turn * 1.4);
    view! { <span class=format!("ix-tape ix-tape-{at} ix-k-{ink}") aria-hidden="true" style=style></span> }
}

/// Steps along a straight edge with a little wander.
fn wander(r: &mut crate::organic::Rng, from: (f64, f64), to: (f64, f64), n: u32, amp: f64, out: &mut Vec<String>) {
    for k in 0..n {
        let f = f64::from(k) / f64::from(n);
        let x = from.0 + (to.0 - from.0) * f + if k > 0 { (r.next() - 0.5) * amp } else { 0.0 };
        let y = from.1 + (to.1 - from.1) * f + if k > 0 { (r.next() - 0.5) * amp } else { 0.0 };
        out.push(format!("{x:.1}% {y:.1}%"));
    }
}

fn polygon(points: &[String]) -> String {
    format!("polygon({})", points.join(", "))
}

/// A luggage tag: a torn box with a clipped point at the inline start.
fn tag_css(seed: u32) -> String {
    let r = &mut rng(seed);
    let mut pts = Vec::new();
    wander(r, (16.0, 0.0), (100.0, 0.0), 10, 2.4, &mut pts);
    wander(r, (100.0, 0.0), (100.0, 100.0), 5, 2.4, &mut pts);
    wander(r, (100.0, 100.0), (16.0, 100.0), 10, 2.4, &mut pts);
    wander(r, (16.0, 100.0), (0.0, 50.0), 4, 2.0, &mut pts);
    wander(r, (0.0, 50.0), (16.0, 0.0), 4, 2.0, &mut pts);
    polygon(&pts)
}

/// A speech balloon's tail: a lumpy wedge.
fn tail_css(seed: u32) -> String {
    let r = &mut rng(seed);
    let mut pts = Vec::new();
    wander(r, (0.0, 0.0), (100.0, 0.0), 5, 4.0, &mut pts);
    wander(r, (100.0, 0.0), (12.0, 100.0), 7, 5.0, &mut pts);
    wander(r, (12.0, 100.0), (0.0, 0.0), 6, 4.0, &mut pts);
    polygon(&pts)
}

/// A line of text set on a wobbling arc; the words are given to readers by the caller.
fn curved(id: &'static str, text: &'static str, seed: u32) -> impl IntoView {
    let mut r = rng(seed);
    let mut d = String::from("M 8 92");
    for i in 1..=96 {
        let i = f64::from(i);
        let x = 8.0 + i * 6.2;
        let y =
            92.0 - ((i / 96.0) * std::f64::consts::PI).sin() * 54.0 + (i * 0.11).sin() * 5.0 + (r.next() - 0.5) * 0.8;
        d.push_str(&format!(" L {x:.1} {y:.1}"));
    }
    let size = 48.0_f64.min(js_round(1150.0 / 12.0_f64.max(text.chars().count() as f64)));
    view! {
        <svg class="ix-curved" viewBox="0 0 612 112" aria-hidden="true" focusable="false">
            <path id=id d=d fill="none"></path>
            <text style=format!("font-size:{size}px")>
                <textPath href=format!("#{id}") startOffset="50%" text-anchor="middle">{text}</textPath>
            </text>
        </svg>
    }
}

fn wobble(seed: u32, a: (f64, f64), b: (f64, f64), amp: f64, step: Option<f64>) -> String {
    wobble_line(Wobble { seed, x1: a.0, y1: a.1, x2: b.0, y2: b.1, amp: Some(amp), step, ..Default::default() })
}

/// A rubber stamp's frame: four wobbling strokes, doubled.
fn stamp_frame(seed: u32) -> impl IntoView {
    let strokes = [
        ((2.0, 3.0), (98.0, 2.0)),
        ((98.0, 2.0), (97.0, 97.0)),
        ((97.0, 97.0), (3.0, 98.0)),
        ((3.0, 98.0), (2.0, 3.0)),
        ((5.0, 7.0), (95.0, 6.0)),
        ((95.0, 6.0), (94.0, 93.0)),
        ((94.0, 93.0), (6.0, 94.0)),
        ((6.0, 94.0), (5.0, 7.0)),
    ];
    let d: String = strokes.iter().zip(1..).map(|(&(a, b), k)| wobble(seed + k, a, b, 0.9, Some(4.0))).collect();
    view! {
        <svg class="ix-stamp-frame" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d=d></path>
        </svg>
    }
}

/// Ransom-note words, each cut from a different sheet. The sentence is given whole to readers.
fn ransom(text: &str, seed: u32) -> impl IntoView + use<> {
    let mut r = rng(seed);
    let words = text
        .split_whitespace()
        .enumerate()
        .map(|(i, word)| {
            let turn = (r.next() * 2.0 - 1.0) * 5.0;
            let style = format!("rotate:{turn:.1}deg;{}", clip(jitter(seed + i as u32, 5.0, 15)));
            view! { <span class=format!("ix-rw ix-rw{}", i % 6) style=style>{word.to_string()}</span> }
        })
        .collect_view();
    view! { <span class="ix-ransom" aria-hidden="true" dir="auto">{words}</span> }
}

/// A flat colour field with a torn outline and a paper scan in it, for text to sit on.
struct Field {
    seed: u32,
    tone: &'static str,
    class_name: &'static str,
    clip: Option<String>,
    paper: Option<u32>,
}

fn field(seed: u32, tone: &'static str, class_name: &'static str) -> Field {
    Field { seed, tone, class_name, clip: None, paper: None }
}

impl Field {
    fn classes(&self) -> String {
        let paper = self.paper.unwrap_or(self.seed % 4);
        format!("ix-field ix-t-{} ix-pp{paper} {}", self.tone, self.class_name)
    }

    fn back(&self) -> AnyView {
        let path = self.clip.clone().unwrap_or_else(|| jitter(self.seed, 2.2, 22));
        view! { <span class="ix-field-bg" aria-hidden="true" style=clip(path)></span> }.into_any()
    }

    fn div(self, children: impl IntoView + 'static) -> AnyView {
        view! { <div class=self.classes()>{self.back()}{children}</div> }.into_any()
    }
}

/// A footnote mark: a superscript link.
fn note_mark(t: T, n: u32) -> impl IntoView + use<> {
    let label = t.with("home.noteLabel", "Note {{n}}", &[("n", &n)]).into_owned();
    view! { <sup class="ix-mark"><a href=format!("#rp-note-{n}") aria-label=label>{n}</a></sup> }
}

/// A hand-drawn underline under a standalone link.
fn squiggle(seed: u32) -> impl IntoView {
    view! {
        <svg class="ix-squiggle" viewBox="0 0 200 10" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d=wobble_line(Wobble { seed, x1: 2.0, y1: 5.0, x2: 198.0, y2: 5.0, amp: Some(3.2), ..Default::default() })></path>
        </svg>
    }
}

/// A torn edge in the previous section's colour, hanging over the top of this one.
fn lip(seed: u32, tone: &str) -> impl IntoView + use<> {
    let mut r = rng(seed);
    let mut pts = vec!["0% 0%".to_string(), "100% 0%".to_string()];
    let n = 40;
    for k in 0..n {
        let x = 100.0 - f64::from(k) * 100.0 / f64::from(n - 1)
            + if k > 0 && k < n - 1 { (r.next() - 0.5) * 1.6 } else { 0.0 };
        let tongue = if r.next() < 0.14 { 22.0 + r.next() * 18.0 } else { 0.0 };
        let y = 100.0_f64.min(30.0 + r.next() * 34.0 + tongue);
        pts.push(format!("{x:.1}% {y:.1}%"));
    }
    let style = format!("{};--lip:var(--ix-{tone})", clip(polygon(&pts)));
    view! { <span class="ix-lip" aria-hidden="true" style=style></span> }
}

/// A section's torn top edge, in pixels, as its `clip-path`.
fn torn_top(seed: u32) -> String {
    let mut r = rng(seed);
    let mut pts = Vec::new();
    let n = 56;
    for k in 0..n {
        let x = f64::from(k) * 100.0 / f64::from(n - 1) + if k > 0 && k < n - 1 { (r.next() - 0.5) * 1.2 } else { 0.0 };
        let tongue = if r.next() < 0.12 { 10.0 + r.next() * 14.0 } else { 0.0 };
        pts.push(format!("{x:.1}% {}px", num(2.0 + r.next() * 26.0 + tongue, 1.0)));
    }
    pts.push("100% 100%".to_string());
    pts.push("0% 100%".to_string());
    clip(polygon(&pts))
}

/* ── the blobs ── */

const PAPERS: [&str; 4] = ["paper-blank", "paper-sketch", "paper-letter", "paper-news"];

/// A blob drawn in a 100 by 100 box. `data-blob` is what the script boils it from: seed, r, rough, spikes, speed.
struct Lump {
    id: String,
    seed: u32,
    r: f64,
    rough: f64,
    spikes: f64,
    speed: f64,
    class_name: String,
    edge: bool,
    light: bool,
}

fn lump(id: impl Into<String>, seed: u32, class_name: impl Into<String>) -> Lump {
    Lump {
        id: id.into(),
        seed,
        r: 44.0,
        rough: 0.2,
        spikes: 0.04,
        speed: 0.05,
        class_name: class_name.into(),
        edge: false,
        light: false,
    }
}

impl Lump {
    fn form(mut self, rough: f64, spikes: f64) -> Self {
        self.rough = rough;
        self.spikes = spikes;
        self
    }
    fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }
    fn r(mut self, r: f64) -> Self {
        self.r = r;
        self
    }

    fn view(self) -> AnyView {
        let Lump { id, seed, r, rough, spikes, speed, class_name, edge, light } = self;
        let d = blob_path(Blob { seed, cx: 50.0, cy: 50.0, r, roughness: rough, spikes, ..Default::default() });
        let data = format!("{seed} {r} {rough} {spikes} {speed}");
        let clip_id = format!("ix-clip-{id}");
        let tone = if light { "light" } else { "dark" };
        let edge = edge.then(|| view! { <path class="ix-blob-edge" data-blob=data.clone() d=d.clone()></path> });
        view! {
            <svg class=class_name viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                <defs>
                    <clipPath id=clip_id.clone()>
                        <path data-blob=data d=d></path>
                    </clipPath>
                </defs>
                <g clip-path=format!("url(#{clip_id})")>
                    <path class="ix-blob-fill" d="M-5 -5 L105 -5 L105 105 L-5 105 Z"></path>
                    <image
                        class=format!("ix-blob-paper{}", if light { " ix-blob-paper-light" } else { "" })
                        href=format!("{DIR}/{}-{tone}-480.webp", PAPERS[(seed % 4) as usize])
                        x="0"
                        y="0"
                        width="100"
                        height="100"
                        preserveAspectRatio="none"
                    ></image>
                </g>
                {edge}
            </svg>
        }
        .into_any()
    }
}

/// A hanging course's sphere: a boiling body with a still shine.
fn sphere_skin(i: u32) -> impl IntoView {
    let seed = 900 + i;
    let body =
        blob_path(Blob { seed, cx: 50.0, cy: 50.0, r: 50.0, roughness: 0.16, spikes: 0.04, ..Default::default() });
    let shine = blob_path(Blob {
        seed: 950 + i,
        cx: 34.0,
        cy: 30.0,
        r: 11.0,
        roughness: 0.3,
        spikes: 0.05,
        ..Default::default()
    });
    view! {
        <svg viewBox="0 0 100 100" focusable="false">
            <path class="ix-sphere-body" data-blob=format!("{seed} 50 0.16 0.04 0.12") d=body></path>
            <path class="ix-sphere-shine" d=shine></path>
        </svg>
    }
}

/* ── the title ── */

/// The title's letters, each with its own scatter.
fn letters(seed: u32, class_name: &str) -> impl IntoView + use<> {
    let mut r = rng(seed);
    let mut k = 0;
    let words = "Rebar & Rutabaga"
        .split(' ')
        .map(|word| {
            let chars = word
                .chars()
                .map(|ch| {
                    let dx = num((r.next() * 2.0 - 1.0) * 46.0, 1.0);
                    let dy = num((r.next() * 2.0 - 1.0) * 60.0 + 10.0, 1.0);
                    let turn = num((r.next() * 2.0 - 1.0) * 540.0, 1.0);
                    let scale = 0.4 + r.next() * 1.8;
                    let delay = -r.next() * 4.0;
                    let tone = k % 4;
                    k += 1;
                    let style = format!(
                        "--dx:{dx}vw;--dy:{dy}vh;--rot:{turn}deg;--sc:{scale:.2};--wd:{delay:.2}s;--tone:{tone}"
                    );
                    view! {
                        <span class=format!("ix-l ix-l{tone}") style=style>
                            <span class="ix-l-in">{ch.to_string()}</span>
                        </span>
                    }
                })
                .collect_view();
            view! { <span class="ix-word">{chars}</span> }
        })
        .collect_view();
    view! { <span class=class_name.to_string() aria-hidden="true" dir="ltr">{words}</span> }
}

/* ── the scene ── */

fn scene(t: T) -> AnyView {
    let hole = polygon_css(Poly { seed: 1963, roughness: 0.2, spikes: 0.05, points: 150, ..Default::default() });
    let kicker = field(3, "chart", "ix-kicker-field")
        .div(view! { <p class="rp-kicker ix-kicker">{t.s("home.kicker", "Göteborg · since 2021")}</p> });
    let title = field(5, "cobalt", "ix-title-field").div(view! {
        <h1 class="rp-h1 ix-h1" id="rp-hero-title">
            <span class="ix-sr"><span>"Rebar"</span>" "<span class="rp-amp">"&"</span>" "<span>"Rutabaga"</span></span>
            {letters(21, "ix-letters ix-letters-hero")}
        </h1>
    });
    let lede = field(7, "pink", "ix-lede-field").div(view! {
        <p class="rp-scene-lede ix-lede">
            {t.s(
                "home.lede",
                "Nine courses, every one of them a sphere, served on blackened steel in a rebar foundry that closed in 1998. Twenty-four bulbs at nine per cent. One candle per table.",
            )}
            {note_mark(t, 8)}
            {note_mark(t, 2)}
        </p>
    });
    let caption = field(9, "paper", "ix-caption-field").div(view! {
        <p class="rp-caption ix-caption">
            {t.s(
                "home.hallCaption",
                "A fabrication hall with an overhead crane, standing in for ours. Ours has the same rail and fewer bulbs.",
            )}
        </p>
    });
    view! {
        <section class="rp-scene ix-scene" aria-labelledby="rp-hero-title">
            {ground_as(&G_BOATS, 1701, Place { x: "-6%", y: "-3%", w: "60%", h: "74%", xm: "-10%", ym: "38%", wm: "120%", hm: "40%", ..AT }, true, SIZES_GROUND)}
            {ground(&PLANTSPEC, 1702, Place { x: "-6%", y: "62%", w: "74%", h: "44%", xm: "-8%", ym: "74%", wm: "116%", hm: "30%", ..AT })}
            {lump("scene-a", 41, "ix-bg ix-bg-scene-a").form(0.3, 0.06).view()}
            {lump("scene-b", 77, "ix-bg ix-bg-scene-b").form(0.26, 0.08).speed(0.08).view()}
            {layer(&WAVE, 11, 1, "(min-width: 900px) 60vw, 120vw").class("ix-c-wave").eager().rough(0.22).view()}
            {layer(&BESSEMER, 12, 4, "(min-width: 900px) 22vw, 44vw").class("ix-c-bessemer").eager().view()}
            <div class="ix-hole">
                {lump("rim", 1998, "ix-rim ix-stretch").r(47.0).form(0.22, 0.07).speed(0.06).view()}
                <div
                    class="rp-hall"
                    style=clip(hole)
                    data-hall-label=t.s("home.hallLabel", "The hall, lit by one candle. Arrow keys turn the view.")
                >
                    <img
                        class="rp-hall-still"
                        src="/images/rebar-rutabaga/hall-1600.webp"
                        width="1600"
                        height="900"
                        alt=""
                        fetchpriority="high"
                        decoding="async"
                    />
                    <div class="rp-hall-pool" aria-hidden="true"></div>
                </div>
            </div>
            {layer(&NAVET, 13, 5, "160px").class("ix-c-navet").eager().view()}
            {layer(&EYE_RING, 14, 6, "140px").class("ix-c-eye").eager().view()}
            {layer(&LADYBIRD, 15, 3, "180px").class("ix-c-ladybird").eager().view()}
            {layer(&HANDS, 16, 4, "160px").place(Place { x: "44%", y: "70%", w: "clamp(90px, 10vw, 150px)", xm: "62%", ym: "58%", r: Some(-8), z: Some(2), ..AT }).view()}
            {shape(Kind::Star, 1703, "sky", Place { x: "30%", y: "40%", w: "clamp(90px, 11vw, 170px)", h: "clamp(90px, 11vw, 170px)", xm: "70%", ym: "30%", z: Some(1), ..AT })}
            {shape(Kind::Bolt, 1704, "violet", Place { x: "2%", y: "30%", w: "clamp(40px, 4vw, 64px)", h: "clamp(140px, 22vw, 300px)", xm: "86%", ym: "64%", ..AT })}
            <div class="rp-scene-text ix-scene-text">{kicker}{title}{lede}</div>
            <div class="rp-scene-foot ix-scene-foot">
                <ul class="rp-readouts ix-readouts">
                    <li class="ix-chip ix-chip-a">
                        <span class="ix-chip-bg" aria-hidden="true" style=clip(poly(101, 0.16, 0.04))></span>
                        {t.s("hero.stars", "Two stars")}
                        {note_mark(t, 5)}
                    </li>
                    <li class="ix-chip ix-chip-b">
                        <span class="ix-chip-bg" aria-hidden="true" style=clip(poly(102, 0.16, 0.04))></span>
                        {t.s("hero.nights", "Wed – Sat")}
                        {note_mark(t, 6)}
                    </li>
                    <li class="ix-chip ix-chip-c ix-tag">
                        <span class="ix-chip-bg ix-tag-bg" aria-hidden="true" style=clip(tag_css(103))></span>
                        <span class="ix-tag-hole" aria-hidden="true" style=clip(poly(107, 0.2, 0.05))></span>
                        <bdi>{kronor(MENU_PRICE_SEK)}</bdi>
                        {note_mark(t, 7)}
                    </li>
                </ul>
                <div class="rp-scene-actions ix-actions">
                    <a href="/rebar-rutabaga/reservations" class="rp-btn rp-btn-solid ix-btn">
                        <span class="ix-btn-bg" aria-hidden="true" style=clip(poly(104, 0.15, 0.04))></span>
                        <span class="ix-btn-label">{t.s("home.ctaBook", "Reserve a table")}</span>
                    </a>
                    <a href="/rebar-rutabaga/menu" class="rp-textlink ix-link">
                        {t.s("home.ctaMenu", "Read the menu")}
                        {squiggle(105)}
                    </a>
                </div>
                {caption}
            </div>
        </section>
    }
    .into_any()
}

/* ── the ticker ── */

/// The rutabaga's names, each in its own language, never translated.
const NAMES: [(&str, &str); 10] = [
    ("kålrot", "sv"),
    ("rotabagge", "sv"),
    ("rabba", "sv"),
    ("kålroe", "da"),
    ("lanttu", "fi"),
    ("Steckrübe", "de"),
    ("swede", "en"),
    ("neep", "sco"),
    ("navet jaune", "fr"),
    ("rutabaga", "en"),
];

fn ticker(t: T) -> AnyView {
    let places = [
        t.s("home.max.tkSv", "Swedish and Norwegian"),
        t.s("home.max.tkVg", "Västergötland"),
        t.s("home.max.tkSk", "Skåne"),
        t.s("home.max.tkDa", "Danish"),
        t.s("home.max.tkFi", "Finnish"),
        t.s("home.max.tkDe", "German"),
        t.s("home.max.tkEn", "England"),
        t.s("home.max.tkSco", "Scotland"),
        t.s("home.max.tkQc", "Québec"),
        t.s("home.max.tkUs", "America"),
    ];
    let list = |hidden: bool| {
        let items = NAMES
            .iter()
            .zip(places)
            .enumerate()
            .map(|(i, (&(word, lang), place))| {
                view! {
                    <li class=format!("ix-tk ix-tk{}", i % 5)>
                        <span class="ix-tk-word" lang=lang>{word}</span>
                        " "
                        <span class="ix-tk-where">{place}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="ix-ticker-run" aria-hidden=hidden.then_some("true")>{items}</ul> }
    };
    view! {
        <div class="ix-ticker">
            <span class="ix-ticker-bg" aria-hidden="true" style=clip(jitter(31, 9.0, 60))></span>
            <div class="ix-ticker-track">{list(false)}{list(true)}</div>
        </div>
    }
    .into_any()
}

/* ── the almanac ── */

fn date_name(date: Ymd) -> String {
    intl::day_name_plain(Locale::current().code, day_of_week(date), date.d, date.m)
}

/// Every sentence the almanac can show, for the script to pick from as the clock moves.
fn almanac_words(t: T) -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "open",
            t.s("home.max.tonightOpen", "Open tonight. Doors at {{d1}} and {{d2}}, seatings at {{s1}} and {{s2}}."),
        ),
        ("before", t.s("home.max.phaseBefore", "The candles are not lit yet.")),
        ("doors-first", t.s("home.max.phaseDoors1", "The doors are open for the first seating.")),
        ("first", t.s("home.max.phaseFirst", "The first seating is at the table.")),
        ("doors-second", t.s("home.max.phaseDoors2", "The doors are open for the second seating.")),
        ("second", t.s("home.max.phaseSecond", "The second seating is at the table.")),
        ("done", t.s("home.max.phaseDone", "Both seatings are done. The candles are out.")),
        ("private", t.s("home.max.closedPrivate", "Tuesday. The hall is booked for private dining.")),
        ("winter-shut", t.s("home.max.closedWinter", "Shut for the winter break, 22 December to 7 January.")),
        ("july-shut", t.s("home.max.closedJuly", "Shut for July.")),
        ("midsummer-shut", t.s("home.max.closedMidsummer", "Shut for the week of midsummer.")),
        ("weekday-shut", t.s("home.max.closedWeekday", "Closed tonight. Sunday and Monday the hall is dark.")),
        ("next", t.s("home.max.nextDoors", "Next doors on {{next}} at {{d1}}.")),
        ("spring", t.s("home.max.spring", "Spring")),
        ("summer", t.s("home.max.summer", "Summer")),
        ("autumn", t.s("home.max.autumn", "Autumn")),
        ("winter", t.s("home.max.winter", "Winter")),
        ("march-equinox", t.s("home.max.marchEquinox", "the March equinox")),
        ("june-solstice", t.s("home.max.juneSolstice", "the June solstice")),
        ("september-equinox", t.s("home.max.septemberEquinox", "the September equinox")),
        ("december-solstice", t.s("home.max.decemberSolstice", "the December solstice")),
        ("season-today", t.s("home.max.seasonToday", "{{season}}, and {{next}} falls today.")),
        ("season-line", t.s("home.max.seasonLine", "{{season}}, {{days}} days to {{next}}.")),
        ("daylight-line", t.s("home.max.daylightLine", "{{h}} h {{m}} min of daylight today.")),
        ("daylight-more", t.s("home.max.daylightMore", "{{n}} min more than yesterday.")),
        ("daylight-less", t.s("home.max.daylightLess", "{{n}} min less than yesterday.")),
        ("daylight-same", t.s("home.max.daylightSame", "The same as yesterday, to the minute.")),
        ("new", t.s("home.max.moonNew", "new")),
        ("waxing-crescent", t.s("home.max.moonWaxCres", "a waxing crescent")),
        ("first-quarter", t.s("home.max.moonFirst", "at first quarter")),
        ("waxing-gibbous", t.s("home.max.moonWaxGib", "waxing gibbous")),
        ("full", t.s("home.max.moonFull", "full")),
        ("waning-gibbous", t.s("home.max.moonWanGib", "waning gibbous")),
        ("last-quarter", t.s("home.max.moonLast", "at last quarter")),
        ("waning-crescent", t.s("home.max.moonWanCres", "a waning crescent")),
        (
            "moon-line",
            t.s("home.max.moonLine", "About {{lit}} per cent lit, {{phase}}. It is the rutabaga’s cousin, below."),
        ),
    ]
}

fn filled(text: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(text.to_string(), |text, (name, value)| text.replace(&format!("{{{{{name}}}}}"), value))
}

struct Said {
    words: Vec<(&'static str, &'static str)>,
}

impl Said {
    fn get(&self, key: &str) -> &'static str {
        self.words.iter().find(|(name, _)| *name == key).map_or("", |(_, text)| text)
    }
}

fn tonight_line(said: &Said, now: i64) -> AnyView {
    let [d1, d2] = DOORS_MIN.map(clock_text);
    let [s1, s2] = SEATING_START_MIN.map(clock_text);
    let line = |glyph: &'static str, text: String| {
        view! { <p><span class="ix-glyph" aria-hidden="true">{glyph}" "</span>{text}</p> }.into_any()
    };
    let closed = |why: &str, next: Ymd| {
        let next = date_name(next);
        line("◇", format!("{why} {}", filled(said.get("next"), &[("next", &next), ("d1", &d1)])))
    };
    match tonight_at(now) {
        Tonight::Service(phase) => {
            let head = filled(said.get("open"), &[("d1", &d1), ("d2", &d2), ("s1", &s1), ("s2", &s2)]);
            line("◆", format!("{head} {}", said.get(phase)))
        }
        Tonight::Private(next) => closed(said.get("private"), next),
        Tonight::Closed(reason, next) => {
            let why = match reason {
                Some(Closure::Winter) => "winter-shut",
                Some(Closure::July) => "july-shut",
                Some(Closure::Midsummer) => "midsummer-shut",
                None => "weekday-shut",
            };
            closed(said.get(why), next)
        }
    }
}

fn almanac(t: T) -> AnyView {
    let now = now_ms();
    let said = Said { words: almanac_words(t) };
    let season = season_at(now);
    let (minutes, change) = daylight_at(now);
    let moon = moon_at(now);
    let season_line = filled(
        said.get(if season.days_to_next == 0 { "season-today" } else { "season-line" }),
        &[
            ("season", said.get(season.season)),
            ("days", &season.days_to_next.to_string()),
            ("next", said.get(season.next)),
        ],
    );
    let daylight_line =
        filled(said.get("daylight-line"), &[("h", &(minutes / 60).to_string()), ("m", &(minutes % 60).to_string())]);
    let change_line = match change {
        c if c > 0 => filled(said.get("daylight-more"), &[("n", &c.to_string())]),
        c if c < 0 => filled(said.get("daylight-less"), &[("n", &(-c).to_string())]),
        _ => said.get("daylight-same").to_string(),
    };
    let moon_line = filled(said.get("moon-line"), &[("lit", &moon.lit.to_string()), ("phase", said.get(moon.phase))]);
    let history = [
        ("1578", t.s("home.max.hist1578", "A Swedish text describes \"Hwit Kåål root\", a white cabbage root.")),
        ("1620", t.s("home.max.hist1620", "The Swiss botanist Gaspard Bauhin prints the first known description, of the plant growing wild in Sweden.")),
        ("1750", t.s("home.max.hist1750", "Around this year, by John Sinclair’s account, it reaches England from Germany, where it is called the Swedish turnip.")),
        ("1781", t.s("home.max.hist1781", "It reaches Scotland by way of Sweden, and becomes the neep.")),
        ("1789", t.s("home.max.hist1789", "The first known use of \"rutabaga\" in English, from rotabagge, its name in Västergötland, the province around old Göteborg.")),
        ("1916", t.s("home.max.hist1916", "Germany’s Steckrübenwinter of 1916 to 1917. Under the Allied blockade, rutabaga stew is the staple.")),
    ];
    let history = history
        .into_iter()
        .enumerate()
        .map(|(i, (year, line))| {
            let picture = (i == 3).then(|| {
                view! { <li class="ix-hist-pic" aria-hidden="true">{inset(&NAVET, 563, "ix-in-navet", "160px")}</li> }
            });
            let placeholder = (i == 2 || i == 5).then(|| {
                let pic = if i == 2 { &SCARAB } else { &MIRROR };
                let class_name = format!("ix-in-ph-hist ix-in-ph-hist-{i}");
                view! {
                    <li class="ix-hist-pic ix-ph" aria-hidden="true">
                        {inset(pic, 564 + i as u32, &class_name, "140px")}
                    </li>
                }
            });
            view! { {picture}{placeholder}<li><b>{year}</b>" "{line}</li> }
        })
        .collect_view();

    let today = stockholm_now(now).date();
    let head = field(51, "chart", "ix-alm-head").div(view! {
        <h2 id="ix-almanac-title" class="ix-wet">{t.s("home.max.almanacTitle", "The almanac in the margin")}</h2>
        <p class="ix-alm-date ix-vertical">{date_name(today)}</p>
    });
    let tonight = field(52, "paper", "ix-alm-slip ix-slip-a ix-stamp-slip").div(view! {
        {tape(521, "sky", "m")}
        <h3>{t.s("home.max.tonightTitle", "Tonight")}</h3>
        <div class="ix-stamp">{stamp_frame(522)}{tonight_line(&said, now)}</div>
    });
    let season_slip = field(53, "pink", "ix-alm-slip ix-slip-b").div(view! {
        {layer(&SCARAB, 531, 6, "100px").class("ix-fore ix-fore-tr").view()}
        <h3>{t.s("home.max.seasonTitle", "The season")}</h3>
        <p>{season_line}{note_mark(t, 19)}</p>
    });
    let daylight = field(54, "cobalt", "ix-alm-slip ix-slip-c").div(view! {
        {tape(541, "tang", "e")}
        <h3>{t.s("home.max.daylightTitle", "Daylight in Göteborg")}</h3>
        <p>{format!("{daylight_line} {change_line}")}{note_mark(t, 20)}</p>
    });
    let mut balloon = field(55, "sky", "ix-alm-slip ix-slip-d ix-balloon");
    balloon.clip = Some(poly(55, 0.12, 0.03));
    let moon_slip = balloon.div(view! {
        <span class="ix-tail" aria-hidden="true" style=clip(tail_css(556))></span>
        <h3>{t.s("home.max.moonTitle", "The Moon")}</h3>
        <p>{moon_line}{note_mark(t, 21)}</p>
    });
    let mut card = field(56, "paper", "ix-alm-slip ix-slip-e ix-kalrot ix-card");
    card.paper = Some(2);
    let kalrot = card.div(view! {
        {tape(561, "lilac", "s")}
        <h3 lang="sv">{t.s("home.max.kalrotTitle", "Kålrot, in six dates")}</h3>
        <p>
            {t.s(
                "home.max.kalrotLede",
                "Brassica napus, a cross of cabbage and turnip with 38 chromosomes. In Sweden it is kålrot and goes into rotmos, mashed with potato beside salted pork knuckle. In Finland it is the Christmas lanttulaatikko.",
            )}
            {note_mark(t, 22)}
        </p>
        {inset(&SECTION, 562, "ix-in-section", "(min-width: 900px) 160px, 40vw")}
        <ol class="ix-hist">{history}</ol>
        {layer(&CARVED, 57, 2, "140px").class("ix-c-carved ix-fore").view()}
    });
    let aside = view! {
        <aside class="ix-almanac" aria-labelledby="ix-almanac-title">
            {ground_as(&G_SAMPLER, 1711, Place { x: "-12%", y: "-2%", w: "124%", h: "56%", xm: "-6%", ym: "0%", wm: "112%", hm: "54%", ..AT }, false, SIZES_HALF)}
            {ground(&G_TRAINS, 1712, Place { x: "-20%", y: "50%", w: "130%", h: "54%", xm: "-10%", ym: "50%", wm: "120%", hm: "54%", ..AT })}
            {lump("almanac", 505, "ix-bg ix-bg-almanac").form(0.24, 0.05).view()}
            {shape(Kind::Splat, 1713, "tang", Place { x: "56%", y: "30%", w: "52%", h: "22%", xm: "50%", ym: "28%", wm: "60%", hm: "14%", ..AT })}
            {shape(Kind::Ribbon, 1714, "lilac", Place { x: "-6%", y: "45%", w: "110%", h: "7%", ..AT })}
            {head}
            {tonight}
            {inset(&MUSHROOMS, 530, "ix-in-mush", "(min-width: 900px) 180px, 40vw")}
            {season_slip}
            {inset(&WATCH, 532, "ix-in-watch", "(min-width: 900px) 200px, 46vw")}
            {daylight}
            {moon_slip}
            {inset(&DUCK, 557, "ix-in-duck", "(min-width: 900px) 300px, 70vw")}
            {kalrot}
        </aside>
    };
    said.words.iter().fold(aside.into_any(), |view, (name, text)| view.attr(format!("data-w-{name}"), *text).into_any())
}

/* ── the premise ── */

fn premise(t: T) -> AnyView {
    let poster = field(64, "cobalt", "ix-poster-field").div(view! {
        <h2 id="rp-premise" class="rp-poster ix-poster">
            {t.s("premise.title", "The hall bent steel for thirty-five years. Now it bends liquids.")}
            {note_mark(t, 8)}
        </h2>
    });
    let story1 = field(65, "paper", "ix-frag ix-frag-0").div(view! {
        {tape(651, "pink", "s")}
        <p>{t.s("home.max.story1", "When we took the foundry over, everyone told us to warm it up with something on the walls, carpet, a smaller light.")}</p>
    });
    let story2 = field(66, "lilac", "ix-frag ix-frag-1").div(view! {
        <img
            class="ix-float"
            src=src_of(&TEAPOT, 360)
            width="360"
            height="258"
            alt=""
            aria-hidden="true"
            loading="lazy"
            decoding="async"
        />
        <p>{t.s("home.max.story2", "We took the walls back to lime plaster instead, kept the board-formed concrete with the patches where the rebar cages sat, and hung twenty-four bulbs at nine per cent.")}</p>
    });
    let story3 = field(67, "tang", "ix-frag ix-frag-2").div(view! {
        <p>{t.s("home.max.story3", "Then we built a menu that could survive in here. Every course is set into a sphere: bound with alginate, dropped into a calcium bath, and held until it is bitten.")}</p>
    });
    let story4 = field(68, "violet", "ix-frag ix-frag-3").div(view! {
        {tape(681, "chart", "e")}
        <p class="ix-frag-big">
            {t.s("home.max.story4", "It is the same trade as the one this building was built for. Something liquid is given a shape it keeps until it is put under load.")}
            {note_mark(t, 9)}
        </p>
    });
    let dutch1 = field(69, "chart", "ix-frag ix-frag-4").div(view! {
        <p>{t.s("home.max.dutch1", "The Dutch painted their banquets so the lemon was always half peeled and the glass half drunk, a feast caught at the moment before it is gone.")}</p>
    });
    let dutch2 = field(70, "pink", "ix-frag ix-frag-5").div(view! {
        {layer(&LOBSTERCUP, 701, 6, "110px").class("ix-fore ix-fore-bl").view()}
        <p>
            {t.s("home.max.dutch2", "We serve it that way. Each sphere holds for about four minutes at the table before the skin starts to give, so the plate arrives, you are told what it is in one sentence, and then it is yours.")}
            {note_mark(t, 10)}
        </p>
    });
    view! {
        <section class="rp-premise ix-premise" aria-labelledby="rp-premise">
            {ground_as(&G_CELESTIAL, 1721, Place { x: "-6%", y: "-2%", w: "112%", h: "46%", xm: "-10%", ym: "0%", wm: "120%", hm: "36%", ..AT }, false, SIZES_HALF)}
            {ground(&G_MUSHROOMERS, 1722, Place { x: "-6%", y: "40%", w: "112%", h: "38%", xm: "-14%", ym: "34%", wm: "128%", hm: "36%", ..AT })}
            {ground(&G_LOBSTERPOTS, 1723, Place { x: "-6%", y: "72%", w: "112%", h: "32%", xm: "-6%", ym: "68%", wm: "116%", hm: "34%", ..AT })}
            {lump("premise", 606, "ix-bg ix-bg-premise").form(0.28, 0.06).view()}
            {layer(&SECTION, 61, 2, "(min-width: 900px) 24vw, 50vw").class("ix-c-section").view()}
            {layer(&INSECTS, 62, 5, "(min-width: 900px) 34vw, 80vw").class("ix-c-insects").view()}
            {layer(&MARKET, 63, 4, "(min-width: 900px) 22vw, 50vw").class("ix-c-market").view()}
            {shape(Kind::Scribble, 1724, "chart", Place { x: "58%", y: "16%", w: "30%", h: "12%", xm: "40%", ym: "12%", wm: "58%", hm: "5%", ..AT })}
            {shape(Kind::Star, 1725, "tang", Place { x: "70%", y: "56%", w: "clamp(120px, 16vw, 220px)", h: "clamp(120px, 16vw, 220px)", xm: "64%", ym: "48%", ..AT })}
            {poster}
            {inset(&BASS, 640, "ix-in-bass", "(min-width: 900px) 300px, 70vw")}
            <div class="rp-story ix-story">
                {story1}
                {inset(&SHRIKE, 652, "ix-in-shrike", "(min-width: 900px) 220px, 44vw")}
                {story2}
                {inset(&TORTOISE, 671, "ix-in-tort", "(min-width: 900px) 140px, 34vw")}
                {story3}
                {inset(&SPACEWALK, 672, "ix-in-space", "(min-width: 900px) 280px, 64vw")}
                {inset(&STEELWORKER, 673, "ix-in-steel", "(min-width: 900px) 180px, 40vw")}
                {story4}
                {inset(&WINEGLASS, 694, "ix-ph ix-in-ph-glass", "40vw")}
                {dutch1}
                {inset(&RADISH, 692, "ix-in-radish", "(min-width: 900px) 200px, 40vw")}
                {dutch2}
            </div>
            <p class="rp-story-link ix-story-link">
                <a href="/rebar-rutabaga/house" class="rp-textlink ix-link">
                    {t.s("home.premiseCta", "The story of the house")}
                    {squiggle(67)}
                </a>
            </p>
        </section>
    }
    .into_any()
}

/* ── the rail ── */

const SPHERE_TONES: [&str; 9] = ["chart", "verm", "pink", "cobalt", "chart", "verm", "pink", "cobalt", "chart"];
const HANG_TONES: [&str; 9] = ["cobalt", "verm", "ox", "violet", "teal", "deep", "tang", "pink", "cobalt"];

fn course_name(t: T, id: &str) -> &'static str {
    match id {
        "birch-caviar" => t.s("course.birch-caviar.name", "Birch Sap Caviar"),
        "rye-espuma" => t.s("course.rye-espuma.name", "Rye Air, Cultured Butter Gel"),
        "oyster-reverse" => t.s("course.oyster-reverse.name", "Oyster, Reverse-Spherified"),
        "rutabaga-400" => t.s("course.rutabaga-400.name", "Rutabaga Sphere, 400 Days"),
        "cod-nitro" => t.s("course.cod-nitro.name", "Cod Collar, Koji, Nitro"),
        "marrow-pearls" => t.s("course.marrow-pearls.name", "Bone Marrow Pearls, Lingonberry"),
        "reindeer-smoke" => t.s("course.reindeer-smoke.name", "Reindeer, Juniper Smoke Sphere"),
        "cloudberry-frozen" => t.s("course.cloudberry-frozen.name", "Cloudberry, Frozen Reverse"),
        _ => t.s("course.gravel.name", "Gravel"),
    }
}

fn cousin_line(t: T, id: &str) -> &'static str {
    match id {
        "birch-caviar" => t.s("home.max.cousinBirch", "Mimas, 396 km across, is to Titan, 5,150 km, as this 2 mm pearl is to the 26 mm rye air. Both are 1 to 13."),
        "rye-espuma" => t.s("home.max.cousinRye", "Pluto, 2,377 km, is to the Moon, 3,475 km, as the rye air is to the 38 mm rutabaga. Both are 0.684 to 1."),
        "oyster-reverse" => t.s("home.max.cousinOyster", "Earth, 12,742 km, is to the Moon as the oyster is to the 6 mm marrow pearls. Both are 11 to 3."),
        "rutabaga-400" => t.s("home.max.cousinRutabaga", "The Moon is to Europa, 3,122 km, as the rutabaga is to the 34 mm reindeer smoke, within half a per cent."),
        "cod-nitro" => t.s("home.max.cousinCod", "Europa is to Triton, 2,705 km, as the cod is to the 26 mm rye air. Both are 15 to 13."),
        "marrow-pearls" => t.s("home.max.cousinMarrow", "Io, 3,643 km, is to Charon, 1,212 km, as a marrow pearl is to a birch pearl. Both are 3 to 1."),
        "reindeer-smoke" => t.s("home.max.cousinReindeer", "Titan is to Charon as the reindeer smoke is to the 8 mm gravel. Both are 17 to 4."),
        "cloudberry-frozen" => t.s("home.max.cousinCloudberry", "Enceladus, 504 km, is to Mimas as the cloudberry is to the 22 mm oyster. Both are 14 to 11."),
        _ => t.s("home.max.cousinGravel", "Uranus, 50,724 km, is to Jupiter, 139,822 km, as the gravel is to the oyster. Both are 4 to 11."),
    }
}

/// The body's name, and its picture if it has one.
fn body_name(t: T, body: &'static str) -> (&'static str, Option<&'static str>) {
    match body {
        "Mimas" => (t.s("home.max.bodyMimas", "Mimas, a moon of Saturn"), Some("mimas")),
        "Pluto" => (t.s("home.max.bodyPluto", "Pluto, a dwarf planet"), Some("pluto")),
        "Earth" => (t.s("home.max.bodyEarth", "Earth"), Some("earth")),
        "Moon" => (t.s("home.max.bodyMoon", "The Moon, in false colour"), Some("moon")),
        "Europa" => (t.s("home.max.bodyEuropa", "Europa, a moon of Jupiter"), Some("europa")),
        "Io" => (t.s("home.max.bodyIo", "Io, a moon of Jupiter"), Some("io")),
        "Titan" => (t.s("home.max.bodyTitan", "Titan, a moon of Saturn"), Some("titan")),
        "Enceladus" => (t.s("home.max.bodyEnceladus", "Enceladus, a moon of Saturn"), Some("enceladus")),
        "Uranus" => (t.s("home.max.bodyUranus", "Uranus"), Some("uranus")),
        other => (other, None),
    }
}

/// The nine hanging courses, each with its own drop, tone and card.
fn hangs(t: T) -> impl IntoView {
    let mut r = rng(1790);
    COURSES
        .iter()
        .enumerate()
        .map(|(i, course)| {
            let n = i as u32;
            let drop = js_round(if i % 2 == 1 { 70.0 } else { 0.0 } + r.next() * 90.0);
            let card = match i % 3 {
                0 => poly(1791 + n, 0.13, 0.03),
                1 => tag_css(1791 + n),
                _ => jitter(1791 + n, 4.0, 16),
            };
            let hy = num(-16.0 + r.next() * 70.0, 1.0);
            let hw = num(150.0 + r.next() * 70.0, 1.0);
            let hr = (r.next() * 2.0 - 1.0) * 5.0;
            let hx = num((r.next() * 2.0 - 1.0) * 18.0, 1.0);
            let hp = num(66.0 + r.next() * 74.0, 1.0);
            let hlr = (r.next() * 2.0 - 1.0) * 7.0;
            let style = format!("--hy:{hy}px;--hw:{hw}px;--hr:{hr:.1}deg;--hx:{hx}px;--hp:{hp}px;--hlr:{hlr:.1}deg");
            let size = 8.0_f64.max(f64::from(course.diameter_mm) * PX_PER_MM);
            let round = match i % 3 {
                0 => " ix-cousin-round",
                1 => " ix-cousin-tag",
                _ => "",
            };
            let Some(cousin) = cousin_of(course.id) else { return ().into_any() };
            let (body, picture) = body_name(t, cousin.body);
            let picture = picture.map(|pic| {
                view! {
                    <span class="ix-cousin-pic" aria-hidden="true">
                        <img
                            src=format!("{DIR}/{pic}-180.webp")
                            srcset=format!("{DIR}/{pic}-180.webp 180w, {DIR}/{pic}-360.webp 360w")
                            sizes="120px"
                            width="360"
                            height="360"
                            alt=""
                            loading="lazy"
                            decoding="async"
                            style=clip(poly(960 + n, 0.15, 0.04))
                        />
                    </span>
                }
            });
            let km = intl::one_decimal(Locale::current().code, js_round(body_km(cousin.body)));
            let mm = t.with("site.course.mm", "{{mm}} mm", &[("mm", &course.diameter_mm)]);
            let temp = t.with("site.course.temp", "{{temp}} °C", &[("temp", &course.temp_c)]);
            view! {
                <li class=format!("rp-hang ix-hang ix-hang-{i} ix-ct-{}{round}", HANG_TONES[i]) style=style>
                    <a href=format!("/rebar-rutabaga/menu/{}", course.id) class="rp-hang-link ix-hang-link">
                        <span class="rp-cable ix-cable" style=format!("block-size:{}px", 28.0 + size + drop) aria-hidden="true">
                            <svg viewBox="0 0 4 100" preserveAspectRatio="none" focusable="false">
                                <path d=wobble(800 + n, (2.0, 0.0), (2.0, 100.0), 1.2, None)></path>
                            </svg>
                        </span>
                        <span
                            class=format!("rp-sphere ix-sphere ix-t-{}", SPHERE_TONES[i])
                            aria-hidden="true"
                            style=format!("inline-size:{size}px;block-size:{size}px")
                        >
                            {sphere_skin(n)}
                        </span>
                        <span class="ix-hang-label">
                            <span class="ix-hang-label-bg ix-tag-bg" aria-hidden="true" style=clip(tag_css(840 + n))></span>
                            <span class="rp-hang-no">{format!("{:02}", course.no)}</span>
                            <span class="rp-hang-name">{course_name(t, course.id)}</span>
                            <span class="rp-hang-spec"><bdi>{format!("{mm} · {temp}")}</bdi></span>
                        </span>
                    </a>
                    <div class="ix-cousin">
                        <span class="ix-cousin-bg" aria-hidden="true" style=clip(card)></span>
                        {picture}
                        <p class="ix-cousin-name">
                            {body}
                            <span class="ix-cousin-km">
                                " "
                                <bdi>{t.with("home.max.km", "{{km}} km", &[("km", &km)]).into_owned()}</bdi>
                            </span>
                        </p>
                        <p class="ix-cousin-line">{cousin_line(t, course.id)}</p>
                    </div>
                </li>
            }
            .into_any()
        })
        .collect_view()
}

/// The crane rail: nine spheres hang from a trolley track, at true size.
fn rail(t: T) -> AnyView {
    let beam_top = wobble(71, (0.0, 6.0), (1000.0, 6.0), 2.4, Some(8.0));
    let beam_bottom = wobble(72, (0.0, 18.0), (1000.0, 18.0), 2.0, Some(8.0));
    let lattice: String = {
        let mut r = rng(73);
        (0..64_u32)
            .map(|i| {
                let x = f64::from(i) * 15.6 + r.next() * 5.0;
                wobble(740 + i, (x, 18.0), (x + 6.0 + r.next() * 6.0, 6.0), 0.8, None)
            })
            .collect()
    };
    let head = field(77, "chart", "rp-rail-head ix-rail-head");
    let head = view! {
        <header class=head.classes()>
            {head.back()}
            {layer(&SPOON, 771, 6, "100px").class("ix-fore ix-fore-tr").view()}
            <p class="rp-kicker ix-kicker">{t.s("home.coursesKicker", "The bill of fare")}</p>
            <h2 id="rp-courses" class="rp-rail-title ix-gloock">
                {t.s("home.coursesTitle", "Nine spheres, from two millimetres to thirty-eight.")}
                {note_mark(t, 11)}
            </h2>
        </header>
    };
    let lede = field(79, "sky", "ix-rail-head2").div(view! {
        {tape(791, "verm", "e")}
        <p class="rp-rail-lede">
            {t.s("home.coursesLede", "Each course is drawn at the size it arrives. The smallest is a birch-sap pearl you take three hundred of on one spoon; the largest is a single ravioli of 400-day rutabaga that holds until it reaches 62 °C.")}
        </p>
        {inset(&CHAIR, 792, "ix-ph ix-in-ph-spoon", "140px")}
        <p class="ix-rail-cousins">
            {t.s("home.max.cousinsLede", "Under each sphere hangs a cousin from the solar system, chosen so that two bodies stand in the same proportion as two spheres.")}
            {note_mark(t, 12)}
        </p>
    });
    let trolley =
        blob_path(Blob { seed: 78, cx: 50.0, cy: 50.0, r: 46.0, roughness: 0.16, spikes: 0.05, ..Default::default() });
    view! {
        <section class="rp-rail ix-rail ix-torn" aria-labelledby="rp-courses" style=torn_top(1801)>
            {lip(706, "cobalt")}
            {ground(&G_LOCOMOTION, 1731, Place { x: "-4%", y: "0%", w: "62%", h: "56%", xm: "-10%", ym: "0%", wm: "120%", hm: "34%", ..AT })}
            {ground(&G_NEEDLEWORK, 1734, Place { x: "-6%", y: "50%", w: "112%", h: "54%", xm: "-10%", ym: "48%", wm: "120%", hm: "56%", ..AT })}
            {ground(&G_MUSHROOMERS, 1733, Place { x: "52%", y: "-2%", w: "54%", h: "56%", xm: "30%", ym: "30%", wm: "84%", hm: "22%", ..AT })}
            {lump("rail-a", 707, "ix-bg ix-bg-rail").form(0.3, 0.05).view()}
            {layer(&EYE_RING, 705, 5, "120px").class("ix-c-seam ix-c-seam-rail").view()}
            {layer(&STAG, 75, 6, "160px").class("ix-c-stag").view()}
            {layer(&SLAG, 76, 2, "(min-width: 900px) 20vw, 40vw").class("ix-c-slag").view()}
            {layer(&LADYBIRD, 77, 4, "(min-width: 900px) 16vw, 30vw").class("ix-c-railbird").view()}
            {shape(Kind::Arrow, 1734, "ox", Place { x: "44%", y: "18%", w: "clamp(120px, 16vw, 240px)", h: "clamp(60px, 8vw, 120px)", xm: "56%", ym: "24%", ..AT })}
            {shape(Kind::Splat, 1735, "teal", Place { x: "-4%", y: "50%", w: "clamp(160px, 22vw, 320px)", h: "clamp(140px, 18vw, 260px)", xm: "-12%", ym: "44%", ..AT })}
            {head}
            {inset(&DEER, 778, "ix-in-deer", "(min-width: 900px) 320px, 72vw")}
            {lede}
            {inset(&WATCH, 779, "ix-in-watch2", "(min-width: 900px) 160px, 40vw")}
            {inset(&PLANTSPEC, 780, "ix-in-plant", "(min-width: 900px) 200px, 50vw")}
            <div class="rp-rail-scroll ix-rail-scroll" tabindex="-1">
                <div class="rp-rail-track ix-rail-track" style="--at:3">
                    <div class="rp-rail-beam ix-beam" aria-hidden="true">
                        <svg viewBox="0 0 1000 24" preserveAspectRatio="none" width="100%" height="24" focusable="false">
                            <path d=beam_top stroke="currentColor" stroke-width="2.4" fill="none"></path>
                            <path d=beam_bottom stroke="currentColor" stroke-width="1.4" fill="none"></path>
                            <path d=lattice stroke="currentColor" stroke-width="1" fill="none" opacity=".7"></path>
                        </svg>
                        <span class="rp-trolley ix-trolley">
                            <svg viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
                                <path d=trolley></path>
                            </svg>
                        </span>
                    </div>
                    <ol class="rp-rail-list ix-rail-list">{hangs(t)}</ol>
                </div>
            </div>
        </section>
    }
    .into_any()
}

/* ── the figures ── */

fn figures(t: T) -> AnyView {
    let notes = [
        t.s("home.fig1963", "The year the hall was poured. The floor is the original slab."),
        t.s("home.figLight", "Twenty-four tungsten bulbs, dimmed to nine per cent of forty watts."),
        t.s("home.figCovers", "Covers a seating, and never one more. There is no bar to wait at."),
        t.s("home.figDays", "Days the signature rutabaga spends in salt before it is a sphere."),
    ];
    let notes = notes
        .into_iter()
        .zip(["paper", "pink", "deep", "sky"])
        .enumerate()
        .map(|(i, (note, tone))| {
            let n = i as u32;
            let picture = (i == 2).then(|| {
                view! {
                    <li class="ix-note-pic" aria-hidden="true">
                        {layer(&WINEGLASS, 869, 3, "140px").class("ix-cut-flow").view()}
                    </li>
                }
            });
            let slip = Field { seed: 84 + n, tone, class_name: "", clip: None, paper: None };
            let arrow = arrow_path(Arrow { seed: 860 + n, x1: 92.0, y1: 90.0, x2: 10.0, y2: 12.0, w: 6.0, head: 2.8 });
            view! {
                {picture}
                <li class=format!("{}ix-note ix-note-{i}", slip.classes()) id=format!("rp-note-{}", i + 1)>
                    {slip.back()}
                    <svg class="ix-note-arrow" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
                        <path d=arrow></path>
                    </svg>
                    <span class="ix-note-n" aria-hidden="true">{i + 1}</span>
                    " "
                    {note}
                </li>
            }
        })
        .collect_view();
    let title = t.s("home.figuresTitle", "The house in four figures");
    let kicker = field(82, "chart", "ix-fig-kicker").div(view! {
        <h2 id="rp-figures" class="rp-kicker ix-kicker ix-curved-h">
            <span class="ix-sr">{title}</span>
            {curved("ix-fig-arc", title, 821)}
        </h2>
    });
    let sentence = field(83, "verm", "ix-sentence-field").div(view! {
        <p class="rp-sentence ix-sentence">
            {t.s("home.sentPoured", "Poured in")}" "<em class="ix-picnum ix-picnum-0">"1963"</em>
            {note_mark(t, 1)}". "{t.s("home.sentLit", "Lit at")}" "<em class="ix-picnum ix-picnum-1">"9\u{a0}%"</em>
            {note_mark(t, 2)}". "<em class="ix-picnum ix-picnum-2">"22"</em>
            {note_mark(t, 3)}" "{t.s("home.sentCovers", "covers, never one more.")}" "<em class="ix-picnum ix-picnum-3">"400"</em>
            {note_mark(t, 4)}" "{t.s("home.sentDays", "days in salt.")}
        </p>
    });
    view! {
        <section class="rp-figures ix-figures ix-torn" aria-labelledby="rp-figures" style=torn_top(1802)>
            {ground(&G_ANATOMY, 1741, Place { x: "-6%", y: "-2%", w: "50%", h: "96%", xm: "-10%", ym: "0%", wm: "120%", hm: "46%", ..AT })}
            {ground(&G_SATURN, 1747, Place { x: "40%", y: "-2%", w: "66%", h: "40%", xm: "-10%", ym: "26%", wm: "120%", hm: "26%", ..AT })}
            {ground(&G_CRAB, 1742, Place { x: "46%", y: "30%", w: "60%", h: "76%", xm: "-10%", ym: "50%", wm: "120%", hm: "52%", ..AT })}
            {lump("figures", 1010, "ix-bg ix-bg-figures").form(0.26, 0.07).speed(0.07).view()}
            {lip(1009, "chart")}
            {layer(&NAVET, 1008, 5, "120px").class("ix-c-seam ix-c-seam-figures").view()}
            {layer(&EYE_PLATE, 81, 3, "(min-width: 900px) 40vw, 90vw").class("ix-c-eyeplate").view()}
            {layer(&CRYSTAL, 88, 5, "120px").class("ix-c-crystal").view()}
            {layer(&BESSEMER, 89, 2, "(min-width: 900px) 24vw, 44vw").class("ix-c-figsteel").view()}
            {layer(&MIRROR, 1743, 4, "140px").place(Place { x: "46%", y: "6%", w: "clamp(70px, 8vw, 120px)", xm: "78%", ym: "30%", r: Some(12), z: Some(2), ..AT }).view()}
            {layer(&STEELWORKER, 1744, 2, "(min-width: 900px) 18vw, 40vw").place(Place { x: "30%", y: "58%", w: "clamp(130px, 17vw, 240px)", xm: "-4%", ym: "40%", wm: "40%", r: Some(-5), ..AT }).view()}
            {shape(Kind::Star, 1745, "lilac", Place { x: "40%", y: "34%", w: "clamp(120px, 15vw, 210px)", h: "clamp(120px, 15vw, 210px)", xm: "70%", ym: "46%", ..AT })}
            {shape(Kind::Bolt, 1746, "chart", Place { x: "92%", y: "40%", w: "clamp(40px, 4vw, 60px)", h: "50%", xm: "88%", ym: "60%", hm: "24%", ..AT })}
            {kicker}
            {sentence}
            {inset(&LOBSTERCUP, 831, "ix-ph ix-in-ph-cup", "140px")}
            <ol class="rp-notes ix-notes">{notes}</ol>
        </section>
    }
    .into_any()
}

/* ── the doors ── */

fn doors(t: T) -> AnyView {
    let doors: [(&str, &str, &str, u32, &'static Pic, &str); 3] = [
        (
            "/rebar-rutabaga/rooms",
            t.s("home.doorRooms", "The rooms"),
            t.s("home.doorRoomsBody", "A working weighbridge at the door, a hall thirty-one metres long, the calcium bath behind glass, and a private room hung with the foundry’s bending templates."),
            13,
            &MARKET,
            "pink",
        ),
        (
            "/rebar-rutabaga/kitchen",
            t.s("home.doorKitchen", "The kitchen"),
            t.s("home.doorKitchenBody", "Nine cooks for twenty-two guests, six ways to set a liquid, and eleven producers within a day’s drive, plus one family in Norrbotten who will not say where the cloudberries grow."),
            14,
            &SCREEN,
            "chart",
        ),
        (
            "/rebar-rutabaga/cellar",
            t.s("home.doorCellar", "The cellar"),
            t.s("home.doorCellarBody", "Eight pours for nine courses (the first needs nothing), a juice pairing pressed that afternoon, and 1,400 bottles in the old oil store at eleven degrees."),
            15,
            &SLAG,
            "verm",
        ),
    ];
    let more = t.s("home.doorMore", "Go in");
    let doors = doors
        .into_iter()
        .enumerate()
        .map(|(i, (to, title, body, note, pic, tone))| {
            let n = i as u32;
            let mut shape_ = lump(format!("door-{i}"), 1200 + n, format!("ix-door-shape ix-t-{tone} ix-stretch"))
                .r(46.0)
                .form(0.18, 0.04)
                .speed(0.06);
            shape_.edge = true;
            shape_.light = tone != "verm";
            view! {
                <li class=format!("ix-door-li ix-door-li-{i}")>
                    {shape_.view()}
                    {layer(pic, 1300 + n, n + 2, "(min-width: 900px) 18vw, 40vw").class(format!("ix-c-door ix-c-door-{i}")).view()}
                    <a href=to class=format!("rp-door ix-door ix-t-{tone}")>
                        <span class="rp-door-name">{title}</span>
                        <span class="rp-door-body">{body}</span>
                        <span class="rp-door-go">{format!("{more} →")}</span>
                    </a>
                    <span class="ix-door-note">{note_mark(t, note)}</span>
                </li>
            }
        })
        .collect_view();
    let head = field(91, "cobalt", "ix-doors-head").div(view! {
        <h2 id="rp-doors" class="rp-kicker ix-wet ix-doors-title">
            {t.s("home.doorsTitle", "Three doors off the hall.")}
        </h2>
    });
    view! {
        <section class="rp-doors ix-doors ix-torn" aria-labelledby="rp-doors" style=torn_top(1804)>
            {ground(&G_MARBLED, 1751, Place { x: "-6%", y: "-2%", w: "56%", h: "104%", xm: "-10%", ym: "0%", wm: "120%", hm: "40%", ..AT })}
            {ground(&G_INSECTS6, 1752, Place { x: "44%", y: "-2%", w: "62%", h: "60%", xm: "-10%", ym: "36%", wm: "120%", hm: "30%", ..AT })}
            {ground(&G_LOBSTERPOTS, 1753, Place { x: "40%", y: "56%", w: "66%", h: "48%", xm: "-10%", ym: "68%", wm: "120%", hm: "34%", ..AT })}
            {lump("doors", 1111, "ix-bg ix-bg-doors").form(0.3, 0.05).view()}
            {lip(1110, "ox")}
            {layer(&CARVED, 1113, 5, "140px").class("ix-c-seam ix-c-seam-doors").view()}
            {layer(&EYE_PLATE, 1114, 2, "(min-width: 900px) 15vw, 30vw").class("ix-c-doorsteel").view()}
            {layer(&INSECTS, 1112, 3, "(min-width: 900px) 30vw, 60vw").class("ix-c-doorbugs").view()}
            {layer(&DOORKEY, 1753, 4, "80px").place(Place { x: "2%", y: "20%", w: "clamp(36px, 4vw, 60px)", xm: "88%", ym: "2%", r: Some(-14), z: Some(2), ..AT }).view()}
            {layer(&WINEGLASS, 1754, 3, "(min-width: 900px) 120px, 26vw").place(Place { x: "88%", y: "46%", w: "clamp(80px, 9vw, 130px)", xm: "76%", ym: "84%", r: Some(8), z: Some(2), ..AT }).view()}
            {layer(&OYSTERPLATE, 1755, 5, "160px").place(Place { x: "60%", y: "64%", w: "clamp(110px, 12vw, 180px)", xm: "2%", ym: "62%", r: Some(-10), z: Some(2), ..AT }).view()}
            {shape(Kind::Scribble, 1756, "violet", Place { x: "6%", y: "70%", w: "30%", h: "22%", xm: "4%", ym: "30%", wm: "80%", hm: "6%", ..AT })}
            {shape(Kind::Splat, 1757, "sky", Place { x: "68%", y: "6%", w: "clamp(150px, 20vw, 280px)", h: "clamp(150px, 20vw, 280px)", xm: "56%", ym: "50%", ..AT })}
            {head}
            <ul class="ix-door-list">{doors}</ul>
        </section>
    }
    .into_any()
}

/* ── the footnotes and the catalogue ── */

/// The pictures threaded between the slips, after these notes.
fn thread(n: u32) -> Option<(&'static Pic, u32, u32)> {
    Some(match n {
        5 => (&CHAIR, 1436, 3),
        6 => (&SCARAB, 1439, 4),
        7 => (&EYE_RING, 1431, 5),
        8 => (&CANDLESTICK, 1440, 3),
        9 => (&OYSTERPLATE, 1441, 5),
        10 => (&HANDS, 1432, 3),
        11 => (&SPOON, 1442, 4),
        12 => (&TEAPOT, 1437, 4),
        13 => (&CRYSTAL, 1443, 6),
        14 => (&DRAGONBOWL, 1433, 6),
        15 => (&MIRROR, 1444, 3),
        16 => (&NAVET, 1438, 5),
        17 => (&LADYBIRD, 1445, 5),
        18 => (&MUSHROOMS, 1434, 4),
        19 => (&NAUTILUS, 1446, 4),
        20 => (&EYE_PLATE, 1447, 3),
        21 => (&STAG, 1435, 5),
        22 => (&CARVED, 1448, 6),
        _ => return None,
    })
}

fn footnote_slips(t: T) -> impl IntoView {
    let mut r = rng(1499);
    footnotes(t)
        .into_iter()
        .enumerate()
        .map(|(i, (n, text))| {
            // a seeded scatter: each note its own width, tilt and drop
            let fw = num(24.0 + r.next() * 18.0, 1.0);
            let fr = (r.next() * 2.0 - 1.0) * 3.2;
            let fy = num(r.next() * 30.0, 1.0);
            let fx = num(r.next() * 14.0, 1.0);
            let style = format!("--fw:{fw}%;--fr:{fr:.2}deg;--fy:{fy}px;--fx:{fx}%");
            let tone = ["paper", "pink", "paper", "cobalt", "paper", "verm"][i % 6];
            let slip = Field { seed: 1410 + n, tone, class_name: "ix-fn", clip: None, paper: None };
            let pictured = thread(n).map(|(pic, seed, depth)| {
                view! {
                    <li class="ix-fn-pic" aria-hidden="true">
                        {layer(pic, seed, depth, "160px").class("ix-cut-flow").view()}
                    </li>
                }
            });
            view! {
                <li class=slip.classes() id=format!("rp-note-{n}") style=style>
                    {slip.back()}
                    <span class="ix-note-n">{n}</span>
                    " "
                    {text}
                </li>
                {pictured}
            }
        })
        .collect_view()
}

const KINDS: [&str; 5] = ["torn", "tag", "card", "balloon", "stamp"];
const MODES: [&str; 3] = ["beside", "over", "above"];
const TONES: [&str; 11] =
    ["paper", "pink", "chart", "sky", "verm", "cobalt", "lilac", "tang", "violet", "teal", "deep"];

/// A choice of `n` that is not the last one.
fn pick(r: &mut crate::organic::Rng, n: usize, last: &mut Option<usize>) -> usize {
    let mut k = (r.next() * n as f64).floor() as usize;
    if Some(k) == *last {
        k = (k + 1 + (r.next() * (n - 1) as f64).floor() as usize) % n;
    }
    *last = Some(k);
    k
}

/// The cabinet, item by item: a broken scatter, every entry its own width, drop, tilt and shape.
fn catalogue_view(t: T) -> AnyView {
    let mut r = rng(1599);
    let (mut last_kind, mut last_mode, mut last_tone) = (None, None, None);
    let items = catalogue(t)
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let kind = KINDS[pick(&mut r, KINDS.len(), &mut last_kind)];
            let m = pick(&mut r, MODES.len(), &mut last_mode);
            let mode = MODES[m];
            let cw = js_round(if m == 0 { 92.0 } else { 62.0 } + r.next() * if m == 0 { 8.0 } else { 34.0 });
            let tone = TONES[match kind {
                "stamp" => 0,
                "card" => [0, 3, 6][(r.next() * 3.0).floor() as usize],
                _ => pick(&mut r, TONES.len(), &mut last_tone),
            }];
            let cr = (r.next() * 2.0 - 1.0) * 4.2;
            let cy = num(-18.0 + r.next() * 52.0, 1.0);
            let cx = num(r.next() * (100.0 - cw), 1.0);
            let pw = num(
                match m {
                    0 => 36.0 + r.next() * 12.0,
                    1 => 90.0 + r.next() * 60.0,
                    _ => 64.0 + r.next() * 36.0,
                },
                1.0,
            );
            let unit = if m == 1 { "px" } else { "%" };
            let pr = (r.next() * 2.0 - 1.0) * 9.0;
            let fs = 13.5 + r.next() * 4.0;
            let style = format!(
                "--cw:{cw}%;--cr:{cr:.2}deg;--cy:{cy}px;--cx:{cx}%;--pw:{pw}{unit};--pr:{pr:.1}deg;--fs:{fs:.1}px"
            );
            let seed = 1510 + i as u32;
            let torn = match kind {
                "tag" => tag_css(seed),
                "balloon" => poly(seed, 0.12, 0.03),
                "torn" => jitter(seed, 4.5, 26),
                _ => jitter(seed, 1.6, 14),
            };
            let cut = (!item.cut).then(|| {
                clip(if mode == "over" { poly(seed + 30, 0.18, 0.05) } else { jitter(seed + 30, 3.5, 18) })
            });
            let img = view! {
                <img
                    src=item.src
                    srcset=item.srcset
                    sizes=if mode == "over" { "150px" } else { "(min-width: 900px) 240px, 50vw" }
                    width=item.w
                    height=item.h
                    alt=""
                    loading="lazy"
                    decoding="async"
                    style=cut
                />
            }
            .into_any();
            let (beside, over) = if mode == "over" { (None, Some(img)) } else { (Some(img), None) };
            let tag = kind == "tag";
            view! {
                <li class=format!("ix-ci ix-ci-{kind} ix-cm-{mode}{}", if i % 2 == 1 { " ix-ci-odd" } else { "" }) style=style>
                    {beside.map(|img| view! { <span class="ix-ci-pic" aria-hidden="true">{img}</span> })}
                    <div class=format!("ix-field ix-ci-slip ix-t-{tone} ix-pp{}{}", i % 4, if tag { " ix-tag" } else { "" })>
                        <span
                            class=format!("ix-field-bg{}", if tag { " ix-tag-bg" } else { "" })
                            aria-hidden="true"
                            style=clip(torn)
                        ></span>
                        {tag.then(|| view! { <span class="ix-tag-hole" aria-hidden="true" style=clip(poly(seed + 60, 0.2, 0.04))></span> })}
                        {(kind == "balloon").then(|| view! { <span class="ix-tail" aria-hidden="true" style=clip(tail_css(seed + 90))></span> })}
                        {(kind == "stamp").then(|| stamp_frame(seed + 120))}
                        {over.map(|img| view! { <span class="ix-ci-cut" aria-hidden="true">{img}</span> })}
                        <span class="ix-ci-text">{item.text}</span>
                    </div>
                </li>
            }
        })
        .collect_view();
    let head = field(1501, "cobalt", "ix-cat-head").div(view! {
        <h3 class="ix-gloock">{t.s("home.max.catTitle", "The cabinet, item by item")}</h3>
        <p>{t.s("home.max.catLede", "Colours are ours. The pictures were recoloured, cut out and torn for this page.")}</p>
    });
    view! { <div class="ix-cat">{head}<ul class="ix-cat-list">{items}</ul></div> }.into_any()
}

fn footnotes_section(t: T) -> AnyView {
    let head = field(1401, "chart", "ix-fn-head").div(view! {
        <h2 id="ix-footnotes-title" class="ix-wet">{t.s("home.max.notesTitle", "Notes on every figure")}</h2>
    });
    view! {
        <section class="ix-footnotes ix-torn" aria-labelledby="ix-footnotes-title" style=torn_top(1806)>
            {lip(1400, "cobalt")}
            {ground(&G_NEEDLEWORK, 1771, Place { x: "-6%", y: "0%", w: "64%", h: "30%", xm: "-10%", ym: "0%", wm: "120%", hm: "16%", ..AT })}
            {ground_as(&G_CELESTIAL, 1772, Place { x: "44%", y: "0%", w: "62%", h: "30%", xm: "-10%", ym: "16%", wm: "120%", hm: "16%", ..AT }, false, SIZES_HALF)}
            {ground_as(&G_SAMPLER, 1773, Place { x: "-8%", y: "34%", w: "60%", h: "34%", xm: "-10%", ym: "32%", wm: "120%", hm: "18%", ..AT }, false, SIZES_HALF)}
            {ground(&G_BOATS, 1774, Place { x: "46%", y: "42%", w: "60%", h: "30%", xm: "-10%", ym: "50%", wm: "120%", hm: "16%", ..AT })}
            {ground(&G_TRAINS, 1775, Place { x: "-6%", y: "70%", w: "62%", h: "32%", xm: "-10%", ym: "66%", wm: "120%", hm: "18%", ..AT })}
            {ground(&G_LOCOMOTION, 1776, Place { x: "50%", y: "74%", w: "56%", h: "28%", xm: "-10%", ym: "84%", wm: "120%", hm: "17%", ..AT })}
            {shape(Kind::Bolt, 1777, "tang", Place { x: "90%", y: "2%", w: "clamp(40px, 4vw, 60px)", h: "18%", xm: "86%", ym: "1%", hm: "8%", ..AT })}
            {shape(Kind::Splat, 1778, "lilac", Place { x: "30%", y: "26%", w: "clamp(160px, 22vw, 320px)", h: "clamp(160px, 22vw, 320px)", xm: "50%", ym: "22%", ..AT })}
            {lump("fn-a", 1404, "ix-bg ix-bg-fn-a").form(0.3, 0.07).speed(0.06).view()}
            {lump("fn-b", 1405, "ix-bg ix-bg-fn-b").form(0.34, 0.08).speed(0.09).view()}
            {lump("fn-c", 1406, "ix-bg ix-bg-fn-c").form(0.28, 0.06).speed(0.05).view()}
            {layer(&OCTOPUS, 1402, 2, "(min-width: 900px) 22vw, 44vw").class("ix-c-octopus").rough(0.2).view()}
            {layer(&NAUTILUS, 1403, 4, "160px").class("ix-c-nautilus").view()}
            {layer(&SLAG, 1407, 1, "(min-width: 900px) 26vw, 60vw").class("ix-c-fnslag").view()}
            {layer(&SCREEN, 1408, 2, "(min-width: 900px) 34vw, 80vw").class("ix-c-fnscreen").view()}
            {head}
            <ol class="ix-fn-list">{footnote_slips(t)}</ol>
            {catalogue_view(t)}
        </section>
    }
    .into_any()
}

/* ── the close ── */

fn close(t: T) -> AnyView {
    let line = t.s("home.closingLine", "Two seatings a night. Twenty-two chairs. The candle is already lit.");
    let closing = field(1619, "chart", "ix-close-field").div(view! {
        {tape(1621, "violet", "s")}
        {layer(&CANDLESTICK, 1622, 6, "100px").class("ix-fore ix-fore-te").view()}
        <p id="rp-close" class="rp-close-line ix-gloock">
            <span class="ix-sr">{line}</span>
            {ransom(line, 1623)}
            {note_mark(t, 16)}
        </p>
        <p class="rp-close-body">
            {t.s("home.closingBody", "Bookings open on the first of each month at 09:00 CET, for the month after next.")}
            {note_mark(t, 17)}
        </p>
        <a href="/rebar-rutabaga/reservations" class="rp-btn rp-btn-solid ix-btn">
            <span class="ix-btn-bg" aria-hidden="true" style=clip(poly(1620, 0.15, 0.04))></span>
            <span class="ix-btn-label">{t.s("site.closing.reserve", "Take a table")}</span>
        </a>
        <p class="ix-pics-note">{t.s("home.max.picsNote", "About the pictures")}{note_mark(t, 18)}</p>
    });
    view! {
        <section class="rp-close ix-close ix-torn" aria-labelledby="rp-close" style=torn_top(1805)>
            {ground(&G_LEDGER, 1761, Place { x: "-6%", y: "-2%", w: "48%", h: "106%", xm: "-10%", ym: "0%", wm: "120%", hm: "40%", ..AT })}
            {ground(&SEAWEED, 1762, Place { x: "40%", y: "-2%", w: "50%", h: "58%", xm: "-10%", ym: "36%", wm: "120%", hm: "34%", ..AT })}
            {ground(&BASS, 1763, Place { x: "52%", y: "52%", w: "54%", h: "52%", xm: "-10%", ym: "70%", wm: "120%", hm: "32%", ..AT })}
            {lump("close", 1616, "ix-bg ix-bg-close").form(0.3, 0.07).speed(0.08).view()}
            {lip(1615, "pink")}
            {layer(&STAG, 1614, 5, "140px").class("ix-c-seam ix-c-seam-close").view()}
            {layer(&MARKET, 1613, 3, "(min-width: 900px) 19vw, 40vw").class("ix-c-closemarket").view()}
            {layer(&WAVE, 1617, 1, "(min-width: 900px) 50vw, 100vw").class("ix-c-wave2").rough(0.26).view()}
            {layer(&TORTOISE, 1764, 4, "160px").place(Place { x: "84%", y: "8%", w: "clamp(90px, 11vw, 160px)", xm: "74%", ym: "2%", r: Some(16), z: Some(2), ..AT }).view()}
            {shape(Kind::Ribbon, 1765, "tang", Place { x: "-4%", y: "30%", w: "70%", h: "12%", xm: "-6%", ym: "18%", wm: "112%", hm: "5%", ..AT })}
            {shape(Kind::Star, 1766, "teal", Place { x: "56%", y: "40%", w: "clamp(140px, 18vw, 260px)", h: "clamp(140px, 18vw, 260px)", xm: "60%", ym: "56%", ..AT })}
            {letters(1618, "ix-letters ix-letters-close")}
            {closing}
        </section>
    }
    .into_any()
}

/// `restaurantSchema`, as the React route gives it to its head.
fn restaurant() -> serde_json::Value {
    serde_json::json!({
        "@context": "https://schema.org",
        "@type": "Restaurant",
        "name": "Rebar & Rutabaga",
        "description": "A molecular-gastronomy tasting room in a 1963 rebar foundry: nine courses, all of them spherified, served on blackened steel under twenty-four bulbs at nine per cent.",
        "url": "https://rmhstudios.com/rebar-rutabaga",
        "image": "https://rmhstudios.com/images/og/default.png",
        "telephone": "+46 31 18 14 63",
        "servesCuisine": "Nordic",
        "priceRange": format!("{MENU_PRICE_SEK} SEK"),
        "acceptsReservations": true,
        "openingHours": ["We,Th,Fr,Sa 17:30-23:35"],
        "address": {
            "@type": "PostalAddress",
            "streetAddress": "Verkstadsgatan 4",
            "addressLocality": "Göteborg",
            "postalCode": "417 07",
            "addressCountry": "SE",
        },
        "hasMenu": {
            "@type": "Menu",
            "name": "Rebar & Rutabaga tasting menu",
            "offers": { "@type": "Offer", "price": MENU_PRICE_SEK, "priceCurrency": "SEK" },
        },
        "parentOrganization": { "@type": "Organization", "name": "RMH Studios", "url": "https://rmhstudios.com" },
    })
}

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t(NS);
    let body = view! {
        <div class="rp-page rp-p-index ix">
            {scene(t)}
            {ticker(t)}
            <div class="ix-spread ix-torn" style=torn_top(1800)>
                {lip(512, "verm")}
                {premise(t)}
                {almanac(t)}
            </div>
            {rail(t)}
            {figures(t)}
            {doors(t)}
            {close(t)}
            {footnotes_section(t)}
        </div>
    };
    let head = Head {
        title: TITLE.to_string(),
        description: DESCRIPTION.to_string(),
        path: "/rebar-rutabaga".to_string(),
        json_ld: vec![restaurant()],
        ..Head::default()
    };
    drawn(framed(address, body)).map(|page| page.with_head(head))
}
