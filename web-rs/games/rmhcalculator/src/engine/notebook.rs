//! `lib/rmhcalculator/notebook.ts`: one calculation on each line, computed on the device.

use std::collections::BTreeMap;

use kit::data::{List, Text};
use serde::{Deserialize, Serialize};

use super::tables::Unit;
use super::{js, math};

static UNITS: List<Unit> = kit::table!("units");

fn unit(name: &str) -> Option<&'static Unit> {
    UNITS.0.iter().find(|unit| unit.name == *name)
}

/// Names that every object of script has, and so its tables too. Assigning to one is refused as script refuses it; as a
/// value (`constructor`, a junk line either way) this says `Unknown` where script says `undefined`.
const INHERITED: [&str; 12] = [
    "constructor",
    "toString",
    "toLocaleString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

#[derive(Debug, Clone, Default, PartialEq)]
struct Value {
    n: f64,
    unit: Option<&'static str>,
    money: bool,
    percent: bool,
}

impl Value {
    fn of(n: f64) -> Self {
        Self { n, ..Self::default() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Line {
    Empty,
    Ok { text: String },
    Error { message: String },
}

type Done<T> = Result<T, String>;

fn function(name: &str, x: f64) -> Option<f64> {
    Some(match name {
        "sqrt" => x.sqrt(),
        "abs" => x.abs(),
        "round" => math::round(x),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        "sin" => math::sin(x),
        "cos" => math::cos(x),
        "tan" => math::tan(x),
        "ln" => math::ln(x),
        "log" => math::log10(x),
        _ => return None,
    })
}

fn constant(name: &str) -> Option<f64> {
    match name {
        "pi" => Some(std::f64::consts::PI),
        "e" => Some(std::f64::consts::E),
        _ => None,
    }
}

#[derive(Debug)]
enum Token<'a> {
    Num(f64),
    Id(&'a str),
    Op(char),
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// How far a `.ddd` at the start goes.
fn fraction(text: &str) -> usize {
    match text.strip_prefix('.').map(digits) {
        Some(n) if n > 0 => n + 1,
        _ => 0,
    }
}

/// `\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:\.\d+)?|\.\d+`
fn number(text: &str) -> usize {
    let whole = digits(text);
    if whole == 0 {
        return fraction(text);
    }
    if whole <= 3 {
        let mut end = whole;
        while text[end..].starts_with(',') && digits(&text[end + 1..]) >= 3 {
            end += 4;
        }
        if end > whole {
            return end + fraction(&text[end..]);
        }
    }
    whole + fraction(&text[whole..])
}

fn tokenize(source: &str) -> Done<Vec<Token<'_>>> {
    let mut out = Vec::new();
    let mut rest = source;
    loop {
        rest = rest.trim_start_matches(js::space);
        let Some(c) = rest.chars().next() else { return Ok(out) };
        let mut taken = number(rest);
        if taken > 0 {
            out.push(Token::Num(rest[..taken].replace(',', "").parse().unwrap_or(f64::INFINITY)));
        } else if c.is_ascii_alphabetic() || c == '_' {
            taken = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
            out.push(Token::Id(&rest[..taken]));
        } else if "-+*/^()=%$".contains(c) {
            taken = 1;
            out.push(Token::Op(c));
        } else {
            return Err(format!("Unexpected \"{c}\""));
        }
        rest = &rest[taken..];
    }
}

fn to_base(n: f64, of: &Unit) -> f64 {
    if of.dim != *"temp" {
        return n * of.f;
    }
    match &*of.label {
        "F" => (n - 32.0) * 5.0 / 9.0 + 273.15,
        "C" => n + 273.15,
        _ => n,
    }
}

fn from_base(base: f64, of: &Unit) -> f64 {
    if of.dim != *"temp" {
        return base / of.f;
    }
    match &*of.label {
        "F" => (base - 273.15) * 9.0 / 5.0 + 32.0,
        "C" => base - 273.15,
        _ => base,
    }
}

fn convert(value: &Value, to: &str) -> Done<Value> {
    let Some(from) = value.unit.and_then(unit) else { return Err("Nothing to convert".into()) };
    let Some(into) = unit(to) else { return Err(format!("Unknown unit \"{to}\"")) };
    if from.dim != into.dim {
        return Err(format!("Cannot convert {} to {}", from.dim, into.dim));
    }
    let n = from_base(to_base(value.n, from), into);
    Ok(Value { n, unit: Some(into.label.0), money: value.money, percent: false })
}

struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    at: usize,
    names: &'a BTreeMap<String, Value>,
    deep: u32,
}

impl<'a> Parser<'a> {
    fn is_op(&self, op: char, ahead: usize) -> bool {
        matches!(self.tokens.get(self.at + ahead), Some(Token::Op(c)) if *c == op)
    }

    fn id(&self, ahead: usize) -> Option<&'a str> {
        match self.tokens.get(self.at + ahead) {
            Some(Token::Id(id)) => Some(id),
            _ => None,
        }
    }

    fn is_id(&self, word: &str) -> bool {
        self.id(0).is_some_and(|id| id.eq_ignore_ascii_case(word))
    }

    fn line(&mut self) -> Done<(Option<String>, Value)> {
        let mut name = None;
        if let Some(id) = self.id(0)
            && self.is_op('=', 1)
        {
            let taken =
                unit(id).is_some() || function(id, 0.0).is_some() || constant(id).is_some() || INHERITED.contains(&id);
            if taken || id == "ans" || id == "sum" {
                return Err(format!("\"{id}\" is reserved"));
            }
            name = Some(id.to_owned());
            self.at += 2;
        }
        let value = self.conversion()?;
        if self.at < self.tokens.len() {
            return Err("Unexpected input".into());
        }
        Ok((name, value))
    }

    fn conversion(&mut self) -> Done<Value> {
        let mut value = self.sum()?;
        while self.is_id("in") || self.is_id("to") || self.is_id("as") {
            let Some(into) = self.id(1) else { return Err("Expected a unit".into()) };
            self.at += 2;
            value = if unit(into).is_some() {
                convert(&value, into)?
            } else {
                convert(&value, &into.to_ascii_lowercase())?
            };
        }
        Ok(value)
    }

    fn sum(&mut self) -> Done<Value> {
        let mut left = self.term()?;
        while self.is_op('+', 0) || self.is_op('-', 0) {
            let sign = if self.is_op('+', 0) { 1.0 } else { -1.0 };
            self.at += 1;
            let right = self.term()?;
            if right.percent && !left.percent {
                left.n *= 1.0 + sign * right.n;
            } else {
                left = add(left, &right, sign)?;
            }
        }
        Ok(left)
    }

    fn term(&mut self) -> Done<Value> {
        let mut left = self.unary()?;
        loop {
            if self.is_op('*', 0) || self.is_op('/', 0) {
                let divide = self.is_op('/', 0);
                self.at += 1;
                let right = self.unary()?;
                left = multiply(&left, &right, divide)?;
            } else if self.is_id("of") && left.percent {
                self.at += 1;
                let right = self.unary()?;
                left = Value { n: right.n * left.n, ..right };
            } else {
                return Ok(left);
            }
        }
    }

    fn unary(&mut self) -> Done<Value> {
        self.deep += 1;
        // Script runs out of stack; the line says the same as its error would.
        if self.deep > 400 {
            return Err("Maximum call stack size exceeded".into());
        }
        let out = if self.is_op('-', 0) {
            self.at += 1;
            let value = self.unary()?;
            Value { n: -value.n, ..value }
        } else if self.is_op('+', 0) {
            self.at += 1;
            self.unary()?
        } else {
            self.power()?
        };
        self.deep -= 1;
        Ok(out)
    }

    fn power(&mut self) -> Done<Value> {
        let base = self.postfix()?;
        if !self.is_op('^', 0) {
            return Ok(base);
        }
        self.at += 1;
        let power = self.unary()?;
        if power.unit.is_some() {
            return Err("Exponent cannot have a unit".into());
        }
        Ok(Value { n: math::pow(base.n, power.n), ..base })
    }

    fn postfix(&mut self) -> Done<Value> {
        let mut value = self.primary()?;
        if self.is_op('%', 0) {
            self.at += 1;
            value = Value { n: value.n / 100.0, percent: true, ..Value::default() };
        } else if let Some(id) = self.id(0)
            && value.unit.is_none()
        {
            if INHERITED.contains(&id) {
                self.at += 1;
            } else if let Some(of) = unit(id) {
                // `5 in cm` converts; `5 in` is five inches.
                if !(id == "in" && self.id(1).is_some()) {
                    self.at += 1;
                    value.unit = Some(of.label.0);
                }
            }
        }
        Ok(value)
    }

    fn close(&mut self) -> Done<()> {
        if !self.is_op(')', 0) {
            return Err("Missing )".into());
        }
        self.at += 1;
        Ok(())
    }

    fn primary(&mut self) -> Done<Value> {
        let at = self.at;
        if at >= self.tokens.len() {
            return Err("Unexpected end".into());
        }
        self.at += 1;
        let id = match self.tokens[at] {
            Token::Num(n) => return Ok(Value::of(n)),
            Token::Op('$') => {
                self.deep += 1;
                if self.deep > 400 {
                    return Err("Maximum call stack size exceeded".into());
                }
                let value = self.primary()?;
                return Ok(Value { money: true, ..value });
            }
            Token::Op('(') => {
                self.deep += 1;
                let value = self.conversion()?;
                self.close()?;
                return Ok(value);
            }
            Token::Op(op) => return Err(format!("Unexpected \"{op}\"")),
            Token::Id(id) => id,
        };
        let low = id.to_ascii_lowercase();
        if self.is_op('(', 0) && function(&low, 0.0).is_some() {
            self.at += 1;
            self.deep += 1;
            let argument = self.conversion()?;
            self.close()?;
            let n = function(&low, argument.n).unwrap_or(f64::NAN);
            return Ok(Value { n, ..argument });
        }
        if let Some(value) = self.names.get(id) {
            return Ok(value.clone());
        }
        if let Some(n) = constant(&low) {
            return Ok(Value::of(n));
        }
        Err(format!("Unknown \"{id}\""))
    }
}

fn add(left: Value, right: &Value, sign: f64) -> Done<Value> {
    let money = left.money || right.money;
    if let (Some(into), Some(_)) = (left.unit, right.unit) {
        let right = convert(right, into)?;
        return Ok(Value { n: left.n + sign * right.n, money, ..left });
    }
    if left.unit.is_some() || right.unit.is_some() {
        return Err("Unit mismatch".into());
    }
    Ok(Value { n: left.n + sign * right.n, money, ..Value::default() })
}

fn multiply(left: &Value, right: &Value, divide: bool) -> Done<Value> {
    let money = left.money || right.money;
    if divide && right.n == 0.0 {
        return Err("Division by zero".into());
    }
    if let (Some(into), Some(_)) = (left.unit, right.unit) {
        if !divide {
            return Err("Cannot multiply two units".into());
        }
        let n = left.n / convert(right, into)?.n;
        return Ok(Value { n, money, ..Value::default() });
    }
    if right.unit.is_some() && divide {
        return Err("Cannot divide by a unit".into());
    }
    let n = if divide { left.n / right.n } else { left.n * right.n };
    Ok(Value { n, unit: left.unit.or(right.unit), money, percent: false })
}

/// `.replace(/\.?0+(?=e)/, '')`: the zeros that end a mantissa, and a point left bare.
fn trim_zeros(text: &str) -> String {
    let Some(end) = text.find('e') else { return text.to_owned() };
    let (mantissa, power) = text.split_at(end);
    let trimmed = mantissa.trim_end_matches('0');
    if trimmed.len() == mantissa.len() {
        return text.to_owned();
    }
    let trimmed = trimmed.strip_suffix('.').unwrap_or(trimmed);
    [trimmed, power].concat()
}

fn format(value: &Value) -> String {
    if !value.n.is_finite() {
        return "undefined".into();
    }
    let magnitude = value.n.abs();
    let tiny = magnitude >= 1e15 || (magnitude > 0.0 && magnitude < 1e-6);
    let digits = if value.money {
        2
    } else if tiny {
        0
    } else {
        8
    };
    let mut out = if digits == 0 {
        trim_zeros(&js::precision(value.n, 8))
    } else {
        js::locale(value.n, if value.money { 2 } else { 0 }, digits)
    };
    if value.percent {
        out = format!("{}%", js::locale(value.n * 100.0, 0, 6));
    }
    if value.money {
        out = format!("${out}");
    }
    match value.unit {
        Some(unit) => format!("{out} {unit}"),
        None => out,
    }
}

pub fn evaluate(body: &str) -> Vec<Line> {
    let mut names = BTreeMap::new();
    let mut results = Vec::new();
    let mut last: Option<Value> = None;
    let mut sum = 0.0;
    let mut sum_money = false;
    for raw in body.split('\n').take(500) {
        let line = js::trim(raw);
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            if line.is_empty() {
                sum = 0.0;
            }
            results.push(Line::Empty);
            continue;
        }
        let mut scope = names.clone();
        if let Some(last) = &last {
            scope.insert("ans".to_owned(), last.clone());
        }
        scope.insert("sum".to_owned(), Value { n: sum, money: sum_money, ..Value::default() });
        let done = tokenize(line).and_then(|tokens| Parser { tokens, at: 0, names: &scope, deep: 0 }.line());
        results.push(match done {
            Ok((name, value)) => {
                if let Some(name) = name {
                    names.insert(name, value.clone());
                }
                if value.unit.is_none() {
                    sum += value.n;
                    sum_money = sum_money || value.money;
                }
                let text = format(&value);
                last = Some(value);
                Line::Ok { text }
            }
            Err(message) => Line::Error { message },
        });
    }
    results
}

/// A unit's names, for a test that walks them all.
pub fn units() -> impl Iterator<Item = Text> {
    UNITS.0.iter().map(|unit| unit.name)
}
