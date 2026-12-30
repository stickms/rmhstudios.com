//! What several pages draw: the two views of a body (`Elevation.tsx`, `Plan.tsx`), the turntable and the site's shared
//! controls as `components/ui/` writes them, with a `data-` hook for the script where something is chosen.

use std::fmt::Write as _;

use leptos::prelude::*;
use site_ui::i18n::use_t;

use crate::data::{self, BODIES, Body, js, r3};

/* ── words ── */

pub struct Words {
    pub epithet: &'static str,
    pub tagline: &'static str,
    pub blurb: &'static str,
    pub drivetrain: &'static str,
    pub ancestor: &'static str,
    pub ancestry: &'static str,
    pub livery: &'static str,
}

/// `modelCopy` in `models.ts`.
pub fn words(slug: &str) -> Words {
    let t = use_t("c-rmh-cars");
    match slug {
        "x" => Words {
            epithet: t.s("model-x-epithet", "The hackney"),
            tagline: t.s("model-x-tagline", "The everyday one"),
            blurb: t.s("model-x-blurb", "A five-door hatchback for up to four people, and the profile the rest of the Mews is drawn from."),
            drivetrain: t.s("model-x-drivetrain", "Petrol or hybrid, front-wheel drive"),
            ancestor: t.s("model-x-ancestor", "The hackney carriage"),
            ancestry: t.s("model-x-ancestry", "A hackney was a coach you hailed rather than owned, and British law still calls a licensed taxi a hackney carriage. RMH-X keeps the job and loses the horses: four seats, five doors, the shortest wait in the fleet."),
            livery: t.s("model-x-livery", "Mews scarlet over coach black"),
        },
        "comfort" => Words {
            epithet: t.s("model-comfort-epithet", "The brougham"),
            tagline: t.s("model-comfort-tagline", "Extra legroom"),
            blurb: t.s("model-comfort-blurb", "A long-wheelbase saloon: a low nose, a cabin set well back and a real boot behind it."),
            drivetrain: t.s("model-comfort-drivetrain", "Hybrid, rear-wheel drive"),
            ancestor: t.s("model-comfort-ancestor", "The brougham"),
            ancestry: t.s("model-comfort-ancestry", "Lord Brougham had a light, closed four-wheeler built in 1838 with the coachman outside, and the type took his name; coachbuilders later gave it to car bodies with the driver ahead and the passengers enclosed behind. Comfort keeps the priorities: length between the wheels, and the cabin where the ride is smoothest."),
            livery: t.s("model-comfort-livery", "Royal claret with a single gilt line"),
        },
        "black" => Words {
            epithet: t.s("model-black-epithet", "The state landau"),
            tagline: t.s("model-black-tagline", "Premium luxury"),
            blurb: t.s("model-black-blurb", "An executive saloon with the longest bonnet in the fleet and the lowest roofline over it."),
            drivetrain: t.s("model-black-drivetrain", "Electric, all-wheel drive"),
            ancestor: t.s("model-black-ancestor", "The state landau"),
            ancestry: t.s("model-black-ancestry", "A landau folds its roof back in two halves so the people inside can be seen, and takes its name from the town of Landau in the Palatinate. State landaus still carry heads of state in procession. RMH-Black is the closed version, for passengers who would rather not be seen."),
            livery: t.s("model-black-livery", "Coach black, double gilt lining"),
        },
        "green" => Words {
            epithet: t.s("model-green-epithet", "The Hummingbird"),
            tagline: t.s("model-green-tagline", "Ride electric"),
            blurb: t.s("model-green-blurb", "A one-box electric. With no engine bay to leave room for, the cabin starts at the nose."),
            drivetrain: t.s("model-green-drivetrain", "Battery electric"),
            ancestor: t.s("model-green-ancestor", "The Bersey electric cab"),
            ancestry: t.s("model-green-ancestry", "Walter Bersey’s battery cabs plied London’s streets from 1897, and the whine of their motors earned them the name Hummingbirds. Green finishes what they started: no engine, no tailpipe, and the cabin pushed forward into the space an engine would have taken."),
            livery: t.s("model-green-livery", "Coachwork green with a gilt waistline"),
        },
        "xl" => Words {
            epithet: t.s("model-xl-epithet", "The charabanc"),
            tagline: t.s("model-xl-tagline", "Room for the crew"),
            blurb: t.s("model-xl-blurb", "A three-row people carrier with a squared-off tail: the tallest, widest body on the road fleet."),
            drivetrain: t.s("model-xl-drivetrain", "Hybrid, all-wheel drive"),
            ancestor: t.s("model-xl-ancestor", "The char-à-bancs"),
            ancestry: t.s("model-xl-ancestry", "A char-à-bancs is a carriage with benches: rows of forward-facing seats for a party on an outing, and later the name of the first motor coaches. XL seats six on three rows, for the trip where everyone arrives together or nobody does."),
            livery: t.s("model-xl-livery", "Scarlet and ivory, the outing livery"),
        },
        "bike" => Words {
            epithet: t.s("model-bike-epithet", "The dandy horse"),
            tagline: t.s("model-bike-tagline", "Beat the traffic"),
            blurb: t.s("model-bike-blurb", "A single-rider e-bike: a frame, a saddle and two wheels, for a quick solo hop across town."),
            drivetrain: t.s("model-bike-drivetrain", "Pedal-assist electric"),
            ancestor: t.s("model-bike-ancestor", "The Laufmaschine"),
            ancestry: t.s("model-bike-ancestry", "Karl Drais rode his running machine, a two-wheeler pushed along with the feet, through Mannheim in 1817; London sold it as the hobby horse and mocked its riders as dandies. The Bike adds pedals and a motor that only helps while you pedal, and keeps the idea: one rider, two wheels, no queue."),
            livery: t.s("model-bike-livery", "Gilt frame, scarlet guards"),
        },
        _ => Words {
            epithet: t.s("model-heli-epithet", "The balloon"),
            tagline: t.s("model-heli-tagline", "Skip the ground"),
            blurb: t.s("model-heli-blurb", "A four-seat light helicopter: a glass pod, a tail boom, and the only body in the Mews that never touches the road."),
            drivetrain: t.s("model-heli-drivetrain", "Turbine, five-blade main rotor"),
            ancestor: t.s("model-heli-ancestor", "The Montgolfier balloon"),
            ancestry: t.s("model-heli-ancestry", "In November 1783 a Montgolfier hot-air balloon carried the first people into free flight over Paris. Every other body in the Mews descends from something with wheels; this one descends from that, and is priced at twelve times an RMH-X fare to match."),
            livery: t.s("model-heli-livery", "Coach black with a gilt rotor band"),
        },
    }
}

