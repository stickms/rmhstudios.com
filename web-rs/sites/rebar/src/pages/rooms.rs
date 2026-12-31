//! `/rebar-rutabaga/rooms` (`RoomsPage.tsx`, `rooms-copy.ts`). Choosing a room, the ink's boil, the pointer's
//! readout and the day's sun are the script's (`browser/rooms.rs`).

use std::fmt::Display;

use leptos::prelude::*;
use site_ui::Address;
use site_ui::i18n::{Locale, T, use_t};
use site_ui::pages::{Answers, Drawn, drawn};

use crate::data::plan::{self, Rect};
use crate::data::rooms_ink::{self, balloon_css, ground_pieces, ink_line, ink_rect, lump, price_css, splat, tag_css};
use crate::data::rooms_sky::{self, Constellation, SevenPm, chart_points, highest_altitude, seven_pm};
use crate::organic::{
    Arrow, Blob, Bolt, Jitter, Poly, Ribbon, Scribble, Splat, Star, Wobble, arrow_path, blob_path, bolt_path,
    jitter_polygon_css, polygon_css, ribbon_path, rng, scribble_path, splat_css, starburst_css, tape_css, wobble_line,
};

const NS: &str = "c-rebar-rutabaga";
const DIR: &str = "/rebar-rutabaga/collage/rooms";
/// `HALL_SEATS` of `dining.ts`, and the pattern shop's fewest and most.
const HALL_SEATS: [u32; 6] = [4, 4, 3, 4, 4, 3];
const PATTERNS_SEATS: (u32, u32) = (6, 10);

pub fn draw(address: &Address, _: &Answers) -> Option<Drawn> {
    drawn(crate::shell::framed(address, page()))
}

fn say(template: &str, vars: &[(&str, &dyn Display)]) -> String {
    vars.iter()
        .fold(template.to_owned(), |out, (name, value)| out.replace(&format!("{{{{{name}}}}}"), &value.to_string()))
}

fn fmt(n: f64) -> String {
    ((n * 10.0 + 0.5).floor() / 10.0).to_string()
}

fn view_box(r: Rect) -> String {
    format!("{:.3} {:.3} {:.3} {:.3}", r.x, r.y, r.w, r.h)
}

/// One decimal, always, as the reader's locale writes it; the sign is left to the caller.
fn deg(n: f64) -> String {
    let code = Locale::current().code;
    let value = n.abs();
    let mut out = crate::data::intl::one_decimal(code, value);
    if ((value * 10.0).round() as u64).is_multiple_of(10) {
        out.push_str(if matches!(code, "es" | "fr" | "pt" | "ru") { ",0" } else { ".0" });
    }
    out
}

fn signed(n: f64) -> String {
    format!("{}{}", if n < 0.0 { "−" } else { "+" }, deg(n))
}

/// `Intl.ListFormat`'s "a, b, and c".
fn list(items: &[u32]) -> String {
    let words: Vec<String> = items.iter().map(u32::to_string).collect();
    let code = Locale::current().code;
    let (mark, last) = match code {
        "zh" => ("、", "和"),
        "ja" => ("、", "、"),
        "ar" => (" و", " و"),
        "es" => (", ", " y "),
        "fr" => (", ", " et "),
        "pt" => (", ", " e "),
        "ru" => (", ", " и "),
        "hi" => (", ", ", और "),
        _ => (", ", ", and "),
    };
    match words.split_last() {
        Some((end, rest)) if !rest.is_empty() => format!("{}{last}{end}", rest.join(mark)),
        _ => words.join(mark),
    }
}

// ── pictures ──────────────────────────────────────────────────────────

/// A picture: its larger width and height (the other is half as wide), and whether it is already cut out.
#[derive(Clone, Copy)]
struct Pic {
    name: &'static str,
    w: u32,
    h: u32,
    cut: bool,
}

fn pic(name: &'static str) -> Pic {
    let (w, h, cut) = match name {
        "ant" => (620, 614, true),
        "aquarius" => (640, 796, false),
        "arateum" => (560, 349, false),
        "arduino" => (820, 219, true),
        "coeli" => (680, 614, false),
        "crane" => (700, 746, true),
        "erdrinde" => (960, 261, false),
        "fornax" => (600, 224, false),
        "foundry" => (900, 401, true),
        "goteborg" => (900, 202, false),
        "hevelius" => (720, 730, true),
        "libra" => (760, 558, false),
        "needles" => (420, 595, true),
        "patternshop" => (700, 483, true),
        "quartz" => (460, 579, true),
        "serpent" => (640, 420, false),
        "trifid" => (520, 567, false),
        "urania" => (420, 753, false),
        "g-sky" => (1400, 405, false),
        "g-slab" => (1400, 982, false),
        "g-wave" => (1400, 864, false),
        "g-italy" => (1400, 922, false),
        "g-sunset" => (1400, 902, false),
        "g-news" => (1400, 1067, false),
        "g-map" => (1400, 1246, false),
        "g-aurora" => (1400, 467, false),
        "maffet" => (300, 645, false),
        "nocturne" => (600, 459, false),
        "vespucci" => (560, 390, false),
        "armillary" => (480, 452, false),
        "surveyor" => (420, 760, false),
        "furnace" => (620, 529, false),
        "mishima" => (560, 351, false),
        "maisaka" => (560, 375, false),
        "sumida" => (560, 811, false),
        "foundryman" => (440, 534, false),
        "greyiron" => (560, 454, false),
        "haystacks" => (560, 326, false),
        "moonrise" => (560, 363, false),
        "gardini" => (460, 537, false),
        "meschianza" => (440, 596, false),
        "typesfire" => (520, 328, false),
        "qita" => (420, 702, false),
        "specimen" => (560, 338, false),
        "textile" => (560, 456, false),
        "milky" => (600, 544, false),
        "moon" => (420, 470, false),
        "mapsampler" => (520, 552, false),
        "kasuga" => (380, 360, false),
        "architect" => (460, 689, false),
        "sundial" => (460, 457, false),
        "plants" => (460, 586, false),
        "bridgedeck" => (440, 650, false),
        "wave" => (560, 532, false),
        "astrolabe" => (360, 548, true),
        "balance" => (360, 370, true),
        "scalebox" => (360, 259, true),
        "steelyard" => (360, 286, true),
        "candle" => (300, 514, true),
        "shamdan" => (320, 368, true),
        "lantern" => (320, 397, true),
        "mamluk" => (320, 462, true),
        "dragonfly" => (340, 457, true),
        "clogs" => (360, 221, true),
        _ => (360, 352, true),
    };
    Pic { name, w, h, cut }
}

fn src_of(p: Pic, w: u32) -> String {
    format!("{DIR}/{}-{w}.webp", p.name)
}

fn paper_bg(paper: &str) -> String {
    format!("background-image:url({DIR}/p-{paper}-640.webp)")
}

fn img(p: Pic, sizes: String, eager: bool, style: Option<String>) -> impl IntoView + use<> {
    let half = p.w / 2;
    view! {
        <img
            src=src_of(p, half)
            srcset=format!("{} {half}w, {} {}w", src_of(p, half), src_of(p, p.w), p.w)
            sizes=sizes
            width=p.w
            height=p.h
            alt=""
            loading=if eager { "eager" } else { "lazy" }
            decoding="async"
            style=style
        />
    }
}

fn jitter(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, t: 0.0 })
}

fn clip(css: &str) -> String {
    format!("clip-path:{css}")
}

fn poly(seed: u32, roughness: f64, spikes: f64) -> String {
    polygon_css(Poly { seed, roughness, spikes, ..Default::default() })
}

fn mask_css(mask: &str, seed: u32, rough: f64) -> String {
    match mask {
        "burst" => starburst_css(Star { seed, rays: 22, inner: 0.82, jitter: 0.16, ..Default::default() }),
        "splat" => splat_css(Splat { seed, fingers: 9, ..Default::default() }),
        "torn" => jitter(seed, 3.4, 22),
        _ => poly(seed, rough, 0.04),
    }
}

/// A large toned picture under a section's fields and slips.
fn ground(name: &'static str, class: &str, eager: bool, clip_var: Option<String>) -> impl IntoView + use<> {
    view! {
        <span class=format!("ro-ground {class}") aria-hidden="true" style=clip_var.map(|c| format!("--clip:{c}"))>
            {img(pic(name), "100vw".to_owned(), eager, None)}
        </span>
    }
}

