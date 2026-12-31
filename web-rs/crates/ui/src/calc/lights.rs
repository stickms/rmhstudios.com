//! Lights Out boards (`lib/lights-out/{shapes,solve,boards}.ts`), for the server that draws a board and the browser that
//! plays it. A board's lights are one bit a place in the box it sits in, row by row.

use crate::calc::html::esc;
use crate::i18n::use_t;

pub const MIN_MOVES: usize = 3;
pub const MAX_PRESSES: usize = 500;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Rect,
    Triangle,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    pub kind: Kind,
    pub rows: usize,
    pub cols: usize,
    /// The places there is a light, for a custom shape.
    mask: u64,
    pub label: &'static str,
}

/// The daily's masked shapes, by the label they are stored under: `#` is a light.
const MASKED: [(&str, &[&str]); 8] = [
    ("\u{25c7} Diamond", &["..#..", ".###.", "#####", ".###.", "..#.."]),
    ("\u{271a} Plus", &["..#..", "..#..", "#####", "..#..", "..#.."]),
    ("H-Shape", &["#.#", "#.#", "###", "#.#", "#.#"]),
    ("\u{25fb} Ring", &["####", "#..#", "#..#", "####"]),
    ("\u{2191} Arrow", &["..#..", ".###.", "#####", "..#..", "..#.."]),
    ("U-Shape", &["#.#", "#.#", "#.#", "###"]),
    ("\u{29bf} Butterfly", &["#...#", "##.##", "..#..", "##.##", "#...#"]),
    ("T-Shape", &["#####", "..#..", "..#..", "..#.."]),
];

/// The daily's triangles.
const TRIANGLES: [usize; 2] = [4, 5];

impl Shape {
    pub fn rect(rows: usize, cols: usize) -> Option<Self> {
        ((3..=7).contains(&rows) && (3..=7).contains(&cols)).then_some(Self {
            kind: Kind::Rect,
            rows,
            cols,
            mask: 0,
            label: "",
        })
    }

    pub fn triangle(size: usize) -> Option<Self> {
        TRIANGLES.contains(&size).then_some(Self { kind: Kind::Triangle, rows: size, cols: size, mask: 0, label: "" })
    }

    pub fn custom(label: &str) -> Option<Self> {
        let (label, rows) = MASKED.iter().find(|(l, _)| *l == label)?;
        let cols = rows[0].len();
        let mut mask = 0;
        for (r, row) in rows.iter().enumerate() {
            for (c, ch) in row.bytes().enumerate() {
                if ch == b'#' {
                    mask |= 1 << (r * cols + c);
                }
            }
        }
        Some(Self { kind: Kind::Custom, rows: rows.len(), cols, mask, label })
    }

    /// The shape a picker's value names: `rect:5:5`, `triangle:4`, `custom:T-Shape`.
    pub fn from_value(value: &str) -> Option<Self> {
        let (kind, rest) = value.split_once(':')?;
        match kind {
            "rect" => {
                let (rows, cols) = rest.split_once(':')?;
                Self::rect(rows.parse().ok()?, cols.parse().ok()?)
            }
            "triangle" => Self::triangle(rest.parse().ok()?),
            "custom" => Self::custom(rest),
            _ => None,
        }
    }

    pub fn value(self) -> String {
        match self.kind {
            Kind::Rect => format!("rect:{}:{}", self.rows, self.cols),
            Kind::Triangle => format!("triangle:{}", self.rows),
            Kind::Custom => format!("custom:{}", self.label),
        }
    }

    pub fn name(self) -> String {
        match self.kind {
            Kind::Rect => format!("{}\u{d7}{}", self.rows, self.cols),
            Kind::Triangle => format!("\u{25b3}{}", self.rows),
            Kind::Custom => self.label.to_owned(),
        }
    }

    /// Every shape the maker offers besides the rectangles.
    pub fn daily_choices() -> Vec<Self> {
        let triangles = TRIANGLES.iter().filter_map(|&size| Self::triangle(size));
        triangles.chain(MASKED.iter().filter_map(|(label, _)| Self::custom(label))).collect()
    }

    pub fn active(self, r: usize, c: usize) -> bool {
        r < self.rows
            && c < self.cols
            && match self.kind {
                Kind::Rect => true,
                Kind::Triangle => c <= r,
                Kind::Custom => self.mask & (1 << (r * self.cols + c)) != 0,
            }
    }

    pub fn bit(self, r: usize, c: usize) -> u64 {
        1 << (r * self.cols + c)
    }

