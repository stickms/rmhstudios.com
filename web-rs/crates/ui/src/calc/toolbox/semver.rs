//! Semantic versions and npm's ranges, as `semver` 7 reads them in strict mode (`lib/toolbox/semver-tool.ts`).

use std::cmp::Ordering;

/// The largest number JavaScript holds exactly.
const MOST: u64 = 9_007_199_254_740_991;

#[derive(Clone, PartialEq, Debug)]
pub struct Version {
    pub main: [u64; 3],
    pub pre: Vec<String>,
    pub build: Vec<String>,
}

fn number(s: &str) -> Option<u64> {
    let ok = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s.len() == 1 || !s.starts_with('0'));
    ok.then(|| s.parse().ok())?.filter(|&n| n <= MOST)
}

fn word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// `-a.1` and `+b` after a version.
fn tail(rest: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (rest, build) = match rest.split_once('+') {
        Some((rest, build)) => (rest, build.split('.').map(str::to_owned).collect::<Vec<_>>()),
        None => (rest, Vec::new()),
    };
    let pre = match rest.strip_prefix('-') {
        Some(pre) => pre.split('.').map(str::to_owned).collect::<Vec<_>>(),
        None if rest.is_empty() => Vec::new(),
        None => return None,
    };
    let numeric = |p: &String| p.bytes().all(|b| b.is_ascii_digit());
    let good = build.iter().all(|b| word(b)) && pre.iter().all(|p| word(p) && (!numeric(p) || number(p).is_some()));
    good.then_some((pre, build))
}

/// `v?1.2.3(-pre)?(+build)?`.
fn full(s: &str) -> Option<Version> {
    let s = s.strip_prefix('v').unwrap_or(s);
    let end = s.find(['-', '+']).unwrap_or(s.len());
    let mut parts = s[..end].split('.');
    let main = [number(parts.next()?)?, number(parts.next()?)?, number(parts.next()?)?];
    if parts.next().is_some() {
        return None;
    }
    let (pre, build) = tail(&s[end..])?;
    Some(Version { main, pre, build })
}

/// What the tool takes for a version: spaces and one leading `v` aside.
pub fn parse(input: &str) -> Option<Version> {
    let s = input.trim_matches(crate::calc::js_space);
    let s = s.strip_prefix(['v', 'V']).unwrap_or(s);
    if s.len() > 256 { None } else { full(s.trim_matches(crate::calc::js_space)) }
}

fn compare_part(a: &str, b: &str) -> Ordering {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        _ => a.cmp(b),
    }
}

pub fn compare(a: &Version, b: &Version) -> Ordering {
    a.main.cmp(&b.main).then_with(|| match (a.pre.is_empty(), b.pre.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => a
            .pre
            .iter()
            .zip(&b.pre)
            .map(|(a, b)| compare_part(a, b))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| a.pre.len().cmp(&b.pre.len())),
    })
}

impl Version {
    /// Without its build metadata.
    pub fn text(&self) -> String {
        let mut out = self.main.map(|n| n.to_string()).join(".");
        if !self.pre.is_empty() {
            out.push('-');
            out.push_str(&self.pre.join("."));
        }
        out
    }

    /// `semver.inc`: 0 major, 1 minor, 2 patch, 3 premajor, 4 preminor, 5 prepatch, 6 prerelease.
    pub fn bump(&self, kind: usize) -> Version {
        let mut v = Version { build: Vec::new(), ..self.clone() };
        match kind {
            0..=2 => {
                // A pre-release of the very version asked for is only released.
                let below = v.main[kind + 1..].iter().all(|&n| n == 0);
                if v.pre.is_empty() || !below {
                    v.main[kind] += 1;
                }
                v.main[kind + 1..].fill(0);
                v.pre.clear();
            }
            3 | 4 => {
                v.main[kind - 3] += 1;
                v.main[kind - 2..].fill(0);
                v.pre = vec!["0".to_owned()];
            }
            5 => {
                v.main[2] += 1;
                v.pre = vec!["0".to_owned()];
            }
            _ => {
                if v.pre.is_empty() {
                    v.main[2] += 1;
                }
                match v.pre.iter_mut().rev().find_map(|p| p.parse::<u64>().ok().map(|n| (p, n))) {
                    Some((part, n)) => *part = (n + 1).to_string(),
                    None => v.pre.push("0".to_owned()),
                }
            }
        }
        v
    }
}

