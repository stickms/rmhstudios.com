//! A fashion plate, drawn as a couture croquis (`components/rmhfashion/site/FashionPlate.tsx`, number for number): the
//! look's height, build and taper shape the body, and each garment is drawn from the body part it covers plus its own
//! thickness, innermost first. The plate is written as SVG text.

use std::fmt::{self, Display, Write};

use crate::data::{Outfit, round};
use crate::html::e;

const INK: &str = "var(--f-plate-ink, #1d1813)";
const PAPER: &str = "var(--f-plate-paper, #efe6d4)";

type Pt = [f64; 2];

/// A number as JavaScript writes it.
#[derive(Clone, Copy)]
pub struct N(pub f64);

impl Display for N {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = if self.0 == 0.0 { 0.0 } else { self.0 };
        write!(out, "{n}")
    }
}

fn f(n: f64) -> N {
    N(round(n * 10.0) / 10.0)
}

fn at(p: Pt) -> String {
    format!("{} {}", f(p[0]), f(p[1]))
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_pt(a: Pt, b: Pt, t: f64) -> Pt {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t)]
}

fn curve(p0: Pt, p1: Pt, p2: Pt, p3: Pt) -> String {
    let c1 = [p1[0] + (p2[0] - p0[0]) / 6.0, p1[1] + (p2[1] - p0[1]) / 6.0];
    let c2 = [p2[0] - (p3[0] - p1[0]) / 6.0, p2[1] - (p3[1] - p1[1]) / 6.0];
    format!("C{} {} {}", at(c1), at(c2), at(p2))
}

/// Catmull-Rom through the points, as cubic segments from the first point onward.
fn seg(p: &[Pt]) -> String {
    let last = p.len() - 1;
    (0..last).map(|i| curve(p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(last)])).collect()
}

/// A closed smooth blob through the points.
fn blob(p: &[Pt]) -> String {
    let n = p.len();
    let mut d = format!("M{}", at(p[0]));
    for i in 0..n {
        d.push_str(&curve(p[(i + n - 1) % n], p[i], p[(i + 1) % n], p[(i + 2) % n]));
    }
    d.push('Z');
    d
}

fn line(p: &[Pt]) -> String {
    format!("M{}{}", at(p[0]), seg(p))
}

fn reversed(p: &[Pt]) -> Vec<Pt> {
    p.iter().rev().copied().collect()
}

#[derive(Clone, Copy)]
struct Joint {
    p: Pt,
    w: f64,
}

/// Interpolate a table of `[y, value]` rows.
fn table(rows: &[[f64; 2]], y: f64) -> f64 {
    if y <= rows[0][0] {
        return rows[0][1];
    }
    for pair in rows.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if y <= b[0] {
            return lerp(a[1], b[1], (y - a[0]) / (b[0] - a[0]));
        }
    }
    rows[rows.len() - 1][1]
}

const HEAD: Pt = [96.0, 52.0];
const NECK_TOP: Pt = [97.0, 72.0];
const NECK_BASE: Pt = [98.0, 96.0];

pub struct Body {
    build: f64,
    sw: f64,
    bw: f64,
    ww: f64,
    hw: f64,
}

impl Body {
    pub fn new(o: &Outfit) -> Self {
        let (build, taper) = (o.figure.build, o.figure.taper);
        Self {
            build,
            sw: 20.5 + build * 4.5 + taper * 5.0,
            bw: 15.0 + build * 4.0,
            ww: 11.4 + build * 5.0 - taper * 3.4,
            hw: 19.0 + build * 6.5,
        }
    }

    fn sx(&self, y: f64) -> f64 {
        table(&[[96.0, 98.0], [170.0, 100.5], [214.0, 101.5], [400.0, 101.5]], y)
    }

    fn half(&self, y: f64) -> f64 {
        let Body { sw, bw, ww, hw, .. } = *self;
        table(
            &[
                [95.0, 6.4],
                [100.0, sw - 1.0],
                [112.0, sw - 3.0],
                [124.0, bw + 2.0],
                [136.0, bw],
                [152.0, (bw + ww) / 2.0 + 0.6],
                [170.0, ww],
                [192.0, (ww + hw) / 2.0 + 1.2],
                [212.0, hw],
                [232.0, hw * 0.96],
                [320.0, hw * 0.9],
            ],
            y,
        )
    }

    /// The stance: shoulders tilt one way, hips the other, and the tilt eases out down the legs.
    fn tw(&self, side: f64, p: Pt) -> Pt {
        let s = table(&[[100.0, 1.0], [212.0, -1.0], [232.0, -1.0], [300.0, -0.35]], p[1]);
        [p[0], p[1] + -side * 3.6 * s]
    }

    /// A point on the torso's outline `out` off the skin at height `y`.
    pub fn tx(&self, side: f64, y: f64, out: f64) -> [f64; 2] {
        self.tw(side, [self.sx(y) + side * (self.half(y) + out), y])
    }

    fn arm(&self, side: f64) -> Vec<Joint> {
        let sh = self.tw(side, [self.sx(103.0) + side * (self.sw - 3.5), 103.0]);
        let wide = 1.0 + self.build * 0.18;
        let left = side < 0.0;
        let elbow = if left { [sh[0] - 6.5, 160.0] } else { [sh[0] + 11.0, 156.0] };
        let wrist = if left { [sh[0] - 3.0, 213.0] } else { [sh[0] + 6.5, 208.0] };
        let j = |p, w: f64| Joint { p, w: w * wide };
        vec![
            j(sh, 7.3),
            j(lerp_pt(sh, elbow, 0.42), 6.3),
            j(elbow, 4.8),
            j(lerp_pt(elbow, wrist, 0.3), 5.1),
            j(wrist, 3.1),
        ]
    }

    fn leg(&self, side: f64) -> Vec<Joint> {
        let hip = self.tw(side, [self.sx(216.0) + side * self.hw * 0.5, 216.0]);
        let left = side < 0.0;
        let knee = if left { [92.5, 304.0] } else { [117.0, 306.0] };
        let ankle = if left { [89.5, 401.0] } else { [127.0, 398.0] };
        let wide = 1.0 + self.build * 0.16;
        let j = |p, w: f64| Joint { p, w: w * wide };
        vec![
            j(hip, 11.8),
            j(lerp_pt(hip, knee, 0.4), 10.4),
            j(knee, 6.7),
            j(lerp_pt(knee, ankle, 0.3), 7.2),
            j(ankle, 3.9),
        ]
    }

    fn ankle(&self, side: f64) -> Pt {
        self.leg(side)[4].p
    }
}