/// The picture of each body's ancestor and the caption that says what it is (`ancestors.ts`).
pub fn picture(slug: &str) -> (u32, u32, &'static str) {
    let t = use_t("c-rmh-cars");
    match slug {
        "x" => (1200, 827, t.s("mp-pic-x", "A hansom cab: Brewster & Co. design drawing, 1884. The Metropolitan Museum of Art.")),
        "comfort" => (1200, 830, t.s("mp-pic-comfort", "A brougham: Brewster & Co. design drawing, 1877. The Metropolitan Museum of Art.")),
        "black" => (1200, 812, t.s("mp-pic-black", "A landau: Brewster & Co. design drawing, mid-nineteenth century. The Metropolitan Museum of Art.")),
        "green" => (1200, 846, t.s("mp-pic-green", "The Bersey electric cab, a plate from a motoring journal of 1896. Wikimedia Commons, public domain.")),
        "xl" => (1200, 869, t.s("mp-pic-xl", "A wagonette, Brewster & Co. design drawing: the nearest body in the Met’s collection to a char-à-bancs.")),
        "bike" => (1000, 732, t.s("mp-pic-bike", "“A match between a race horse, and a hobby horse”: an etching of a draisine and its riders, about 1819. Library of Congress.")),
        _ => (880, 1100, t.s("mp-pic-heli", "A balloon ascent on an enamel knob, about 1783. The Metropolitan Museum of Art.")),
    }
}

pub fn figure(slug: &'static str) -> impl IntoView {
    let (w, h, caption) = picture(slug);
    view! {
        <img src=format!("/images/rmh-cars/ancestor-{slug}.webp") alt="" width=w height=h loading="lazy" decoding="async" />
        <figcaption>{caption}</figcaption>
    }
}