/// A section's ground as three overlapping torn pieces.
fn pieces(names: [&'static str; 3], seed: u32, class: &str, flip: bool) -> impl IntoView + use<> {
    let wide = ground_pieces(seed, false, flip);
    let phone = ground_pieces(seed + 1, true, false);
    names
        .into_iter()
        .zip(wide)
        .zip(phone)
        .zip(0u32..)
        .map(|(((name, d), m), i)| {
            let style = format!(
                "--x:{}%;--y:{}%;--w:{}%;--h:{}%;--r:{}deg;--xm:{}%;--ym:{}%;--wm:{}%;--hm:{}%;--rm:{}deg;clip-path:{}",
                d.x,
                d.y,
                d.w,
                d.h,
                d.r,
                m.x,
                m.y,
                m.w,
                m.h,
                m.r,
                jitter(seed + 7 * i, 2.6 + f64::from(i) * 0.5, 20 + i as usize * 3),
            );
            let sizes = format!("(max-width: 640px) 130vw, {}vw", (d.w + 0.5).floor());
            view! {
                <span class=format!("ro-ground ro-piece {class}") style=style aria-hidden="true">
                    {img(pic(name), sizes, false, None)}
                </span>
            }
        })
        .collect_view()
}

const MID_SIZES: &str = "(max-width: 640px) 46vw, 300px";

/// A middle picture in the flow beside the text.
fn mid(name: &'static str, class: &str, seed: u32, mask: &str) -> impl IntoView + use<> {
    let p = pic(name);
    let style = (!p.cut).then(|| clip(&mask_css(mask, seed, 0.16)));
    view! {
        <span class=format!("ro-mid {class}") aria-hidden="true">
            <span class="ro-bob">{img(p, MID_SIZES.to_owned(), false, style)}</span>
        </span>
    }
}

/// A decorative shape cut from paper.
fn shape(kind: &str, seed: u32, tone: &str, class: &str, paper: Option<&str>) -> impl IntoView + use<> {
    let css = match kind {
        "burst" => starburst_css(Star { seed, rays: 15, inner: 0.5, jitter: 0.3, ..Default::default() }),
        "splat" => splat_css(Splat { seed, fingers: 8, ..Default::default() }),
        "tape" => tape_css(seed),
        _ => jitter(seed, 6.0, 14),
    };
    let mut style = clip(&css);
    if let Some(paper) = paper {
        style = format!("{style};{}", paper_bg(paper));
    }
    view! { <span class=format!("ro-shape ro-t-{tone} {class}") aria-hidden="true" style=style></span> }
}

/// A drawn line-art shape.
fn ink(kind: &str, seed: u32, class: &str) -> impl IntoView + use<> {
    let d = match kind {
        "bolt" => bolt_path(Bolt { seed, x1: 8.0, y1: 4.0, x2: 92.0, y2: 96.0, w: 18.0, teeth: 5 }),
        "ribbon" => {
            ribbon_path(Ribbon { seed, x1: 2.0, y1: 50.0, x2: 98.0, y2: 50.0, w: 9.0, amp: Some(10.0), t: 0.0 })
        }
        "scribble" => scribble_path(Scribble { seed, x: 4.0, y: 10.0, w: 92.0, h: 80.0, loops: 8 }),
        _ => arrow_path(Arrow { seed, x1: 6.0, y1: 20.0, x2: 90.0, y2: 80.0, w: 3.4, head: 3.0 }),
    };
    view! {
        <svg class=format!("ro-ink ro-ink-{kind} {class}") viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d=d></path>
        </svg>
    }
}

/// A ransom note: each word in its own face and colour.
fn ransom(text: &'static str) -> impl IntoView {
    let words: Vec<&str> = text.split(' ').collect();
    let count = words.len();
    let spans = words
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            let word = if i + 1 < count { format!("{w} ") } else { w.to_owned() };
            view! { <span class=format!("ro-rw ro-rw-{}", i % 6)>{word}</span> }
        })
        .collect_view();
    view! { <span class="ro-ransom " dir="auto">{spans}</span> }
}

/// Words set along a wobbling path.
fn curve(id: String, text: String, seed: u32, class: &str, lift: f64) -> impl IntoView + use<> {
    let d = wobble_line(Wobble {
        seed,
        x1: 6.0,
        y1: 58.0,
        x2: 414.0,
        y2: 58.0 - lift,
        amp: Some(7.0),
        step: Some(26.0),
        t: 0.0,
    });
    view! {
        <svg class=format!("ro-curve {class}") viewBox="0 0 420 70" focusable="false">
            <path id=id.clone() class="ro-curve-path" d=d></path>
            <text class="ro-curve-text">
                <textPath href=format!("#{id}")>{text}</textPath>
            </text>
        </svg>
    }
}

/// A decorative picture on a parallax layer.
fn cut(
    name: &'static str,
    class: &str,
    seed: u32,
    depth: u32,
    sizes: &str,
    eager: bool,
    rough: f64,
    mask: &str,
) -> impl IntoView + use<> {
    let p = pic(name);
    let style = (!p.cut).then(|| clip(&mask_css(mask, seed, rough)));
    view! {
        <span class=format!("ro-cut ro-d{depth} {class}") aria-hidden="true">
            <span class="ro-bob">{img(p, sizes.to_owned(), eager, style)}</span>
        </span>
    }
}

/// The torn colour field behind a slip's text.
fn field_bg(seed: u32, tear: f64, paper: Option<&str>) -> impl IntoView + use<> {
    let mut style = clip(&jitter(seed, tear, 22));
    if let Some(paper) = paper {
        style = format!("{style};{}", paper_bg(paper));
    }
    view! { <span class="ro-field-bg" aria-hidden="true" style=style></span> }
}

fn field_class(tone: &str, paper: Option<&str>, class: &str) -> String {
    let papered = if paper.is_some() { " ro-papered" } else { "" };
    format!("ro-field ro-t-{tone}{papered} {class}")
}

/// `Field` as a `div`.
fn field(
    seed: u32,
    tone: &str,
    paper: Option<&str>,
    class: &str,
    tear: f64,
    children: impl IntoView + 'static,
) -> impl IntoView {
    view! { <div class=field_class(tone, paper, class)>{field_bg(seed, tear, paper)}{children}</div> }
}

// ── constellations ────────────────────────────────────────────────────

/// A constellation as freehand lines between spiky stars, in a box at (x, y).
fn figure(
    c: &Constellation,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    seed: u32,
    amp: f64,
    scale: f64,
    class: Option<String>,
) -> impl IntoView + use<> {
    let points = chart_points(c, w, h, w.min(h) * 0.12);
    let lines = c
        .lines
        .iter()
        .zip(0u32..)
        .map(|(&(a, b), i)| {
            let d = wobble_line(Wobble {
                seed: seed + i * 5,
                x1: points[a].0,
                y1: points[a].1,
                x2: points[b].0,
                y2: points[b].1,
                amp: Some(amp),
                step: Some((w / 40.0).max(2.0)),
                t: 0.0,
            });
            view! { <path class="ro-fig-line" d=d></path> }
        })
        .collect_view();
    let stars = points
        .iter()
        .zip(0u32..)
        .map(|(&(px, py, mag), i)| {
            let style = format!("--tw:{}s", 2.2 + f64::from((i * 7 + seed) % 9) * 0.37);
            let d = splat(px, py, (1.6 + (5.0 - mag) * 1.5) * scale, seed + i * 11, 5 + i % 3);
            view! { <path class="ro-star" style=style d=d></path> }
        })
        .collect_view();
    let inner = match class {
        Some(class) => view! { <g class=class>{lines}{stars}</g> }.into_any(),
        None => view! { <g>{lines}{stars}</g> }.into_any(),
    };
    view! { <g transform=format!("translate({x} {y})")>{inner}</g> }
}

// ── the sheet ─────────────────────────────────────────────────────────

fn ink_rect_path(ink: &rooms_ink::Ink, class: &'static str) -> impl IntoView + use<> {
    view! { <path class=class data-ink=ink.key d=rooms_ink::wall(ink.r, ink.seed, 0.0, ink.amp)></path> }
}