/// A limb's outline as a closed path through its joints, `grow` wider than the body, cut straight at both ends.
fn limb_path(js: &[Joint], grow: f64, taper_end: f64) -> String {
    let n = js.len();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for (i, j) in js.iter().enumerate() {
        let a = js[i.saturating_sub(1)].p;
        let b = js[(i + 1).min(n - 1)].p;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let m = dx.hypot(dy);
        let m = if m == 0.0 { 1.0 } else { m };
        let (nx, ny) = (-dy / m, dx / m);
        let w = j.w + grow + if i == n - 1 { taper_end } else { 0.0 };
        left.push([j.p[0] + nx * w, j.p[1] + ny * w]);
        right.push([j.p[0] - nx * w, j.p[1] - ny * w]);
    }
    right.reverse();
    format!("M{}{}L{}{}Z", at(left[0]), seg(&left), at(right[0]), seg(&right))
}

/// The first `to` (0..1) of a limb by length, with a joint interpolated at the cut.
fn cut(js: &[Joint], to: f64) -> Vec<Joint> {
    let lens: Vec<f64> = js.windows(2).map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1])).collect();
    let total = lens.iter().fold(0.0, |a, b| a + b);
    let mut want = total * to;
    let mut out = vec![js[0]];
    for (i, &l) in lens.iter().enumerate() {
        if want >= l - 0.001 {
            out.push(js[i + 1]);
            want -= l;
        } else {
            let t = want / l;
            out.push(Joint { p: lerp_pt(js[i].p, js[i + 1].p, t), w: lerp(js[i].w, js[i + 1].w, t) });
            break;
        }
    }
    out
}

struct Shape {
    d: String,
    fill: Option<String>,
    /// An open path to ink instead of the outline.
    ink: Option<String>,
    /// No pooled edge: the boundary should not show.
    seamless: bool,
}

fn shape(d: String, fill: &str) -> Shape {
    Shape { d, fill: Some(fill.to_owned()), ink: None, seamless: false }
}

#[derive(Default)]
struct Layer {
    shapes: Vec<Shape>,
    /// Folds and stitches: hairlines drawn once.
    folds: Vec<String>,
    dots: Vec<Pt>,
}

fn layer(shapes: Vec<Shape>, folds: Vec<String>) -> Layer {
    Layer { shapes, folds, dots: Vec::new() }
}

fn bodice(b: &Body, y1: f64, out: f64, sleeveless: bool, scoop: f64, fill: &str) -> Shape {
    let mut ys: Vec<f64> =
        [101.0, 112.0, 124.0, 136.0, 152.0, 170.0, 192.0, y1].into_iter().filter(|y| *y <= y1).collect();
    if ys.last() != Some(&y1) {
        ys.push(y1);
    }
    let off = |y: f64| out + if y < 110.0 && sleeveless { -1.5 } else { 0.0 };
    let left: Vec<Pt> = ys.iter().map(|&y| b.tx(-1.0, y, off(y))).collect();
    let right: Vec<Pt> = ys.iter().map(|&y| b.tx(1.0, y, off(y))).collect();
    let nl = [NECK_BASE[0] - 7.4, 94.0];
    let nr = [NECK_BASE[0] + 7.4, 94.0];
    let nm = [NECK_BASE[0], 94.0 + scoop];
    let mut down = vec![nl];
    down.extend_from_slice(&left);
    let d = format!(
        "M{}{}L{}{}L{}Q{} {}Z",
        at(nl),
        seg(&down),
        at(right[right.len() - 1]),
        seg(&reversed(&right)),
        at(nr),
        at(nm),
        at(nl)
    );
    shape(d, fill)
}

fn sleeves(b: &Body, to: f64, grow: f64, fill: &str, taper_end: f64) -> Vec<Shape> {
    [-1.0, 1.0].map(|s| shape(limb_path(&cut(&b.arm(s), to), grow, taper_end), fill)).into()
}

/// Two short wrinkles at an elbow.
fn elbow_folds(b: &Body, s: f64) -> [String; 2] {
    let e = b.arm(s)[2].p;
    [
        line(&[[e[0] - 5.0, e[1] - 4.0], [e[0], e[1] - 2.0], [e[0] + 5.0, e[1] - 4.0]]),
        line(&[[e[0] - 4.0, e[1] + 4.0], [e[0], e[1] + 6.0], [e[0] + 4.0, e[1] + 4.0]]),
    ]
}

