//! What an author changed of a file, line by line (Myers).

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Eq,
    Add,
    Del,
}

/// Lines are counted from 1. One that was added is not in the old text, and has no number there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line<'a> {
    pub kind: Kind,
    pub text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_line: Option<usize>,
}

/// More lines than this between what is the same at both ends are shown as taken out and put in. To compare them takes
/// time and memory with the square of their number.
const MOST: usize = 6000;

fn lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<_> = text.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    for line in &mut lines {
        *line = line.strip_suffix('\r').unwrap_or(line);
    }
    lines
}

fn myers<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<(Kind, &'a str)> {
    // How far along `a` each diagonal came with so many changes. Only every second diagonal can be reached with them,
    // so that with `d` changes there are `d + 1`, from `-d` up.
    let mut rows: Vec<Vec<u16>> = Vec::new();
    // Whether a diagonal is come to from above it, and so by a line of `b`.
    let down = |before: &[u16], at: usize, d: usize| at == 0 || at != d && before[at - 1] < before[at];
    let (n, m) = (a.len() as isize, b.len() as isize);
    loop {
        let d = rows.len();
        let before = rows.last().map_or(&[][..], Vec::as_slice);
        let mut row = Vec::with_capacity(d + 1);
        let mut found = false;
        for at in 0..=d {
            let k = 2 * at as isize - d as isize;
            let mut x = match d {
                0 => 0,
                _ if down(before, at, d) => before[at] as isize,
                _ => before[at - 1] as isize + 1,
            };
            while x < n && x - k < m && x >= k && a[x as usize] == b[(x - k) as usize] {
                x += 1;
            }
            row.push(x as u16);
            if x >= n && x - k >= m {
                found = true;
                break;
            }
        }
        if found || d >= a.len() + b.len() {
            break;
        }
        rows.push(row);
    }
    let mut out = Vec::new();
    let (mut x, mut y) = (n, m);
    let same = |x: &mut isize, y: &mut isize, out: &mut Vec<_>| {
        (*x, *y) = (*x - 1, *y - 1);
        out.push((Kind::Eq, a[*x as usize]));
    };
    for d in (1..=rows.len()).rev() {
        let before = &rows[d - 1];
        let at = ((x - y + d as isize) / 2) as usize;
        let from_above = down(before, at, d);
        let last = if from_above { at } else { at - 1 };
        let was_x = before[last] as isize;
        let was_y = was_x - (2 * last as isize - (d as isize - 1));
        while x > was_x && y > was_y {
            same(&mut x, &mut y, &mut out);
        }
        if from_above {
            y -= 1;
            out.push((Kind::Add, b[y as usize]));
        } else {
            x -= 1;
            out.push((Kind::Del, a[x as usize]));
        }
    }
    while x > 0 && y > 0 {
        same(&mut x, &mut y, &mut out);
    }
    out.reverse();
    out
}

pub fn lines_of<'a>(old: &'a str, new: &'a str) -> Vec<Line<'a>> {
    let (a, b) = (lines(old), lines(new));
    let start = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (mid_a, mid_b) = (&a[start..a.len() - end], &b[start..b.len() - end]);
    let middle = if mid_a.len() + mid_b.len() > MOST {
        let gone = mid_a.iter().map(|text| (Kind::Del, *text));
        gone.chain(mid_b.iter().map(|text| (Kind::Add, *text))).collect()
    } else {
        myers(mid_a, mid_b)
    };
    let same = |all: &[&'a str]| all.iter().map(|text| (Kind::Eq, *text)).collect::<Vec<_>>();
    let (mut old_line, mut new_line) = (0, 0);
    let all = same(&a[..start]).into_iter().chain(middle).chain(same(&a[a.len() - end..]));
    all.map(|(kind, text)| {
        let count = |to: &mut usize, unless: Kind| {
            (kind != unless).then(|| {
                *to += 1;
                *to
            })
        };
        Line { kind, text, old_line: count(&mut old_line, Kind::Add), new_line: count(&mut new_line, Kind::Del) }
    })
    .collect()
}

/// How many lines were added, and how many taken out.
pub fn count(lines: &[Line]) -> (usize, usize) {
    let of = |kind| lines.iter().filter(|line| line.kind == kind).count();
    (of(Kind::Add), of(Kind::Del))
}

/// The changes with `around` lines on each side. None stands for the lines left out.
pub fn with_context<'a>(lines: &[Line<'a>], around: usize) -> Vec<Option<Line<'a>>> {
    let mut out = Vec::new();
    // Up to where lines are kept because of the last change.
    let mut keep = 0;
    let changed = |line: &Line| line.kind != Kind::Eq;
    let mut next = lines.iter().position(changed);
    for (at, line) in lines.iter().enumerate() {
        if next == Some(at) {
            keep = at + around + 1;
            next = lines[at + 1..].iter().position(changed).map(|by| at + 1 + by);
        }
        if at < keep || next.is_some_and(|next| next - at <= around) {
            out.push(Some(*line));
        } else if !matches!(out.last(), Some(None)) {
            out.push(None);
        }
    }
    out
}