fn sheet(t: T) -> impl IntoView {
    let inks = rooms_ink::plan_inks();
    let outline = |key: &str, class: &'static str| inks.iter().find(|i| i.key == key).map(|i| ink_rect_path(i, class));
    let s = plan::SHEET;
    let mut grid = Vec::new();
    let mut x = (s.x / 5.0).ceil() * 5.0;
    while x <= s.x + s.w {
        grid.push(ink_line(x, s.y + 0.2, x, s.y + s.h - 0.2, (400.0 + x) as u32, 0.1, 0.8));
        x += 5.0;
    }
    let mut y = (s.y / 5.0).ceil() * 5.0;
    while y <= s.y + s.h {
        grid.push(ink_line(s.x + 0.2, y, s.x + s.w - 0.2, y, (600.0 + y) as u32, 0.1, 0.8));
        y += 5.0;
    }
    let grid = grid.into_iter().map(|d| view! { <path d=d></path> }).collect_view();
    let (hall, sw, sp, bath, p) = (plan::HALL, plan::WEIGHBRIDGE, plan::PATTERNS, plan::BATH, plan::PLATFORM);
    let (pass, shop_table) = (plan::PASS, plan::SHOP_TABLE);
    let cross = ink_line(p.x, p.y, p.x + p.w, p.y + p.h, 31, 0.07, 0.35)
        + &ink_line(p.x + p.w, p.y, p.x, p.y + p.h, 32, 0.07, 0.35);
    let doors = ink_line(hall.x, 6.0, hall.x, 8.0, 43, 0.05, 0.2)
        + &ink_line(hall.x + hall.w, 6.0, hall.x + hall.w, 8.0, 44, 0.05, 0.2);
    let tables = plan::TABLES
        .into_iter()
        .zip(0u32..)
        .map(|((tb, _), i)| {
            view! {
                <g>
                    {outline(&format!("table{i}"), "ro-furn")}
                    <path class="ro-flame" d=splat(tb.x + tb.w / 2.0, tb.y + tb.h / 2.0, 0.32, 70 + i, 6)></path>
                </g>
            }
        })
        .collect_view();
    let chairs = plan::hall_chairs()
        .into_iter()
        .zip(0u32..)
        .map(|((x, y), i)| view! { <path class="ro-chair" d=lump(x, y, 0.27, 100 + i)></path> })
        .collect_view();
    let lamps = plan::bulbs()
        .into_iter()
        .zip(0u32..)
        .map(|((x, y), i)| view! { <path d=splat(x, y, 0.3, 140 + i, 4 + i % 3)></path> })
        .collect_view();
    let shop_chairs = plan::shop_chairs()
        .into_iter()
        .zip(0u32..)
        .map(|((x, y), i)| view! { <path class="ro-chair" d=lump(x + 0.5, y, 0.27, 220 + i)></path> })
        .collect_view();
    let flames = (0u32..3)
        .map(|i| {
            let d = splat(shop_table.x + 0.5 + 0.9 + f64::from(i) * 1.8, shop_table.y + 0.5, 0.32, 240 + i, 6);
            view! { <path class="ro-flame" d=d></path> }
        })
        .collect_view();
    let templates =
        ink_rect(Rect { x: sp.x + 0.35, y: sp.y + 0.35, w: sp.w - 0.7, h: sp.h - 0.7 }, 205, 0.0, 0.06, 0.0, 0.35);
    view! {
        <svg
            class="ro-plan"
            data-sel=""
            viewBox=view_box(s)
            style="--k:0.044"
            role="img"
            aria-label=t.s("rooms.sheetLabel", "Plan of the building at 1:100: the weighbridge lobby on the left, the foundry hall 31 by 14 metres with six tables and twenty-two chairs, the bath along its north wall, and the pattern shop on the right with one table for ten.")
        >
            <g class="ro-grid" aria-hidden="true">{grid}</g>

            <g class="ro-room-g" data-on="false">
                {outline("sw", "ro-wall")}
                {outline("platform", "ro-furn")}
                <path class="ro-hair" d=cross></path>
                <text class="ro-label" x=sw.x y=sw.y + sw.h + 0.9>{t.s("rooms.bridgeTitle", "The weighbridge")}</text>
                <text class="ro-note" x=sw.x + 0.5 y=sw.y + 1.0>{t.s("rooms.sheetPlatform", "Platform scale, 20 t")}</text>
            </g>

            <g class="ro-room-g" data-on="false">
                {outline("hall", "ro-wall")}
                <path class="ro-door" d=doors></path>
                <g class="ro-crane" aria-hidden="true">
                    <path d=ink_line(0.4, 3.4, hall.w - 0.4, 3.4, 45, 0.08, 0.5)></path>
                    <path d=ink_line(0.4, 10.6, hall.w - 0.4, 10.6, 46, 0.08, 0.5)></path>
                </g>
                {tables}
                {chairs}
                <g class="ro-lamps" aria-hidden="true">{lamps}</g>
                <text class="ro-label" x=hall.x + 0.6 y=hall.y + hall.h - 0.5>{t.s("rooms.hallTitle", "The foundry hall")}</text>
            </g>

            <g class="ro-room-g" data-on="false">
                {outline("bath", "ro-bathbox")}
                <path class="ro-hair ro-water" d=ink_line(bath.x + 0.3, bath.y + 0.9, bath.x + bath.w - 0.3, bath.y + 0.9, 173, 0.16, 0.2)></path>
                {outline("pass", "ro-furn")}
                <text class="ro-note" x=bath.x y=bath.y - 0.5>{t.s("rooms.sheetBath", "Calcium bath, 4 °C, behind glass")}</text>
                <text class="ro-note" x=pass.x y=pass.y + pass.h + 0.7>{t.s("rooms.sheetPass", "Pass, 4.8 m")}</text>
            </g>

            <g class="ro-room-g" data-on="false">
                {outline("sp", "ro-wall")}
                <path class="ro-templates" aria-hidden="true" d=templates></path>
                {outline("shoptable", "ro-furn")}
                {shop_chairs}
                {flames}
                <text class="ro-label" x=sp.x + 0.6 y=sp.y + sp.h + 0.9>{t.s("rooms.patternsTitle", "The pattern shop")}</text>
                <text class="ro-note" x=sp.x + 0.4 y=sp.y - 0.6>{t.s("rooms.sheetTemplates", "212 templates on the walls")}</text>
            </g>
        </svg>
    }
}

/// The constellations that drift over the plan.
fn plan_sky() -> impl IntoView {
    let s = plan::SHEET;
    let figures = plan::ROOM_ORDER
        .into_iter()
        .enumerate()
        .map(|(i, id)| {
            let pw = match id {
                "hall" => 190.0,
                "bath" => 150.0,
                _ => 110.0,
            };
            let ph = match id {
                "hall" => 120.0,
                "bath" => 80.0,
                _ => 110.0,
            };
            let r = plan::room(id);
            let x = (r.x + r.w / 2.0 - s.x) * 10.0 - pw / 2.0;
            let y = (r.y + r.h / 2.0 - s.y) * 10.0 - ph / 2.0 + if id == "bath" { -40.0 } else { 0.0 };
            figure(
                rooms_sky::of_room(id),
                x,
                y,
                pw,
                ph,
                700 + i as u32 * 40,
                1.6,
                1.4,
                Some(format!("ro-drift ro-drift-{}", i + 1)),
            )
        })
        .collect_view();
    view! {
        <svg class="ro-plansky" viewBox=format!("0 0 {} {}", s.w * 10.0, s.h * 10.0) preserveAspectRatio="none" aria-hidden="true" focusable="false">
            {figures}
        </svg>
    }
}

// ── the sun at seven ──────────────────────────────────────────────────

fn sun_chart(t: T, sky: SevenPm) -> impl IntoView {
    const W: f64 = 600.0;
    let y_of = |alt: f64| 96.0 - alt * 2.7;
    let mut r = rng(851);
    let stars: Vec<String> = (0..34)
        .map(|i| {
            let x = 40.0 + r.next() * 520.0;
            let y = -38.0 + r.next() * 120.0;
            let radius = 1.6 + r.next() * 3.4;
            splat(x, y, radius, 860 + i, 4 + (r.next() * 3.0).floor() as u32)
        })
        .collect();
    let bands = [(0.0, t.s("rooms.max.chartHorizon", "Horizon")), (-6.0, "−6°"), (-12.0, "−12°"), (-18.0, "−18°")]
        .into_iter()
        .zip(0u32..)
        .map(|((a, label), i)| {
            let d = wobble_line(Wobble {
                seed: 820 + i,
                x1: 16.0,
                y1: y_of(a),
                x2: W - 16.0,
                y2: y_of(a),
                amp: Some(if i == 0 { 3.0 } else { 2.0 }),
                step: Some(8.0),
                t: 0.0,
            });
            view! {
                <g>
                    <path class=if i == 0 { "ro-sun-horizon" } else { "ro-sun-band" } d=d></path>
                    <text class="ro-sun-label" x=W - 20.0 y=y_of(a) - 4.0 text-anchor="end">{label}</text>
                </g>
            }
        })
        .collect_view();
    let label_words = t.s("rooms.max.chartLabel", "The sun’s height at 19:00 over Göteborg: today {{today}} degrees, on 21 June {{june}}, on 21 December {{dec}}.");
    let today_words = t.s("rooms.max.chartToday", "Today, {{deg}}°");
    let (today, june, dec) = (signed(sky.alt), signed(sky.june), signed(sky.december));
    let label = say(label_words, &[("today", &today), ("june", &june), ("dec", &dec)]);
    let now_y = y_of(sky.alt) + if sky.alt > -20.0 { 34.0 } else { -24.0 };
    let sky_path = blob_path(Blob {
        seed: 811,
        cx: W / 2.0,
        cy: 40.0,
        r: 120.0,
        aspect: 2.6,
        roughness: 0.2,
        ..Default::default()
    });
    view! {
        <svg class="ro-sun" viewBox="0 0 600 190" role="img" aria-label=label data-w-label=label_words data-w-today=today_words>
            <path class="ro-sun-sky" d=sky_path></path>
            <path class="ro-sun-stars" d=stars.join(" ")></path>
            {bands}
            <path class="ro-sun-mark" d=splat(110.0, y_of(sky.june), 9.0, 841, 7)></path>
            <text class="ro-sun-label" x="128" y=y_of(sky.june) + 4.0>{t.s("rooms.max.chartJune", "21 June")}</text>
            <path class="ro-sun-mark" d=splat(470.0, y_of(sky.december), 9.0, 842, 7)></path>
            <text class="ro-sun-label" x="452" y=y_of(sky.december) + 4.0 text-anchor="end">{t.s("rooms.max.chartDecember", "21 December")}</text>
            <g class="ro-sun-today">
                <path class="ro-sun-now" d=splat(300.0, y_of(sky.alt), 17.0, 843, 9)></path>
                <text class="ro-sun-label ro-sun-label-now" x="300" y=now_y text-anchor="middle">{say(today_words, &[("deg", &today)])}</text>
            </g>
        </svg>
    }
}