pub fn eta(min: &str, max: &str) -> String {
    use_t("c-rmh-cars").with("fact-eta", "{{min}}–{{max}} min", &[("min", &min), ("max", &max)]).into_owned()
}

pub fn times(n: &str) -> String {
    use_t("c-rmh-cars").with("fact-multiplier", "×{{n}}", &[("n", &n)]).into_owned()
}

/// The language numbers are written in.
pub fn language() -> &'static str {
    site_ui::i18n::Locale::current().code
}

pub fn number(n: f64) -> String {
    data::number(language(), n)
}

pub fn seat_count(seats: usize) -> String {
    use_t("c-rmh-cars")
        .count("fact-seat-count", "{{n}} seat", "{{n}} seats", seats)
        .replace("{{n}}", &number(seats as f64))
}

/// The three reference trips' names.
pub fn trip_labels() -> [&'static str; 3] {
    let t = use_t("c-rmh-cars");
    [t.s("trip-short", "3 km, 8 min"), t.s("trip-cross-town", "8 km, 18 min"), t.s("trip-airport", "20 km, 35 min")]
}

/* ── links ── */

/// `line` is the outlined one; the filled one is one to a view.
pub fn cta(to: &'static str, label: impl IntoView + 'static, line: bool) -> impl IntoView {
    let class = if line { "rmhc-cta rmhc-cta-line" } else { "rmhc-cta rmhc-cta-gilt" };
    view! { <a class=class href=to>{label}</a> }
}

pub fn model_path(slug: &str) -> String {
    format!("/rmh-cars/models/{slug}")
}

/* ── the body in line ── */

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The body in side view: what `buildSilhouette` of `car-hull.ts` gives.
struct Silhouette {
    outline: String,
    wheels: Vec<(f64, f64, f64)>,
    /// Its disc edge on: from, to, height, the mast's place and foot.
    rotor: Option<(f64, f64, f64, f64, f64)>,
    /// x, y, width, height.
    bounds: (f64, f64, f64, f64),
}

fn silhouette(body: &Body) -> Silhouette {
    let (mut crown, mut floor) = (Vec::new(), Vec::new());
    let (mut low, mut high) = (0.0_f64, 0.0_f64);
    for i in 0..60 {
        let t = f64::from(i) / 59.0;
        let x = r3(body.length * (0.5 - t));
        // The splines as they are, not clamped as a section is.
        let section = data::section_at(body, t);
        let (top, bottom) = (r3(-section.top), r3(-section.floor));
        crown.push(format!("{},{}", js(x), js(top)));
        floor.push(format!("{},{}", js(x), js(bottom)));
        low = low.min(top).min(bottom);
        high = high.max(top).max(bottom);
    }
    floor.reverse();
    let outline = format!("M{}L{}Z", crown.join("L"), floor.join("L"));
    let wheels: Vec<_> = data::wheels(body).into_iter().map(|(x, y, _, r)| (r3(x), r3(-y), r3(r))).collect();
    for &(_, cy, r) in &wheels {
        low = low.min(cy - r);
        high = high.max(cy + r);
    }
    let rotor = body.rotor.as_ref().map(|rotor| {
        let (x, y) = data::rotor_hub(body, rotor);
        let mast = r3(-data::section_at(body, rotor.t).top);
        low = low.min(r3(-y));
        (r3(x - rotor.radius), r3(x + rotor.radius), r3(-y), r3(x), mast)
    });
    Silhouette {
        outline,
        wheels,
        rotor,
        bounds: (r3(-body.length / 2.0), r3(low), r3(body.length), r3(high - low)),
    }
}

const NSS: &str = r#"vector-effect="non-scaling-stroke""#;

pub struct Elevation {
    /// One box for the whole fleet, at one scale.
    pub fleet: bool,
    pub dims: bool,
    pub title: Option<String>,
    pub class: &'static str,
    pub stroke: f64,
}