fn garment(id: &str, fill: &str, b: &Body) -> Layer {
    let cx = NECK_BASE[0];
    match id {
        /* ── base layer ── */
        "tank-top" => {
            let folds = vec![line(&[b.tx(-1.0, 160.0, 0.5), [b.sx(176.0) - 2.0, 176.0], b.tx(1.0, 160.0, 0.5)])];
            layer(vec![bodice(b, 198.0, 0.6, true, 10.0, fill)], folds)
        }
        "t-shirt" | "polo-shirt" => {
            let polo = id == "polo-shirt";
            let mut shapes = sleeves(b, 0.27, 2.6, fill, 0.0);
            shapes.push(bodice(b, 204.0, 1.6, false, if polo { 12.0 } else { 5.0 }, fill));
            let mut folds = vec![line(&[b.tx(-1.0, 190.0, 1.6), b.tx(-1.0, 204.0, 1.6)])];
            if polo {
                folds.push(line(&[[cx - 6.0, 96.0], [cx, 112.0], [cx + 6.0, 96.0]]));
                folds.push(line(&[[cx, 108.0], [cx + 0.5, 150.0]]));
            }
            layer(shapes, folds)
        }
        "long-sleeve-tee" | "shirt" | "blouse" => {
            let blouse = id == "blouse";
            let mut shapes = sleeves(b, 0.99, if blouse { 3.2 } else { 2.2 }, fill, if blouse { 1.8 } else { 0.0 });
            let scoop = if id == "shirt" { 8.0 } else { 6.0 };
            shapes.push(bodice(b, 206.0, if blouse { 3.0 } else { 1.8 }, false, scoop, fill));
            let mut folds: Vec<String> = elbow_folds(b, -1.0).into_iter().chain(elbow_folds(b, 1.0)).collect();
            for sd in [-1.0, 1.0] {
                let w = b.arm(sd)[4].p;
                folds.push(line(&[[w[0] - 5.0, w[1] - 5.0], [w[0], w[1] - 3.5], [w[0] + 5.0, w[1] - 5.0]]));
            }
            if id == "shirt" {
                folds.push(line(&[[cx - 8.0, 94.0], [cx - 1.0, 110.0], [cx - 7.0, 112.0]]));
                folds.push(line(&[[cx + 8.0, 94.0], [cx + 1.0, 110.0], [cx + 7.0, 112.0]]));
                folds.push(line(&[[cx, 110.0], [b.sx(206.0), 206.0]]));
            }
            if blouse {
                folds.push(line(&[
                    [cx - 7.0, 99.0],
                    [cx - 3.5, 103.0],
                    [cx, 99.0],
                    [cx + 3.5, 103.0],
                    [cx + 7.0, 99.0],
                ]));
                folds.push(line(&[b.tx(-1.0, 170.0, 3.0), [b.sx(176.0), 178.0], b.tx(1.0, 170.0, 3.0)]));
            }
            layer(shapes, folds)
        }
        /* ── mid layer ── */
        "jumper" | "sweatshirt" | "hoodie" | "cardigan" => {
            let mut shapes = sleeves(b, 0.99, 3.6, fill, 0.0);
            shapes.push(bodice(b, 216.0, 4.4, false, if id == "cardigan" { 14.0 } else { 5.0 }, fill));
            let mut folds: Vec<String> = elbow_folds(b, -1.0).into_iter().chain(elbow_folds(b, 1.0)).collect();
            folds.push(line(&[b.tx(-1.0, 208.0, 4.4), [b.sx(210.0) + 1.0, 213.0], b.tx(1.0, 208.0, 4.4)]));
            for sd in [-1.0, 1.0] {
                let w = b.arm(sd)[4].p;
                folds.push(line(&[[w[0] - 5.5, w[1] - 7.0], [w[0], w[1] - 5.5], [w[0] + 5.5, w[1] - 7.0]]));
            }
            if id == "hoodie" {
                folds.push(line(&[[cx - 10.0, 99.0], [cx, 108.0], [cx + 10.0, 99.0]]));
                folds.push(line(&[[cx - 3.0, 108.0], [cx - 4.0, 140.0]]));
                folds.push(line(&[[cx + 3.0, 108.0], [cx + 4.0, 140.0]]));
            }
            if id == "cardigan" {
                folds.push(line(&[[cx, 108.0], [b.sx(214.0), 214.0]]));
                folds.push(line(&[[cx + 6.0, 140.0], [cx + 7.0, 142.0]]));
                folds.push(line(&[[cx + 6.0, 170.0], [cx + 7.0, 172.0]]));
            }
            if id == "jumper" {
                folds.push(line(&[[cx - 8.0, 95.0], [cx, 103.0], [cx + 8.0, 95.0]]));
            }
            layer(shapes, folds)
        }
        /* ── outer layer ── */
        "jacket" | "blazer" | "coat" | "parka" | "raincoat" | "gilet" => outer(b, id, fill),
        /* ── legs ── */
        "trousers" | "jeans" | "joggers" | "leggings" | "shorts" | "jumpsuit" => legs(b, id, fill),
        "skirt" | "dress" => skirt(b, id, fill),
        /* ── feet ── */
        "socks" => {
            let shapes = [-1.0, 1.0].map(|s| {
                let js = b.leg(s);
                let (a, c) = (js[4], js[3]);
                let top = Joint { p: lerp_pt(c.p, a.p, 0.45), w: lerp(c.w, a.w, 0.45) + 0.9 };
                shape(limb_path(&[top, Joint { p: a.p, w: a.w + 0.9 }], 0.0, 0.0), fill)
            });
            layer(shapes.into(), Vec::new())
        }
        "trainers" | "boots" | "dress-shoes" | "sandals" => shoes(b, id, fill),
        _ => headwear(b, id, fill),
    }
}

fn outer(b: &Body, id: &str, fill: &str) -> Layer {
    let cx = NECK_BASE[0];
    let (hem, flare): (f64, f64) = match id {
        "jacket" => (222.0, 1.5),
        "blazer" => (232.0, 1.5),
        "gilet" => (218.0, 1.5),
        "parka" => (262.0, 5.0),
        "coat" => (306.0, 11.0),
        _ => (312.0, 9.0),
    };
    let gilet = id == "gilet";
    let base = if gilet { 3.6 } else { 5.2 };
    let o = |y: f64| base + (flare * (y - 190.0).max(0.0)) / (hem - 190.0).max(1.0);
    let mut shapes = if gilet { Vec::new() } else { sleeves(b, 0.99, 4.6, fill, 0.0) };
    let mut ys = vec![101.0, 112.0, 124.0, 136.0, 152.0, 170.0, 190.0, 212.0];
    let mut y = 230.0;
    while y < hem {
        ys.push(y);
        y += 20.0;
    }
    ys.push(hem);
    ys.retain(|y| *y <= hem);
    let off = |y: f64| o(y) + if gilet && y < 112.0 { -3.0 } else { 0.0 };
    let left: Vec<Pt> = ys.iter().map(|&y| b.tx(-1.0, y, off(y))).collect();
    let right: Vec<Pt> = ys.iter().map(|&y| b.tx(1.0, y, off(y))).collect();
    let nl = [cx - 8.2, 93.0];
    let nr = [cx + 8.2, 93.0];
    let hem_l = left[left.len() - 1];
    let hem_r = right[right.len() - 1];
    let mut down = vec![nl];
    down.extend_from_slice(&left);
    let body = format!(
        "M{}{}Q{} {}{}L{}Q{} {}Z",
        at(nl),
        seg(&down),
        at([(hem_l[0] + hem_r[0]) / 2.0, hem_l[1].max(hem_r[1]) + 3.0]),
        at(hem_r),
        seg(&reversed(&right)),
        at(nr),
        at([cx, 100.0]),
        at(nl)
    );
    let mid = |y: f64| [lerp(b.tx(-1.0, y, 0.0)[0], b.tx(1.0, y, 0.0)[0], 0.5) + 0.8, y];
    let front = line(&[[cx + 0.8, 100.0], mid(150.0), mid(210.0), [mid(hem)[0] + 1.0, hem + 1.0]]);
    let mut folds = vec![front];
    if matches!(id, "blazer" | "coat" | "raincoat") {
        folds.push(line(&[[cx - 8.0, 94.0], [cx - 2.0, 112.0], [cx + 0.8, 138.0]]));
        folds.push(line(&[[cx + 8.0, 94.0], [cx + 5.0, 108.0], [cx + 0.8, 138.0]]));
        folds.push(line(&[[cx - 8.0, 94.0], [cx - 15.0, 107.0], [cx - 5.0, 121.0], [cx + 0.8, 138.0]]));
        folds.push(line(&[[cx - 13.0, 140.0], [cx - 6.0, 142.0]]));
    }
    if id == "parka" {
        folds.push(line(&[[cx - 11.0, 94.0], [cx - 15.0, 104.0], [cx, 112.0], [cx + 15.0, 104.0], [cx + 11.0, 94.0]]));
        folds.push(line(&[b.tx(-1.0, 206.0, 5.0), [b.sx(210.0), 211.0], b.tx(1.0, 206.0, 5.0)]));
    }
    let buttons: &[f64] = if id == "jacket" || gilet { &[150.0, 184.0] } else { &[142.0, 170.0, 198.0] };
    for &y in buttons {
        folds.push(line(&[[cx + 4.6, y], [cx + 5.4, y + 1.6]]));
    }
    // The hem break: the cloth buckles where it meets the thigh.
    if hem > 240.0 {
        let lh = b.tx(-1.0, hem - 6.0, o(hem));
        let rh = b.tx(1.0, hem - 6.0, o(hem));
        folds.push(line(&[lh, [lh[0] + 12.0, lh[1] + 5.0], [lh[0] + 22.0, lh[1] + 1.0]]));
        folds.push(line(&[rh, [rh[0] - 12.0, rh[1] + 6.0], [rh[0] - 21.0, rh[1] + 1.0]]));
        folds.push(line(&[[cx - 10.0, 214.0], [cx - 12.0, 262.0], [cx - 15.0, hem - 4.0]]));
        folds.push(line(&[[cx + 12.0, 214.0], [cx + 15.0, 262.0], [cx + 19.0, hem - 4.0]]));
    }
    if !gilet {
        folds.extend(elbow_folds(b, -1.0));
        folds.extend(elbow_folds(b, 1.0));
    }
    shapes.push(shape(body, fill));
    layer(shapes, folds)
}

