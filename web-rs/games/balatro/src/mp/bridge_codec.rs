//! The mailbox's framing and checks (`mp/bridge-codec.ts`): one message a line, numbered, checked against the schema of
//! its type in both directions.

use super::bridge_protocol::{
    BatchHeader, DroppedLine, J2L, J2LMessage, L2J, L2JMessage, LuaBatch, ParseError, limits,
};
use super::schema::{self, check, find, js_space};
use super::value::{MAX_SAFE, Record, Value, from_value, to_value};

/// UTF-8 bytes.
pub fn utf8_length(text: &str) -> usize {
    text.len()
}

fn uint(v: Option<&Value>) -> Option<u64> {
    let n = v?.as_f64()?;
    (n.fract() == 0.0 && (0.0..=MAX_SAFE).contains(&n)).then_some(n as u64)
}

fn error(error: &'static str, t: Option<&str>, detail: Option<String>) -> ParseError {
    ParseError { error, t: t.map(str::to_owned), detail }
}

/// `s` and the checked `{t,d}` of one line.
fn parse_line(table: &[(&str, u16)], raw: &Value) -> Result<(u64, Value), ParseError> {
    let line = || error("line", None, None);
    let s = uint(raw.get("s")).ok_or_else(line)?;
    let t = raw.get("t").and_then(Value::as_str).ok_or_else(line)?;
    let d = raw.get("d").ok_or_else(line)?;
    if !(1..=32).contains(&schema::utf16_len(t)) {
        return Err(line());
    }
    let index = find(table, t).ok_or_else(|| error("unknown-type", Some(t), None))?;
    // A Lua `{}` may encode as `[]`.
    let empty = Value::Obj(Record::new());
    let d = if d.as_array().is_some_and(<[Value]>::is_empty) { &empty } else { d };
    let d = check(index, d, t).map_err(|detail| error("data", Some(t), Some(detail)))?;
    Ok((s, Value::Obj([("t", Value::Str(t.to_owned())), ("d", d)].into_iter().collect())))
}

fn unfit(t: &Value) -> ParseError {
    error("data", t.get("t").and_then(Value::as_str), Some("does not fit its type".to_owned()))
}

/// One decoded Lua to JS message.
pub fn parse_l2j(raw: &Value) -> Result<L2JMessage, ParseError> {
    let (s, v) = parse_line(schema::L2J, raw)?;
    let msg = from_value(&v).ok_or_else(|| unfit(&v))?;
    Ok(L2JMessage { s, msg })
}

/// One decoded JS to Lua message.
pub fn parse_j2l(raw: &Value) -> Result<J2LMessage, ParseError> {
    let (s, v) = parse_line(schema::J2L, raw)?;
    let msg = from_value(&v).ok_or_else(|| unfit(&v))?;
    Ok(J2LMessage { s, msg })
}

fn header(raw: &Value) -> Option<BatchHeader> {
    if raw.get("h")?.as_f64()? != 1.0 {
        return None;
    }
    Some(BatchHeader { ack: uint(raw.get("ack"))?, fr: uint(raw.get("fr"))? })
}

fn blank(line: &str) -> bool {
    line.chars().all(js_space)
}

/// A Lua to JS batch: the content of `/rmh/net/out`.
pub fn parse_lua_batch(text: &str) -> LuaBatch {
    let mut out = LuaBatch::default();
    let too_large = |line| DroppedLine { line, error: error("too-large", None, None) };
    if utf8_length(text) > limits::BATCH_MAX_BYTES {
        out.dropped.push(too_large(0));
        return out;
    }
    let first = text.split('\n').position(|l| !blank(l));
    for (i, src) in text.split('\n').enumerate() {
        if blank(src) {
            continue;
        }
        if utf8_length(src) > limits::LINE_MAX_BYTES {
            out.dropped.push(too_large(i));
            continue;
        }
        let Some(raw) = Value::parse(src) else {
            out.dropped.push(DroppedLine { line: i, error: error("json", None, None) });
            continue;
        };
        if Some(i) == first
            && let Some(h) = header(&raw)
        {
            out.header = Some(h);
            continue;
        }
        match parse_l2j(&raw) {
            Ok(msg) => out.messages.push(msg),
            Err(e) => out.dropped.push(DroppedLine { line: i, error: e }),
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum EncodeError {
    Invalid(String),
    TooLarge(String),
}

/// One JS to Lua line from a type name and its data, without the newline.
pub fn encode_js_value(s: u64, t: &str, d: &Value) -> Result<String, EncodeError> {
    let index = find(schema::J2L, t).ok_or_else(|| EncodeError::Invalid(["unknown bridge type ", t].concat()))?;
    let d = check(index, d, t).map_err(|e| EncodeError::Invalid(["invalid ", t, ": ", &e].concat()))?;
    let line = [("s", Value::Num(s as f64)), ("t", Value::Str(t.to_owned())), ("d", d)];
    let line = Value::Obj(line.into_iter().collect()).to_json();
    if utf8_length(&line) > limits::LINE_MAX_BYTES {
        return Err(EncodeError::TooLarge(["bridge line for ", t, " exceeds the line limit"].concat()));
    }
    Ok(line)
}

/// The `t` of a message and its `d`.
pub fn split_j2l(msg: &J2L) -> (String, Value) {
    split(to_value(msg))
}

pub fn split_l2j(msg: &L2J) -> (String, Value) {
    split(to_value(msg))
}

fn split(v: Value) -> (String, Value) {
    let t = v.get("t").and_then(Value::as_str).unwrap_or_default().to_owned();
    (t, v.get("d").cloned().unwrap_or_default())
}

pub fn encode_js_line(s: u64, msg: &J2L) -> Result<String, EncodeError> {
    let (t, d) = split_j2l(msg);
    encode_js_value(s, &t, &d)
}
