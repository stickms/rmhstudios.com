//! The tree in the globe, in numbers, so that the names stand at the ends of their limbs in the document itself
//! (docs/design/navigation.md). `lib/planet/globe/tree.ts` has the same sums, with the reasons, for what moves them in the
//! browser; `tree.json` holds the two equal.

/// The most places a tree has a limb for.
pub const MOST: usize = 16;
const TRUNK: f64 = 0.3;

pub type Point = (f64, f64);
/// Its end, how far along the trunk it leaves, and how much it leans as it does.
#[derive(Clone, Copy)]
pub struct Limb {
    pub end: Point,
    fork: f64,
    lean: f64,
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// The names.

/// How wide the heading face's letters are, from the space on: a letter's code less 45, in fiftieths of an em.
const LETTERS: &[u8; 95] =
    b"66<HIUJ499BG5=5?K<HIIHIEJI66EGEDWLMONJHPO8ELGVORJRLKINKZIKJ:?:CH7FHFHG:HF66D6TFHHH=D;FDQDEB;6;A";

pub fn wide(word: &str) -> f64 {
    const NARROW: f64 = 0.38;
    let letter = |letter: char| match u32::from(letter) {
        // Marks that stand on the letter before them, then Arabic's narrow letters, its wide ones, and the rest.
        0x064b..=0x0670 | 0x0900..=0x0903 | 0x093a..=0x094f => 0.13,
        0x0621..=0x0625 | 0x0627 | 0x0629 | 0x062f..=0x0632 | 0x0648 | 0x0649 => NARROW,
        0x0633..=0x0636 => 0.85,
        0x0590..0x0e00 => 0.56,
        0x2e80.. => 1.0,
        code @ 32..127 => f64::from(LETTERS[code as usize - 32] - 45) / 50.0,
        _ => 0.58,
    };
    // An Arabic word ends in a long stroke.
    let last = word.chars().last().filter(|c| ('\u{626}'..='\u{64a}').contains(c) && letter(*c) != NARROW);
    word.chars().map(letter).sum::<f64>() + if last.is_some() { 0.35 } else { 0.0 }
}

const HALF: f64 = 0.82;
const START: f64 = 0.045;
const CORE: Point = (0.745, 0.03);
const HEART: Point = (0.0, 0.02);

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Column,
    Crown,
    Seed,
}

impl Shape {
    pub fn core(self) -> Point {
        match self {
            Self::Column => CORE,
            Self::Crown => HEART,
            Self::Seed => (0.0, 0.0),
        }
    }

    /// The type a name is set in before it is scaled.
    fn size(self) -> f64 {
        if self == Self::Column { 0.108 } else { 0.176 }
    }
}

/// A row of the desktop's list: how much room it takes, and how wide its word is. None: not a place.
#[derive(Clone, Copy)]
pub struct Row {
    room: f64,
    wide: Option<f64>,
}

impl Row {
    pub fn place(word: &str) -> Self {
        Self { room: 1.0, wide: Some(wide(word)) }
    }

    pub fn is_place(&self) -> bool {
        self.wide.is_some()
    }

    pub fn head(name: &str) -> Self {
        Self { room: if name.is_empty() { 0.42 } else { 0.8 }, wide: None }
    }
}

/// The row's middle and height, where the word is, its size, and where its light is.
#[derive(Clone, Copy, Default)]
pub struct Stand {
    pub y: f64,
    pub high: f64,
    pub at: Point,
    pub size: f64,
    pub knot: Point,
}

impl Stand {
    /// What the stylesheet is given of it.
    pub fn style(self, shape: Shape, i: usize) -> String {
        let x = if shape == Shape::Crown {
            format!("--x:{:.4};", self.at.0 + if i.is_multiple_of(2) { 1.0 } else { 0.0 })
        } else {
            String::new()
        };
        format!("--y:{:.4};--h:{:.4};{x}--s:{:.4}", self.y, self.high, self.size / shape.size())
    }
}

/// The desktop's names, one under the other. `here` is counted among the rows.
pub fn column(rows: &[Row], here: Option<usize>) -> Vec<Stand> {
    let rooms: Vec<f64> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| match here {
            Some(here) if row.wide.is_some() && i == here => row.room + 0.93,
            Some(here) if row.wide.is_some() => row.room + 0.18 * (-(i as f64 - here as f64).powi(2) / 1.2).exp(),
            _ => row.room,
        })
        .collect();
    let whole: f64 = rooms.iter().sum();
    let mut top = -HALF;
    rows.iter()
        .zip(&rooms)
        .enumerate()
        .map(|(i, (row, room))| {
            let from = top;
            top += room / whole * 2.0 * HALF;
            let (y, high) = (f64::midpoint(from, top), top - from);
            let at = (START, y);
            let Some(word) = row.wide else {
                return Stand { y, high, at, size: high.min(0.034), knot: at };
            };
            let big = if here == Some(i) { 0.1 } else { 0.082 };
            let size = (high * 0.86).min(big * (0.8 + 0.2 * (1.0 - y * y).sqrt())).min(0.49 / word);
            Stand {
                y,
                high,
                at,
                size,
                knot: (
                    (START + word * size * if here == Some(i) { 1.06 } else { 1.0 } + 0.062).min(CORE.0 - 0.11),
                    y + 0.004,
                ),
            }
        })
        .collect()
}