fn legs(b: &Body, id: &str, fill: &str) -> Layer {
    let to = if id == "shorts" { 0.27 } else { 0.995 };
    let g = match id {
        "leggings" => 0.8,
        "jeans" => 2.4,
        "joggers" => 3.4,
        "shorts" => 3.6,
        _ => 3.0,
    };
    let flare = match id {
        "trousers" => 1.8,
        "joggers" => -1.2,
        _ => 0.0,
    };
    let mut shapes: Vec<Shape> = [-1.0, 1.0].map(|s| shape(limb_path(&cut(&b.leg(s), to), g, flare), fill)).into();
    let mut waist = {
        let ys = [168.0, 180.0, 192.0, 204.0, 216.0, 228.0];
        let o = 0.9 + g * 0.25;
        let l = ys.map(|y| b.tx(-1.0, y, if y < 190.0 { 1.0 } else { o }));
        let r = ys.map(|y| b.tx(1.0, y, if y < 190.0 { 1.0 } else { o }));
        let mut w = shape(format!("M{}{}L{}{}Z", at(l[0]), seg(&l), at(r[r.len() - 1]), seg(&reversed(&r))), fill);
        w.ink = Some(format!("M{}{}M{}{}M{}L{}", at(l[0]), seg(&l), at(r[0]), seg(&r), at(l[0]), at(r[0])));
        w
    };
    waist.seamless = true;
    let mut folds = vec![line(&[b.tx(-1.0, 176.0, 1.0), [b.sx(180.0), 182.0], b.tx(1.0, 176.0, 1.0)])];
    for sd in [-1.0, 1.0] {
        let js = cut(&b.leg(sd), to);
        let Some(end) = js.last().map(|j| j.p) else { continue };
        if id == "trousers" || id == "jeans" {
            let mut crease = vec![lerp_pt(js[0].p, js[1].p, 0.6)];
            crease.extend(js.iter().skip(2).map(|j| j.p));
            folds.push(line(&crease));
            if js.len() > 3 {
                let k = js[2].p;
                folds.push(line(&[[k[0] - 4.0, k[1] - 7.0], [k[0], k[1] - 4.0], [k[0] + 4.0, k[1] - 7.0]]));
                let a = end;
                folds.push(line(&[[a[0] - 6.0, a[1] - 9.0], [a[0], a[1] - 6.5], [a[0] + 6.0, a[1] - 9.0]]));
            }
        }
        if id == "joggers" || id == "leggings" {
            let a = end;
            folds.push(line(&[[a[0] - 5.0, a[1] - 6.0], [a[0], a[1] - 4.0], [a[0] + 5.0, a[1] - 6.0]]));
        }
    }
    folds.push(line(&[[b.sx(180.0), 182.0], [b.sx(232.0), 230.0]]));
    shapes.push(waist);
    if id == "jumpsuit" {
        let s = bodice(b, 172.0, 1.6, true, 8.0, fill);
        shapes.extend(sleeves(b, 0.3, 2.6, fill, 0.0));
        shapes.push(s);
        folds.push(line(&[b.tx(-1.0, 172.0, 2.0), b.tx(1.0, 172.0, 2.0)]));
    }
    layer(shapes, folds)
}

fn skirt(b: &Body, id: &str, fill: &str) -> Layer {
    let cx = NECK_BASE[0];
    let dress = id == "dress";
    let (hem, flare, top_y): (f64, f64, f64) = if dress { (318.0, 24.0, 170.0) } else { (296.0, 17.0, 168.0) };
    let full = |side: f64, y: f64| {
        let t = ((y - 205.0) / (hem - 205.0)).max(0.0);
        b.tx(side, y, 1.8 + flare * t.powf(1.15))
    };
    let ys = [top_y, 190.0, 210.0, lerp(210.0, hem, 0.35), lerp(210.0, hem, 0.7), hem];
    let l = ys.map(|y| full(-1.0, y));
    let r = ys.map(|y| full(1.0, y));
    let (hl, hr) = (l[l.len() - 1], r[r.len() - 1]);
    let d = format!(
        "M{}{}Q{} {}{}Z",
        at(l[0]),
        seg(&l),
        at([(hl[0] + hr[0]) / 2.0, hl[1].max(hr[1]) + 9.0]),
        at(hr),
        seg(&reversed(&r))
    );
    let mut folds = vec![line(&[l[0], r[0]])];
    for t in [0.14, 0.32, 0.5, 0.68, 0.86] {
        let top = lerp_pt(l[0], r[0], t);
        let hem_p = lerp_pt(hl, hr, t);
        let bow = (t - 0.5) * 7.0;
        folds.push(line(&[
            [top[0], top[1] + 2.0],
            [lerp(top[0], hem_p[0], 0.5) + bow, lerp(top[1], hem_p[1], 0.5)],
            [hem_p[0] + (t - 0.5) * 4.0, hem_p[1] + 2.0],
        ]));
    }
    let mut shapes = vec![shape(d, fill)];
    if dress {
        shapes.push(bodice(b, top_y + 2.0, 1.5, true, 10.0, fill));
        folds.push(line(&[[cx - 7.0, 96.0], [cx - 9.0, 140.0], b.tx(-1.0, 170.0, 1.5)]));
        folds.push(line(&[[cx + 7.0, 96.0], [cx + 9.0, 140.0], b.tx(1.0, 170.0, 1.5)]));
    }
    layer(shapes, folds)
}

