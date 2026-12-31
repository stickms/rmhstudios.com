//! The zod-free validator of `bridge-codec.ts`, over the same descriptor tables (`bridge-schema.gen.ts`, here as
//! `schema_gen.rs`). Objects strip unknown keys, records keep theirs, lengths are UTF-16 units.

pub use super::schema_gen::*;
use super::value::{MAX_SAFE, Record, Value};

pub struct Desc {
    /// `null` is allowed too.
    pub n: bool,
    pub k: Kind,
}

pub enum Kind {
    Any,
    Null,
    Boolean,
    Str { min: Option<u32>, max: Option<u32>, pat: Option<Pat> },
    Num { int: bool, min: Option<f64>, max: Option<f64> },
    Const(Lit),
    Enum(&'static [Lit]),
    Array { i: u16, min: Option<u32>, max: Option<u32> },
    Object { p: &'static [(&'static str, u16)], r: &'static [&'static str], ap: Ap, pn: Option<u16> },
    AnyOf(&'static [u16]),
    Union { key: &'static str, m: &'static [(&'static str, u16)] },
}

pub enum Lit {
    Str(&'static str),
    Num(f64),
    Bool(bool),
}

/// What an object does with a key its properties do not name.
pub enum Ap {
    Strip,
    Deny,
    /// A record: each value is checked against this.
    Values(u16),
}

/// The regex sources of the schemas, by hand: no regex engine in the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pat {
    Score,
    Key,
    Code,
    Ruleset,
    Seed,
    Layer,
    ContentHash,
    IceUrl,
}

/// `\s` of a script regex, and what `trim()` takes away.
pub fn js_space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}'
        | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

fn digits(s: &str) -> Option<&str> {
    let end = s.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(s.len());
    (end > 0).then(|| &s[end..])
}

/// `^(-?inf|-?\d+(\.\d+)?(e[+-]\d+)?)$`
fn is_score(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    if s == "inf" {
        return true;
    }
    let Some(mut rest) = digits(s) else { return false };
    if let Some(part) = rest.strip_prefix('.') {
        let Some(after) = digits(part) else { return false };
        rest = after;
    }
    if let Some(part) = rest.strip_prefix("e+").or_else(|| rest.strip_prefix("e-")) {
        let Some(after) = digits(part) else { return false };
        rest = after;
    }
    rest.is_empty()
}

/// One to `max` bytes, all of them `ok`.
fn run(s: &str, max: usize, ok: impl Fn(u8) -> bool) -> bool {
    !s.is_empty() && s.len() <= max && s.bytes().all(ok)
}

impl Pat {
    pub fn matches(self, s: &str) -> bool {
        let lower = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
        match self {
            Self::Score => is_score(s),
            Self::Key => {
                s.len() <= 64
                    && s.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            }
            Self::Code => crate::net::limits::balatro::is_code(s),
            Self::Ruleset => s.strip_prefix("ruleset_mp_").is_some_and(|rest| run(rest, 40, lower)),
            Self::Seed => run(s, 8, |b| b.is_ascii_uppercase() || b.is_ascii_digit()),
            Self::Layer => s.starts_with(|c: char| c.is_ascii_lowercase()) && run(s, 40, lower),
            Self::ContentHash => crate::net::limits::balatro::is_content_hash(s),
            Self::IceUrl => ["stun:", "stuns:", "turn:", "turns:"].iter().any(|scheme| {
                s.strip_prefix(scheme).is_some_and(|rest| {
                    let len = rest.encode_utf16().count();
                    (1..=250).contains(&len) && !rest.chars().any(js_space)
                })
            }),
        }
    }
}

/// `s.length` in script.
pub fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Why a value is not what its schema wants. Only said in logs.
pub type Detail = String;

fn fail<T>(path: &str, msg: &str) -> Result<T, Detail> {
    Err([path, ": ", msg].concat())
}

fn lit(l: &Lit, v: &Value) -> bool {
    match (l, v) {
        (Lit::Str(a), Value::Str(b)) => a == b,
        (Lit::Num(a), Value::Num(b)) => a == b,
        (Lit::Bool(a), Value::Bool(b)) => a == b,
        _ => false,
    }
}

/// Validates `v` against `D[i]`: the parsed value (unknown keys stripped), or why it failed.
pub fn check(i: u16, v: &Value, path: &str) -> Result<Value, Detail> {
    let d = &D[usize::from(i)];
    match (&d.k, v) {
        (Kind::Any, _) => return Ok(v.clone()),
        (Kind::Null, Value::Null) => return Ok(Value::Null),
        (_, Value::Null) if d.n => return Ok(Value::Null),
        _ => {}
    }
    match &d.k {
        Kind::Any => Ok(v.clone()),
        Kind::Null => fail(path, "expected null"),
        Kind::Boolean => match v {
            Value::Bool(_) => Ok(v.clone()),
            _ => fail(path, "expected boolean"),
        },
        Kind::Str { min, max, pat } => {
            let Value::Str(s) = v else { return fail(path, "expected string") };
            if min.is_some() || max.is_some() {
                let len = utf16_len(s);
                if min.is_some_and(|m| len < m) {
                    return fail(path, "too short");
                }
                if max.is_some_and(|m| len > m) {
                    return fail(path, "too long");
                }
            }
            if pat.is_some_and(|p| !p.matches(s)) {
                return fail(path, "does not match its pattern");
            }
            Ok(v.clone())
        }
        Kind::Num { int, min, max } => {
            let Value::Num(n) = *v else { return fail(path, "expected a number") };
            if !n.is_finite() {
                return fail(path, "expected a finite number");
            }
            // zod's `int()` also refuses what script cannot hold exactly.
            if *int && (n.fract() != 0.0 || n.abs() > MAX_SAFE) {
                return fail(path, "expected integer");
            }
            if min.is_some_and(|m| n < m) {
                return fail(path, "below minimum");
            }
            if max.is_some_and(|m| n > m) {
                return fail(path, "above maximum");
            }
            Ok(v.clone())
        }
        Kind::Const(l) => {
            if lit(l, v) {
                Ok(v.clone())
            } else {
                fail(path, "not the expected value")
            }
        }
        Kind::Enum(all) => {
            if all.iter().any(|l| lit(l, v)) {
                Ok(v.clone())
            } else {
                fail(path, "not one of the allowed values")
            }
        }
        Kind::Array { i, min, max } => {
            let Value::Arr(items) = v else { return fail(path, "expected array") };
            if min.is_some_and(|m| items.len() < m as usize) {
                return fail(path, "too few items");
            }
            if max.is_some_and(|m| items.len() > m as usize) {
                return fail(path, "too many items");
            }
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(check(*i, item, path)?);
            }
            Ok(Value::Arr(out))
        }
        Kind::Object { p, r, ap, pn } => {
            let Value::Obj(o) = v else { return fail(path, "expected object") };
            let mut out = Vec::new();
            for (name, sub) in *p {
                match o.get(name) {
                    Some(value) => out.push(((*name).to_owned(), check(*sub, value, name)?)),
                    None if r.contains(name) => return fail(name, "required"),
                    None => {}
                }
            }
            if !matches!(ap, Ap::Strip) || pn.is_some() {
                for (key, value) in o.iter() {
                    if p.iter().any(|(name, _)| name == key) {
                        continue;
                    }
                    if matches!(ap, Ap::Deny) {
                        return fail(path, "unknown key");
                    }
                    if let Some(pn) = pn {
                        check(*pn, &Value::Str(key.clone()), path)?;
                    }
                    let value = match ap {
                        Ap::Values(sub) => check(*sub, value, path)?,
                        _ => value.clone(),
                    };
                    // Script's `out[k] = v` would set the prototype, not a key.
                    if key != "__proto__" {
                        out.push((key.clone(), value));
                    }
                }
            }
            Ok(Value::Obj(Record::from_pairs(out)))
        }
        Kind::Union { key, m } => {
            let Value::Obj(o) = v else { return fail(path, "expected object") };
            let tag = o.get(key).and_then(Value::as_str);
            match m.iter().find(|(name, _)| Some(*name) == tag) {
                Some((_, sub)) => check(*sub, v, path),
                None => fail(path, "unknown variant"),
            }
        }
        Kind::AnyOf(all) => {
            let mut first = None;
            for sub in *all {
                match check(*sub, v, path) {
                    Ok(out) => return Ok(out),
                    Err(e) => first = first.or(Some(e)),
                }
            }
            Err(first.unwrap_or_else(|| "no option matched".to_owned()))
        }
    }
}

/// The index a generated name table gives `name`.
pub fn find(table: &[(&str, u16)], name: &str) -> Option<u16> {
    table.iter().find(|(n, _)| *n == name).map(|(_, i)| *i)
}
