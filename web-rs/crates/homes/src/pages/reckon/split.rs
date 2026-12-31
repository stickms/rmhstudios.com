//! The rent split: `lib/homes/{rent-split,rent-split-url,plan,treemap}.ts` and the markup of `split/SplitSheet.tsx`,
//! drawn by the server and again by the browser after each edit.

use site_ui::calc::html::esc;
use site_ui::icons::{Icon, markup};

use super::say::{Words, fixed1, js_number, money, number};

pub const MAX_ROOMS: usize = 8;
/// Code in the address, multiplier and word of each feature, in React's order.
pub const FEATURES: [(&str, f64, &str); 5] = [
    ("pb", 1.2, "rs-f-bath"),
    ("ba", 1.08, "rs-f-balcony"),
    ("wc", 1.05, "rs-f-closet"),
    ("nw", 0.8, "rs-f-nowindow"),
    ("sn", 0.95, "rs-f-noise"),
];
const BATH: usize = 0;
const BALCONY: usize = 1;
const CLOSET: usize = 2;
const NO_WINDOW: usize = 3;
const NOISE: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub name: String,
    pub area: f64,
    pub features: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The rent field as typed.
    pub rent: String,
    /// The rent the address keeps while the field holds no rent.
    pub first: f64,
    /// Percent shared evenly, 0 to 90.
    pub shared: f64,
    pub rooms: Vec<Room>,
}

fn clean(name: &str) -> String {
    name.replace(['|', '~'], " ").trim().chars().take(24).collect()
}

/// An address value: React writes a string that looks like a number in quotes.
pub fn plain(value: &str) -> String {
    serde_json::from_str::<String>(value).unwrap_or_else(|_| value.to_owned())
}

/// `parseRentSplit`.
pub fn parse(rent: Option<&str>, shared: Option<&str>, rooms: Option<&str>) -> State {
    let (rent, shared) = (js_number(rent), js_number(shared));
    let mut read = Vec::new();
    for part in rooms.unwrap_or_default().split('|').take(MAX_ROOMS) {
        let mut fields = part.split('~');
        let (name, area, features) =
            (fields.next().unwrap_or_default(), fields.next().unwrap_or_default(), fields.next().unwrap_or_default());
        let area = js_number(Some(area));
        if clean(name).is_empty() || !(area > 0.0 && area <= 10_000.0) {
            continue;
        }
        let features = features.split('.').filter_map(|c| FEATURES.iter().position(|f| f.0 == c)).collect();
        read.push(Room { name: clean(name), area, features });
    }
    if read.len() < 2 {
        read = vec![
            Room { name: "Room 1".into(), area: 150.0, features: vec![BATH] },
            Room { name: "Room 2".into(), area: 120.0, features: Vec::new() },
        ];
    }
    let rent = if rent.is_finite() && rent > 0.0 && rent <= 100_000.0 { rent } else { 2400.0 };
    let shared = if shared.is_finite() { (shared + 0.5).floor().clamp(0.0, 90.0) } else { 30.0 };
    State { rent: rent.to_string(), first: rent, shared, rooms: read }
}

/// `serializeRentSplit`, as the three values of the address.
pub fn serialize(state: &State) -> [(&'static str, String); 3] {
    let rent = if valid(state) { js_number(Some(&state.rent)) } else { state.first };
    let rooms: Vec<String> = state
        .rooms
        .iter()
        .map(|r| {
            let name = clean(&r.name);
            let name = if name.is_empty() { "Room".to_owned() } else { name };
            let codes: Vec<&str> = r.features.iter().map(|f| FEATURES[*f].0).collect();
            format!("{name}~{}~{}", r.area, codes.join("."))
        })
        .collect();
    [("rent", rent.to_string()), ("shared", state.shared.to_string()), ("rooms", rooms.join("|"))]
}

pub fn valid(state: &State) -> bool {
    let rent = js_number(Some(&state.rent));
    rent.is_finite() && rent > 0.0 && rent <= 100_000.0
}

fn points(room: &Room) -> f64 {
    room.features.iter().fold(room.area.max(0.0), |p, f| p * FEATURES[*f].1)
}

/// Whole cents split by weight, summing exactly (largest remainder).
pub fn apportion(total: i64, weights: &[f64]) -> Vec<i64> {
    let sum: f64 = weights.iter().sum();
    let raw: Vec<f64> = weights
        .iter()
        .map(|w| if sum > 0.0 { total as f64 * w / sum } else { total as f64 / weights.len() as f64 })
        .collect();
    let mut floors: Vec<i64> = raw.iter().map(|r| r.floor() as i64).collect();
    let left = total - floors.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..raw.len()).collect();
    order.sort_by(|a, b| (raw[*b] - raw[*b].floor()).total_cmp(&(raw[*a] - raw[*a].floor())).then(a.cmp(b)));
    for i in order.into_iter().take(left.max(0) as usize) {
        floors[i] += 1;
    }
    floors
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    pub points: f64,
    pub shared: i64,
    pub private: i64,
    pub cents: i64,
}