/// The phone's names, in two columns either side of the trunk, each under its light.
pub fn crown(words: &[f64], here: Option<usize>) -> Vec<Stand> {
    let step = 1.58 / (words.len() as f64 - 0.1);
    words
        .iter()
        .enumerate()
        .map(|(i, word)| {
            let side = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
            let y = -0.79 + step * (i as f64 + 0.45);
            let glass = (1.0 - (y.abs() + 0.07).min(0.98).powi(2)).sqrt();
            let x = 0.27 + 0.235 * glass;
            // The name is lower than its light, and has to be inside the glass at its feet.
            let feet = (y.abs() + 0.07).max(y + 0.125).min(0.98);
            let (near, far) = (0.05, 0.95 * (1.0 - feet.powi(2)).sqrt());
            let size = if here == Some(i) { 0.15_f64 } else { 0.132 }.min((far - near) / word);
            let half = word * size / 2.0;
            let under = x.min((near + half).max(far - half)).max(near + half);
            Stand { y: y + 0.02, high: step * 1.92, at: (side * under, y + 0.055), size, knot: (side * x, y - 0.03) }
        })
        .collect()
}

/// The ends of the limbs in the small ball: the whole tree, fanned out even.
pub fn seed(many: usize) -> Vec<Point> {
    let up = many.div_ceil(2);
    (0..many)
        .map(|i| {
            let side = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
            let (angle, far) = if i < up {
                let nth = i.div_ceil(2);
                (nth as f64 * 1.18 / (up - 1).div_ceil(2).max(1) as f64, 0.8 - 0.09 * (nth % 2) as f64)
            } else {
                let nth = (many - i - 1) / 2;
                let far = if i % 3 == 0 { 0.7 } else { 0.8 };
                ((nth as f64 + 0.5) * 1.06 / (many - up).div_ceil(2).max(1) as f64, far)
            };
            (side * angle.sin() * far, if i < up { -1.0 } else { 1.0 } * angle.cos() * far)
        })
        .collect()
}

// The limbs.

fn limb_to(core: Point, end: Point, i: usize, low: f64, share: f64, lean: f64) -> Limb {
    let dy = end.1 - core.1;
    let way = if dy < 0.0 { -1.0 } else { 1.0 };
    let fork = way * dy.abs().min(low).max(dy.abs() * (share + 0.05 * (i as f64 * 2.4).sin()));
    let lean = ((end.0 - core.0) * lean).clamp(-0.12, 0.12) * if dy < 0.0 { 1.0 } else { 1.9 } * way;
    Limb { end, fork, lean }
}

pub fn tone_of(i: usize, many: usize) -> usize {
    (i * 4 / many).min(3)
}

/// Every limb of a tree: the places', then the wild ones, which strike the glass.
pub fn limbs(shape: Shape, knots: &[Point]) -> Vec<Limb> {
    let core = shape.core();
    let (low, share, lean, wild_share, wild_lean, wild): (f64, f64, f64, f64, f64, [f64; 7]) = match shape {
        Shape::Column => (0.12, 0.6, 0.1, 0.5, 0.2, [-1.04, -0.72, -0.34, 0.02, 0.41, 0.74, 1.05]),
        Shape::Crown => (0.11, 0.7, 0.12, 0.5, 0.1, [-1.77, -1.53, -1.21, 1.87, 1.62, 1.37, 1.06]),
        Shape::Seed => (0.1, 0.42, 0.12, 0.4, 0.1, [-3.01, -0.13, 2.74, 0.4, -1.57, 2.27, 0.88]),
    };
    let places = knots.iter().enumerate().map(|(i, knot)| limb_to(core, *knot, i, low, share, lean));
    let strikes = wild
        .iter()
        .enumerate()
        .map(|(i, a)| limb_to(core, (a.cos() * 0.975, a.sin() * 0.975), i, 0.12, wild_share, wild_lean));
    places.chain(strikes).collect()
}

// A strand, as it is at the first moment.

fn hash(n: f64) -> f64 {
    let x = (n * 127.1).sin() * 43758.5453;
    x - x.floor()
}

/// Light does not leave the glass.
fn hold(x: f64, y: f64) -> Point {
    let k = (0.982 / (x.hypot(y) + 1e-4)).min(1.0);
    (x * k, y * k)
}

