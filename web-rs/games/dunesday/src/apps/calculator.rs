//! Windows 7 Calculator, Standard mode (`CalculatorApp.tsx`): each operator acts at once, as on the real one. The
//! sums are [`reduce`], which `tests/files.rs` holds equal to the TypeScript's.

use kit::{Html, Key as Pressed, T};
use maud::html;
use serde::{Deserialize, Serialize};

use super::field;
use crate::engine::apps::AppId;
use crate::engine::date;
use crate::engine::os::{Params, Rect};
use crate::engine::schedule;
use crate::engine::state::DUNESDAY;
use crate::ui::app::{App, At, Ctx};
use crate::ui::dom;
use crate::ui::msg::Entry;
use crate::ui::sfx::Sfx;

const DATE_PANEL_W: f64 = 280.0;
const BASE_W: f64 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Op {
    fn show(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "−",
            Self::Multiply => "×",
            Self::Divide => "÷",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    Div0,
    Undefined,
    Invalid,
    Overflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Key {
    Digit(u8),
    Dot,
    Op(Op),
    Eq,
    Sqrt,
    Inv,
    Neg,
    Pct,
    Back,
    Ce,
    C,
    Mc,
    Mr,
    Ms,
    Mplus,
    Mminus,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Calc {
    pub entry: String,
    /// The left operand once an operator has been pressed.
    pub acc: Option<f64>,
    pub op: Option<Op>,
    /// The next digit starts a new number.
    pub fresh: bool,
    /// The history line's words.
    pub history: Vec<String>,
    /// How the number on screen was made, when a unary key made it.
    pub expr: Option<String>,
    pub last: Option<(Op, f64)>,
    pub memory: Option<f64>,
    pub error: Option<Fault>,
}

impl Default for Calc {
    fn default() -> Self {
        Self {
            entry: "0".to_owned(),
            acc: None,
            op: None,
            fresh: true,
            history: Vec::new(),
            expr: None,
            last: None,
            memory: None,
            error: None,
        }
    }
}

/// The first 16 digits of a number and its power of ten, halves going up as `toPrecision` has them.
fn sixteen(n: f64) -> (bool, Vec<u8>, i32) {
    let exact = format!("{:.60e}", n.abs());
    let (mantissa, power) = exact.split_once('e').unwrap_or((&exact, "0"));
    let mut power: i32 = power.parse().unwrap_or(0);
    let all: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
    let mut digits = all[..16].to_vec();
    if all[16] >= b'5' {
        let mut at = 16;
        loop {
            if at == 0 {
                digits.insert(0, b'1');
                digits.pop();
                power += 1;
                break;
            }
            at -= 1;
            if digits[at] == b'9' {
                digits[at] = b'0';
            } else {
                digits[at] += 1;
                break;
            }
        }
    }
    (n < 0.0, digits, power)
}

/// `String(x)` of a number that script writes without a power: Rust's shortest digits, but where two of that length
/// are as near, the even one.
fn written(x: f64) -> String {
    let short = x.to_string();
    let count = short.trim_start_matches(['-', '0', '.']).replace('.', "").trim_end_matches('0').len().max(1);
    let near = format!("{x:.*e}", count - 1);
    let Some((mantissa, power)) = near.split_once('e').filter(|_| near.parse() == Ok(x)) else { return short };
    let power: i32 = power.parse().unwrap_or(0);
    let sign = if x < 0.0 { "-" } else { "" };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let whole = (power + 1).max(0) as usize;
    if power < 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-power - 1) as usize))
    } else if digits.len() <= whole {
        format!("{sign}{digits}{}", "0".repeat(whole - digits.len()))
    } else {
        format!("{sign}{}.{}", &digits[..whole], &digits[whole..])
    }
}

