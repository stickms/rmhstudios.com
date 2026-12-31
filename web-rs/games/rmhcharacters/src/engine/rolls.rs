//! Rolls from the character sheet (`rolls.ts`). Pure: the words of chance come from the caller.

use serde::{Deserialize, Serialize};

use super::dice::{self, DiceError, RollResult, Term, Words};
use super::formats::util::number;

pub const SHEET_MAX_DICE: u32 = 50;
pub const SHEET_MAX_SIDES: u32 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RollMode {
    #[default]
    Normal,
    Advantage,
    Disadvantage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Degree {
    CriticalSuccess,
    Success,
    Failure,
    CriticalFailure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeRollError {
    Dice(DiceError),
    SheetDice,
    SheetSides,
}

impl FreeRollError {
    pub fn word(self) -> &'static str {
        match self {
            Self::Dice(e) => e.word(),
            Self::SheetDice => "sheet-dice",
            Self::SheetSides => "sheet-sides",
        }
    }
}

/// `Err` is the limit the terms break.
pub fn within_sheet_limits(terms: &[Term]) -> Result<(), FreeRollError> {
    let mut dice = 0;
    for term in terms {
        let Term::Dice { count, sides, .. } = term else { continue };
        if *sides > SHEET_MAX_SIDES {
            return Err(FreeRollError::SheetSides);
        }
        dice += count;
    }
    if dice > SHEET_MAX_DICE { Err(FreeRollError::SheetDice) } else { Ok(()) }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RollOutcome {
    pub total: f64,
    pub result: RollResult,
    /// `dice`, `modifier` or `exhaustion`, one per term.
    pub tags: Vec<&'static str>,
    pub mode: RollMode,
    /// The kept d20 face of a d20 test.
    pub natural: Option<u32>,
    pub critical: bool,
    pub fumble: bool,
    pub degree: Option<Degree>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiplier: Option<u32>,
    /// The damage type, of a damage roll.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

fn outcome(result: RollResult, tags: Vec<&'static str>) -> RollOutcome {
    RollOutcome {
        total: result.total,
        result,
        tags,
        mode: RollMode::Normal,
        natural: None,
        critical: false,
        fumble: false,
        degree: None,
        multiplier: None,
        kind: None,
    }
}

fn constant(value: i32) -> Term {
    Term::Constant { sign: if value < 0 { -1 } else { 1 }, value: f64::from(value.unsigned_abs()) }
}

/// Exhaustion's penalty to every d20 test: −2 per level.
pub fn exhaustion_penalty(level: i32) -> i32 {
    level.max(0) * 2
}

pub fn degree_of_success(total: f64, natural: u32, dc: f64) -> Degree {
    const ORDER: [Degree; 4] = [Degree::CriticalFailure, Degree::Failure, Degree::Success, Degree::CriticalSuccess];
    let mut i: usize = if total >= dc + 10.0 {
        3
    } else if total >= dc {
        2
    } else if total <= dc - 10.0 {
        0
    } else {
        1
    };
    if natural == 20 {
        i = (i + 1).min(3);
    } else if natural == 1 {
        i = i.saturating_sub(1);
    }
    ORDER[i]
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct D20Options {
    pub bonus: i32,
    pub mode: RollMode,
    pub exhaustion: i32,
    pub attack: bool,
    pub dc: Option<i32>,
}

pub fn roll_d20(opts: D20Options, source: &mut Words) -> RollOutcome {
    let (count, keep) = match opts.mode {
        RollMode::Normal => (1, None),
        RollMode::Advantage => (2, Some("kh")),
        RollMode::Disadvantage => (2, Some("kl")),
    };
    let keep = keep.map(|mode| dice::Keep { mode: mode.to_owned(), n: 1 });
    let mut terms = vec![Term::Dice { sign: 1, count, sides: 20, keep, explode: false }];
    let mut tags = vec!["dice"];
    if opts.bonus != 0 {
        terms.push(constant(opts.bonus));
        tags.push("modifier");
    }
    let penalty = exhaustion_penalty(opts.exhaustion);
    if penalty > 0 {
        terms.push(constant(-penalty));
        tags.push("exhaustion");
    }
    let result = dice::roll(&terms, source);
    let natural = result.terms.first().and_then(|t| t.dice.iter().find(|d| d.kept)).map_or(0, |d| d.value);
    let mut out = outcome(result, tags);
    out.mode = opts.mode;
    out.natural = Some(natural);
    out.critical = opts.attack && natural == 20;
    out.fumble = opts.attack && natural == 1;
    out.degree = opts.dc.map(|dc| degree_of_success(out.total, natural, f64::from(dc)));
    out
}

/// One `3`, `d6` or `2d8` at the start of `s`, and what follows.
fn damage_atom(s: &str) -> Option<usize> {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let count = digits(s);
    if s[count..].starts_with(['d', 'D']) {
        let sides = digits(&s[count + 1..]);
        if sides > 0 {
            return Some(count + 1 + sides);
        }
    }
    (count > 0).then_some(count)
}

/// The dice and flat modifier at the head of a damage text (`1d8 +3 Slashing (1d10 two-handed)`): notation and type.
pub fn parse_damage(text: &str) -> Option<(String, String)> {
    let trimmed = text.trim_start();
    let mut end = damage_atom(trimmed)?;
    loop {
        let rest = &trimmed[end..];
        let after = rest.trim_start();
        let Some(after) = after.strip_prefix(['+', '-']) else { break };
        let after = after.trim_start();
        let Some(n) = damage_atom(after) else { break };
        end = trimmed.len() - after.len() + n;
    }
    let notation = trimmed[..end].chars().filter(|c| !c.is_whitespace()).collect();
    // `/\(.*?\)/g`, then trimmed.
    let kind = super::formats::util::unbracketed(trimmed[end..].trim_start());
    Some((notation, kind.trim().to_owned()))
}

/// Damage for a sheet line: 5e `critical` doubles every dice term; PF2e `double_total` doubles the total.
pub fn roll_damage(text: &str, critical: bool, double_total: bool, source: &mut Words) -> Option<RollOutcome> {
    let (notation, kind) = parse_damage(text)?;
    let mut terms = dice::parse_dice(&notation).ok()?;
    if critical {
        for term in &mut terms {
            if let Term::Dice { count, .. } = term {
                *count *= 2;
            }
        }
    }
    within_sheet_limits(&terms).ok()?;
    let result = dice::roll(&terms, source);
    let tags = tags_of(&terms);
    let mut out = outcome(result, tags);
    if double_total {
        out.total *= 2.0;
        out.multiplier = Some(2);
    }
    out.kind = Some(kind);
    Some(out)
}

fn tags_of(terms: &[Term]) -> Vec<&'static str> {
    terms.iter().map(|t| if matches!(t, Term::Dice { .. }) { "dice" } else { "modifier" }).collect()
}

/// The free roll box: Toolbox notation, then the sheet's limit.
pub fn roll_free(input: &str, source: &mut Words) -> Result<RollOutcome, FreeRollError> {
    let terms = dice::parse_dice(input).map_err(FreeRollError::Dice)?;
    within_sheet_limits(&terms)?;
    let result = dice::roll(&terms, source);
    Ok(outcome(result, tags_of(&terms)))
}

/// The roll written out: `d20 (14) + 5 = 19`. `exhaustion` is the translated word for the penalty (or empty).
pub fn format_outcome(o: &RollOutcome, exhaustion: &str) -> String {
    let parts: Vec<String> = o
        .result
        .terms
        .iter()
        .enumerate()
        .map(|(i, tr)| {
            let (sign, body) = match &tr.term {
                Term::Constant { sign, value } => {
                    let mut body = number(*value);
                    if o.tags.get(i) == Some(&"exhaustion") && !exhaustion.is_empty() {
                        body += &format!(" ({exhaustion})");
                    }
                    (*sign, body)
                }
                Term::Dice { sign, count, sides, keep, explode } => {
                    let keep = keep.as_ref().map(|k| format!("{}{}", k.mode, k.n)).unwrap_or_default();
                    let faces: Vec<String> = tr
                        .dice
                        .iter()
                        .map(|d| {
                            let f = d.faces.iter().map(u32::to_string).collect::<Vec<_>>().join("+");
                            if d.kept { f } else { format!("[{f}]") }
                        })
                        .collect();
                    let shown = if *count == 1 && keep.is_empty() {
                        format!("d{sides}")
                    } else {
                        format!("{count}d{sides}{keep}")
                    };
                    let bang = if *explode { "!" } else { "" };
                    (*sign, format!("{shown}{bang} ({})", faces.join(", ")))
                }
            };
            match (i, sign) {
                (0, -1) => format!("-{body}"),
                (0, _) => body,
                (_, -1) => format!("- {body}"),
                _ => format!("+ {body}"),
            }
        })
        .collect();
    let body = parts.join(" ");
    match o.multiplier {
        Some(m) if m > 1 => format!("({body}) x {m} = {}", number(o.total)),
        _ => format!("{body} = {}", number(o.total)),
    }
}
