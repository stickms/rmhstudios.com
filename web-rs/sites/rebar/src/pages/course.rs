//! `/rebar-rutabaga/menu/:course` (`CoursePage.tsx`, `course-layers.tsx`, `Specimen.tsx`): one course as a specimen in
//! its own world. Nine pages, one template. Drawn whole and still; `browser/course.rs` adds what moves and is chosen.

mod specimen;
mod words;

use std::f64::consts::PI;
use std::fmt::Write;

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{Locale, T, use_t};
use site_ui::pages::{Answers, Drawn, Head, drawn};

use super::menu::sentences;
use super::menu::words::{course_text, juice_pairing, technique_text};
use crate::data::course_field::{
    CourseField, HOUSE, WorldPicture, bearing_deg, compass, field, great_circle_km, km_to_cacao_belt, layers,
    picture_src, season_now,
};
use crate::data::hours::stockholm_now;
use crate::data::menu::{COURSES, Technique};
use crate::data::specimen::{hash_id, lump_path, title_size, weight_axis, year_axis};
use crate::data::theme::course_theme_vars;
use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Ribbon, Scribble, Splat, Star, Wobble, arrow_path, blob_path, blob_points,
    bolt_path, jitter_polygon_css, js_round, num, polygon_css, ribbon_path, rng, scribble_path, splat_css,
    starburst_css, tape_css, wobble_line,
};
use crate::shell::{now_ms, one_decimal};

/// The head's English names, as the React route has them.
fn head_name(id: &str) -> &'static str {
    match id {
        "birch-caviar" => "Birch Sap Caviar",
        "rye-espuma" => "Rye Air, Cultured Butter Gel",
        "oyster-reverse" => "Oyster, Reverse-Spherified",
        "rutabaga-400" => "Rutabaga Sphere, 400 Days",
        "cod-nitro" => "Cod Collar, Koji, Nitro",
        "marrow-pearls" => "Bone Marrow Pearls, Lingonberry",
        "reindeer-smoke" => "Reindeer, Juniper Smoke Sphere",
        "cloudberry-frozen" => "Cloudberry, Frozen Reverse",
        _ => "Gravel",
    }
}

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    let id = COURSES.iter().map(|c| c.id).find(|id| *id == address.param("course"))?;
    let name = head_name(id);
    let head = Head {
        title: format!("{name} — Rebar & Rutabaga"),
        description: format!(
            "{name}: one of nine spherified courses at Rebar & Rutabaga, a tasting room in a 1963 Göteborg rebar foundry."
        ),
        path: format!("/rebar-rutabaga/menu/{id}"),
        ..Head::default()
    };
    Some(drawn(crate::shell::framed(address, page(id)))?.with_head(head))
}

/// `Intl.DateTimeFormat(lang, { month: 'short' })`, for the site's nine languages.
fn months_short(code: &str) -> [&'static str; 12] {
    match code {
        "zh" => ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
        "ar" => [
            "يناير",
            "فبراير",
            "مارس",
            "أبريل",
            "مايو",
            "يونيو",
            "يوليو",
            "أغسطس",
            "سبتمبر",
            "أكتوبر",
            "نوفمبر",
            "ديسمبر",
        ],
        "hi" => ["जन॰", "फ़र॰", "मार्च", "अप्रैल", "मई", "जून", "जुल॰", "अग॰", "सित॰", "अक्टू॰", "नव॰", "दिस॰"],
        "es" => ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"],
        "fr" => ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."],
        "pt" => ["jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.", "dez."],
        "ru" => ["янв.", "февр.", "март", "апр.", "май", "июнь", "июль", "авг.", "сент.", "окт.", "нояб.", "дек."],
        "ja" => ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
        _ => ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
    }
}