/// 16 significant digits at most, like the real display.
pub fn fmt(n: f64) -> String {
    if n == 0.0 {
        return "0".to_owned();
    }
    if !n.is_finite() {
        return if n.is_nan() {
            "NaN"
        } else if n > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .to_owned();
    }
    let abs = n.abs();
    let (below, digits, power) = sixteen(n);
    let digits: String = digits.iter().map(|&b| b as char).collect();
    let sign = if below { "-" } else { "" };
    if !(1e-15..1e16).contains(&abs) {
        let tail = digits[1..].trim_end_matches('0');
        // `CalculatorApp.tsx` puts a `+` before the one `toExponential` wrote, and the two are kept the same.
        let plus = if power < 0 { "" } else { "++" };
        return format!("{sign}{}.{tail}e{plus}{power}", &digits[..1]);
    }
    let rounded: f64 = format!("{sign}{}.{}e{power}", &digits[..1], &digits[1..]).parse().unwrap_or(n);
    if rounded.abs() >= 1e-6 {
        return written(rounded);
    }
    let places = (16.0 + (-abs.log10()).ceil()).min(20.0) as usize;
    let fixed = format!("{n:.places$}");
    fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// `Number(text)`.
fn number(text: &str) -> f64 {
    let text = text.trim();
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(rest) = text.strip_prefix(prefix).or_else(|| text.strip_prefix(&prefix.to_ascii_uppercase())) {
            return u64::from_str_radix(rest, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    // Rust reads `inf` and `nan`, which script does not.
    let bare = text.strip_prefix(['+', '-']).unwrap_or(text);
    if bare.starts_with(|c: char| c.is_ascii_alphabetic()) && bare != "Infinity" {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

fn apply(a: f64, op: Op, b: f64) -> Result<f64, Fault> {
    let result = match op {
        Op::Add => a + b,
        Op::Subtract => a - b,
        Op::Multiply => a * b,
        Op::Divide if b == 0.0 => return Err(if a == 0.0 { Fault::Undefined } else { Fault::Div0 }),
        Op::Divide => a / b,
    };
    if result.is_finite() { Ok(result) } else { Err(Fault::Overflow) }
}

impl Calc {
    fn failed(mut self, error: Fault) -> Self {
        (self.error, self.fresh) = (Some(error), true);
        self
    }

    /// The number on screen is `entry`, and a new one begins with the next digit.
    fn shows(mut self, entry: String, expr: Option<String>) -> Self {
        (self.entry, self.expr, self.fresh) = (entry, expr, true);
        self
    }
}

pub fn reduce(mut s: Calc, key: Key) -> Calc {
    let value = number(&s.entry);
    if s.error.is_some() {
        match key {
            Key::C | Key::Ce => return Calc { memory: s.memory, ..Calc::default() },
            Key::Digit(_) | Key::Dot => s = Calc { memory: s.memory, ..Calc::default() },
            _ => return s,
        }
    }
    let said = |s: &Calc| s.expr.clone().unwrap_or_else(|| fmt(value));
    match key {
        Key::Digit(d) => {
            let d = d.to_string();
            if s.fresh {
                (s.entry, s.fresh, s.expr) = (d, false, None);
            } else if s.entry.chars().filter(|c| !matches!(c, '-' | '.')).count() < 16 {
                match s.entry.as_str() {
                    "0" => s.entry = d,
                    "-0" => s.entry = ["-", &d].concat(),
                    _ => s.entry.push_str(&d),
                }
            }
            s
        }
        Key::Dot => {
            if s.fresh {
                (s.entry, s.fresh, s.expr) = ("0.".to_owned(), false, None);
            } else if !s.entry.contains('.') {
                s.entry.push('.');
            }
            s
        }
        Key::Op(op) => {
            let token = said(&s);
            // Operator pressed twice: just swap it.
            if s.op.is_some() && s.fresh && s.expr.is_none() {
                s.op = Some(op);
                s.history.pop();
                s.history.push(op.show().to_owned());
                return s;
            }
            let mut acc = value;
            if let (Some(before), Some(left)) = (s.op, s.acc) {
                match apply(left, before, value) {
                    Ok(r) => acc = r,
                    Err(fault) => return s.failed(fault),
                }
            }
            (s.acc, s.op) = (Some(acc), Some(op));
            s.history.extend([token, op.show().to_owned()]);
            s.shows(fmt(acc), None)
        }
        Key::Eq => {
            if let (Some(op), Some(left)) = (s.op, s.acc) {
                return match apply(left, op, value) {
                    Ok(r) => {
                        (s.acc, s.op, s.last) = (None, None, Some((op, value)));
                        s.history.clear();
                        s.shows(fmt(r), None)
                    }
                    Err(fault) => {
                        s.history.clear();
                        s.failed(fault)
                    }
                };
            }
            if let Some((op, operand)) = s.last {
                return match apply(value, op, operand) {
                    Ok(r) => {
                        s.history.clear();
                        s.shows(fmt(r), None)
                    }
                    Err(fault) => s.failed(fault),
                };
            }
            (s.fresh, s.expr) = (true, None);
            s.history.clear();
            s
        }
        Key::Sqrt => {
            if value < 0.0 {
                return s.failed(Fault::Invalid);
            }
            let expr = format!("sqrt({})", said(&s));
            s.shows(fmt(value.sqrt()), Some(expr))
        }
        Key::Inv => {
            if value == 0.0 {
                return s.failed(Fault::Div0);
            }
            let expr = format!("reciproc({})", said(&s));
            s.shows(fmt(1.0 / value), Some(expr))
        }
        Key::Neg => {
            if !s.fresh {
                if let Some(rest) = s.entry.strip_prefix('-') {
                    s.entry = rest.to_owned();
                } else if s.entry != "0" {
                    s.entry.insert(0, '-');
                }
                return s;
            }
            let expr = format!("negate({})", said(&s));
            s.shows(fmt(-value), Some(expr))
        }
        Key::Pct => {
            let r = fmt(s.acc.map_or(0.0, |acc| (acc * value) / 100.0));
            let expr = Some(r.clone());
            s.shows(r, expr)
        }
        Key::Back => {
            if !s.fresh {
                s.entry.pop();
                if s.entry.is_empty() || s.entry == "-" {
                    s.entry = "0".to_owned();
                }
            }
            s
        }
        Key::Ce => s.shows("0".to_owned(), None),
        Key::C => Calc { memory: s.memory, ..Calc::default() },
        Key::Mc => {
            s.memory = None;
            s
        }
        Key::Mr => match s.memory {
            Some(memory) => s.shows(fmt(memory), None),
            None => s,
        },
        Key::Ms => {
            (s.memory, s.fresh) = (Some(value), true);
            s
        }
        Key::Mplus => {
            (s.memory, s.fresh) = (Some(s.memory.unwrap_or(0.0) + value), true);
            s
        }
        Key::Mminus => {
            (s.memory, s.fresh) = (Some(s.memory.unwrap_or(0.0) - value), true);
            s
        }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Press(Key),
    /// A key heard by the view, as `data-listen` names it.
    Heard(String),
    Menu(String),
    DatePanel,
    Copy,
    Paste,
    Pasted(String),
    ClearHistory,
    About,
    From(String),
    Today,
    Nothing,
}

pub struct Calculator {
    calc: Calc,
    date_panel: bool,
    from: String,
}

/// The key of the keyboard's, without Ctrl (`e.key`), or with it as `ctrl+m`.
fn meant(name: &str) -> Option<Key> {
    Some(match name {
        "ctrl+m" => Key::Ms,
        "ctrl+r" => Key::Mr,
        "ctrl+l" => Key::Mc,
        "ctrl+p" => Key::Mplus,
        "ctrl+q" => Key::Mminus,
        "." | "," => Key::Dot,
        "+" => Key::Op(Op::Add),
        "-" => Key::Op(Op::Subtract),
        "*" => Key::Op(Op::Multiply),
        "/" => Key::Op(Op::Divide),
        "Enter" | "enter" | "=" => Key::Eq,
        "Backspace" => Key::Back,
        "Escape" => Key::C,
        "Delete" => Key::Ce,
        "%" => Key::Pct,
        "@" => Key::Sqrt,
        "r" | "R" => Key::Inv,
        "F9" => Key::Neg,
        digit if digit.len() == 1 => Key::Digit(digit.parse().ok()?),
        _ => return None,
    })
}

/// The window is wider or narrower by the date panel.
fn widen(ctx: &mut Ctx<Msg>, by: f64) {
    let Some(win) = ctx.desk.os.win(ctx.win).filter(|w| !w.max) else { return };
    let rect = Rect { w: (win.rect.w + by).max(240.0), ..win.rect };
    ctx.desk.os.set_rect(ctx.win, rect);
}

impl App for Calculator {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        // A window remembered at its widened size reopens without the panel.
        if ctx.desk.os.win(ctx.win).is_some_and(|w| w.rect.w >= BASE_W + DATE_PANEL_W - 20.0) {
            widen(ctx, -DATE_PANEL_W);
        }
        ctx.focus(".ds-os-win--active .ds-calc");
        Self { calc: Calc::default(), date_panel: false, from: ctx.desk.book.today.clone() }
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Press(key) => self.press(key, ctx),
            Msg::Heard(name) => match name.as_str() {
                "ctrl+e" => self.toggle_date(ctx),
                "ctrl+c" => ctx.copy(&self.calc.entry),
                name => {
                    if let Some(key) = meant(name) {
                        self.press(key, ctx);
                    }
                }
            },
            Msg::Menu(which) => self.menu(&which, ctx),
            Msg::DatePanel => self.toggle_date(ctx),
            Msg::Copy => ctx.copy(&self.calc.entry),
            Msg::Paste => field::paste_into(&format!("ds-calc-paste-{}", ctx.win)),
            Msg::Pasted(text) => {
                let n = number(&text);
                if n.is_finite() {
                    (self.calc.entry, self.calc.fresh, self.calc.expr, self.calc.error) = (fmt(n), false, None, None);
                }
            }
            Msg::ClearHistory => (self.calc.history, self.calc.expr) = (Vec::new(), None),
            Msg::About => ctx.open(AppId::About, Params::new()),
            Msg::From(day) => self.from = day,
            Msg::Today => self.from.clone_from(&ctx.desk.book.today),
            Msg::Nothing => {}
        }
    }

    fn key(&self, key: &Pressed) -> Option<Msg> {
        meant(&key.key).map(Msg::Press)
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let calc = &self.calc;
        let error = calc.error.map(|fault| match fault {
            Fault::Div0 => t.s("calc-div0", "Cannot divide by zero"),
            Fault::Undefined => t.s("calc-undefined", "Result is undefined"),
            Fault::Overflow => t.s("calc-overflow", "Overflow"),
            Fault::Invalid => t.s("calc-invalid", "Invalid input"),
        });
        let shown = error.unwrap_or(&calc.entry);
        let mut line = calc.history.clone();
        line.extend(calc.expr.clone());
        let line = line.join(" ");
        let length = shown.encode_utf16().count();
        let value = if length > 17 {
            "ds-calc-value ds-calc-value--small ds-calc-value--tiny"
        } else if length > 11 {
            "ds-calc-value ds-calc-value--small"
        } else {
            "ds-calc-value"
        };
        let menu = |which: &str, key: &str, english: &'static str| {
            html! {
                button type="button" role="menuitem" aria-haspopup="menu" id={ "ds-calc-" (which) "-" (at.win.id) }
                    data-do=(at.act(Msg::Menu(which.to_owned()))) { (t.s(key, english)) }
            }
        };
        let heard = "enter ctrl+m ctrl+r ctrl+l ctrl+p ctrl+q ctrl+e ctrl+c";
        html! {
            div class={ (if self.date_panel { "ds-calc ds-calc--date" } else { "ds-calc" }) } tabindex="-1"
                data-listen=(heard) data-keydown=(at.act(Msg::Heard("$key".into()))) {
                div class="ds-calc-menubar" role="menubar" aria-label=(t.s("calc-menubar", "Calculator menu")) {
                    (menu("view", "calc-menu-view", "View"))
                    (menu("edit", "calc-menu-edit", "Edit"))
                    (menu("help", "calc-menu-help", "Help"))
                }
                input id={ "ds-calc-paste-" (at.win.id) } hidden tabindex="-1"
                    data-input=(at.act(Msg::Pasted("$value".into())));
                div class="ds-calc-main" {
                    div class="ds-calc-body" {
                        div class="ds-calc-display" {
                            div class="ds-calc-history" aria-hidden="true" {
                                (if line.is_empty() { "\u{a0}" } else { &line })
                            }
                            div class="ds-calc-row" {
                                span class="ds-calc-mem" title=[calc.memory.map(fmt)] {
                                    @if calc.memory.is_some() {
                                        "M"
                                        span class="ds-sr-only" { (t.s("calc-memory-on", "Memory holds a value")) }
                                    }
                                }
                                output class=(value) aria-live="polite" aria-atomic="true" { (shown) }
                            }
                        }
                        (self.keys(at))
                    }
                    @if self.date_panel {
                        (self.date_view(at))
                    }
                }
            }
        }
    }
}

impl Calculator {
    fn press(&mut self, key: Key, ctx: &mut Ctx<Msg>) {
        self.calc = reduce(std::mem::take(&mut self.calc), key);
        ctx.sfx(Sfx::Tick);
    }

    fn toggle_date(&mut self, ctx: &mut Ctx<Msg>) {
        self.date_panel = !self.date_panel;
        widen(ctx, if self.date_panel { DATE_PANEL_W } else { -DATE_PANEL_W });
    }

    fn menu(&self, which: &str, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let item = |label: &str, then: String, hint: &str| Entry {
            label: label.to_owned(),
            then,
            hint: hint.to_owned(),
            ..Entry::default()
        };
        let items = match which {
            "view" => vec![
                Entry { checked: Some(true), ..item(t.s("calc-standard", "Standard"), ctx.act(Msg::Nothing), "") },
                Entry::default(),
                Entry {
                    checked: Some(self.date_panel),
                    ..item(t.s("calc-days-until", "Days until Dunesday"), ctx.act(Msg::DatePanel), "Ctrl+E")
                },
            ],
            "edit" => vec![
                item(t.s("calc-copy", "Copy"), ctx.act(Msg::Copy), "Ctrl+C"),
                item(t.s("calc-paste", "Paste"), ctx.act(Msg::Paste), "Ctrl+V"),
                Entry::default(),
                item(t.s("calc-clear-history", "Clear history"), ctx.act(Msg::ClearHistory), ""),
            ],
            _ => vec![item(t.s("calc-about", "About Calculator"), ctx.act(Msg::About), "")],
        };
        let at = field::rect(&format!("ds-calc-{which}-{}", ctx.win)).map_or([0.0; 2], |r| [r[0], r[2]]);
        ctx.menu(t.s("calc-menu", "Menu"), items, at);
    }

    fn keys(&self, at: &At<Msg>) -> Html {
        let t: T = at.t;
        let off = self.calc.error.is_some();
        let key = |label: &str, key: Key, aria: Option<&str>, class: &str| {
            let usable = matches!(key, Key::Digit(_) | Key::Dot | Key::C | Key::Ce);
            html! {
                button type="button" class=(["ds-calc-key", class].join(" ").trim()) aria-label=[aria]
                    disabled[off && !usable] data-do=(at.act(Msg::Press(key))) { (label) }
            }
        };
        let named = |label: &str, k: Key, id: &str, english: &'static str| key(label, k, Some(t.s(id, english)), "");
        let memory = |label: &str, k: Key, id: &str, english: &'static str| {
            key(label, k, Some(t.s(id, english)), "ds-calc-key--mem")
        };
        let digit = |d: u8| key(&d.to_string(), Key::Digit(d), None, "");
        html! {
            div class="ds-calc-keys" role="group" aria-label=(t.s("calc-keypad", "Keypad")) {
                (memory("MC", Key::Mc, "calc-mc", "Memory clear"))
                (memory("MR", Key::Mr, "calc-mr", "Memory recall"))
                (memory("MS", Key::Ms, "calc-ms", "Memory store"))
                (memory("M+", Key::Mplus, "calc-mplus", "Memory add"))
                (memory("M-", Key::Mminus, "calc-mminus", "Memory subtract"))
                (named("←", Key::Back, "calc-backspace", "Backspace"))
                (named("CE", Key::Ce, "calc-ce", "Clear entry"))
                (named("C", Key::C, "calc-c", "Clear"))
                (named("±", Key::Neg, "calc-negate", "Negate"))
                (named("√", Key::Sqrt, "calc-sqrt", "Square root"))
                (digit(7)) (digit(8)) (digit(9))
                (named("/", Key::Op(Op::Divide), "calc-divide", "Divide"))
                (named("%", Key::Pct, "calc-percent", "Percent"))
                (digit(4)) (digit(5)) (digit(6))
                (named("*", Key::Op(Op::Multiply), "calc-multiply", "Multiply"))
                (named("1/x", Key::Inv, "calc-reciprocal", "Reciprocal"))
                (digit(1)) (digit(2)) (digit(3))
                (named("-", Key::Op(Op::Subtract), "calc-subtract", "Subtract"))
                (key("=", Key::Eq, Some(t.s("calc-equals", "Equals")), "ds-calc-key--eq ds-calc-key--tall"))
                (key("0", Key::Digit(0), None, "ds-calc-key--wide"))
                (named(".", Key::Dot, "calc-decimal", "Decimal separator"))
                (named("+", Key::Op(Op::Add), "calc-add", "Add"))
            }
        }
    }

    fn date_view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let title = t.s("calc-days-until", "Days until Dunesday");
        let left = date::between(&book.today, DUNESDAY);
        let from = date::is_day(&self.from).then(|| date::between(&self.from, DUNESDAY));
        let per_day = if left > 0 { book.remaining_minutes / left as f64 } else { book.remaining_minutes };
        let noon = (date::parse(DUNESDAY) as f64 + 0.5) * 86_400_000.0;
        let day = dom::date_text(noon, &[("dateStyle", "long")]);
        let sub = "Avengers: Doomsday and Dune: Part Three open on {{date}}.";
        html! {
            section class="ds-calc-date" aria-label=(title) {
                h2 { (title) }
                p class="ds-calc-date-sub" { (t.with("calc-date-sub", sub, &[("date", &day)])) }
                div class="ds-calc-date-big" aria-live="polite" {
                    strong { (left.max(0)) }
                    span { (t.count("calc-days-left", "days to go", "days to go", left.max(0))) }
                }
                label class="ds-calc-date-field" {
                    span { (t.s("calc-from", "From")) }
                    input type="date" value=(self.from) max=(DUNESDAY)
                        data-input=(at.act(Msg::From("$value".into())));
                }
                dl class="ds-calc-date-out" {
                    dt { (t.s("calc-difference", "Difference")) }
                    dd {
                        @match from {
                            Some(days) => (t.with(
                                "calc-weeks-days",
                                "{{weeks}} weeks, {{days}} days",
                                &[("weeks", &(days / 7)), ("days", &(days % 7))],
                            )),
                            None => "—",
                        }
                    }
                    dt { (t.s("calc-in-days", "In days")) }
                    dd { @match from { Some(days) => (days), None => "—" } }
                    dt { (t.s("calc-per-day", "Marathon per day")) }
                    dd { (schedule::minutes(per_day)) }
                }
                button type="button" class="ds-btn7" data-do=(at.act(Msg::Today)) { (t.s("calc-today", "Today")) }
            }
        }
    }
}