/// Head, face, neck, hands, wrists, waist and bags.
fn headwear(b: &Body, id: &str, fill: &str) -> Layer {
    let cx = NECK_BASE[0];
    let [hx, hy] = HEAD;
    let h = |dx: f64, dy: f64| at([hx + dx, hy + dy]);
    let c = |dx: f64, y: f64| at([cx + dx, y]);
    let hp = |dx: f64, dy: f64| [hx + dx, hy + dy];
    let cp = |dx: f64, y: f64| [cx + dx, y];
    match id {
        "cap" => layer(
            vec![
                shape(
                    format!(
                        "M{}Q{} {}Q{} {}Z",
                        h(-15.5, -9.0),
                        h(-14.0, -26.0),
                        h(2.0, -25.0),
                        h(15.0, -24.0),
                        h(15.5, -9.0)
                    ),
                    fill,
                ),
                shape(
                    format!(
                        "M{}Q{} {}Q{} {}Z",
                        h(8.0, -10.0),
                        h(22.0, -11.0),
                        h(30.0, -6.0),
                        h(20.0, -5.0),
                        h(8.0, -7.0)
                    ),
                    fill,
                ),
            ],
            vec![line(&[hp(1.0, -25.0), hp(2.0, -10.0)])],
        ),
        "beanie" => layer(
            vec![shape(
                format!(
                    "M{}Q{} {}Q{} {}Q{} {}Z",
                    h(-16.0, -8.0),
                    h(-17.0, -29.0),
                    h(0.0, -28.0),
                    h(17.0, -29.0),
                    h(16.0, -8.0),
                    h(0.0, -12.0),
                    h(-16.0, -8.0)
                ),
                fill,
            )],
            vec![
                line(&[hp(-15.0, -13.0), hp(0.0, -16.0), hp(15.0, -13.0)]),
                line(&[hp(-8.0, -26.0), hp(-6.0, -14.0)]),
                line(&[hp(3.0, -28.0), hp(3.0, -15.0)]),
            ],
        ),
        "bucket-hat" => layer(
            vec![shape(
                format!(
                    "M{}Q{} {}Q{} {}L{}Q{} {}Z",
                    h(-15.0, -10.0),
                    h(-15.0, -28.0),
                    h(0.0, -27.0),
                    h(15.0, -28.0),
                    h(15.0, -10.0),
                    h(25.0, -5.0),
                    h(0.0, -1.0),
                    h(-25.0, -5.0)
                ),
                fill,
            )],
            vec![line(&[hp(-15.0, -10.0), hp(0.0, -7.0), hp(15.0, -10.0)])],
        ),
        "headband" => layer(
            vec![shape(
                format!(
                    "M{}Q{} {}L{}Q{} {}Z",
                    h(-14.5, -11.0),
                    h(0.0, -21.0),
                    h(14.5, -11.0),
                    h(14.0, -6.0),
                    h(0.0, -16.0),
                    h(-14.0, -6.0)
                ),
                fill,
            )],
            Vec::new(),
        ),
        "hood" => layer(
            vec![shape(
                format!(
                    "M{}Q{} {}Q{} {}Q{} {}Q{} {}Z",
                    c(-11.0, 92.0),
                    c(-24.0, 96.0),
                    c(-20.0, 112.0),
                    c(0.0, 118.0),
                    c(20.0, 112.0),
                    c(24.0, 96.0),
                    c(11.0, 92.0),
                    c(0.0, 104.0),
                    c(-11.0, 92.0)
                ),
                fill,
            )],
            vec![line(&[cp(-14.0, 98.0), cp(-8.0, 109.0)]), line(&[cp(14.0, 98.0), cp(8.0, 109.0)])],
        ),
        "glasses" | "sunglasses" => {
            let lens_a = format!("M{}h8.5v6q-4.2 3.4 -8.5 0z", h(-1.0, -1.0));
            let lens_b = format!("M{}h5.5v5.5q-2.6 2.8 -5.5 0z", h(10.5, -1.0));
            let lens = |d: String| {
                let fill = (id == "sunglasses").then(|| "var(--rmhfash-swatch-ink)".to_owned());
                Shape { d, fill, ink: None, seamless: false }
            };
            layer(
                vec![lens(lens_a), lens(lens_b)],
                vec![line(&[hp(-1.0, -1.0), hp(-12.0, -2.0)]), line(&[hp(8.5, -1.0), hp(10.5, -1.0)])],
            )
        }
        "face-mask" => layer(
            vec![shape(
                format!(
                    "M{}Q{} {}L{}Q{} {}Z",
                    h(-8.0, 6.0),
                    h(4.0, 3.0),
                    h(15.0, 6.0),
                    h(13.0, 17.0),
                    h(3.0, 22.0),
                    h(-7.0, 15.0)
                ),
                fill,
            )],
            vec![line(&[hp(-8.0, 8.0), hp(-13.0, 4.0)]), line(&[hp(-4.0, 11.0), hp(8.0, 10.0)])],
        ),
        "scarf" => layer(
            vec![
                shape(
                    format!(
                        "M{}Q{} {}L{}Q{} {}Z",
                        c(-9.0, 86.0),
                        c(0.0, 98.0),
                        c(11.0, 86.0),
                        c(13.0, 95.0),
                        c(1.0, 107.0),
                        c(-11.0, 95.0)
                    ),
                    fill,
                ),
                shape(format!("M{}L{}L{}L{}Z", c(4.0, 98.0), c(14.0, 100.0), c(20.0, 164.0), c(9.0, 166.0)), fill),
            ],
            vec![line(&[cp(9.0, 100.0), cp(13.0, 160.0)]), line(&[cp(-8.0, 92.0), cp(0.0, 101.0), cp(9.0, 92.0)])],
        ),
        "necklace" | "chain" => {
            let pts = [cp(-7.5, 93.0), cp(-6.0, 102.0), cp(0.0, 108.0), cp(6.0, 102.0), cp(7.5, 93.0)];
            let dots = if id == "necklace" {
                vec![cp(-6.0, 102.0), cp(-3.0, 106.2), cp(0.0, 108.0), cp(3.0, 106.2), cp(6.0, 102.0)]
            } else {
                Vec::new()
            };
            Layer { shapes: Vec::new(), folds: vec![line(&pts)], dots }
        }
        "earrings" => {
            let shapes =
                [hp(-14.0, 8.0), hp(15.0, 9.0)].map(|p| shape(format!("M{}q-1.6 4 0 8q1.6 -4 0 -8z", at(p)), fill));
            layer(shapes.into(), Vec::new())
        }
        "gloves" => layer([-1.0, 1.0].map(|s| shape(hand_path(b, s), fill)).into(), Vec::new()),
        "watch" | "bracelet" => {
            let w = b.arm(-1.0)[4].p;
            let d = format!(
                "M{}L{}L{}L{}Z",
                at([w[0] - 4.4, w[1] - 3.0]),
                at([w[0] + 4.4, w[1] - 3.0]),
                at([w[0] + 4.2, w[1] + 0.8]),
                at([w[0] - 4.2, w[1] + 0.8])
            );
            let folds = if id == "watch" {
                vec![line(&[[w[0] - 1.6, w[1] - 2.2], [w[0] + 1.6, w[1] - 2.2]])]
            } else {
                Vec::new()
            };
            layer(vec![shape(d, fill)], folds)
        }
        "ring" => {
            let w = b.arm(1.0)[4].p;
            layer(Vec::new(), vec![format!("M{}q2 -2 4 0", at([w[0] + 0.5, w[1] + 15.0]))])
        }
        "belt" => {
            let (l, r) = (b.tx(-1.0, 171.0, 2.4), b.tx(1.0, 171.0, 2.4));
            let (l2, r2) = (b.tx(-1.0, 177.0, 2.4), b.tx(1.0, 177.0, 2.4));
            layer(
                vec![shape(format!("M{}L{}L{}L{}Z", at(l), at(r), at(r2), at(l2)), fill)],
                vec![format!("M{}h6v8h-6z", at([b.sx(174.0) - 3.0, 170.0]))],
            )
        }
        "tote-bag" => {
            let w = b.arm(1.0)[4].p;
            let x = w[0] + 6.0;
            let d = format!(
                "M{}L{}L{}L{}Z",
                at([x - 17.0, 244.0]),
                at([x + 17.0, 244.0]),
                at([x + 20.0, 290.0]),
                at([x - 20.0, 290.0])
            );
            layer(
                vec![shape(d, fill)],
                vec![
                    line(&[[x - 8.0, 244.0], [x - 5.0, 222.0], [w[0] + 1.0, 212.0]]),
                    line(&[[x + 8.0, 244.0], [x + 5.0, 222.0], [w[0] + 1.0, 212.0]]),
                    line(&[[x - 17.0, 252.0], [x + 17.0, 252.0]]),
                ],
            )
        }
        "crossbody-bag" => {
            let sh = b.tx(-1.0, 100.0, 0.0);
            let hip = b.tx(1.0, 214.0, 1.0);
            let d = format!(
                "M{}L{}L{}L{}Z",
                at([hip[0] - 6.0, 206.0]),
                at([hip[0] + 17.0, 207.0]),
                at([hip[0] + 16.0, 228.0]),
                at([hip[0] - 7.0, 228.0])
            );
            layer(
                vec![shape(d, fill)],
                vec![
                    line(&[[sh[0] + 12.0, 99.0], [b.sx(150.0) + 2.0, 150.0], [hip[0] + 2.0, 205.0]]),
                    line(&[[hip[0] - 6.0, 215.0], [hip[0] + 17.0, 216.0]]),
                ],
            )
        }
        "backpack" => {
            let shapes = [-1.0, 1.0].map(|s| {
                let d = format!(
                    "M{}L{}L{}L{}Z",
                    at([b.sx(101.0) + s * (b.sw - 11.0), 97.0]),
                    at([b.sx(101.0) + s * (b.sw - 6.0), 99.0]),
                    at([b.sx(170.0) + s * (b.half(170.0) + 7.0), 174.0]),
                    at([b.sx(170.0) + s * (b.half(170.0) + 2.6), 175.0])
                );
                shape(d, fill)
            });
            layer(shapes.into(), Vec::new())
        }
        _ => Layer::default(),
    }
}

