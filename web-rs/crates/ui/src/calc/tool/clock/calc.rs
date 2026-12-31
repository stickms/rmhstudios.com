//! A small calculator with named values, worked line by line (`lib/toolbox/calc.ts`): a hand-written parser, never an
//! evaluator of code.

use std::collections::HashMap;

use crate::calc::html::esc;

#[derive(Clone, PartialEq, Debug)]
pub enum Fault {
    Syntax,
    UnknownName(String),
    DivideByZero,
    BadArgument(String),
    NotFinite,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Line {
    Blank,
    Comment(String),
    Value(f64),
    Error(Fault),
}

#[derive(Clone, PartialEq, Debug)]
enum Token {
    Num(f64),
    Id(String),
    Op(char),
}

/// Deeper than this is not a sum anyone wrote, and would run out of stack.
const DEPTH: u32 = 200;

/// The length of the digits (and `_` after the first) from `at`.
fn run(chars: &[char], at: usize, under: bool) -> usize {
    let digit = |i: usize, c: &char| c.is_ascii_digit() || (under && *c == '_' && i > 0);
    chars[at.min(chars.len())..].iter().enumerate().take_while(|(i, c)| digit(*i, c)).count()
}

/// `^(?:\d[\d_]*\.?\d*|\.\d+)(?:e[-+]?\d+)?`, and how many characters it took.
fn number(chars: &[char]) -> Option<(f64, usize)> {
    let mut end;
    if chars.first()?.is_ascii_digit() {
        end = run(chars, 0, true);
        if chars.get(end) == Some(&'.') {
            end += 1;
            end += run(chars, end, false);
        }
    } else {
        let after = run(chars, 1, false);
        if chars[0] != '.' || after == 0 {
            return None;
        }
        end = 1 + after;
    }
    if matches!(chars.get(end), Some('e' | 'E')) {
        let sign = usize::from(matches!(chars.get(end + 1), Some('-' | '+')));
        let exponent = run(chars, end + 1 + sign, false);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    let text: String = chars[..end].iter().filter(|c| **c != '_').collect();
    Some((text.parse().ok()?, end))
}

fn tokens(src: &str) -> Result<Vec<Token>, Fault> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '\u{feff}' {
            i += 1;
        } else if c.is_ascii_digit() || c == '.' {
            let (value, used) = number(&chars[i..]).ok_or(Fault::Syntax)?;
            out.push(Token::Num(value));
            i += used;
        } else if c.is_ascii_alphabetic() || c == '_' || c == 'π' {
            let name: String =
                chars[i..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '_' || **c == 'π').collect();
            // `π` only starts a name.
            let name: String =
                name.chars().enumerate().take_while(|(n, c)| *n == 0 || *c != 'π').map(|(_, c)| c).collect();
            i += name.chars().count();
            out.push(Token::Id(name.to_lowercase()));
        } else if "+-*/^%(),=×÷".contains(c) {
            out.push(Token::Op(match c {
                '×' => '*',
                '÷' => '/',
                other => other,
            }));
            i += 1;
        } else {
            return Err(Fault::Syntax);
        }
    }
    Ok(out)
}

fn constant(name: &str) -> Option<f64> {
    match name {
        "pi" | "π" => Some(std::f64::consts::PI),
        "e" => Some(std::f64::consts::E),
        "tau" => Some(std::f64::consts::TAU),
        _ => None,
    }
}

/// How many values a function takes: None is any number of them.
fn arity(name: &str) -> Option<Option<usize>> {
    match name {
        "sqrt" | "cbrt" | "abs" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "ln" | "log" | "log2" | "exp"
        | "floor" | "ceil" => Some(Some(1)),
        "round" | "min" | "max" => Some(None),
        "pow" | "mod" => Some(Some(2)),
        _ => None,
    }
}