#[derive(Debug)]
pub struct Model {
    pub valid: bool,
    pub total: i64,
    pub details: Vec<Share>,
    pub shared_total: i64,
    pub points: f64,
    pub sum: i64,
}

pub fn model(state: &State) -> Model {
    let valid = valid(state);
    let total = if valid { (js_number(Some(&state.rent)) * 100.0 + 0.5).floor() as i64 } else { 0 };
    let mut details = Vec::new();
    if !state.rooms.is_empty() && total > 0 {
        let share = (state.shared / 100.0).clamp(0.0, 1.0);
        let points: Vec<f64> = state.rooms.iter().map(points).collect();
        let shared_cents = (total as f64 * share + 0.5).floor() as i64;
        let shared = apportion(shared_cents, &vec![1.0; state.rooms.len()]);
        let private = apportion(total - shared_cents, &points);
        details = (0..state.rooms.len())
            .map(|i| Share { points: points[i], shared: shared[i], private: private[i], cents: shared[i] + private[i] })
            .collect();
    }
    Model {
        valid,
        total,
        shared_total: details.iter().map(|d| d.shared).sum(),
        points: details.iter().map(|d| d.points).sum(),
        sum: details.iter().map(|d| d.cents).sum(),
        details,
    }
}

/// Which rooms hold a cent they were lifted by (`remainderRooms`).
fn remainder(state: &State, m: &Model) -> Vec<bool> {
    let n = m.details.len() as f64;
    let shared = (m.total as f64 * (state.shared / 100.0).clamp(0.0, 1.0) + 0.5).floor();
    let private = m.total as f64 - shared;
    m.details
        .iter()
        .map(|d| {
            let exact = shared / n + if m.points > 0.0 { private * d.points / m.points } else { private / n };
            d.cents as f64 > exact.floor() && d.cents as f64 - exact > 0.0001
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

fn worst(areas: &[f64], side: f64) -> f64 {
    let sum: f64 = areas.iter().sum();
    if sum == 0.0 || side == 0.0 {
        return f64::INFINITY;
    }
    let max = areas.iter().copied().fold(f64::MIN, f64::max);
    let min = areas.iter().copied().fold(f64::MAX, f64::min);
    let s2 = side * side;
    ((s2 * max) / (sum * sum)).max((sum * sum) / (s2 * min))
}

/// The squarified treemap (`treemap.ts`), rects as fractions of the box.
fn squarify(values: &[f64], width: f64, height: f64) -> Vec<Rect> {
    let total: f64 = values.iter().map(|v| v.max(0.0)).sum();
    let mut out = vec![Rect::default(); values.len()];
    if total <= 0.0 || width <= 0.0 || height <= 0.0 {
        return out;
    }
    let mut order: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| (i, v.max(0.0) / total * width * height))
        .filter(|(_, area)| *area > 0.0)
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut free = Rect { x: 0.0, y: 0.0, w: width, h: height };
    let mut row: Vec<(usize, f64)> = Vec::new();
    let mut place = |row: &mut Vec<(usize, f64)>, free: &mut Rect| {
        let sum: f64 = row.iter().map(|r| r.1).sum();
        if free.w >= free.h {
            let rw = sum / free.h;
            let mut cy = free.y;
            for (i, area) in row.drain(..) {
                let rh = area / rw;
                out[i] = Rect { x: free.x, y: cy, w: rw, h: rh };
                cy += rh;
            }
            free.x += rw;
            free.w -= rw;
        } else {
            let rh = sum / free.w;
            let mut cx = free.x;
            for (i, area) in row.drain(..) {
                let rw = area / rh;
                out[i] = Rect { x: cx, y: free.y, w: rw, h: rh };
                cx += rw;
            }
            free.y += rh;
            free.h -= rh;
        }
    };
    for item in order {
        let side = free.w.min(free.h);
        let now: Vec<f64> = row.iter().map(|r| r.1).collect();
        let mut with = now.clone();
        with.push(item.1);
        if !row.is_empty() && worst(&with, side) > worst(&now, side) {
            place(&mut row, &mut free);
        }
        row.push(item);
    }
    if !row.is_empty() {
        place(&mut row, &mut free);
    }
    out.iter().map(|r| Rect { x: r.x / width, y: r.y / height, w: r.w / width, h: r.h / height }).collect()
}

const SHEET: f64 = 640.0;
const BUILDING: Rect = Rect { x: 36.0, y: 36.0, w: 568.0, h: 468.0 };
const CELL: u32 = 16;
const MIN_CORE: f64 = 0.08;

/// The core, then each room; and which rooms are above the core (`layoutPlan`).
pub fn layout(points: &[f64], shared: f64) -> (Vec<Rect>, Vec<bool>) {
    let f = shared.clamp(MIN_CORE, 0.9);
    let mut top = vec![true; points.len()];
    if points.len() >= 2 {
        let mut order: Vec<usize> = (0..points.len()).collect();
        order.sort_by(|a, b| points[*b].max(0.0).total_cmp(&points[*a].max(0.0)).then(a.cmp(b)));
        let (mut above, mut below) = (0.0, 0.0);
        for i in order {
            if above <= below {
                above += points[i].max(0.0);
            } else {
                below += points[i].max(0.0);
                top[i] = false;
            }
        }
    }
    let sum = |side: bool| points.iter().zip(&top).filter(|(_, t)| **t == side).map(|(p, _)| p.max(0.0)).sum::<f64>();
    let (top_sum, all) = (sum(true), sum(true) + sum(false));
    let core_h = BUILDING.h * f;
    let rooms_h = BUILDING.h - core_h;
    let top_h = if all > 0.0 { rooms_h * top_sum / all } else { rooms_h / 2.0 };
    let core = Rect { x: BUILDING.x, y: BUILDING.y + top_h, w: BUILDING.w, h: core_h };
    let mut boxes = vec![Rect { x: BUILDING.x, y: BUILDING.y, w: 0.0, h: 0.0 }; points.len() + 1];
    boxes[0] = core;
    for side in [true, false] {
        let of: Vec<usize> = (0..points.len()).filter(|i| top[*i] == side).collect();
        if of.is_empty() {
            continue;
        }
        let (gh, y0) = if side { (top_h, BUILDING.y) } else { (rooms_h - top_h, core.y + core.h) };
        let values: Vec<f64> = of.iter().map(|i| points[*i].max(0.0)).collect();
        for (k, r) in squarify(&values, BUILDING.w, gh).into_iter().enumerate() {
            boxes[of[k] + 1] =
                Rect { x: BUILDING.x + r.x * BUILDING.w, y: y0 + r.y * gh, w: r.w * BUILDING.w, h: r.h * gh };
        }
    }
    (boxes, top)
}

/// Where the plan's rectangles are going.
pub fn target(state: &State, m: &Model) -> (Vec<Rect>, Vec<bool>) {
    layout(&m.details.iter().map(|d| d.points).collect::<Vec<_>>(), state.shared / 100.0)
}

/// An amount isolated, so a right-to-left sentence keeps its currency and figure together.
fn cash(lang: &str, cents: i64) -> String {
    format!("\u{2068}{}\u{2069}", money(lang, cents as f64 / 100.0, 2))
}

fn glyph(kind: usize) -> String {
    let body = match kind {
        BATH => {
            r#"<rect x="2" y="8" width="6" height="12"></rect><ellipse cx="15" cy="14" rx="7" ry="6"></ellipse><rect x="25" y="6" width="13" height="16" rx="2"></rect><circle cx="31.5" cy="14" r="3.2"></circle>"#
        }
        BALCONY => {
            r#"<rect x="3" y="9" width="34" height="11"></rect><path d="M9 20L15 9M16 20L22 9M23 20L29 9M30 20L36 9" stroke-width="1.2"></path>"#
        }
        CLOSET => {
            r#"<rect x="5" y="5" width="30" height="18"></rect><path d="M5 11H35" stroke-width="1.2"></path><path d="M12 11V19M20 11V19M28 11V19" stroke-width="1.2"></path>"#
        }
        NO_WINDOW => {
            r#"<path d="M2 14H38" stroke-width="3"></path><path d="M9 9L15 19M9 19L15 9M17 9L23 19M17 19L23 9M25 9L31 19M25 19L31 9" stroke-width="1.2"></path>"#
        }
        NOISE => r#"<path d="M2 14L7 6L12 22L17 6L22 22L27 6L32 22L38 14"></path>"#,
        _ => "",
    };
    format!(
        r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round">{body}</g>"#
    )
}

fn dim(x1: f64, x2: f64, y: f64, label: &str, tick: bool) -> String {
    let rem = if tick {
        format!(r#"<path class="sp-dim-rem" d="M{x2} {}V{}"></path>"#, y - 16.0, y - 8.0)
    } else {
        String::new()
    };
    format!(
        r#"<g class="sp-dim"><path d="M{x1} {y}H{x2}"></path><path class="sp-dim-tick" d="M{} {}L{} {}M{} {}L{} {}"></path><text x="{}" y="{}" text-anchor="middle">{}</text>{rem}</g>"#,
        x1 - 4.0,
        y + 4.0,
        x1 + 4.0,
        y - 4.0,
        x2 - 4.0,
        y + 4.0,
        x2 + 4.0,
        y - 4.0,
        (x1 + x2) / 2.0,
        y - 6.0,
        esc(label)
    )
}

fn zig(x: f64, y: f64) -> String {
    let mut d = format!("M{x} {y}");
    for i in 1..=8 {
        d.push_str(&format!("L{} {}", x + if i % 2 == 1 { 5.0 } else { -1.0 }, y + 44.0 * f64::from(i) / 8.0));
    }
    d
}

fn letter(i: usize) -> char {
    "ABCDEFGH".chars().nth(i).unwrap_or('?')
}

fn core_label(w: &Words, lang: &str, state: &State, m: &Model, core: Rect) -> String {
    if core.h < 20.0 {
        return String::new();
    }
    let each = cash(lang, m.details.first().map_or(0, |d| d.shared));
    let pct = state.shared.to_string();
    let two = core.h >= 56.0;
    let width = (core.w - 24.0).min(if two { 292.0 } else { 330.0 });
    let height = if two { 44.0 } else { 24.0 };
    let (cx, cy) = (core.x + core.w / 2.0, core.y + core.h / 2.0);
    let text = if two {
        let one = w.fill("sp-core-1", &[("pct", &pct)]);
        let count = state.rooms.len().to_string();
        let two = w.fill("sp-core-2", &[("total", &cash(lang, m.shared_total)), ("count", &count), ("each", &each)]);
        format!(
            r#"<text x="{cx}" y="{}" text-anchor="middle" class="sp-core-h">{}</text><text x="{cx}" y="{}" text-anchor="middle">{}</text>"#,
            cy - 4.0,
            esc(&one),
            cy + 14.0,
            esc(&two)
        )
    } else {
        format!(
            r#"<text x="{cx}" y="{}" text-anchor="middle" class="sp-core-h">{}</text>"#,
            cy + 4.5,
            esc(&format!("{pct}% · {each}"))
        )
    };
    format!(
        r#"<g class="sp-corelabel"><rect x="{}" y="{}" width="{width}" height="{height}"></rect>{text}</g>"#,
        cx - width / 2.0,
        cy - height / 2.0
    )
}

/// What is inside the plan's `<svg>`, with its rectangles where `boxes` says.
pub fn svg(
    w: &Words,
    lang: &str,
    state: &State,
    m: &Model,
    boxes: &[Rect],
    top: &[bool],
    active: Option<usize>,
) -> String {
    let mut out = format!(
        r#"<defs><pattern id="sp-g1" width="{CELL}" height="{CELL}" patternUnits="userSpaceOnUse"><path d="M{CELL} 0H0V{CELL}" class="sp-g-minor"></path></pattern><pattern id="sp-g5" width="{five}" height="{five}" patternUnits="userSpaceOnUse"><path d="M{five} 0H0V{five}" class="sp-g-major"></path></pattern><pattern id="sp-hatch" width="9" height="9" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V9" class="sp-hatch-line"></path></pattern><pattern id="sp-hatch-g" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)"><path d="M0 0V7" class="sp-hatch-grey"></path></pattern></defs><rect width="{SHEET}" height="{SHEET}" class="sp-paper"></rect><rect width="{SHEET}" height="{SHEET}" fill="url(#sp-g1)"></rect><rect width="{SHEET}" height="{SHEET}" fill="url(#sp-g5)"></rect>"#,
        five = CELL * 5
    );
    if m.valid && !m.details.is_empty() && boxes.len() == m.details.len() + 1 {
        let core = boxes[0];
        let Rect { x, y, w: cw, h } = core;
        out.push_str(&format!(
            r#"<rect x="{x}" y="{y}" width="{cw}" height="{h}" class="sp-paper"></rect><rect x="{x}" y="{y}" width="{cw}" height="{h}" fill="url(#sp-hatch)" class="sp-core"></rect>"#
        ));
        out.push_str(&core_label(w, lang, state, m, core));
        let rem = remainder(state, m);
        for (i, r) in boxes.iter().skip(1).enumerate() {
            let (Some(room), Some(d)) = (state.rooms.get(i), m.details.get(i)) else { continue };
            if r.w < 2.0 || r.h < 2.0 {
                continue;
            }
            let up = top[i];
            let has = |f: usize| room.features.contains(&f);
            let dw = (r.h * 0.45).min(r.w * 0.4).clamp(14.0, 32.0);
            let dx = r.x + r.w - 12.0 - dw;
            let edge = if up { r.y + r.h } else { r.y };
            let ext = if up { r.y } else { r.y + r.h };
            let ww = (r.w * 0.4).min(48.0);
            let wx = r.x + (r.w - ww) / 2.0;
            let full = r.w >= 150.0 && r.h >= 120.0;
            let tiny = r.w < 96.0 || r.h < 84.0;
            let symbols: Vec<usize> = [BATH, CLOSET].into_iter().filter(|f| has(*f)).collect();
            let amount = cash(lang, d.cents);
            let amount_label = if r.w >= 200.0 { format!("{amount} / {}", w.get("sp-month")) } else { amount.clone() };
            let area_y = r.y + 58.0;
            let money_y = if up { r.y + r.h - 50.0 } else { r.y + r.h - 22.0 };
            let on = if active == Some(i) { " is-active" } else { "" };
            out.push_str(&format!(
                r#"<g class="sp-room sp-f{}{on}" data-room="{i}"><rect x="{}" y="{}" width="{}" height="{}" class="sp-wall"></rect>"#,
                i % 3,
                r.x,
                r.y,
                r.w,
                r.h
            ));
            if has(BALCONY) && r.w > 50.0 {
                let y = if up { BUILDING.y - 16.0 } else { BUILDING.y + BUILDING.h };
                out.push_str(&format!(
                    r#"<rect x="{}" y="{y}" width="{}" height="16" class="sp-balcony"></rect>"#,
                    r.x + 10.0,
                    r.w - 20.0
                ));
            }
            out.push_str(&format!(
                r#"<rect x="{}" y="{}" width="22" height="22" class="sp-letter"></rect><text x="{}" y="{}" text-anchor="middle" class="sp-letter-t">{}</text>"#,
                r.x + 8.0,
                r.y + 10.0,
                r.x + 19.0,
                r.y + 26.0,
                letter(i)
            ));
            if !tiny {
                let name = if room.name.is_empty() { format!("#{}", i + 1) } else { room.name.clone() };
                let max = (((r.w - 62.0) / 8.2).floor().max(3.0)) as usize;
                let name = if name.chars().count() > max {
                    format!("{}…", name.chars().take(max - 1).collect::<String>())
                } else {
                    name
                };
                out.push_str(&format!(
                    r#"<text x="{}" y="{}" class="sp-name" style="unicode-bidi:plaintext">{}</text>"#,
                    r.x + 38.0,
                    r.y + 26.0,
                    esc(&name)
                ));
            }
            if full {
                out.push_str(&dim(
                    r.x + 14.0,
                    r.x + r.w - 14.0,
                    area_y,
                    &format!("{} ft²", number(lang, room.area)),
                    false,
                ));
                out.push_str(&dim(r.x + 14.0, r.x + r.w - 14.0, money_y, &amount_label, rem.get(i) == Some(&true)));
            } else {
                out.push_str(&format!(
                    r#"<text x="{}" y="{}" text-anchor="middle" class="sp-money">{}</text>"#,
                    r.x + r.w / 2.0,
                    r.y + r.h / 2.0 + 14.0,
                    esc(&amount)
                ));
            }
            if r.h >= (if up { 170.0 } else { 140.0 }) && !symbols.is_empty() {
                out.push_str(&format!(
                    r#"<g class="sp-sym" transform="translate({},{})">"#,
                    r.x + r.w / 2.0 - symbols.len() as f64 * 24.0,
                    r.y + r.h / 2.0 - 10.0
                ));
                for (k, f) in symbols.iter().enumerate() {
                    out.push_str(&format!(r#"<g transform="translate({},0)">{}</g>"#, k * 48, glyph(*f)));
                }
                out.push_str("</g>");
            }
            if has(NOISE) && r.h > 80.0 {
                out.push_str(&format!(
                    r#"<path class="sp-zig" d="{}"></path>"#,
                    zig(r.x + 6.0, r.y + r.h / 2.0 - 22.0)
                ));
            }
            if has(NO_WINDOW) {
                out.push_str(r#"<g class="sp-nowin">"#);
                for o in [-14.0, 0.0, 14.0] {
                    let c = r.x + r.w / 2.0 + o;
                    out.push_str(&format!(
                        r#"<path d="M{} {}L{} {}M{} {}L{} {}"></path>"#,
                        c - 4.0,
                        ext - 5.0,
                        c + 4.0,
                        ext + 5.0,
                        c - 4.0,
                        ext + 5.0,
                        c + 4.0,
                        ext - 5.0
                    ));
                }
                out.push_str("</g>");
            } else if r.w > 60.0 {
                out.push_str(&format!(
                    r#"<g class="sp-win"><rect x="{wx}" y="{}" width="{ww}" height="7" class="sp-gap"></rect><path d="M{wx} {}H{}M{wx} {}H{}"></path></g>"#,
                    ext - 3.5,
                    ext - 2.0,
                    wx + ww,
                    ext + 2.0,
                    wx + ww
                ));
            }
            let (leaf, sweep, far) = if up { (edge - dw, 1, edge - dw) } else { (edge + dw, 0, edge + dw) };
            out.push_str(&format!(
                r#"<g class="sp-door"><rect x="{dx}" y="{}" width="{dw}" height="7" class="sp-gap"></rect><path d="M{dx} {edge}V{leaf}"></path><path d="M{dx} {far}A{dw} {dw} 0 0 {sweep} {} {edge}" class="sp-swing"></path></g></g>"#,
                edge - 3.5,
                dx + dw
            ));
        }
        let Rect { x, y, w: bw, h } = BUILDING;
        out.push_str(&format!(r#"<rect x="{x}" y="{y}" width="{bw}" height="{h}" class="sp-outer"></rect>"#));
    }
    if !m.valid {
        out.push_str(&format!(
            r#"<text x="{0}" y="{0}" text-anchor="middle" class="sp-money">{1}</text>"#,
            SHEET / 2.0,
            w.e("sp-invalid")
        ));
    }
    out
}

pub fn scale(w: &Words, lang: &str, m: &Model) -> String {
    if !m.valid {
        return "—".into();
    }
    let cells = (BUILDING.w * BUILDING.h) / f64::from(CELL * CELL);
    let cell = cash(lang, (m.total as f64 / cells + 0.5).floor() as i64);
    esc(&w.fill("sp-scale", &[("amount", &cell)]))
}

/// The working under one room, when there is a rent to split.
pub fn calc(w: &Words, lang: &str, state: &State, m: &Model, i: usize) -> String {
    let (Some(room), Some(d)) = (state.rooms.get(i), m.details.get(i)) else { return String::new() };
    let factors: Vec<String> = room
        .features
        .iter()
        .map(|f| format!("× {} {}", FEATURES[*f].1, w.get(FEATURES[*f].2).to_lowercase()))
        .collect();
    let name = if room.name.is_empty() { format!("#{}", i + 1) } else { room.name.clone() };
    let pays = w.fill("rs-pays", &[("name", &name), ("amount", &cash(lang, d.cents))]);
    let cent =
        if remainder(state, m).get(i) == Some(&true) { format!("<em> {}</em>", w.e("sp-cent")) } else { String::new() };
    let of = fixed1(d.points);
    let points =
        w.fill("rs-d-points", &[("area", &room.area.to_string()), ("factors", &factors.join(" ")), ("points", &of)]);
    let shared = w.fill(
        "rs-d-shared",
        &[
            ("total", &cash(lang, m.shared_total)),
            ("pct", &state.shared.to_string()),
            ("rooms", &state.rooms.len().to_string()),
            ("amount", &cash(lang, d.shared)),
        ],
    );
    let private = w.fill(
        "rs-d-private",
        &[
            ("total", &cash(lang, m.total - m.shared_total)),
            ("points", &of),
            ("all", &fixed1(m.points)),
            ("amount", &cash(lang, d.private)),
        ],
    );
    format!(
        r#"<div class="sp-calc"><p class="sp-pays">{}{cent}</p><ul><li>{}</li><li>{}</li><li>{}</li></ul></div>"#,
        esc(&pays),
        esc(&points),
        esc(&shared),
        esc(&private)
    )
}

/// The inside of `ul.sp-rows`.
pub fn rows(w: &Words, lang: &str, state: &State, m: &Model) -> String {
    let mut out = String::new();
    for (i, room) in state.rooms.iter().enumerate() {
        out.push_str(&format!(
            r#"<li class="sp-row" data-row="{i}"><div class="sp-row-h"><span class="sp-row-letter" aria-hidden="true">{}</span><label class="sp-fl sp-grow"><span>{}</span><input class="sp-field" data-name maxlength="24" value="{}"></label><label class="sp-fl sp-area"><span>{}</span><input class="sp-field sp-num" data-area type="number" inputmode="decimal" min="1" max="10000" step="any" value="{}"></label>"#,
            letter(i),
            w.e("rs-room-name"),
            esc(&room.name),
            w.e("sp-area"),
            room.area
        ));
        if state.rooms.len() > 2 {
            out.push_str(&format!(
                r#"<button type="button" class="sp-x" data-remove aria-label="{}">{}</button>"#,
                w.e("rs-remove"),
                markup(Icon::Trash2, "").replace(r#"width="24" height="24""#, r#"width="18" height="18""#)
            ));
        }
        out.push_str(&format!(r#"</div><div class="sp-feats" role="group" aria-label="{}">"#, w.e("rs-features")));
        for (f, (_, _, word)) in FEATURES.iter().enumerate() {
            let on = room.features.contains(&f);
            out.push_str(&format!(
                r#"<button type="button" class="sp-feat" data-feat="{f}" aria-pressed="{on}"><svg viewBox="0 0 40 28" aria-hidden="true">{}</svg><span>{}</span><b aria-hidden="true">{}</b></button>"#,
                glyph(f),
                w.e(word),
                if on { "✓" } else { "" }
            ));
        }
        out.push_str("</div>");
        out.push_str(&calc(w, lang, state, m, i));
        out.push_str("</li>");
    }
    out
}

/// The button and the line under the rows.
pub fn tail(w: &Words, lang: &str, state: &State, m: &Model) -> String {
    let mut out = String::new();
    if state.rooms.len() < MAX_ROOMS {
        out.push_str(&format!(
            r#"<button type="button" class="sp-add" data-add>{}{}</button>"#,
            markup(Icon::Plus, "").replace(r#"width="24" height="24""#, r#"width="18" height="18""#),
            w.e("rs-add")
        ));
    }
    if m.valid {
        let said = w.fill("rs-check", &[("total", &cash(lang, m.total)), ("sum", &cash(lang, m.sum))]);
        out.push_str(&format!(r#"<p class="sp-note">{}</p>"#, esc(&said)));
    }
    out
}

/// The inside of the foot's first child.
pub fn total(w: &Words, lang: &str, m: &Model) -> String {
    let sum = if m.valid { cash(lang, m.sum) } else { "—".into() };
    let ok = if m.valid && m.sum == m.total {
        format!(r#"<span class="sp-foot-ok"> {}</span>"#, w.e("sp-adds-up"))
    } else {
        String::new()
    };
    format!(
        r#"<span class="sp-foot-l">{}</span><b class="sp-foot-n">{}</b><span class="sp-foot-u"> / {}</span>{ok}"#,
        w.e("sp-total"),
        esc(&sum),
        w.e("sp-month")
    )
}

pub fn plan_alt(w: &Words, state: &State) -> String {
    w.fill("sp-plan-alt", &[("count", &state.rooms.len().to_string())])
}

/// Everything inside `.sp-in`, after the sheet reference.
pub fn sheet(w: &Words, lang: &str, state: &State, copy_class: &str) -> String {
    let m = model(state);
    let (boxes, top) = target(state, &m);
    let mut key = format!(
        r#"<span class="sp-key-h">{}</span><span class="sp-key-i"><svg viewBox="0 0 40 28" aria-hidden="true"><rect x="2" y="3" width="36" height="22" fill="url(#sp-hatch)" stroke="currentColor" stroke-width="1.4"></rect></svg>{}</span>"#,
        w.e("sp-key"),
        w.e("sp-key-core")
    );
    for (f, (_, _, word)) in FEATURES.iter().enumerate() {
        key.push_str(&format!(
            r#"<span class="sp-key-i"><svg viewBox="0 0 40 28" aria-hidden="true">{}</svg>{}</span>"#,
            glyph(f),
            w.e(word)
        ));
    }
    let pct = state.shared.to_string();
    format!(
        r#"<div class="sp-grid"><figure class="sp-sheet" aria-label="{plan}"><div class="sp-pad"><svg viewBox="0 0 {SHEET} {SHEET}" class="sp-svg" role="img" aria-label="{alt}">{svg}</svg><div class="sp-tb"><h1 class="sp-tb-title">{title}</h1><p class="sp-tb-row">{scale}</p><p class="sp-tb-row" data-today>&#160;</p></div></div><figcaption class="sp-key">{key}</figcaption></figure><p class="sp-lede">{lede}</p><aside class="sp-ledger" aria-label="{ledger}"><div class="sp-led-scroll"><div class="sp-fields"><label class="sp-fl"><span>{rent_label}</span><input class="sp-field sp-num" data-rent type="number" inputmode="decimal" min="1" max="100000" step="any" value="{rent}"></label><div class="sp-fl"><span id="sp-shared-l">{shared_label}</span><div class="sp-range"><input type="range" data-shared min="0" max="90" step="5" aria-labelledby="sp-shared-l" aria-valuetext="{pct}%" value="{pct}"><i aria-hidden="true" class="sp-range-ticks"></i></div><small>{hint}</small></div></div><ul class="sp-rows">{rows}</ul>{tail}</div><div class="sp-foot" role="status" aria-live="polite"><div>{total}</div><button type="button" class="{copy_class} sp-copy" data-copy>{icon}<span><span class="sp-copy-t">{copy}</span></span><span class="sr-only" role="status" aria-live="polite"></span></button></div></aside></div>"#,
        plan = w.e("sp-plan-label"),
        alt = esc(&plan_alt(w, state)),
        svg = svg(w, lang, state, &m, &boxes, &top, None),
        title = w.e("sp-title"),
        scale = scale(w, lang, &m),
        lede = w.e("rsp-page-intro"),
        ledger = w.e("sp-ledger"),
        rent_label = w.e("rs-rent"),
        rent = esc(&state.rent),
        shared_label = esc(&w.fill("rs-shared", &[("pct", &pct)])),
        hint = w.e("rs-shared-hint"),
        rows = rows(w, lang, state, &m),
        tail = tail(w, lang, state, &m),
        total = total(w, lang, &m),
        icon = markup(Icon::Copy, ""),
        copy = w.e("rs-copy"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    // The numbers are what the TypeScript in lib/homes gave for the same input.
    #[test]
    fn a_split_is_the_typescripts() {
        let state = parse(Some("2750.55"), Some("35"), Some("Big~180~pb.ba|Small~95.5~nw|Mid~140~wc.sn"));
        let m = model(&state);
        let got: Vec<(i64, i64, i64)> = m.details.iter().map(|d| (d.shared, d.private, d.cents)).collect();
        assert_eq!(got, [(32090, 92821, 124_911), (32090, 30399, 62489), (32089, 55566, 87655)]);
        assert!(near(m.details[0].points, 233.280_000_000_000_03) && near(m.details[2].points, 139.65));
        assert_eq!(remainder(&state, &m), [true, true, false]);
        let address = serialize(&state);
        assert_eq!(address[0].1, "2750.55");
        assert_eq!(address[2].1, "Big~180~pb.ba|Small~95.5~nw|Mid~140~wc.sn");
        assert_eq!(apportion(100, &[1.0, 1.0, 1.0]), [34, 33, 33]);
    }

    #[test]
    fn the_plan_is_the_typescripts() {
        let (boxes, top) = layout(&[233.280_000_000_000_03, 76.4, 139.65], 0.35);
        assert!(near(boxes[0].y, 193.932_423_831_037_34) && near(boxes[0].h, 163.8));
        assert!(near(boxes[2].x, 403.142_791_020_597_1) && near(boxes[2].w, 200.857_208_979_402_94));
        assert_eq!(top, [true, false, false]);
        let (boxes, _) = layout(&[150.0, 120.0, 100.0, 90.0, 80.0, 70.0, 60.0], 0.0);
        assert!(near(boxes[1].w, 274.838_709_677_419_4) && near(boxes[1].h, 199.214_328_358_208_97));
        assert!(near(boxes[7].y, 404.851_855_010_661) && near(boxes[7].h, 99.148_144_989_339_04));
    }

    #[test]
    fn a_bad_address_falls_back() {
        let state = parse(Some("-3"), None, Some("only~10~"));
        assert_eq!((state.rent.as_str(), state.shared, state.rooms.len()), ("2400", 30.0, 2));
    }
}