/// A version with parts left open: `1`, `1.x`, `1.2.*-beta`. The numbers before the first open one.
struct Partial {
    given: Vec<u64>,
    pre: Vec<String>,
}

fn partial(s: &str) -> Option<Partial> {
    let s = s.trim_start_matches(['v', '=', ' ']);
    let mut end = s.len();
    // A pre-release only follows a third part.
    let mut dots = 0;
    for (at, c) in s.char_indices() {
        if c == '.' && dots < 2 {
            dots += 1;
        } else if dots == 2 && matches!(c, '-' | '+') {
            end = at;
            break;
        }
    }
    let parts: Vec<&str> = s[..end].split('.').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut given = Vec::new();
    let mut open = false;
    for (i, part) in parts.iter().enumerate() {
        if matches!(*part, "x" | "X" | "*") {
            open = true;
        } else {
            let n = number(part)?;
            // `1.x.3` is no version.
            if open && i > 0 {
                return None;
            }
            if !open {
                given.push(n);
            }
        }
    }
    let (pre, _) = tail(&s[end..])?;
    Some(Partial { given, pre })
}

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Less,
    AtMost,
    Exact,
    AtLeast,
    More,
}

struct Comparator(Op, Version);

fn at(main: [u64; 3], pre: &[&str]) -> Version {
    Version { main, pre: pre.iter().map(|&p| p.to_owned()).collect(), build: Vec::new() }
}

/// The version after every one that starts with the first `n` numbers of `main`.
fn above(main: [u64; 3], n: usize) -> Version {
    let mut next = [0; 3];
    next[..n].copy_from_slice(&main[..n]);
    next[n - 1] += 1;
    at(next, &["0"])
}

fn main_of(given: &[u64]) -> [u64; 3] {
    let mut main = [0; 3];
    main[..given.len()].copy_from_slice(given);
    main
}

fn split_op(s: &str) -> (&str, &str) {
    let end = s.find(|c| !matches!(c, '<' | '>' | '=' | '~' | '^')).unwrap_or(s.len());
    (&s[..end], s[end..].trim_start())
}

/// The bounds one word of a range stands for. None when it is no range.
fn bounds(token: &str, pre: bool, out: &mut Vec<Comparator>) -> Option<()> {
    let (op, rest) = split_op(token);
    let zero: &[&str] = if pre { &["0"] } else { &[] };
    if op.is_empty() && rest.is_empty() {
        return Some(());
    }
    if matches!(op, "~" | "~>" | "^") {
        let p = partial(rest)?;
        let n = p.given.len();
        if n == 0 {
            return Some(());
        }
        let main = main_of(&p.given);
        let lower: Vec<&str> = p.pre.iter().map(String::as_str).collect();
        out.push(Comparator(Op::AtLeast, at(main, if n < 3 { zero } else { &lower })));
        // How many leading numbers must stay.
        let keep = if op != "^" { n.min(2) } else { main[..n].iter().position(|&m| m != 0).map_or(n, |i| i + 1) };
        out.push(Comparator(Op::Less, above(main, keep)));
        return Some(());
    }
    let op = match op {
        "<" => Op::Less,
        "<=" => Op::AtMost,
        "" | "=" => Op::Exact,
        ">=" => Op::AtLeast,
        ">" => Op::More,
        _ => return None,
    };
    let p = partial(rest)?;
    let n = p.given.len();
    let main = main_of(&p.given);
    if n == 3 {
        let lower: Vec<&str> = p.pre.iter().map(String::as_str).collect();
        let version = at(main, &lower);
        // `>=0.0.0` asks for nothing.
        if !(op == Op::AtLeast && main == [0; 3] && lower.is_empty()) {
            out.push(Comparator(op, version));
        }
        return Some(());
    }
    match (op, n) {
        // Nothing is above or below every version.
        (Op::Less | Op::More, 0) => out.push(Comparator(Op::Less, at([0; 3], &["0"]))),
        (_, 0) => {}
        (Op::Exact, _) => {
            out.push(Comparator(Op::AtLeast, at(main, zero)));
            out.push(Comparator(Op::Less, above(main, n)));
        }
        (Op::More, _) => out.push(Comparator(Op::AtLeast, Version { pre: at(main, zero).pre, ..above(main, n) })),
        (Op::AtMost, _) => out.push(Comparator(Op::Less, above(main, n))),
        (Op::Less, _) => out.push(Comparator(Op::Less, at(main, &["0"]))),
        (Op::AtLeast, _) => out.push(Comparator(Op::AtLeast, at(main, zero))),
    }
    Some(())
}