pub fn elevation(body: &Body, how: Elevation) -> impl IntoView {
    const DIM_GAP: f64 = 0.55;
    let s = silhouette(body);
    let (x, y, w, h) = if how.fleet {
        (-3.6, -3.1, 3.6 * 2.0, 3.1 + if how.dims { DIM_GAP + 0.25 } else { 0.12 })
    } else {
        let pad = body.length * 0.08;
        let (x, y, w, h) = s.bounds;
        (x - pad, y - pad, w + pad * 2.0, h + pad * 2.0 + if how.dims { DIM_GAP + 0.25 } else { 0.0 })
    };
    let stroke = js(how.stroke);
    let mut inner = String::new();
    if let Some(title) = &how.title {
        let _ = write!(inner, "<title>{}</title>", escaped(title));
    }
    let _ = write!(inner, r#"<path d="{}" stroke-width="{stroke}" {NSS}></path>"#, s.outline);
    if let Some((x1, x2, at, mast, foot)) = s.rotor {
        let (x1, x2, at, mast, foot) = (js(x1), js(x2), js(at), js(mast), js(foot));
        let _ = write!(
            inner,
            r#"<g stroke-width="{stroke}"><line x1="{x1}" y1="{at}" x2="{x2}" y2="{at}" {NSS}></line><line x1="{mast}" y1="{at}" x2="{mast}" y2="{foot}" {NSS}></line></g>"#
        );
    }
    for &(cx, cy, r) in &s.wheels {
        let (cx, cy, small, r) = (js(cx), js(cy), js(r * 0.3), js(r));
        let _ = write!(
            inner,
            r#"<g stroke-width="{stroke}"><circle cx="{cx}" cy="{cy}" r="{r}" {NSS}></circle><circle cx="{cx}" cy="{cy}" r="{small}" {NSS}></circle></g>"#
        );
    }
    let _ = write!(
        inner,
        r#"<line x1="{}" y1="0" x2="{}" y2="0" stroke-width="0.75" {NSS} opacity="0.55"></line>"#,
        js(x),
        js(x + w)
    );
    if how.dims {
        let half = body.length / 2.0;
        let y = DIM_GAP;
        let (a, b, up, down) = (js(-half), js(half), js(y - 0.18), js(y + 0.18));
        let (ya, yb, ym) = (js(y - 0.1), js(y + 0.1), js(y));
        let (ia, ib) = (js(-half + 0.28), js(half - 0.28));
        let _ = write!(
            inner,
            r#"<g stroke-width="1" {NSS}><line x1="{a}" y1="{ym}" x2="{b}" y2="{ym}" {NSS}></line><line x1="{a}" y1="{up}" x2="{a}" y2="{down}" {NSS}></line><line x1="{b}" y1="{up}" x2="{b}" y2="{down}" {NSS}></line><path d="M{ia} {ya}L{a} {ym}L{ia} {yb}M{ib} {ya}L{b} {ym}L{ib} {yb}" {NSS}></path></g>"#
        );
    }
    let role = how.title.is_some().then_some("img");
    let hidden = how.title.is_none().then_some("true");
    view! {
        <svg
            viewBox=format!("{} {} {} {}", js(x), js(y), js(w), js(h))
            class=how.class
            role=role
            aria-hidden=hidden
            focusable="false"
            preserveAspectRatio="xMidYMax meet"
            style="overflow:hidden"
            fill="none"
            stroke="currentColor"
            stroke-linejoin="round"
            stroke-linecap="round"
            inner_html=inner
        ></svg>
    }
}

/* ── the body from above ── */

fn points(points: &[(f64, f64)]) -> String {
    points.iter().map(|&(x, y)| format!("{},{}", js(r3(x)), js(r3(y)))).collect::<Vec<_>>().join("L")
}

pub fn plan(body: &Body, class: &'static str) -> impl IntoView {
    const SAMPLES: usize = 40;
    let single = body.axles.iter().any(|a| a.half_track == 0.0);
    let sections: Vec<_> = (0..SAMPLES).map(|i| data::section_at(body, i as f64 / (SAMPLES - 1) as f64)).collect();
    let max_top = sections.iter().fold(0.0_f64, |m, s| m.max(s.top));
    let belt = |top: f64| (top - 0.09).min(max_top * if body.rotor.is_some() { 0.5 } else { 0.58 });
    let right: Vec<(f64, f64)> =
        sections.iter().map(|s| (s.half_width, -body.length * (0.5 - s.t))).collect();
    let left: Vec<(f64, f64)> = right.iter().map(|&(x, y)| (-x, y)).collect();
    let cab: Vec<bool> = sections.iter().map(|s| !single && s.top - belt(s.top) > 0.2).collect();
    let first = cab.iter().position(|&c| c);
    let last = cab.iter().rposition(|&c| c);
    let (mut roof, mut screen, mut rear) = (String::new(), String::new(), String::new());
    if let (Some(first), Some(last)) = (first, last)
        && last > first
    {
        let slice = |a: usize, b: usize, k: f64| {
            let (mut r, mut l) = (Vec::new(), Vec::new());
            for i in a..=b {
                let w = sections[i].half_width * (1.0 - sections[i].crown) * k;
                r.push((w, right[i].1));
                l.push((-w, left[i].1));
            }
            l.reverse();
            format!("M{}L{}Z", points(&r), points(&l))
        };
        let n = (last - first) as f64;
        roof = slice(first, last, 1.0);
        screen = slice(first, first + 2.max(data::round(n * 0.22) as usize), 0.96);
        rear = slice(last - 2.max(data::round(n * 0.16) as usize), last, 0.96);
    }
    // The box: as wide as the body, its tyres and its disc.
    let mut half_wide = (0..=12).fold(0.0_f64, |m, i| m.max(data::section_at(body, f64::from(i) / 12.0).half_width));
    for axle in body.axles {
        half_wide = half_wide.max(axle.half_track + 0.16);
    }
    let mut half = body.length / 2.0;
    let mut wide = half_wide;
    if let Some(rotor) = &body.rotor {
        let (x, _) = data::rotor_hub(body, rotor);
        wide = wide.max(rotor.radius);
        half = half.max(x.abs() + rotor.radius);
    }
    let pad = 0.12;
    let (width, height) = (r3(wide * 2.0 + pad * 2.0), r3(half * 2.0 + pad * 2.0));
    let view_box = format!("{} {} {} {}", js(r3(-wide - pad)), js(r3(-half - pad)), js(width), js(height));

    let mut inner = String::new();
    let mut tyres = Vec::new();
    for axle in body.axles {
        let y = -body.length * (0.5 - axle.t);
        let sides: &[f64] = if axle.half_track == 0.0 { &[0.0] } else { &[1.0, -1.0] };
        tyres.extend(sides.iter().map(|side| (r3(side * axle.half_track), r3(y), axle.radius)));
    }
    for &(x, y, r) in &tyres {
        let _ = write!(
            inner,
            r#"<rect class="pl-tyre" x="{}" y="{}" width="0.24" height="{}" rx="0.05"></rect>"#,
            js(r3(x - 0.12)),
            js(r3(y - r)),
            js(r3(r * 2.0))
        );
    }
    let mut ring = right.clone();
    ring.extend(left.iter().rev());
    let outline = format!("M{}Z", points(&ring));
    let _ = write!(inner, r#"<path class="pl-body" d="{outline}"></path>"#);
    if single {
        let y = js(r3(tyres.first().map_or(0.0, |t| t.1)));
        let _ = write!(inner, r#"<line class="pl-bars" x1="-0.38" y1="{y}" x2="0.38" y2="{y}"></line>"#);
    } else {
        for (class, d) in [("pl-roof", &roof), ("pl-glass", &screen), ("pl-glass", &rear)] {
            if !d.is_empty() {
                let _ = write!(inner, r#"<path class="{class}" d="{d}"></path>"#);
            }
        }
        let _ = write!(inner, r#"<path class="pl-ink" d="{outline}"></path>"#);
        let (nose, tail) = (right[1], right[SAMPLES - 2]);
        for (class, (x, y), k, dy, rx, ry) in [
            ("pl-lamp", nose, 0.7, 0.06, "0.13", "0.07"),
            ("pl-lamp", (-nose.0, nose.1), 0.7, 0.06, "0.13", "0.07"),
            ("pl-tail", tail, 0.72, -0.05, "0.12", "0.05"),
            ("pl-tail", (-tail.0, tail.1), 0.72, -0.05, "0.12", "0.05"),
        ] {
            let _ = write!(
                inner,
                r#"<ellipse class="{class}" cx="{}" cy="{}" rx="{rx}" ry="{ry}"></ellipse>"#,
                js(r3(x * k)),
                js(r3(y + dy))
            );
        }
    }
    if let Some(rotor) = &body.rotor {
        let (x, _) = data::rotor_hub(body, rotor);
        let (at, r, minus) = (js(r3(-x)), js(rotor.radius), js(-rotor.radius));
        let _ = write!(
            inner,
            r#"<g class="pl-rotor"><circle cx="0" cy="{at}" r="{r}"></circle><line x1="{minus}" y1="{at}" x2="{r}" y2="{at}"></line><line x1="0" y1="{}" x2="0" y2="{}"></line><circle class="pl-hub" cx="0" cy="{at}" r="0.1"></circle></g>"#,
            js(r3(-x - rotor.radius)),
            js(r3(-x + rotor.radius))
        );
    }
    view! {
        <svg
            viewBox=view_box
            class=format!("cw-plan {class}")
            data-livery=body.slug
            aria-hidden="true"
            focusable="false"
            style=format!("--pw:{};--ph:{}", js(width), js(height))
            inner_html=inner
        ></svg>
    }
}

/* ── the turntable ── */

/// The stage's own sheet, which Vite gives the React page with the stage's chunk.
pub fn stage_sheet() -> impl IntoView {
    view! { <style inner_html=include_str!("../../../../../components/rideshare/cars/cars.css")></style> }
}

/// `CarSilhouette`: what stands on the stage without a GPU, and until the script has made the canvas.
pub fn flat_car(body: &Body, title: String) -> impl IntoView {
    let s = silhouette(body);
    let pad = body.length * 0.06;
    let (x, y, w, h) = s.bounds;
    let mut inner = format!("<title>{}</title>", escaped(&title));
    let _ = write!(
        inner,
        r#"<path d="{}" fill="currentColor" fill-opacity="0.08" stroke="currentColor" stroke-opacity="0.55" stroke-width="1.25" stroke-linejoin="round" {NSS}></path>"#,
        s.outline
    );
    if let Some((x1, x2, at, mast, foot)) = s.rotor {
        let (x1, x2, at, mast, foot) = (js(x1), js(x2), js(at), js(mast), js(foot));
        let _ = write!(
            inner,
            r#"<g stroke="currentColor" stroke-opacity="0.4" stroke-width="1" stroke-linecap="round"><line x1="{x1}" y1="{at}" x2="{x2}" y2="{at}" {NSS}></line><line x1="{mast}" y1="{at}" x2="{mast}" y2="{foot}" {NSS}></line></g>"#
        );
    }
    for (cx, cy, r) in s.wheels {
        let _ = write!(
            inner,
            r#"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="currentColor" stroke-opacity="0.5" stroke-width="1.1" {NSS}></circle>"#,
            js(cx),
            js(cy),
            js(r)
        );
    }
    view! {
        <svg
            viewBox=format!("{} {} {} {}", js(x - pad), js(y - pad), js(w + pad * 2.0), js(h + pad * 2.0))
            class="size-full p-6 text-site-text"
            role="img"
            inner_html=inner
        ></svg>
    }
}

/// What the turntable says about one body: its name on the canvas, its caption and its buttons.
pub struct Plate {
    pub description: String,
    pub plate: String,
    pub flat: String,
    pub left: String,
    pub reset: String,
    pub right: String,
}

pub fn plate(body: &Body) -> Plate {
    let cars = use_t("c-rmh-cars");
    let t = use_t("c-rideshare");
    let name = body.name;
    let description = cars
        .with(
            "stage-description-wire",
            "{{name}}, drawn as a wireframe on a turntable. {{blurb}}",
            &[("name", &name), ("blurb", &words(body.slug).blurb)],
        )
        .into_owned();
    Plate {
        description,
        plate: t.with("cars-stage-plate", "{{name}} on the turntable", &[("name", &name)]).into_owned(),
        flat: t.with("cars-stage-plate-flat", "{{name}}, in side elevation", &[("name", &name)]).into_owned(),
        left: t.with("cars-turn-left", "Turn {{name}} left", &[("name", &name)]).into_owned(),
        reset: t.s("cars-reset-view", "Reset the view").to_owned(),
        right: t.with("cars-turn-right", "Turn {{name}} right", &[("name", &name)]).into_owned(),
    }
}

const STAGE_BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger text-site-text hover:bg-site-bg-subtle size-9 pointer-coarse:size-11";

fn stage_button(turn: &'static str, label: String, icon: &'static str, paths: &'static str) -> impl IntoView {
    view! {
        <button data-slot="button" data-variant="ghost" data-size="icon-sm" class=STAGE_BUTTON title=label.clone() aria-label=label data-turn=turn type="button">
            <svg
                xmlns="http://www.w3.org/2000/svg"
                width="24"
                height="24"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                class=format!("lucide lucide-{icon} size-4")
                aria-hidden="true"
                inner_html=paths
            ></svg>
        </button>
    }
}

/// `Turntable.tsx` around `LiquidCarStage.tsx`, as it stands before the script puts the canvas on it.
pub fn turntable(index: usize, class: &'static str) -> impl IntoView {
    let body = &BODIES[index];
    let p = plate(body);
    let drawing = flat_car(body, p.description.clone());
    view! {
        <div class=format!("rmhc-site-tokens rmhc-turntable {class}")>
            <div class="flex flex-col gap-3" data-stage=body.slug data-description=p.description data-flat=p.flat>
                <div class="rmhcar-stage rounded-site">{drawing}</div>
                <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-1">
                    <p class="text-xs text-site-text-muted">{p.plate}</p>
                    <div class="flex items-center gap-1">
                        {stage_button("left", p.left, "rotate-ccw", r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"></path><path d="M3 3v5h5"></path>"#)}
                        {stage_button("home", p.reset, "undo-2", r#"<path d="M9 14 4 9l5-5"></path><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5 5.5 5.5 0 0 1-5.5 5.5H11"></path>"#)}
                        {stage_button("right", p.right, "rotate-cw", r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"></path><path d="M21 3v5h-5"></path>"#)}
                    </div>
                </div>
            </div>
        </div>
    }
}

/* ── the site's controls ── */

macro_rules! tab_class {
    ($state:literal, $after:literal) => {
        concat!(
            "min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium transition-colors duration-(--m8) ease-(--m4-curve) pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-40 in-[.site-shell]:min-w-11 in-[.site-shell]:justify-center in-[.site-shell]:px-4 ",
            $state,
            " relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] ",
            $after
        )
    };
}

const TAB_ON: &str = tab_class!("text-site-text", "after:opacity-100");
const TAB_OFF: &str = tab_class!("text-site-text-muted hover:text-site-text", "after:opacity-0");

pub struct Tab {
    pub id: String,
    pub label: String,
}

pub struct Tabs {
    /// What the script knows the strip by.
    pub name: &'static str,
    pub label: &'static str,
    pub tabs: Vec<Tab>,
    pub chosen: usize,
    /// The strip switches panels `<base>-panel-<id>`.
    pub panels: Option<&'static str>,
    pub class: &'static str,
}

pub fn tabs(strip: Tabs) -> impl IntoView {
    let class = if strip.class.is_empty() {
        "relative w-full min-w-0".to_owned()
    } else {
        format!("relative w-full min-w-0 {}", strip.class)
    };
    let style = format!("--tab-i:{};--tab-n:{}", strip.chosen, strip.tabs.len());
    let (name, panels, chosen) = (strip.name, strip.panels, strip.chosen);
    let buttons = strip
        .tabs
        .into_iter()
        .enumerate()
        .map(|(i, tab)| {
            let on = i == chosen;
            let base = panels.unwrap_or(name);
            view! {
                <button
                    id=format!("{base}-tab-{}", tab.id)
                    type="button"
                    role="tab"
                    aria-selected=on.to_string()
                    aria-controls=panels.map(|base| format!("{base}-panel-{}", tab.id))
                    tabindex=if on { "0" } else { "-1" }
                    data-tab-active=on.to_string()
                    data-id=tab.id
                    class=if on { TAB_ON } else { TAB_OFF }
                >
                    <span class="liquid-tabs__label relative z-1">{tab.label}</span>
                </button>
            }
        })
        .collect_view();
    view! {
        <div
            role="tablist"
            aria-label=strip.label
            data-slot="liquid-tabs"
            data-tab-size="default"
            data-tab-fit="content"
            data-tab-appearance="rule"
            data-fade-start="false"
            data-fade-end="false"
            data-tabs=name
            class=class
            style=style
        >
            <span aria-hidden="true" data-tab-indicator="">
                <span data-tab-indicator-slice="start"></span>
                <span data-tab-indicator-slice="mid"></span>
                <span data-tab-indicator-slice="end"></span>
            </span>
            {buttons}
        </div>
    }
}

pub struct Slider {
    pub id: &'static str,
    pub label: &'static str,
    pub min: u32,
    pub max: u32,
    pub value: u32,
}

/// `Slider` with one thumb, over a whole-number range.
pub fn slider(s: Slider) -> impl IntoView {
    let percent = f64::from(s.value - s.min) / f64::from(s.max - s.min) * 100.0;
    let offset = 8.0 - percent / 50.0 * 8.0;
    view! {
        <span
            data-slot="slider"
            data-orientation="horizontal"
            class="relative flex h-11 w-full touch-none items-center select-none data-disabled:opacity-50 data-[orientation=vertical]:h-full data-[orientation=vertical]:min-h-44 data-[orientation=vertical]:w-11 data-[orientation=vertical]:flex-col"
            id=s.id
        >
            <span data-slot="slider-track" data-orientation="horizontal" class="bg-site-border relative grow overflow-hidden rounded-full data-[orientation=horizontal]:h-1 data-[orientation=horizontal]:w-full data-[orientation=vertical]:h-full data-[orientation=vertical]:w-1">
                <span data-slot="slider-range" class="bg-site-accent absolute" style=format!("top:0;bottom:0;left:0%;right:{}%", js(100.0 - percent))></span>
            </span>
            <span style=format!("position:absolute;left:calc({}% + {}px);transform:translateX(-50%)", js(percent), js(offset))>
                <span
                    role="slider"
                    data-slot="slider-thumb"
                    data-orientation="horizontal"
                    tabindex="0"
                    aria-valuemin=s.min
                    aria-valuemax=s.max
                    aria-valuenow=s.value
                    aria-orientation="horizontal"
                    aria-label=s.label
                    class="bg-site-accent block size-4 shrink-0 cursor-grab rounded-full border-2 border-site-bg shadow-sm transition-transform duration-(--m1) ease-[ease] hover:scale-110 active:cursor-grabbing data-disabled:pointer-events-none motion-reduce:transition-none motion-reduce:hover:scale-100"
                ></span>
            </span>
        </span>
    }
}

/// `Switch`, off.
pub fn switch(label: &'static str) -> impl IntoView {
    view! {
        <span class="inline-flex shrink-0">
            <button
                type="button"
                role="switch"
                aria-checked="false"
                data-slot="switch"
                class="relative block h-5 w-11 shrink-0 rounded-full bg-site-border transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] cursor-pointer"
                aria-label=label
            >
                <span
                    aria-hidden="true"
                    class="absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none translate-x-0"
                ></span>
            </button>
        </span>
    }
}

pub const CROWN: &str = r#"<path d="M9 34 L5 15 L18 25 L24 10 L32 23 L40 10 L46 25 L59 15 L55 34 Z" stroke-width="1.8" data-draw="" pathLength="1"></path><path d="M9 34 H55 V40 H9 Z" stroke-width="1.8" data-draw="" pathLength="1"></path><path d="M32 2 V9 M28.5 5.5 H35.5" stroke-width="1.6" data-draw="" pathLength="1"></path>"#;

/// The coach-door crown.
pub fn crown(class: &'static str, solid: bool) -> impl IntoView {
    let (stroke, fill) =
        if solid { ("currentColor", "currentColor") } else { ("url(#rmhc-gilt)", "url(#rmhc-boss)") };
    let pearls: String = [("5", "15", "2.4"), ("24", "10", "2.4"), ("40", "10", "2.4"), ("59", "15", "2.4"), ("20", "37", "1.6"), ("32", "37", "1.6"), ("44", "37", "1.6")]
        .iter()
        .map(|(x, y, r)| format!(r#"<circle cx="{x}" cy="{y}" r="{r}"></circle>"#))
        .collect();
    let inner = format!(
        r#"<g fill="none" stroke="{stroke}" stroke-linejoin="round" stroke-linecap="round">{CROWN}</g><g fill="{fill}">{pearls}</g>"#
    );
    view! { <svg viewBox="0 0 64 44" class=class aria-hidden="true" focusable="false" inner_html=inner></svg> }
}