/// The same, `{ month: 'long' }`.
fn months_long(code: &str) -> [&'static str; 12] {
    match code {
        "zh" => ["一月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月"],
        "ar" => [
            "يناير",
            "فبراير",
            "مارس",
            "أبريل",
            "مايو",
            "يونيو",
            "يوليو",
            "أغسطس",
            "سبتمبر",
            "أكتوبر",
            "نوفمبر",
            "ديسمبر",
        ],
        "hi" => ["जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून", "जुलाई", "अगस्त", "सितंबर", "अक्टूबर", "नवंबर", "दिसंबर"],
        "es" => [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        "fr" => [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ],
        "pt" => [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
        "ru" => [
            "январь",
            "февраль",
            "март",
            "апрель",
            "май",
            "июнь",
            "июль",
            "август",
            "сентябрь",
            "октябрь",
            "ноябрь",
            "декабрь",
        ],
        "ja" => ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
        _ => [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
    }
}

/// m:ss
fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A torn-paper outline for a text field, as the custom property its `::before` reads.
fn tear(seed: u32, depth: f64) -> String {
    format!("--tear:{}", jitter_polygon_css(Jitter { seed, tear: depth, per_side: 22, t: 0.0 }))
}

fn clip(seed: u32, points: usize, roughness: f64, spikes: f64) -> String {
    polygon_css(Poly { seed, points, roughness, spikes, t: 0.0 })
}

/// A picture of the course's world at its own widths: a cut-out floats free, anything else is masked to a lump.
struct Img<'a> {
    id: &'static str,
    p: WorldPicture,
    seed: u32,
    eager: bool,
    class: &'a str,
    style: Option<String>,
    sizes: &'a str,
}

fn img<'a>(id: &'static str, p: WorldPicture, seed: u32, class: &'a str) -> Img<'a> {
    Img { id, p, seed, eager: false, class, style: None, sizes: "(max-width: 820px) 34vw, 18vw" }
}

impl Img<'_> {
    fn view(self) -> AnyView {
        let Img { id, p, seed, eager, class, style, sizes } = self;
        let src = picture_src(id, p.name, p.base, p.single);
        let srcset = (!p.single)
            .then(|| format!("{src} {}w, {} {}w", p.base, picture_src(id, p.name, p.base * 2, false), p.base * 2));
        let mask = (!p.cut).then(|| format!("clip-path:{}", clip(seed, 110, 0.18, 0.035)));
        let style = match (style, mask) {
            (Some(style), Some(mask)) => Some(format!("{style};{mask}")),
            (style, mask) => style.or(mask),
        };
        view! {
            <img class=class.to_owned() src=src srcset=srcset sizes=sizes.to_owned() width=p.w height=p.h alt=""
                aria-hidden="true" loading=if eager { "eager" } else { "lazy" } decoding="async" style=style/>
        }
        .into_any()
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Starburst,
    Splat,
    Tape,
    Lump,
    Bolt,
    Ribbon,
    Scribble,
    Arrow,
    Confetti,
}

impl Kind {
    const fn name(self) -> &'static str {
        match self {
            Kind::Starburst => "starburst",
            Kind::Splat => "splat",
            Kind::Tape => "tape",
            Kind::Lump => "lump",
            Kind::Bolt => "bolt",
            Kind::Ribbon => "ribbon",
            Kind::Scribble => "scribble",
            Kind::Arrow => "arrow",
            Kind::Confetti => "confetti",
        }
    }
}

/// A shape cut from paper or drawn by hand, all straight steps. Colour and place come from the class.
fn shape(kind: Kind, seed: u32, class: &str) -> AnyView {
    let classes = format!("rc-shape rc-shape-{} {class}", kind.name());
    let cut = |path: String| {
        view! { <span class=classes.clone() aria-hidden="true" style=format!("clip-path:{path}")></span> }.into_any()
    };
    let drawn = |boxed: &'static str, inner: AnyView| {
        view! { <svg class=classes.clone() viewBox=boxed aria-hidden="true" preserveAspectRatio="none">{inner}</svg> }
            .into_any()
    };
    let filled = |d: String| view! { <path d=d></path> }.into_any();
    match kind {
        Kind::Starburst => cut(starburst_css(Star {
            seed,
            rays: 9 + (seed % 7) as usize,
            inner: 0.5,
            jitter: 0.3,
            ..Default::default()
        })),
        Kind::Splat => cut(splat_css(Splat { seed, fingers: 6 + (seed % 4) as usize, ..Default::default() })),
        Kind::Tape => cut(tape_css(seed)),
        Kind::Lump => cut(clip(seed, 110, 0.26, 0.05)),
        Kind::Bolt => drawn(
            "0 0 200 100",
            filled(bolt_path(Bolt { seed, x1: 8.0, y1: 50.0, x2: 192.0, y2: 50.0, w: 9.0, teeth: 6 })),
        ),
        Kind::Ribbon => drawn(
            "0 0 300 60",
            filled(ribbon_path(Ribbon {
                seed,
                x1: 6.0,
                y1: 30.0,
                x2: 294.0,
                y2: 30.0,
                w: 26.0,
                amp: Some(12.0),
                t: 0.0,
            })),
        ),
        Kind::Scribble => {
            let line = scribble_path(Scribble { seed, x: 6.0, y: 6.0, w: 188.0, h: 68.0, loops: 10 });
            drawn("0 0 200 80", view! { <path d=line fill="none"></path> }.into_any())
        }
        Kind::Arrow => drawn(
            "0 0 200 80",
            filled(arrow_path(Arrow { seed, x1: 8.0, y1: 50.0, x2: 190.0, y2: 30.0, w: 5.0, head: 3.0 })),
        ),
        Kind::Confetti => {
            let mut r = rng(seed);
            let bits: Vec<_> = (0..22_u32)
                .map(|i| {
                    let (x, y, size) = (8.0 + r.next() * 284.0, 8.0 + r.next() * 184.0, 3.0 + r.next() * 6.0);
                    let d = lump_path(x, y, size, seed.wrapping_add(i * 7), 7, 0.45);
                    view! { <path d=d class=format!("rc-bit rc-bit-{}", i % 5)></path> }
                })
                .collect();
            drawn("0 0 300 200", bits.into_any())
        }
    }
}

/// A middle picture: a picture of the course's world standing on two drifting cut-paper shapes.
fn mid(id: &'static str, p: WorldPicture, seed: u32, class: &str, shapes: (Kind, Kind)) -> impl IntoView + use<> {
    view! {
        <div class=format!("rc-fill {class}") aria-hidden="true">
            {shape(shapes.0, seed, "rc-fill-lump rc-fill-lump-a")}
            {shape(shapes.1, seed.wrapping_add(31), "rc-fill-lump rc-fill-lump-b")}
            {img(id, p, seed.wrapping_add(7), "rc-fill-img").view()}
        </div>
    }
}

/// A foreground cut-out, pinned over the edge of a slip.
fn cut(id: &'static str, p: WorldPicture, seed: u32, class: &str) -> impl IntoView + use<> {
    view! {
        <span class=format!("rc-cut {class}") aria-hidden="true">
            {Img { sizes: "160px", ..img(id, p, seed, "rc-cut-img") }.view()}
        </span>
    }
}