// ── the words of the cards and the schedule ───────────────────────────

struct Room {
    id: &'static str,
    title: &'static str,
    body_a: &'static str,
    body_b: &'static str,
    meta: [&'static str; 2],
    seats: String,
    why: &'static str,
    acoustics: &'static str,
    light_up: &'static str,
    light_down: &'static str,
    history: &'static str,
    caption: &'static str,
}

fn rooms(t: T) -> [Room; 4] {
    let bath_light = t.s(
        "rooms.max.lightUpBath",
        "Lit from under the water, the same at noon as at midnight. The bath keeps no time of day.",
    );
    [
        Room {
            id: "weighbridge",
            title: t.s("rooms.bridgeTitle", "The weighbridge"),
            body_a: t.s("rooms.max.bridgeBodyA", "You come in where the lorries did, across a twenty-tonne platform scale that still reads to ten kilograms. Coats are taken here, and a glass of cold birch sap is poured while the table is finished."),
            body_b: t.s("rooms.max.bridgeBodyB", "Fifteen minutes, standing; the bench along the wall is for anyone who would rather not."),
            meta: [t.s("rooms.bridgeMeta1", "15 minutes"), t.s("rooms.bridgeMeta2", "Step-free from the street")],
            seats: t.s("rooms.max.seatsBridge", "No table. Everyone stands here for fifteen minutes, with one bench along the wall.").to_owned(),
            why: t.s("rooms.max.whyBridge", "Libra, the scales. Every lorry of bar crossed this platform twice, once full and once empty, and was weighed both times."),
            acoustics: t.s("rooms.max.acousticsBridge", "Hard and bright. Concrete, steel and the lorry door, so a voice carries the length of the lobby. It is where we say good evening."),
            light_up: t.s("rooms.max.lightUpBridge", "Daylight through the glass in the lorry door, low and level across the scale."),
            light_down: t.s("rooms.max.lightDownBridge", "The street lamps through the glass in the lorry door, and one lamp over the scale."),
            history: t.s("rooms.max.historyBridge", "Set into the slab in 1963 with the hall. It still reads to ten kilograms; since 2021 the display has been covered."),
            caption: t.s("rooms.max.capLibra", "Libra, from Urania’s Mirror, engraved by Sidney Hall, London, 1824"),
        },
        Room {
            id: "hall",
            title: t.s("rooms.hallTitle", "The foundry hall"),
            body_a: t.s("rooms.max.hallBodyA", "Thirty-one metres by fourteen, under the original roof trusses and the crane rail. Six steel tables, twenty-two chairs, twenty-four bulbs at nine per cent, and one candle on each table, which is most of the light you will eat by."),
            body_b: t.s("rooms.max.hallBodyB", "Felt baffles in the trusses mean you hear your own table and none of the others."),
            meta: [t.s("rooms.hallMeta1", "22 covers"), t.s("rooms.hallMeta2", "31 × 14 m")],
            seats: say(
                t.s("rooms.max.seatsHall", "{{seats}} chairs at {{tables}} steel tables, seating {{list}}."),
                &[("seats", &HALL_SEATS.iter().sum::<u32>()), ("tables", &HALL_SEATS.len()), ("list", &list(&HALL_SEATS))],
            ),
            why: t.s("rooms.max.whyHall", "Fornax, the furnace. Lacaille first called it the chemical furnace; this was the foundry, and its kitchen is a chemist’s."),
            acoustics: t.s("rooms.max.acousticsHall", "Quiet for its size. Wool felt hangs in the roof trusses, so the sound of a table stays at that table."),
            light_up: t.s("rooms.max.lightUpHall", "Daylight still in the roof glass above the crane rail, under twenty-four bulbs at nine per cent."),
            light_down: t.s("rooms.max.lightDownHall", "The roof glass is black. Twenty-four bulbs at nine per cent and one candle on each table."),
            history: t.s("rooms.max.historyHall", "Cages were bent here from 1963 to 1998, two shifts and sixty men in 1971. On opening night in 2021 it seated twenty-two."),
            caption: t.s("rooms.max.capFornax", "Fornax Chemica, the chemical furnace, from Urania’s Mirror, 1824"),
        },
        Room {
            id: "bath",
            title: t.s("rooms.bathTitle", "The bath"),
            body_a: t.s("rooms.max.bathBodyA", "Along the north wall, behind glass, the calcium bath is held at 4 °C and every course starts in it. The pass is beside it, 4.8 metres of heated stainless steel, and both can be seen from every chair."),
            body_b: t.s("rooms.max.bathBodyB", "This was not the original plan; guests kept getting up to watch."),
            meta: [t.s("rooms.bathMeta1", "4 °C"), t.s("rooms.bathMeta2", "In view of every chair")],
            seats: t.s("rooms.max.seatsBath", "No seats. It is in view of every chair in the hall.").to_owned(),
            why: t.s("rooms.max.whyBath", "Aquarius, the water-carrier, pouring from a jar. Every course is lowered into this water before it is anything else."),
            acoustics: t.s("rooms.max.acousticsBath", "Sealed behind glass. From the hall it is silent; standing beside it you hear only the circulator turning the water over."),
            light_up: bath_light,
            light_down: t.s("rooms.max.lightDownBath", "Lit from under the water, the same at noon as at midnight. The bath keeps no time of day."),
            history: t.s("rooms.max.historyBath", "It opened out of sight in 2021. Guests kept getting up to watch, so it moved to the north wall, behind glass."),
            caption: t.s("rooms.max.capAquarius", "Aquarius, from Urania’s Mirror, 1824"),
        },
        Room {
            id: "patterns",
            title: t.s("rooms.patternsTitle", "The pattern shop"),
            body_a: t.s("rooms.max.patternsBodyA", "The room where the foundry kept its bending templates, two hundred and twelve of them, still hung on the walls in the order they were last used."),
            body_b: t.s("rooms.max.patternsBodyB", "One steel table for up to ten, the same nine courses, its own candle and its own door to the bath."),
            meta: [t.s("rooms.patternsMeta1", "Up to 10 guests"), t.s("rooms.patternsMeta2", "Private")],
            seats: say(
                t.s("rooms.max.seatsPatterns", "One {{len}} m steel table for {{min}} to {{max}} guests."),
                &[("len", &fmt(plan::SHOP_TABLE.w)), ("min", &PATTERNS_SEATS.0), ("max", &PATTERNS_SEATS.1)],
            ),
            why: t.s("rooms.max.whyPatterns", "Norma, the set square and rule, one of Lacaille’s draughtsman’s tools. This room kept the patterns every bar was bent to."),
            acoustics: t.s("rooms.max.acousticsPatterns", "Dry and close. Two hundred and twelve plywood templates break up every echo, so ten voices at one table stay ten voices."),
            light_up: t.s("rooms.max.lightUpPatterns", "Daylight from one high window over the templates, and the table’s own candles."),
            light_down: t.s("rooms.max.lightDownPatterns", "The table’s own candles, one between every two guests, and the templates’ shadows on the walls."),
            history: t.s("rooms.max.historyPatterns", "The foundry’s template room from 1963. When the last cage left in 1998 the templates stayed, in the order they were last used."),
            caption: t.s("rooms.max.capPatternshop", "A pattern shop’s north elevation, Lutzenberger Foundry, New Iberia, Louisiana. Historic American Buildings Survey. Not our building."),
        },
    ]
}

/// The twilight bands' names, from daylight to full night.
fn bands(t: T) -> [&'static str; 6] {
    [
        t.s("rooms.max.bandDay", "daylight"),
        t.s("rooms.max.bandLow", "a low sun"),
        t.s("rooms.max.bandCivil", "civil twilight"),
        t.s("rooms.max.bandNautical", "nautical twilight"),
        t.s("rooms.max.bandAstro", "astronomical twilight"),
        t.s("rooms.max.bandNight", "full night"),
    ]
}

/// `materialText`: element and specification, `M-01` to `M-09`.
fn materials(t: T) -> [(&'static str, &'static str, &'static str); 9] {
    [
        ("M-01", t.s("room.M-01.element", "Floor"), t.s("room.M-01.spec", "Board-formed concrete, original, 1963. Patched where the rebar cages sat. Not polished, and never will be.")),
        ("M-02", t.s("room.M-02.element", "Walls"), t.s("room.M-02.spec", "Lime plaster over brick, unpainted. Two sections left raw at the client’s insistence. The client is the chef.")),
        ("M-03", t.s("room.M-03.element", "Tables"), t.s("room.M-03.spec", "Blackened mild steel, 12 mm, waxed. Cold to the touch. We know. It is deliberate.")),
        ("M-04", t.s("room.M-04.element", "Chairs"), t.s("room.M-04.spec", "Steam-bent ash, oiled, no upholstery. Sourced within 40 km. Comfortable for exactly two hours and fifty minutes.")),
        ("M-05", t.s("room.M-05.element", "Light"), t.s("room.M-05.spec", "24 × 40 W tungsten, dimmed to 9 %. This is the part with the star.")),
        ("M-06", t.s("room.M-06.element", "Acoustics"), t.s("room.M-06.spec", "Wool felt baffles in the roof trusses. You can hear your own table and none of the others.")),
        ("M-07", t.s("room.M-07.element", "Pass"), t.s("room.M-07.spec", "Stainless, 4.8 m, heated. Visible from every one of the 24 seats, on purpose, at all times.")),
        ("M-08", t.s("room.M-08.element", "Bath"), t.s("room.M-08.spec", "Calcium chloride, 0.5 %, held at 4 °C behind glass. Nine courses start in it. Guests watch. This was not the original plan.")),
        ("M-09", t.s("room.M-09.element", "Crane rail"), t.s("room.M-09.spec", "Retained, 6.2 m above floor. Load-tested. Decorative. Do not ask us to hang anything from it.")),
    ]
}

/// A card's grounds, pictures and the colours and papers of its slips.
struct Card {
    grounds: [&'static str; 3],
    float: &'static str,
    mid: &'static str,
    row: [&'static str; 2],
    row2: [&'static str; 2],
    fg: [&'static str; 2],
    top: &'static str,
    tones: [&'static str; 4],
    paper: [&'static str; 3],
}

const CARD_SET: [Card; 4] = [
    Card {
        grounds: ["g-aurora", "g-map", "g-italy"],
        float: "steelyard",
        mid: "vespucci",
        row: ["surveyor", "maffet"],
        row2: ["specimen", "foundryman"],
        fg: ["balance", "scalebox"],
        top: "libra",
        tones: ["lime", "crimson", "cyan", "yellow"],
        paper: ["ledger", "weave", "lattice"],
    },
    Card {
        grounds: ["g-italy", "g-wave", "g-aurora"],
        float: "candle",
        mid: "furnace",
        row: ["greyiron", "haystacks"],
        row2: ["textile", "architect"],
        fg: ["lantern", "shamdan"],
        top: "fornax",
        tones: ["yellow", "teal", "lavender", "mint"],
        paper: ["cloth", "smudge", "ledger"],
    },
    Card {
        grounds: ["g-wave", "g-slab", "g-italy"],
        float: "clogs",
        mid: "wave",
        row: ["mishima", "maisaka"],
        row2: ["sumida", "plants"],
        fg: ["mamluk", "dragonfly"],
        top: "aquarius",
        tones: ["cyan", "plum", "yellow", "lime"],
        paper: ["lattice", "cloth", "weave"],
    },
    Card {
        grounds: ["g-map", "g-wave", "g-aurora"],
        float: "astrolabe",
        mid: "mapsampler",
        row: ["armillary", "gardini"],
        row2: ["meschianza", "typesfire"],
        fg: ["mirror", "sundial"],
        top: "patternshop",
        tones: ["mint", "ultra", "paper", "lavender"],
        paper: ["smudge", "ledger", "cloth"],
    },
];

const ROW_PICS: [&str; 9] =
    ["candle", "balance", "lantern", "scalebox", "shamdan", "steelyard", "mamluk", "clogs", "dragonfly"];

fn stamp_frame(seed: u32, second: u32) -> impl IntoView {
    view! {
        <svg class="ro-stamp-frame" viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d=ink_rect(Rect { x: 3.0, y: 3.0, w: 94.0, h: 34.0 }, seed, 0.0, 0.9, 1.2, 3.0)></path>
            <path d=ink_rect(Rect { x: 7.0, y: 7.0, w: 86.0, h: 26.0 }, second, 0.0, 0.7, 0.8, 3.0)></path>
        </svg>
    }
}

fn btn_shape(seed: u32, tear: f64, per_side: usize) -> impl IntoView {
    view! { <span class="ro-btn-shape" aria-hidden="true" style=clip(&jitter(seed, tear, per_side))></span> }
}

fn card(t: T, i: usize, room: Room, sky: SevenPm) -> impl IntoView {
    let c = rooms_sky::of_room(room.id);
    let top = highest_altitude(c.brightest.1);
    let set = &CARD_SET[i];
    let n = i as u32;
    let s = 1800 + n * 40;
    let top_pic = pic(set.top);
    let top_style = (!top_pic.cut).then(|| clip(&poly(1810 + n, 0.16, 0.04)));
    let float_shape = poly(1777, 0.18, 0.05);
    let sky_ground = blob_path(Blob {
        seed: 1820 + n,
        cx: 80.0,
        cy: 55.0,
        r: 46.0,
        aspect: 1.5,
        roughness: 0.22,
        spikes: 0.06,
        ..Default::default()
    });
    let star = if top >= 0.0 {
        say(
            t.s("rooms.max.starClimbs", "{{star}} climbs at most {{deg}}° over Göteborg."),
            &[("star", &c.brightest.0), ("deg", &deg(top))],
        )
    } else {
        say(
            t.s(
                "rooms.max.starNever",
                "{{star}} stays {{deg}}° below Göteborg’s horizon at its highest. It never rises here.",
            ),
            &[("star", &c.brightest.0), ("deg", &deg(top))],
        )
    };
    let sun_short = if sky.alt < 0.0 {
        say(t.s("rooms.max.sunShortBelow", "Sun {{deg}}° below the horizon."), &[("deg", &deg(sky.alt))])
    } else {
        say(t.s("rooms.max.sunShortAbove", "Sun {{deg}}° above the horizon."), &[("deg", &deg(sky.alt))])
    };
    let note = if sky.alt >= 0.0 { room.light_up } else { room.light_down };
    let heading = format!("ro-card-h-{}", room.id);
    let room_no = t.with("rooms.roomNo", "Room {{n}} of four", &[("n", &(i + 1))]).into_owned();
    view! {
        <article class=format!("ro-card ro-card-{}", i + 1) aria-labelledby=heading>
            {pieces(set.grounds, 1900 + n * 31, "ro-g-card", i % 2 == 1)}
            <span class="ro-numeral" aria-hidden="true">{format!("0{}", i + 1)}</span>
            {shape(if i % 2 == 1 { "splat" } else { "burst" }, s + 1, if i % 2 == 1 { "pink" } else { "orange" }, "ro-sh-card-a", None)}
            {shape("torn", s + 2, set.tones[3], "ro-sh-card-b", Some(set.paper[2]))}
            {ink(if i % 2 == 1 { "scribble" } else { "bolt" }, s + 3, "ro-ink-card")}
            <div class="ro-card-top" aria-hidden="true">
                <span class="ro-card-pic">
                    <span class="ro-bob">{img(top_pic, "(max-width: 640px) 60vw, 300px".to_owned(), false, top_style)}</span>
                </span>
                <svg class="ro-card-sky" viewBox="0 0 160 110" focusable="false">
                    <path class="ro-card-sky-ground" d=sky_ground></path>
                    {figure(c, 12.0, 8.0, 136.0, 94.0, 1830 + n * 20, 1.4, 1.0, None)}
                </svg>
                <span class="ro-card-latin">{c.latin}</span>
            </div>
            <p class="ro-no">{curve(format!("ro-no-{}", room.id), room_no, s + 4, "ro-no-curve", 14.0)}</p>
            <h3 class="ro-card-h" id=format!("ro-card-h-{}", room.id)>
                <button type="button" class="ro-pick" aria-pressed="false" data-room=room.id>
                    {btn_shape(1840 + n, 5.0, 18)}
                    <span class="ro-btn-label">{ransom(room.title)}</span>
                    <span class="ro-pick-state" aria-hidden="true">"☆"</span>
                </button>
            </h3>
            {field(s + 5, set.tones[0], Some(set.paper[0]), "ro-slip ro-body-a", 2.2, view! {
                <span class="ro-float" aria-hidden="true" style=format!("shape-outside:{float_shape}")>
                    {img(pic(set.float), "150px".to_owned(), false, None)}
                </span>
                <p class="ro-body">{room.body_a}</p>
            })}
            {mid(set.mid, "ro-m-a", s + 6, if i % 2 == 1 { "torn" } else { "blob" })}
            {field(s + 7, set.tones[1], Some(set.paper[1]), "ro-slip ro-body-b", 2.2, view! {
                <p class="ro-body ro-body-big">{room.body_b}</p>
            })}
            <p class="ro-meta">
                <span class="ro-tag">
                    <span class="ro-tag-bg" aria-hidden="true" style=format!("{};{}", clip(&tag_css(s + 8)), paper_bg("weave"))></span>
                    <span class="ro-tag-hole" aria-hidden="true" style=clip(&splat_css(Splat { seed: s + 9, fingers: 7, ..Default::default() }))></span>
                    <bdi>{room.meta[0]}</bdi>
                </span>
                " "
                <span class="ro-stamp">
                    {stamp_frame(s + 10, s + 11)}
                    <bdi>{room.meta[1]}</bdi>
                </span>
            </p>
            {mid(set.row[0], "ro-m-b", s + 12, "burst")}
            {mid(set.row[1], "ro-m-c", s + 13, "splat")}
            <dl class="ro-facts ro-facts-1">
                {field(s + 14, set.tones[2], Some(set.paper[2]), "ro-slip ro-fact ro-fact-sky", 2.2, view! {
                    <dt>{t.s("rooms.max.factConstellation", "Constellation")}</dt>
                    <dd>
                        <strong lang="la">{c.latin}</strong>
                        ". "
                        {room.why}
                    </dd>
                })}
                <div class="ro-fact ro-note">
                    {ink("arrow", s + 15, "ro-note-arrow")}
                    <dt>{t.s("rooms.max.factStar", "Its brightest star")}</dt>
                    <dd>{star}</dd>
                </div>
                <div class="ro-fact ro-balloon">
                    <span class="ro-balloon-bg" aria-hidden="true" style=format!("{};{}", clip(&balloon_css(s + 16)), paper_bg(set.paper[0]))></span>
                    <dt>{t.s("rooms.max.factAcoustics", "Acoustics")}</dt>
                    <dd>{room.acoustics}</dd>
                </div>
            </dl>
            {mid(set.row2[0], "ro-m-d", s + 17, "torn")}
            {mid(set.row2[1], "ro-m-e", s + 18, "blob")}
            <dl class="ro-facts ro-facts-2">
                <div class="ro-fact ro-price">
                    <span class="ro-price-bg" aria-hidden="true" style=format!("{};{}", clip(&price_css(s + 19)), paper_bg("lattice"))></span>
                    <dt>{t.s("rooms.max.factSeats", "Seats")}</dt>
                    <dd>{room.seats}</dd>
                </div>
                {field(s + 20, set.tones[3], Some(set.paper[1]), "ro-slip ro-fact ro-fact-light", 2.2, view! {
                    <dt>{t.s("rooms.max.factLight", "At seven tonight")}</dt>
                    <dd data-up=room.light_up data-down=room.light_down>
                        <span>{sun_short}</span>
                        " "
                        {note}
                    </dd>
                })}
                <div class="ro-fact ro-index">
                    <span class="ro-index-bg" aria-hidden="true" style=format!("{};{}", clip(&jitter(s + 21, 1.2, 20)), paper_bg("ledger"))></span>
                    <dt>{t.s("rooms.max.factHistory", "History")}</dt>
                    <dd>{room.history}</dd>
                </div>
            </dl>
            <p class="ro-cap">
                <span class="ro-cap-tape" aria-hidden="true" style=clip(&tape_css(s + 22))></span>
                {room.caption}
            </p>
            {cut(set.fg[0], "ro-c-fg-a", s + 23, 3, "180px", false, 0.16, "blob")}
            {cut(set.fg[1], "ro-c-fg-b", s + 24, 4, "180px", false, 0.16, "splat")}
        </article>
    }
}

/// A torn strip as a path in object-bounding-box units. The TypeScript reads only the points that have both `%`.
fn torn_clip(seed: u32) -> String {
    let css = jitter(seed, 3.0, 24);
    let inner = css.trim_start_matches("polygon(").trim_end_matches(')');
    let read = |v: &str| v.strip_suffix('%').and_then(|v| v.parse::<f64>().ok()).map(|v| v / 100.0);
    let d: String = inner
        .split(',')
        .filter_map(|pair| {
            let (x, y) = pair.trim().split_once(' ')?;
            Some((read(x)?, read(y)?))
        })
        .enumerate()
        .map(|(i, (x, y))| format!("{}{x:.4} {y:.4}", if i == 0 { 'M' } else { 'L' }))
        .collect();
    d + "Z"
}

// ── the page ──────────────────────────────────────────────────────────

fn head(t: T) -> impl IntoView {
    let ticker: String = plan::ROOM_ORDER
        .into_iter()
        .map(|id| {
            let c = rooms_sky::of_room(id);
            format!("{} · {} · {}°", c.latin, c.brightest.0, signed(c.brightest.1))
        })
        .collect::<Vec<_>>()
        .join("   ✶   ");
    let sky = blob_path(Blob {
        seed: 1311,
        cx: 200.0,
        cy: 200.0,
        r: 170.0,
        roughness: 0.16,
        spikes: 0.06,
        ..Default::default()
    });
    let nocturne = pic("nocturne");
    view! {
        <header class="ro-head">
            {ground("g-sky", "ro-g-head", true, None)}
            {shape("splat", 1301, "ultra", "ro-b-head-a", Some("weave"))}
            {shape("burst", 1302, "crimson", "ro-b-head-b", None)}
            {shape("torn", 1303, "teal", "ro-b-head-c", Some("cloth"))}
            {ink("scribble", 1304, "ro-ink-head")}
            <div class="ro-headsky" aria-hidden="true">
                <svg class="ro-headsky-svg" viewBox="0 0 400 400" focusable="false">
                    <defs>
                        <clipPath id="ro-headsky-clip">
                            <path d=sky.clone()></path>
                        </clipPath>
                    </defs>
                    <path class="ro-headsky-ground" d=sky></path>
                    <image
                        class="ro-headsky-pic"
                        href=src_of(nocturne, 600)
                        x="20"
                        y="20"
                        width="360"
                        height="360"
                        preserveAspectRatio="xMidYMid slice"
                        clip-path="url(#ro-headsky-clip)"
                    ></image>
                    {figure(&rooms_sky::LIBRA, 40.0, 50.0, 150.0, 130.0, 1321, 2.0, 1.0, None)}
                    {figure(&rooms_sky::AQUARIUS, 200.0, 40.0, 170.0, 140.0, 1341, 2.0, 1.0, None)}
                    {figure(&rooms_sky::FORNAX, 60.0, 220.0, 140.0, 90.0, 1361, 2.0, 1.0, None)}
                    {figure(&rooms_sky::NORMA, 230.0, 220.0, 110.0, 120.0, 1381, 2.0, 1.0, None)}
                </svg>
            </div>
            {cut("coeli", "ro-c-coeli", 1401, 3, "(max-width: 640px) 44vw, 340px", true, 0.16, "blob")}
            {cut("urania", "ro-c-urania", 1402, 2, "(max-width: 640px) 26vw, 210px", true, 0.16, "blob")}
            {cut("ant", "ro-c-ant", 1403, 4, "(max-width: 640px) 40vw, 310px", true, 0.16, "blob")}
            {cut("goteborg", "ro-c-goteborg", 1404, 1, "(max-width: 640px) 100vw, 900px", true, 0.1, "blob")}
            {cut("moon", "ro-c-moon", 1405, 3, "(max-width: 640px) 30vw, 220px", true, 0.16, "burst")}
            {cut("qita", "ro-c-qita", 1406, 2, "(max-width: 640px) 26vw, 190px", true, 0.16, "torn")}

            <div class="ro-head-text">
                <p class="ro-kicker ro-stamp ro-stamp-head">
                    {stamp_frame(1501, 1506)}
                    {t.s("rooms.kicker", "The rooms")}
                </p>
                {field(1502, "lime", Some("lattice"), "ro-title-f", 1.6, view! {
                    <h1 class="ro-title">{ransom(t.s("rooms.title", "Four rooms, one candle each."))}</h1>
                })}
                {field(1503, "yellow", Some("ledger"), "ro-lede-f", 2.2, view! {
                    <p class="ro-lede">
                        {t.s("rooms.lede", "A weighbridge, a hall, a bath and a pattern shop: the order a lorry of steel once moved through the building, and the order you will.")}
                    </p>
                })}
                <div class="ro-note ro-skynote-f">
                    {ink("arrow", 1504, "ro-note-arrow")}
                    <p class="ro-skynote">
                        {t.s("rooms.max.headNote", "Each room keeps a constellation. Each is drawn here from its real stars.")}
                    </p>
                </div>
            </div>
            <div class="ro-ticker" aria-hidden="true">
                <span class="ro-ticker-bg" style=clip(&jitter(1505, 6.0, 30))></span>
                <p class="ro-ticker-run">
                    <span>{ticker.clone()}</span>
                    <span>{ticker}</span>
                </p>
            </div>
        </header>
    }
}

fn plan_section(t: T) -> impl IntoView {
    let scale = |seed, x1, y1, x2, y2, amp, step| {
        wobble_line(Wobble { seed, x1, y1, x2, y2, amp: Some(amp), step: Some(step), t: 0.0 })
    };
    let sheet_bg = format!("{};background-image:url({DIR}/p-blue-900.webp)", clip(&jitter(1606, 1.4, 30)));
    view! {
        <section class="ro-sheetwrap" aria-label=t.s("rooms.sheetTitle", "Ground floor plan")>
            {ground("g-slab", "ro-g-sheet", false, None)}
            {shape("torn", 1601, "orange", "ro-b-sheet-a", Some("smudge"))}
            {shape("splat", 1602, "pink", "ro-b-sheet-b", None)}
            {cut("bridgedeck", "ro-c-bridgedeck", 1608, 2, "(max-width: 640px) 34vw, 240px", false, 0.16, "torn")}
            {cut("architect", "ro-c-architect", 1609, 3, "(max-width: 640px) 30vw, 220px", false, 0.16, "burst")}
            {cut("foundry", "ro-c-foundry", 1603, 2, "(max-width: 640px) 90vw, 900px", false, 0.16, "blob")}
            {cut("hevelius", "ro-c-hevelius", 1604, 3, "(max-width: 640px) 50vw, 360px", false, 0.16, "blob")}
            {cut("crane", "ro-c-crane", 1605, 4, "(max-width: 640px) 40vw, 350px", false, 0.16, "blob")}
            <div class="ro-sheet">
                <span class="ro-sheet-bg" aria-hidden="true" style=sheet_bg></span>
                <ol class="ro-refs ro-refs-top" aria-hidden="true">
                    {["1", "2", "3", "4", "5", "6"].map(|r| view! { <li>{r}</li> }).collect_view()}
                </ol>
                <ol class="ro-refs ro-refs-side" aria-hidden="true">
                    {["A", "B", "C", "D"].map(|r| view! { <li>{r}</li> }).collect_view()}
                </ol>
                <div class="ro-sheet-draw">
                    <div class="ro-plan-holder">{plan_sky()}{sheet(t)}</div>
                </div>
                <p class="ro-pan-hint">
                    <span aria-hidden="true" class="ro-pan-arrow">"⟷"</span>
                    {t.s("rooms.panHint", "Drag the plan to move it. The bar is ten metres.")}
                </p>
                <div class="ro-titleblock">
                    {field(1611, "yellow", Some("weave"), "ro-tb-scale", 2.2, view! {
                        <span class="ro-scalebar" aria-hidden="true">
                            <svg viewBox="0 0 100 10" preserveAspectRatio="none" focusable="false">
                                <path d=scale(1612, 1.0, 5.0, 99.0, 5.0, 1.2, 3.0)></path>
                                <path d=scale(1613, 1.5, 0.5, 1.0, 9.5, 0.4, 1.0)></path>
                                <path d=scale(1614, 50.0, 2.0, 50.5, 8.0, 0.4, 1.0)></path>
                                <path d=scale(1615, 98.5, 0.5, 99.0, 9.5, 0.4, 1.0)></path>
                            </svg>
                        </span>
                        <span class="ro-tb-v">{t.s("rooms.scale10", "10 m")}</span>
                    })}
                    {field(1616, "lime", Some("cloth"), "ro-tb-cell", 2.2, view! {
                        <span class="ro-tb-k">{t.s("rooms.tbSheet", "Sheet")}</span>
                        <span class="ro-tb-v">{t.s("rooms.tbSheetVal", "A-01 · Ground floor · 1:100")}</span>
                    })}
                    {field(1617, "cyan", Some("smudge"), "ro-tb-cell", 2.2, view! {
                        <span class="ro-tb-k">{t.s("rooms.tbNote", "Note")}</span>
                        <span class="ro-tb-v">{t.s("rooms.tbNoteVal", "Hall as built; other rooms indicative")}</span>
                    })}
                    <div class="ro-field ro-t-violet ro-tb-cell ro-tb-read" aria-hidden="true">
                        <span class="ro-field-bg" style=clip(&jitter(1618, 2.2, 22))></span>
                        <span class="ro-tb-k">{t.s("rooms.tbPointer", "Pointer")}</span>
                        <span class="ro-tb-v">"x — y —"</span>
                    </div>
                </div>
            </div>
        </section>
    }
}

fn seven(t: T, sky: SevenPm) -> impl IntoView {
    let band = bands(t)[rooms_sky::light(sky.alt)];
    let today = if sky.alt < 0.0 {
        say(
            t.s("rooms.max.sunBelow", "Today at 19:00 the sun is {{deg}}° below the horizon ({{band}})."),
            &[("deg", &deg(sky.alt)), ("band", &band)],
        )
    } else {
        say(
            t.s("rooms.max.sunAbove", "Today at 19:00 the sun is {{deg}}° above the horizon ({{band}})."),
            &[("deg", &deg(sky.alt)), ("band", &band)],
        )
    };
    let year_words = t.s(
        "rooms.max.sevenYear",
        "At 19:00 on 21 June it stands {{june}}° above the horizon; on 21 December, {{dec}}° below.",
    );
    let year = say(year_words, &[("june", &deg(sky.june)), ("dec", &deg(sky.december))]);
    view! {
        <section class="ro-seven" aria-labelledby="ro-seven-h">
            {ground("g-sunset", "ro-g-seven", false, None)}
            <span class="ro-numeral ro-numeral-sun" aria-hidden="true">{format!("{}°", signed(sky.alt))}</span>
            {shape("burst", 1900, "yellow", "ro-sh-seven-a", Some("cloth"))}
            {ink("ribbon", 1907, "ro-ink-seven")}
            {cut("trifid", "ro-c-trifid", 1902, 2, "(max-width: 640px) 50vw, 260px", false, 0.16, "blob")}
            {cut("arateum", "ro-c-arateum", 1903, 4, "(max-width: 640px) 60vw, 560px", false, 0.16, "torn")}
            {cut("quartz", "ro-c-quartz", 1904, 3, "230px", false, 0.16, "blob")}
            {cut("moonrise", "ro-c-moonrise", 1908, 1, "(max-width: 640px) 50vw, 360px", false, 0.16, "burst")}
            {cut("nocturne", "ro-c-nocturne", 1909, 2, "(max-width: 640px) 50vw, 320px", false, 0.16, "splat")}
            <div class="ro-seven-text">
                <p class="ro-kicker ro-seven-kick">
                    {curve("ro-seven-curve".to_owned(), t.s("rooms.max.sevenKicker", "Seven in the evening").to_owned(), 1905, "ro-seven-curve", 22.0)}
                </p>
                {field(1910, "lime", Some("lattice"), "ro-slip ro-frag ro-frag-h", 2.2, view! {
                    <h2 id="ro-seven-h" class="ro-h2">{ransom(t.s("rooms.max.sevenTitle", "The light the rooms open into."))}</h2>
                })}
                {field(1911, "yellow", Some("weave"), "ro-slip ro-frag ro-frag-today", 2.2, view! {
                    <p class="ro-seven-today">{today}</p>
                })}
                {mid("haystacks", "ro-m-seven", 1912, "torn")}
                {field(1913, "cyan", Some("smudge"), "ro-slip ro-frag ro-frag-year", 2.2, view! {
                    <p data-w-year=year_words>{year}</p>
                })}
                {mid("sundial", "ro-m-seven-b", 1915, "burst")}
                <div class="ro-frag ro-index ro-frag-method">
                    <span class="ro-index-bg" aria-hidden="true" style=format!("{};{}", clip(&jitter(1914, 1.2, 20)), paper_bg("ledger"))></span>
                    <p class="ro-method">
                        {t.s("rooms.max.sevenMethod", "Computed for Gustaf Adolfs torg, 57.71° N, 11.97° E, with NOAA’s solar position equations, in Stockholm time, without refraction.")}
                    </p>
                </div>
            </div>
            <figure class=field_class("violet", None, "ro-sun-f")>
                {field_bg(1906, 2.2, None)}
                {sun_chart(t, sky)}
            </figure>
        </section>
    }
}

fn schedule(t: T) -> impl IntoView {
    let clips = (0u32..4)
        .map(|i| {
            view! {
                <clipPath id=format!("ro-torn-{i}") clipPathUnits="objectBoundingBox">
                    <path d=torn_clip(2001 + i)></path>
                </clipPath>
            }
        })
        .collect_view();
    let rows = materials(t)
        .into_iter()
        .enumerate()
        .map(|(i, (code, element, spec))| {
            let row = pic(ROW_PICS[i % ROW_PICS.len()]);
            view! {
                <tr role="row" class=format!("ro-row ro-row-{}", i % 6) style=format!("--row-pic:url({})", src_of(row, row.w / 2))>
                    <td role="cell" class="ro-ref" style=paper_bg(if i % 2 == 1 { "weave" } else { "cloth" })>{code}</td>
                    <th scope="row" role="rowheader" style=paper_bg("lattice")>{element}</th>
                    <td role="cell" style=paper_bg(if i % 2 == 1 { "ledger" } else { "smudge" })>{spec}</td>
                </tr>
            }
        })
        .collect_view();
    let caption = t.s("room.caption", "Materials schedule — foundry hall, rev. C");
    view! {
        <section class="ro-sched" aria-labelledby="ro-room">
            <svg class="ro-clips" width="0" height="0" aria-hidden="true" focusable="false">
                <defs>{clips}</defs>
            </svg>
            {ground("g-news", "ro-g-sched", false, Some(jitter(2061, 1.4, 22)))}
            {ground("g-slab", "ro-g-sched ro-g-sched-2", false, Some(jitter(2062, 3.2, 18)))}
            {ground("g-map", "ro-g-sched ro-g-sched-3", false, Some(jitter(2063, 2.8, 26)))}
            {cut("erdrinde", "ro-c-erdrinde", 2010, 1, "(max-width: 640px) 100vw, 960px", false, 0.12, "blob")}
            {cut("arduino", "ro-c-arduino", 2011, 3, "(max-width: 640px) 90vw, 820px", false, 0.16, "blob")}
            {cut("plants", "ro-c-plants", 2013, 2, "(max-width: 640px) 40vw, 260px", false, 0.16, "burst")}
            {cut("kasuga", "ro-c-kasuga", 2014, 3, "(max-width: 640px) 40vw, 240px", false, 0.16, "torn")}
            {shape("splat", 2015, "mint", "ro-sh-sched-a", None)}
            {cut("needles", "ro-c-needles", 1703, 3, "160px", false, 0.16, "blob")}
            <p class="ro-kicker ro-vert">{caption}</p>
            <h2 id="ro-room" class="ro-h2 ro-fill">{t.s("room.title", "The room, scheduled.")}</h2>
            {mid("gardini", "ro-m-sched", 2016, "splat")}
            {field(2012, "lavender", Some("smudge"), "ro-slip ro-sched-head", 2.2, view! {
                <p class="ro-sched-lede">
                    {t.s("room.lede", "Everything in the hall was either here in 1963 or chosen to admit that it was not. Nothing is distressed and nothing pretends.")}
                </p>
            })}
            <table class="ro-table" role="table">
                <caption class="ro-sr">{caption}</caption>
                <thead role="rowgroup">
                    <tr role="row">
                        <th scope="col" role="columnheader">{t.s("room.ref", "Ref")}</th>
                        <th scope="col" role="columnheader">{t.s("room.element", "Element")}</th>
                        <th scope="col" role="columnheader">{t.s("room.spec", "Specification")}</th>
                    </tr>
                </thead>
                <tbody role="rowgroup">{rows}</tbody>
            </table>
        </section>
    }
}

fn closing(t: T) -> impl IntoView {
    view! {
        <footer class="ro-foot">
            {ground("g-aurora", "ro-g-foot", false, None)}
            {cut("serpent", "ro-c-serpent", 2102, 2, "(max-width: 640px) 70vw, 640px", false, 0.16, "blob")}
            {cut("milky", "ro-c-milky", 2103, 3, "(max-width: 640px) 44vw, 300px", false, 0.16, "burst")}
            {cut("specimen", "ro-c-specimen", 2104, 1, "(max-width: 640px) 40vw, 280px", false, 0.16, "torn")}
            {shape("burst", 2105, "crimson", "ro-sh-foot-a", None)}
            <svg class="ro-foot-sky" viewBox="0 0 300 200" aria-hidden="true" focusable="false">
                {figure(&rooms_sky::NORMA, 20.0, 20.0, 120.0, 150.0, 2111, 2.0, 1.3, Some("ro-drift ro-drift-2".to_owned()))}
                {figure(&rooms_sky::LIBRA, 150.0, 30.0, 140.0, 140.0, 2131, 2.0, 1.3, Some("ro-drift ro-drift-3".to_owned()))}
            </svg>
            {field(2141, "ultra", Some("cloth"), "ro-closing-f", 2.2, view! {
                <p class="ro-closing">{ransom(t.s("rooms.closingLine", "The pattern shop seats ten."))}</p>
            })}
            <div class="ro-foot-links">
                <a href="/rebar-rutabaga/private-dining" class="ro-btn ro-btn-solid">
                    {btn_shape(2151, 7.0, 16)}
                    <span class="ro-btn-label">{t.s("rooms.closingPrivate", "Private dining")}</span>
                </a>
                <a href="/rebar-rutabaga/reservations" class="ro-btn">
                    {btn_shape(2152, 7.0, 16)}
                    <span class="ro-btn-label">{t.s("site.closing.reserve", "Take a table")}</span>
                </a>
            </div>
        </footer>
    }
}

fn page() -> impl IntoView {
    let t = use_t(NS);
    let sky = seven_pm(crate::shell::now_ms());
    let band = bands(t);
    let cards = rooms(t).into_iter().enumerate().map(|(i, room)| card(t, i, room, sky).into_any()).collect_view();
    view! {
        <div
            class="rp-page rp-p-rooms ro"
            data-tier="still"
            data-alt=sky.alt
            data-w-whole=t.s("rooms.whole", "Whole sheet")
            data-w-pan=t.s("rooms.panLabel", "Ground floor plan, wider than the screen. Drag or scroll sideways to move along it.")
            data-w-below=t.s("rooms.max.sunBelow", "Today at 19:00 the sun is {{deg}}° below the horizon ({{band}}).")
            data-w-above=t.s("rooms.max.sunAbove", "Today at 19:00 the sun is {{deg}}° above the horizon ({{band}}).")
            data-w-shortbelow=t.s("rooms.max.sunShortBelow", "Sun {{deg}}° below the horizon.")
            data-w-shortabove=t.s("rooms.max.sunShortAbove", "Sun {{deg}}° above the horizon.")
            data-w-band0=band[0]
            data-w-band1=band[1]
            data-w-band2=band[2]
            data-w-band3=band[3]
            data-w-band4=band[4]
            data-w-band5=band[5]
        >
            {head(t).into_any()}
            {plan_section(t).into_any()}
            <section class="ro-rooms" aria-labelledby="ro-rooms-list">
                <h2 id="ro-rooms-list" class="ro-sr">{t.s("rooms.listTitle", "The four rooms")}</h2>
                <div class="ro-cards">{cards}</div>
            </section>
            {seven(t, sky).into_any()}
            {schedule(t).into_any()}
            {closing(t).into_any()}
        </div>
    }
}