/// A hand: a tapered almond with the thumb as its own sliver, continuing the forearm's line.
fn hand_path(b: &Body, s: f64) -> String {
    let arm = b.arm(s);
    let (el, w) = (arm[2].p, arm[4].p);
    let (dx, dy) = (w[0] - el[0], w[1] - el[1]);
    let m = dx.hypot(dy);
    let (ux, uy) = (dx / m, dy / m);
    let (nx, ny) = (-uy, ux);
    let p = |along: f64, across: f64| [w[0] + ux * along + nx * across, w[1] + uy * along + ny * across];
    let palm = [p(0.0, -3.2), p(7.0, -4.6), p(15.0, -4.0), p(26.0, -0.4), p(15.0, 3.9), p(7.0, 4.4), p(0.0, 3.2)];
    let thumb = if s < 0.0 { 1.0 } else { -1.0 };
    let t = [p(3.0, thumb * 3.6), p(8.0, thumb * 7.0), p(14.0, thumb * 7.6), p(10.0, thumb * 4.2)];
    format!("{}M{}{}Z", blob(&palm), at(t[0]), seg(&t))
}

/// A foot in profile-ish, pointed, heel lifted.
fn foot_path(b: &Body, s: f64) -> String {
    let a = b.ankle(s);
    let d = if s < 0.0 { -1.0 } else { 1.0 };
    let p = |x: f64, y: f64| at([a[0] + d * x, a[1] + y]);
    format!(
        "M{}L{}C{} {} {}L{}C{} {} {}C{} {} {}Z",
        p(-3.6, -1.0),
        p(3.8, -1.0),
        p(4.4, 5.0),
        p(9.0, 9.0),
        p(19.0, 16.0),
        p(7.5, 16.2),
        p(4.0, 15.0),
        p(-1.0, 13.5),
        p(-3.6, 12.0),
        p(-4.8, 8.0),
        p(-4.3, 3.0),
        p(-3.6, -1.0)
    )
}