/// A long passage as a column broken into fragments: sentences grouped up to about `max` words.
fn frags(text: &str, class: &str, max: usize, lead: Option<AnyView>, between: Vec<AnyView>) -> impl IntoView + use<> {
    let mut groups: Vec<String> = Vec::new();
    let mut current = String::new();
    for sentence in sentences(text, &['.', '!', '?', '؟', '…']) {
        let joined = format!("{current} {sentence}").trim().to_owned();
        if !current.is_empty() && joined.split_whitespace().count() > max {
            groups.push(std::mem::replace(&mut current, sentence));
        } else {
            current = joined;
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }
    let mut between = between.into_iter();
    let parts: Vec<_> = groups
        .into_iter()
        .enumerate()
        .map(|(i, group)| {
            // a small picture of the course's world set into the column before every fragment but the first
            let inset = (i > 0).then(|| between.next()).flatten();
            view! { {inset}<p class=format!("rc-frag rc-frag-{}", i % 4)>{group}</p> }
        })
        .collect();
    view! { <div class=format!("rc-frags {class}")>{lead}{parts}</div> }
}

/// A ransom note: every letter its own face and colour; a joined script is cut by word.
fn ransom(text: &str) -> impl IntoView + use<> {
    let rtl = text.chars().any(|c| ('\u{590}'..='\u{8ff}').contains(&c));
    let mut runs: Vec<(bool, String)> = Vec::new();
    for c in text.chars() {
        match runs.last_mut() {
            Some((space, run)) if *space == c.is_whitespace() => run.push(c),
            _ => runs.push((c.is_whitespace(), c.to_string())),
        }
    }
    let mut k = 0_u32;
    let parts: Vec<AnyView> = runs
        .into_iter()
        .map(|(space, word)| {
            if space {
                return word.into_any();
            }
            if rtl {
                k += 1;
                return view! { <span class=format!("rc-rn-w rc-rn rc-rn-{}", (k * 7) % 6)>{word}</span> }.into_any();
            }
            let letters: Vec<_> = word
                .chars()
                .map(|letter| {
                    k += 1;
                    view! { <span class=format!("rc-rn rc-rn-{}", (k * 7) % 6)>{letter.to_string()}</span> }
                })
                .collect();
            view! { <span class="rc-rn-w">{letters}</span> }.into_any()
        })
        .collect();
    view! { <span dir=if rtl { "rtl" } else { "ltr" } class="rc-rn-run">{parts}</span> }
}

/// Words along a wobbling path, with the same words beside it for assistive technology.
fn wavy(text: String, seed: u32, uid: String) -> impl IntoView {
    let path =
        wobble_line(Wobble { seed, x1: 6.0, y1: 34.0, x2: 594.0, y2: 30.0, amp: Some(14.0), step: Some(6.0), t: 0.0 });
    view! {
        <span class="rc-wavy ">
            <span class="rc-vh">{text.clone()}</span>
            <svg viewBox="0 0 600 60" aria-hidden="true" preserveAspectRatio="xMinYMid meet">
                <path id=uid.clone() d=path fill="none"></path>
                <text><textPath href=format!("#{uid}")>{text}</textPath></text>
            </svg>
        </span>
    }
}

fn polygon(points: &[(f64, f64)]) -> String {
    let parts: Vec<String> = points.iter().map(|(x, y)| format!("{x:.1}% {y:.1}%")).collect();
    format!("polygon({})", parts.join(", "))
}

/// A speech balloon: a lumpy outline with a tail cut down to the bottom inline-start corner.
fn balloon_css(seed: u32, tail: f64) -> String {
    let points: Vec<(f64, f64)> = blob_points(Blob {
        seed,
        cx: 50.0,
        cy: 44.0,
        r: 45.0,
        points: 96,
        roughness: 0.08,
        spikes: 0.012,
        aspect: 1.1,
        t: 0.0,
    })
    .into_iter()
    .map(|(x, y)| (x.clamp(0.0, 100.0), y.clamp(0.0, 88.0)))
    .collect();
    let mut k = 0;
    let mut best = f64::INFINITY;
    for (i, &(x, y)) in points.iter().enumerate() {
        let d = (x - (tail + 12.0)).abs() + (y - 88.0).abs() * 2.0;
        if d < best {
            (best, k) = (d, i);
        }
    }
    let (x, y) = points[k];
    let mut out = points[..k].to_vec();
    out.extend([(x + 7.0, y), (tail, 100.0), (x - 3.0, y)]);
    out.extend_from_slice(&points[k + 1..]);
    polygon(&out)
}

/// A luggage tag: a torn-edged card whose inline-start end is cut to a point.
fn tag_css(seed: u32) -> String {
    let mut r = rng(seed);
    let mut points = vec![(0.0, 50.0)];
    let x = (r.next() - 0.5) * 1.6;
    points.push((9.0 + x, 2.0));
    for i in 1..=8 {
        let x = 9.0 + f64::from(i) * 11.3 + (r.next() - 0.5) * 1.6;
        points.push((x, 1.0 + r.next() * 2.0));
    }
    for i in 1..=6 {
        points.push((99.0 - r.next() * 2.0, f64::from(i) / 6.0 * 98.0));
    }
    for i in (1..=8).rev() {
        let x = 9.0 + f64::from(i) * 11.3 + (r.next() - 0.5) * 1.6;
        points.push((x, 98.0 + r.next() * 2.0));
    }
    points.push((9.0 + (r.next() - 0.5) * 1.6, 98.0));
    polygon(&points)
}

/// The bath as a lumpy dial, drawn full; the script fills it as it is scrolled past.
fn bath_dial(t: T, sec: u32, seed: u32) -> impl IntoView {
    let ring = blob_path(Blob {
        seed,
        cx: 60.0,
        cy: 60.0,
        r: 50.0,
        points: 130,
        roughness: 0.24,
        spikes: 0.06,
        ..Default::default()
    });
    let core = blob_path(Blob {
        seed: seed.wrapping_add(1),
        cx: 60.0,
        cy: 60.0,
        r: 36.0,
        points: 110,
        roughness: 0.3,
        spikes: 0.06,
        ..Default::default()
    });
    let said = if sec == 0 {
        t.s("course.noBath", "No bath: set by cold or folded in").to_owned()
    } else {
        t.with("course.bathTime", "Time in the bath: {{time}}", &[("time", &clock(sec))]).into_owned()
    };
    view! {
        <div class="rp-ring" data-sec=sec>
            <svg viewBox="0 0 120 120" width="132" height="132" aria-hidden="true">
                <path d=core fill="var(--c-hot3)"></path>
                <path d=ring.clone() fill="none" stroke="var(--c-field-ink)" stroke-opacity="0.35" stroke-width="7"></path>
                <path d=ring fill="none" stroke="var(--c-hot2)" stroke-width="7" pathLength="1" stroke-dasharray="1"
                    stroke-dashoffset="0"></path>
            </svg>
            <span class="rp-ring-n">{if sec == 0 { "·".to_owned() } else { clock(sec) }}</span>
            <span class="rp-ring-k">{said}</span>
        </div>
    }
}

/// Four hundred days in salt, a tick a day, the last fourteen lit.
fn salt_strip(t: T) -> impl IntoView {
    let mut r = rng(400);
    let (mut old, mut fresh) = (String::new(), String::new());
    let base = |x: f64| 10.5 + 5.0 * (x / 61.0).sin() + 3.0 * (x / 23.0 + 1.3).sin() + 1.2 * (x / 7.3).sin();
    for i in 0..400 {
        let x = f64::from(i) * 2.0 + 1.0;
        let y0 = base(x);
        let h = if i % 10 == 0 { 16.0 } else { 9.0 + r.next() * 3.0 };
        let lean = (r.next() - 0.5) * 1.6;
        let to = if i >= 386 { &mut fresh } else { &mut old };
        let _ = write!(to, "M{x} {y0:.2}L{:.2} {:.2}L{:.2} {:.2}", x + lean / 2.0, y0 + h / 2.0, x + lean, y0 + h);
    }
    view! {
        <figure class="rp-salt">
            <svg viewBox="0 0 800 46" preserveAspectRatio="none" aria-hidden="true" width="100%" height="46">
                <path d=old stroke="var(--c-field-ink)" stroke-opacity="0.55" stroke-width="1" fill="none"></path>
                <path d=fresh stroke="var(--c-hot2)" stroke-width="2" fill="none"></path>
            </svg>
            <figcaption>{t.s("course.salt", "400 days in salt, a tick a day. The last fourteen are lit.")}</figcaption>
        </figure>
    }
}

/// The month strip: twelve lumps, the ingredient's months filled and marked.
fn season_strip(t: T, months: &[u32], seed: u32, code: &str, now: u32) -> impl IntoView + use<> {
    let items: Vec<_> = (1..=12_u32)
        .zip(months_short(code))
        .map(|(m, name)| {
            let on = months.contains(&m);
            let label = if on {
                t.with("course.max.monthIn", "{{month}}, in its months", &[("month", &name)]).into_owned()
            } else {
                name.to_owned()
            };
            let d = lump_path(0.0, 0.0, if on { 16.0 } else { 12.0 }, seed.wrapping_add(m * 13), 11, 0.22);
            view! {
                <li data-on=if on { "true" } else { "false" } data-now=if m == now { "true" } else { "false" }
                    aria-label=label>
                    <span class="rc-mo" aria-hidden="true">
                        <svg viewBox="-20 -20 40 40"><path d=d></path></svg>
                    </span>
                    <span aria-hidden="true">{format!("{}{name}", if on { "✱ " } else { "" })}</span>
                </li>
            }
        })
        .collect();
    view! { <ol class="rc-months">{items}</ol> }
}

/// Whether the ingredient is in its months, said for `month`.
fn season_said(t: T, months: &[u32], month: u32, code: &str) -> String {
    let (in_season, until) = season_now(months, month);
    let name = months_long(code)[(month.clamp(1, 12) - 1) as usize];
    if in_season {
        t.with("course.max.seasonIn", "✱ In its months now, in {{month}}.", &[("month", &name)])
    } else if until == 1 {
        t.with("course.max.seasonOutOne", "○ Out of its months in {{month}}. Back next month.", &[("month", &name)])
    } else {
        t.with(
            "course.max.seasonOut",
            "○ Out of its months in {{month}}. Back in {{n}} months.",
            &[("month", &name), ("n", &until)],
        )
    }
    .into_owned()
}

/// The route home on a scrawled map: Göteborg, the place, a wobbling road between, its length on a log scale.
fn route_scrawl(seed: u32, bearing: f64, km: f64, place: &'static str, home: &'static str) -> impl IntoView {
    let r = 18.0 + 92.0 * ((1.0 + km).log10() / 5000_f64.log10());
    let a = bearing * PI / 180.0;
    let (ox, oy) = (130.0, 96.0);
    let x = ox + a.sin() * r * 1.05;
    let y = oy - a.cos() * r * 0.62;
    let road = wobble_line(Wobble { seed, x1: ox, y1: oy, x2: x, y2: y, amp: Some(9.0), step: Some(3.0), t: 0.0 });
    let here = lump_path(ox, oy, 7.0, seed.wrapping_add(1), 11, 0.3);
    let there = lump_path(x, y, 9.0, seed.wrapping_add(2), 11, 0.35);
    let coast = wobble_line(Wobble {
        seed: seed.wrapping_add(3),
        x1: 8.0,
        y1: 10.0,
        x2: 70.0,
        y2: 186.0,
        amp: Some(14.0),
        step: Some(3.0),
        t: 0.0,
    });
    // The two labels never share a row.
    let down = y > oy + 4.0;
    // Centre a label on `x` but keep it inside the map.
    let fit = |x: f64, label: &str| {
        let half = f64::min(124.0, label.encode_utf16().count() as f64 * 7.8 / 2.0);
        f64::min(256.0 - half, f64::max(4.0 + half, x))
    };
    view! {
        <svg class="rc-scrawl" viewBox="0 0 260 192" aria-hidden="true">
            <path class="rc-coast" d=coast fill="none"></path>
            <path class="rc-road" d=road fill="none"></path>
            <path d=here class="rc-home"></path>
            <path d=there class="rc-there"></path>
            <text x=fit(ox, home) y=if down { oy - 14.0 } else { oy + 24.0 } text-anchor="middle" class="rc-scrawl-t">
                {home}
            </text>
            <text x=fit(x, place) y=if down { y + 26.0 } else { y - 16.0 } text-anchor="middle" class="rc-scrawl-t">
                {place}
            </text>
        </svg>
    }
}

/// Where the swarm sits round the stage, and how far each piece swings out and back.
const SLOTS: [(f64, f64); 7] =
    [(70.0, 10.0), (93.0, 31.0), (91.0, 63.0), (80.0, 86.0), (40.0, 88.0), (42.0, 9.0), (97.0, 47.0)];

fn swarm_layout(seed: u32, n: usize) -> Vec<String> {
    let mut r = rng(seed ^ 0x51ab);
    (0..n)
        .map(|i| {
            let (sx, sy) = SLOTS[i % SLOTS.len()];
            let x = sx + (r.next() - 0.5) * 6.0;
            let y = sy + (r.next() - 0.5) * 6.0;
            let size = 20.0 + r.next() * 12.0;
            // fly outward, away from the sphere's centre (56 %, 47 %)
            let a = (y - 47.0).atan2(x - 56.0);
            let rot = num((r.next() - 0.5) * 40.0, 1.0);
            let out_x = num(a.cos() * (28.0 + r.next() * 36.0), 1.0);
            let out_y = num(a.sin() * (28.0 + r.next() * 36.0), 1.0);
            let spin = num((r.next() - 0.5) * 300.0, 1.0);
            let dur = 7.0 + r.next() * 9.0;
            let delay = -r.next() * 10.0;
            format!(
                "--x:{:.1}%;--y:{:.1}%;--w:{size:.1}%;--rot:{rot}deg;--sx:{out_x}%;--sy:{out_y}%;--spin:{spin}deg;\
                 --dur:{dur:.1}s;--delay:{delay:.1}s",
                x - size / 2.0,
                y - size / 2.0,
            )
        })
        .collect()
}

/// The ground's drifting colour lumps: (clip-path, style).
fn ground_lumps(seed: u32) -> Vec<(String, String)> {
    const HUES: [&str; 5] = ["var(--c-hot1)", "var(--c-hot2)", "var(--c-hot3)", "var(--c-field2)", "var(--c-bg)"];
    let mut r = rng(seed ^ 0x9e37);
    (0..9_u32)
        .map(|i| {
            let outline = clip(seed.wrapping_add(i * 101), 120, 0.24, 0.05);
            let gx = num(-12.0 + r.next() * 88.0, 1.0);
            let gy = num(f64::from(i) / 9.0 * 92.0 + r.next() * 6.0, 1.0);
            let gs = num(26.0 + r.next() * 34.0, 1.0);
            let dur = 14.0 + r.next() * 16.0;
            let rot = num((r.next() - 0.5) * 50.0, 1.0);
            let depth = 0.2 + r.next() * 0.8;
            let style = format!(
                "--gx:{gx}%;--gy:{gy}%;--gs:{gs}vw;--gdur:{dur:.1}s;--grot:{rot}deg;--gc:{};--depth:{depth:.2}",
                HUES[i as usize % HUES.len()]
            );
            (format!("clip-path:{outline}"), style)
        })
        .collect()
}

const SHELF_SHAPES: [(Kind, Kind); 4] = [
    (Kind::Splat, Kind::Starburst),
    (Kind::Lump, Kind::Tape),
    (Kind::Starburst, Kind::Lump),
    (Kind::Tape, Kind::Splat),
];

fn shelf(id: &'static str, items: &[WorldPicture], seed: u32, from: usize) -> Vec<impl IntoView + use<>> {
    items
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let class = format!("rc-shelf-item rc-shelf-item-{i}");
            mid(id, *p, seed.wrapping_add(i as u32 * 9), &class, SHELF_SHAPES[(i + from) % SHELF_SHAPES.len()])
        })
        .collect()
}