/// One side of `||`: the comparators that must all hold.
fn set(text: &str, pre: bool) -> Option<Vec<Comparator>> {
    let zero: &[&str] = if pre { &["0"] } else { &[] };
    let mut words: Vec<String> = Vec::new();
    // An operator standing alone belongs to the word after it.
    let mut held = String::new();
    for word in text.split_whitespace() {
        let word = word.split('+').next().unwrap_or_default();
        held.push_str(word);
        if !split_op(&held).1.is_empty() || held == "-" {
            words.push(std::mem::take(&mut held));
        }
    }
    if !held.is_empty() {
        words.push(held);
    }
    let mut out = Vec::new();
    if let [from, dash, to] = words.as_slice()
        && dash == "-"
    {
        let (a, b) = (partial(from)?, partial(to)?);
        let n = a.given.len();
        if n > 0 {
            let lower: Vec<&str> = a.pre.iter().map(String::as_str).collect();
            let lower: &[&str] = if n == 3 && !a.pre.is_empty() { &lower } else { zero };
            out.push(Comparator(Op::AtLeast, at(main_of(&a.given), lower)));
        }
        let n = b.given.len();
        let main = main_of(&b.given);
        if n == 3 {
            let upper: Vec<&str> = b.pre.iter().map(String::as_str).collect();
            out.push(if upper.is_empty() && pre {
                Comparator(Op::Less, above(main, 3))
            } else {
                Comparator(Op::AtMost, at(main, &upper))
            });
        } else if n > 0 {
            out.push(Comparator(Op::Less, above(main, n)));
        }
        return Some(out);
    }
    for word in &words {
        bounds(word, pre, &mut out)?;
    }
    Some(out)
}

fn holds(set: &[Comparator], v: &Version, pre: bool) -> bool {
    let all = set.iter().all(|Comparator(op, bound)| {
        let order = compare(v, bound);
        match op {
            Op::Less => order.is_lt(),
            Op::AtMost => order.is_le(),
            Op::Exact => order.is_eq(),
            Op::AtLeast => order.is_ge(),
            Op::More => order.is_gt(),
        }
    });
    // A pre-release counts only where the range asks for one of the same version.
    all && (pre
        || v.pre.is_empty()
        || set.iter().any(|Comparator(_, bound)| !bound.pre.is_empty() && bound.main == v.main))
}

pub struct Range {
    sets: Vec<Vec<Comparator>>,
    pre: bool,
}

/// None when it is no range. `pre` lets pre-releases in everywhere.
pub fn range(text: &str, pre: bool) -> Option<Range> {
    let sets = text.split("||").map(|s| set(s, pre)).collect::<Option<Vec<_>>>()?;
    Some(Range { sets, pre })
}

impl Range {
    pub fn holds(&self, v: &Version) -> bool {
        self.sets.iter().any(|set| holds(set, v, self.pre))
    }

    /// The highest of the versions among `candidates` that is in the range.
    pub fn best<'a>(&self, candidates: impl Iterator<Item = &'a str>) -> Option<Version> {
        candidates.filter_map(parse).filter(|v| self.holds(v)).max_by(compare)
    }
}