/// `a ** b` as JavaScript has it: one to an endless power is no number.
fn power(a: f64, b: f64) -> f64 {
    if b.is_nan() || (a.abs() == 1.0 && b.is_infinite()) { f64::NAN } else { a.powf(b) }
}

/// `Math.round`: halves go up.
fn round(x: f64) -> f64 {
    let low = x.floor();
    if x - low >= 0.5 { low + 1.0 } else { low }
}

fn apply(name: &str, args: &[f64]) -> f64 {
    let x = args[0];
    let pick = |better: fn(f64, f64) -> bool| {
        args.iter().copied().fold(x, |a, b| {
            if a.is_nan() || b.is_nan() {
                f64::NAN
            } else if better(b, a) {
                b
            } else {
                a
            }
        })
    };
    match name {
        "sqrt" => x.sqrt(),
        "cbrt" => x.cbrt(),
        "abs" => x.abs(),
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "asin" => x.asin(),
        "acos" => x.acos(),
        "atan" => x.atan(),
        "ln" => x.ln(),
        "log" => x.log10(),
        "log2" => x.log2(),
        "exp" => x.exp(),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        "round" => {
            let scale = power(10.0, args.get(1).copied().unwrap_or(0.0));
            round(x * scale) / scale
        }
        "min" => pick(|b, a| b < a),
        "max" => pick(|b, a| b > a),
        "pow" => power(x, args[1]),
        _ => x % args[1],
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    depth: u32,
    vars: &'a HashMap<String, f64>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn is(&self, op: char) -> bool {
        self.peek() == Some(&Token::Op(op))
    }

    fn eat(&mut self, op: char) -> bool {
        let found = self.is(op);
        self.at += usize::from(found);
        found
    }

    fn expr(&mut self) -> Result<f64, Fault> {
        let mut left = self.term()?;
        loop {
            if self.eat('+') {
                left += self.term()?;
            } else if self.eat('-') {
                left -= self.term()?;
            } else {
                return Ok(left);
            }
        }
    }

    fn term(&mut self) -> Result<f64, Fault> {
        let mut left = self.unary()?;
        loop {
            if self.eat('*') {
                left *= self.unary()?;
            } else if self.eat('/') {
                let right = self.unary()?;
                if right == 0.0 {
                    return Err(Fault::DivideByZero);
                }
                left /= right;
            } else if matches!(self.peek(), Some(Token::Id(id)) if id == "of") {
                self.at += 1;
                left *= self.unary()?;
            } else if self.is('%') && self.operand_next() {
                // `10 % 3` is a remainder when something follows; a trailing `%` is a percentage.
                self.at += 1;
                let right = self.unary()?;
                if right == 0.0 {
                    return Err(Fault::DivideByZero);
                }
                left %= right;
            } else {
                return Ok(left);
            }
        }
    }

    fn operand_next(&self) -> bool {
        match self.tokens.get(self.at + 1) {
            Some(Token::Num(_)) => true,
            Some(Token::Id(id)) => id != "of",
            Some(Token::Op(op)) => matches!(op, '(' | '-'),
            None => false,
        }
    }

    fn unary(&mut self) -> Result<f64, Fault> {
        self.depth += 1;
        if self.depth > DEPTH {
            return Err(Fault::Syntax);
        }
        let value = if self.eat('-') {
            -self.unary()?
        } else if self.eat('+') {
            self.unary()?
        } else {
            let base = self.postfix()?;
            // Right-associative, and the exponent may carry its own sign.
            if self.eat('^') { power(base, self.unary()?) } else { base }
        };
        self.depth -= 1;
        Ok(value)
    }

    fn postfix(&mut self) -> Result<f64, Fault> {
        let mut v = self.primary()?;
        while self.is('%') && !self.operand_next() {
            self.at += 1;
            v /= 100.0;
        }
        Ok(v)
    }

    fn primary(&mut self) -> Result<f64, Fault> {
        let token = self.tokens.get(self.at).ok_or(Fault::Syntax)?;
        self.at += 1;
        match token {
            Token::Num(v) => Ok(*v),
            Token::Op('(') => {
                let v = self.expr()?;
                if !self.eat(')') {
                    return Err(Fault::Syntax);
                }
                Ok(v)
            }
            Token::Id(name) if self.is('(') => {
                let takes = arity(name).ok_or_else(|| Fault::UnknownName(name.clone()))?;
                self.at += 1;
                let mut args = Vec::new();
                if !self.is(')') {
                    args.push(self.expr()?);
                    while self.eat(',') {
                        args.push(self.expr()?);
                    }
                }
                if !self.eat(')') {
                    return Err(Fault::Syntax);
                }
                if takes.is_some_and(|n| args.len() != n) || args.is_empty() {
                    return Err(Fault::BadArgument(name.clone()));
                }
                Ok(apply(name, &args))
            }
            Token::Id(name) => {
                self.vars.get(name).copied().or_else(|| constant(name)).ok_or_else(|| Fault::UnknownName(name.clone()))
            }
            Token::Op(_) => Err(Fault::Syntax),
        }
    }
}