fn shoes(b: &Body, kind: &str, fill: &str) -> Layer {
    let mut shapes = Vec::new();
    let mut folds = Vec::new();
    for s in [-1.0, 1.0] {
        let a = b.ankle(s);
        let d = if s < 0.0 { -1.0 } else { 1.0 };
        let pt = |x: f64, y: f64| [a[0] + d * x, a[1] + y];
        let p = |x: f64, y: f64| at(pt(x, y));
        if kind == "boots" {
            let js = b.leg(s);
            let top = lerp_pt(js[2].p, js[4].p, 0.62);
            let w_top = lerp(js[2].w, js[4].w, 0.62) + 2.2;
            let t = |dx: f64| at([top[0] + dx, top[1]]);
            let d = format!(
                "M{}L{}L{}L{}L{}L{}C{} {} {}Z",
                t(d * w_top),
                t(-d * w_top),
                p(-5.3, -1.0),
                p(-4.8, 14.0),
                p(7.5, 17.0),
                p(19.0, 16.2),
                p(10.0, 10.0),
                p(6.2, 6.0),
                p(5.6, -1.0)
            );
            shapes.push(shape(d, fill));
            folds.push(line(&[
                [top[0] - w_top + 2.0, top[1] + 1.5],
                [top[0], top[1] + 3.0],
                [top[0] + w_top - 2.0, top[1] + 1.5],
            ]));
            folds.push(line(&[pt(-4.8, 14.0), pt(8.0, 15.4)]));
        } else if kind == "sandals" {
            folds.push(line(&[pt(-3.6, 12.2), pt(7.0, 16.4), pt(19.0, 16.2)]));
            folds.push(line(&[pt(3.8, -1.0), pt(0.0, 8.0), pt(-3.6, 12.2)]));
            folds.push(line(&[pt(-3.6, 4.0), pt(3.0, 5.5)]));
            folds.push(line(&[pt(5.0, 11.0), pt(10.0, 12.2)]));
            let d = format!("M{}L{}L{}L{}Z", p(-4.0, 12.0), p(19.0, 15.8), p(19.0, 17.4), p(-4.0, 14.0));
            shapes.push(shape(d, fill));
        } else {
            let d = format!(
                "M{}L{}C{} {} {}L{}L{}C{} {} {}Z",
                p(-3.9, -1.0),
                p(4.2, -1.0),
                p(4.8, 5.0),
                p(9.0, 9.0),
                p(19.6, 16.0),
                p(8.0, 16.6),
                p(-4.4, 13.4),
                p(-5.3, 8.0),
                p(-4.7, 3.0),
                p(-3.9, -1.0)
            );
            shapes.push(shape(d, fill));
            if kind == "dress-shoes" {
                let d = format!("M{}L{}L{}L{}Z", p(-4.6, 12.0), p(-1.6, 12.4), p(-2.4, 20.0), p(-4.8, 20.0));
                shapes.push(shape(d, fill));
            }
            if kind == "trainers" {
                let d = format!("M{}L{}L{}L{}Z", p(-5.0, 13.0), p(21.0, 15.6), p(21.0, 19.0), p(-5.0, 17.6));
                shapes.push(shape(d, "var(--rmhfash-swatch-bone)"));
                folds.push(line(&[pt(1.0, 3.0), pt(7.0, 7.0), pt(11.0, 8.6)]));
                folds.push(line(&[pt(-4.2, 3.0), pt(3.6, 4.0)]));
            } else {
                folds.push(line(&[pt(-3.9, -1.0), pt(1.0, 4.0), pt(4.2, -1.0)]));
            }
        }
    }
    layer(shapes, folds)
}

/* ── the figure under the clothes ──────────────────────────────────────────── */

fn hair_path() -> String {
    let [hx, hy] = HEAD;
    blob(
        &[
            [6.0, -22.0],
            [-6.0, -22.5],
            [-14.4, -14.0],
            [-15.2, -1.0],
            [-14.0, 11.0],
            [-11.0, 21.0],
            [-5.0, 20.0],
            [-6.0, 8.0],
            [-4.0, -4.0],
            [4.0, -13.0],
            [12.0, -15.0],
            [14.0, -10.0],
        ]
        .map(|[x, y]: Pt| [hx + x, hy + y]),
    )
}

fn chignon() -> String {
    let [hx, hy] = HEAD;
    blob(
        &[[-15.0, 12.0], [-21.0, 13.0], [-23.0, 20.0], [-18.0, 25.0], [-11.0, 22.0]].map(|[x, y]: Pt| [hx + x, hy + y]),
    )
}

fn draw_shapes(out: &mut String, shapes: &[Shape]) {
    for s in shapes {
        out.push_str("<g>");
        let d = &s.d;
        if let Some(fill) = &s.fill {
            let stroke =
                if s.seamless { "none".to_owned() } else { format!("color-mix(in srgb, {fill} 58%, #1a0f0a)") };
            let _ = write!(
                out,
                "<path d=\"{d}\" fill=\"{PAPER}\"></path><path d=\"{d}\" fill-opacity=\"0.86\" stroke-opacity=\"0.55\" \
                 style=\"fill:{fill};stroke:{stroke};stroke-width:1.5;stroke-linejoin:round\"></path>\
                 <path d=\"{d}\" fill=\"url(#rmhf-plate-wash)\"></path>"
            );
        }
        // One outline, drawn twice with the second copy nudged: the shadow side carries the heavier line.
        let d = s.ink.as_ref().unwrap_or(d);
        let _ = write!(
            out,
            "<g fill=\"none\" stroke=\"{INK}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\
             <path d=\"{d}\" stroke-width=\"0.62\"></path><path d=\"{d}\" stroke-width=\"0.62\" \
             transform=\"translate(0.75 0.55)\" opacity=\"0.9\"></path></g></g>"
        );
    }
}

