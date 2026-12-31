//! Dice notation and throwing them (`lib/toolbox/dice.ts`, `random.ts`). The words come from the caller.

use serde::{Deserialize, Serialize};

pub const MAX_DICE: f64 = 1000.0;
pub const MAX_SIDES: f64 = 10_000.0;
pub const MAX_TERMS: usize = 20;
pub const MAX_EXPLOSIONS: usize = 100;

/// Gives a uniform 32-bit word each time (`cryptoWords`).
pub type Words<'a> = dyn FnMut() -> u32 + 'a;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keep {
    /// `kh`, `kl`, `dh` or `dl`.
    pub mode: String,
    pub n: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Term {
    Dice {
        sign: i32,
        count: u32,
        sides: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        keep: Option<Keep>,
        explode: bool,
    },
    Constant {
        sign: i32,
        value: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiceError {
    Empty,
    Syntax,
    TooManyDice,
    TooManySides,
    TooManyTerms,
    BadKeep,
}

impl DiceError {
    pub fn word(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Syntax => "syntax",
            Self::TooManyDice => "too-many-dice",
            Self::TooManySides => "too-many-sides",
            Self::TooManyTerms => "too-many-terms",
            Self::BadKeep => "bad-keep",
        }
    }
}

fn digits(s: &str) -> (&str, &str) {
    s.split_at(s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len()))
}

fn term(body: &str, sign: i32) -> Result<Term, DiceError> {
    let (count, rest) = digits(body);
    if rest.is_empty() && !count.is_empty() {
        return Ok(Term::Constant { sign, value: count.parse().unwrap_or(0.0) });
    }
    let rest = rest.strip_prefix('d').ok_or(DiceError::Syntax)?;
    let (sides, mut rest) = match rest.strip_prefix('%') {
        Some(rest) => ("%", rest),
        None => {
            let (sides, rest) = digits(rest);
            if sides.is_empty() {
                return Err(DiceError::Syntax);
            }
            (sides, rest)
        }
    };
    let mut keep = None;
    if let Some(mode) = ["kh", "kl", "dh", "dl"].into_iter().find(|m| rest.starts_with(m)) {
        let (n, after) = digits(&rest[2..]);
        if n.is_empty() {
            return Err(DiceError::Syntax);
        }
        keep = Some((mode, n.parse::<f64>().unwrap_or(f64::INFINITY)));
        rest = after;
    }
    let explode = match rest {
        "" => false,
        "!" => true,
        _ => return Err(DiceError::Syntax),
    };
    let count = if count.is_empty() { 1.0 } else { count.parse::<f64>().unwrap_or(f64::INFINITY) };
    let sides = if sides == "%" { 100.0 } else { sides.parse::<f64>().unwrap_or(f64::INFINITY) };
    if !(1.0..=MAX_DICE).contains(&count) {
        return Err(DiceError::TooManyDice);
    }
    if !(2.0..=MAX_SIDES).contains(&sides) {
        return Err(DiceError::TooManySides);
    }
    let keep = match keep {
        Some((mode, n)) => {
            if n < 1.0 || n > count || ((mode == "dh" || mode == "dl") && n >= count) {
                return Err(DiceError::BadKeep);
            }
            Some(Keep { mode: mode.to_owned(), n: n as u32 })
        }
        None => None,
    };
    Ok(Term::Dice { sign, count: count as u32, sides: sides as u32, keep, explode })
}

pub fn parse_dice(input: &str) -> Result<Vec<Term>, DiceError> {
    let s: String = input.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '\u{feff}').collect();
    if s.is_empty() {
        return Err(DiceError::Empty);
    }
    let mut parts = Vec::new();
    let mut rest = s.as_str();
    while !rest.is_empty() {
        let signed = usize::from(rest.starts_with(['+', '-']));
        let end = rest[signed..].find(['+', '-']).map_or(rest.len(), |i| i + signed);
        if end == signed {
            return Err(DiceError::Syntax);
        }
        parts.push(&rest[..end]);
        rest = &rest[end..];
    }
    if parts.len() > MAX_TERMS {
        return Err(DiceError::TooManyTerms);
    }
    parts
        .into_iter()
        .map(|raw| term(raw.trim_start_matches(['+', '-']), if raw.starts_with('-') { -1 } else { 1 }))
        .collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct Die {
    /// The faces rolled for this die: more than one when it exploded.
    pub faces: Vec<u32>,
    pub value: u32,
    pub kept: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TermResult {
    pub term: Term,
    pub dice: Vec<Die>,
    pub subtotal: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct RollResult {
    pub total: f64,
    pub terms: Vec<TermResult>,
}

/// A uniform integer in `[0, max)`, by rejection.
pub fn random_int(max: u32, source: &mut Words) -> u32 {
    const RANGE: u64 = 1 << 32;
    let max = u64::from(max.max(1));
    let limit = RANGE - RANGE % max;
    loop {
        let word = u64::from(source());
        if word < limit {
            return (word % max) as u32;
        }
    }
}

fn kept(values: &[u32], keep: Option<&Keep>) -> Vec<bool> {
    let Some(keep) = keep else { return vec![true; values.len()] };
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by_key(|&i| (values[i], i));
    let n = keep.n as usize;
    let len = order.len();
    let pick = match keep.mode.as_str() {
        "kh" => &order[len - n.min(len)..],
        "kl" => &order[..n.min(len)],
        "dh" => &order[..len - n.min(len)],
        _ => &order[n.min(len)..],
    };
    (0..len).map(|i| pick.contains(&i)).collect()
}

pub fn roll(terms: &[Term], source: &mut Words) -> RollResult {
    let mut results = Vec::new();
    let mut total = 0.0;
    for term in terms {
        let (dice, subtotal) = match term {
            Term::Constant { sign, value } => (Vec::new(), f64::from(*sign) * value),
            Term::Dice { sign, count, sides, keep, explode } => {
                let raw: Vec<Vec<u32>> = (0..*count)
                    .map(|_| {
                        let mut faces = vec![random_int(*sides, source) + 1];
                        while *explode && faces.last() == Some(sides) && faces.len() <= MAX_EXPLOSIONS {
                            faces.push(random_int(*sides, source) + 1);
                        }
                        faces
                    })
                    .collect();
                let values: Vec<u32> = raw.iter().map(|f| f.iter().sum()).collect();
                let keep = kept(&values, keep.as_ref());
                let sum: f64 = values.iter().zip(&keep).filter(|x| *x.1).map(|x| f64::from(*x.0)).sum();
                let dice = raw
                    .into_iter()
                    .zip(values)
                    .zip(keep)
                    .map(|((faces, value), kept)| Die { faces, value, kept })
                    .collect();
                (dice, f64::from(*sign) * sum)
            }
        };
        total += subtotal;
        results.push(TermResult { term: term.clone(), dice, subtotal });
    }
    RollResult { total, terms: results }
}

/// The expression written back in canonical form (`2d6+3`).
pub fn format_dice(terms: &[Term]) -> String {
    let mut out = String::new();
    for (i, term) in terms.iter().enumerate() {
        match term {
            Term::Constant { sign, value } => {
                out += sign_of(*sign, i);
                out += &super::formats::util::number(*value);
            }
            Term::Dice { sign, count, sides, keep, explode } => {
                out += sign_of(*sign, i);
                out += &format!("{count}d{sides}");
                if let Some(k) = keep {
                    out += &format!("{}{}", k.mode, k.n);
                }
                if *explode {
                    out.push('!');
                }
            }
        }
    }
    out
}

fn sign_of(sign: i32, i: usize) -> &'static str {
    if sign == -1 {
        "-"
    } else if i == 0 {
        ""
    } else {
        "+"
    }
}