fn line(text: &str, vars: &mut HashMap<String, f64>) -> Result<f64, Fault> {
    let tokens = tokens(text)?;
    let mut name = None;
    let mut body = &tokens[..];
    if let [Token::Id(first), Token::Op('='), ..] = &tokens[..] {
        if constant(first).is_some() || arity(first).is_some() || first == "ans" || first == "of" {
            return Err(Fault::Syntax);
        }
        name = Some(first.clone());
        body = &tokens[2..];
    }
    let mut parser = Parser { tokens: body, at: 0, depth: 0, vars };
    let value = parser.expr()?;
    if parser.at < body.len() {
        return Err(Fault::Syntax);
    }
    if !value.is_finite() {
        return Err(Fault::NotFinite);
    }
    vars.insert("ans".to_owned(), value);
    if let Some(name) = name {
        vars.insert(name, value);
    }
    Ok(value)
}

/// The lines of a text, as `split(/\r?\n/)` gives them.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line))
}

/// Each line in turn, sharing named values and `ans`.
pub fn evaluate(text: &str) -> Vec<Line> {
    let mut vars = HashMap::new();
    lines(text)
        .map(|raw| {
            let text = raw.trim();
            if text.is_empty() {
                Line::Blank
            } else if let Some(note) = text.strip_prefix('#').or_else(|| text.strip_prefix("//")) {
                Line::Comment(note.trim_start().to_owned())
            } else {
                line(text, &mut vars).map_or_else(Line::Error, Line::Value)
            }
        })
        .collect()
}

/// Ten significant digits as English writes them, for the page as the server sends it; the browser writes the
/// reader's own.
pub fn plain(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".to_owned();
    }
    let places = (9 - value.abs().log10().floor() as i32).clamp(0, 100) as usize;
    let mut text = format!("{value:.places$}");
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_owned();
    }
    let (sign, digits) = text.split_at(usize::from(text.starts_with('-')));
    let (whole, rest) = digits.split_at(digits.find('.').unwrap_or(digits.len()));
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    [sign, &grouped, rest].concat()
}