fn draw_inks(out: &mut String, folds: &[String], dots: &[Pt]) {
    let _ = write!(out, "<g fill=\"none\" stroke=\"{INK}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">");
    for d in folds {
        let _ = write!(out, "<path d=\"{d}\" stroke-width=\"0.5\" opacity=\"0.78\"></path>");
    }
    for p in dots {
        let _ = write!(
            out,
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"1.1\" ry=\"1.5\" fill=\"{INK}\" stroke=\"none\" opacity=\"0.8\">\
             </ellipse>",
            f(p[0]),
            f(p[1])
        );
    }
    out.push_str("</g>");
}

fn draw_body(out: &mut String, b: &Body, tone: &str) {
    let skin = format!("var(--rmhfash-swatch-{tone})");
    let torso = {
        let ys = [96.0, 101.0, 112.0, 124.0, 136.0, 152.0, 170.0, 192.0, 212.0, 232.0];
        let l = ys.map(|y| b.tx(-1.0, y, 0.0));
        let r = ys.map(|y| b.tx(1.0, y, 0.0));
        let nl = [NECK_BASE[0] - 5.8, 92.0];
        let nr = [NECK_BASE[0] + 5.8, 92.0];
        let mut down = vec![nl];
        down.extend_from_slice(&l[1..]);
        format!("M{}{}L{}{}L{}Z", at(nl), seg(&down), at(r[r.len() - 1]), seg(&reversed(&r[1..])), at(nr))
    };
    let neck = blob(&[
        [NECK_TOP[0] - 5.2, NECK_TOP[1] - 3.0],
        [NECK_TOP[0] - 4.9, NECK_TOP[1] + 12.0],
        [NECK_BASE[0] - 6.2, NECK_BASE[1]],
        [NECK_BASE[0] + 6.2, NECK_BASE[1]],
        [NECK_TOP[0] + 4.9, NECK_TOP[1] + 12.0],
        [NECK_TOP[0] + 5.2, NECK_TOP[1] - 3.0],
    ]);
    let [hx, hy] = HEAD;
    let head = blob(
        &[
            [0.0, -21.6],
            [11.6, -15.0],
            [14.0, -1.0],
            [9.5, 13.0],
            [1.5, 21.4],
            [-6.5, 14.5],
            [-12.5, 1.0],
            [-11.5, -14.0],
        ]
        .map(|[x, y]: Pt| [hx + x, hy + y]),
    );
    let leg = |s| limb_path(&b.leg(s), 0.0, 0.0);
    let arm = |s| limb_path(&b.arm(s), 0.0, 0.0);
    let shapes = [
        foot_path(b, -1.0),
        foot_path(b, 1.0),
        leg(-1.0),
        leg(1.0),
        torso,
        neck,
        head,
        arm(-1.0),
        arm(1.0),
        hand_path(b, -1.0),
        hand_path(b, 1.0),
    ]
    .map(|d| shape(d, &skin));
    out.push_str("<g>");
    draw_shapes(out, &shapes);
    // The hair is a wash of its own, in ink.
    let sheen = line(&[[hx - 8.0, hy - 20.0], [hx - 12.0, hy - 10.0], [hx - 13.0, hy + 4.0]]);
    let _ = write!(
        out,
        "<path d=\"{}\" fill=\"{INK}\" fill-opacity=\"0.88\"></path><path d=\"{}\" fill=\"{INK}\" \
         fill-opacity=\"0.88\"></path><path d=\"{sheen}\" fill=\"none\" stroke=\"{PAPER}\" stroke-opacity=\"0.5\" \
         stroke-width=\"0.7\"></path>",
        hair_path(),
        chignon()
    );
    // Collarbones and navel: the few lines a croquis keeps.
    let waist_x = b.sx(170.0);
    draw_inks(
        out,
        &[
            line(&[[NECK_BASE[0] - 12.0, 100.0], [NECK_BASE[0] - 4.0, 102.5]]),
            line(&[[NECK_BASE[0] + 12.0, 99.0], [NECK_BASE[0] + 4.0, 102.5]]),
            line(&[[waist_x - 2.0, 184.0], [waist_x - 1.4, 186.0]]),
        ],
        &[],
    );
    out.push_str("</g>");
}

/// The shared washes and the one displacement filter every plate passes through, mounted once by the frame.
pub const DEFS: &str = concat!(
    r##"<svg class="plate-defs" width="0" height="0" aria-hidden="true" focusable="false" style="position:absolute">"##,
    r##"<defs><linearGradient id="rmhf-plate-wash" gradientUnits="userSpaceOnUse" x1="58" y1="0" x2="144" y2="0">"##,
    r##"<stop offset="0" stop-color="#fff" stop-opacity="0.34"></stop>"##,
    r##"<stop offset="0.36" stop-color="#fff" stop-opacity="0"></stop>"##,
    r##"<stop offset="0.66" stop-color="#1a0f0a" stop-opacity="0"></stop>"##,
    r##"<stop offset="1" stop-color="#1a0f0a" stop-opacity="0.2"></stop></linearGradient>"##,
    r##"<filter id="rmhf-plate-bleed" filterUnits="userSpaceOnUse" x="0" y="0" width="200" height="440" "##,
    r##"color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency="0.045" numOctaves="2" "##,
    r##"seed="7" result="n"></feTurbulence><feDisplacementMap in="SourceGraphic" in2="n" scale="1.6" "##,
    r##"xChannelSelector="R" yChannelSelector="G"></feDisplacementMap></filter></defs></svg>"##,
);

/// Taller figures stand taller on the plate, scaled about their feet.
pub fn scale(o: &Outfit) -> f64 {
    0.86 + ((o.figure.height - 1.45) / 0.6) * 0.14
}

/// The group transform a plate puts its figure in, so a drawing over it lines up.
pub fn transform(k: f64) -> String {
    format!("translate(100 424) scale({k:.3}) translate(-100 -424)")
}

/// The outline paths of a garment worn in this outfit (empty if it is not worn).
pub fn outline(o: &Outfit, id: &str) -> Vec<String> {
    if !o.worn.iter().any(|(g, _)| *g == id) {
        return Vec::new();
    }
    garment(id, "none", &Body::new(o)).shapes.into_iter().map(|s| s.d).collect()
}

/// The plate. `title` names the look for assistive technology; without one it is decorative. `overlay` is pencil marks
/// over the figure, in the plate's own coordinates.
pub fn plate(o: &Outfit, title: Option<&str>, overlay: Option<&str>) -> String {
    let b = Body::new(o);
    let k = scale(o);
    let mut out = String::with_capacity(32_000);
    out.push_str("<svg class=\"plate\" viewBox=\"16 0 168 440\"");
    match title {
        Some(title) => {
            let _ = write!(out, " role=\"img\" aria-label=\"{}\"", e(title));
        }
        None => out.push_str(" aria-hidden=\"true\""),
    }
    let ground = format!(
        "M{}Q{} {}Q{} {}Z",
        at([62.0, 417.5]),
        at([100.0, 415.4]),
        at([146.0, 418.0]),
        at([100.0, 418.8]),
        at([62.0, 417.5])
    );
    let _ = write!(
        out,
        " focusable=\"false\"><rect x=\"16\" width=\"168\" height=\"440\" fill=\"{PAPER}\"></rect>\
         <rect x=\"21.5\" y=\"6.5\" width=\"157\" height=\"427\" fill=\"none\" stroke=\"{INK}\" \
         stroke-opacity=\"0.38\" stroke-width=\"0.6\"></rect><g transform=\"{}\" filter=\"url(#rmhf-plate-bleed)\">\
         <path d=\"{ground}\" fill=\"{INK}\" fill-opacity=\"0.55\"></path>",
        transform(k)
    );
    draw_body(&mut out, &b, o.tone);
    for (id, swatch, _) in o.layered() {
        let layer = garment(id, &format!("var(--rmhfash-swatch-{swatch})"), &b);
        let _ = write!(out, "<g data-garment=\"{id}\">");
        draw_shapes(&mut out, &layer.shapes);
        draw_inks(&mut out, &layer.folds, &layer.dots);
        out.push_str("</g>");
    }
    out.push_str("</g>");
    if let Some(overlay) = overlay {
        let _ = write!(out, "<g transform=\"{}\">{overlay}</g>", transform(k));
    }
    out.push_str("</svg>");
    out
}
