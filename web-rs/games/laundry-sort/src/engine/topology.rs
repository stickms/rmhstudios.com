//! The cuts. A garment is a grid of points with a mask that cuts its outline out, as a piece is cut from a bolt of
//! cloth: which points hold which is read off the grid. It is as fine on every device, which is what makes a race fair.

use std::sync::LazyLock;

use super::data::{Cut, Kind, RULES};
use super::script::{cos, hypot, sin};
use super::shell::Shell;

/// Pairs of points and how far apart they are at rest.
#[derive(Default)]
pub struct Links {
    pub pairs: Vec<[u16; 2]>,
    pub rest: Vec<f32>,
}

pub struct Topology {
    pub cols: usize,
    pub rows: usize,
    pub drag: f64,
    pub count: usize,
    /// A place of the grid to its point; None where the cloth is cut away.
    pub slots: Vec<Option<u16>>,
    /// Each point's column and row.
    pub cells: Vec<[i32; 2]>,
    /// Flat, around the middle: x and y of each point.
    pub rest: Vec<[f32; 2]>,
    pub structural: Links,
    pub shear: Links,
    pub bending: Links,
    /// The triangles of the sheet the solver moves.
    pub index: Vec<[u16; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// The cosine and sine of each point's place in the flutter: neighbours are close in it, so that it runs through
    /// the cloth as a wave.
    pub ripple: Vec<[f32; 2]>,
    /// The sewn garment around the sheet: what is drawn, and how thick it is where it touches things.
    pub shell: Shell,
}

static ALL: LazyLock<Vec<Topology>> = LazyLock::new(|| RULES.kinds.iter().map(Topology::new).collect());

pub fn of(kind: Kind) -> &'static Topology {
    let at = RULES.kinds.iter().position(|cut| cut.id == kind).unwrap_or_default();
    &ALL[at]
}

/// The thickest cloth there is, for the search for neighbours.
pub fn thickest() -> f64 {
    ALL.iter().map(|topology| f64::from(topology.shell.max_self_radius)).fold(0.0, f64::max)
}

impl Topology {
    fn new(cut: &Cut) -> Self {
        let (cols, rows, spacing) = (cut.cols, cut.rows, cut.spacing);
        let mut slots = Vec::with_capacity(cols * rows);
        let mut cells: Vec<[i32; 2]> = Vec::new();
        for (r, line) in cut.cut.iter().enumerate() {
            for (c, mark) in line.bytes().enumerate() {
                slots.push((mark == b'X').then_some(cells.len() as u16));
                if mark == b'X' {
                    cells.push([c as i32, r as i32]);
                }
            }
        }
        let count = cells.len();
        let half_w = (cols - 1) as f64 * spacing / 2.0;
        let half_h = (rows - 1) as f64 * spacing / 2.0;
        let rest: Vec<[f32; 2]> = cells
            .iter()
            .map(|&[c, r]| [(f64::from(c) * spacing - half_w) as f32, (half_h - f64::from(r) * spacing) as f32])
            .collect();
        let uvs: Vec<[f32; 2]> = cells
            .iter()
            .map(|&[c, r]| {
                [
                    (f64::from(c) / (cols - 1) as f64) as f32,
                    (1.0 - f64::from(r) / (rows - 1) as f64) as f32,
                ]
            })
            .collect();
        let ripple = cells
            .iter()
            .map(|&[c, r]| {
                let phase = f64::from(c) * 0.85 + f64::from(r) * 0.55;
                [cos(phase) as f32, sin(phase) as f32]
            })
            .collect();

        let at = |c: usize, r: usize| if c < cols && r < rows { slots[r * cols + c] } else { None };
        let [mut structural, mut shear, mut bending] = [Links::default(), Links::default(), Links::default()];
        let link = |links: &mut Links, a: Option<u16>, b: Option<u16>| {
            let (Some(a), Some(b)) = (a, b) else { return };
            let [ax, ay] = rest[usize::from(a)].map(f64::from);
            let [bx, by] = rest[usize::from(b)].map(f64::from);
            links.pairs.push([a, b]);
            links.rest.push(hypot([ax - bx, ay - by]) as f32);
        };
        let mut index = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                // A diagonal begins at a point that is there, too.
                if at(c, r).is_none() {
                    continue;
                }
                link(&mut structural, at(c, r), at(c + 1, r));
                link(&mut structural, at(c, r), at(c, r + 1));
                link(&mut shear, at(c, r), at(c + 1, r + 1));
                // One past a row's end is the next row's first, as the TypeScript has it: its last points are tied to
                // its first ones, across the whole cloth.
                link(&mut shear, slots.get(r * cols + c + 1).copied().flatten(), at(c, r + 1));
                link(&mut bending, at(c, r), at(c + 2, r));
                link(&mut bending, at(c, r), at(c, r + 2));
                if let (Some(tl), Some(tr), Some(bl), Some(br)) =
                    (at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1))
                {
                    index.push([tl, bl, tr]);
                    index.push([tr, bl, br]);
                }
            }
        }
        let shell = Shell::new(cols, &slots, &cells, &index, &uvs, cut.thickness);
        Self {
            cols,
            rows,
            drag: cut.drag,
            count,
            slots,
            cells,
            rest,
            structural,
            shear,
            bending,
            index,
            uvs,
            ripple,
            shell,
        }
    }
}