/// One row of the tape; None for a blank line. `shown` writes a value, `said` an error, `copy` the button of a value.
pub fn row(source: &str, result: &Line, shown: &str, said: &str, copy: &str) -> Option<String> {
    let source = esc(source.trim());
    Some(match result {
        Line::Blank => return None,
        Line::Comment(note) => {
            format!(r#"<li class="ck-note"><span class="t-label" dir="auto">{}</span></li>"#, esc(note))
        }
        Line::Error(_) => format!(
            r#"<li class="ck-fault" role="alert"><code dir="ltr">{source}</code><span class="t-body text-site-danger">{}</span></li>"#,
            esc(said)
        ),
        Line::Value(_) => format!(
            r#"<li class="ck-sum"><code dir="ltr">{source}</code><span class="ck-leader" aria-hidden="true"></span><bdi class="ck-value">{}</bdi>{copy}</li>"#,
            esc(shown)
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(text: &str) -> Line {
        evaluate(text).pop().unwrap_or(Line::Blank)
    }

    fn value(text: &str) -> f64 {
        match last(text) {
            Line::Value(v) => v,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn arithmetic_with_the_usual_precedence() {
        for (text, is) in [
            ("2 + 3 * 4", 14.0),
            ("(2 + 3) * 4", 20.0),
            ("2 ^ 3 ^ 2", 512.0),
            ("-2 ^ 2", -4.0),
            ("10 / 4", 2.5),
            ("7 % 3", 1.0),
            ("1_000 + 2_000", 3000.0),
            ("1.5e3", 1500.0),
            ("6 × 7 ÷ 2", 21.0),
            (".5 + 5.", 5.5),
        ] {
            assert_eq!(value(text), is, "{text}");
        }
    }

    #[test]
    fn constants_functions_and_percentages() {
        assert_eq!(value("sqrt(16) + abs(-3)"), 7.0);
        assert_eq!(value("round(pi, 2)"), 314.0 / 100.0);
        assert_eq!(value("round(-2.5)"), -2.0);
        assert_eq!(value("max(1, 9, 4) - min(2, 3)"), 7.0);
        assert!((value("log(1000)") - 3.0).abs() < 1e-9);
        assert!((value("2 * π") - std::f64::consts::TAU).abs() < 1e-6);
        assert_eq!(value("pow(2, 10)"), 1024.0);
        assert_eq!(value("50%"), 0.5);
        assert_eq!(value("20% of 150"), 30.0);
        assert_eq!(value("200 * 15%"), 30.0);
    }

    #[test]
    fn names_ans_and_comments() {
        let r = evaluate("# budget\nrent = 1200\r\nfood = 400\nrent + food\nans * 12\n\n// done");
        assert_eq!(r[0], Line::Comment("budget".to_owned()));
        assert_eq!(r[1], Line::Value(1200.0));
        assert_eq!(r[3], Line::Value(1600.0));
        assert_eq!(r[4], Line::Value(19_200.0));
        assert_eq!(r[5], Line::Blank);
        assert_eq!(r[6], Line::Comment("done".to_owned()));
    }

    #[test]
    fn errors_by_kind() {
        let fault = |text: &str| match last(text) {
            Line::Error(e) => e,
            other => panic!("{text}: {other:?}"),
        };
        assert_eq!(fault("1 / 0"), Fault::DivideByZero);
        assert_eq!(fault("2 +"), Fault::Syntax);
        assert_eq!(fault("foo + 1"), Fault::UnknownName("foo".to_owned()));
        assert_eq!(fault("sqrt(1, 2)"), Fault::BadArgument("sqrt".to_owned()));
        assert_eq!(fault("sqrt(-1)"), Fault::NotFinite);
        assert_eq!(fault("max(1, sqrt(-1))"), Fault::NotFinite);
        assert_eq!(fault("1 ^ (10 ^ 999)"), Fault::NotFinite);
        assert_eq!(fault("2 $ 3"), Fault::Syntax);
        assert_eq!(fault("pi = 3"), Fault::Syntax);
        assert_eq!(fault("(1 + 2"), Fault::Syntax);
        assert_eq!(fault("process.exit()"), Fault::Syntax);
        assert_eq!(fault("constructor"), Fault::UnknownName("constructor".to_owned()));
        assert_eq!(fault(&"(".repeat(100_000)), Fault::Syntax);
    }

    #[test]
    fn writes_without_binary_noise() {
        assert_eq!(plain(0.1 + 0.2), "0.3");
        assert_eq!(plain(1_234_567.891), "1,234,567.891");
        assert_eq!(plain(1.0 / 3.0), "0.3333333333");
        assert_eq!(plain(-1200.0), "-1,200");
    }
}