/// One point of a limb without its weave, the way it goes there, and how much of its length lies behind.
fn along((ox, oy): Point, limb: Limb, t: f64) -> (Point, Point, f64) {
    let ((kx, ky), fork, lean) = (limb.end, limb.fork, limb.lean);
    let (fx, fy) = (ox + lean, oy + fork);
    if t < TRUNK {
        let u = t / TRUNK;
        return ((mix(ox, fx, u), mix(oy, fy, u)), (lean + (kx - ox) * 0.02, fork), fork.abs() * u);
    }
    let u = (t - TRUNK) / (1.0 - TRUNK);
    let v = 1.0 - u;
    let (ax, ay, bx, by) = (fx + (kx - fx) * 0.1, fy + (ky - fy) * 0.72, mix(kx, fx, 0.55), ky);
    let curve = |a, b, c, d| v * v * v * a + 3.0 * v * v * u * b + 3.0 * v * u * u * c + u * u * u * d;
    let slope = |a: f64, b: f64, c: f64, d: f64| v * v * (b - a) + 2.0 * v * u * (c - b) + u * u * (d - c);
    (
        (curve(fx, ax, bx, kx), curve(fy, ay, by, ky)),
        (slope(fx, ax, bx, kx), slope(fy, ay, by, ky)),
        fork.abs() + ((kx - fx).abs() + (ky - fy).abs()) * u,
    )
}

/// The strands of one limb that a still picture has: phase, freq, amp.
pub const STRANDS: [(f64, f64, f64); 2] = [(0.0, 9.5, 0.02), (2.1, 9.5, 0.024)];

pub fn strand(core: Point, limb: Limb, i: usize, (phase, freq, amp): (f64, f64, f64), t: f64, weave: f64) -> Point {
    let i = i as f64;
    let (p, way, far) = along(core, limb, t);
    let n = way.0.hypot(way.1) + 1e-5;
    let a = amp * weave * smooth(0.0, 0.1, t) * smooth(1.0, 0.86, t) * mix(1.25, 0.62, smooth(0.1, 0.7, t));
    let off = a * ((far * freq + phase).sin() + 0.42 * (far * freq * 2.3 + phase * 3.1).sin());
    let sway = 0.024 * weave * smooth(TRUNK, 0.6, t) * smooth(1.0, 0.7, t);
    hold(
        p.0 - way.1 / n * off + sway * (far * 7.0 + i * 2.4).sin(),
        p.1 + way.0 / n * off + sway * (far * 6.0 + i * 1.7).cos(),
    )
}

/// The `n`th of the four twigs of a limb, from its fork (0) to its tip (1).
pub fn twig(core: Point, limb: Limb, i: usize, n: usize, s: f64) -> Point {
    let (at, nth) = (i as f64, n as f64);
    let from = 0.36 + 0.12 * nth + 0.06 * hash(at * 3.3 + nth);
    let turn = if n % 2 == 1 { 1.0 } else { -1.0 } * (0.5 + 0.5 * hash(at + nth * 7.7));
    let long = 0.07 + 0.1 * hash(at * 1.7 + nth * 3.1);
    let curl = (hash(at * 5.1 + nth) - 0.5) * 1.6;
    let (p, way, _) = along(core, limb, from);
    let len = way.0.hypot(way.1) + 1e-5;
    let a = turn + curl * s + 0.12 * (at + from * 20.0).sin();
    let (x, y) = (way.0 / len, way.1 / len);
    hold(p.0 + (x * a.cos() - y * a.sin()) * long * s, p.1 + (x * a.sin() + y * a.cos()) * long * s)
}

#[cfg(test)]
mod tests {
    use super::super::still::still;
    use super::*;

    #[derive(serde::Deserialize)]
    struct Kept {
        /// `column` or `crown`.
        shape: String,
        here: Option<usize>,
        /// A place's word, or the name of a group behind a `#`.
        rows: Vec<String>,
        styles: Vec<String>,
        /// The two pictures, where they are kept.
        #[serde(default)]
        still: Option<String>,
        #[serde(default)]
        seed: Option<String>,
    }

    #[test]
    fn stands_the_names_and_draws_the_tree_as_the_browser_does() {
        for kept in serde_json::from_str::<Vec<Kept>>(include_str!("tree.json")).unwrap() {
            let rows: Vec<Row> =
                kept.rows.iter().map(|row| row.strip_prefix('#').map_or_else(|| Row::place(row), Row::head)).collect();
            let shape = if kept.shape == "column" { Shape::Column } else { Shape::Crown };
            let stands = if shape == Shape::Column {
                column(&rows, kept.here)
            } else {
                crown(&rows.iter().filter_map(|row| row.wide).collect::<Vec<_>>(), kept.here)
            };
            let styles: Vec<String> = stands.iter().enumerate().map(|(i, stand)| stand.style(shape, i)).collect();
            assert_eq!(styles, kept.styles);
            let places: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].wide.is_some()).collect();
            let knots: Vec<Point> = places.iter().map(|i| stands[*i].knot).collect();
            let here = kept.here.and_then(|here| places.iter().position(|i| *i == here));
            for (shape, knots, drawn) in
                [(shape, knots.clone(), kept.still), (Shape::Seed, seed(knots.len()), kept.seed)]
            {
                if let Some(drawn) = drawn {
                    assert_eq!(still(shape, &knots, here), drawn);
                }
            }
        }
    }
}