    /// Every light's place, row by row.
    pub fn cells(self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for r in 0..self.rows {
            for c in 0..self.cols {
                if self.active(r, c) {
                    out.push((r, c));
                }
            }
        }
        out
    }

    /// The lights one press turns over.
    pub fn footprint(self, r: usize, c: usize) -> u64 {
        let near: &[(isize, isize)] = if self.kind == Kind::Triangle {
            &[(0, 0), (-1, -1), (-1, 0), (0, -1), (0, 1), (1, 0), (1, 1)]
        } else {
            &[(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)]
        };
        near.iter().fold(0, |mask, &(dr, dc)| {
            let (Some(nr), Some(nc)) = (r.checked_add_signed(dr), c.checked_add_signed(dc)) else { return mask };
            if self.active(nr, nc) { mask | self.bit(nr, nc) } else { mask }
        })
    }

    /// The fewest presses that turn every light off. None when no presses do.
    pub fn solve(self, lit: u64) -> Option<usize> {
        let cells = self.cells();
        let n = cells.len();
        // Row i is the equation for light i; bit n is its right-hand side. n is 49 at the most.
        let mut rows = vec![0u64; n];
        for (j, &(r, c)) in cells.iter().enumerate() {
            let turned = self.footprint(r, c);
            for (i, &(a, b)) in cells.iter().enumerate() {
                if turned & self.bit(a, b) != 0 {
                    rows[i] ^= 1 << j;
                }
            }
        }
        for (i, &(r, c)) in cells.iter().enumerate() {
            if lit & self.bit(r, c) != 0 {
                rows[i] ^= 1 << n;
            }
        }
        let mut pivots = vec![None; n];
        let mut rank = 0;
        for (col, place) in pivots.iter_mut().enumerate() {
            let bit = 1u64 << col;
            let Some(found) = (rank..n).find(|&i| rows[i] & bit != 0) else { continue };
            rows.swap(found, rank);
            let pivot = rows[rank];
            for (i, row) in rows.iter_mut().enumerate() {
                if i != rank && *row & bit != 0 {
                    *row ^= pivot;
                }
            }
            *place = Some(rank);
            rank += 1;
        }
        let rhs = 1u64 << n;
        if rows[rank..].iter().any(|row| row & rhs != 0) {
            return None;
        }
        let mut current = 0u64;
        for (col, row) in pivots.iter().enumerate() {
            if row.is_some_and(|row| rows[row] & rhs != 0) {
                current |= 1 << col;
            }
        }
        let basis: Vec<u64> = (0..n)
            .filter(|&free| pivots[free].is_none())
            .map(|free| {
                let bit = 1u64 << free;
                let mut v = bit;
                for (col, row) in pivots.iter().enumerate() {
                    if row.is_some_and(|row| rows[row] & bit != 0) {
                        v |= 1 << col;
                    }
                }
                v
            })
            .collect();
        if basis.len() > 16 {
            return None;
        }
        let mut best = current.count_ones();
        // Gray code: each step adds one vector of the null space, so all of it is visited once.
        for step in 1u32..1 << basis.len() {
            current ^= basis[step.trailing_zeros() as usize];
            best = best.min(current.count_ones());
        }
        Some(best as usize)
    }

    /// The stored string of `0` and `1` over the lights.
    pub fn encode(self, lit: u64) -> String {
        self.cells().iter().map(|&(r, c)| if lit & self.bit(r, c) != 0 { '1' } else { '0' }).collect()
    }

    pub fn decode(self, cells: &str) -> Option<u64> {
        let places = self.cells();
        if cells.len() != places.len() || !cells.bytes().all(|b| b == b'0' || b == b'1') {
            return None;
        }
        Some(places.iter().zip(cells.bytes()).filter(|(_, b)| *b == b'1').fold(0, |m, (&(r, c), _)| m | self.bit(r, c)))
    }

    /// A board made by pressing, so it can be solved, and in no fewer than [`MIN_MOVES`]. `random` returns [0, 1).
    pub fn scramble(self, mut random: impl FnMut() -> f64) -> u64 {
        let cells = self.cells();
        let n = cells.len();
        let high = n.div_ceil(2).min(n).max(MIN_MOVES);
        let publishable = |lit: u64| lit != 0 && self.solve(lit).is_some_and(|moves| moves >= MIN_MOVES);
        for _ in 0..60 {
            let count = MIN_MOVES + (random() * (high - MIN_MOVES + 1) as f64) as usize;
            let mut pool = cells.clone();
            let mut lit = 0;
            for _ in 0..count.min(n) {
                let (r, c) = pool.swap_remove(((random() * pool.len() as f64) as usize).min(pool.len() - 1));
                lit ^= self.footprint(r, c);
            }
            if publishable(lit) {
                return lit;
            }
        }
        for i in 0..n.saturating_sub(2) {
            let lit = [cells[i], cells[i + 1], cells[(i + n / 2) % n]]
                .iter()
                .fold(0, |lit, &(r, c)| lit ^ self.footprint(r, c));
            if publishable(lit) {
                return lit;
            }
        }
        0
    }