fn page(id: &'static str) -> AnyView {
    let t = use_t("c-rebar-rutabaga");
    let code = Locale::current().code;
    let index = COURSES.iter().position(|c| c.id == id).unwrap_or(0);
    let course = COURSES[index];
    let text = course_text(t, id);
    let tech = technique_text(t, course.technique.as_str());
    let notes = words::course_notes(t, id);
    let place: &'static CourseField = field(id);
    let prev = index.checked_sub(1).map(|i| COURSES[i]);
    let next = COURSES.get(index + 1).copied();
    let size = title_size(course.diameter_mm);
    let weight = weight_axis(course.temp_c);
    let year = year_axis(course.temp_c);
    let seed = hash_id(id);
    let s = |n: u32| seed.wrapping_add(n);
    let month = stockholm_now(now_ms()).m;
    let crow = js_round(great_circle_km(HOUSE, place.from) * 10.0) / 10.0;
    let bearing = js_round(bearing_deg(HOUSE, place.from));
    let road = place.road_km;
    let gravel = id == "gravel";
    let cacao = if gravel { km_to_cacao_belt() } else { 0 };
    let swarm = swarm_layout(seed, place.pictures.len());
    let ground = ground_lumps(seed);
    let stage_blob = clip(s(5), 120, 0.1, 0.02);
    // three pieces of the world reappear down the sheet, at its section edges
    let strays = [place.pictures[1], place.pictures[3], place.pictures[place.pictures.len() - 1]];
    let museum = place.museum;
    let museum_src = picture_src(id, "museum", museum.w, false);
    let museum_set =
        format!("{museum_src} {}w, {} {}w", museum.w, picture_src(id, "museum", museum.w * 2, false), museum.w * 2);
    // the cut-outs pin the slips' corners, the rest stand on shelves of colour between them
    let more = layers(id);
    let corners: Vec<WorldPicture> = more.more.iter().filter(|p| p.cut).take(6).copied().collect();
    let shelves: Vec<WorldPicture> =
        more.more.iter().filter(|p| !corners.iter().any(|c| c.name == p.name)).copied().collect();
    let (shelf_a, shelf_b) = shelves.split_at(shelves.len().div_ceil(2));
    // small pictures set into the long passages, between their fragments
    let inset = |k: u32, n: u32| -> Vec<AnyView> {
        (0..n)
            .map(|i| {
                let p = place.pictures[(k + i) as usize % place.pictures.len()];
                let class = format!("rc-frag-pic rc-frag-pic-{}", (k + i) % 2);
                Img { sizes: "120px", ..img(id, p, seed.wrapping_add(300 + k * 7 + i), &class) }.view()
            })
            .collect()
    };
    let balloon = [balloon_css(s(3), 12.0), balloon_css(s(4), 80.0)];
    let tag = tag_css(s(5));
    let mut root_style: String = course_theme_vars(id).iter().map(|(k, v)| format!("{k}:{v};")).collect();
    let _ = write!(
        root_style,
        "--rc-paper1:url({});--rc-paper2:url({});--rc-stagepic:url({});--rc-giantpic:url({})",
        picture_src(id, more.papers[0], 800, true),
        picture_src(id, more.papers[1], 800, true),
        picture_src(id, more.back[1].name, 640, false),
        picture_src(id, more.back[2].name, 640, false),
    );

    let mm = t.with("site.course.mm", "{{mm}} mm", &[("mm", &course.diameter_mm)]).into_owned();
    let temp = t.with("site.course.temp", "{{temp}} °C", &[("temp", &course.temp_c)]).into_owned();
    let facts: [(&str, String); 7] = [
        (t.s("course.technique", "Technique"), tech.name.to_owned()),
        (t.s("course.diameter", "Diameter"), mm.clone()),
        (t.s("course.served", "Served at"), temp),
        (t.s("course.bath", "The bath"), text.bath.to_owned()),
        (t.s("course.wine", "In the glass"), text.pairing.to_owned()),
        (t.s("course.juice", "Juice pairing"), juice_pairing(t, id).to_owned()),
        (t.s("course.allergens", "Allergens"), text.allergens.to_owned()),
    ];
    let facts: Vec<_> = facts
        .into_iter()
        .enumerate()
        .map(|(i, (key, value))| {
            view! {
                <div class="rc-strip rc-f" style=format!("{};--i:{i}", tear(s(50 + i as u32), 3.2))>
                    <dt>{key}</dt>
                    <dd>{value}</dd>
                </div>
            }
        })
        .collect();
    let crawl = [
        notes.latin.to_owned(),
        notes.local.to_owned(),
        format!("{} mm", course.diameter_mm),
        format!("{} °C", course.temp_c),
        tech.name.to_owned(),
        text.bath.to_owned(),
        format!("{road} km"),
        notes.hist_title.to_owned(),
        notes.m_title.to_owned(),
    ]
    .join("  ✱  ");

    let back: Vec<_> = more
        .back
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let outline = clip(s(200 + i as u32 * 13), 140, 0.07, 0.015);
            let picture = Img {
                eager: i == 0,
                sizes: "100vw",
                style: Some(format!("clip-path:{outline}")),
                ..img(id, WorldPicture { cut: true, ..*p }, s(200 + i as u32), "rc-back-img")
            };
            view! { <span class=format!("rc-back rc-back-{i}")>{picture.view()}</span> }
        })
        .collect();
    let lumps: Vec<_> = ground
        .into_iter()
        .map(|(outline, style)| view! { <span class="rc-lump" style=style><span style=outline></span></span> })
        .collect();
    let bugs: Vec<_> = place
        .pictures
        .iter()
        .zip(swarm)
        .enumerate()
        .map(|(i, (p, style))| {
            let picture = Img { eager: i < 4, ..img(id, *p, s(70 + i as u32), "rc-bug-img") };
            view! {
                <span class="rc-bug" style=style>
                    <span class="rc-bug-fly">{picture.view()}</span>
                </span>
            }
        })
        .collect();

    let bite = t.s("course.bite", "Bite");
    let intact = t.s("course.intact", "Intact. It holds for about four minutes at the table.");
    let bitten = t
        .with(
            "course.bitten",
            "The skin gives at {{temp}} °C and the middle is liquid again.",
            &[("temp", &course.temp_c)],
        )
        .into_owned();
    let bite_skin = format!("clip-path:{}", clip(s(31), 100, 0.12, 0.03));

    let corner = |i: usize, n: u32, class: &str| corners.get(i).map(|p| cut(id, *p, s(n), class));
    let season_in = season_now(place.months, month).0;
    let seasons: Vec<String> = (1..=12).map(|m| season_said(t, place.months, m, code)).collect();
    let field_notes = t.s("course.max.fieldNotes", "Field notes");
    let scrawl = route_scrawl(
        s(65),
        if gravel { 180.0 } else { bearing },
        if gravel { cacao as f64 } else { crow.max(1.0) },
        if gravel { t.s("course.max.cacaoBelt", "The cacao belt") } else { notes.from },
        t.s("course.max.home", "Göteborg"),
    );
    let distance = if gravel {
        t.with(
            "course.max.cacao",
            "At least {{km}} km as the crow flies, due south to the band 20 degrees either side of the equator, where all cacao grows.",
            &[("km", &one_decimal(cacao as f64))],
        )
    } else {
        t.with(
            "course.max.lies",
            "{{place}} lies {{km}} km {{dir}} ({{deg}}°) of the house, as the crow flies.",
            &[("km", &one_decimal(crow)), ("place", &notes.from), ("deg", &bearing), ("dir", &compass(bearing))],
        )
    }
    .into_owned();
    let by_road = if gravel {
        t.with(
            "course.max.roadGravel",
            "{{km}} km by road for the malt and the buckwheat, from the brewery.",
            &[("km", &road)],
        )
    } else {
        t.with("course.max.road", "{{km}} km by road, in the kitchen’s own table.", &[("km", &road)])
    }
    .into_owned();
    let there = if gravel {
        t.s(
            "course.max.cacaoEdge",
            "The cacao belt begins at 20° N, about 37.7 degrees of latitude south of the house.",
        )
        .to_owned()
    } else {
        t.with(
            "course.max.coordsThere",
            "{{place}}, {{lat}}° N, {{lon}}° E",
            &[
                ("place", &notes.from),
                ("lat", &format!("{:.2}", place.from.lat)),
                ("lon", &format!("{:.2}", place.from.lon)),
            ],
        )
        .into_owned()
    };
    let home = t
        .with(
            "course.max.coordsHome",
            "The house, {{lat}}° N, {{lon}}° E",
            &[("lat", &format!("{:.2}", HOUSE.lat)), ("lon", &format!("{:.2}", HOUSE.lon))],
        )
        .into_owned();
    let hours = f64::from(road) / 5.0;
    let walk = if hours >= 1.0 {
        t.with(
            "course.max.walkHours",
            "On foot at 5 km/h, the road takes about {{h}} hours.",
            &[("h", &(js_round(hours * 10.0) / 10.0))],
        )
    } else {
        t.with(
            "course.max.walkMinutes",
            "On foot at 5 km/h, the road takes about {{m}} minutes.",
            &[("m", &js_round(hours * 60.0))],
        )
    }
    .into_owned();
    let flow = corners.get(3).map(|p| {
        Img {
            sizes: "160px",
            style: Some(format!("shape-outside:url({})", picture_src(id, p.name, 360, true))),
            ..img(id, *p, s(241), "rc-flow")
        }
        .view()
    });
    let museum_clip = (!museum.cut).then(|| format!("clip-path:{}", clip(s(67), 130, 0.09, 0.02)));
    let world_lead = inset(1, 1).pop();
    let title_style = format!(
        "font-size:max(26px, min({size}px, {:.2}vw, 10.5cqi));font-weight:{weight};font-variation-settings:'YEAR' {year}",
        (f64::from(size) / 96.0 * 10.5 * 100.0).round() / 100.0
    );
    let axes = t
        .with(
            "course.axes2",
            "Type size from the {{mm}} mm sphere · weight {{wt}} from {{temp}} °C",
            &[("wt", &weight), ("mm", &course.diameter_mm), ("temp", &course.temp_c)],
        )
        .into_owned();
    let year_said = t
        .with(
            "course.max.yearAxis",
            "Set in Climate Crisis at year {{year}} on its axis. The hotter the course, the earlier the year and the heavier the letters.",
            &[("year", &year)],
        )
        .into_owned();
    let kicker = t.with("course.kicker", "Course {{no}} of nine", &[("no", &course.no)]).into_owned();
    let frozen = course.technique == Technique::FrozenReverse;

    let before = match prev {
        Some(prev) => (
            format!("/rebar-rutabaga/menu/{}", prev.id),
            t.with("course.prev", "Before it, course {{no}}", &[("no", &prev.no)]).into_owned(),
            course_text(t, prev.id).name,
        ),
        None => (
            "/rebar-rutabaga/menu".to_owned(),
            t.s("course.start", "The first course").to_owned(),
            t.s("course.backToMenu", "Back to the bill of fare"),
        ),
    };
    let after = match next {
        Some(next) => (
            format!("/rebar-rutabaga/menu/{}", next.id),
            t.with("course.next", "After it, course {{no}}", &[("no", &next.no)]).into_owned(),
            course_text(t, next.id).name,
        ),
        None => (
            "/rebar-rutabaga/cellar".to_owned(),
            t.s("course.end", "The last course").to_owned(),
            t.s("course.toCellar", "Then coffee, or the cellar"),
        ),
    };

    let head = view! {
        <header class="rp-sheet-head rc-head rc-f" style=tear(s(41), 1.6)>
            {shape(Kind::Starburst, s(210), "rc-head-burst")}
            {corner(0, 211, "rc-cut-head")}
            <span class="rp-ghost-no rc-ghost" aria-hidden="true">{format!("{:02}", course.no)}</span>
            <p class="rp-kicker rc-kicker">{wavy(kicker, s(212), format!("rc-wk-{id}"))}</p>
            <h1 id="rp-course-title" class="rp-course-title rc-title" style=title_style>{text.name}</h1>
            <p class="rp-axes">{axes}</p>
            <p class="rp-axes rc-year">{year_said}</p>
            <p class="rc-margin rc-margin-size">
                {shape(Kind::Arrow, s(213), "rc-margin-arrow")}
                <span>{t.s("course.max.noteSize", "The stage draws it at its true size.")}</span>
            </p>
            {course
                .signature
                .then(|| view! { <p class="rp-flag rc-flag rc-stamp">{t.s("menu.signature", "The one on the sign")}</p> })}
            {course.signature.then(|| salt_strip(t))}
            {frags(text.blurb, "rp-lede", 28, None, inset(0, 3))}
        </header>
    };

    let notes_view = view! {
        <section class="rc-notes" aria-labelledby="rc-notes-h">
            {corner(2, 240, "rc-cut-notes")}
            {img(id, strays[0], s(90), "rc-stray rc-stray-a").view()}
            <header class="rc-notes-head rc-f" style=tear(s(60), 2.6)>
                <p class="rp-kicker rc-kicker">{t.s("course.max.fieldKicker", "What the plate leaves out")}</p>
                <h2 id="rc-notes-h" class="rp-h2 rc-h2">
                    <span class="rc-vh">{field_notes}</span>
                    <span class="rc-ransom" aria-hidden="true">{ransom(field_notes)}</span>
                </h2>
            </header>

            <div class="rc-note rc-names rc-f" style=tear(s(61), 1.6)>
                <h3 class="rc-h3">{t.s("course.max.namesTitle", "Its names")}</h3>
                <p class="rc-latin">{notes.latin}</p>
                <p>{t.with("course.max.local", "In Swedish, {{word}}", &[("word", &notes.local)]).into_owned()}</p>
            </div>

            <div class="rc-note rc-season rc-f" style=tear(s(62), 1.6)>
                <h3 class="rc-h3">{t.s("course.max.seasonTitle", "Season")}</h3>
                {season_strip(t, place.months, s(63), code, month)}
                <p class="rc-margin rc-margin-months">
                    {shape(Kind::Arrow, s(64), "rc-margin-arrow")}
                    <span>{t.s("course.max.noteMonths", "Its months are the filled lumps, named in bold.")}</span>
                </p>
                <p>{notes.season}</p>
                <p class="rc-now rc-stamp" data-in=if season_in { "true" } else { "false" } data-month=month
                    data-seasons=seasons.join("\n")>
                    {season_said(t, place.months, month, code)}
                </p>
            </div>

            {mid(id, place.pictures[2], s(93), "rc-fill-a", (Kind::Lump, Kind::Splat))}

            <div class="rc-note rc-distance rc-f" style=tear(s(64), 1.6)>
                <h3 class="rc-h3">{t.s("course.max.distanceTitle", "Distance travelled")}</h3>
                {scrawl}
                <p class="rc-km">{distance}</p>
                <p>{by_road}</p>
            </div>

            <div class="rc-note rc-where rc-f" style=format!("--tag:{tag}")>
                <span class="rc-tag-hole" aria-hidden="true" style=format!("clip-path:{}", clip(s(71), 96, 0.2, 0.04))></span>
                {shape(Kind::Scribble, s(72), "rc-tag-string")}
                <p class="rp-kicker rc-kicker rc-vert">{t.s("course.max.whereTitle", "Where, exactly")}</p>
                <p>{there}</p>
                <p>{home}</p>
                <p class="rc-walk">{walk}</p>
            </div>

            {mid(
                id,
                place.pictures.get(4).copied().unwrap_or(place.pictures[0]),
                s(94),
                "rc-fill-b",
                (Kind::Starburst, Kind::Lump),
            )}

            <div class="rc-note rc-history rc-f" style=tear(s(66), 1.6)>
                <p class="rp-kicker rc-kicker">{t.s("course.max.historyTitle", "From history")}</p>
                <h3 class="rc-h3">{notes.hist_title}</h3>
                {frags(notes.hist, "rc-frags-flow", 28, flow, Vec::new())}
            </div>

            <figure class="rc-museum">
                <a class="rc-museum-pic" href=museum.url rel="noopener">
                    <img src=museum_src srcset=museum_set sizes="(max-width: 820px) 80vw, 30vw" width=museum.w
                        height=museum.h alt=notes.alt loading="lazy" decoding="async" style=museum_clip/>
                </a>
                <figcaption class="rc-f rc-card" style=tear(s(68), 1.2)>
                    <span class="rp-kicker rc-kicker rc-vert">{t.s("course.max.museumTitle", "In a museum")}</span>
                    <cite class="rc-mtitle">{notes.m_title}</cite>
                    <span>{notes.m_date}</span>
                    <span>{notes.m_who}</span>
                    <span>{notes.m_medium}</span>
                    <span>{notes.m_museum}</span>
                    <a class="rc-link" href=museum.url rel="noopener">
                        {t.s("course.max.museumLink", "See it in the collection")}
                    </a>
                </figcaption>
            </figure>

            <div class="rc-note rc-world rc-f" style=tear(s(69), 1.6)>
                <p class="rp-kicker rc-kicker">{t.s("course.max.worldTitle", "Its world")}</p>
                {frags(notes.world, "rc-world-frags", 24, world_lead, inset(5, 3))}
            </div>
        </section>
    };

    let rest = view! {
        <section class="rp-block rc-block rc-f" style=tear(s(80), 1.6) aria-labelledby="rp-how">
            {img(id, strays[1], s(91), "rc-stray rc-stray-b").view()}
            {corner(4, 250, "rc-cut-block")}
            {shape(Kind::Bolt, s(251), "rc-bolt")}
            <p class="rc-giant" aria-hidden="true">{mm}</p>
            <p class="rp-kicker rc-kicker">{t.s("course.howKicker", "How it is set")}</p>
            <h2 id="rp-how" class="rp-h2 rc-h2">{tech.name}</h2>
            <div class="rp-how">
                {bath_dial(t, course.bath_sec, s(81))}
                <div>
                    {frags(tech.body, "", 28, None, inset(2, 3))}
                    <p>
                        <a href="/rebar-rutabaga/kitchen" class="rp-textlink rc-link">
                            {t.s("course.kitchenLink", "All six techniques, in the kitchen")}
                        </a>
                    </p>
                </div>
            </div>
        </section>

        <section class="rp-block rc-block rc-from rc-f" style=tear(s(82), 1.6) aria-labelledby="rp-from">
            <p class="rp-kicker rc-kicker">{t.s("course.fromKicker", "Where it comes from")}</p>
            <h2 id="rp-from" class="rp-h2 rc-h2">{t.s("course.fromTitle", "The producer")}</h2>
            {shape(Kind::Ribbon, s(260), "rc-ribbon")}
            {frags(words::origin(t, id), "", 28, None, inset(4, 2))}
        </section>

        <div class="rc-shelf rc-shelf-b" aria-hidden="true">
            {shape(Kind::Confetti, s(261), "rc-confetti")}
            {shelf(id, shelf_b, s(262), 2)}
        </div>

        <nav class="rp-pn rc-pn" aria-label=t.s("course.navLabel", "Neighbouring courses")>
            <a href=before.0 class="rc-ticket" style=tear(s(83), 4.0)>
                <span class="rp-kicker">{before.1}</span>
                <span class="rp-pn-name">{before.2}</span>
            </a>
            <a href=after.0 class="rp-pn-next rc-ticket" style=tear(s(84), 4.0)>
                <span class="rp-kicker">{after.1}</span>
                <span class="rp-pn-name">{after.2}</span>
            </a>
        </nav>

        <div class="rc-end rc-f" style=tear(s(85), 2.4)>
            {img(id, strays[2], s(92), "rc-stray rc-stray-c").view()}
            {corner(5, 270, "rc-cut-end")}
            {shape(Kind::Scribble, s(271), "rc-end-scribble")}
            <p class="rp-close rc-close rc-balloon" style=format!("--balloon:{}", balloon[1])>
                {t.s("course.closingLine", "It holds for four minutes at the table. Come and see.")}
            </p>
            <p>
                <a href="/rebar-rutabaga/reservations" class="rp-btn rp-btn-solid rc-reserve">
                    <span class="rc-bite-skin" aria-hidden="true"
                        style=format!("clip-path:{}", clip(s(86), 100, 0.1, 0.03))></span>
                    <span class="rc-bite-label">{t.s("site.closing.reserve", "Take a table")}</span>
                </a>
            </p>
        </div>
    };

    view! {
        <div class=format!("rp-page rc rc-{id}") data-frozen=if frozen { "true" } else { "false" } data-tier="still"
            style=root_style>
            <div class="rc-ground" aria-hidden="true">
                {back}
                {lumps}
            </div>

            <div class="rp-course rc-course">
                <aside class="rp-stage rc-stage" aria-label=t.s("course.stage", "Specimen")>
                    <div class="rc-stage-scene" style=format!("--b0:{stage_blob}")>
                        <span class="rc-stage-blob" aria-hidden="true"></span>
                        <div class="rc-swarm" aria-hidden="true">{bugs}</div>
                        {specimen::specimen(t, &course, picture_src(id, more.papers[0], 800, true))}
                    </div>
                    <div class="rp-stage-foot rc-stage-foot rc-f" style=tear(s(33), 2.4)>
                        <button type="button" class="rp-btn rp-bite rc-bite" aria-pressed="false" data-bite=bite
                            data-back=t.s("course.biteBack", "Put it back")>
                            <span class="rc-bite-skin" aria-hidden="true" style=bite_skin></span>
                            <span class="rc-bite-label">{bite}</span>
                        </button>
                        <p class="rp-bite-note rc-balloon" aria-live="polite" style=format!("--balloon:{}", balloon[0])
                            data-intact=intact data-bitten=bitten>
                            {intact}
                        </p>
                    </div>
                </aside>

                <article class="rp-sheet rc-sheet" aria-labelledby="rp-course-title">
                    <div class="rc-crawl rc-f" style=tear(s(40), 3.0) aria-hidden="true">
                        <span class="rc-crawl-run">
                            <span>{crawl.clone()}</span>
                            <span>{crawl}</span>
                        </span>
                    </div>

                    {head}

                    <div class="rc-facts-wrap">
                        {shape(Kind::Tape, s(220), "rc-tape rc-tape-a")}
                        {shape(Kind::Tape, s(221), "rc-tape rc-tape-b")}
                        {corner(1, 222, "rc-cut-facts")}
                        <dl class="rp-facts rc-facts">{facts}</dl>
                    </div>

                    <div class="rc-shelf rc-shelf-a" aria-hidden="true">
                        {shape(Kind::Confetti, s(230), "rc-confetti")}
                        {shelf(id, shelf_a, s(231), 0)}
                    </div>

                    {notes_view}
                    {rest}
                </article>
            </div>
        </div>
    }
    .into_any()
}