    /// The board as buttons, one a light. A lit one is a full disc, a dark one a ring: never colour alone.
    pub fn board(self, lit: u64, disabled: bool) -> String {
        let t = use_t("c-lights-out");
        let mut out = [
            r#"<div class="lo-grid" data-kind=""#,
            match self.kind {
                Kind::Rect => "rect",
                Kind::Triangle => "triangle",
                Kind::Custom => "custom",
            },
            r#"" data-shape=""#,
            &esc(&self.value()),
            r#"" data-lit=""#,
            &self.encode(lit),
            r#"" style="--cols:"#,
            &self.cols.to_string(),
            ";--rows:",
            &self.rows.to_string(),
            "\">",
        ]
        .concat();
        for r in 0..self.rows {
            if self.kind == Kind::Triangle {
                out += r#"<div class="lo-row">"#;
            }
            for c in 0..self.cols {
                if !self.active(r, c) {
                    if self.kind == Kind::Custom {
                        out += "<span></span>";
                    }
                    continue;
                }
                let label =
                    t.with("cell-label", "Light row {{row}}, column {{col}}", &[("row", &(r + 1)), ("col", &(c + 1))]);
                out += &[
                    r#"<button type="button" class="lo-cell" data-act="cell" data-r=""#,
                    &r.to_string(),
                    r#"" data-c=""#,
                    &c.to_string(),
                    r#"" aria-label=""#,
                    &esc(&label),
                    r#"" aria-pressed=""#,
                    if lit & self.bit(r, c) != 0 { "true" } else { "false" },
                    if disabled { r#"" disabled>"# } else { r#"">"# },
                    "</button>",
                ]
                .concat();
            }
            if self.kind == Kind::Triangle {
                out += "</div>";
            }
        }
        out + "</div>"
    }
}

/// What the maker says of a board, and whether it may be published.
pub fn verdict(shape: Shape, lit: u64) -> (String, bool) {
    let t = use_t("lights-out-maker");
    if lit == 0 {
        return (t.s("status-dark", "Every light is off. Turn some on.").to_owned(), false);
    }
    match shape.solve(lit) {
        None => (t.s("status-unsolvable", "This board cannot be solved. Change a light.").to_owned(), false),
        Some(moves) if moves < MIN_MOVES => (
            t.with(
                "status-too-easy",
                "Solvable in fewer than {{min}} moves. Turn more lights on.",
                &[("min", &MIN_MOVES)],
            )
            .into_owned(),
            false,
        ),
        Some(moves) => {
            (t.count("solvable", "Solvable in {{count}} move", "Solvable in {{count}} moves", moves).into_owned(), true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_is_undone_by_one_press() {
        for shape in Shape::daily_choices().into_iter().chain([Shape::rect(5, 5).unwrap(), Shape::rect(7, 7).unwrap()])
        {
            for (r, c) in shape.cells() {
                assert!(shape.solve(shape.footprint(r, c)).is_some_and(|n| n <= 1), "{}", shape.name());
            }
        }
    }

    #[test]
    fn a_stored_board_reads_back() {
        let shape = Shape::custom("T-Shape").unwrap();
        let lit = shape.footprint(0, 2) ^ shape.footprint(3, 2);
        assert_eq!(shape.decode(&shape.encode(lit)), Some(lit));
        assert_eq!(shape.decode("101"), None);
    }

    #[test]
    fn a_scrambled_board_needs_three_presses() {
        let mut n = 0.0_f64;
        let shape = Shape::rect(5, 5).unwrap();
        let lit = shape.scramble(move || {
            n = (n + 0.618_033).fract();
            n
        });
        assert!(shape.solve(lit).unwrap() >= MIN_MOVES);
    }

    #[test]
    fn a_board_that_cannot_be_solved_is_said_to_be() {
        // One lit corner of a 5 by 5 has no solution.
        assert_eq!(Shape::rect(5, 5).unwrap().solve(1), None);
    }
}
